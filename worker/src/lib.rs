//! opu-worker — Open Push-Up backend for Cloudflare Workers + D1.
//!
//! The same REST API as `opu-server` (axum + SQLite), ported to workers-rs with a D1 database.
//! Static files (the Leptos/WASM web app in `dist/`) are served by the Workers Static Assets
//! binding; with `run_worker_first = ["/api/*"]` this worker only handles API requests.

use base64::Engine as _;
use hmac::{Hmac, Mac};
use opu_core::{
    add_days, build_friend_summary, compute_ledger, day_number_for, exercise_for, fingerprints_similar,
    is_valid_date_str, is_valid_fingerprint, is_valid_hash, season_label, Challenge, DayEntry,
    EntryMap, FriendSummary, Proof, DAYS, DEFAULT_REMINDER_TIME, EXERCISE_IDS, MIN_AI_REPS,
    MAX_DAILY_REPS, YEAR_GOAL,
};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::Sha256;
use std::collections::{BTreeMap, HashSet};
use subtle::ConstantTimeEq;
use wasm_bindgen::JsValue;
use worker::*;

type HmacSha256 = Hmac<Sha256>;
type ApiResult = Result<Response, ApiError>;

const STATE_TTL_MS: i64 = 10 * 60 * 1000;
const TICKET_TTL_MS: i64 = 2 * 60 * 1000;
const NATIVE_REDIRECT_SCHEME: &str = "de.openpushup.app";
const NATIVE_REDIRECT_HOST: &str = "oauth-callback";
const USER_COLS: &str = "id, email, username, display_name, password_hash";

// ---------------------------------------------------------------------------
// Configuration (worker vars and secrets)
// ---------------------------------------------------------------------------

/// Config from Worker vars/secrets: PUBLIC_URL, ALLOWED_ORIGINS, AUTH_SECRET,
/// GOOGLE_CLIENT_ID/SECRET, GITHUB_CLIENT_ID/SECRET and the optional provider URL overrides
/// GOOGLE_AUTH_URL, GOOGLE_TOKEN_URL, GOOGLE_USERINFO_URL, GITHUB_AUTH_URL, GITHUB_TOKEN_URL,
/// GITHUB_API_URL.
#[derive(Clone, Debug)]
struct Config {
    public_url: Option<String>,
    allowed_origins: Option<Vec<String>>,
    google_client_id: Option<String>,
    google_client_secret: Option<String>,
    github_client_id: Option<String>,
    github_client_secret: Option<String>,
    google_auth_url: String,
    google_token_url: String,
    google_userinfo_url: String,
    github_auth_url: String,
    github_token_url: String,
    github_api_url: String,
}

fn env_var(env: &Env, key: &str) -> Option<String> {
    env.var(key)
        .ok()
        .map(|v| v.to_string())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

impl Config {
    fn from_env(env: &Env) -> Config {
        let mut cfg = Config {
            public_url: env_var(env, "PUBLIC_URL").map(|s| s.trim_end_matches('/').to_string()),
            allowed_origins: env_var(env, "ALLOWED_ORIGINS")
                .map(|s| {
                    s.split(',')
                        .map(|x| x.trim().trim_end_matches('/').to_string())
                        .filter(|x| !x.is_empty())
                        .collect::<Vec<_>>()
                })
                .filter(|v| !v.is_empty()),
            google_client_id: env_var(env, "GOOGLE_CLIENT_ID"),
            google_client_secret: env_var(env, "GOOGLE_CLIENT_SECRET"),
            github_client_id: env_var(env, "GITHUB_CLIENT_ID"),
            github_client_secret: env_var(env, "GITHUB_CLIENT_SECRET"),
            google_auth_url: "https://accounts.google.com/o/oauth2/v2/auth".to_string(),
            google_token_url: "https://oauth2.googleapis.com/token".to_string(),
            google_userinfo_url: "https://openidconnect.googleapis.com/v1/userinfo".to_string(),
            github_auth_url: "https://github.com/login/oauth/authorize".to_string(),
            github_token_url: "https://github.com/login/oauth/access_token".to_string(),
            github_api_url: "https://api.github.com".to_string(),
        };
        if let Some(v) = env_var(env, "GOOGLE_AUTH_URL") {
            cfg.google_auth_url = v;
        }
        if let Some(v) = env_var(env, "GOOGLE_TOKEN_URL") {
            cfg.google_token_url = v;
        }
        if let Some(v) = env_var(env, "GOOGLE_USERINFO_URL") {
            cfg.google_userinfo_url = v;
        }
        if let Some(v) = env_var(env, "GITHUB_AUTH_URL") {
            cfg.github_auth_url = v;
        }
        if let Some(v) = env_var(env, "GITHUB_TOKEN_URL") {
            cfg.github_token_url = v;
        }
        if let Some(v) = env_var(env, "GITHUB_API_URL") {
            cfg.github_api_url = v.trim_end_matches('/').to_string();
        }
        cfg
    }
}

struct App {
    db: Db,
    cfg: Config,
    secret: String,
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

struct ApiError {
    status: u16,
    code: String,
    message: String,
    extra: Option<Value>,
}

impl ApiError {
    fn new(status: u16, code: &str, message: &str) -> ApiError {
        ApiError {
            status,
            code: code.to_string(),
            message: message.to_string(),
            extra: None,
        }
    }

    fn into_response(self) -> Response {
        let mut body = serde_json::Map::new();
        body.insert("error".to_string(), Value::String(self.code));
        body.insert("message".to_string(), Value::String(self.message));
        if let Some(Value::Object(extra)) = self.extra {
            for (k, v) in extra {
                body.insert(k, v);
            }
        }
        Response::from_json(&Value::Object(body))
            .unwrap_or_else(|_| Response::empty().unwrap_or_else(|_| unreachable!()))
            .with_status(self.status)
    }
}

fn json_ok(value: Value) -> ApiResult {
    Response::from_json(&value).map_err(|_| internal_error())
}

fn json_status(status: u16, value: Value) -> ApiResult {
    Ok(json_ok(value)?.with_status(status))
}

fn internal_error() -> ApiError {
    ApiError::new(500, "server_error", "Auf dem Server ist etwas schiefgelaufen.")
}

fn unauthorized() -> ApiError {
    ApiError::new(401, "unauthorized", "Bitte melde dich an.")
}

fn now_ms() -> i64 {
    js_sys::Date::now() as i64
}

fn now_iso() -> String {
    let d = js_sys::Date::new(&JsValue::from_f64(js_sys::Date::now()));
    String::from(d.to_iso_string())
}

fn today_local() -> String {
    now_iso().chars().take(10).collect()
}

fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    if getrandom::getrandom(&mut buf).is_err() {
        // Extremely unlikely; fall back to time-based bytes so we never panic.
        let t = now_ms();
        for (i, b) in buf.iter_mut().enumerate() {
            *b = ((t >> (i % 8)) & 0xff) as u8 ^ (i as u8).wrapping_mul(31);
        }
    }
    hex::encode(buf)
}

fn slice_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// Parses a JSON request body. Empty body -> `Null`; invalid JSON -> 400 `invalid_json`.
async fn parse_body(req: &mut Request) -> Result<Value, ApiError> {
    let text = req.text().await.unwrap_or_default();
    if text.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str::<Value>(&text)
        .map_err(|_| ApiError::new(400, "invalid_json", "Ungültige Anfrage."))
}

/// JS `String(v ?? '')` for JSON values.
fn vstr(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        Some(_) => "[object Object]".to_string(),
    }
}

/// JS `Number(v)` for JSON values (None = undefined -> NaN, null -> 0).
fn js_number(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                0.0
            } else {
                t.parse::<f64>().unwrap_or(f64::NAN)
            }
        }
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(_) => f64::NAN,
    }
}

fn is_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|x| x != 0.0).unwrap_or(false),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn normalize_username(raw: Option<&Value>) -> String {
    vstr(raw)
        .trim()
        .trim_start_matches('@')
        .to_lowercase()
}

fn validate_username(u: &str) -> Option<&'static str> {
    let ok = (3..=20).contains(&u.len())
        && u.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if ok {
        None
    } else {
        Some("Der @Name braucht 3 bis 20 Zeichen: Kleinbuchstaben, Zahlen oder Unterstrich.")
    }
}

fn validate_email(e: &str) -> bool {
    if e.is_empty() || e.chars().count() > 120 || e.chars().any(|c| c.is_whitespace()) {
        return false;
    }
    let mut parts = e.split('@');
    let local = parts.next().unwrap_or("");
    let domain = parts.next().unwrap_or("");
    if parts.next().is_some() || local.is_empty() || domain.is_empty() {
        return false;
    }
    let first = domain.split('.').next().unwrap_or("");
    let last = domain.rsplit('.').next().unwrap_or("");
    domain.contains('.') && !first.is_empty() && !last.is_empty()
}

fn valid_reminder_time(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && matches!(b[0], b'0' | b'1')
        && b[1].is_ascii_digit()
        && (b'0'..=b'5').contains(&b[3])
        && b[4].is_ascii_digit()
}

fn header_val(req: &Request, name: &str) -> String {
    req.headers().get(name).ok().flatten().unwrap_or_default()
}

fn get_today(req: &Request) -> String {
    let h = header_val(req, "x-local-date");
    if is_valid_date_str(&h) {
        return h;
    }
    today_local()
}

