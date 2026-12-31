//! Integration tests for the Open Push-Up REST API (port of the former Node API tests).

use opu_server::{create_app, Config};
use reqwest::Client;
use serde_json::{json, Value};
use std::path::PathBuf;

struct TestServer {
    base: String,
    dir: PathBuf,
    client: Client,
    handle: tokio::task::JoinHandle<()>,
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.handle.abort();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn unique_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("opu-{tag}-{}-{nanos}", std::process::id()))
}

async fn start_server(tag: &str, with_dist: bool) -> TestServer {
    let dir = unique_dir(tag);
    std::fs::create_dir_all(&dir).unwrap();
    let mut cfg = Config::default();
    cfg.data_dir = dir.join("data");
    cfg.dist_dir = dir.join("dist");
    if with_dist {
        std::fs::create_dir_all(cfg.dist_dir.join("assets")).unwrap();
        std::fs::write(cfg.dist_dir.join("index.html"), "<!doctype html><title>Open Push-Up</title>SPA").unwrap();
        std::fs::write(cfg.dist_dir.join("assets/app.js"), "console.log('opu');").unwrap();
        std::fs::write(dir.join("secret.txt"), "top-secret").unwrap();
    }
    let app = create_app(cfg);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    TestServer {
        base: format!("http://{addr}"),
        dir,
        client: Client::new(),
        handle,
    }
}

#[derive(Default)]
struct Call<'a> {
    token: Option<&'a str>,
    today: Option<&'a str>,
    body: Option<Value>,
}

