//! OAuth integration tests for Google + GitHub against a local mock provider.

use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use opu_server::{create_app, Config};
use reqwest::Client;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct Mock {
    inner: Arc<Mutex<MockData>>,
}

#[derive(Clone)]
struct MockData {
    google_sub: String,
    google_email: String,
    google_verified: bool,
    google_name: String,
    github_id: i64,
    github_login: String,
    github_name: String,
    github_email: Option<String>,
    github_emails: Vec<Value>,
}

impl Default for MockData {
    fn default() -> Self {
        MockData {
            google_sub: "g-sub-1".to_string(),
            google_email: "neuling@example.com".to_string(),
            google_verified: true,
            google_name: "Neue Person".to_string(),
            github_id: 777,
            github_login: "octo".to_string(),
            github_name: "Octo Cat".to_string(),
            github_email: None,
            github_emails: vec![json!({ "email": "octo@example.com", "primary": true, "verified": true })],
        }
    }
}

async fn mock_google_token() -> Json<Value> {
    Json(json!({ "access_token": "g-token", "token_type": "Bearer", "expires_in": 3600 }))
}

async fn mock_github_token() -> Json<Value> {
    Json(json!({ "access_token": "gh-token", "token_type": "bearer", "scope": "read:user,user:email" }))
}

async fn mock_google_userinfo(State(mock): State<Mock>) -> Json<Value> {
    let m = mock.inner.lock().unwrap();
    Json(json!({
        "sub": m.google_sub,
        "email": m.google_email,
        "email_verified": m.google_verified,
        "name": m.google_name,
        "picture": "https://example.org/p.png"
    }))
}

async fn mock_github_user(State(mock): State<Mock>) -> Json<Value> {
    let m = mock.inner.lock().unwrap();
    Json(json!({
        "id": m.github_id,
        "login": m.github_login,
        "name": m.github_name,
        "email": m.github_email,
        "avatar_url": "https://example.org/a.png"
    }))
}

async fn mock_github_emails(State(mock): State<Mock>) -> Json<Value> {
    Json(Value::Array(mock.inner.lock().unwrap().github_emails.clone()))
}

fn unique_dir(tag: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("opu-{tag}-{}-{nanos}", std::process::id()))
}

struct App {
    base: String,
    dir: std::path::PathBuf,
    handle: tokio::task::JoinHandle<()>,
}