fn query_params(req: &Request) -> Vec<(String, String)> {
    match req.url() {
        Ok(u) => u
            .query_pairs()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn q_get<'a>(params: &'a [(String, String)], key: &str) -> Option<&'a str> {
    params
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn request_origin(req: &Request) -> Option<String> {
    req.url()
        .ok()
        .map(|u| u.origin().ascii_serialization())
}

// ---------------------------------------------------------------------------
// Passwords (scrypt, compatible with the Node and axum implementations)
// ---------------------------------------------------------------------------

fn scrypt_params() -> scrypt::Params {
    scrypt::Params::new(14, 8, 1, 32).expect("valid scrypt params")
}

fn hash_password(password: &str) -> String {
    let mut salt_bytes = [0u8; 16];
    let _ = getrandom::getrandom(&mut salt_bytes);
    let salt = hex::encode(salt_bytes);
    let mut out = [0u8; 32];
    scrypt::scrypt(password.as_bytes(), salt.as_bytes(), &scrypt_params(), &mut out)
        .expect("scrypt");
    format!("{salt}:{}", hex::encode(out))
}

fn check_password(password: &str, stored: &str) -> bool {
    let Some((salt, hash_hex)) = stored.split_once(':') else {
        return false;
    };
    if salt.is_empty() || hash_hex.is_empty() {
        return false;
    }
    let Ok(expected) = hex::decode(hash_hex) else {
        return false;
    };
    let mut out = [0u8; 32];
    if scrypt::scrypt(password.as_bytes(), salt.as_bytes(), &scrypt_params(), &mut out).is_err() {
        return false;
    }
    out.len() == expected.len() && bool::from(out.as_slice().ct_eq(expected.as_slice()))
}

// ---------------------------------------------------------------------------
// Session tokens: base64url(payload).base64url(HMAC-SHA256)
// ---------------------------------------------------------------------------

fn sign_token(user_id: i64, secret: &str) -> String {
    let exp = now_ms() + 60 * 86_400_000;
    let payload_json = json!({ "uid": user_id, "exp": exp }).to_string();
    let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(payload_json.as_bytes());
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("hmac key");
    mac.update(payload.as_bytes());
    let sig = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    format!("{payload}.{sig}")
}

fn verify_token(token: &str, secret: &str) -> Option<i64> {
    if token.matches('.').count() != 1 {
        return None;
    }
    let (payload, sig) = token.split_once('.')?;
    let sig_bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(sig)
        .ok()?;
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(payload.as_bytes());
    if mac.verify_slice(&sig_bytes).is_err() {
        return None;
    }
    let payload_bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .ok()?;
    let data: Value = serde_json::from_slice(&payload_bytes).ok()?;
    let uid = data.get("uid")?.as_i64()?;
    let exp = data.get("exp")?.as_f64()?;
    if exp < now_ms() as f64 {
        return None;
    }
    Some(uid)
}

fn bearer_token(req: &Request) -> String {
    match header_val(req, "authorization").strip_prefix("Bearer ") {
        Some(rest) => rest.trim().to_string(),
        None => String::new(),
    }
}

async fn auth_uid(app: &App, req: &Request) -> Result<i64, ApiError> {
    let token = bearer_token(req);
    if token.is_empty() {
        return Err(unauthorized());
    }
    let Some(uid) = verify_token(&token, &app.secret) else {
        return Err(unauthorized());
    };
    if user_by_id(app, uid).await.is_none() {
        return Err(unauthorized());
    }
    Ok(uid)
}

// ---------------------------------------------------------------------------
// Input sanitizers (same rules as the Node and axum servers)
// ---------------------------------------------------------------------------

fn sanitize_challenge(raw: &Value) -> Option<Challenge> {
    if !raw.is_object() {
        return None;
    }
    let start_date = raw.get("startDate")?.as_str()?;
    if !is_valid_date_str(start_date) {
        return None;
    }
    let exercise_id = raw.get("exerciseId")?.as_str()?;
    if !EXERCISE_IDS.contains(&exercise_id) {
        return None;
    }
    let custom_exercise = if exercise_id == "custom" {
        raw.get("customExercise")
            .and_then(|v| v.as_str())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| slice_chars(s, 30))
    } else {
        None
    };
    let reminder_time = raw
        .get("reminderTime")
        .and_then(|v| v.as_str())
        .filter(|s| valid_reminder_time(s))
        .map(|s| s.to_string())
        .unwrap_or_else(|| DEFAULT_REMINDER_TIME.to_string());
    Some(Challenge {
        start_date: start_date.to_string(),
        exercise_id: exercise_id.to_string(),
        custom_exercise,
        proof_mode: raw.get("proofMode") != Some(&Value::Bool(false)),
        reminder_enabled: raw.get("reminderEnabled") != Some(&Value::Bool(false)),
        reminder_time,
    })
}

