//! opu-server — Open Push-Up backend in Rust.
//!
//! REST API (axum 0.8 + SQLite via rusqlite), email/password accounts, Google & GitHub OAuth,
//! friends, nudges, AI video proofs (hashes/fingerprints only), proof cards and static serving of
//! the web app (Leptos/WASM build in `dist/`).

use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path as AxPath, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use base64::Engine as _;
use hmac::{Hmac, Mac};
use opu_core::{
    add_days, build_friend_summary, compute_ledger, day_number_for, exercise_for, fingerprints_similar,
    is_valid_date_str, is_valid_fingerprint, is_valid_hash, season_label, Challenge, DayEntry,
    EntryMap, FriendSummary, Proof, DAYS, DEFAULT_REMINDER_TIME, EXERCISE_IDS, MIN_AI_REPS,
    MAX_DAILY_REPS, YEAR_GOAL,
};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use sha2::Sha256;
use std::collections::{BTreeMap, HashMap};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use subtle::ConstantTimeEq;
use tower_http::cors::{AllowOrigin, Any, CorsLayer};

type HmacSha256 = Hmac<Sha256>;
type ApiResult = Result<Response, ApiError>;

const STATE_TTL_MS: i64 = 10 * 60 * 1000;
const TICKET_TTL_MS: i64 = 2 * 60 * 1000;
const NATIVE_REDIRECT_SCHEME: &str = "de.openpushup.app";
const NATIVE_REDIRECT_HOST: &str = "oauth-callback";

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

/// Server configuration. `Config::from_env()` reads the environment; tests build it directly.
#[derive(Clone, Debug)]
pub struct Config {
    /// Directory for `openpushup.db`, `secret.key` (default: `server/data`).
    pub data_dir: PathBuf,
    /// Directory with the built web app (`index.html`, assets) (default: `dist`).
    pub dist_dir: PathBuf,
    /// Public base URL of this server, e.g. `https://pushup.example.org` (no trailing slash).
    /// Used for OAuth callback URLs and default redirects; falls back to the request origin.
    pub public_url: Option<String>,
    /// Comma-separated list of allowed CORS origins. `None`/empty = reflect any origin.
    pub allowed_origins: Option<Vec<String>>,
    pub google_client_id: Option<String>,
    pub google_client_secret: Option<String>,
    pub github_client_id: Option<String>,
    pub github_client_secret: Option<String>,
    // Provider endpoints (overridable for tests via env).
    pub google_auth_url: String,
    pub google_token_url: String,
    pub google_userinfo_url: String,
    pub github_auth_url: String,
    pub github_token_url: String,
    pub github_api_url: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            data_dir: PathBuf::from("server/data"),
            dist_dir: PathBuf::from("dist"),
            public_url: None,
            allowed_origins: None,
            google_client_id: None,
            google_client_secret: None,
            github_client_id: None,
            github_client_secret: None,
            google_auth_url: "https://accounts.google.com/o/oauth2/v2/auth".to_string(),
            google_token_url: "https://oauth2.googleapis.com/token".to_string(),
            google_userinfo_url: "https://openidconnect.googleapis.com/v1/userinfo".to_string(),
            github_auth_url: "https://github.com/login/oauth/authorize".to_string(),
            github_token_url: "https://github.com/login/oauth/access_token".to_string(),
            github_api_url: "https://api.github.com".to_string(),
        }
    }
}

fn env_nonempty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

impl Config {
    /// Reads DATA_DIR, OPU_DIST_DIR/DIST_DIR, PUBLIC_URL, ALLOWED_ORIGINS,
    /// GOOGLE_CLIENT_ID/SECRET, GITHUB_CLIENT_ID/SECRET and the optional provider URL overrides
    /// GOOGLE_AUTH_URL, GOOGLE_TOKEN_URL, GOOGLE_USERINFO_URL, GITHUB_AUTH_URL, GITHUB_TOKEN_URL,
    /// GITHUB_API_URL from the environment.
    pub fn from_env() -> Config {
        let mut cfg = Config::default();
        if let Some(v) = env_nonempty("DATA_DIR") {
            cfg.data_dir = PathBuf::from(v);
        }
        if let Some(v) = env_nonempty("OPU_DIST_DIR").or_else(|| env_nonempty("DIST_DIR")) {
            cfg.dist_dir = PathBuf::from(v);
        }
        cfg.public_url = env_nonempty("PUBLIC_URL").map(|s| s.trim_end_matches('/').to_string());
        cfg.allowed_origins = env_nonempty("ALLOWED_ORIGINS")
            .map(|s| {
                s.split(',')
                    .map(|x| x.trim().trim_end_matches('/').to_string())
                    .filter(|x| !x.is_empty())
                    .collect::<Vec<_>>()
            })
            .filter(|v| !v.is_empty());
        cfg.google_client_id = env_nonempty("GOOGLE_CLIENT_ID");
        cfg.google_client_secret = env_nonempty("GOOGLE_CLIENT_SECRET");
        cfg.github_client_id = env_nonempty("GITHUB_CLIENT_ID");
        cfg.github_client_secret = env_nonempty("GITHUB_CLIENT_SECRET");
        if let Some(v) = env_nonempty("GOOGLE_AUTH_URL") {
            cfg.google_auth_url = v;
        }
        if let Some(v) = env_nonempty("GOOGLE_TOKEN_URL") {
            cfg.google_token_url = v;
        }
        if let Some(v) = env_nonempty("GOOGLE_USERINFO_URL") {
            cfg.google_userinfo_url = v;
        }
        if let Some(v) = env_nonempty("GITHUB_AUTH_URL") {
            cfg.github_auth_url = v;
        }
        if let Some(v) = env_nonempty("GITHUB_TOKEN_URL") {
            cfg.github_token_url = v;
        }
        if let Some(v) = env_nonempty("GITHUB_API_URL") {
            cfg.github_api_url = v.trim_end_matches('/').to_string();
        }
        cfg
    }
}

#[derive(Clone)]
struct AppState {
    db: Arc<Mutex<Connection>>,
    secret: Arc<String>,
    config: Arc<Config>,
    http: reqwest::Client,
}

fn lock_db(state: &AppState) -> MutexGuard<'_, Connection> {
    state.db.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

struct ApiError {
    status: StatusCode,
    code: String,
    message: String,
    extra: Option<Value>,
}

