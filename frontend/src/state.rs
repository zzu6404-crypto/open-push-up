// Central app state and all user actions (port of the v1 TypeScript store).
use wasm_bindgen_futures::spawn_local;
use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;

use crate::bridge;
use crate::ui::{ToastCtx, Tone};
use crate::util;
use opu_core::{
    add_days, build_friend_summary, compute_ledger, default_start_date, day_number_for, exercise_for, fingerprints_similar,
    suggested_sets, Challenge, DayEntry, DayLedger, DayStatus, EntryMap, FriendSummary, Ledger, Proof, MAX_DAILY_REPS, MIN_AI_REPS,
};

pub const REPO_URL: &str = "https://github.com/zzu6404-crypto/open-push-up";
pub const DEFAULT_NATIVE_SERVER: &str = "https://dlbs8zsvda-3001.agent37.app";

const TOKEN_KEY: &str = "opu_token";
const SERVER_KEY: &str = "opu_server";
const LOCAL_KEY: &str = "opu_local_v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Loading,
    Onboarding,
    Local,
    Account,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    None,
    Wrapped,
    Card,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: i64,
    pub email: String,
    pub username: String,
    #[serde(default)]
    pub display_name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Nudge {
    pub id: i64,
    #[serde(default)]
    pub from_id: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub day: String,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StateResponse {
    pub user: User,
    #[serde(default)]
    pub challenge: Option<Challenge>,
    #[serde(default)]
    pub entries: EntryMap,
    #[serde(default)]
    pub nudges: Vec<Nudge>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IncomingRequest {
    #[serde(default)]
    pub request_id: i64,
    #[serde(default)]
    pub id: i64,
    pub username: String,
    #[serde(default)]
    pub display_name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendEntry {
    pub id: i64,
    pub username: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub summary: Option<FriendSummary>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendsPayload {
    #[serde(default)]
    pub friends: Vec<FriendEntry>,
    #[serde(default)]
    pub incoming: Vec<IncomingRequest>,
    #[serde(default)]
    pub outgoing: Vec<IncomingRequest>,
    #[serde(default)]
    pub nudges: Vec<Nudge>,
    #[serde(default)]
    pub sent_today: Vec<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CardSnapshot {
    #[serde(default)]
    pub v: i64,
    pub display_name: String,
    #[serde(default)]
    pub username: Option<String>,
    pub exercise: String,
    pub season: String,
    #[serde(default)]
    pub start_date: String,
    pub issued_at: String,
    #[serde(default)]
    pub total_reps: i64,
    #[serde(default)]
    pub year_goal: i64,
    #[serde(default)]
    pub days_done: i64,
    #[serde(default)]
    pub jokers: i64,
    #[serde(default)]
    pub longest_streak: i64,
    #[serde(default)]
    pub current_streak: i64,
    #[serde(default)]
    pub verified_days: i64,
    #[serde(default)]
    pub ai_reps_total: i64,
    #[serde(default)]
    pub proof_mode: bool,
    #[serde(default)]
    pub percent: f64,
    #[serde(default)]
    pub day_number_today: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CardPublishResponse {
    #[allow(dead_code)]
    pub token: String,
    pub snapshot: CardSnapshot,
    pub path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeenProof {
    pub hash: String,
    pub fingerprint: String,
    pub date: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalState {
    pub v: u8,
    pub display_name: String,
    pub challenge: Challenge,
    #[serde(default)]
    pub entries: EntryMap,
    #[serde(default)]
    pub seen_proofs: Vec<SeenProof>,
}

#[derive(Clone, Debug)]
pub struct AccountData {
    pub user: User,
    pub challenge: Challenge,
    pub entries: EntryMap,
}

#[derive(Clone, Debug)]
pub struct StartInput {
    pub display_name: String,
    pub exercise_id: String,
    pub custom_exercise: String,
    pub start_date: String,
    pub proof_mode: bool,
    pub reminder_enabled: bool,
    pub reminder_time: String,
}

#[derive(Clone, Debug)]
pub struct AppState {
    pub mode: Mode,
    pub boot_error: Option<String>,
    pub pending_notice: Option<String>,
    pub local: Option<LocalState>,
    pub account: Option<AccountData>,
    pub token: Option<String>,
    pub today: String,
    pub friends: Option<FriendsPayload>,
    pub friends_error: Option<String>,
    pub overlay: Overlay,
    pub tab: &'static str,
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            mode: Mode::Loading,
            boot_error: None,
            pending_notice: None,
            local: None,
            account: None,
            token: None,
            today: util::get_today(),
            friends: None,
            friends_error: None,
            overlay: Overlay::None,
            tab: "today",
        }
    }
}

impl AppState {
    pub fn challenge(&self) -> Option<Challenge> {
        match self.mode {
            Mode::Account => self.account.as_ref().map(|a| a.challenge.clone()),
            _ => self.local.as_ref().map(|l| l.challenge.clone()),
        }
    }
    pub fn entries(&self) -> EntryMap {
        match self.mode {
            Mode::Account => self.account.as_ref().map(|a| a.entries.clone()).unwrap_or_default(),
            _ => self.local.as_ref().map(|l| l.entries.clone()).unwrap_or_default(),
        }
    }
    pub fn display_name(&self) -> String {
        match self.mode {
            Mode::Account => self.account.as_ref().map(|a| a.user.display_name.clone()).unwrap_or_default(),
            _ => self.local.as_ref().map(|l| l.display_name.clone()).unwrap_or_default(),
        }
    }
    pub fn user(&self) -> Option<User> {
        if self.mode == Mode::Account {
            self.account.as_ref().map(|a| a.user.clone())
        } else {
            None
        }
    }
    pub fn ledger(&self) -> Option<Ledger> {
        self.challenge().map(|c| compute_ledger(&c, &self.entries(), &self.today))
    }
    pub fn me_summary(&self) -> Option<FriendSummary> {
        self.challenge().map(|c| build_friend_summary(&c, &self.entries(), &self.today))
    }
    pub fn is_account(&self) -> bool {
        self.mode == Mode::Account
    }
}

#[derive(Clone, Debug)]
pub struct ApiError {
    pub status: u16,
    pub code: String,
    pub message: String,
}

impl ApiError {
    fn new(status: u16, code: &str, message: &str) -> Self {
        ApiError { status, code: code.into(), message: message.into() }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Providers {
    #[serde(default)]
    pub google: bool,
    #[serde(default)]
    pub github: bool,
    #[serde(default)]
    pub email: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthResponse {
    token: String,
    user: User,
    #[serde(default)]
    challenge: Option<Challenge>,
    #[serde(default)]
    entries: EntryMap,
    #[serde(default)]
    #[allow(dead_code)]
    nudges: Vec<Nudge>,
}

pub fn get_token() -> Option<String> {
    bridge::ls_get(TOKEN_KEY).filter(|t| !t.is_empty())
}
pub fn set_token(token: Option<&str>) {
    match token {
        Some(t) if !t.is_empty() => bridge::ls_set(TOKEN_KEY, t),
        _ => bridge::ls_remove(TOKEN_KEY),
    }
}

pub fn server_base() -> String {
    if let Some(stored) = bridge::ls_get(SERVER_KEY) {
        if !stored.is_empty() {
            return stored.trim_end_matches('/').to_string();
        }
    }
    if bridge::is_native() {
        let env_default: &str = option_env!("OPU_API_URL").unwrap_or(DEFAULT_NATIVE_SERVER);
        return env_default.trim_end_matches('/').to_string();
    }
    bridge::origin().trim_end_matches('/').to_string()
}

pub fn set_server_base(url: &str) {
    let clean = url.trim().trim_end_matches('/');
    if clean.is_empty() {
        bridge::ls_remove(SERVER_KEY);
    } else {
        bridge::ls_set(SERVER_KEY, clean);
    }
}

pub fn load_local() -> Option<LocalState> {
    let raw = bridge::ls_get(LOCAL_KEY)?;
    let data: LocalState = serde_json::from_str(&raw).ok()?;
    if data.v != 1 || !opu_core::is_valid_date_str(&data.challenge.start_date) {
        return None;
    }
    Some(data)
}

pub fn save_local(state: &LocalState) {
    if let Ok(s) = serde_json::to_string(state) {
        bridge::ls_set(LOCAL_KEY, &s);
    }
}

pub fn clear_local() {
    bridge::ls_remove(LOCAL_KEY);
}

pub fn oauth_error_text(code: &str) -> String {
    match code {
        "access_denied" => "Anmeldung abgebrochen.".into(),
        "email_unavailable" => "Der Anbieter hat keine E-Mail-Adresse freigegeben. Nutze E-Mail oder ein anderes Konto.".into(),
        "provider_not_configured" => "Dieser Anbieter ist auf diesem Server noch nicht eingerichtet.".into(),
        _ => "Die Anmeldung hat nicht geklappt. Versuche es noch einmal.".into(),
    }
}

pub fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

#[derive(Clone, Copy)]
pub struct AppCtx {
    pub state: RwSignal<AppState>,
    pub toast: ToastCtx,
}

impl AppCtx {
    pub fn new() -> Self {
        AppCtx { state: RwSignal::new(AppState::default()), toast: ToastCtx::new() }
    }
    pub fn toast(&self, msg: &str, tone: Tone) {
        self.toast.push(msg, tone);
    }
    pub fn set_notice(&self, msg: String) {
        self.state.update(|s| s.pending_notice = Some(msg));
    }
    pub fn today(&self) -> String {
        self.state.get_untracked().today
    }
    pub fn token(&self) -> Option<String> {
        self.state.get_untracked().token.clone()
    }
    pub fn is_account(&self) -> bool {
        self.state.get_untracked().mode == Mode::Account
    }

    fn persist_local(&self, next: LocalState) {
        save_local(&next);
        self.state.update(|s| s.local = Some(next));
    }

    // ---------- HTTP ----------

    async fn api_raw(method: &str, path: &str, token: Option<&str>, today: Option<&str>, body: Option<&Value>) -> Result<Value, ApiError> {
        let url = format!("{}{}", server_base(), path);
        let mut headers: Vec<(&str, String)> = Vec::new();
        if body.is_some() {
            headers.push(("Content-Type", "application/json".into()));
        }
        if let Some(t) = token {
            headers.push(("Authorization", format!("Bearer {}", t)));
        }
        if let Some(d) = today {
            headers.push(("X-Local-Date", d.into()));
        }
        let res = bridge::http(method, &url, &headers, body, 15_000).await;
        if res.status == 0 {
            let msg = if res.error == "timeout" {
                "Der Server antwortet nicht. Bitte versuche es noch einmal."
            } else {
                "Server nicht erreichbar. Prüfe deine Verbindung."
            };
            return Err(ApiError::new(0, &res.error, msg));
        }
        let data: Value = serde_json::from_str(&res.text).unwrap_or(Value::Null);
        if !res.ok {
            let code = data.get("error").and_then(|v| v.as_str()).unwrap_or("error").to_string();
            let message = data
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("Etwas ist schiefgelaufen.")
                .to_string();
            return Err(ApiError { status: res.status, code, message });
        }
        Ok(data)
    }

    async fn api_get(&self, path: &str) -> Result<Value, ApiError> {
        Self::api_raw("GET", path, None, None, None).await
    }

    async fn api_auth(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, ApiError> {
        let token = self.token();
        let today = self.today();
        Self::api_raw(method, path, token.as_deref(), Some(&today), body).await
    }

    // ---------- boot ----------

    pub fn boot(self) {
        spawn_local(async move {
            self.boot_async().await;
        });
    }

    async fn boot_async(self) {
        self.state.update(|s| s.boot_error = None);
        let l = load_local();
        self.state.update(|s| s.local = l.clone());

        // Returning from an OAuth redirect (web query or native deep link)?
        if let Some(res) = bridge::oauth_take_result() {
            if let Ok(v) = serde_json::from_str::<Value>(&res) {
                let code = v.get("code").and_then(|c| c.as_str()).unwrap_or("").to_string();
                let provider = v.get("provider").and_then(|c| c.as_str()).unwrap_or("").to_string();
                let error = v.get("error").and_then(|c| c.as_str()).unwrap_or("").to_string();
                if !error.is_empty() {
                    self.set_notice(oauth_error_text(&error));
                } else if !code.is_empty() {
                    match self.oauth_exchange(&provider, &code).await {
                        Ok(()) => {
                            self.toast("Angemeldet", Tone::Success);
                            return;
                        }
                        Err(e) => self.set_notice(e.message),
                    }
                }
            }
        }

        let today = util::get_today();
        if let Some(tok) = get_token() {
            match Self::api_raw("GET", "/api/state", Some(&tok), Some(&today), None).await {
                Ok(data) => match serde_json::from_value::<StateResponse>(data) {
                    Ok(d) => {
                        if let Some(challenge) = d.challenge {
                            set_token(Some(&tok));
                            self.state.update(|s| {
                                s.token = Some(tok.clone());
                                s.account = Some(AccountData { user: d.user, challenge, entries: d.entries });
                                s.today = today.clone();
                                s.mode = Mode::Account;
                            });
                            self.after_login().await;
                            return;
                        } else {
                            self.state.update(|s| s.boot_error = Some("Auf diesem Konto fehlt die Challenge.".into()));
                            return;
                        }
                    }
                    Err(_) => {
                        self.state.update(|s| s.boot_error = Some("Server nicht erreichbar.".into()));
                        return;
                    }
                },
                Err(e) if e.status == 401 => {
                    set_token(None);
                }
                Err(e) => {
                    self.state.update(|s| s.boot_error = Some(e.message));
                    return;
                }
            }
        }
        let mode = if l.is_some() { Mode::Local } else { Mode::Onboarding };
        self.state.update(|s| {
            s.mode = mode;
            s.today = today;
        });
        self.sync_native();
    }

    async fn after_login(self) {
        self.fetch_friends().await;
        self.sync_native();
    }

    pub fn retry_boot(self) {
        spawn_local(async move {
            self.state.update(|s| s.mode = Mode::Loading);
            self.boot_async().await;
        });
    }

    /// Re-reads local calendar date (midnight rollover) and refreshes friends.
    pub fn refresh_today(self) {
        let t = util::get_today();
        let prev = self.state.get_untracked().today;
        if prev != t {
            self.state.update(|s| s.today = t);
            self.sync_native();
            if self.is_account() {
                spawn_local(async move { self.fetch_friends().await });
            }
        } else if self.is_account() {
            spawn_local(async move { self.fetch_friends().await });
        }
    }

    // ---------- native widget + reminders ----------

    pub fn sync_native(self) {
        let st = self.state.get_untracked();
        let (Some(challenge), Some(ledger)) = (st.challenge(), st.ledger()) else { return };
        let exercise = exercise_for(&challenge);
        let t = ledger.today.clone();
        let today = st.today.clone();
        let widget = json!({
            "startDate": challenge.start_date,
            "exerciseName": exercise.name,
            "proofMode": challenge.proof_mode,
            "today": today,
            "dayNumber": ledger.day_number_today.unwrap_or(0),
            "target": t.as_ref().map(|d| d.target).unwrap_or(0),
            "done": t.as_ref().map(|d| d.done).unwrap_or(0),
            "completed": t.as_ref().map(|d| d.status == DayStatus::Done).unwrap_or(false),
            "ended": ledger.ended,
            "streak": ledger.current_streak,
            "jokerFree": ledger.joker_available_this_month,
            "daysDone": ledger.days_done,
            "totalReps": ledger.total_reps,
            "longestStreak": ledger.longest_streak,
            "daysJoker": ledger.days_joker,
            "season": opu_core::season_label(&challenge.start_date),
        });
        spawn_local(async move {
            bridge::widget_update(&widget.to_string()).await;
        });
        let mut ledger_json = serde_json::to_value(&ledger).unwrap_or(Value::Null);
        if let Some(obj) = ledger_json.as_object_mut() {
            obj.insert("exerciseName".into(), Value::String(exercise.name));
        }
        let challenge_json = serde_json::to_string(&challenge).unwrap_or_default();
        let ledger_str = ledger_json.to_string();
        spawn_local(async move {
            bridge::reminders_sync(&challenge_json, &ledger_str, &today).await;
        });
    }

    pub fn change_server(&self, url: &str) {
        set_server_base(url);
        set_token(None);
        bridge::reload();
    }

    // ---------- local challenge ----------

    pub fn start_challenge(&self, input: StartInput) {
        let custom = if input.exercise_id == "custom" {
            let c: String = input.custom_exercise.trim().chars().take(30).collect();
            if c.is_empty() {
                None
            } else {
                Some(c)
            }
        } else {
            None
        };
        let name: String = input.display_name.trim().chars().take(30).collect();
        let next = LocalState {
            v: 1,
            display_name: if name.is_empty() { "Du".into() } else { name },
            challenge: Challenge {
                start_date: input.start_date,
                exercise_id: input.exercise_id,
                custom_exercise: custom,
                proof_mode: input.proof_mode,
                reminder_enabled: input.reminder_enabled,
                reminder_time: if input.reminder_time.is_empty() { "19:00".into() } else { input.reminder_time },
            },
            entries: EntryMap::new(),
            seen_proofs: Vec::new(),
        };
        self.persist_local(next);
        self.state.update(|s| {
            s.mode = Mode::Local;
            s.tab = "today";
        });
        self.sync_native();
    }

    pub fn default_start(&self) -> String {
        default_start_date(&self.today())
    }

    // ---------- entries ----------

    /// Gesamtes Tagesziel inklusive offener Schuld aus verpassten Tagen.
    pub fn day_target_for(&self, date: &str) -> i64 {
        let st = self.state.get_untracked();
        let (Some(challenge), Some(ledger)) = (st.challenge(), st.ledger()) else { return 0 };
        ledger
            .days
            .iter()
            .find(|d| d.date == date)
            .map(|d| d.target)
            .unwrap_or_else(|| day_number_for(&challenge.start_date, date).unwrap_or(0))
    }

    async fn store_entry(&self, date: &str, next: DayEntry) -> Result<DayEntry, ApiError> {
        let st = self.state.get_untracked();
        if st.mode == Mode::Account && st.token.is_some() {
            let body = json!({
                "reps": next.reps,
                "sets": next.sets,
                "proofRequired": next.proof_required,
                "maxTest": next.max_test,
                "extraProof": next.extra_proof.is_some(),
            });
            let data = Self::api_auth(self, "PUT", &format!("/api/entries/{}", date), Some(&body)).await?;
            let entry: DayEntry = data
                .get("entry")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .ok_or_else(|| ApiError::new(500, "error", "Etwas ist schiefgelaufen."))?;
            let entry_clone = entry.clone();
            self.state.update(|s| {
                if let Some(a) = s.account.as_mut() {
                    a.entries.insert(date.to_string(), entry_clone);
                }
            });
            return Ok(entry);
        }
        if let Some(local) = st.local.clone() {
            let mut saved = next;
            let target = self.day_target_for(date);
            if saved.reps <= target || !saved.proof_required {
                saved.extra_proof = None;
            }
            saved.updated_at = Some(bridge::now_iso());
            let mut entries = local.entries.clone();
            entries.insert(date.to_string(), saved.clone());
            let mut next_local = local;
            next_local.entries = entries;
            save_local(&next_local);
            self.state.update(|s| s.local = Some(next_local));
            return Ok(saved);
        }
        Err(ApiError::new(500, "no_challenge", "Keine Challenge gefunden."))
    }

    pub fn add_reps(self, amount: i64) {
        spawn_local(async move {
            let _ = self.add_reps_inner(amount).await;
        });
    }

    pub async fn add_reps_inner(&self, amount: i64) -> Result<(), ApiError> {
        let st = self.state.get_untracked();
        let (Some(challenge), Some(ledger)) = (st.challenge(), st.ledger()) else { return Ok(()) };
        let Some(day) = ledger.today.clone() else { return Ok(()) };
        let entries = st.entries();
        let today = st.today.clone();
        let cur = entries.get(&today).cloned().unwrap_or(DayEntry { reps: 0, sets: vec![], proof: None, extra_proof: None, proof_required: false, max_test: None, updated_at: None });
        let reps = cur.reps;
        let add = amount.max(0);
        let new_reps = (reps + add).min(MAX_DAILY_REPS);
        if new_reps <= reps {
            return Ok(());
        }
        let mut sets = cur.sets.clone();
        sets.push(new_reps - reps);
        let mut next = DayEntry {
            reps: new_reps,
            sets,
            proof: cur.proof.clone(),
            extra_proof: cur.extra_proof.clone(),
            proof_required: cur.proof_required || challenge.proof_mode,
            max_test: cur.max_test,
            updated_at: cur.updated_at.clone(),
        };
        if next.reps <= day.target || !next.proof_required {
            next.extra_proof = None;
        }
        let saved = self.store_entry(&today, next).await?;
        self.sync_native();
        if st.mode == Mode::Account && st.token.is_some() {
            let now_done = saved.reps >= day.target && (!challenge.proof_mode || saved.proof.is_some());
            if now_done {
                self.fetch_friends().await;
            }
        }
        Ok(())
    }

    pub fn undo_last(self) {
        spawn_local(async move {
            let _ = self.undo_last_inner().await;
        });
    }

    pub async fn undo_last_inner(&self) -> Result<(), ApiError> {
        let st = self.state.get_untracked();
        let Some(ledger) = st.ledger() else { return Ok(()) };
        let Some(day) = ledger.today.clone() else { return Ok(()) };
        let entries = st.entries();
        let today = st.today.clone();
        let Some(cur) = entries.get(&today).cloned() else { return Ok(()) };
        let last = if let Some(l) = cur.sets.last() {
            *l
        } else if cur.reps > 0 {
            1
        } else {
            0
        };
        if last <= 0 {
            return Ok(());
        }
        let mut sets = cur.sets.clone();
        if !sets.is_empty() {
            sets.pop();
        }
        let mut next = DayEntry {
            reps: (cur.reps - last).max(0),
            sets,
            proof: cur.proof.clone(),
            extra_proof: cur.extra_proof.clone(),
            proof_required: cur.proof_required,
            max_test: cur.max_test,
            updated_at: cur.updated_at.clone(),
        };
        if next.reps <= day.target {
            next.extra_proof = None;
        }
        self.store_entry(&today, next).await?;
        self.sync_native();
        Ok(())
    }

    // ---------- proof ----------

    /// Mehr Wiederholungen als das Tagesziel: KI muss ein Zusatz-Video prüfen.
    pub fn extra_needed_plain(&self, date: &str) -> bool {
        let st = self.state.get_untracked();
        let Some(entry) = st.entries().get(date).cloned() else { return false };
        let target = self.day_target_for(date);
        target > 0
            && entry.proof_required
            && entry.reps > target
            && entry.extra_proof.as_ref().map(|p| p.ai_reps >= entry.reps).unwrap_or(false) == false
    }

    pub fn set_proof(self, proof: Proof) {
        spawn_local(async move {
            if let Err(e) = self.set_proof_inner(proof).await {
                self.toast(&e.message, Tone::Error);
            }
        });
    }

    pub async fn set_proof_inner(&self, proof: Proof) -> Result<(), ApiError> {
        let st = self.state.get_untracked();
        let Some(challenge) = st.challenge() else {
            return Err(ApiError::new(500, "no_challenge", "Keine Challenge."));
        };
        let today = st.today.clone();
        if st.mode == Mode::Account && st.token.is_some() {
            let need_extra = self.extra_needed_plain(&today);
            let body = json!({
                "date": today,
                "hash": proof.hash,
                "fingerprint": proof.fingerprint,
                "aiReps": proof.ai_reps,
                "durationMs": proof.duration_ms,
                "engine": proof.engine,
                "extraProof": need_extra,
            });
            let data = Self::api_auth(self, "POST", "/api/proofs", Some(&body)).await?;
            let entry: DayEntry = data
                .get("entry")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .ok_or_else(|| ApiError::new(500, "error", "Etwas ist schiefgelaufen."))?;
            self.state.update(|s| {
                if let Some(a) = s.account.as_mut() {
                    a.entries.insert(today.clone(), entry);
                }
            });
            self.fetch_friends().await;
            self.sync_native();
            return Ok(());
        }
        let Some(local) = st.local.clone() else {
            return Err(ApiError::new(500, "no_challenge", "Keine Challenge."));
        };
        let duplicate = local
            .seen_proofs
            .iter()
            .any(|p| p.hash == proof.hash || fingerprints_similar(&p.fingerprint, &proof.fingerprint));
        if duplicate {
            return Err(ApiError::new(409, "duplicate_video", "Dieses Video wurde schon einmal verwendet."));
        }
        let mut entries = local.entries.clone();
        let cur = entries.get(&today).cloned().unwrap_or(DayEntry { reps: 0, sets: vec![], proof: None, extra_proof: None, proof_required: false, max_test: None, updated_at: None });
        let mut saved_proof = proof.clone();
        if saved_proof.at.is_empty() {
            saved_proof.at = bridge::now_iso();
        }
        let target = self.day_target_for(&today);
        // Ohne Hauptbeweis wird dieser Beweis der Hauptbeweis – auch wenn mehr als
        // das Tagesziel eingetragen ist. Erst danach braucht der Überschuss ein Zusatz-Video.
        let needs_extra = target > 0 && cur.reps > target;
        let extra_done = cur.extra_proof.as_ref().map(|p| p.ai_reps >= cur.reps).unwrap_or(false);
        if cur.proof.is_some() && (!needs_extra || extra_done) {
            return Err(ApiError::new(409, "proof_exists", "Für diesen Tag gibt es schon einen Beweis."));
        }
        let as_extra = cur.proof.is_some() && needs_extra;
        if as_extra && saved_proof.ai_reps < cur.reps {
            return Err(ApiError::new(400, "invalid_proof", &format!("Die KI hat nur {} Wiederholungen erkannt. Du hast {} eingetragen.", saved_proof.ai_reps, cur.reps)));
        }
        let next_entry = if as_extra {
            DayEntry { extra_proof: Some(saved_proof), updated_at: Some(bridge::now_iso()), ..cur.clone() }
        } else {
            DayEntry { proof: Some(saved_proof), proof_required: true, updated_at: Some(bridge::now_iso()), ..cur.clone() }
        };
        entries.insert(today.clone(), next_entry);
        let mut seen = local.seen_proofs.clone();
        seen.push(SeenProof { hash: proof.hash.clone(), fingerprint: proof.fingerprint.clone(), date: today });
        let mut next_local = local;
        next_local.entries = entries;
        next_local.seen_proofs = seen;
        save_local(&next_local);
        self.state.update(|s| s.local = Some(next_local));
        self.sync_native();
        let _ = challenge;
        Ok(())
    }

    // ---------- settings ----------

    pub fn set_proof_mode(self, on: bool) {
        spawn_local(async move {
            if let Err(e) = self.set_proof_mode_inner(on).await {
                self.toast(&e.message, Tone::Error);
            }
        });
    }

    pub async fn set_proof_mode_inner(&self, on: bool) -> Result<(), ApiError> {
        let st = self.state.get_untracked();
        let Some(challenge) = st.challenge() else { return Ok(()) };
        let today = st.today.clone();
        let entries = st.entries();
        let cur = entries.get(&today).cloned();
        let touch_today = cur.as_ref().map(|c| c.reps > 0 || c.proof.is_some()).unwrap_or(false);
        if st.mode == Mode::Account && st.token.is_some() {
            let mut next_ch = challenge.clone();
            next_ch.proof_mode = on;
            let body = serde_json::to_value(&next_ch).unwrap_or(Value::Null);
            let data = Self::api_auth(self, "PUT", "/api/challenge", Some(&body)).await?;
            let updated_ch: Challenge = data
                .get("challenge")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or(next_ch);
            let mut updated_entry: Option<DayEntry> = None;
            if touch_today {
                if let Some(c) = &cur {
                    let b = json!({
                        "reps": c.reps,
                        "sets": c.sets,
                        "proofRequired": on,
                        "maxTest": c.max_test,
                        "extraProof": c.extra_proof.is_some(),
                    });
                    let e = Self::api_auth(self, "PUT", &format!("/api/entries/{}", today), Some(&b)).await?;
                    updated_entry = e.get("entry").cloned().and_then(|v| serde_json::from_value(v).ok());
                }
            }
            self.state.update(|s| {
                if let Some(a) = s.account.as_mut() {
                    a.challenge = updated_ch;
                    if let Some(e) = updated_entry {
                        a.entries.insert(today.clone(), e);
                    }
                }
            });
        } else if let Some(local) = st.local.clone() {
            let mut next = local;
            next.challenge.proof_mode = on;
            if touch_today {
                if let Some(c) = &cur {
                    let mut c2 = c.clone();
                    c2.proof_required = on;
                    next.entries.insert(today.clone(), c2);
                }
            }
            self.persist_local(next);
        }
        self.sync_native();
        Ok(())
    }

    pub fn set_reminder(self, enabled: bool, time: String) {
        spawn_local(async move {
            let _ = self.set_reminder_inner(enabled, time).await;
        });
    }

    pub async fn set_reminder_inner(&self, enabled: bool, time: String) -> Result<(), ApiError> {
        let st = self.state.get_untracked();
        let Some(challenge) = st.challenge() else { return Ok(()) };
        let mut next_ch = challenge;
        next_ch.reminder_enabled = enabled;
        next_ch.reminder_time = if time.is_empty() { "19:00".into() } else { time };
        if st.mode == Mode::Account && st.token.is_some() {
            let body = serde_json::to_value(&next_ch).unwrap_or(Value::Null);
            let data = Self::api_auth(self, "PUT", "/api/challenge", Some(&body)).await?;
            let updated: Challenge = data
                .get("challenge")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or(next_ch);
            self.state.update(|s| {
                if let Some(a) = s.account.as_mut() {
                    a.challenge = updated;
                }
            });
        } else if let Some(local) = st.local.clone() {
            let mut next = local;
            next.challenge = next_ch;
            self.persist_local(next);
        }
        self.sync_native();
        Ok(())
    }

    pub fn set_display_name(self, name: String) {
        spawn_local(async move {
            if let Err(e) = self.set_display_name_inner(name).await {
                self.toast(&e.message, Tone::Error);
            }
        });
    }

    pub async fn set_display_name_inner(&self, name: String) -> Result<(), ApiError> {
        let clean: String = name.trim().chars().take(30).collect();
        if clean.is_empty() {
            return Ok(());
        }
        let st = self.state.get_untracked();
        if st.mode == Mode::Account && st.token.is_some() && st.account.is_some() {
            let body = json!({ "displayName": clean });
            let data = Self::api_auth(self, "PATCH", "/api/profile", Some(&body)).await?;
            let user: User = data
                .get("user")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .ok_or_else(|| ApiError::new(500, "error", "Etwas ist schiefgelaufen."))?;
            self.state.update(|s| {
                if let Some(a) = s.account.as_mut() {
                    a.user = user;
                }
            });
        } else if let Some(local) = st.local.clone() {
            let mut next = local;
            next.display_name = clean;
            self.persist_local(next);
        }
        self.sync_native();
        Ok(())
    }

    pub fn set_max_test(self, value: i64, done: impl Fn() + 'static) {
        spawn_local(async move {
            match self.set_max_test_inner(value).await {
                Ok(()) => done(),
                Err(e) => self.toast(&e.message, Tone::Error),
            }
        });
    }

    async fn set_max_test_inner(&self, value: i64) -> Result<(), ApiError> {
        let st = self.state.get_untracked();
        let Some(challenge) = st.challenge() else { return Ok(()) };
        let Some(ledger) = st.ledger() else { return Ok(()) };
        if ledger.today.is_none() {
            return Ok(());
        }
        if !(1..=1000).contains(&value) {
            return Err(ApiError::new(400, "invalid", "Bitte gib eine Zahl zwischen 1 und 1000 ein."));
        }
        let today = st.today.clone();
        let cur = st.entries().get(&today).cloned().unwrap_or(DayEntry {
            reps: 0,
            sets: vec![],
            proof: None,
            extra_proof: None,
            proof_required: challenge.proof_mode,
            max_test: None,
            updated_at: None,
        });
        let next = DayEntry { max_test: Some(value), ..cur };
        self.store_entry(&today, next).await?;
        self.sync_native();
        if st.mode == Mode::Account && st.token.is_some() {
            self.fetch_friends().await;
        }
        Ok(())
    }

    // ---------- account ----------

    pub async fn register(&self, email: String, username: String, password: String) -> Result<(), ApiError> {
        let st = self.state.get_untracked();
        let snap = st.local.clone().or_else(load_local);
        let challenge = snap.as_ref().map(|s| s.challenge.clone()).or_else(|| st.challenge());
        let Some(challenge) = challenge else {
            return Err(ApiError::new(400, "no_challenge", "Bitte starte zuerst deine Challenge."));
        };
        let body = json!({
            "email": email,
            "username": username,
            "password": password,
            "displayName": snap.as_ref().map(|s| s.display_name.clone()).unwrap_or_else(|| st.display_name()),
            "challenge": challenge,
            "entries": snap.as_ref().map(|s| s.entries.clone()).unwrap_or_else(|| st.entries()),
        });
        let data = Self::api_raw("POST", "/api/auth/register", None, Some(&st.today), Some(&body)).await?;
        self.finish_auth(data).await
    }

    pub async fn login(&self, login: String, password: String) -> Result<(), ApiError> {
        let body = json!({ "login": login, "password": password });
        let today = self.today();
        let data = Self::api_raw("POST", "/api/auth/login", None, Some(&today), Some(&body)).await?;
        self.finish_auth(data).await
    }

    pub async fn oauth_exchange(&self, provider: &str, code: &str) -> Result<(), ApiError> {
        let st = self.state.get_untracked();
        let snap = st.local.clone().or_else(load_local);
        let mut body = serde_json::Map::new();
        body.insert("code".into(), Value::String(code.into()));
        if let Some(s) = &snap {
            body.insert("displayName".into(), Value::String(s.display_name.clone()));
            body.insert("challenge".into(), serde_json::to_value(&s.challenge).unwrap_or(Value::Null));
            body.insert("entries".into(), serde_json::to_value(&s.entries).unwrap_or(Value::Null));
        }
        let data = Self::api_raw("POST", "/api/auth/oauth/exchange", None, Some(&st.today), Some(&Value::Object(body))).await?;
        let _ = provider;
        self.finish_auth(data).await
    }

    async fn finish_auth(&self, data: Value) -> Result<(), ApiError> {
        let res: AuthResponse = serde_json::from_value(data)
            .map_err(|_| ApiError::new(500, "error", "Das Konto konnte nicht vollständig geladen werden."))?;
        let Some(challenge) = res.challenge else {
            return Err(ApiError::new(500, "no_challenge", "Dieses Konto hat noch keine Challenge."));
        };
        set_token(Some(&res.token));
        self.state.update(|s| {
            s.token = Some(res.token.clone());
            s.account = Some(AccountData { user: res.user, challenge, entries: res.entries });
            s.friends = None;
            s.friends_error = None;
            s.mode = Mode::Account;
            s.tab = "today";
        });
        self.fetch_friends().await;
        self.sync_native();
        Ok(())
    }

    pub fn logout(&self) {
        set_token(None);
        let l = load_local();
        self.state.update(|s| {
            s.token = None;
            s.account = None;
            s.friends = None;
            s.friends_error = None;
            s.local = l.clone();
            s.mode = if l.is_some() { Mode::Local } else { Mode::Onboarding };
            s.tab = "today";
        });
        self.sync_native();
    }

    pub async fn fetch_providers(&self) -> Result<Providers, ApiError> {
        let data = self.api_get("/api/auth/providers").await?;
        Ok(serde_json::from_value(data).unwrap_or(Providers { google: false, github: false, email: true }))
    }

    /// Starts the OAuth redirect. On native the app receives the result through the deep link callback.
    pub async fn oauth_begin(&self, provider: &str, native_cb: Option<Closure<dyn FnMut(String)>>) {
        if bridge::is_native() {
            if let Some(cb) = native_cb {
                bridge::oauth_set_native_cb(&cb);
                cb.forget();
            }
        }
        let native = bridge::is_native();
        let redirect = if native {
            "de.openpushup.app://oauth-callback".to_string()
        } else {
            format!("{}/oauth-callback", server_base())
        };
        let start_url = format!(
            "{}/api/auth/oauth/{}/start?redirect={}",
            server_base(),
            provider,
            percent_encode(&redirect)
        );
        bridge::oauth_start(provider, &start_url, native).await;
    }

    /// Handles a native deep-link result (JSON `{provider, code, error}`).
    pub fn handle_native_oauth(self, json: String) {
        spawn_local(async move {
            let Ok(v) = serde_json::from_str::<Value>(&json) else { return };
            let code = v.get("code").and_then(|c| c.as_str()).unwrap_or("").to_string();
            let provider = v.get("provider").and_then(|c| c.as_str()).unwrap_or("").to_string();
            let error = v.get("error").and_then(|c| c.as_str()).unwrap_or("").to_string();
            if !error.is_empty() {
                self.toast(&oauth_error_text(&error), Tone::Error);
                return;
            }
            if code.is_empty() {
                return;
            }
            match self.oauth_exchange(&provider, &code).await {
                Ok(()) => self.toast("Angemeldet", Tone::Success),
                Err(e) => self.toast(&e.message, Tone::Error),
            }
        });
    }

    // ---------- friends ----------

    pub async fn fetch_friends(&self) {
        let st = self.state.get_untracked();
        let (Some(tok), true) = (st.token.clone(), st.mode == Mode::Account) else { return };
        let today = st.today.clone();
        match Self::api_raw("GET", "/api/friends", Some(&tok), Some(&today), None).await {
            Ok(data) => match serde_json::from_value::<FriendsPayload>(data) {
                Ok(f) => self.state.update(|s| {
                    s.friends = Some(f);
                    s.friends_error = None;
                }),
                Err(_) => self.state.update(|s| s.friends_error = Some("Freunde konnten nicht geladen werden.".into())),
            },
            Err(e) => self.state.update(|s| {
                s.friends_error = Some(e.message);
            }),
        }
    }

    pub async fn add_friend(&self, username: String) -> Result<String, ApiError> {
        let body = json!({ "username": username });
        let data = self.api_auth("POST", "/api/friends/request", Some(&body)).await?;
        self.fetch_friends().await;
        Ok(data.get("status").and_then(|s| s.as_str()).unwrap_or("pending").to_string())
    }

    pub async fn respond_request(&self, id: i64, accept: bool) -> Result<(), ApiError> {
        let body = json!({ "id": id, "accept": accept });
        self.api_auth("POST", "/api/friends/respond", Some(&body)).await?;
        self.fetch_friends().await;
        Ok(())
    }

    pub async fn nudge(&self, friend_id: i64) -> Result<(), ApiError> {
        let res = self.api_auth("POST", &format!("/api/friends/{}/nudge", friend_id), None).await;
        self.fetch_friends().await;
        res.map(|_| ())
    }

    pub async fn mark_nudges_seen(&self, ids: Option<Vec<i64>>) {
        let body = match ids {
            Some(ids) => json!({ "ids": ids }),
            None => json!({}),
        };
        let _ = self.api_auth("POST", "/api/nudges/seen", Some(&body)).await;
        self.state.update(|s| {
            if let Some(f) = s.friends.as_mut() {
                match &ids_arg(&body) {
                    Some(ids) => f.nudges.retain(|n| !ids.contains(&n.id)),
                    None => f.nudges.clear(),
                }
            }
        });
    }

    // ---------- card ----------

    pub async fn publish_card(&self) -> Result<CardPublishResponse, ApiError> {
        if !self.is_account() || self.token().is_none() {
            return Err(ApiError::new(401, "no_account", "Für die Prüfseite brauchst du ein Konto."));
        }
        let data = self.api_auth("POST", "/api/card/publish", None).await?;
        serde_json::from_value(data).map_err(|_| ApiError::new(500, "error", "Karte konnte nicht erstellt werden."))
    }

    pub fn local_snapshot(&self) -> Option<CardSnapshot> {
        let st = self.state.get_untracked();
        let challenge = st.challenge()?;
        let ledger = st.ledger()?;
        let me = st.me_summary()?;
        Some(CardSnapshot {
            v: 1,
            display_name: if st.display_name().is_empty() { "Du".into() } else { st.display_name() },
            username: st.user().map(|u| u.username),
            exercise: exercise_for(&challenge).name,
            season: opu_core::season_label(&challenge.start_date),
            start_date: challenge.start_date.clone(),
            issued_at: bridge::now_iso(),
            total_reps: ledger.total_done_all,
            year_goal: opu_core::YEAR_GOAL,
            days_done: ledger.days_done,
            jokers: ledger.days_joker,
            longest_streak: ledger.longest_streak,
            current_streak: ledger.current_streak,
            verified_days: ledger.verified_days,
            ai_reps_total: ledger.ai_reps_total,
            proof_mode: challenge.proof_mode,
            percent: me.percent_days,
            day_number_today: ledger.day_number_today,
        })
    }

    // ---------- developer tools ----------

    pub fn dev_set_date(&self, date: Option<String>) {
        if !util::DEV_TOOLS {
            return;
        }
        util::set_dev_date(date.as_deref());
        let t = util::get_today();
        self.state.update(|s| s.today = t);
        self.sync_native();
    }

    pub fn dev_load_demo(&self) {
        if !util::DEV_TOOLS {
            return;
        }
        let start = "2027-01-01";
        let upto = 330i64;
        let mut demo: EntryMap = EntryMap::new();
        for n in 1..=upto {
            let date = add_days(start, n - 1);
            let max_test = match n {
                1 => Some(20),
                100 => Some(38),
                200 => Some(51),
                300 => Some(62),
                _ => None,
            };
            demo.insert(
                date,
                DayEntry {
                    reps: n,
                    sets: suggested_sets(n),
                    proof: None,
                    extra_proof: None,
                    proof_required: false,
                    max_test,
                    updated_at: None,
                },
            );
        }
        let today = add_days(start, upto);
        let state = LocalState {
            v: 1,
            display_name: "Alex".into(),
            challenge: Challenge {
                start_date: start.into(),
                exercise_id: "pushups".into(),
                custom_exercise: None,
                proof_mode: false,
                reminder_enabled: true,
                reminder_time: "19:00".into(),
            },
            entries: demo,
            seen_proofs: vec![],
        };
        set_token(None);
        util::set_dev_date(Some(&today));
        save_local(&state);
        self.state.update(|s| {
            s.token = None;
            s.account = None;
            s.friends = None;
            s.local = Some(state.clone());
            s.today = util::get_today();
            s.mode = Mode::Local;
            s.tab = "today";
        });
        self.sync_native();
    }

    pub fn dev_reset(&self) {
        if !util::DEV_TOOLS {
            return;
        }
        set_token(None);
        util::set_dev_date(None);
        clear_local();
        self.state.update(|s| {
            s.token = None;
            s.account = None;
            s.friends = None;
            s.local = None;
            s.today = util::get_today();
            s.mode = Mode::Onboarding;
            s.tab = "today";
        });
    }
}

fn ids_arg(body: &Value) -> Option<Vec<i64>> {
    body.get("ids").and_then(|v| v.as_array()).map(|arr| arr.iter().filter_map(|x| x.as_i64()).collect())
}

pub fn suggested_for(remaining: i64) -> Vec<i64> {
    suggested_sets(remaining)
}

pub fn today_day(ledger: &Ledger) -> Option<DayLedger> {
    ledger.today.clone()
}

pub const _MIN_REPS: i64 = MIN_AI_REPS;