fn sanitize_entry(raw: &Value, existing: Option<&DayEntry>) -> Option<DayEntry> {
    if !raw.is_object() {
        return None;
    }
    let reps_f = js_number(raw.get("reps"));
    let reps_raw = if reps_f.is_nan() { 0.0 } else { reps_f };
    let reps = if reps_raw.is_nan() {
        0
    } else {
        reps_raw.floor().clamp(0.0, MAX_DAILY_REPS as f64) as i64
    };
    let sets: Vec<i64> = raw
        .get("sets")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .take(300)
                .filter_map(|el| {
                    let n = js_number(Some(el));
                    if !n.is_finite() {
                        return None;
                    }
                    let f = n.floor();
                    if f > 0.0 {
                        Some(f as i64)
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let max_test = match raw.get("maxTest") {
        Some(Value::Number(n)) => n
            .as_f64()
            .filter(|x| x.is_finite() && *x > 0.0)
            .map(|x| x.floor().min(10_000.0) as i64),
        _ => None,
    };
    let proof_required = raw.get("proofRequired") == Some(&Value::Bool(true));
    let proof = match existing {
        Some(ex) => ex.proof.clone(),
        None => raw
            .get("proof")
            .and_then(|p| serde_json::from_value::<Proof>(p.clone()).ok()),
    };
    Some(DayEntry {
        reps,
        sets,
        proof,
        extra_proof: existing.and_then(|e| e.extra_proof.clone()),
        proof_required,
        max_test,
        updated_at: Some(now_iso()),
    })
}

fn sanitize_proof(raw: &Value, at: Option<String>) -> Option<Proof> {
    if !raw.is_object() {
        return None;
    }
    let hash = raw.get("hash")?.as_str()?;
    let fingerprint = raw.get("fingerprint")?.as_str()?;
    if !is_valid_hash(hash) || !is_valid_fingerprint(fingerprint) {
        return None;
    }
    let ai_reps_f = js_number(raw.get("aiReps"));
    if !ai_reps_f.is_finite() {
        return None;
    }
    let ai_reps = ai_reps_f.floor();
    if ai_reps < MIN_AI_REPS as f64 || ai_reps > 200.0 {
        return None;
    }
    let duration_f = js_number(raw.get("durationMs"));
    if !duration_f.is_finite() {
        return None;
    }
    let duration_ms = duration_f.floor();
    if !(1000.0..=30_000.0).contains(&duration_ms) {
        return None;
    }
    let engine_raw = match raw.get("engine") {
        None | Some(Value::Null) => "mediapipe-pose".to_string(),
        Some(v) => vstr(Some(v)),
    };
    Some(Proof {
        hash: hash.to_string(),
        fingerprint: fingerprint.to_string(),
        ai_reps: ai_reps as i64,
        duration_ms: duration_ms as i64,
        engine: slice_chars(&engine_raw, 60),
        at: at.unwrap_or_else(now_iso),
        ai_verified: true,
    })
}

// ---------------------------------------------------------------------------
// D1 wrapper
// ---------------------------------------------------------------------------

fn js_str(s: &str) -> JsValue {
    JsValue::from_str(s)
}

fn js_opt(o: Option<&str>) -> JsValue {
    match o {
        Some(s) => JsValue::from_str(s),
        None => JsValue::NULL,
    }
}

fn js_i(n: i64) -> JsValue {
    JsValue::from_f64(n as f64)
}

struct Db(D1Database);

impl Db {
    fn stmt(&self, sql: &str, binds: &[JsValue]) -> Result<D1PreparedStatement, String> {
        let st = self.0.prepare(sql);
        if binds.is_empty() {
            Ok(st)
        } else {
            st.bind(binds).map_err(|e| format!("{e:?}"))
        }
    }

    async fn all<T: DeserializeOwned>(&self, sql: &str, binds: &[JsValue]) -> Result<Vec<T>, String> {
        let st = self.stmt(sql, binds)?;
        let res = st.all().await.map_err(|e| format!("{e:?}"))?;
        if !res.success() {
            return Err(res.error().unwrap_or_else(|| "D1 query failed".to_string()));
        }
        res.results::<T>().map_err(|e| format!("{e:?}"))
    }

    async fn first<T: DeserializeOwned>(&self, sql: &str, binds: &[JsValue]) -> Option<T> {
        let st = self.stmt(sql, binds).ok()?;
        st.first::<T>(None).await.ok().flatten()
    }

    async fn run(&self, sql: &str, binds: &[JsValue]) -> Result<D1Result, String> {
        let st = self.stmt(sql, binds)?;
        let res = st.run().await.map_err(|e| format!("{e:?}"))?;
        if res.success() {
            Ok(res)
        } else {
            Err(res.error().unwrap_or_else(|| "D1 query failed".to_string()))
        }
    }

    async fn exec(&self, sql: &str, binds: &[JsValue]) {
        if let Err(e) = self.run(sql, binds).await {
            console_warn!("D1: {e}");
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct UserRow {
    id: i64,
    email: String,
    username: String,
    display_name: String,
    password_hash: String,
}

#[derive(Deserialize)]
struct ChallengeRow {
    start_date: String,
    exercise_id: String,
    custom_exercise: Option<String>,
    proof_mode: i64,
    reminder_enabled: i64,
    reminder_time: String,
}

impl ChallengeRow {
    fn into_challenge(self) -> Challenge {
        Challenge {
            start_date: self.start_date,
            exercise_id: self.exercise_id,
            custom_exercise: self.custom_exercise,
            proof_mode: self.proof_mode != 0,
            reminder_enabled: self.reminder_enabled != 0,
            reminder_time: self.reminder_time,
        }
    }
}

#[derive(Deserialize)]
struct EntryRow {
    reps: i64,
    sets_json: String,
    proof_required: i64,
    proof_json: Option<String>,
    max_test: Option<i64>,
    updated_at: String,
    extra_proof_json: Option<String>,
}

impl EntryRow {
    fn into_entry(self) -> DayEntry {
        let sets: Vec<i64> = serde_json::from_str(&self.sets_json).unwrap_or_default();
        let proof: Option<Proof> = self
            .proof_json
            .and_then(|s| serde_json::from_str::<Proof>(&s).ok());
        let extra_proof: Option<Proof> = self
            .extra_proof_json
            .and_then(|s| serde_json::from_str::<Proof>(&s).ok());
        DayEntry {
            reps: self.reps,
            sets,
            proof,
            extra_proof,
            proof_required: self.proof_required != 0,
            max_test: self.max_test,
            updated_at: Some(self.updated_at),
        }
    }
}

#[derive(Deserialize)]
struct EntryWithDate {
    date: String,
    reps: i64,
    sets_json: String,
    proof_required: i64,
    proof_json: Option<String>,
    max_test: Option<i64>,
    updated_at: String,
    extra_proof_json: Option<String>,
}

#[derive(Deserialize)]
struct PairRow {
    requester_id: i64,
    addressee_id: i64,
}

#[derive(Deserialize)]
struct FriendReqRow {
    request_id: i64,
    id: i64,
    username: String,
    display_name: String,
}

#[derive(Deserialize)]
struct NudgeRow {
    id: i64,
    from_id: i64,
    username: String,
    display_name: String,
    day: String,
    created_at: String,
}

#[derive(Clone, Deserialize)]
struct ProofPair {
    hash: String,
    fingerprint: String,
}

#[allow(dead_code)]
#[derive(Deserialize)]
struct IdRow {
    id: i64,
}

#[derive(Deserialize)]
struct TokenRow {
    token: String,
}

#[derive(Deserialize)]
struct SnapRow {
    snapshot_json: String,
}

#[derive(Deserialize)]
struct ToIdRow {
    to_id: i64,
}

#[derive(Deserialize)]
struct UsernameRow {
    username: String,
}

#[derive(Deserialize)]
struct OidRow {
    user_id: i64,
}

#[derive(Deserialize)]
struct StateRow {
    provider: String,
    redirect: String,
    created_at: i64,
}

#[derive(Deserialize)]
struct TicketRow {
    user_id: i64,
    created_at: i64,
}

// ---------------------------------------------------------------------------
// Database helpers
// ---------------------------------------------------------------------------

async fn user_by_id(app: &App, id: i64) -> Option<UserRow> {
    app.db
        .first::<UserRow>(
            &format!("SELECT {USER_COLS} FROM users WHERE id = ?1"),
            &[js_i(id)],
        )
        .await
}

async fn user_by_login(app: &App, login: &str) -> Option<UserRow> {
    app.db
        .first::<UserRow>(
            &format!("SELECT {USER_COLS} FROM users WHERE email = ?1 OR username = ?1 LIMIT 1"),
            &[js_str(login)],
        )
        .await
}

fn public_user(row: &UserRow) -> Value {
    json!({
        "id": row.id,
        "email": row.email,
        "username": row.username,
        "displayName": row.display_name,
    })
}

async fn challenge_by_user(app: &App, user_id: i64) -> Option<Challenge> {
    app.db
        .first::<ChallengeRow>(
            "SELECT start_date, exercise_id, custom_exercise, proof_mode, reminder_enabled, reminder_time FROM challenges WHERE user_id = ?1",
            &[js_i(user_id)],
        )
        .await
        .map(|r| r.into_challenge())
}

async fn save_challenge(app: &App, user_id: i64, ch: &Challenge) {
    let now = now_iso();
    app.db
        .exec(
            "INSERT INTO challenges (user_id, start_date, exercise_id, custom_exercise, proof_mode, reminder_enabled, reminder_time, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(user_id) DO UPDATE SET
               start_date = excluded.start_date,
               exercise_id = excluded.exercise_id,
               custom_exercise = excluded.custom_exercise,
               proof_mode = excluded.proof_mode,
               reminder_enabled = excluded.reminder_enabled,
               reminder_time = excluded.reminder_time,
               updated_at = excluded.updated_at",
            &[
                js_i(user_id),
                js_str(&ch.start_date),
                js_str(&ch.exercise_id),
                js_opt(ch.custom_exercise.as_deref()),
                js_i(if ch.proof_mode { 1 } else { 0 }),
                js_i(if ch.reminder_enabled { 1 } else { 0 }),
                js_str(&ch.reminder_time),
                js_str(&now),
                js_str(&now),
            ],
        )
        .await;
}

async fn entry_by_date(app: &App, user_id: i64, date: &str) -> Option<DayEntry> {
    app.db
        .first::<EntryRow>(
            "SELECT reps, sets_json, proof_required, proof_json, max_test, updated_at, extra_proof_json FROM entries WHERE user_id = ?1 AND date = ?2",
            &[js_i(user_id), js_str(date)],
        )
        .await
        .map(|r| r.into_entry())
}

async fn entries_by_user(app: &App, user_id: i64) -> EntryMap {
    let mut map: EntryMap = BTreeMap::new();
    let rows = app
        .db
        .all::<EntryWithDate>(
            "SELECT date, reps, sets_json, proof_required, proof_json, max_test, updated_at, extra_proof_json FROM entries WHERE user_id = ?1 ORDER BY date",
            &[js_i(user_id)],
        )
        .await
        .unwrap_or_default();
    for r in rows {
        let entry = EntryRow {
            reps: r.reps,
            sets_json: r.sets_json,
            proof_required: r.proof_required,
            proof_json: r.proof_json,
            max_test: r.max_test,
            updated_at: r.updated_at,
            extra_proof_json: r.extra_proof_json,
        }
        .into_entry();
        map.insert(r.date, entry);
    }
    map
}

async fn upsert_entry(app: &App, user_id: i64, date: &str, entry: &DayEntry) {
    let proof_json = entry
        .proof
        .as_ref()
        .and_then(|p| serde_json::to_string(p).ok());
    let extra_json = entry
        .extra_proof
        .as_ref()
        .and_then(|p| serde_json::to_string(p).ok());
    let sets_json = serde_json::to_string(&entry.sets).unwrap_or_else(|_| "[]".to_string());
    let now = now_iso();
    app.db
        .exec(
            "INSERT INTO entries (user_id, date, reps, sets_json, proof_required, proof_json, max_test, updated_at, extra_proof_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(user_id, date) DO UPDATE SET
               reps = excluded.reps,
               sets_json = excluded.sets_json,
               proof_required = excluded.proof_required,
               proof_json = excluded.proof_json,
               max_test = excluded.max_test,
               updated_at = excluded.updated_at,
               extra_proof_json = excluded.extra_proof_json",
            &[
                js_i(user_id),
                js_str(date),
                js_i(entry.reps.max(0)),
                js_str(&sets_json),
                js_i(if entry.proof_required { 1 } else { 0 }),
                js_opt(proof_json.as_deref()),
                match entry.max_test {
                    Some(m) => js_i(m),
                    None => JsValue::NULL,
                },
                js_str(&now),
                js_opt(extra_json.as_deref()),
            ],
        )
        .await;
}

async fn unseen_nudges(app: &App, user_id: i64) -> Vec<Value> {
    let rows = app
        .db
        .all::<NudgeRow>(
            "SELECT n.id AS id, n.from_id AS from_id, u.username AS username, u.display_name AS display_name, n.day AS day, n.created_at AS created_at
             FROM nudges n JOIN users u ON u.id = n.from_id
             WHERE n.to_id = ?1 AND n.seen = 0 ORDER BY n.id DESC",
            &[js_i(user_id)],
        )
        .await
        .unwrap_or_default();
    rows.into_iter()
        .map(|r| {
            json!({
                "id": r.id,
                "fromId": r.from_id,
                "username": r.username,
                "displayName": r.display_name,
                "day": r.day,
                "createdAt": r.created_at,
            })
        })
        .collect()
}

async fn state_for(app: &App, uid: i64) -> Result<Value, ApiError> {
    let user = user_by_id(app, uid).await.ok_or_else(unauthorized)?;
    let challenge = challenge_by_user(app, uid).await;
    let entries = entries_by_user(app, uid).await;
    let nudges = unseen_nudges(app, uid).await;
    Ok(json!({
        "user": public_user(&user),
        "challenge": challenge,
        "entries": entries,
        "nudges": nudges,
    }))
}

fn with_token(state_val: Value, token: String) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("token".to_string(), Value::String(token));
    if let Value::Object(m) = state_val {
        for (k, v) in m {
            map.insert(k, v);
        }
    }
    Value::Object(map)
}

/// Imports local (solo) progress when a fresh challenge is saved. Shared by register + OAuth exchange.
async fn import_entries(app: &App, user_id: i64, ch: &Challenge, entries_val: &Value) {
    let Some(obj) = entries_val.as_object() else {
        return;
    };
    let mut all_proofs: Option<Vec<ProofPair>> = None;
    for (date, raw) in obj {
        if !is_valid_date_str(date) || day_number_for(&ch.start_date, date).is_none() {
            continue;
        }
        let Some(mut entry) = sanitize_entry(raw, None) else {
            continue;
        };
        let raw_proof = raw.get("proof");
        if raw_proof.map(is_truthy).unwrap_or(false) && entry.proof_required {
            let proof = raw_proof.and_then(|p| sanitize_proof(p, None));
            if let Some(proof) = proof {
                let proofs = match &all_proofs {
                    Some(list) => list,
                    None => {
                        let list = app
                            .db
                            .all::<ProofPair>("SELECT hash, fingerprint FROM proofs", &[])
                            .await
                            .unwrap_or_default();
                        all_proofs = Some(list);
                        all_proofs.as_ref().expect("just set")
                    }
                };
                let duplicate = proofs.iter().any(|p| {
                    p.hash == proof.hash || fingerprints_similar(&p.fingerprint, &proof.fingerprint)
                });
                if !duplicate {
                    app.db
                        .exec(
                            "INSERT INTO proofs (user_id, date, hash, fingerprint, ai_reps, duration_ms, engine, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                            &[
                                js_i(user_id),
                                js_str(date),
                                js_str(&proof.hash),
                                js_str(&proof.fingerprint),
                                js_i(proof.ai_reps),
                                js_i(proof.duration_ms),
                                js_str(&proof.engine),
                                js_str(&proof.at),
                            ],
                        )
                        .await;
                    entry.proof = Some(proof);
                } else {
                    entry.proof = None;
                }
            } else {
                entry.proof = None;
            }
        } else {
            entry.proof = None;
        }
        // Zusatz-Beweis (mehr Wiederholungen als das Tagesziel) aus lokalen Daten übernehmen.
        entry.extra_proof = None;
        if raw.get("extraProof").map(is_truthy).unwrap_or(false) {
            if let Some(proof) = raw.get("extraProof").and_then(|p| sanitize_proof(p, None)) {
                let known: Vec<ProofPair> = match &all_proofs {
                    Some(list) => list.clone(),
                    None => {
                        let list = app
                            .db
                            .all::<ProofPair>("SELECT hash, fingerprint FROM proofs", &[])
                            .await
                            .unwrap_or_default();
                        all_proofs = Some(list.clone());
                        list
                    }
                };
                let duplicate = known.iter().any(|p| {
                    p.hash == proof.hash || fingerprints_similar(&p.fingerprint, &proof.fingerprint)
                });
                if !duplicate {
                    app.db
                        .exec(
                            "INSERT INTO proofs (user_id, date, hash, fingerprint, ai_reps, duration_ms, engine, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                            &[
                                js_i(user_id),
                                js_str(date),
                                js_str(&proof.hash),
                                js_str(&proof.fingerprint),
                                js_i(proof.ai_reps),
                                js_i(proof.duration_ms),
                                js_str(&proof.engine),
                                js_str(&proof.at),
                            ],
                        )
                        .await;
                    if let Some(list) = all_proofs.as_mut() {
                        list.push(ProofPair { hash: proof.hash.clone(), fingerprint: proof.fingerprint.clone() });
                    }
                    entry.extra_proof = Some(proof);
                }
            }
        }
        upsert_entry(app, user_id, date, &entry).await;
    }
}

// ---------------------------------------------------------------------------
// Handlers: health + auth (email)
// ---------------------------------------------------------------------------

fn health() -> ApiResult {
    json_ok(json!({ "ok": true, "name": "Open Push-Up", "time": now_iso() }))
}

async fn auth_register(app: &App, body_val: Value) -> ApiResult {
    let email = vstr(body_val.get("email")).trim().to_lowercase();
    let username = normalize_username(body_val.get("username"));
    let display_name = slice_chars(vstr(body_val.get("displayName")).trim(), 30);
    let password = vstr(body_val.get("password"));

    if !validate_email(&email) {
        return Err(ApiError::new(
            400,
            "invalid_email",
            "Bitte gib eine gültige E-Mail-Adresse ein.",
        ));
    }
    if let Some(err) = validate_username(&username) {
        return Err(ApiError::new(400, "invalid_username", err));
    }
    if display_name.is_empty() {
        return Err(ApiError::new(400, "invalid_name", "Bitte gib einen Namen ein."));
    }
    if password.chars().count() < 8 {
        return Err(ApiError::new(
            400,
            "weak_password",
            "Das Passwort braucht mindestens 8 Zeichen.",
        ));
    }

    if user_by_login(app, &email)
        .await
        .map(|u| u.email == email)
        .unwrap_or(false)
    {
        return Err(ApiError::new(409, "email_taken", "Diese E-Mail ist schon registriert."));
    }
    if user_by_login(app, &username)
        .await
        .map(|u| u.username == username)
        .unwrap_or(false)
    {
        return Err(ApiError::new(409, "username_taken", "Dieser @Name ist schon vergeben."));
    }

    let hash = hash_password(&password);
    let now = now_iso();
    let binds = [
        js_str(&email),
        js_str(&username),
        js_str(&display_name),
        js_str(&hash),
        js_str(&now),
    ];
    let res = match app
        .db
        .run(
            "INSERT INTO users (email, username, display_name, password_hash, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            &binds,
        )
        .await
    {
        Ok(res) => res,
        Err(msg) => {
            if msg.contains("users.email") {
                return Err(ApiError::new(409, "email_taken", "Diese E-Mail ist schon registriert."));
            }
            if msg.contains("users.username") {
                return Err(ApiError::new(409, "username_taken", "Dieser @Name ist schon vergeben."));
            }
            console_error!("D1 insert user: {msg}");
            return Err(internal_error());
        }
    };
    let mut uid = res
        .meta()
        .ok()
        .flatten()
        .and_then(|m| m.last_row_id)
        .unwrap_or(0);
    if uid <= 0 {
        uid = user_by_login(app, &email).await.map(|u| u.id).unwrap_or(0);
    }
    if uid <= 0 {
        return Err(internal_error());
    }

    if let Some(ch) = sanitize_challenge(body_val.get("challenge").unwrap_or(&Value::Null)) {
        save_challenge(app, uid, &ch).await;
        if let Some(entries_val) = body_val.get("entries") {
            if entries_val.is_object() {
                import_entries(app, uid, &ch, entries_val).await;
            }
        }
    }

    let state_val = state_for(app, uid).await?;
    let token = sign_token(uid, &app.secret);
    json_status(201, with_token(state_val, token))
}

async fn auth_login(app: &App, body_val: Value) -> ApiResult {
    let login = vstr(body_val.get("login"))
        .trim()
        .to_lowercase()
        .trim_start_matches('@')
        .to_string();
    let password = vstr(body_val.get("password"));
    if login.is_empty() || password.is_empty() {
        return Err(ApiError::new(
            400,
            "invalid_input",
            "Bitte E-Mail oder @Name und Passwort eingeben.",
        ));
    }
    let invalid = || ApiError::new(401, "invalid_credentials", "E-Mail, @Name oder Passwort stimmt nicht.");
    let Some(row) = user_by_login(app, &login).await else {
        return Err(invalid());
    };
    if !check_password(&password, &row.password_hash) {
        return Err(invalid());
    }
    let state_val = state_for(app, row.id).await?;
    let token = sign_token(row.id, &app.secret);
    json_ok(with_token(state_val, token))
}

async fn get_state(app: &App, req: &Request) -> ApiResult {
    let uid = auth_uid(app, req).await?;
    json_ok(state_for(app, uid).await?)
}

// ---------------------------------------------------------------------------
// Handlers: challenge, profile, entries, proofs
// ---------------------------------------------------------------------------

async fn put_challenge(app: &App, req: &mut Request) -> ApiResult {
    let uid = auth_uid(app, req).await?;
    let body_val = parse_body(req).await?;
    let ch = sanitize_challenge(&body_val).ok_or_else(|| {
        ApiError::new(400, "invalid_challenge", "Die Challenge-Daten sind unvollständig.")
    })?;
    save_challenge(app, uid, &ch).await;
    json_ok(json!({ "challenge": ch }))
}

async fn patch_profile(app: &App, req: &mut Request) -> ApiResult {
    let uid = auth_uid(app, req).await?;
    let body_val = parse_body(req).await?;
    let display_name = slice_chars(vstr(body_val.get("displayName")).trim(), 30);
    if display_name.is_empty() {
        return Err(ApiError::new(400, "invalid_name", "Bitte gib einen Namen ein."));
    }
    app.db
        .exec(
            "UPDATE users SET display_name = ?1 WHERE id = ?2",
            &[js_str(&display_name), js_i(uid)],
        )
        .await;
    let Some(row) = user_by_id(app, uid).await else {
        return Err(unauthorized());
    };
    json_ok(json!({ "user": public_user(&row) }))
}

async fn put_entry(app: &App, date: &str, req: &mut Request) -> ApiResult {
    let uid = auth_uid(app, req).await?;
    let body_val = parse_body(req).await?;
    let Some(ch) = challenge_by_user(app, uid).await else {
        return Err(ApiError::new(409, "no_challenge", "Starte zuerst deine Challenge."));
    };
    if !is_valid_date_str(date) || day_number_for(&ch.start_date, date).is_none() {
        return Err(ApiError::new(
            400,
            "invalid_date",
            "Dieses Datum liegt außerhalb deiner Challenge.",
        ));
    }
    let existing = entry_by_date(app, uid, date).await;
    let Some(mut entry) = sanitize_entry(&body_val, existing.as_ref()) else {
        return Err(ApiError::new(400, "invalid_entry", "Der Eintrag ist ungültig."));
    };
    // A proof can only be attached through /api/proofs.
    entry.proof = existing.as_ref().and_then(|e| e.proof.clone());
    // Mehr Wiederholungen als das Tagesziel: KI muss mehr gesehen haben.
    let merged_target = day_number_for(&ch.start_date, date).unwrap_or(0) + entry_debt_before(app, uid, &ch, date).await;
    let extra = extra_proof_needed(&entry, merged_target);
    entry.extra_proof = existing
        .as_ref()
        .and_then(|e| e.extra_proof.clone())
        .filter(|p| p.ai_reps >= entry.reps)
        .filter(|_| extra && entry.proof_required);
    upsert_entry(app, uid, date, &entry).await;
    let needs_extra = extra && entry.extra_proof.is_none();
    let extra_needed = if needs_extra { entry.reps } else { 0 };
    let fresh = entry_by_date(app, uid, date).await;
    json_ok(json!({ "entry": fresh, "extraProof": needs_extra, "extraNeeded": extra_needed }))
}

/// Offene Wiederholungen (Schuld) vor `date`.
async fn entry_debt_before(app: &App, user_id: i64, ch: &Challenge, date: &str) -> i64 {
    let today = today_local();
    let all = entries_by_user(app, user_id).await;
    if date >= today.as_str() {
        if date == today.as_str() {
            return compute_ledger(ch, &all, &today).open_debt;
        }
        return 0;
    }
    let before = add_days(date, -1);
    compute_ledger(ch, &all, &before).open_debt
}

/// True, wenn mehr Wiederholungen als das Tagesziel eingetragen sind.
fn extra_proof_needed(entry: &DayEntry, target: i64) -> bool {
    entry.reps > target.max(0) && target > 0 && entry.reps > 0 && entry.proof_required
}

async fn post_proof(app: &App, req: &mut Request) -> ApiResult {
    let uid = auth_uid(app, req).await?;
    let body_val = parse_body(req).await?;
    let Some(ch) = challenge_by_user(app, uid).await else {
        return Err(ApiError::new(409, "no_challenge", "Starte zuerst deine Challenge."));
    };
    let date = vstr(body_val.get("date"));
    if !is_valid_date_str(&date) || day_number_for(&ch.start_date, &date).is_none() {
        return Err(ApiError::new(
            400,
            "invalid_date",
            "Dieses Datum liegt außerhalb deiner Challenge.",
        ));
    }
    let Some(proof) = sanitize_proof(&body_val, None) else {
        return Err(ApiError::new(
            400,
            "invalid_proof",
            "Der Beweis ist ungültig oder die KI hat zu wenige Wiederholungen erkannt.",
        ));
    };
    let existing = entry_by_date(app, uid, &date).await;
    let mut as_extra = false;
    if let Some(ex) = existing.as_ref() {
        // Ohne Hauptbeweis wird dieser Beweis der Hauptbeweis – auch wenn mehr als
        // das Tagesziel eingetragen ist. Erst danach braucht der Überschuss ein Zusatz-Video.
        if ex.proof.is_some() {
            let target = day_number_for(&ch.start_date, &date).unwrap_or(0) + entry_debt_before(app, uid, &ch, &date).await;
            let needs_extra = target > 0 && ex.reps > target;
            let extra_done = ex.extra_proof.as_ref().map(|p| p.ai_reps >= ex.reps).unwrap_or(false);
            if !needs_extra || extra_done {
                return Err(ApiError::new(409, "proof_exists", "Für diesen Tag gibt es schon einen Beweis."));
            }
            as_extra = true;
            if proof.ai_reps < ex.reps {
                return Err(ApiError::new(
                    400,
                    "invalid_proof",
                    &format!("Die KI hat nur {} Wiederholungen erkannt. Du hast {} eingetragen.", proof.ai_reps, ex.reps),
                ));
            }
        }
    }

    let proofs = app
        .db
        .all::<ProofPair>("SELECT hash, fingerprint FROM proofs", &[])
        .await
        .unwrap_or_default();
    if proofs.iter().any(|p| p.hash == proof.hash) {
        return Err(ApiError::new(
            409,
            "duplicate_video",
            "Dieses Video wurde schon einmal verwendet.",
        ));
    }
    if proofs
        .iter()
        .any(|p| fingerprints_similar(&p.fingerprint, &proof.fingerprint))
    {
        return Err(ApiError::new(
            409,
            "duplicate_video",
            "Dieses Video sieht einem schon verwendeten Video zu ähnlich.",
        ));
    }

    if let Err(msg) = app
        .db
        .run(
            "INSERT INTO proofs (user_id, date, hash, fingerprint, ai_reps, duration_ms, engine, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            &[
                js_i(uid),
                js_str(&date),
                js_str(&proof.hash),
                js_str(&proof.fingerprint),
                js_i(proof.ai_reps),
                js_i(proof.duration_ms),
                js_str(&proof.engine),
                js_str(&proof.at),
            ],
        )
        .await
    {
        if msg.contains("UNIQUE") {
            return Err(ApiError::new(
                409,
                "duplicate_video",
                "Dieses Video wurde schon einmal verwendet.",
            ));
        }
        console_error!("D1 insert proof: {msg}");
        return Err(internal_error());
    }

    let mut entry = existing.unwrap_or(DayEntry {
        reps: 0,
        sets: Vec::new(),
        proof: None,
        extra_proof: None,
        proof_required: true,
        max_test: None,
        updated_at: None,
    });
    if as_extra {
        entry.extra_proof = Some(proof);
    } else {
        entry.proof = Some(proof);
        entry.proof_required = true;
    }
    upsert_entry(app, uid, &date, &entry).await;
    let fresh = entry_by_date(app, uid, &date).await;
    json_ok(json!({ "entry": fresh, "asExtra": as_extra }))
}

// ---------------------------------------------------------------------------
// Handlers: friends + nudges
// ---------------------------------------------------------------------------

async fn friendship_accepted(app: &App, a: i64, b: i64) -> bool {
    app.db
        .first::<IdRow>(
            "SELECT id FROM friendships WHERE status = 'accepted' AND
             ((requester_id = ?1 AND addressee_id = ?2) OR (requester_id = ?3 AND addressee_id = ?4)) LIMIT 1",
            &[js_i(a), js_i(b), js_i(b), js_i(a)],
        )
        .await
        .is_some()
}

fn locale_key(s: &str) -> String {
    s.to_lowercase()
        .replace('ä', "a")
        .replace('ö', "o")
        .replace('ü', "u")
        .replace('ß', "ss")
}

fn locale_compare_de(a: &str, b: &str) -> std::cmp::Ordering {
    locale_key(a).cmp(&locale_key(b)).then_with(|| a.cmp(b))
}

async fn friend_request_rows(app: &App, sql: &str, uid: i64) -> Vec<Value> {
    let rows = app
        .db
        .all::<FriendReqRow>(sql, &[js_i(uid)])
        .await
        .unwrap_or_default();
    rows.into_iter()
        .map(|r| {
            json!({
                "requestId": r.request_id,
                "id": r.id,
                "username": r.username,
                "displayName": r.display_name,
            })
        })
        .collect()
}

async fn friends_payload(app: &App, uid: i64, today: &str) -> Result<Value, ApiError> {
    struct FriendRow {
        id: i64,
        username: String,
        display_name: String,
        summary: Option<FriendSummary>,
    }

    let pairs = app
        .db
        .all::<PairRow>(
            "SELECT requester_id, addressee_id FROM friendships WHERE status = 'accepted' AND (requester_id = ?1 OR addressee_id = ?1)",
            &[js_i(uid)],
        )
        .await
        .map_err(|e| {
            console_error!("D1 friendships: {e}");
            internal_error()
        })?;

    let mut friends: Vec<FriendRow> = Vec::new();
    for p in pairs {
        let other_id = if p.requester_id == uid {
            p.addressee_id
        } else {
            p.requester_id
        };
        let Some(u) = user_by_id(app, other_id).await else {
            continue;
        };
        let summary = match challenge_by_user(app, other_id).await {
            Some(ch) => {
                let entries = entries_by_user(app, other_id).await;
                Some(build_friend_summary(&ch, &entries, today))
            }
            None => None,
        };
        friends.push(FriendRow {
            id: u.id,
            username: u.username,
            display_name: u.display_name,
            summary,
        });
    }

    let week_ratio = |f: &FriendRow| -> f64 {
        match &f.summary {
            Some(s) if s.week_elapsed > 0 => s.week_done as f64 / s.week_elapsed as f64,
            _ => -1.0,
        }
    };
    let days_done = |f: &FriendRow| -> i64 { f.summary.as_ref().map(|s| s.days_done).unwrap_or(-1) };
    friends.sort_by(|a, b| {
        week_ratio(b)
            .partial_cmp(&week_ratio(a))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| days_done(b).cmp(&days_done(a)))
            .then_with(|| locale_compare_de(&a.display_name, &b.display_name))
    });

    let friends_json: Vec<Value> = friends
        .into_iter()
        .map(|f| {
            json!({
                "id": f.id,
                "username": f.username,
                "displayName": f.display_name,
                "summary": f.summary,
            })
        })
        .collect();

    let incoming = friend_request_rows(
        app,
        "SELECT f.id AS request_id, u.id AS id, u.username AS username, u.display_name AS display_name FROM friendships f JOIN users u ON u.id = f.requester_id WHERE f.addressee_id = ?1 AND f.status = 'pending' ORDER BY f.id DESC",
        uid,
    )
    .await;
    let outgoing = friend_request_rows(
        app,
        "SELECT f.id AS request_id, u.id AS id, u.username AS username, u.display_name AS display_name FROM friendships f JOIN users u ON u.id = f.addressee_id WHERE f.requester_id = ?1 AND f.status = 'pending' ORDER BY f.id DESC",
        uid,
    )
    .await;

    let sent_today = app
        .db
        .all::<ToIdRow>(
            "SELECT to_id FROM nudges WHERE from_id = ?1 AND day = ?2",
            &[js_i(uid), js_str(today)],
        )
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| r.to_id)
        .collect::<Vec<i64>>();

    let nudges = unseen_nudges(app, uid).await;
    Ok(json!({
        "friends": friends_json,
        "incoming": incoming,
        "outgoing": outgoing,
        "nudges": nudges,
        "sentToday": sent_today,
    }))
}