impl ApiError {
    fn new(status: u16, code: &str, message: &str) -> ApiError {
        ApiError {
            status: StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            code: code.to_string(),
            message: message.to_string(),
            extra: None,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut body = serde_json::Map::new();
        body.insert("error".to_string(), Value::String(self.code));
        body.insert("message".to_string(), Value::String(self.message));
        if let Some(Value::Object(extra)) = self.extra {
            for (k, v) in extra {
                body.insert(k, v);
            }
        }
        (self.status, Json(Value::Object(body))).into_response()
    }
}

fn json_ok(value: Value) -> ApiResult {
    Ok(Json(value).into_response())
}

fn json_status(status: StatusCode, value: Value) -> ApiResult {
    Ok((status, Json(value)).into_response())
}

fn internal_error() -> ApiError {
    ApiError::new(500, "server_error", "Auf dem Server ist etwas schiefgelaufen.")
}

fn unauthorized() -> ApiError {
    ApiError::new(401, "unauthorized", "Bitte melde dich an.")
}

fn random_hex(bytes: usize) -> String {
    use rand::RngCore;
    let mut buf = vec![0u8; bytes];
    rand::thread_rng().fill_bytes(&mut buf);
    hex::encode(buf)
}

fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn today_local() -> String {
    chrono::Local::now().date_naive().format("%Y-%m-%d").to_string()
}

fn slice_chars(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// Parses a JSON request body. Empty body -> `Null`; invalid JSON -> 400 `invalid_json`.
fn parse_body(bytes: &Bytes) -> Result<Value, ApiError> {
    if bytes.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_slice::<Value>(bytes)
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

// ---------------------------------------------------------------------------
// Passwords (scrypt, compatible with the old Node implementation)
// ---------------------------------------------------------------------------

fn scrypt_params() -> scrypt::Params {
    scrypt::Params::new(14, 8, 1, 32).expect("valid scrypt params")
}

fn hash_password(password: &str) -> String {
    use rand::RngCore;
    let mut salt_bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt_bytes);
    let salt = hex::encode(salt_bytes);
    let mut out = [0u8; 32];
    scrypt::scrypt(password.as_bytes(), salt.as_bytes(), &scrypt_params(), &mut out).expect("scrypt");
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
    let sig_bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(sig).ok()?;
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

fn bearer_token(headers: &HeaderMap) -> String {
    let header = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    match header.strip_prefix("Bearer ") {
        Some(rest) => rest.trim().to_string(),
        None => String::new(),
    }
}

fn auth_uid(state: &AppState, headers: &HeaderMap) -> Result<i64, ApiError> {
    let token = bearer_token(headers);
    if token.is_empty() {
        return Err(unauthorized());
    }
    let Some(uid) = verify_token(&token, &state.secret) else {
        return Err(unauthorized());
    };
    let db = lock_db(state);
    if user_by_id(&db, uid).is_none() {
        return Err(unauthorized());
    }
    Ok(uid)
}

fn get_today(headers: &HeaderMap) -> String {
    if let Some(h) = headers.get("x-local-date").and_then(|v| v.to_str().ok()) {
        if is_valid_date_str(h) {
            return h.to_string();
        }
    }
    today_local()
}

// ---------------------------------------------------------------------------
// Input sanitizers (same rules as the old Node server)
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
// Database helpers
// ---------------------------------------------------------------------------

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS users (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  email TEXT NOT NULL UNIQUE,
  username TEXT NOT NULL UNIQUE,
  display_name TEXT NOT NULL,
  password_hash TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS challenges (
  user_id INTEGER PRIMARY KEY,
  start_date TEXT NOT NULL,
  exercise_id TEXT NOT NULL,
  custom_exercise TEXT,
  proof_mode INTEGER NOT NULL DEFAULT 1,
  reminder_enabled INTEGER NOT NULL DEFAULT 1,
  reminder_time TEXT NOT NULL DEFAULT '19:00',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS entries (
  user_id INTEGER NOT NULL,
  date TEXT NOT NULL,
  reps INTEGER NOT NULL DEFAULT 0,
  sets_json TEXT NOT NULL DEFAULT '[]',
  proof_required INTEGER NOT NULL DEFAULT 0,
  proof_json TEXT,
  max_test INTEGER,
  updated_at TEXT NOT NULL,
  extra_proof_json TEXT,
  PRIMARY KEY (user_id, date)
);
CREATE TABLE IF NOT EXISTS proofs (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id INTEGER NOT NULL,
  date TEXT NOT NULL,
  hash TEXT NOT NULL UNIQUE,
  fingerprint TEXT NOT NULL,
  ai_reps INTEGER NOT NULL,
  duration_ms INTEGER NOT NULL,
  engine TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS friendships (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  requester_id INTEGER NOT NULL,
  addressee_id INTEGER NOT NULL,
  status TEXT NOT NULL CHECK(status IN ('pending','accepted')),
  created_at TEXT NOT NULL,
  responded_at TEXT,
  UNIQUE(requester_id, addressee_id)
);
CREATE TABLE IF NOT EXISTS nudges (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  from_id INTEGER NOT NULL,
  to_id INTEGER NOT NULL,
  day TEXT NOT NULL,
  created_at TEXT NOT NULL,
  seen INTEGER NOT NULL DEFAULT 0,
  UNIQUE(from_id, to_id, day)
);
CREATE TABLE IF NOT EXISTS cards (
  user_id INTEGER PRIMARY KEY,
  token TEXT NOT NULL UNIQUE,
  snapshot_json TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS oauth_identities (
  provider TEXT NOT NULL,
  provider_user_id TEXT NOT NULL,
  user_id INTEGER NOT NULL,
  email TEXT,
  created_at TEXT NOT NULL,
  PRIMARY KEY (provider, provider_user_id)
);
CREATE TABLE IF NOT EXISTS oauth_states (
  state TEXT PRIMARY KEY,
  provider TEXT NOT NULL,
  redirect TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS oauth_tickets (
  code TEXT PRIMARY KEY,
  user_id INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);
"#;

#[derive(Debug, Clone)]
struct UserRow {
    id: i64,
    email: String,
    username: String,
    display_name: String,
    password_hash: String,
}

const USER_COLS: &str = "id, email, username, display_name, password_hash";

fn row_to_user(row: &rusqlite::Row<'_>) -> rusqlite::Result<UserRow> {
    Ok(UserRow {
        id: row.get(0)?,
        email: row.get(1)?,
        username: row.get(2)?,
        display_name: row.get(3)?,
        password_hash: row.get(4)?,
    })
}

fn user_by_id(db: &Connection, id: i64) -> Option<UserRow> {
    db.query_row(
        &format!("SELECT {USER_COLS} FROM users WHERE id = ?1"),
        params![id],
        row_to_user,
    )
    .ok()
}

fn user_by_login(db: &Connection, login: &str) -> Option<UserRow> {
    db.query_row(
        &format!("SELECT {USER_COLS} FROM users WHERE email = ?1 OR username = ?1 LIMIT 1"),
        params![login],
        row_to_user,
    )
    .ok()
}

fn public_user(row: &UserRow) -> Value {
    json!({
        "id": row.id,
        "email": row.email,
        "username": row.username,
        "displayName": row.display_name,
    })
}

fn challenge_by_user(db: &Connection, user_id: i64) -> Option<Challenge> {
    db.query_row(
        "SELECT start_date, exercise_id, custom_exercise, proof_mode, reminder_enabled, reminder_time FROM challenges WHERE user_id = ?1",
        params![user_id],
        |row| {
            Ok(Challenge {
                start_date: row.get(0)?,
                exercise_id: row.get(1)?,
                custom_exercise: row.get(2)?,
                proof_mode: row.get::<_, i64>(3)? != 0,
                reminder_enabled: row.get::<_, i64>(4)? != 0,
                reminder_time: row.get(5)?,
            })
        },
    )
    .ok()
}

fn save_challenge(db: &Connection, user_id: i64, ch: &Challenge) {
    let now = now_iso();
    let _ = db.execute(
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
        params![
            user_id,
            &ch.start_date,
            &ch.exercise_id,
            &ch.custom_exercise,
            if ch.proof_mode { 1 } else { 0 },
            if ch.reminder_enabled { 1 } else { 0 },
            &ch.reminder_time,
            &now,
            &now
        ],
    );
}

const ENTRY_COLS: &str =
    "reps, sets_json, proof_required, proof_json, max_test, updated_at, extra_proof_json";

fn row_to_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<DayEntry> {
    let sets_json: String = row.get(1)?;
    let proof_json: Option<String> = row.get(3)?;
    let sets: Vec<i64> = serde_json::from_str(&sets_json).unwrap_or_default();
    let proof: Option<Proof> = proof_json.and_then(|s| serde_json::from_str::<Proof>(&s).ok());
    let extra_json: Option<String> = row.get(6)?;
    let extra_proof: Option<Proof> = extra_json.and_then(|s| serde_json::from_str::<Proof>(&s).ok());
    Ok(DayEntry {
        reps: row.get(0)?,
        sets,
        proof,
        extra_proof,
        proof_required: row.get::<_, i64>(2)? != 0,
        max_test: row.get(4)?,
        updated_at: Some(row.get(5)?),
    })
}

fn entry_by_date(db: &Connection, user_id: i64, date: &str) -> Option<DayEntry> {
    db.query_row(
        &format!("SELECT {ENTRY_COLS} FROM entries WHERE user_id = ?1 AND date = ?2"),
        params![user_id, date],
        row_to_entry,
    )
    .ok()
}

fn entries_by_user(db: &Connection, user_id: i64) -> EntryMap {
    let mut map: EntryMap = BTreeMap::new();
    let Ok(mut stmt) = db.prepare(&format!(
        "SELECT date, {ENTRY_COLS} FROM entries WHERE user_id = ?1 ORDER BY date"
    )) else {
        return map;
    };
    let Ok(rows) = stmt.query_map(params![user_id], |row| {
        let date: String = row.get(0)?;
        Ok((date, row_to_entry_offset(row, 1)?))
    }) else {
        return map;
    };
    for row in rows.flatten() {
        map.insert(row.0, row.1);
    }
    map
}

fn row_to_entry_offset(row: &rusqlite::Row<'_>, off: usize) -> rusqlite::Result<DayEntry> {
    let sets_json: String = row.get(off + 1)?;
    let proof_json: Option<String> = row.get(off + 3)?;
    let sets: Vec<i64> = serde_json::from_str(&sets_json).unwrap_or_default();
    let proof: Option<Proof> = proof_json.and_then(|s| serde_json::from_str::<Proof>(&s).ok());
    let extra_json: Option<String> = row.get(off + 6)?;
    let extra_proof: Option<Proof> = extra_json.and_then(|s| serde_json::from_str::<Proof>(&s).ok());
    Ok(DayEntry {
        reps: row.get(off)?,
        sets,
        proof,
        extra_proof,
        proof_required: row.get::<_, i64>(off + 2)? != 0,
        max_test: row.get(off + 4)?,
        updated_at: Some(row.get(off + 5)?),
    })
}

fn upsert_entry(db: &Connection, user_id: i64, date: &str, entry: &DayEntry) {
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
    let _ = db.execute(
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
        params![
            user_id,
            date,
            entry.reps.max(0),
            &sets_json,
            if entry.proof_required { 1 } else { 0 },
            &proof_json,
            &entry.max_test,
            &now,
            &extra_json
        ],
    );
}

fn unseen_nudges(db: &Connection, user_id: i64) -> Vec<Value> {
    let mut out = Vec::new();
    let Ok(mut stmt) = db.prepare(
        "SELECT n.id, n.from_id, u.username, u.display_name, n.day, n.created_at
         FROM nudges n JOIN users u ON u.id = n.from_id
         WHERE n.to_id = ?1 AND n.seen = 0 ORDER BY n.id DESC",
    ) else {
        return out;
    };
    let Ok(rows) = stmt.query_map(params![user_id], |r| {
        Ok(json!({
            "id": r.get::<_, i64>(0)?,
            "fromId": r.get::<_, i64>(1)?,
            "username": r.get::<_, String>(2)?,
            "displayName": r.get::<_, String>(3)?,
            "day": r.get::<_, String>(4)?,
            "createdAt": r.get::<_, String>(5)?,
        }))
    }) else {
        return out;
    };
    for row in rows.flatten() {
        out.push(row);
    }
    out
}

fn state_for(db: &Connection, uid: i64) -> Result<Value, ApiError> {
    let user = user_by_id(db, uid).ok_or_else(unauthorized)?;
    Ok(json!({
        "user": public_user(&user),
        "challenge": challenge_by_user(db, uid),
        "entries": entries_by_user(db, uid),
        "nudges": unseen_nudges(db, uid),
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

fn proof_duplicate(db: &Connection, proof: &Proof) -> bool {
    let Ok(mut stmt) = db.prepare("SELECT hash, fingerprint FROM proofs") else { return false };
    let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) else {
        return false;
    };
    for (hash, fingerprint) in rows.flatten() {
        if hash == proof.hash || fingerprints_similar(&fingerprint, &proof.fingerprint) {
            return true;
        }
    }
    false
}

/// Imports local (solo) progress when a fresh challenge is saved. Shared by register + OAuth exchange.
fn import_entries(db: &Connection, user_id: i64, ch: &Challenge, entries_val: &Value) {
    let Some(obj) = entries_val.as_object() else {
        return;
    };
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
                let mut duplicate = false;
                if let Ok(mut stmt) = db.prepare("SELECT hash, fingerprint FROM proofs") {
                    if let Ok(rows) = stmt.query_map([], |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                    }) {
                        for (hash, fingerprint) in rows.flatten() {
                            if hash == proof.hash || fingerprints_similar(&fingerprint, &proof.fingerprint) {
                                duplicate = true;
                                break;
                            }
                        }
                    }
                }
                if !duplicate {
                    let _ = db.execute(
                        "INSERT INTO proofs (user_id, date, hash, fingerprint, ai_reps, duration_ms, engine, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                        params![user_id, date, &proof.hash, &proof.fingerprint, proof.ai_reps, proof.duration_ms, &proof.engine, &proof.at],
                    );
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
                let dup = proof_duplicate(&db, &proof);
                if !dup {
                    let _ = db.execute(
                        "INSERT INTO proofs (user_id, date, hash, fingerprint, ai_reps, duration_ms, engine, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                        params![user_id, date, &proof.hash, &proof.fingerprint, proof.ai_reps, proof.duration_ms, &proof.engine, &proof.at],
                    );
                    entry.extra_proof = Some(proof);
                }
            }
        }
        upsert_entry(db, user_id, date, &entry);
    }
}

// ---------------------------------------------------------------------------
// Handlers: health + auth (email)
// ---------------------------------------------------------------------------

async fn health() -> ApiResult {
    json_ok(json!({ "ok": true, "name": "Open Push-Up", "time": now_iso() }))
}

async fn auth_register(State(state): State<AppState>, body: Bytes) -> ApiResult {
    let body_val = parse_body(&body)?;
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

    let db = lock_db(&state);
    if user_by_login(&db, &email).map(|u| u.email == email).unwrap_or(false) {
        return Err(ApiError::new(409, "email_taken", "Diese E-Mail ist schon registriert."));
    }
    if user_by_login(&db, &username).map(|u| u.username == username).unwrap_or(false) {
        return Err(ApiError::new(409, "username_taken", "Dieser @Name ist schon vergeben."));
    }

    let hash = hash_password(&password);
    let now = now_iso();
    let res = db.execute(
        "INSERT INTO users (email, username, display_name, password_hash, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![&email, &username, &display_name, &hash, &now],
    );
    let uid = match res {
        Ok(_) => db.last_insert_rowid(),
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("users.email") {
                return Err(ApiError::new(409, "email_taken", "Diese E-Mail ist schon registriert."));
            }
            if msg.contains("users.username") {
                return Err(ApiError::new(409, "username_taken", "Dieser @Name ist schon vergeben."));
            }
            return Err(internal_error());
        }
    };

    if let Some(ch) = sanitize_challenge(body_val.get("challenge").unwrap_or(&Value::Null)) {
        save_challenge(&db, uid, &ch);
        if let Some(entries_val) = body_val.get("entries") {
            if entries_val.is_object() {
                import_entries(&db, uid, &ch, entries_val);
            }
        }
    }

    let state_val = state_for(&db, uid)?;
    drop(db);
    let token = sign_token(uid, &state.secret);
    json_status(StatusCode::CREATED, with_token(state_val, token))
}

async fn auth_login(State(state): State<AppState>, body: Bytes) -> ApiResult {
    let body_val = parse_body(&body)?;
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
    let db = lock_db(&state);
    let invalid = || ApiError::new(401, "invalid_credentials", "E-Mail, @Name oder Passwort stimmt nicht.");
    let Some(row) = user_by_login(&db, &login) else {
        return Err(invalid());
    };
    if !check_password(&password, &row.password_hash) {
        return Err(invalid());
    }
    let state_val = state_for(&db, row.id)?;
    let uid = row.id;
    drop(db);
    let token = sign_token(uid, &state.secret);
    json_ok(with_token(state_val, token))
}

async fn get_state(State(state): State<AppState>, headers: HeaderMap) -> ApiResult {
    let uid = auth_uid(&state, &headers)?;
    let db = lock_db(&state);
    json_ok(state_for(&db, uid)?)
}

// ---------------------------------------------------------------------------
// Handlers: challenge, profile, entries, proofs
// ---------------------------------------------------------------------------

async fn put_challenge(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> ApiResult {
    let uid = auth_uid(&state, &headers)?;
    let body_val = parse_body(&body)?;
    let ch = sanitize_challenge(&body_val).ok_or_else(|| {
        ApiError::new(400, "invalid_challenge", "Die Challenge-Daten sind unvollständig.")
    })?;
    let db = lock_db(&state);
    save_challenge(&db, uid, &ch);
    json_ok(json!({ "challenge": ch }))
}

async fn patch_profile(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> ApiResult {
    let uid = auth_uid(&state, &headers)?;
    let body_val = parse_body(&body)?;
    let display_name = slice_chars(vstr(body_val.get("displayName")).trim(), 30);
    if display_name.is_empty() {
        return Err(ApiError::new(400, "invalid_name", "Bitte gib einen Namen ein."));
    }
    let db = lock_db(&state);
    let _ = db.execute(
        "UPDATE users SET display_name = ?1 WHERE id = ?2",
        params![&display_name, uid],
    );
    let Some(row) = user_by_id(&db, uid) else {
        return Err(unauthorized());
    };
    json_ok(json!({ "user": public_user(&row) }))
}

async fn put_entry(
    State(state): State<AppState>,
    AxPath(date): AxPath<String>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult {
    let uid = auth_uid(&state, &headers)?;
    let body_val = parse_body(&body)?;
    let db = lock_db(&state);
    let Some(ch) = challenge_by_user(&db, uid) else {
        return Err(ApiError::new(409, "no_challenge", "Starte zuerst deine Challenge."));
    };
    if !is_valid_date_str(&date) || day_number_for(&ch.start_date, &date).is_none() {
        return Err(ApiError::new(
            400,
            "invalid_date",
            "Dieses Datum liegt außerhalb deiner Challenge.",
        ));
    }
    let existing = entry_by_date(&db, uid, &date);
    let Some(mut entry) = sanitize_entry(&body_val, existing.as_ref()) else {
        return Err(ApiError::new(400, "invalid_entry", "Der Eintrag ist ungültig."));
    };
    // A proof can only be attached through /api/proofs.
    entry.proof = existing.as_ref().and_then(|e| e.proof.clone());
    // Mehr Wiederholungen als das Tagesziel: KI muss mehr gesehen haben.
    let merged_target = day_number_for(&ch.start_date, &date).unwrap_or(0) + entry_debt_before(&db, uid, &date);
    let extra = extra_proof_needed(&entry, merged_target);
    entry.extra_proof = existing
        .as_ref()
        .and_then(|e| e.extra_proof.clone())
        .filter(|p| p.ai_reps >= entry.reps)
        .filter(|_| extra && entry.proof_required);
    upsert_entry(&db, uid, &date, &entry);
    let needs_extra = extra && entry.extra_proof.is_none();
    let extra_needed = if needs_extra { entry.reps } else { 0 };
    let fresh = entry_by_date(&db, uid, &date);
    json_ok(json!({ "entry": fresh, "extraProof": needs_extra, "extraNeeded": extra_needed }))
}

/// Offene Wiederholungen (Schuld), die vor `date` schon auf dem Konto stehen.
fn entry_debt_before(db: &Connection, user_id: i64, date: &str) -> i64 {
    let Some(ch) = challenge_by_user(db, user_id) else { return 0 };
    let today = today_local();
    if date >= today.as_str() {
        if date == today.as_str() {
            let all = entries_by_user(db, user_id);
            return compute_ledger(&ch, &all, &today).open_debt;
        }
        return 0;
    }
    let before = add_days(date, -1);
    let all = entries_by_user(db, user_id);
    let ledger = compute_ledger(&ch, &all, &before);
    ledger.open_debt
}

/// True, wenn für den Eintrag mehr Wiederholungen als das Tagesziel eingetragen sind.
fn extra_proof_needed(entry: &DayEntry, target: i64) -> bool {
    entry.reps > target.max(0) && target > 0 && entry.reps > 0 && entry.proof_required
}

async fn post_proof(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> ApiResult {
    let uid = auth_uid(&state, &headers)?;
    let body_val = parse_body(&body)?;
    let db = lock_db(&state);
    let Some(ch) = challenge_by_user(&db, uid) else {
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
    let existing = entry_by_date(&db, uid, &date);
    let mut as_extra = false;
    if let Some(ex) = existing.as_ref() {
        // Ohne Hauptbeweis wird dieser Beweis der Hauptbeweis – auch wenn mehr als
        // das Tagesziel eingetragen ist. Erst danach braucht der Überschuss ein Zusatz-Video.
        if ex.proof.is_some() {
            let target = day_number_for(&ch.start_date, &date).unwrap_or(0) + entry_debt_before(&db, uid, &date);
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

    let mut proofs: Vec<(String, String)> = Vec::new();
    if let Ok(mut stmt) = db.prepare("SELECT hash, fingerprint FROM proofs") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
            for row in rows.flatten() {
                proofs.push(row);
            }
        }
    }
    if proofs.iter().any(|(h, _)| *h == proof.hash) {
        return Err(ApiError::new(
            409,
            "duplicate_video",
            "Dieses Video wurde schon einmal verwendet.",
        ));
    }
    if proofs
        .iter()
        .any(|(_, fp)| fingerprints_similar(fp, &proof.fingerprint))
    {
        return Err(ApiError::new(
            409,
            "duplicate_video",
            "Dieses Video sieht einem schon verwendeten Video zu ähnlich.",
        ));
    }

    let insert = db.execute(
        "INSERT INTO proofs (user_id, date, hash, fingerprint, ai_reps, duration_ms, engine, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![uid, &date, &proof.hash, &proof.fingerprint, proof.ai_reps, proof.duration_ms, &proof.engine, &proof.at],
    );
    if let Err(e) = insert {
        if e.to_string().contains("UNIQUE") {
            return Err(ApiError::new(
                409,
                "duplicate_video",
                "Dieses Video wurde schon einmal verwendet.",
            ));
        }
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
    upsert_entry(&db, uid, &date, &entry);
    let fresh = entry_by_date(&db, uid, &date);
    json_ok(json!({ "entry": fresh, "asExtra": as_extra }))
}

// ---------------------------------------------------------------------------
// Handlers: friends + nudges
// ---------------------------------------------------------------------------

fn friendship_accepted(db: &Connection, a: i64, b: i64) -> bool {
    db.query_row(
        "SELECT 1 FROM friendships WHERE status = 'accepted' AND
         ((requester_id = ?1 AND addressee_id = ?2) OR (requester_id = ?3 AND addressee_id = ?4))",
        params![a, b, b, a],
        |_| Ok(()),
    )
    .is_ok()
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

fn friends_payload(db: &Connection, uid: i64, today: &str) -> Result<Value, ApiError> {
    struct FriendRow {
        id: i64,
        username: String,
        display_name: String,
        summary: Option<FriendSummary>,
    }

    let mut pairs: Vec<(i64, i64)> = Vec::new();
    {
        let mut stmt = db
            .prepare("SELECT requester_id, addressee_id FROM friendships WHERE status = 'accepted' AND (requester_id = ?1 OR addressee_id = ?1)")
            .map_err(|_| internal_error())?;
        let rows = stmt
            .query_map(params![uid], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))
            .map_err(|_| internal_error())?;
        for row in rows.flatten() {
            pairs.push(row);
        }
    }

    let mut friends: Vec<FriendRow> = Vec::new();
    for (requester, addressee) in pairs {
        let other_id = if requester == uid { addressee } else { requester };
        let Some(u) = user_by_id(db, other_id) else {
            continue;
        };
        let summary = challenge_by_user(db, other_id)
            .map(|ch| build_friend_summary(&ch, &entries_by_user(db, other_id), today));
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

    fn request_rows(db: &Connection, sql: &str, uid: i64) -> Vec<Value> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = db.prepare(sql) {
            if let Ok(rows) = stmt.query_map(params![uid], |r| {
                Ok(json!({
                    "requestId": r.get::<_, i64>(0)?,
                    "id": r.get::<_, i64>(1)?,
                    "username": r.get::<_, String>(2)?,
                    "displayName": r.get::<_, String>(3)?,
                }))
            }) {
                for row in rows.flatten() {
                    out.push(row);
                }
            }
        }
        out
    }

    let incoming = request_rows(
        db,
        "SELECT f.id, u.id, u.username, u.display_name FROM friendships f JOIN users u ON u.id = f.requester_id WHERE f.addressee_id = ?1 AND f.status = 'pending' ORDER BY f.id DESC",
        uid,
    );
    let outgoing = request_rows(
        db,
        "SELECT f.id, u.id, u.username, u.display_name FROM friendships f JOIN users u ON u.id = f.addressee_id WHERE f.requester_id = ?1 AND f.status = 'pending' ORDER BY f.id DESC",
        uid,
    );

    let mut sent_today: Vec<i64> = Vec::new();
    if let Ok(mut stmt) = db.prepare("SELECT to_id FROM nudges WHERE from_id = ?1 AND day = ?2") {
        if let Ok(rows) = stmt.query_map(params![uid, today], |r| r.get::<_, i64>(0)) {
            for row in rows.flatten() {
                sent_today.push(row);
            }
        }
    }

    Ok(json!({
        "friends": friends_json,
        "incoming": incoming,
        "outgoing": outgoing,
        "nudges": unseen_nudges(db, uid),
        "sentToday": sent_today,
    }))
}

async fn get_friends(State(state): State<AppState>, headers: HeaderMap) -> ApiResult {
    let uid = auth_uid(&state, &headers)?;
    let today = get_today(&headers);
    let db = lock_db(&state);
    json_ok(friends_payload(&db, uid, &today)?)
}

async fn friend_request(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> ApiResult {
    let uid = auth_uid(&state, &headers)?;
    let body_val = parse_body(&body)?;
    let username = normalize_username(body_val.get("username"));
    if username.is_empty() {
        return Err(ApiError::new(400, "invalid_username", "Bitte gib einen @Name ein."));
    }
    let db = lock_db(&state);
    let Some(target) = user_by_login(&db, &username).filter(|u| u.username == username) else {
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

    #[allow(clippy::type_complexity)]
    let existing: Option<(i64, i64, String)> = db
        .query_row(
            "SELECT id, requester_id, status FROM friendships WHERE (requester_id = ?1 AND addressee_id = ?2) OR (requester_id = ?3 AND addressee_id = ?4)",
            params![uid, target.id, target.id, uid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ok();
    if let Some((id, requester_id, status)) = existing {
        if status == "accepted" {
            return Err(ApiError::new(409, "already_friends", "Ihr seid schon Freunde."));
        }
        if requester_id == uid {
            return Err(ApiError::new(409, "already_sent", "Die Anfrage ist schon unterwegs."));
        }
        // The other person already asked us: accept directly.
        let _ = db.execute(
            "UPDATE friendships SET status = 'accepted', responded_at = ?1 WHERE id = ?2",
            params![now_iso(), id],
        );
        return json_ok(json!({ "ok": true, "status": "accepted" }));
    }

    let _ = db.execute(
        "INSERT INTO friendships (requester_id, addressee_id, status, created_at) VALUES (?1, ?2, 'pending', ?3)",
        params![uid, target.id, now_iso()],
    );
    json_status(StatusCode::CREATED, json!({ "ok": true, "status": "pending" }))
}

async fn friend_respond(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> ApiResult {
    let uid = auth_uid(&state, &headers)?;
    let body_val = parse_body(&body)?;
    let id_f = js_number(body_val.get("id"));
    if !id_f.is_finite() {
        return Err(ApiError::new(400, "invalid_input", "Anfrage nicht gefunden."));
    }
    let id = id_f as i64;
    let accept = body_val.get("accept") == Some(&Value::Bool(true));
    let db = lock_db(&state);
    let exists = db
        .query_row(
            "SELECT 1 FROM friendships WHERE id = ?1 AND addressee_id = ?2 AND status = 'pending'",
            params![id, uid],
            |_| Ok(()),
        )
        .is_ok();
    if !exists {
        return Err(ApiError::new(404, "not_found", "Diese Anfrage gibt es nicht mehr."));
    }
    if accept {
        let _ = db.execute(
            "UPDATE friendships SET status = 'accepted', responded_at = ?1 WHERE id = ?2",
            params![now_iso(), id],
        );
    } else {
        let _ = db.execute("DELETE FROM friendships WHERE id = ?1", params![id]);
    }
    json_ok(json!({ "ok": true }))
}

async fn friend_nudge(
    State(state): State<AppState>,
    AxPath(id): AxPath<String>,
    headers: HeaderMap,
) -> ApiResult {
    let uid = auth_uid(&state, &headers)?;
    let target_id = id.trim().parse::<i64>().ok();
    let db = lock_db(&state);
    let Some(target_id) = target_id else {
        return Err(ApiError::new(403, "not_friends", "Du kannst nur Freunde anstupsen."));
    };
    if target_id == uid || !friendship_accepted(&db, uid, target_id) {
        return Err(ApiError::new(403, "not_friends", "Du kannst nur Freunde anstupsen."));
    }
    let day = get_today(&headers);
    let res = db.execute(
        "INSERT INTO nudges (from_id, to_id, day, seen, created_at) VALUES (?1, ?2, ?3, 0, ?4)",
        params![uid, target_id, &day, now_iso()],
    );
    if let Err(e) = res {
        if e.to_string().contains("UNIQUE") {
            return Err(ApiError::new(409, "already_nudged", "Du hast heute schon angestupst."));
        }
        return Err(internal_error());
    }
    json_status(StatusCode::CREATED, json!({ "ok": true }))
}

async fn nudges_seen(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> ApiResult {
    let uid = auth_uid(&state, &headers)?;
    let body_val = parse_body(&body)?;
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
    let db = lock_db(&state);
    match ids {
        Some(list) if !list.is_empty() => {
            for id in list {
                let _ = db.execute(
                    "UPDATE nudges SET seen = 1 WHERE id = ?1 AND to_id = ?2",
                    params![id, uid],
                );
            }
        }
        _ => {
            let _ = db.execute(
                "UPDATE nudges SET seen = 1 WHERE to_id = ?1 AND seen = 0",
                params![uid],
            );
        }
    }
    json_ok(json!({ "ok": true }))
}

async fn friend_delete(
    State(state): State<AppState>,
    AxPath(id): AxPath<String>,
    headers: HeaderMap,
) -> ApiResult {
    let uid = auth_uid(&state, &headers)?;
    let Some(other) = id.trim().parse::<i64>().ok() else {
        return Err(ApiError::new(400, "invalid_input", "Freund nicht gefunden."));
    };
    let db = lock_db(&state);
    let _ = db.execute(
        "DELETE FROM friendships WHERE status = 'accepted' AND ((requester_id = ?1 AND addressee_id = ?2) OR (requester_id = ?3 AND addressee_id = ?4))",
        params![uid, other, other, uid],
    );
    json_ok(json!({ "ok": true }))
}

// ---------------------------------------------------------------------------
// Handlers: public proof card
// ---------------------------------------------------------------------------

async fn card_publish(State(state): State<AppState>, headers: HeaderMap) -> ApiResult {
    let uid = auth_uid(&state, &headers)?;
    let today = get_today(&headers);
    let db = lock_db(&state);
    let Some(ch) = challenge_by_user(&db, uid) else {
        return Err(ApiError::new(409, "no_challenge", "Starte zuerst deine Challenge."));
    };
    let Some(user) = user_by_id(&db, uid) else {
        return Err(ApiError::new(409, "no_challenge", "Starte zuerst deine Challenge."));
    };
    let ledger = compute_ledger(&ch, &entries_by_user(&db, uid), &today);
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
    let existing: Option<String> = db
        .query_row("SELECT token FROM cards WHERE user_id = ?1", params![uid], |r| r.get(0))
        .ok();
    let token = existing.unwrap_or_else(|| random_hex(12));
    let snapshot_json = serde_json::to_string(&snapshot).unwrap_or_else(|_| "{}".to_string());
    let _ = db.execute(
        "INSERT INTO cards (user_id, token, snapshot_json, updated_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(user_id) DO UPDATE SET snapshot_json = excluded.snapshot_json, updated_at = excluded.updated_at",
        params![uid, &token, &snapshot_json, now_iso()],
    );
    json_ok(json!({ "token": token, "snapshot": snapshot, "path": format!("/c/{token}") }))
}

async fn public_card(State(state): State<AppState>, AxPath(token): AxPath<String>) -> ApiResult {
    let db = lock_db(&state);
    let row: Option<String> = db
        .query_row("SELECT snapshot_json FROM cards WHERE token = ?1", params![&token], |r| r.get(0))
        .ok();
    let Some(snapshot_json) = row else {
        return Err(ApiError::new(404, "not_found", "Diese Karte gibt es nicht."));
    };
    match serde_json::from_str::<Value>(&snapshot_json) {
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

fn request_origin(headers: &HeaderMap) -> Option<String> {
    let host = headers.get(header::HOST)?.to_str().ok()?.trim();
    if host.is_empty() {
        return None;
    }
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("http");
    Some(format!("{proto}://{host}"))
}

fn base_origin(cfg: &Config, headers: &HeaderMap) -> String {
    cfg.public_url
        .clone()
        .map(|s| s.trim_end_matches('/').to_string())
        .or_else(|| request_origin(headers))
        .unwrap_or_else(|| "http://localhost:3001".to_string())
}

/// Valid redirect targets for the OAuth flow: native app deep link, this server's origin
/// (PUBLIC_URL or the request origin), configured ALLOWED_ORIGINS and local development origins.
pub fn is_allowed_redirect(candidate: &str, cfg: &Config, req_origin: Option<&str>) -> bool {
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

fn with_query(base: &str, pairs: &[(&str, &str)]) -> String {
    let sep = if base.contains('?') { '&' } else { '?' };
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs {
        ser.append_pair(k, v);
    }
    format!("{base}{sep}{}", ser.finish())
}

fn query_string(pairs: &[(&str, &str)]) -> String {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs {
        ser.append_pair(k, v);
    }
    ser.finish()
}

fn redirect_found(location: &str) -> ApiResult {
    match HeaderValue::from_str(location) {
        Ok(v) => Ok((StatusCode::FOUND, [(header::LOCATION, v)]).into_response()),
        Err(_) => Err(ApiError::new(
            500,
            "server_error",
            "Weiterleitung konnte nicht erstellt werden.",
        )),
    }
}

fn oauth_callback_url(cfg: &Config, headers: &HeaderMap, provider: &str) -> String {
    format!("{}/api/auth/oauth/{provider}/callback", base_origin(cfg, headers))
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

async fn auth_providers(State(state): State<AppState>) -> ApiResult {
    let cfg = &state.config;
    let google = provider_creds(cfg, "google").is_ok();
    let github = provider_creds(cfg, "github").is_ok();
    json_ok(json!({ "google": google, "github": github, "email": true }))
}

async fn oauth_start(
    State(state): State<AppState>,
    AxPath(provider): AxPath<String>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> ApiResult {
    let cfg = &state.config;
    let creds = provider_creds(cfg, &provider)?;
    let req_origin = request_origin(&headers);
    let base = base_origin(cfg, &headers);

    let redirect = match params
        .get("redirect")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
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
    {
        let db = lock_db(&state);
        let now = now_ms();
        // Housekeeping: drop stale states/tickets.
        let _ = db.execute("DELETE FROM oauth_states WHERE created_at < ?1", params![now - 3_600_000]);
        let _ = db.execute("DELETE FROM oauth_tickets WHERE created_at < ?1", params![now - 3_600_000]);
        let _ = db.execute(
            "INSERT INTO oauth_states (state, provider, redirect, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![&state_token, &provider, &redirect, now],
        );
    }

    let callback = oauth_callback_url(cfg, &headers, &provider);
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

async fn fetch_google_identity(
    state: &AppState,
    creds: &ProviderCreds,
    code: &str,
    callback: &str,
) -> Result<OAuthIdentity, IdentityError> {
    let cfg = &state.config;
    let form = [
        ("client_id", creds.client_id.as_str()),
        ("client_secret", creds.client_secret.as_str()),
        ("code", code),
        ("grant_type", "authorization_code"),
        ("redirect_uri", callback),
    ];
    let resp = state
        .http
        .post(&cfg.google_token_url)
        .header(header::ACCEPT, "application/json")
        .form(&form)
        .send()
        .await
        .map_err(|_| IdentityError::Code("provider_unreachable"))?;
    if !resp.status().is_success() {
        return Err(IdentityError::Code("provider_error"));
    }
    let tok: Value = resp.json().await.map_err(|_| IdentityError::Code("provider_error"))?;
    let access = tok
        .get("access_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or(IdentityError::Code("provider_error"))?;

    let ui_resp = state
        .http
        .get(&cfg.google_userinfo_url)
        .header(header::ACCEPT, "application/json")
        .bearer_auth(access)
        .send()
        .await
        .map_err(|_| IdentityError::Code("provider_unreachable"))?;
    if !ui_resp.status().is_success() {
        return Err(IdentityError::Code("provider_error"));
    }
    let ui: Value = ui_resp.json().await.map_err(|_| IdentityError::Code("provider_error"))?;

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
    state: &AppState,
    creds: &ProviderCreds,
    code: &str,
    callback: &str,
) -> Result<OAuthIdentity, IdentityError> {
    let cfg = &state.config;
    let form = [
        ("client_id", creds.client_id.as_str()),
        ("client_secret", creds.client_secret.as_str()),
        ("code", code),
        ("redirect_uri", callback),
    ];
    let resp = state
        .http
        .post(&cfg.github_token_url)
        .header(header::ACCEPT, "application/json")
        .header(header::USER_AGENT, "Open-Push-Up")
        .form(&form)
        .send()
        .await
        .map_err(|_| IdentityError::Code("provider_unreachable"))?;
    if !resp.status().is_success() {
        return Err(IdentityError::Code("provider_error"));
    }
    let tok: Value = resp.json().await.map_err(|_| IdentityError::Code("provider_error"))?;
    if tok.get("error").map(|v| !v.is_null()).unwrap_or(false) {
        return Err(IdentityError::Code("provider_error"));
    }
    let access = tok
        .get("access_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or(IdentityError::Code("provider_error"))?;

    let api = cfg.github_api_url.trim_end_matches('/');
    let ui_resp = state
        .http
        .get(format!("{api}/user"))
        .header(header::ACCEPT, "application/vnd.github+json")
        .header(header::USER_AGENT, "Open-Push-Up")
        .bearer_auth(access)
        .send()
        .await
        .map_err(|_| IdentityError::Code("provider_unreachable"))?;
    if !ui_resp.status().is_success() {
        return Err(IdentityError::Code("provider_error"));
    }
    let ui: Value = ui_resp.json().await.map_err(|_| IdentityError::Code("provider_error"))?;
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
        let em_resp = state
            .http
            .get(format!("{api}/user/emails"))
            .header(header::ACCEPT, "application/vnd.github+json")
            .header(header::USER_AGENT, "Open-Push-Up")
            .bearer_auth(access)
            .send()
            .await
            .map_err(|_| IdentityError::Code("provider_unreachable"))?;
        if em_resp.status().is_success() {
            if let Ok(Value::Array(list)) = em_resp.json::<Value>().await {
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

fn derive_username(db: &Connection, base: &str) -> String {
    let taken = |u: &str| -> bool {
        db.query_row("SELECT 1 FROM users WHERE username = ?1", params![u], |_| Ok(()))
            .is_ok()
    };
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
    if !taken(&cleaned) {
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
        if !taken(&cand) {
            return cand;
        }
    }
    format!("user{}", &random_hex(4)[..6])
}

fn login_or_create_oauth_user(state: &AppState, id: &OAuthIdentity) -> Result<i64, &'static str> {
    let db = lock_db(state);
    // 1. Known OAuth identity -> log in.
    let existing: Option<i64> = db
        .query_row(
            "SELECT user_id FROM oauth_identities WHERE provider = ?1 AND provider_user_id = ?2",
            params![&id.provider, &id.provider_user_id],
            |r| r.get(0),
        )
        .ok();
    if let Some(uid) = existing {
        if user_by_id(&db, uid).is_some() {
            return Ok(uid);
        }
        let _ = db.execute(
            "DELETE FROM oauth_identities WHERE provider = ?1 AND provider_user_id = ?2",
            params![&id.provider, &id.provider_user_id],
        );
    }
    let now = now_iso();
    // 2. Existing email account -> link.
    if let Some(user) = user_by_login(&db, &id.email).filter(|u| u.email == id.email) {
        let _ = db.execute(
            "INSERT OR IGNORE INTO oauth_identities (provider, provider_user_id, user_id, email, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![&id.provider, &id.provider_user_id, user.id, &id.email, &now],
        );
        return Ok(user.id);
    }
    // 3. New account with a verified email and an unusable random password.
    let base = id
        .login
        .clone()
        .or_else(|| id.name.clone())
        .unwrap_or_else(|| id.email.split('@').next().unwrap_or("sportler").to_string());
    let username = derive_username(&db, &base);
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
    db.execute(
        "INSERT INTO users (email, username, display_name, password_hash, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![&id.email, &username, &display_name, &hash, &now],
    )
    .map_err(|_| "server_error")?;
    let uid = db.last_insert_rowid();
    db.execute(
        "INSERT OR REPLACE INTO oauth_identities (provider, provider_user_id, user_id, email, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![&id.provider, &id.provider_user_id, uid, &id.email, &now],
    )
    .map_err(|_| "server_error")?;
    Ok(uid)
}

async fn oauth_callback(
    State(state): State<AppState>,
    AxPath(provider): AxPath<String>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> ApiResult {
    if !is_known_provider(&provider) {
        return Err(ApiError::new(404, "not_found", "Diesen Anmeldedienst gibt es nicht."));
    }
    let Some(state_token) = params.get("state").cloned().filter(|s| !s.is_empty()) else {
        return Err(ApiError::new(
            400,
            "invalid_state",
            "Der Anmeldezustand ist ungültig oder abgelaufen.",
        ));
    };
    let stored: Option<(String, String, i64)> = {
        let db = lock_db(&state);
        let row = db
            .query_row(
                "SELECT provider, redirect, created_at FROM oauth_states WHERE state = ?1",
                params![&state_token],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)),
            )
            .ok();
        // Single-use: remove the state no matter what happens next.
        let _ = db.execute("DELETE FROM oauth_states WHERE state = ?1", params![&state_token]);
        row
    };
    let Some((stored_provider, redirect, created_at)) = stored else {
        return Err(ApiError::new(
            400,
            "invalid_state",
            "Der Anmeldezustand ist ungültig oder abgelaufen.",
        ));
    };
    if now_ms() - created_at > STATE_TTL_MS || stored_provider != provider {
        return Err(ApiError::new(
            400,
            "invalid_state",
            "Der Anmeldezustand ist ungültig oder abgelaufen.",
        ));
    }

    // Provider sent an error (e.g. user pressed "cancel").
    if let Some(err) = params.get("error") {
        let code = sanitize_error_code(err);
        return redirect_found(&with_query(&redirect, &[("oauth_error", &code)]));
    }
    let Some(code) = params.get("code").cloned().filter(|s| !s.is_empty()) else {
        return redirect_found(&with_query(&redirect, &[("oauth_error", "missing_code")]));
    };

    let cfg = &state.config.clone();
    let Ok(creds) = provider_creds(cfg, &provider) else {
        return redirect_found(&with_query(&redirect, &[("oauth_error", "provider_not_configured")]));
    };
    let callback = oauth_callback_url(cfg, &headers, &provider);
    let identity = if provider == "google" {
        fetch_google_identity(&state, &creds, &code, &callback).await
    } else {
        fetch_github_identity(&state, &creds, &code, &callback).await
    };
    let identity = match identity {
        Ok(id) => id,
        Err(IdentityError::Code(err)) => {
            return redirect_found(&with_query(&redirect, &[("oauth_error", err)]));
        }
    };

    match login_or_create_oauth_user(&state, &identity) {
        Ok(uid) => {
            let ticket = random_hex(24);
            {
                let db = lock_db(&state);
                let now = now_ms();
                let _ = db.execute("DELETE FROM oauth_tickets WHERE created_at < ?1", params![now - 3_600_000]);
                let _ = db.execute(
                    "INSERT INTO oauth_tickets (code, user_id, created_at) VALUES (?1, ?2, ?3)",
                    params![&ticket, uid, now],
                );
            }
            redirect_found(&with_query(
                &redirect,
                &[("oauth_code", &ticket), ("provider", &provider)],
            ))
        }
        Err(err) => redirect_found(&with_query(&redirect, &[("oauth_error", err)])),
    }
}

async fn oauth_exchange(State(state): State<AppState>, body: Bytes) -> ApiResult {
    let body_val = parse_body(&body)?;
    let code = vstr(body_val.get("code")).trim().to_string();
    let invalid_code = || ApiError::new(400, "invalid_code", "Der Anmeldecode ist ungültig oder abgelaufen.");

    let uid: i64 = {
        let db = lock_db(&state);
        let row: Option<(i64, i64)> = if code.is_empty() {
            None
        } else {
            db.query_row(
                "SELECT user_id, created_at FROM oauth_tickets WHERE code = ?1",
                params![&code],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok()
        };
        let Some((uid, created_at)) = row else {
            return Err(invalid_code());
        };
        let _ = db.execute("DELETE FROM oauth_tickets WHERE code = ?1", params![&code]);
        if now_ms() - created_at > TICKET_TTL_MS || user_by_id(&db, uid).is_none() {
            return Err(invalid_code());
        }
        uid
    };

    {
        let db = lock_db(&state);
        // Optional display name (e.g. chosen in the app before signing in).
        if let Some(name_val) = body_val.get("displayName") {
            let dn = slice_chars(vstr(Some(name_val)).trim(), 30);
            if !dn.is_empty() {
                let _ = db.execute(
                    "UPDATE users SET display_name = ?1 WHERE id = ?2",
                    params![&dn, uid],
                );
            }
        }
        // Import local progress only when the account has no challenge yet.
        if challenge_by_user(&db, uid).is_none() {
            if let Some(ch) = sanitize_challenge(body_val.get("challenge").unwrap_or(&Value::Null)) {
                save_challenge(&db, uid, &ch);
                if let Some(entries_val) = body_val.get("entries") {
                    if entries_val.is_object() {
                        import_entries(&db, uid, &ch, entries_val);
                    }
                }
            }
        }
    }

    let db = lock_db(&state);
    let state_val = state_for(&db, uid)?;
    drop(db);
    let token = sign_token(uid, &state.secret);
    json_ok(with_token(state_val, token))
}

// ---------------------------------------------------------------------------
// Static web app + SPA fallback
// ---------------------------------------------------------------------------

fn mime_for(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "webmanifest" => "application/manifest+json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "wasm" => "application/wasm",
        "txt" => "text/plain; charset=utf-8",
        "task" | "tflite" => "application/octet-stream",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        _ => "application/octet-stream",
    }
}

async fn fallback(State(state): State<AppState>, req: Request) -> Response {
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    if path == "/api" || path.starts_with("/api/") {
        return ApiError::new(404, "not_found", "Diese Schnittstelle gibt es nicht.").into_response();
    }
    if method != Method::GET && method != Method::HEAD {
        return ApiError::new(404, "not_found", "Diese Seite gibt es nicht.").into_response();
    }
    let dist = &state.config.dist_dir;

    // Try a real file inside dist/ first (path traversal safe).
    let rel = path.trim_start_matches('/');
    if !rel.is_empty() {
        let decoded = percent_encoding::percent_decode_str(rel).decode_utf8_lossy();
        let decoded_path = Path::new(decoded.as_ref());
        let safe = decoded_path
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        if safe {
            let file = dist.join(decoded_path);
            if file.is_file() {
                if let Ok(bytes) = tokio::fs::read(&file).await {
                    let cache = if file
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.eq_ignore_ascii_case("index.html"))
                        .unwrap_or(false)
                    {
                        "no-cache"
                    } else {
                        "public, max-age=3600"
                    };
                    let mut resp = (StatusCode::OK, [(header::CONTENT_TYPE, mime_for(&file))]).into_response();
                    resp.headers_mut()
                        .insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
                    if method != Method::HEAD {
                        resp = (StatusCode::OK, [(header::CONTENT_TYPE, mime_for(&file))], bytes).into_response();
                        resp.headers_mut()
                            .insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
                    }
                    return resp;
                }
            }
        }
    }

    // SPA fallback: every non-API GET (e.g. /c/<token>, /oauth-callback) gets index.html.
    let index = dist.join("index.html");
    match tokio::fs::read(&index).await {
        Ok(bytes) => {
            let body: axum::body::Body = if method == Method::HEAD {
                axum::body::Body::empty()
            } else {
                axum::body::Body::from(bytes)
            };
            let mut resp = Response::new(body);
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            );
            resp.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
            resp
        }
        Err(_) => (StatusCode::NOT_FOUND, "Nicht gefunden").into_response(),
    }
}

// ---------------------------------------------------------------------------
// App assembly
// ---------------------------------------------------------------------------

fn load_or_create_secret(data_dir: &Path) -> String {
    let path = data_dir.join("secret.key");
    if let Ok(s) = std::fs::read_to_string(&path) {
        let t = s.trim().to_string();
        if !t.is_empty() {
            return t;
        }
    }
    let secret = random_hex(32);
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&path)
        {
            let _ = f.write_all(secret.as_bytes());
        }
    }
    #[cfg(not(unix))]
    {
        let _ = std::fs::write(&path, &secret);
    }
    secret
}

fn init_state(config: Config) -> AppState {
    let _ = std::fs::create_dir_all(&config.data_dir);
    let db_path = config.data_dir.join("openpushup.db");
    let conn = Connection::open(&db_path)
        .unwrap_or_else(|e| panic!("cannot open database {}: {e}", db_path.display()));
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")
        .expect("pragma setup");
    conn.execute_batch(SCHEMA).expect("schema setup");
    // Migration für bestehende Datenbanken: Spalte für den Zusatz-Beweis.
    if conn.prepare("SELECT extra_proof_json FROM entries LIMIT 1").is_err() {
        let _ = conn.execute_batch("ALTER TABLE entries ADD COLUMN extra_proof_json TEXT;");
    }
    let secret = load_or_create_secret(&config.data_dir);
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .expect("http client");
    AppState {
        db: Arc::new(Mutex::new(conn)),
        secret: Arc::new(secret),
        config: Arc::new(config),
        http,
    }
}

fn cors_layer(config: &Config) -> CorsLayer {
    let base = CorsLayer::new()
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers(Any)
        .max_age(Duration::from_secs(86_400));
    match &config.allowed_origins {
        Some(list) if !list.is_empty() => {
            let origins: Vec<HeaderValue> = list
                .iter()
                .filter_map(|o| HeaderValue::from_str(o).ok())
                .collect();
            if origins.is_empty() {
                base.allow_origin(Any)
            } else {
                base.allow_origin(AllowOrigin::list(origins))
            }
        }
        _ => base.allow_origin(Any),
    }
}

/// Builds the complete application (API + static web app).
pub fn create_app(config: Config) -> Router {
    let cors = cors_layer(&config);
    let state = init_state(config);
    Router::new()
        .route("/api/health", get(health))
        .route("/api/auth/providers", get(auth_providers))
        .route("/api/auth/register", post(auth_register))
        .route("/api/auth/login", post(auth_login))
        .route("/api/auth/oauth/exchange", post(oauth_exchange))
        .route("/api/auth/oauth/{provider}/start", get(oauth_start))
        .route("/api/auth/oauth/{provider}/callback", get(oauth_callback))
        .route("/api/state", get(get_state))
        .route("/api/challenge", put(put_challenge))
        .route("/api/profile", patch(patch_profile))
        .route("/api/entries/{date}", put(put_entry))
        .route("/api/proofs", post(post_proof))
        .route("/api/friends", get(get_friends))
        .route("/api/friends/request", post(friend_request))
        .route("/api/friends/respond", post(friend_respond))
        .route("/api/friends/{id}", delete(friend_delete))
        .route("/api/friends/{id}/nudge", post(friend_nudge))
        .route("/api/nudges/seen", post(nudges_seen))
        .route("/api/card/publish", post(card_publish))
        .route("/api/public/card/{token}", get(public_card))
        .fallback(fallback)
        .layer(DefaultBodyLimit::max(2 * 1024 * 1024))
        .layer(cors)
        .with_state(state)
}

/// Runs the server on `0.0.0.0:$PORT` (default 3001).
pub async fn run() {
    let config = Config::from_env();
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(3001);
    let data_dir_display = config.data_dir.display().to_string();
    let app = create_app(config);
    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Open Push-Up Server konnte Port {port} nicht öffnen: {e}");
            std::process::exit(1);
        }
    };
    println!("Open Push-Up Server läuft auf http://0.0.0.0:{port} (Daten: {data_dir_display})");
    if let Err(e) = axum::serve(listener, app).await {
        eprintln!("Open Push-Up Server wurde beendet: {e}");
        std::process::exit(1);
    }
}