async fn api(srv: &TestServer, method: &str, path: &str, call: Call<'_>) -> (u16, Value) {
    let mut req = srv
        .client
        .request(
            reqwest::Method::from_bytes(method.as_bytes()).unwrap(),
            format!("{}{}", srv.base, path),
        );
    if let Some(t) = call.token {
        req = req.header("authorization", format!("Bearer {t}"));
    }
    if let Some(d) = call.today {
        req = req.header("x-local-date", d);
    }
    if let Some(b) = call.body {
        req = req.json(&b);
    }
    let res = req.send().await.unwrap();
    let status = res.status().as_u16();
    let bytes = res.bytes().await.unwrap();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

async fn get(srv: &TestServer, path: &str, token: Option<&str>, today: Option<&str>) -> (u16, Value) {
    api(srv, "GET", path, Call { token, today, body: None }).await
}

async fn post(srv: &TestServer, path: &str, token: Option<&str>, today: Option<&str>, body: Value) -> (u16, Value) {
    api(srv, "POST", path, Call { token, today, body: Some(body) }).await
}

async fn put(srv: &TestServer, path: &str, token: Option<&str>, body: Value) -> (u16, Value) {
    api(srv, "PUT", path, Call { token, body: Some(body), ..Default::default() }).await
}

async fn patch(srv: &TestServer, path: &str, token: Option<&str>, body: Value) -> (u16, Value) {
    api(srv, "PATCH", path, Call { token, body: Some(body), ..Default::default() }).await
}

async fn delete(srv: &TestServer, path: &str, token: Option<&str>) -> (u16, Value) {
    api(srv, "DELETE", path, Call { token, ..Default::default() }).await
}

fn challenge2027(proof_mode: bool) -> Value {
    json!({
        "startDate": "2027-01-01",
        "exerciseId": "pushups",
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

fn hash(seed: i64) -> String {
    format!("{seed:064x}")
}

fn proof_body(seed: i64, date: &str, over: Option<Value>) -> Value {
    let mut v = json!({
        "date": date,
        "hash": hash(seed),
        "fingerprint": fp(seed),
        "aiReps": 5,
        "durationMs": 6000,
        "engine": "test"
    });
    if let Some(Value::Object(o)) = over {
        if let Value::Object(m) = &mut v {
            for (k, val) in o {
                m.insert(k, val);
            }
        }
    }
    v
}

#[tokio::test]
async fn full_api_flow() {
    let srv = start_server("api", false).await;

    // ---- health endpoint ----
    let (s, j) = get(&srv, "/api/health", None, None).await;
    assert_eq!(s, 200);
    assert_eq!(j["ok"], true);
    assert_eq!(j["name"], "Open Push-Up");

    // ---- registration validates input and rejects duplicates ----
    let (s, alice) = post(
        &srv,
        "/api/auth/register",
        None,
        None,
        json!({
            "email": "Alice@Example.com",
            "username": "@Alice",
            "displayName": "Alice",
            "password": "password123",
            "challenge": challenge2027(true)
        }),
    )
    .await;
    assert_eq!(s, 201, "{alice}");
    assert_eq!(alice["user"]["username"], "alice");
    assert_eq!(alice["user"]["email"], "alice@example.com");
    assert_eq!(alice["user"]["displayName"], "Alice");
    assert_eq!(alice["challenge"]["proofMode"], true);
    assert!(alice["entries"].is_object());
    assert!(alice["nudges"].is_array());
    let token_alice = alice["token"].as_str().unwrap().to_string();
    let id_alice = alice["user"]["id"].as_i64().unwrap();
    assert!(id_alice > 0);

    let (s, j) = post(
        &srv,
        "/api/auth/register",
        None,
        None,
        json!({ "email": "other@example.com", "username": "alice", "displayName": "Other", "password": "password123" }),
    )
    .await;
    assert_eq!(s, 409);
    assert_eq!(j["error"], "username_taken");

    let (s, j) = post(
        &srv,
        "/api/auth/register",
        None,
        None,
        json!({ "email": "alice@example.com", "username": "alice2", "displayName": "Other", "password": "password123" }),
    )
    .await;
    assert_eq!(s, 409);
    assert_eq!(j["error"], "email_taken");

    for bad in [
        json!({ "email": "nope", "username": "validname", "displayName": "X", "password": "password123" }),
        json!({ "email": "ok@example.com", "username": "a!", "displayName": "X", "password": "password123" }),
        json!({ "email": "ok@example.com", "username": "validname", "displayName": "X", "password": "short" }),
        json!({ "email": "ok@example.com", "username": "validname", "displayName": "", "password": "password123" }),
        json!({ "email": "ok@example.com", "username": "ab", "displayName": "X", "password": "password123" }),
        json!({}),
    ] {
        let (s, j) = post(&srv, "/api/auth/register", None, None, bad.clone()).await;
        assert_eq!(s, 400, "{bad} -> {j}");
        assert!(j["error"].is_string());
    }

    let (s, bob) = post(
        &srv,
        "/api/auth/register",
        None,
        None,
        json!({ "email": "bob@example.com", "username": "bob", "displayName": "Bob", "password": "password123", "challenge": challenge2027(false) }),
    )
    .await;
    assert_eq!(s, 201, "{bob}");
    let token_bob = bob["token"].as_str().unwrap().to_string();
    let id_bob = bob["user"]["id"].as_i64().unwrap();

    let (s, carol) = post(
        &srv,
        "/api/auth/register",
        None,
        None,
        json!({ "email": "carol@example.com", "username": "carol", "displayName": "Carol", "password": "password123", "challenge": challenge2027(false) }),
    )
    .await;
    assert_eq!(s, 201, "{carol}");
    let token_carol = carol["token"].as_str().unwrap().to_string();
    let id_carol = carol["user"]["id"].as_i64().unwrap();

    // ---- login and auth ----
    let (s, _) = post(&srv, "/api/auth/login", None, None, json!({ "login": "alice", "password": "wrongpassword" })).await;
    assert_eq!(s, 401);
    let (s, j) = post(&srv, "/api/auth/login", None, None, json!({ "login": "alice@example.com", "password": "password123" })).await;
    assert_eq!(s, 200);
    assert_eq!(j["user"]["username"], "alice");
    let (s, _) = post(&srv, "/api/auth/login", None, None, json!({ "login": "@Alice", "password": "password123" })).await;
    assert_eq!(s, 200);
    let (s, _) = post(&srv, "/api/auth/login", None, None, json!({ "login": "", "password": "" })).await;
    assert_eq!(s, 400);
    let (s, _) = post(&srv, "/api/auth/login", None, None, json!({ "login": "alice", "password": "password123" })).await;
    assert_eq!(s, 200);

    let (s, _) = get(&srv, "/api/state", None, None).await;
    assert_eq!(s, 401);
    let (s, _) = get(&srv, "/api/state", Some("abc.def"), None).await;
    assert_eq!(s, 401);
    let (s, _) = get(&srv, "/api/state", Some(""), None).await;
    assert_eq!(s, 401);
    let (s, st) = get(&srv, "/api/state", Some(&token_alice), None).await;
    assert_eq!(s, 200);
    assert_eq!(st["challenge"]["startDate"], "2027-01-01");
    assert_eq!(st["challenge"]["exerciseId"], "pushups");
    assert_eq!(st["user"]["id"], id_alice);
    assert!(st["challenge"]["customExercise"].is_null());

    // ---- entries: create, validate dates, preserve proofs ----
    let (s, r) = put(&srv, "/api/entries/2027-01-01", Some(&token_alice), json!({ "reps": 1, "sets": [1], "proofRequired": true })).await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["entry"]["reps"], 1);
    assert_eq!(r["entry"]["sets"], json!([1]));
    assert_eq!(r["entry"]["proofRequired"], true);
    assert!(r["entry"]["proof"].is_null());
    assert!(r["entry"]["maxTest"].is_null());
    assert!(r["entry"]["updatedAt"].is_string());

    let (s, r) = put(&srv, "/api/entries/2028-01-01", Some(&token_alice), json!({ "reps": 1, "sets": [1] })).await;
    assert_eq!(s, 400);
    assert_eq!(r["error"], "invalid_date");

    let (s, _) = put(&srv, "/api/entries/2027-01-01", Some(&token_bob), json!({ "reps": 1, "sets": [1] })).await;
    assert_eq!(s, 200);

    // Raw, broken JSON body -> 400 invalid_json (like the old Express handler).
    let res = srv
        .client
        .put(format!("{}/api/entries/2027-01-01", srv.base))
        .header("authorization", format!("Bearer {token_alice}"))
        .header("content-type", "application/json")
        .body("kaputt")
        .send()
        .await
        .unwrap();
    assert_eq!(res.status().as_u16(), 400);
    let j: Value = serde_json::from_slice(&res.bytes().await.unwrap()).unwrap();
    assert_eq!(j["error"], "invalid_json");

    // Unknown API route -> 404 JSON.
    let (s, j) = get(&srv, "/api/does-not-exist", None, None).await;
    assert_eq!(s, 404);
    assert_eq!(j["error"], "not_found");

    // ---- proofs: AI threshold, duplicates across accounts, same day guard ----
    let (s, r) = post(&srv, "/api/proofs", Some(&token_alice), None, proof_body(101, "2027-01-02", None)).await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["entry"]["proof"]["aiReps"], 5);
    assert_eq!(r["entry"]["proof"]["aiVerified"], true);
    assert_eq!(r["entry"]["proof"]["engine"], "test");
    assert_eq!(r["entry"]["proofRequired"], true);
    assert_eq!(r["entry"]["reps"], 0);

    let (s, r) = post(&srv, "/api/proofs", Some(&token_alice), None, proof_body(105, "2027-01-02", None)).await;
    assert_eq!(s, 409);
    assert_eq!(r["error"], "proof_exists");

    let (s, r) = post(&srv, "/api/proofs", Some(&token_bob), None, proof_body(101, "2027-01-02", None)).await;
    assert_eq!(s, 409);
    assert_eq!(r["error"], "duplicate_video");

    // near-duplicate fingerprint (one nibble different)
    let base_fp = fp(101);
    let mut chars: Vec<char> = base_fp.chars().collect();
    let last = chars.len() - 1;
    chars[last] = if chars[last] == '0' { '1' } else { '0' };
    let near: String = chars.into_iter().collect();
    let (s, r) = post(&srv, "/api/proofs", Some(&token_bob), None, proof_body(106, "2027-01-02", Some(json!({ "fingerprint": near })))).await;
    assert_eq!(s, 409);
    assert_eq!(r["error"], "duplicate_video");

    // AI found too few reps
    let (s, r) = post(&srv, "/api/proofs", Some(&token_carol), None, proof_body(103, "2027-01-02", Some(json!({ "aiReps": 2 })))).await;
    assert_eq!(s, 400);
    assert_eq!(r["error"], "invalid_proof");

    // invalid fingerprint / hash / duration
    let (s, _) = post(&srv, "/api/proofs", Some(&token_carol), None, proof_body(104, "2027-01-02", Some(json!({ "fingerprint": "zz" })))).await;
    assert_eq!(s, 400);
    let (s, _) = post(&srv, "/api/proofs", Some(&token_carol), None, proof_body(104, "2027-01-02", Some(json!({ "hash": "abc" })))).await;
    assert_eq!(s, 400);
    let (s, _) = post(&srv, "/api/proofs", Some(&token_carol), None, proof_body(104, "2027-01-02", Some(json!({ "durationMs": 100 })))).await;
    assert_eq!(s, 400);

    // distinct video from Carol is accepted
    let (s, r) = post(&srv, "/api/proofs", Some(&token_carol), None, proof_body(104, "2027-01-02", None)).await;
    assert_eq!(s, 200, "{r}");

    // proof outside the challenge window
    let (s, r) = post(&srv, "/api/proofs", Some(&token_alice), None, proof_body(107, "2028-02-01", None)).await;
    assert_eq!(s, 400);
    assert_eq!(r["error"], "invalid_date");

    // ---- challenge update (trust mode) and second entry keep the proof ----
    let (s, r) = put(&srv, "/api/challenge", Some(&token_alice), challenge2027(false)).await;
    assert_eq!(s, 200);
    assert_eq!(r["challenge"]["proofMode"], false);
    assert_eq!(r["challenge"]["reminderTime"], "19:00");
    let (s, r) = put(&srv, "/api/challenge", Some(&token_alice), json!({ "startDate": "kaputt" })).await;
    assert_eq!(s, 400);
    assert_eq!(r["error"], "invalid_challenge");

    let (s, r) = put(&srv, "/api/entries/2027-01-02", Some(&token_alice), json!({ "reps": 2, "sets": [2], "proofRequired": false })).await;
    assert_eq!(s, 200);
    assert_eq!(r["entry"]["reps"], 2);
    assert_eq!(r["entry"]["proof"]["aiReps"], 5);

    let (s, _) = put(&srv, "/api/entries/2027-01-01", Some(&token_bob), json!({ "reps": 1, "sets": [1] })).await;
    assert_eq!(s, 200);
    let (s, _) = put(&srv, "/api/entries/2027-01-02", Some(&token_bob), json!({ "reps": 2, "sets": [2] })).await;
    assert_eq!(s, 200);

    let (s, st) = get(&srv, "/api/state", Some(&token_alice), Some("2027-01-02")).await;
    assert_eq!(s, 200);
    assert_eq!(st["entries"]["2027-01-01"]["reps"], 1);
    assert_eq!(st["entries"]["2027-01-02"]["reps"], 2);
    assert_eq!(st["entries"]["2027-01-02"]["proof"]["aiReps"], 5);

    // ---- friend requests, acceptance and auto-accept ----
    let (s, _) = post(&srv, "/api/friends/request", Some(&token_carol), None, json!({ "username": "nobody" })).await;
    assert_eq!(s, 404);
    let (s, r) = post(&srv, "/api/friends/request", Some(&token_carol), None, json!({ "username": "carol" })).await;
    assert_eq!(s, 400);
    assert_eq!(r["error"], "self");
    let (s, r) = post(&srv, "/api/friends/request", Some(&token_carol), None, json!({ "username": "@@@" })).await;
    assert_eq!(s, 400);
    assert_eq!(r["error"], "invalid_username");

    let (s, r) = post(&srv, "/api/friends/request", Some(&token_alice), None, json!({ "username": "@Bob" })).await;
    assert_eq!(s, 201);
    assert_eq!(r["status"], "pending");
    let (s, r) = post(&srv, "/api/friends/request", Some(&token_alice), None, json!({ "username": "bob" })).await;
    assert_eq!(s, 409);
    assert_eq!(r["error"], "already_sent");

    let (s, r) = get(&srv, "/api/friends", Some(&token_bob), Some("2027-01-02")).await;
    assert_eq!(s, 200);
    assert_eq!(r["incoming"].as_array().unwrap().len(), 1);
    assert_eq!(r["incoming"][0]["username"], "alice");
    assert_eq!(r["incoming"][0]["displayName"], "Alice");
    let request_id = r["incoming"][0]["requestId"].as_i64().unwrap();
    assert!(r["friends"].as_array().unwrap().is_empty());
    assert!(r["outgoing"].as_array().unwrap().is_empty());

    let (s, r) = get(&srv, "/api/friends", Some(&token_alice), Some("2027-01-02")).await;
    assert_eq!(s, 200);
    assert_eq!(r["outgoing"].as_array().unwrap().len(), 1);
    assert!(r["friends"].as_array().unwrap().is_empty());

    let (s, _) = post(&srv, "/api/friends/respond", Some(&token_alice), None, json!({ "id": request_id, "accept": true })).await;
    assert_eq!(s, 404); // only the addressee can respond
    let (s, _) = post(&srv, "/api/friends/respond", Some(&token_bob), None, json!({ "id": request_id, "accept": false })).await;
    assert_eq!(s, 200);
    let (s, _) = post(&srv, "/api/friends/respond", Some(&token_bob), None, json!({ "id": request_id, "accept": true })).await;
    assert_eq!(s, 404);

    // Ask again and accept properly this time.
    let (s, _) = post(&srv, "/api/friends/request", Some(&token_alice), None, json!({ "username": "bob" })).await;
    assert_eq!(s, 201);
    let (_, r) = get(&srv, "/api/friends", Some(&token_bob), Some("2027-01-02")).await;
    let request_id = r["incoming"][0]["requestId"].as_i64().unwrap();
    let (s, _) = post(&srv, "/api/friends/respond", Some(&token_bob), None, json!({ "id": request_id, "accept": true })).await;
    assert_eq!(s, 200);

    let (s, r) = get(&srv, "/api/friends", Some(&token_alice), Some("2027-01-02")).await;
    assert_eq!(s, 200);
    let friends = r["friends"].as_array().unwrap();
    assert_eq!(friends.len(), 1);
    let bob = &friends[0];
    assert_eq!(bob["username"], "bob");
    assert_eq!(bob["id"], id_bob);
    let sum = &bob["summary"];
    assert_eq!(sum["daysDone"], 2);
    assert_eq!(sum["totalReps"], 3);
    assert_eq!(sum["weekDone"], 2);
    assert_eq!(sum["weekElapsed"], 2);
    assert_eq!(sum["currentStreak"], 2);
    assert_eq!(sum["exercise"], "Liegestütze");
    assert_eq!(sum["season"], "2027");
    assert_eq!(sum["todayComplete"], true);
    assert_eq!(sum["percentDays"], 0.5);
    assert!(sum["recent"].is_array());

    let (s, r) = get(&srv, "/api/friends", Some(&token_bob), Some("2027-01-02")).await;
    assert_eq!(s, 200);
    let alice = &r["friends"][0];
    assert_eq!(alice["username"], "alice");
    assert_eq!(alice["summary"]["daysDone"], 2);
    assert_eq!(alice["summary"]["totalReps"], 3);
    assert_eq!(alice["summary"]["verifiedDays"], 1);
    assert_eq!(alice["summary"]["aiRepsTotal"], 5);

    // Carol asks Bob (pending); Bob asks Carol -> auto-accept.
    let (s, r) = post(&srv, "/api/friends/request", Some(&token_carol), None, json!({ "username": "bob" })).await;
    assert_eq!(s, 201);
    assert_eq!(r["status"], "pending");
    let (s, r) = post(&srv, "/api/friends/request", Some(&token_bob), None, json!({ "username": "carol" })).await;
    assert_eq!(s, 200);
    assert_eq!(r["status"], "accepted");
    let (s, r) = get(&srv, "/api/friends", Some(&token_bob), Some("2027-01-02")).await;
    assert_eq!(s, 200);
    assert_eq!(r["friends"].as_array().unwrap().len(), 2);

    // ---- nudges only between friends, once per day, and can be marked seen ----
    let (s, r) = post(&srv, &format!("/api/friends/{id_carol}/nudge"), Some(&token_alice), Some("2027-01-02"), json!({})).await;
    assert_eq!(s, 403);
    assert_eq!(r["error"], "not_friends");
    let (s, _) = post(&srv, &format!("/api/friends/{id_bob}/nudge"), Some(&token_alice), Some("2027-01-02"), json!({})).await;
    assert_eq!(s, 201);
    let (s, r) = post(&srv, &format!("/api/friends/{id_bob}/nudge"), Some(&token_alice), Some("2027-01-02"), json!({})).await;
    assert_eq!(s, 409);
    assert_eq!(r["error"], "already_nudged");
    let (s, _) = post(&srv, &format!("/api/friends/{id_bob}/nudge"), Some(&token_alice), Some("2027-01-03"), json!({})).await;
    assert_eq!(s, 201);
    let (s, _) = post(&srv, "/api/friends/notanumber/nudge", Some(&token_alice), Some("2027-01-03"), json!({})).await;
    assert_eq!(s, 403);
    let (s, r) = post(&srv, &format!("/api/friends/{id_alice}/nudge"), Some(&token_alice), Some("2027-01-03"), json!({})).await;
    assert_eq!(s, 403);
    assert_eq!(r["error"], "not_friends");

    let (s, r) = get(&srv, "/api/friends", Some(&token_bob), Some("2027-01-03")).await;
    assert_eq!(s, 200);
    let nudges = r["nudges"].as_array().unwrap();
    assert_eq!(nudges.len(), 2);
    assert_eq!(nudges[0]["username"], "alice");
    assert_eq!(nudges[0]["displayName"], "Alice");
    assert_eq!(nudges[0]["fromId"], id_alice);
    let nudge_id = nudges[0]["id"].as_i64().unwrap();

    let (s, _) = post(&srv, "/api/nudges/seen", Some(&token_bob), Some("2027-01-03"), json!({ "ids": [nudge_id] })).await;
    assert_eq!(s, 200);
    let (_, r) = get(&srv, "/api/friends", Some(&token_bob), Some("2027-01-03")).await;
    assert_eq!(r["nudges"].as_array().unwrap().len(), 1);
    let (s, _) = post(&srv, "/api/nudges/seen", Some(&token_bob), Some("2027-01-03"), json!({})).await;
    assert_eq!(s, 200);
    let (_, r) = get(&srv, "/api/friends", Some(&token_bob), Some("2027-01-03")).await;
    assert_eq!(r["nudges"].as_array().unwrap().len(), 0);

    let (_, r) = get(&srv, "/api/friends", Some(&token_alice), Some("2027-01-02")).await;
    assert!(r["sentToday"].as_array().unwrap().contains(&json!(id_bob)));
    let (_, r) = get(&srv, "/api/friends", Some(&token_alice), Some("2027-01-03")).await;
    assert!(r["sentToday"].as_array().unwrap().contains(&json!(id_bob)));

    // ---- proof card: publish keeps token, snapshot is public ----
    let (s, r) = post(&srv, "/api/card/publish", Some(&token_alice), Some("2027-01-02"), json!({})).await;
    assert_eq!(s, 200, "{r}");
    let token1 = r["token"].as_str().unwrap().to_string();
    assert!(token1.len() >= 16);
    assert_eq!(r["path"], format!("/c/{token1}"));
    assert_eq!(r["snapshot"]["v"], 1);
    assert_eq!(r["snapshot"]["username"], "alice");
    assert_eq!(r["snapshot"]["displayName"], "Alice");
    assert_eq!(r["snapshot"]["exercise"], "Liegestütze");
    assert_eq!(r["snapshot"]["season"], "2027");
    assert_eq!(r["snapshot"]["startDate"], "2027-01-01");
    assert_eq!(r["snapshot"]["totalReps"], 3);
    assert_eq!(r["snapshot"]["daysDone"], 2);
    assert_eq!(r["snapshot"]["verifiedDays"], 1);
    assert_eq!(r["snapshot"]["aiRepsTotal"], 5);
    assert_eq!(r["snapshot"]["proofMode"], false);
    assert_eq!(r["snapshot"]["yearGoal"], 66795);
    assert_eq!(r["snapshot"]["percent"], 0.5);
    assert_eq!(r["snapshot"]["dayNumberToday"], 2);
    assert!(r["snapshot"]["issuedAt"].is_string());
    assert!(r["snapshot"]["totalReps"].as_i64().unwrap() <= r["snapshot"]["yearGoal"].as_i64().unwrap());

    let (_, r) = post(&srv, "/api/card/publish", Some(&token_alice), Some("2027-01-02"), json!({})).await;
    assert_eq!(r["token"], token1);

    let (s, r) = get(&srv, &format!("/api/public/card/{token1}"), None, None).await;
    assert_eq!(s, 200);
    assert_eq!(r["snapshot"]["displayName"], "Alice");
    assert_eq!(r["snapshot"]["totalReps"], 3);
    let (s, r) = get(&srv, "/api/public/card/doesnotexist", None, None).await;
    assert_eq!(s, 404);
    assert_eq!(r["error"], "not_found");

    // card publish without challenge -> 409
    let (s, r) = post(&srv, "/api/card/publish", Some(&token_carol), Some("2027-01-02"), json!({})).await;
    assert_eq!(s, 200, "{r}"); // carol has a challenge from registration
    let (s, r) = put(&srv, "/api/entries/2027-01-01", Some(&token_carol), json!({ "reps": 1 })).await;
    assert_eq!(s, 200, "{r}");

    // ---- registration imports local progress and proofs ----
    let imported_proof = json!({
        "hash": hash(201),
        "fingerprint": fp(201),
        "aiReps": 6,
        "durationMs": 7000,
        "engine": "test",
        "at": "2027-01-01T09:00:00.000Z",
        "aiVerified": true
    });
    let (s, r) = post(
        &srv,
        "/api/auth/register",
        None,
        None,
        json!({
            "email": "dave@example.com",
            "username": "dave",
            "displayName": "Dave",
            "password": "password123",
            "challenge": challenge2027(true),
            "entries": {
                "2027-01-01": { "reps": 1, "sets": [1], "proofRequired": true, "proof": imported_proof },
                "2026-12-31": { "reps": 99, "sets": [99], "proofRequired": false },
                "2027-01-02": { "reps": 2, "sets": [2], "proofRequired": true, "proof": imported_proof }
            }
        }),
    )
    .await;
    assert_eq!(s, 201, "{r}");
    let token_dave = r["token"].as_str().unwrap().to_string();
    assert_eq!(r["entries"]["2027-01-01"]["proof"]["aiReps"], 6);
    assert_eq!(r["entries"]["2027-01-01"]["proof"]["aiVerified"], true);
    assert!(r["entries"]["2027-01-01"]["proof"]["at"].is_string());
    assert!(r["entries"]["2027-01-02"]["proof"].is_null());
    assert_eq!(r["entries"]["2027-01-02"]["reps"], 2);
    assert!(r["entries"].get("2026-12-31").is_none());

    let (s, r) = get(&srv, "/api/state", Some(&token_dave), Some("2027-01-01")).await;
    assert_eq!(s, 200);
    assert_eq!(r["entries"]["2027-01-01"]["reps"], 1);

    // the imported proof is now globally blocked
    let (s, r) = post(&srv, "/api/proofs", Some(&token_carol), None, proof_body(201, "2027-01-03", None)).await;
    assert_eq!(s, 409);
    assert_eq!(r["error"], "duplicate_video");

    // ---- profile rename and friend removal ----
    let (s, r) = patch(&srv, "/api/profile", Some(&token_bob), json!({ "displayName": "Bobby" })).await;
    assert_eq!(s, 200);
    assert_eq!(r["user"]["displayName"], "Bobby");
    assert_eq!(r["user"]["username"], "bob");
    let (s, _) = patch(&srv, "/api/profile", Some(&token_bob), json!({ "displayName": "   " })).await;
    assert_eq!(s, 400);
    let (s, _) = patch(&srv, "/api/profile", Some("bad.token"), json!({ "displayName": "X" })).await;
    assert_eq!(s, 401);

    let (_, r) = get(&srv, "/api/friends", Some(&token_alice), Some("2027-01-02")).await;
    let bob = r["friends"].as_array().unwrap().iter().find(|f| f["username"] == "bob").unwrap();
    assert_eq!(bob["displayName"], "Bobby");

    let (s, _) = delete(&srv, &format!("/api/friends/{id_carol}"), Some(&token_bob)).await;
    assert_eq!(s, 200);
    let (_, r) = get(&srv, "/api/friends", Some(&token_bob), Some("2027-01-02")).await;
    assert_eq!(r["friends"].as_array().unwrap().len(), 1);
    let (s, r) = delete(&srv, "/api/friends/nope", Some(&token_bob)).await;
    assert_eq!(s, 400);
    assert_eq!(r["error"], "invalid_input");

    // after removal the nudge is forbidden again
    let (s, _) = post(&srv, &format!("/api/friends/{id_carol}/nudge"), Some(&token_bob), Some("2027-01-03"), json!({})).await;
    assert_eq!(s, 403);
}

#[tokio::test]
async fn static_serving_fallback_and_traversal() {
    let srv = start_server("static", true).await;

    // SPA entry
    let res = srv.client.get(format!("{}/", srv.base)).send().await.unwrap();
    assert_eq!(res.status().as_u16(), 200);
    assert!(res.headers().get("content-type").unwrap().to_str().unwrap().starts_with("text/html"));
    let body = res.text().await.unwrap();
    assert!(body.contains("Open Push-Up"));

    // Static asset with MIME type + cache header
    let res = srv.client.get(format!("{}/assets/app.js", srv.base)).send().await.unwrap();
    assert_eq!(res.status().as_u16(), 200);
    assert!(res.headers().get("content-type").unwrap().to_str().unwrap().contains("javascript"));
    assert!(res.headers().get("cache-control").is_some());

    // SPA fallback for app routes (/c/<token>, /oauth-callback)
    for path in ["/c/abc123", "/oauth-callback", "/friends"] {
        let res = srv.client.get(format!("{}{path}", srv.base)).send().await.unwrap();
        assert_eq!(res.status().as_u16(), 200, "{path}");
        let body = res.text().await.unwrap();
        assert!(body.contains("Open Push-Up"), "{path}");
    }

    // Path traversal must never leak files outside dist/
    for path in ["/../secret.txt", "/%2e%2e/secret.txt", "/assets/../../secret.txt"] {
        let res = srv.client.get(format!("{}{path}", srv.base)).send().await.unwrap();
        let body = res.text().await.unwrap();
        assert!(!body.contains("top-secret"), "{path} leaked: {body}");
    }

    // Unknown API route stays JSON 404 even when dist exists
    let res = srv.client.get(format!("{}/api/unknown", srv.base)).send().await.unwrap();
    assert_eq!(res.status().as_u16(), 404);
    let j: Value = serde_json::from_slice(&res.bytes().await.unwrap()).unwrap();
    assert_eq!(j["error"], "not_found");

    // health works
    let (s, _) = get(&srv, "/api/health", None, None).await;
    assert_eq!(s, 200);
}