async fn get_friends(app: &App, req: &Request) -> ApiResult {
    let uid = auth_uid(app, req).await?;
    let today = get_today(req);
    json_ok(friends_payload(app, uid, &today).await?)
}

async fn friend_request(app: &App, req: &mut Request) -> ApiResult {
    let uid = auth_uid(app, req).await?;
    let body_val = parse_body(req).await?;
    let username = normalize_username(body_val.get("username"));
    if username.is_empty() {
        return Err(ApiError::new(400, "invalid_username", "Bitte gib einen @Name ein."));
    }
    let Some(target) = user_by_login(app, &username)
        .await
        .filter(|u| u.username == username)
    else {
        return Err(ApiError::new(
            404,
            "not_found",
            &format!("Kein Konto mit @{username} gefunden."),
        ));
    };
    if target.id == uid {
        return Err(ApiError::new(
            400,
            "self",
            "Du kannst dich nicht selbst hinzufügen.",
        ));
    }

    #[derive(Deserialize)]
    struct ExistingRow {
        id: i64,
        requester_id: i64,
        status: String,
    }
    let existing = app
        .db
        .first::<ExistingRow>(
            "SELECT id, requester_id, status FROM friendships WHERE (requester_id = ?1 AND addressee_id = ?2) OR (requester_id = ?3 AND addressee_id = ?4) LIMIT 1",
            &[js_i(uid), js_i(target.id), js_i(target.id), js_i(uid)],
        )
        .await;
    if let Some(ex) = existing {
        if ex.status == "accepted" {
            return Err(ApiError::new(409, "already_friends", "Ihr seid schon Freunde."));
        }
        if ex.requester_id == uid {
            return Err(ApiError::new(409, "already_sent", "Die Anfrage ist schon unterwegs."));
        }
        // The other person already asked us: accept directly.
        let now = now_iso();
        app.db
            .exec(
                "UPDATE friendships SET status = 'accepted', responded_at = ?1 WHERE id = ?2",
                &[js_str(&now), js_i(ex.id)],
            )
            .await;
        return json_ok(json!({ "ok": true, "status": "accepted" }));
    }

    let now = now_iso();
    if let Err(msg) = app
        .db
        .run(
            "INSERT INTO friendships (requester_id, addressee_id, status, created_at) VALUES (?1, ?2, 'pending', ?3)",
            &[js_i(uid), js_i(target.id), js_str(&now)],
        )
        .await
    {
        console_error!("D1 insert friendship: {msg}");
        return Err(internal_error());
    }
    json_status(201, json!({ "ok": true, "status": "pending" }))
}