impl Drop for App {
    fn drop(&mut self) {
        self.handle.abort();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn start_app(tag: &str, configure: impl FnOnce(&mut Config)) -> App {
    let dir = unique_dir(tag);
    std::fs::create_dir_all(&dir).unwrap();
    let mut cfg = Config::default();
    cfg.data_dir = dir.join("data");
    cfg.dist_dir = dir.join("dist");
    configure(&mut cfg);
    let app = create_app(cfg);
    // Bind synchronously, then hand the listener to the background server task.
    let std_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = std_listener.local_addr().unwrap();
    std_listener.set_nonblocking(true).unwrap();
    let handle = tokio::spawn(async move {
        let listener = tokio::net::TcpListener::from_std(std_listener).unwrap();
        let _ = axum::serve(listener, app).await;
    });
    App {
        base: format!("http://{addr}"),
        dir,
        handle,
    }
}

fn no_redirect_client() -> Client {
    Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap()
}

fn query_param(url: &str, key: &str) -> Option<String> {
    let q = url.split_once('?')?.1;
    url::form_urlencoded::parse(q.as_bytes())
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
}

fn encode_query(pairs: &[(&str, &str)]) -> String {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs {
        ser.append_pair(k, v);
    }
    ser.finish()
}

/// Calls `/api/auth/oauth/{provider}/start`. Returns (status, location, state).
async fn begin(client: &Client, base: &str, provider: &str, redirect: Option<&str>) -> (u16, String, String) {
    let mut url = format!("{base}/api/auth/oauth/{provider}/start");
    if let Some(r) = redirect {
        url.push('?');
        url.push_str(&encode_query(&[("redirect", r)]));
    }
    let res = client.get(&url).send().await.unwrap();
    let status = res.status().as_u16();
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let state = query_param(&loc, "state").unwrap_or_default();
    (status, loc, state)
}

/// Calls the provider callback with extra query params. Returns (status, location, json body).
async fn callback(client: &Client, base: &str, provider: &str, params: &[(&str, &str)]) -> (u16, String, Value) {
    let url = format!("{base}/api/auth/oauth/{provider}/callback?{}", encode_query(params));
    let res = client.get(&url).send().await.unwrap();
    let status = res.status().as_u16();
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = res.bytes().await.unwrap();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, loc, val)
}

async fn exchange(client: &Client, base: &str, body: Value) -> (u16, Value) {
    let res = client
        .post(format!("{base}/api/auth/oauth/exchange"))
        .json(&body)
        .send()
        .await
        .unwrap();
    let status = res.status().as_u16();
    let bytes = res.bytes().await.unwrap();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

async fn get_json(client: &Client, url: &str) -> (u16, Value) {
    let res = client.get(url).send().await.unwrap();
    let status = res.status().as_u16();
    let bytes = res.bytes().await.unwrap();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

fn challenge(start: &str, exercise: &str, proof_mode: bool) -> Value {
    json!({
        "startDate": start,
        "exerciseId": exercise,
        "proofMode": proof_mode,
        "reminderEnabled": true,
        "reminderTime": "19:00"
    })
}

fn fp(seed: i64) -> String {
    let mut x: u64 = ((seed as u64) + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let mut frames: Vec<String> = Vec::new();
    for _ in 0..6 {
        x ^= x >> 33;
        x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
        x ^= x >> 29;
        frames.push(format!("{x:016x}"));
    }
    frames.join(",")
}

fn proof_json(seed: i64) -> Value {
    json!({
        "hash": format!("{seed:064x}"),
        "fingerprint": fp(seed),
        "aiReps": 7,
        "durationMs": 6500,
        "engine": "mock",
        "at": "2027-01-01T10:00:00.000Z",
        "aiVerified": true
    })
}

#[tokio::test]
async fn unconfigured_providers_report_clear_errors() {
    let app = start_app("oauth-off", |_cfg| {});
    let client = Client::new();

    let (s, j) = get_json(&client, &format!("{}/api/auth/providers", app.base)).await;
    assert_eq!(s, 200);
    assert_eq!(j, json!({ "google": false, "github": false, "email": true }));

    let nc = no_redirect_client();
    for provider in ["google", "github"] {
        let (s, loc, state) = begin(&nc, &app.base, provider, None).await;
        assert_eq!(s, 503, "{provider}");
        assert!(loc.is_empty());
        assert!(state.is_empty());
        // The body carries the structured error.
        let res = nc
            .get(format!("{}/api/auth/oauth/{provider}/start", app.base))
            .send()
            .await
            .unwrap();
        assert_eq!(res.status().as_u16(), 503);
        let j: Value = serde_json::from_slice(&res.bytes().await.unwrap()).unwrap();
        assert_eq!(j["error"], "provider_not_configured");
        assert_eq!(j["provider"], provider);
    }

    // Unknown provider -> 404.
    let (s, _, _) = begin(&nc, &app.base, "apple", None).await;
    assert_eq!(s, 404);
    let (s, _, _) = begin(&nc, &app.base, "apple", Some("de.openpushup.app://oauth-callback")).await;
    assert_eq!(s, 404);

    // Exchange with unknown code is rejected even when no provider is configured.
    let (s, j) = exchange(&Client::new(), &app.base, json!({ "code": "nope" })).await;
    assert_eq!(s, 400);
    assert_eq!(j["error"], "invalid_code");
}

#[tokio::test]
async fn oauth_google_and_github_flow() {
    // ---- mock provider ----
    let mock = Mock { inner: Arc::new(Mutex::new(MockData::default())) };
    let mock_app = Router::new()
        .route("/google/token", post(mock_google_token))
        .route("/google/userinfo", get(mock_google_userinfo))
        .route("/github/token", post(mock_github_token))
        .route("/github/user", get(mock_github_user))
        .route("/github/user/emails", get(mock_github_emails))
        .with_state(mock.clone());
    let mock_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_addr = mock_listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(mock_listener, mock_app).await;
    });
    let mock_base = format!("http://{mock_addr}");

    let app = start_app("oauth-on", |cfg| {
        cfg.public_url = Some("https://app.example.org".to_string());
        cfg.google_client_id = Some("gid".to_string());
        cfg.google_client_secret = Some("gsecret".to_string());
        cfg.github_client_id = Some("ghid".to_string());
        cfg.github_client_secret = Some("ghsecret".to_string());
        cfg.google_auth_url = format!("{mock_base}/google/auth");
        cfg.google_token_url = format!("{mock_base}/google/token");
        cfg.google_userinfo_url = format!("{mock_base}/google/userinfo");
        cfg.github_auth_url = format!("{mock_base}/github/auth");
        cfg.github_token_url = format!("{mock_base}/github/token");
        cfg.github_api_url = format!("{mock_base}/github");
    });
    let base = app.base.clone();
    let client = Client::new();
    let nc = no_redirect_client();

    // ---- providers ----
    let (s, j) = get_json(&client, &format!("{base}/api/auth/providers")).await;
    assert_eq!(s, 200);
    assert_eq!(j, json!({ "google": true, "github": true, "email": true }));

    // ---- redirect whitelist ----
    for bad in [
        "https://evil.example.com/x",
        "javascript:alert(1)",
        "de.openpushup.app://evil",
        "de.openpushup.app://oauth-callback.evil.com",
        "https://app.example.org.evil.com/cb",
        "ftp://localhost/x",
        "not a url",
    ] {
        let (s, loc, _) = begin(&nc, &base, "google", Some(bad)).await;
        assert_eq!(s, 400, "expected reject for {bad}");
        assert!(loc.is_empty(), "no redirect for {bad}");
    }
    let req_origin = format!("http://127.0.0.1:{}", base.rsplit(':').next().unwrap());
    for good in [
        "de.openpushup.app://oauth-callback".to_string(),
        "http://localhost:5173/oauth-callback".to_string(),
        "http://127.0.0.1:8787/cb".to_string(),
        "https://app.example.org/oauth-callback".to_string(),
        format!("{req_origin}/oauth-callback"),
    ] {
        let (s, loc, state) = begin(&nc, &base, "google", Some(&good)).await;
        assert_eq!(s, 302, "expected allow for {good}");
        assert!(loc.starts_with(&format!("{mock_base}/google/auth?")), "{loc}");
        assert!(!state.is_empty());
        assert_eq!(query_param(&loc, "client_id").as_deref(), Some("gid"));
        assert_eq!(
            query_param(&loc, "redirect_uri").as_deref(),
            Some("https://app.example.org/api/auth/oauth/google/callback")
        );
        assert_eq!(query_param(&loc, "response_type").as_deref(), Some("code"));
        assert_eq!(query_param(&loc, "scope").as_deref(), Some("openid email profile"));
    }
    // Bad redirect for GitHub is rejected as well.
    let (s, _, _) = begin(&nc, &base, "github", Some("https://evil.example.com/x")).await;
    assert_eq!(s, 400);

    // Default redirect (no ?redirect) -> PUBLIC_URL + /oauth-callback, GitHub authorize URL.
    let (s, loc, state) = begin(&nc, &base, "github", None).await;
    assert_eq!(s, 302);
    assert!(loc.starts_with(&format!("{mock_base}/github/auth?")), "{loc}");
    assert_eq!(query_param(&loc, "client_id").as_deref(), Some("ghid"));
    assert_eq!(query_param(&loc, "scope").as_deref(), Some("read:user user:email"));
    assert_eq!(
        query_param(&loc, "redirect_uri").as_deref(),
        Some("https://app.example.org/api/auth/oauth/github/callback")
    );
    assert!(!state.is_empty());

    // ---- Google: new account + local progress import ----
    let redirect = "de.openpushup.app://oauth-callback";
    let (s, _, state_g) = begin(&nc, &base, "google", Some(redirect)).await;
    assert_eq!(s, 302);
    let (s, loc, _) = callback(&nc, &base, "google", &[("code", "auth-code-1"), ("state", &state_g)]).await;
    assert_eq!(s, 302);
    assert!(loc.starts_with("de.openpushup.app://oauth-callback?"), "{loc}");
    let ticket = query_param(&loc, "oauth_code").expect("ticket in redirect");
    assert!(ticket.len() >= 16);
    assert_eq!(query_param(&loc, "provider").as_deref(), Some("google"));
    assert_eq!(query_param(&loc, "oauth_error"), None);

    let (s, ex) = exchange(
        &client,
        &base,
        json!({
            "code": ticket,
            "displayName": "Alex",
            "challenge": challenge("2027-01-01", "pushups", true),
            "entries": {
                "2027-01-01": { "reps": 1, "sets": [1], "proofRequired": true, "proof": proof_json(301) },
                "2026-12-31": { "reps": 99, "sets": [99] }
            }
        }),
    )
    .await;
    assert_eq!(s, 200, "{ex}");
    let token_a = ex["token"].as_str().unwrap().to_string();
    assert!(token_a.contains('.'));
    let uid_a = ex["user"]["id"].as_i64().unwrap();
    assert_eq!(ex["user"]["email"], "neuling@example.com");
    assert_eq!(ex["user"]["displayName"], "Alex");
    assert_eq!(ex["user"]["username"], "neueperson");
    assert_eq!(ex["challenge"]["startDate"], "2027-01-01");
    assert_eq!(ex["challenge"]["exerciseId"], "pushups");
    assert_eq!(ex["challenge"]["proofMode"], true);
    assert_eq!(ex["entries"]["2027-01-01"]["reps"], 1);
    assert_eq!(ex["entries"]["2027-01-01"]["proof"]["aiReps"], 7);
    assert_eq!(ex["entries"]["2027-01-01"]["proof"]["aiVerified"], true);
    assert!(ex["entries"].get("2026-12-31").is_none());
    assert!(ex["nudges"].is_array());

    // The issued token is a normal session token.
    let (s, _) = get_json(&client, &format!("{base}/api/state")).await;
    assert_eq!(s, 401);
    let res = client
        .get(format!("{base}/api/state"))
        .header("authorization", format!("Bearer {token_a}"))
        .header("x-local-date", "2027-01-01")
        .send()
        .await
        .unwrap();
    assert_eq!(res.status().as_u16(), 200);
    let st: Value = serde_json::from_slice(&res.bytes().await.unwrap()).unwrap();
    assert_eq!(st["user"]["id"], uid_a);
    assert_eq!(st["user"]["displayName"], "Alex");
    assert_eq!(st["challenge"]["startDate"], "2027-01-01");

    // The imported proof is globally blocked for other accounts.
    let (s, reg) = {
        let res = client
            .post(format!("{base}/api/auth/register"))
            .json(&json!({
                "email": "other-proof@example.com",
                "username": "proofprobe",
                "displayName": "Probe",
                "password": "password123",
                "challenge": challenge("2027-01-01", "pushups", true)
            }))
            .send()
            .await
            .unwrap();
        (res.status().as_u16(), res.json::<Value>().await.unwrap())
    };
    assert_eq!(s, 201, "{reg}");
    let token_p = reg["token"].as_str().unwrap().to_string();
    let res = client
        .post(format!("{base}/api/proofs"))
        .header("authorization", format!("Bearer {token_p}"))
        .json(&json!({
            "date": "2027-01-02",
            "hash": format!("{:064x}", 999),
            "fingerprint": fp(301),
            "aiReps": 5,
            "durationMs": 6000,
            "engine": "mock"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status().as_u16(), 409);
    let j: Value = res.json().await.unwrap();
    assert_eq!(j["error"], "duplicate_video");

    // Ticket is single-use.
    let (s, j) = exchange(&client, &base, json!({ "code": ticket })).await;
    assert_eq!(s, 400);
    assert_eq!(j["error"], "invalid_code");

    // ---- Google: same identity logs in again, existing progress is kept ----
    let (s, _, state_g2) = begin(&nc, &base, "google", Some(redirect)).await;
    assert_eq!(s, 302);
    let (s, loc, _) = callback(&nc, &base, "google", &[("code", "auth-code-2"), ("state", &state_g2)]).await;
    assert_eq!(s, 302);
    let ticket2 = query_param(&loc, "oauth_code").unwrap();
    let (s, ex2) = exchange(
        &client,
        &base,
        json!({
            "code": ticket2,
            "challenge": challenge("2027-02-01", "squats", false),
            "entries": { "2027-02-01": { "reps": 5, "sets": [5] } }
        }),
    )
    .await;
    assert_eq!(s, 200, "{ex2}");
    assert_eq!(ex2["user"]["id"], uid_a);
    assert_eq!(ex2["user"]["displayName"], "Alex");
    assert_eq!(ex2["challenge"]["startDate"], "2027-01-01"); // not overwritten
    assert_eq!(ex2["challenge"]["exerciseId"], "pushups");
    assert_eq!(ex2["entries"]["2027-01-01"]["proof"]["aiReps"], 7);
    assert!(ex2["entries"].get("2027-02-01").is_none());
    let token_a2 = ex2["token"].as_str().unwrap().to_string();
    assert_ne!(token_a2, token_a);

    // ---- Google: links to an existing email/password account ----
    let (s, reg) = {
        let res = client
            .post(format!("{base}/api/auth/register"))
            .json(&json!({
                "email": "linked@example.com",
                "username": "linked",
                "displayName": "Linked",
                "password": "password123",
                "challenge": challenge("2027-01-01", "squats", false)
            }))
            .send()
            .await
            .unwrap();
        (res.status().as_u16(), res.json::<Value>().await.unwrap())
    };
    assert_eq!(s, 201, "{reg}");
    let uid_l = reg["user"]["id"].as_i64().unwrap();
    {
        let mut m = mock.inner.lock().unwrap();
        m.google_sub = "g-sub-linked".to_string();
        m.google_email = "linked@example.com".to_string();
        m.google_name = "Linked Google".to_string();
    }
    let (s, _, state_l) = begin(&nc, &base, "google", Some("http://localhost:5173/oauth-callback")).await;
    assert_eq!(s, 302);
    let (s, loc, _) = callback(&nc, &base, "google", &[("code", "link-code"), ("state", &state_l)]).await;
    assert_eq!(s, 302);
    assert!(loc.starts_with("http://localhost:5173/oauth-callback?"), "{loc}");
    let ticket_l = query_param(&loc, "oauth_code").unwrap();
    let (s, exl) = exchange(
        &client,
        &base,
        json!({
            "code": ticket_l,
            "challenge": challenge("2027-02-01", "pullups", false),
            "entries": { "2027-02-01": { "reps": 5, "sets": [5] } }
        }),
    )
    .await;
    assert_eq!(s, 200, "{exl}");
    assert_eq!(exl["user"]["id"], uid_l); // linked, not a new account
    assert_eq!(exl["user"]["displayName"], "Linked");
    assert_eq!(exl["challenge"]["startDate"], "2027-01-01");
    assert_eq!(exl["challenge"]["exerciseId"], "squats");
    assert!(exl["entries"].get("2027-02-01").is_none());

    // The password login still works for the linked account.
    let res = client
        .post(format!("{base}/api/auth/login"))
        .json(&json!({ "login": "linked", "password": "password123" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status().as_u16(), 200);

    // ---- GitHub: new account, verified email from /user/emails ----
    let (s, _, state_gh) = begin(&nc, &base, "github", Some(redirect)).await;
    assert_eq!(s, 302);
    let (s, loc, _) = callback(&nc, &base, "github", &[("code", "gh-code-1"), ("state", &state_gh)]).await;
    assert_eq!(s, 302);
    assert!(loc.starts_with("de.openpushup.app://oauth-callback?"), "{loc}");
    let ticket_gh = query_param(&loc, "oauth_code").unwrap();
    assert_eq!(query_param(&loc, "provider").as_deref(), Some("github"));
    let (s, exgh) = exchange(&client, &base, json!({ "code": ticket_gh, "displayName": "Oktavia" })).await;
    assert_eq!(s, 200, "{exgh}");
    let uid_gh = exgh["user"]["id"].as_i64().unwrap();
    assert_eq!(exgh["user"]["email"], "octo@example.com");
    assert_eq!(exgh["user"]["username"], "octo");
    assert_eq!(exgh["user"]["displayName"], "Oktavia");
    assert!(exgh["challenge"].is_null());
    assert!(exgh["entries"].as_object().unwrap().is_empty());
    let token_gh = exgh["token"].as_str().unwrap().to_string();
    let res = client
        .get(format!("{base}/api/state"))
        .header("authorization", format!("Bearer {token_gh}"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status().as_u16(), 200);

    // GitHub again: same provider id -> same account, username collision handled.
    {
        let mut m = mock.inner.lock().unwrap();
        m.github_id = 778;
        m.github_login = "octo".to_string(); // username "octo" is taken -> suffix
        m.github_name = "Octo Two".to_string();
        m.github_emails = vec![json!({ "email": "octo2@example.com", "primary": true, "verified": true })];
    }
    let (s, _, state_gh2) = begin(&nc, &base, "github", Some(redirect)).await;
    assert_eq!(s, 302);
    let (s, loc, _) = callback(&nc, &base, "github", &[("code", "gh-code-2"), ("state", &state_gh2)]).await;
    assert_eq!(s, 302);
    let ticket_gh2 = query_param(&loc, "oauth_code").unwrap();
    let (s, exgh2) = exchange(&client, &base, json!({ "code": ticket_gh2 })).await;
    assert_eq!(s, 200, "{exgh2}");
    assert_ne!(exgh2["user"]["id"].as_i64().unwrap(), uid_gh);
    assert_eq!(exgh2["user"]["username"], "octo1");
    assert_eq!(exgh2["user"]["email"], "octo2@example.com");
    assert_eq!(exgh2["user"]["displayName"], "Octo Two");

    // ---- error paths ----
    // Provider error param -> redirected with oauth_error.
    let (s, _, state_err) = begin(&nc, &base, "google", Some(redirect)).await;
    assert_eq!(s, 302);
    let (s, loc, _) = callback(&nc, &base, "google", &[("error", "access_denied"), ("state", &state_err)]).await;
    assert_eq!(s, 302);
    assert_eq!(query_param(&loc, "oauth_error").as_deref(), Some("access_denied"));
    assert_eq!(query_param(&loc, "oauth_code"), None);

    // Missing code -> oauth_error=missing_code.
    let (s, _, state_mc) = begin(&nc, &base, "google", Some(redirect)).await;
    assert_eq!(s, 302);
    let (s, loc, _) = callback(&nc, &base, "google", &[("state", &state_mc)]).await;
    assert_eq!(s, 302);
    assert_eq!(query_param(&loc, "oauth_error").as_deref(), Some("missing_code"));

    // Google account without verified email -> oauth_error=email_unavailable.
    {
        let mut m = mock.inner.lock().unwrap();
        m.google_sub = "g-sub-unverified".to_string();
        m.google_email = "unverified@example.com".to_string();
        m.google_verified = false;
    }
    let (s, _, state_uv) = begin(&nc, &base, "google", Some(redirect)).await;
    assert_eq!(s, 302);
    let (s, loc, _) = callback(&nc, &base, "google", &[("code", "uv-code"), ("state", &state_uv)]).await;
    assert_eq!(s, 302);
    assert_eq!(query_param(&loc, "oauth_error").as_deref(), Some("email_unavailable"));
    {
        let mut m = mock.inner.lock().unwrap();
        m.google_verified = true;
    }

    // GitHub account without any verified email -> oauth_error=email_unavailable.
    {
        let mut m = mock.inner.lock().unwrap();
        m.github_id = 888;
        m.github_login = "hidden".to_string();
        m.github_emails = vec![json!({ "email": "hidden@example.com", "primary": true, "verified": false })];
    }
    let (s, _, state_hi) = begin(&nc, &base, "github", Some(redirect)).await;
    assert_eq!(s, 302);
    let (s, loc, _) = callback(&nc, &base, "github", &[("code", "hi-code"), ("state", &state_hi)]).await;
    assert_eq!(s, 302);
    assert_eq!(query_param(&loc, "oauth_error").as_deref(), Some("email_unavailable"));

    // Invalid / missing state -> 400 JSON.
    let (s, _, j) = callback(&nc, &base, "google", &[("code", "x"), ("state", "unknown-state")]).await;
    assert_eq!(s, 400);
    assert_eq!(j["error"], "invalid_state");
    let (s, _, j) = callback(&nc, &base, "google", &[("code", "x")]).await;
    assert_eq!(s, 400);
    assert_eq!(j["error"], "invalid_state");

    // State is single-use.
    let (s, _, state_su) = begin(&nc, &base, "google", Some(redirect)).await;
    assert_eq!(s, 302);
    let (s, _, _) = callback(&nc, &base, "google", &[("code", "c1"), ("state", &state_su)]).await;
    assert_eq!(s, 302);
    let (s, _, j) = callback(&nc, &base, "google", &[("code", "c2"), ("state", &state_su)]).await;
    assert_eq!(s, 400);
    assert_eq!(j["error"], "invalid_state");

    // State bound to the provider that started it.
    let (s, _, state_gp) = begin(&nc, &base, "github", Some(redirect)).await;
    assert_eq!(s, 302);
    let (s, _, j) = callback(&nc, &base, "google", &[("code", "c1"), ("state", &state_gp)]).await;
    assert_eq!(s, 400);
    assert_eq!(j["error"], "invalid_state");

    // Invalid exchange codes.
    for body in [json!({ "code": "does-not-exist" }), json!({}), json!({ "code": "" })] {
        let (s, j) = exchange(&client, &base, body.clone()).await;
        assert_eq!(s, 400, "{body}");
        assert_eq!(j["error"], "invalid_code");
    }

    // Unknown provider on callback.
    let (s, _, _) = callback(&nc, &base, "apple", &[("code", "x"), ("state", "y")]).await;
    assert_eq!(s, 404);
}