async fn friend_respond(app: &App, req: &mut Request) -> ApiResult {
    let uid = auth_uid(app, req).await?;
    let body_val = parse_body(req).await?;
    let id_f = js_number(body_val.get("id"));
    if !id_f.is_finite() {
        return Err(ApiError::new(400, "invalid_input", "Anfrage nicht gefunden."));
    }
    let id = id_f as i64;
    let accept = body_val.get("accept") == Some(&Value::Bool(true));
    let exists = app
        .db
        .first::<IdRow>(
            "SELECT id FROM friendships WHERE id = ?1 AND addressee_id = ?2 AND status = 'pending' LIMIT 1",
            &[js_i(id), js_i(uid)],
        )
        .await
        .is_some();
    if !exists {
        return Err(ApiError::new(404, "not_found", "Diese Anfrage gibt es nicht mehr."));
    }
    if accept {
        let now = now_iso();
        app.db
            .exec(
                "UPDATE friendships SET status = 'accepted', responded_at = ?1 WHERE id = ?2",
                &[js_str(&now), js_i(id)],
            )
            .await;
    } else {
        app.db
            .exec("DELETE FROM friendships WHERE id = ?1", &[js_i(id)])
            .await;
    }
    json_ok(json!({ "ok": true }))
}

async fn friend_nudge(app: &App, id: &str, req: &Request) -> ApiResult {
    let uid = auth_uid(app, req).await?;
    let target_id = id.trim().parse::<i64>().ok();
    let Some(target_id) = target_id else {
        return Err(ApiError::new(403, "not_friends", "Du kannst nur Freunde anstupsen."));
    };
    if target_id == uid || !friendship_accepted(app, uid, target_id).await {
        return Err(ApiError::new(403, "not_friends", "Du kannst nur Freunde anstupsen."));
    }
    let day = get_today(req);
    let now = now_iso();
    if let Err(msg) = app
        .db
        .run(
            "INSERT INTO nudges (from_id, to_id, day, seen, created_at) VALUES (?1, ?2, ?3, 0, ?4)",
            &[js_i(uid), js_i(target_id), js_str(&day), js_str(&now)],
        )
        .await
    {
        if msg.contains("UNIQUE") {
            return Err(ApiError::new(409, "already_nudged", "Du hast heute schon angestupst."));
        }
        console_error!("D1 insert nudge: {msg}");
        return Err(internal_error());
    }
    json_status(201, json!({ "ok": true }))
}

async fn nudges_seen(app: &App, req: &mut Request) -> ApiResult {
    let uid = auth_uid(app, req).await?;
    let body_val = parse_body(req).await?;
    let ids: Option<Vec<i64>> = body_val.get("ids").and_then(|v| v.as_array()).map(|arr| {
        arr.iter()
            .filter_map(|el| {
                let n = js_number(Some(el));
                if n.is_finite() {
                    Some(n as i64)
                } else {
                    None
                }
            })
            .collect()
    });
    match ids {
        Some(list) if !list.is_empty() => {
            for id in list {
                app.db
                    .exec(
                        "UPDATE nudges SET seen = 1 WHERE id = ?1 AND to_id = ?2",
                        &[js_i(id), js_i(uid)],
                    )
                    .await;
            }
        }
        _ => {
            app.db
                .exec(
                    "UPDATE nudges SET seen = 1 WHERE to_id = ?1 AND seen = 0",
                    &[js_i(uid)],
                )
                .await;
        }
    }
    json_ok(json!({ "ok": true }))
}

async fn friend_delete(app: &App, id: &str, req: &Request) -> ApiResult {
    let uid = auth_uid(app, req).await?;
    let Some(other) = id.trim().parse::<i64>().ok() else {
        return Err(ApiError::new(400, "invalid_input", "Freund nicht gefunden."));
    };
    app.db
        .exec(
            "DELETE FROM friendships WHERE status = 'accepted' AND ((requester_id = ?1 AND addressee_id = ?2) OR (requester_id = ?3 AND addressee_id = ?4))",
            &[js_i(uid), js_i(other), js_i(other), js_i(uid)],
        )
        .await;
    json_ok(json!({ "ok": true }))
}

// ---------------------------------------------------------------------------
// Handlers: public proof card
// ---------------------------------------------------------------------------

async fn card_publish(app: &App, req: &Request) -> ApiResult {
    let uid = auth_uid(app, req).await?;
    let today = get_today(req);
    let Some(ch) = challenge_by_user(app, uid).await else {
        return Err(ApiError::new(409, "no_challenge", "Starte zuerst deine Challenge."));
    };
    let Some(user) = user_by_id(app, uid).await else {
        return Err(ApiError::new(409, "no_challenge", "Starte zuerst deine Challenge."));
    };
    let entries = entries_by_user(app, uid).await;
    let ledger = compute_ledger(&ch, &entries, &today);
    let exercise = exercise_for(&ch);
    let snapshot = json!({
        "v": 1,
        "displayName": user.display_name,
        "username": user.username,
        "exercise": exercise.name,
        "season": season_label(&ch.start_date),
        "startDate": ch.start_date,
        "issuedAt": now_iso(),
        "totalReps": ledger.total_reps,
        "yearGoal": YEAR_GOAL,
        "daysDone": ledger.days_done,
        "jokers": ledger.days_joker,
        "longestStreak": ledger.longest_streak,
        "currentStreak": ledger.current_streak,
        "verifiedDays": ledger.verified_days,
        "aiRepsTotal": ledger.ai_reps_total,
        "proofMode": ch.proof_mode,
        "percent": ((ledger.days_done as f64 / DAYS as f64) * 1000.0).round() / 10.0,
        "dayNumberToday": ledger.day_number_today,
    });
    let existing = app
        .db
        .first::<TokenRow>("SELECT token FROM cards WHERE user_id = ?1", &[js_i(uid)])
        .await;
    let token = existing.map(|r| r.token).unwrap_or_else(|| random_hex(12));
    let snapshot_json = serde_json::to_string(&snapshot).unwrap_or_else(|_| "{}".to_string());
    let now = now_iso();
    app.db
        .exec(
            "INSERT INTO cards (user_id, token, snapshot_json, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(user_id) DO UPDATE SET snapshot_json = excluded.snapshot_json, updated_at = excluded.updated_at",
            &[js_i(uid), js_str(&token), js_str(&snapshot_json), js_str(&now)],
        )
        .await;
    json_ok(json!({ "token": token, "snapshot": snapshot, "path": format!("/c/{token}") }))
}

async fn public_card(app: &App, token: &str) -> ApiResult {
    let Some(row) = app
        .db
        .first::<SnapRow>(
            "SELECT snapshot_json FROM cards WHERE token = ?1",
            &[js_str(token)],
        )
        .await
    else {
        return Err(ApiError::new(404, "not_found", "Diese Karte gibt es nicht."));
    };
    match serde_json::from_str::<Value>(&row.snapshot_json) {
        Ok(snapshot) => json_ok(json!({ "snapshot": snapshot })),
        Err(_) => Err(ApiError::new(500, "corrupt", "Die Karte konnte nicht gelesen werden.")),
    }
}

// ---------------------------------------------------------------------------
// OAuth (Google + GitHub)
// ---------------------------------------------------------------------------

fn is_known_provider(p: &str) -> bool {
    p == "google" || p == "github"
}

struct ProviderCreds {
    client_id: String,
    client_secret: String,
}

fn provider_creds(cfg: &Config, provider: &str) -> Result<ProviderCreds, ApiError> {
    if !is_known_provider(provider) {
        return Err(ApiError::new(404, "not_found", "Diesen Anmeldedienst gibt es nicht."));
    }
    let (id, secret) = if provider == "google" {
        (&cfg.google_client_id, &cfg.google_client_secret)
    } else {
        (&cfg.github_client_id, &cfg.github_client_secret)
    };
    match (id.as_deref(), secret.as_deref()) {
        (Some(id), Some(secret)) if !id.trim().is_empty() && !secret.trim().is_empty() => Ok(ProviderCreds {
            client_id: id.trim().to_string(),
            client_secret: secret.trim().to_string(),
        }),
        _ => {
            let display = if provider == "google" { "Google" } else { "GitHub" };
            let mut err = ApiError::new(
                503,
                "provider_not_configured",
                &format!("{display} ist auf diesem Server noch nicht eingerichtet."),
            );
            err.extra = Some(json!({ "provider": provider }));
            Err(err)
        }
    }
}

fn base_origin(cfg: &Config, req: &Request) -> String {
    cfg.public_url
        .clone()
        .map(|s| s.trim_end_matches('/').to_string())
        .or_else(|| request_origin(req))
        .unwrap_or_else(|| "http://localhost:3001".to_string())
}

/// Valid redirect targets for the OAuth flow: native app deep link, this worker's origin
/// (PUBLIC_URL or the request origin), configured ALLOWED_ORIGINS and local development origins.
fn is_allowed_redirect(candidate: &str, cfg: &Config, req_origin: Option<&str>) -> bool {
    let Ok(url) = url::Url::parse(candidate) else {
        return false;
    };
    let scheme = url.scheme();
    if scheme == NATIVE_REDIRECT_SCHEME {
        return url.host_str() == Some(NATIVE_REDIRECT_HOST)
            && url.username().is_empty()
            && url.password().is_none();
    }
    if scheme != "http" && scheme != "https" {
        return false;
    }
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    if host == "localhost" || host == "127.0.0.1" || host == "::1" {
        return true;
    }
    let cand_origin = url.origin().ascii_serialization();
    let mut allowed: Vec<String> = Vec::new();
    if let Some(pu) = &cfg.public_url {
        if let Ok(p) = url::Url::parse(pu) {
            allowed.push(p.origin().ascii_serialization());
        }
    }
    if let Some(ro) = req_origin {
        if let Ok(r) = url::Url::parse(ro) {
            allowed.push(r.origin().ascii_serialization());
        }
    }
    if let Some(list) = &cfg.allowed_origins {
        for o in list {
            if let Ok(parsed) = url::Url::parse(o) {
                allowed.push(parsed.origin().ascii_serialization());
            }
        }
    }
    allowed.iter().any(|a| *a == cand_origin)
}

fn query_string(pairs: &[(&str, &str)]) -> String {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs {
        ser.append_pair(k, v);
    }
    ser.finish()
}

fn with_query(base: &str, pairs: &[(&str, &str)]) -> String {
    let sep = if base.contains('?') { '&' } else { '?' };
    format!("{base}{sep}{}", query_string(pairs))
}

fn redirect_found(location: &str) -> ApiResult {
    let headers = Headers::new();
    match headers.set("location", location) {
        Ok(()) => Ok(Response::empty()
            .map_err(|_| internal_error())?
            .with_status(302)
            .with_headers(headers)),
        Err(_) => Err(ApiError::new(
            500,
            "server_error",
            "Weiterleitung konnte nicht erstellt werden.",
        )),
    }
}

fn oauth_callback_url(cfg: &Config, req: &Request, provider: &str) -> String {
    format!("{}/api/auth/oauth/{provider}/callback", base_origin(cfg, req))
}

fn sanitize_error_code(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(40)
        .collect();
    if cleaned.is_empty() {
        "provider_error".to_string()
    } else {
        cleaned
    }
}

fn auth_providers(app: &App) -> ApiResult {
    let cfg = &app.cfg;
    let google = provider_creds(cfg, "google").is_ok();
    let github = provider_creds(cfg, "github").is_ok();
    json_ok(json!({ "google": google, "github": github, "email": true }))
}

async fn oauth_start(app: &App, provider: &str, req: &Request) -> ApiResult {
    let cfg = &app.cfg;
    let creds = provider_creds(cfg, provider)?;
    let req_origin = request_origin(req);
    let base = base_origin(cfg, req);

    let params = query_params(req);
    let redirect = match q_get(&params, "redirect").map(|s| s.trim()).filter(|s| !s.is_empty()) {
        Some(r) => {
            if !is_allowed_redirect(r, cfg, req_origin.as_deref()) {
                return Err(ApiError::new(
                    400,
                    "invalid_redirect",
                    "Diese Weiterleitung ist nicht erlaubt.",
                ));
            }
            r.to_string()
        }
        None => format!("{base}/oauth-callback"),
    };

    let state_token = random_hex(24);
    let now = now_ms();
    // Housekeeping: drop stale states/tickets.
    app.db
        .exec(
            "DELETE FROM oauth_states WHERE created_at < ?1",
            &[js_i(now - 3_600_000)],
        )
        .await;
    app.db
        .exec(
            "DELETE FROM oauth_tickets WHERE created_at < ?1",
            &[js_i(now - 3_600_000)],
        )
        .await;
    if let Err(msg) = app
        .db
        .run(
            "INSERT INTO oauth_states (state, provider, redirect, created_at) VALUES (?1, ?2, ?3, ?4)",
            &[js_str(&state_token), js_str(provider), js_str(&redirect), js_i(now)],
        )
        .await
    {
        console_error!("D1 insert oauth_state: {msg}");
        return Err(internal_error());
    }

    let callback = oauth_callback_url(cfg, req, provider);
    let location = if provider == "google" {
        let qs = query_string(&[
            ("client_id", &creds.client_id),
            ("redirect_uri", &callback),
            ("response_type", "code"),
            ("scope", "openid email profile"),
            ("state", &state_token),
            ("prompt", "select_account"),
        ]);
        let sep = if cfg.google_auth_url.contains('?') { '&' } else { '?' };
        format!("{}{sep}{qs}", cfg.google_auth_url)
    } else {
        let qs = query_string(&[
            ("client_id", &creds.client_id),
            ("redirect_uri", &callback),
            ("scope", "read:user user:email"),
            ("state", &state_token),
        ]);
        let sep = if cfg.github_auth_url.contains('?') { '&' } else { '?' };
        format!("{}{sep}{qs}", cfg.github_auth_url)
    };
    redirect_found(&location)
}

struct OAuthIdentity {
    provider: String,
    provider_user_id: String,
    email: String,
    name: Option<String>,
    login: Option<String>,
}

enum IdentityError {
    /// Error code for `oauth_error=...`.
    Code(&'static str),
}

/// Outbound form POST with `Accept: application/json` (OAuth token endpoints).
async fn http_form_post(url: &str, form: &[(&str, &str)], user_agent: Option<&str>) -> Result<(u16, String), ()> {
    let body = query_string(form);
    let headers = Headers::new();
    headers.set("accept", "application/json").map_err(|_| ())?;
    headers
        .set("content-type", "application/x-www-form-urlencoded")
        .map_err(|_| ())?;
    if let Some(ua) = user_agent {
        headers.set("user-agent", ua).map_err(|_| ())?;
    }
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(JsValue::from_str(&body)));
    let request = Request::new_with_init(url, &init).map_err(|_| ())?;
    let mut resp = Fetch::Request(request).send().await.map_err(|_| ())?;
    let status = resp.status_code();
    let text = resp.text().await.map_err(|_| ())?;
    Ok((status, text))
}

/// Outbound GET with bearer token and custom `Accept` header (OAuth user APIs).
async fn http_get(url: &str, access_token: &str, accept: &str, user_agent: Option<&str>) -> Result<(u16, String), ()> {
    let headers = Headers::new();
    headers.set("accept", accept).map_err(|_| ())?;
    headers
        .set("authorization", &format!("Bearer {access_token}"))
        .map_err(|_| ())?;
    if let Some(ua) = user_agent {
        headers.set("user-agent", ua).map_err(|_| ())?;
    }
    let mut init = RequestInit::new();
    init.with_method(Method::Get).with_headers(headers);
    let request = Request::new_with_init(url, &init).map_err(|_| ())?;
    let mut resp = Fetch::Request(request).send().await.map_err(|_| ())?;
    let status = resp.status_code();
    let text = resp.text().await.map_err(|_| ())?;
    Ok((status, text))
}

async fn fetch_google_identity(
    app: &App,
    creds: &ProviderCreds,
    code: &str,
    callback: &str,
) -> Result<OAuthIdentity, IdentityError> {
    let cfg = &app.cfg;
    let form = [
        ("client_id", creds.client_id.as_str()),
        ("client_secret", creds.client_secret.as_str()),
        ("code", code),
        ("grant_type", "authorization_code"),
        ("redirect_uri", callback),
    ];
    let (status, text) = http_form_post(&cfg.google_token_url, &form, None)
        .await
        .map_err(|_| IdentityError::Code("provider_unreachable"))?;
    if !(200..300).contains(&status) {
        return Err(IdentityError::Code("provider_error"));
    }
    let tok: Value = serde_json::from_str(&text).map_err(|_| IdentityError::Code("provider_error"))?;
    let access = tok
        .get("access_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or(IdentityError::Code("provider_error"))?;

    let (ui_status, ui_text) = http_get(&cfg.google_userinfo_url, access, "application/json", None)
        .await
        .map_err(|_| IdentityError::Code("provider_unreachable"))?;
    if !(200..300).contains(&ui_status) {
        return Err(IdentityError::Code("provider_error"));
    }
    let ui: Value =
        serde_json::from_str(&ui_text).map_err(|_| IdentityError::Code("provider_error"))?;

    let provider_user_id = match ui.get("sub") {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => return Err(IdentityError::Code("provider_error")),
    };
    let verified = match ui.get("email_verified") {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s == "true",
        _ => false,
    };
    let email = ui
        .get("email")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_lowercase())
        .filter(|s| validate_email(s));
    let Some(email) = email.filter(|_| verified) else {
        return Err(IdentityError::Code("email_unavailable"));
    };
    let name = ui
        .get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Ok(OAuthIdentity {
        provider: "google".to_string(),
        provider_user_id,
        email,
        name,
        login: None,
    })
}

async fn fetch_github_identity(
    app: &App,
    creds: &ProviderCreds,
    code: &str,
    callback: &str,
) -> Result<OAuthIdentity, IdentityError> {
    let cfg = &app.cfg;
    let form = [
        ("client_id", creds.client_id.as_str()),
        ("client_secret", creds.client_secret.as_str()),
        ("code", code),
        ("redirect_uri", callback),
    ];
    let (status, text) = http_form_post(&cfg.github_token_url, &form, Some("Open-Push-Up"))
        .await
        .map_err(|_| IdentityError::Code("provider_unreachable"))?;
    if !(200..300).contains(&status) {
        return Err(IdentityError::Code("provider_error"));
    }
    let tok: Value = serde_json::from_str(&text).map_err(|_| IdentityError::Code("provider_error"))?;
    if tok.get("error").map(|v| !v.is_null()).unwrap_or(false) {
        return Err(IdentityError::Code("provider_error"));
    }
    let access = tok
        .get("access_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or(IdentityError::Code("provider_error"))?;

    let api = cfg.github_api_url.trim_end_matches('/');
    let (ui_status, ui_text) = http_get(
        &format!("{api}/user"),
        access,
        "application/vnd.github+json",
        Some("Open-Push-Up"),
    )
    .await
    .map_err(|_| IdentityError::Code("provider_unreachable"))?;
    if !(200..300).contains(&ui_status) {
        return Err(IdentityError::Code("provider_error"));
    }
    let ui: Value =
        serde_json::from_str(&ui_text).map_err(|_| IdentityError::Code("provider_error"))?;
    let provider_user_id = match ui.get("id") {
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        _ => return Err(IdentityError::Code("provider_error")),
    };
    let login = ui
        .get("login")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let name = ui
        .get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    // GitHub may hide the email on /user -> ask /user/emails for a verified address.
    let mut email: Option<String> = ui
        .get("email")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_lowercase())
        .filter(|s| validate_email(s));
    if email.is_none() {
        if let Ok((em_status, em_text)) = http_get(
            &format!("{api}/user/emails"),
            access,
            "application/vnd.github+json",
            Some("Open-Push-Up"),
        )
        .await
        {
            if (200..300).contains(&em_status) {
                if let Ok(Value::Array(list)) = serde_json::from_str::<Value>(&em_text) {
                    let is_verified = |e: &Value| e.get("verified") == Some(&Value::Bool(true));
                    let pick = list
                        .iter()
                        .find(|e| is_verified(e) && e.get("primary") == Some(&Value::Bool(true)))
                        .or_else(|| list.iter().find(|e| is_verified(e)));
                    email = pick
                        .and_then(|e| e.get("email"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_lowercase())
                        .filter(|s| validate_email(s));
                }
            }
        }
    }
    let Some(email) = email else {
        return Err(IdentityError::Code("email_unavailable"));
    };
    Ok(OAuthIdentity {
        provider: "github".to_string(),
        provider_user_id,
        email,
        name,
        login,
    })
}

async fn derive_username(app: &App, base: &str) -> String {
    let mut cleaned: String = base
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(16)
        .collect();
    if cleaned.len() < 3 {
        cleaned.push_str("_user");
    }
    let mut cleaned = cleaned.chars().take(16).collect::<String>();
    if cleaned.len() < 3 {
        cleaned = "sportler".to_string();
    }
    // One query for all usernames that start with the base (the base is [a-z0-9_] only).
    let taken: HashSet<String> = app
        .db
        .all::<UsernameRow>(
            "SELECT username FROM users WHERE username LIKE ?1",
            &[js_str(&format!("{cleaned}%"))],
        )
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| r.username)
        .collect();
    if !taken.contains(&cleaned) {
        return cleaned;
    }
    for i in 1..2000 {
        let suffix = i.to_string();
        let keep = 20usize.saturating_sub(suffix.len());
        let mut cand: String = cleaned.chars().take(keep).collect();
        cand.push_str(&suffix);
        if cand.len() < 3 {
            cand = format!("user{cand}");
        }
        if !taken.contains(&cand) {
            return cand;
        }
    }
    format!("user{}", &random_hex(4)[..6])
}

async fn login_or_create_oauth_user(app: &App, id: &OAuthIdentity) -> Result<i64, &'static str> {
    // 1. Known OAuth identity -> log in.
    if let Some(oid) = app
        .db
        .first::<OidRow>(
            "SELECT user_id FROM oauth_identities WHERE provider = ?1 AND provider_user_id = ?2",
            &[js_str(&id.provider), js_str(&id.provider_user_id)],
        )
        .await
    {
        if user_by_id(app, oid.user_id).await.is_some() {
            return Ok(oid.user_id);
        }
        app.db
            .exec(
                "DELETE FROM oauth_identities WHERE provider = ?1 AND provider_user_id = ?2",
                &[js_str(&id.provider), js_str(&id.provider_user_id)],
            )
            .await;
    }
    let now = now_iso();
    // 2. Existing email account -> link.
    if let Some(user) = user_by_login(app, &id.email)
        .await
        .filter(|u| u.email == id.email)
    {
        app.db
            .exec(
                "INSERT OR IGNORE INTO oauth_identities (provider, provider_user_id, user_id, email, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                &[
                    js_str(&id.provider),
                    js_str(&id.provider_user_id),
                    js_i(user.id),
                    js_str(&id.email),
                    js_str(&now),
                ],
            )
            .await;
        return Ok(user.id);
    }
    // 3. New account with a verified email and an unusable random password.
    let base = id
        .login
        .clone()
        .or_else(|| id.name.clone())
        .unwrap_or_else(|| id.email.split('@').next().unwrap_or("sportler").to_string());
    let username = derive_username(app, &base).await;
    let raw_name = id
        .name
        .clone()
        .or_else(|| id.login.clone())
        .unwrap_or_else(|| id.email.split('@').next().unwrap_or("Sportler").to_string());
    let display_name = slice_chars(raw_name.trim(), 30);
    let display_name = if display_name.is_empty() {
        "Sportler".to_string()
    } else {
        display_name
    };
    let random_pw = random_hex(32);
    let hash = hash_password(&random_pw);
    let res = app
        .db
        .run(
            "INSERT INTO users (email, username, display_name, password_hash, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            &[
                js_str(&id.email),
                js_str(&username),
                js_str(&display_name),
                js_str(&hash),
                js_str(&now),
            ],
        )
        .await
        .map_err(|_| "server_error")?;
    let mut uid = res
        .meta()
        .ok()
        .flatten()
        .and_then(|m| m.last_row_id)
        .unwrap_or(0);
    if uid <= 0 {
        uid = user_by_login(app, &id.email)
            .await
            .map(|u| u.id)
            .unwrap_or(0);
    }
    if uid <= 0 {
        return Err("server_error");
    }
    app.db
        .run(
            "INSERT OR REPLACE INTO oauth_identities (provider, provider_user_id, user_id, email, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            &[
                js_str(&id.provider),
                js_str(&id.provider_user_id),
                js_i(uid),
                js_str(&id.email),
                js_str(&now),
            ],
        )
        .await
        .map_err(|_| "server_error")?;
    Ok(uid)
}

async fn oauth_callback(app: &App, provider: &str, req: &Request) -> ApiResult {
    if !is_known_provider(provider) {
        return Err(ApiError::new(404, "not_found", "Diesen Anmeldedienst gibt es nicht."));
    }
    let params = query_params(req);
    let Some(state_token) = q_get(&params, "state").map(|s| s.to_string()).filter(|s| !s.is_empty()) else {
        return Err(ApiError::new(
            400,
            "invalid_state",
            "Der Anmeldezustand ist ungültig oder abgelaufen.",
        ));
    };
    let stored = app
        .db
        .first::<StateRow>(
            "SELECT provider, redirect, created_at FROM oauth_states WHERE state = ?1",
            &[js_str(&state_token)],
        )
        .await;
    // Single-use: remove the state no matter what happens next.
    app.db
        .exec(
            "DELETE FROM oauth_states WHERE state = ?1",
            &[js_str(&state_token)],
        )
        .await;
    let Some(stored) = stored else {
        return Err(ApiError::new(
            400,
            "invalid_state",
            "Der Anmeldezustand ist ungültig oder abgelaufen.",
        ));
    };
    if now_ms() - stored.created_at > STATE_TTL_MS || stored.provider != provider {
        return Err(ApiError::new(
            400,
            "invalid_state",
            "Der Anmeldezustand ist ungültig oder abgelaufen.",
        ));
    }
    let redirect = stored.redirect;

    // Provider sent an error (e.g. user pressed "cancel").
    if let Some(err) = q_get(&params, "error") {
        let code = sanitize_error_code(err);
        return redirect_found(&with_query(&redirect, &[("oauth_error", &code)]));
    }
    let Some(code) = q_get(&params, "code").map(|s| s.to_string()).filter(|s| !s.is_empty()) else {
        return redirect_found(&with_query(&redirect, &[("oauth_error", "missing_code")]));
    };

    let cfg = app.cfg.clone();
    let Ok(creds) = provider_creds(&cfg, provider) else {
        return redirect_found(&with_query(&redirect, &[("oauth_error", "provider_not_configured")]));
    };
    let callback = oauth_callback_url(&cfg, req, provider);
    let identity = if provider == "google" {
        fetch_google_identity(app, &creds, &code, &callback).await
    } else {
        fetch_github_identity(app, &creds, &code, &callback).await
    };
    let identity = match identity {
        Ok(id) => id,
        Err(IdentityError::Code(err)) => {
            return redirect_found(&with_query(&redirect, &[("oauth_error", err)]));
        }
    };

    match login_or_create_oauth_user(app, &identity).await {
        Ok(uid) => {
            let ticket = random_hex(24);
            let now = now_ms();
            app.db
                .exec(
                    "DELETE FROM oauth_tickets WHERE created_at < ?1",
                    &[js_i(now - 3_600_000)],
                )
                .await;
            app.db
                .exec(
                    "INSERT INTO oauth_tickets (code, user_id, created_at) VALUES (?1, ?2, ?3)",
                    &[js_str(&ticket), js_i(uid), js_i(now)],
                )
                .await;
            redirect_found(&with_query(
                &redirect,
                &[("oauth_code", &ticket), ("provider", provider)],
            ))
        }
        Err(err) => redirect_found(&with_query(&redirect, &[("oauth_error", err)])),
    }
}

async fn oauth_exchange(app: &App, body_val: Value) -> ApiResult {
    let code = vstr(body_val.get("code")).trim().to_string();
    let invalid_code = || ApiError::new(400, "invalid_code", "Der Anmeldecode ist ungültig oder abgelaufen.");

    if code.is_empty() {
        return Err(invalid_code());
    }
    let row = app
        .db
        .first::<TicketRow>(
            "SELECT user_id, created_at FROM oauth_tickets WHERE code = ?1",
            &[js_str(&code)],
        )
        .await;
    let Some(row) = row else {
        return Err(invalid_code());
    };
    app.db
        .exec("DELETE FROM oauth_tickets WHERE code = ?1", &[js_str(&code)])
        .await;
    if now_ms() - row.created_at > TICKET_TTL_MS || user_by_id(app, row.user_id).await.is_none() {
        return Err(invalid_code());
    }
    let uid = row.user_id;

    // Optional display name (e.g. chosen in the app before signing in).
    if let Some(name_val) = body_val.get("displayName") {
        let dn = slice_chars(vstr(Some(name_val)).trim(), 30);
        if !dn.is_empty() {
            app.db
                .exec(
                    "UPDATE users SET display_name = ?1 WHERE id = ?2",
                    &[js_str(&dn), js_i(uid)],
                )
                .await;
        }
    }
    // Import local progress only when the account has no challenge yet.
    if challenge_by_user(app, uid).await.is_none() {
        if let Some(ch) = sanitize_challenge(body_val.get("challenge").unwrap_or(&Value::Null)) {
            save_challenge(app, uid, &ch).await;
            if let Some(entries_val) = body_val.get("entries") {
                if entries_val.is_object() {
                    import_entries(app, uid, &ch, entries_val).await;
                }
            }
        }
    }

    let state_val = state_for(app, uid).await?;
    let token = sign_token(uid, &app.secret);
    json_ok(with_token(state_val, token))
}

// ---------------------------------------------------------------------------
// Router + entry point
// ---------------------------------------------------------------------------

async fn dispatch(req: &mut Request, app: &App) -> ApiResult {
    let method = {
        let m = req.method();
        AsRef::<str>::as_ref(&m).to_ascii_uppercase()
    };
    let path = req.path();
    let segs: Vec<&str> = path.trim_matches('/').split('/').collect();
    let m = method.as_str();
    let not_found = || ApiError::new(404, "not_found", "Nicht gefunden.");

    match (m, segs.as_slice()) {
        ("GET", ["api", "health"]) => health(),
        ("GET", ["api", "auth", "providers"]) => auth_providers(app),
        ("POST", ["api", "auth", "register"]) => {
            let body = parse_body(req).await?;
            auth_register(app, body).await
        }
        ("POST", ["api", "auth", "login"]) => {
            let body = parse_body(req).await?;
            auth_login(app, body).await
        }
        ("POST", ["api", "auth", "oauth", "exchange"]) => {
            let body = parse_body(req).await?;
            oauth_exchange(app, body).await
        }
        ("GET", ["api", "auth", "oauth", provider, "start"]) => oauth_start(app, provider, req).await,
        ("GET", ["api", "auth", "oauth", provider, "callback"]) => oauth_callback(app, provider, req).await,
        ("GET", ["api", "state"]) => get_state(app, req).await,
        ("PUT", ["api", "challenge"]) => put_challenge(app, req).await,
        ("PATCH", ["api", "profile"]) => patch_profile(app, req).await,
        ("PUT", ["api", "entries", date]) => put_entry(app, date, req).await,
        ("POST", ["api", "proofs"]) => post_proof(app, req).await,
        ("GET", ["api", "friends"]) => get_friends(app, req).await,
        ("POST", ["api", "friends", "request"]) => friend_request(app, req).await,
        ("POST", ["api", "friends", "respond"]) => friend_respond(app, req).await,
        ("DELETE", ["api", "friends", id]) => friend_delete(app, id, req).await,
        ("POST", ["api", "friends", id, "nudge"]) => friend_nudge(app, id, req).await,
        ("POST", ["api", "nudges", "seen"]) => nudges_seen(app, req).await,
        ("POST", ["api", "card", "publish"]) => card_publish(app, req).await,
        ("GET", ["api", "public", "card", token]) => public_card(app, token).await,
        _ => Err(not_found()),
    }
}

fn apply_cors(resp: &mut Response, cfg: &Config, origin: Option<&str>) {
    let headers = resp.headers_mut();
    match &cfg.allowed_origins {
        Some(list) if !list.is_empty() => {
            if let Some(o) = origin {
                if list.iter().any(|x| x == o) {
                    let _ = headers.set("access-control-allow-origin", o);
                    let _ = headers.set("vary", "Origin");
                }
            }
        }
        _ => {
            let _ = headers.set("access-control-allow-origin", "*");
        }
    }
}

#[event(fetch)]
pub async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let origin = req.headers().get("origin").ok().flatten();
    let cfg = Config::from_env(&env);
    let method = {
        let m = req.method();
        AsRef::<str>::as_ref(&m).to_ascii_uppercase()
    };
    let path = req.path();
    let mut req = req;

    let mut resp = if path.starts_with("/assets/") && method != "OPTIONS" {
        // JavaScript, CSS und WASM direkt ausliefern. Cloudflares "single-page-application"-Modus
        // würde fehlende Dateien sonst mit index.html (text/html) beantworten.
        // Der ASSETS-Binding wird hier direkt per fetch_request angesprochen.
        let assets = env.assets("ASSETS");
        match assets {
            Ok(assets) => match assets.fetch_request(req).await {
                Ok(a) => a,
                Err(_) => ApiError::new(404, "not_found", "Nicht gefunden.").into_response(),
            },
            Err(_) => ApiError::new(404, "not_found", "Nicht gefunden.").into_response(),
        }
    } else if method == "OPTIONS" {
        let headers = Headers::new();
        let _ = headers.set(
            "access-control-allow-methods",
            "GET, POST, PUT, PATCH, DELETE, OPTIONS",
        );
        let requested = req
            .headers()
            .get("access-control-request-headers")
            .ok()
            .flatten()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "*".to_string());
        let _ = headers.set("access-control-allow-headers", &requested);
        let _ = headers.set("access-control-max-age", "86400");
        Response::empty()?.with_status(204).with_headers(headers)
    } else {
        let secret = env_var(&env, "AUTH_SECRET").unwrap_or_else(|| {
            console_warn!("AUTH_SECRET ist nicht gesetzt. Bitte `wrangler secret put AUTH_SECRET` ausführen.");
            "open-push-up-dev-secret".to_string()
        });
        let app = App {
            db: Db(env.d1("DB")?),
            cfg: cfg.clone(),
            secret,
        };
        match dispatch(&mut req, &app).await {
            Ok(r) => r,
            Err(e) => e.into_response(),
        }
    };
    apply_cors(&mut resp, &cfg, origin.as_deref());
    Ok(resp)
}
