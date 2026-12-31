//! opu-core — shared pure logic for Open Push-Up (web app + server).
//!
//! JSON shapes are camelCase and match the TypeScript types that the app used before.
//! No I/O, no clock, no platform code: every function takes the local date ("today") as a parameter.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DAYS: i64 = 365;
/// 1 + 2 + ... + 365
pub const YEAR_GOAL: i64 = (DAYS * (DAYS + 1)) / 2; // 66,795
pub const JOKERS_PER_MONTH: i64 = 1;
pub const DEFAULT_REMINDER_TIME: &str = "19:00";
pub const CHALLENGE_DEFAULT_START: &str = "2027-01-01";
pub const MIN_AI_REPS: i64 = 3;
pub const PROOF_MIN_MS: i64 = 3500;
pub const PROOF_MAX_MS: i64 = 16000;
pub const FINGERPRINT_FRAMES: usize = 6;
/// Höchstzahl an Wiederholungen, die pro Tag eingetragen werden können.
pub const MAX_DAILY_REPS: i64 = 20_000;

/// Etappenziele (Tage, die geschafft sind).
pub const MILESTONES: [i64; 10] = [7, 14, 30, 50, 100, 150, 200, 250, 300, 365];

pub const EXERCISE_IDS: [&str; 6] = ["pushups", "knee_pushups", "pullups", "dips", "squats", "custom"];

pub const MONTH_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez",
];

const MONTH_NAMES: [&str; 12] = [
    "Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober",
    "November", "Dezember",
];

fn default_true() -> bool {
    true
}

fn default_reminder_time() -> String {
    DEFAULT_REMINDER_TIME.to_string()
}

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AiMode {
    Elbow,
    Knee,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExerciseDef {
    pub id: String,
    pub name: String,
    pub ai_mode: AiMode,
}

pub fn exercises() -> Vec<ExerciseDef> {
    vec![
        ExerciseDef { id: "pushups".into(), name: "Liegestütze".into(), ai_mode: AiMode::Elbow },
        ExerciseDef { id: "knee_pushups".into(), name: "Knie-Liegestütze".into(), ai_mode: AiMode::Elbow },
        ExerciseDef { id: "pullups".into(), name: "Klimmzüge".into(), ai_mode: AiMode::Elbow },
        ExerciseDef { id: "dips".into(), name: "Dips".into(), ai_mode: AiMode::Elbow },
        ExerciseDef { id: "squats".into(), name: "Kniebeugen".into(), ai_mode: AiMode::Knee },
        ExerciseDef { id: "custom".into(), name: "Eigene Übung".into(), ai_mode: AiMode::Elbow },
    ]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Proof {
    pub hash: String,
    pub fingerprint: String,
    pub ai_reps: i64,
    pub duration_ms: i64,
    pub engine: String,
    pub at: String,
    #[serde(default = "default_true")]
    pub ai_verified: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayEntry {
    #[serde(default)]
    pub reps: i64,
    #[serde(default)]
    pub sets: Vec<i64>,
    #[serde(default)]
    pub proof: Option<Proof>,
    /// Zusätzlicher KI-Beweis: mehr Wiederholungen desselben Tages (zählt nur für die Gesamtzahl).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra_proof: Option<Proof>,
    #[serde(default)]
    pub proof_required: bool,
    #[serde(default)]
    pub max_test: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

pub type EntryMap = BTreeMap<String, DayEntry>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Challenge {
    pub start_date: String,
    pub exercise_id: String,
    #[serde(default)]
    pub custom_exercise: Option<String>,
    #[serde(default = "default_true")]
    pub proof_mode: bool,
    #[serde(default = "default_true")]
    pub reminder_enabled: bool,
    #[serde(default = "default_reminder_time")]
    pub reminder_time: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DayStatus {
    Done,
    Joker,
    Open,
    Pending,
    Future,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayLedger {
    pub date: String,
    pub day_number: i64,
    pub base: i64,
    pub debt_in: i64,
    pub target: i64,
    pub done: i64,
    pub open: i64,
    pub status: DayStatus,
    pub joker_used: bool,
    pub proof_required: bool,
    pub proof_ok: bool,
    pub has_proof: bool,
    pub sets_logged: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaxTest {
    pub date: String,
    pub day_number: i64,
    pub value: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthTotal {
    pub key: String,
    pub month: i64,
    pub year: i64,
    pub label: String,
    pub reps: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ledger {
    pub days: Vec<DayLedger>,
    pub today: Option<DayLedger>,
    pub started: bool,
    pub ended: bool,
    pub day_number_today: Option<i64>,
    pub total_reps: i64,
    pub total_target_so_far: i64,
    pub days_done: i64,
    pub days_joker: i64,
    pub days_open: i64,
    pub open_debt: i64,
    pub current_streak: i64,
    pub longest_streak: i64,
    pub best_month: Option<MonthTotal>,
    pub month_totals: Vec<MonthTotal>,
    pub jokers_used_by_month: BTreeMap<String, i64>,
    pub jokers_used_total: i64,
    pub joker_available_this_month: bool,
    pub week_done: i64,
    pub week_elapsed: i64,
    pub week_joker: i64,
    pub max_tests: Vec<MaxTest>,
    pub verified_days: i64,
    pub ai_reps_total: i64,
    pub proof_days: i64,
    pub total_sets: i64,
    /// Wirklich gemachte Wiederholungen (auch über das Tagesziel hinaus).
    pub total_done_all: i64,
    /// Zusätzliche, KI-geprüfte Wiederholungen (Zusatz-Videos).
    pub extra_reps_total: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentDay {
    pub date: String,
    pub status: DayStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendSummary {
    pub exercise: String,
    pub start_date: String,
    pub season: String,
    pub started: bool,
    pub ended: bool,
    pub day_number: Option<i64>,
    pub today_target: i64,
    pub today_done: i64,
    pub today_complete: bool,
    pub today_proof_required: bool,
    pub today_proof_ok: bool,
    pub current_streak: i64,
    pub longest_streak: i64,
    pub days_done: i64,
    pub percent_days: f64,
    pub total_reps: i64,
    pub verified_days: i64,
    pub ai_reps_total: i64,
    pub week_done: i64,
    pub week_elapsed: i64,
    pub joker_available_this_month: bool,
    pub open_debt: i64,
    pub recent: Vec<RecentDay>,
}

/// One achievement ("Abzeichen") computed from the ledger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Achievement {
    pub id: String,
    pub title: String,
    pub description: String,
    /// Lucide icon name, e.g. "flame".
    pub icon: String,
    pub earned: bool,
    /// 0.0 ..= 1.0
    pub progress: f64,
    /// current value, capped at target
    pub current: i64,
    pub target: i64,
}

/// Next milestone info for the "Heute" screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Milestone {
    /// days done so far
    pub current: i64,
    /// next milestone in days, or null when all are reached
    pub next: Option<i64>,
    /// days remaining until `next` (0 when all reached)
    pub remaining: i64,
    /// short name of the next milestone, e.g. "Erste Woche"
    pub label: String,
    /// display sentence, e.g. "Noch 5 Tage bis zur ersten Woche."
    pub hint: String,
}

/// One point of the max-test history curve.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaxTestPoint {
    pub day_number: i64,
    pub date: String,
    pub value: i64,
    /// difference to the previous test, null for the first
    pub delta: Option<i64>,
}

// ---------------------------------------------------------------------------
// Exercises
// ---------------------------------------------------------------------------

pub fn exercise_for(challenge: &Challenge) -> ExerciseDef {
    let all = exercises();
    let def = all
        .iter()
        .find(|e| e.id == challenge.exercise_id)
        .cloned()
        .unwrap_or_else(|| all[0].clone());
    if def.id == "custom" {
        let name = challenge
            .custom_exercise
            .as_deref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or("Eigene Übung")
            .to_string();
        return ExerciseDef { name, ..def };
    }
    def
}

// ---------------------------------------------------------------------------
// Calendar helpers (pure, UTC-free; dates are YYYY-MM-DD)
// ---------------------------------------------------------------------------

fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn parse_ymd(s: &str) -> Option<(i64, u32, u32)> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    if !b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) {
        return None;
    }
    let y: i64 = s[0..4].parse().ok()?;
    let m: u32 = s[5..7].parse().ok()?;
    let d: u32 = s[8..10].parse().ok()?;
    if !(1..=12).contains(&m) {
        return None;
    }
    if d < 1 || d > days_in_month(y, m) {
        return None;
    }
    Some((y, m, d))
}

/// Days since 1970-01-01 (Howard Hinnant's civil calendar algorithm).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let m = m as i64;
    let d = d as i64;
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

fn format_ymd(y: i64, m: u32, d: u32) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

fn date_to_days(s: &str) -> Option<i64> {
    parse_ymd(s).map(|(y, m, d)| days_from_civil(y, m, d))
}

fn days_to_date(z: i64) -> String {
    let (y, m, d) = civil_from_days(z);
    format_ymd(y, m, d)
}

pub fn is_valid_date_str(s: &str) -> bool {
    parse_ymd(s).is_some()
}

pub fn add_days(s: &str, n: i64) -> String {
    match date_to_days(s) {
        Some(z) => days_to_date(z + n),
        None => s.to_string(),
    }
}

/// Calendar days from a to b (b - a).
pub fn diff_days(a: &str, b: &str) -> i64 {
    match (date_to_days(a), date_to_days(b)) {
        (Some(za), Some(zb)) => zb - za,
        _ => 0,
    }
}

pub fn month_key(s: &str) -> String {
    s.chars().take(7).collect()
}

pub fn month_label(key: &str) -> String {
    let m: usize = key.get(5..7).and_then(|s| s.parse().ok()).unwrap_or(0);
    if (1..=12).contains(&m) {
        MONTH_NAMES[m - 1].to_string()
    } else {
        key.to_string()
    }
}

/// Monday of the week that contains s.
pub fn week_start_str(s: &str) -> String {
    match date_to_days(s) {
        Some(z) => {
            // 1970-01-01 was a Thursday. 0 = Sunday .. 6 = Saturday (like JS getDay()).
            let wd = (z + 4).rem_euclid(7);
            let offset = (wd + 6) % 7;
            days_to_date(z - offset)
        }
        None => s.to_string(),
    }
}

pub fn default_start_date(today: &str) -> String {
    if today < CHALLENGE_DEFAULT_START {
        CHALLENGE_DEFAULT_START.to_string()
    } else {
        today.to_string()
    }
}

pub fn season_label(start_date: &str) -> String {
    let start_year = start_date.chars().take(4).collect::<String>();
    let end = add_days(start_date, DAYS - 1);
    let end_year = end.chars().take(4).collect::<String>();
    if start_year == end_year {
        start_year
    } else {
        let short = end_year.chars().skip(2).take(2).collect::<String>();
        format!("{start_year}/{short}")
    }
}

/// Day number 1..=365 for a date, or None when outside the challenge.
pub fn day_number_for(start_date: &str, date: &str) -> Option<i64> {
    let n = diff_days(start_date, date) + 1;
    if (1..=DAYS).contains(&n) {
        Some(n)
    } else {
        None
    }
}

/// Splits reps into a suggested set plan (max 15 sets, about 10 reps each).
pub fn suggested_sets(remaining: i64) -> Vec<i64> {
    let n = remaining;
    if n <= 0 {
        return Vec::new();
    }
    let count = (((n as f64) / 10.0).round() as i64).clamp(1, 15);
    let base = n / count;
    let rest = n % count;
    (0..count).map(|i| base + if i < rest { 1 } else { 0 }).collect()
}

// ---------------------------------------------------------------------------
// Ledger
// ---------------------------------------------------------------------------

/// Computes the day-by-day ledger from challenge, entries and "today" (local date).
///
/// Rules:
/// - Day n has base target n.
/// - A day is complete when reps >= target and (no proof needed or an AI-verified proof exists).
/// - On a closed missed day: 1 joker per calendar month is used automatically. It keeps the
///   streak and skips that day's own base reps. Carried debt from earlier days stays. Further
///   missed days carry their unpaid reps (including old debt) to the next day.
/// - Today is never closed automatically.
pub fn compute_ledger(challenge: &Challenge, entries: &EntryMap, today: &str) -> Ledger {
    let start = challenge.start_date.clone();
    let end = add_days(&start, DAYS - 1);
    let started = today >= start.as_str();
    let ended = today > end.as_str();

    let mut days: Vec<DayLedger> = Vec::with_capacity(DAYS as usize);
    let mut joker_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut month_reps: BTreeMap<String, i64> = BTreeMap::new();
    let mut carry: i64 = 0;
    let mut today_idx: Option<usize> = None;
    let mut total_done_all: i64 = 0;
    let mut rep_extra_all: i64 = 0;

    for n in 1..=DAYS {
        let date = add_days(&start, n - 1);
        let base = n;
        let entry = entries.get(&date);

        if date.as_str() > today {
            days.push(DayLedger {
                date,
                day_number: n,
                base,
                debt_in: 0,
                target: base,
                done: 0,
                open: base,
                status: DayStatus::Future,
                joker_used: false,
                proof_required: false,
                proof_ok: true,
                has_proof: false,
                sets_logged: 0,
            });
            continue;
        }

        let is_today = date == today;
        let debt_in = carry;
        let target = base + debt_in;
        let reps_raw = entry.map(|e| e.reps.max(0)).unwrap_or(0);
        let done = reps_raw.min(target);
        let has_proof = entry
            .and_then(|e| e.proof.as_ref())
            .map(|p| p.ai_verified)
            .unwrap_or(false);
        // Today follows the current setting. Closed days use the snapshot taken when reps were logged.
        let proof_required = if is_today {
            challenge.proof_mode
        } else {
            challenge.proof_mode && entry.map(|e| e.proof_required).unwrap_or(false)
        };
        let proof_ok = !proof_required || has_proof;
        let complete = target > 0 && done >= target && proof_ok;

        let status: DayStatus;
        let mut joker_used = false;
        if complete {
            status = DayStatus::Done;
            carry = 0;
        } else if is_today {
            status = DayStatus::Pending;
        } else {
            let mk = month_key(&date);
            let count = *joker_counts.get(&mk).unwrap_or(&0);
            if count < JOKERS_PER_MONTH {
                status = DayStatus::Joker;
                joker_used = true;
                joker_counts.insert(mk, count + 1);
                carry = debt_in; // old debt stays; only this day's base reps are skipped
            } else {
                status = DayStatus::Open;
                carry = target - done;
            }
        }

        if done > 0 {
            *month_reps.entry(month_key(&date)).or_insert(0) += done;
        }
        total_done_all += reps_raw;
        rep_extra_all += entry.and_then(|e| e.extra_proof.as_ref()).filter(|p| p.ai_verified).map(|p| p.ai_reps).unwrap_or(0);

        let idx = days.len();
        days.push(DayLedger {
            date: date.clone(),
            day_number: n,
            base,
            debt_in,
            target,
            done,
            open: if complete { 0 } else { target - done },
            status,
            joker_used,
            proof_required,
            proof_ok,
            has_proof,
            sets_logged: entry.map(|e| e.sets.len() as i64).unwrap_or(0),
        });
        if is_today {
            today_idx = Some(idx);
        }
    }

    // Streaks. A pending today does not break the running streak yet.
    let mut current_streak: i64 = 0;
    {
        let mut i: i64 = match today_idx {
            Some(idx) => idx as i64,
            None => days.len() as i64 - 1,
        };
        if i >= 0 && days[i as usize].status == DayStatus::Pending {
            i -= 1;
        }
        while i >= 0 {
            let st = days[i as usize].status;
            if st == DayStatus::Done || st == DayStatus::Joker {
                current_streak += 1;
                i -= 1;
            } else {
                break;
            }
        }
    }

    let mut longest_streak: i64 = 0;
    let mut run: i64 = 0;
    for d in &days {
        if d.status == DayStatus::Done || d.status == DayStatus::Joker {
            run += 1;
            if run > longest_streak {
                longest_streak = run;
            }
        } else if d.status == DayStatus::Open {
            run = 0;
        }
        // pending and future days are skipped without breaking the run
    }

    let mut total_reps: i64 = 0;
    let mut total_target_so_far: i64 = 0;
    let mut days_done: i64 = 0;
    let mut days_joker: i64 = 0;
    let mut days_open: i64 = 0;
    let mut verified_days: i64 = 0;
    let mut ai_reps_total: i64 = 0;
    let mut proof_days: i64 = 0;
    let mut total_sets: i64 = 0;
    for d in &days {
        if d.status == DayStatus::Future {
            continue;
        }
        total_target_so_far += d.base;
        total_reps += d.done;
        match d.status {
            DayStatus::Done => days_done += 1,
            DayStatus::Joker => days_joker += 1,
            DayStatus::Open => days_open += 1,
            _ => {}
        }
        if let Some(e) = entries.get(&d.date) {
            if let Some(p) = e.proof.as_ref() {
                if p.ai_verified {
                    verified_days += 1;
                    ai_reps_total += p.ai_reps;
                }
                proof_days += 1;
            }
            if let Some(p) = e.extra_proof.as_ref() {
                if p.ai_verified {
                    ai_reps_total += p.ai_reps;
                }
            }
            total_sets += e.sets.len() as i64;
        }
    }

    let mut open_debt: i64 = 0;
    if let Some(idx) = today_idx {
        open_debt = days[idx].debt_in;
    } else if ended {
        open_debt = carry;
    }
    let jokers_used_total: i64 = joker_counts.values().sum();
    let joker_available_this_month = match today_idx {
        Some(_) => *joker_counts.get(&month_key(today)).unwrap_or(&0) < JOKERS_PER_MONTH,
        None => false,
    };

    // Current week (Monday to today).
    let mut week_done: i64 = 0;
    let mut week_elapsed: i64 = 0;
    let mut week_joker: i64 = 0;
    if today_idx.is_some() {
        let ws = week_start_str(today);
        for d in &days {
            if d.status == DayStatus::Future {
                continue;
            }
            if d.date.as_str() >= ws.as_str() && d.date.as_str() <= today {
                week_elapsed += 1;
                if d.status == DayStatus::Done {
                    week_done += 1;
                } else if d.status == DayStatus::Joker {
                    week_joker += 1;
                }
            }
        }
    }

    let month_totals: Vec<MonthTotal> = month_reps
        .iter()
        .map(|(key, &reps)| MonthTotal {
            key: key.clone(),
            month: key.get(5..7).and_then(|s| s.parse().ok()).unwrap_or(0),
            year: key.get(0..4).and_then(|s| s.parse().ok()).unwrap_or(0),
            label: month_label(key),
            reps,
        })
        .collect();
    let mut best_month: Option<MonthTotal> = None;
    for mt in &month_totals {
        if best_month.as_ref().map(|b| mt.reps > b.reps).unwrap_or(true) {
            best_month = Some(mt.clone());
        }
    }

    let mut max_tests: Vec<MaxTest> = Vec::new();
    for d in &days {
        if d.status == DayStatus::Future {
            continue;
        }
        if let Some(v) = entries.get(&d.date).and_then(|e| e.max_test) {
            if v > 0 {
                max_tests.push(MaxTest { date: d.date.clone(), day_number: d.day_number, value: v });
            }
        }
    }

    let today_ledger = today_idx.map(|i| days[i].clone());
    let day_number_today = today_idx.map(|i| days[i].day_number);

    Ledger {
        days,
        today: today_ledger,
        started,
        ended,
        day_number_today,
        total_reps,
        total_target_so_far,
        days_done,
        days_joker,
        days_open,
        open_debt,
        current_streak,
        longest_streak,
        best_month,
        month_totals,
        jokers_used_by_month: joker_counts,
        jokers_used_total,
        joker_available_this_month,
        week_done,
        week_elapsed,
        week_joker,
        max_tests,
        verified_days,
        ai_reps_total,
        proof_days,
        total_sets,
        total_done_all,
        extra_reps_total: rep_extra_all,
    }
}

/// Compact progress summary shown to friends (and on public cards).
pub fn build_friend_summary(challenge: &Challenge, entries: &EntryMap, today: &str) -> FriendSummary {
    build_friend_summary_n(challenge, entries, today, 14)
}

pub fn build_friend_summary_n(
    challenge: &Challenge,
    entries: &EntryMap,
    today: &str,
    recent_days: usize,
) -> FriendSummary {
    let ledger = compute_ledger(challenge, entries, today);
    let processed: Vec<&DayLedger> = ledger
        .days
        .iter()
        .filter(|d| d.status != DayStatus::Future)
        .collect();
    let skip = processed.len().saturating_sub(recent_days);
    let recent: Vec<RecentDay> = processed
        .iter()
        .skip(skip)
        .map(|d| RecentDay { date: d.date.clone(), status: d.status })
        .collect();
    let t = ledger.today.as_ref();
    FriendSummary {
        exercise: exercise_for(challenge).name,
        start_date: challenge.start_date.clone(),
        season: season_label(&challenge.start_date),
        started: ledger.started,
        ended: ledger.ended,
        day_number: ledger.day_number_today,
        today_target: t.map(|d| d.target).unwrap_or(0),
        today_done: t.map(|d| d.done).unwrap_or(0),
        today_complete: t.map(|d| d.status == DayStatus::Done).unwrap_or(false),
        today_proof_required: t.map(|d| d.proof_required).unwrap_or(false),
        today_proof_ok: t.map(|d| d.proof_ok).unwrap_or(true),
        current_streak: ledger.current_streak,
        longest_streak: ledger.longest_streak,
        days_done: ledger.days_done,
        percent_days: ((ledger.days_done as f64 / DAYS as f64) * 1000.0).round() / 10.0,
        total_reps: ledger.total_reps,
        verified_days: ledger.verified_days,
        ai_reps_total: ledger.ai_reps_total,
        week_done: ledger.week_done,
        week_elapsed: ledger.week_elapsed,
        joker_available_this_month: ledger.joker_available_this_month,
        open_debt: ledger.open_debt,
        recent,
    }
}

// ---------------------------------------------------------------------------
// Achievements, milestones, max-test series
// ---------------------------------------------------------------------------

fn milestone_name(n: i64) -> &'static str {
    match n {
        7 => "Erste Woche",
        14 => "Zwei Wochen",
        30 => "Ein Monat",
        50 => "Fünfzig Tage",
        100 => "Hundert Tage",
        150 => "150 Tage",
        200 => "200 Tage",
        250 => "250 Tage",
        300 => "300 Tage",
        365 => "Ganzes Jahr",
        _ => "Etappenziel",
    }
}

/// True when the calendar month `key` ("YYYY-MM") is fully over at `today`.
fn month_has_ended(key: &str, today: &str) -> bool {
    let Some(y) = key.get(0..4).and_then(|s| s.parse::<i64>().ok()) else {
        return false;
    };
    let Some(m) = key.get(5..7).and_then(|s| s.parse::<u32>().ok()) else {
        return false;
    };
    if !(1..=12).contains(&m) {
        return false;
    }
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    let first_of_next = days_from_civil(ny, nm, 1);
    let last_of_month = days_to_date(first_of_next - 1);
    last_of_month.as_str() <= today
}

/// Number of fully completed calendar months inside the challenge without any missed day.
fn count_perfect_months(ledger: &Ledger, today: &str) -> i64 {
    let mut months: BTreeMap<String, bool> = BTreeMap::new(); // month key -> all days done
    for d in &ledger.days {
        if d.status == DayStatus::Future {
            continue;
        }
        let e = months.entry(month_key(&d.date)).or_insert(true);
        if d.status != DayStatus::Done {
            *e = false;
        }
    }
    months
        .iter()
        .filter(|(mk, all_done)| **all_done && month_has_ended(mk, today))
        .count() as i64
}

/// Computes the achievement list deterministically from challenge, entries and today.
/// Order is fixed (definition order); earned ones keep their progress at 1.0.
pub fn compute_achievements(challenge: &Challenge, entries: &EntryMap, today: &str) -> Vec<Achievement> {
    let ledger = compute_ledger(challenge, entries, today);
    let max_test_max = ledger.max_tests.iter().map(|m| m.value).max().unwrap_or(0);
    let perfect_months = count_perfect_months(&ledger, today);

    let mut out: Vec<Achievement> = Vec::new();
    {
        let mut push = |id: &str, title: &str, description: &str, icon: &str, current: i64, target: i64| {
            let target = target.max(1);
            let capped = current.max(0).min(target);
            out.push(Achievement {
                id: id.to_string(),
                title: title.to_string(),
                description: description.to_string(),
                icon: icon.to_string(),
                earned: current >= target,
                progress: (capped as f64 / target as f64).clamp(0.0, 1.0),
                current: capped,
                target,
            });
        };

        push(
            "first_day",
            "Der erste Schritt",
            "Tag 1 deiner Challenge ist geschafft.",
            "flag",
            ledger.days_done,
            1,
        );
        push(
            "days_7",
            "Eine Woche dabei",
            "7 Tage deiner Challenge geschafft.",
            "calendar-check",
            ledger.days_done,
            7,
        );
        push(
            "days_14",
            "Zwei Wochen",
            "14 Tage deiner Challenge geschafft.",
            "calendar-days",
            ledger.days_done,
            14,
        );
        push(
            "days_30",
            "Ein Monat",
            "30 Tage deiner Challenge geschafft.",
            "calendar-days",
            ledger.days_done,
            30,
        );
        push(
            "days_100",
            "Hundert Tage",
            "100 Tage deiner Challenge geschafft.",
            "trophy",
            ledger.days_done,
            100,
        );
        push(
            "days_183",
            "Halbzeit",
            "Die Hälfte des Jahres geschafft (183 Tage).",
            "medal",
            ledger.days_done,
            183,
        );
        push(
            "year_goal",
            "Ganzes Jahr",
            "Alle 365 Tage deiner Challenge geschafft.",
            "crown",
            ledger.days_done,
            365,
        );
        push(
            "streak_3",
            "Dreier-Serie",
            "3 Tage in Folge dran geblieben.",
            "flame",
            ledger.longest_streak,
            3,
        );
        push(
            "streak_7",
            "Wochen-Serie",
            "7 Tage in Folge dran geblieben.",
            "flame",
            ledger.longest_streak,
            7,
        );
        push(
            "streak_30",
            "Monats-Serie",
            "30 Tage in Folge dran geblieben.",
            "flame",
            ledger.longest_streak,
            30,
        );
        push(
            "streak_100",
            "Eiserne Serie",
            "100 Tage in Folge dran geblieben.",
            "flame",
            ledger.longest_streak,
            100,
        );
        push(
            "reps_100",
            "Erste Hundert",
            "100 Wiederholungen insgesamt geschafft.",
            "dumbbell",
            ledger.total_reps,
            100,
        );
        push(
            "reps_1000",
            "Tausend",
            "1.000 Wiederholungen insgesamt geschafft.",
            "dumbbell",
            ledger.total_reps,
            1000,
        );
        push(
            "reps_10000",
            "Zehntausend",
            "10.000 Wiederholungen insgesamt geschafft.",
            "dumbbell",
            ledger.total_reps,
            10_000,
        );
        push(
            "joker_first",
            "Joker gezogen",
            "Deinen ersten Joker genutzt. Kein Drama, weiter geht's.",
            "repeat",
            ledger.days_joker,
            1,
        );
        push(
            "proof_first",
            "KI-Beweis",
            "Den ersten Tag mit KI-Video-Beweis abgeschlossen.",
            "scan-face",
            ledger.verified_days,
            1,
        );
        push(
            "proof_30",
            "Beweis-Profi",
            "30 Tage mit KI-Video-Beweis abgeschlossen.",
            "scan-face",
            ledger.verified_days,
            30,
        );
        push(
            "max_test_first",
            "Max-Test",
            "Deinen ersten Max-Test gemacht.",
            "zap",
            ledger.max_tests.len() as i64,
            1,
        );
        push(
            "max_test_50",
            "Fünfzig am Stück",
            "50 Wiederholungen in einem Max-Test geschafft.",
            "zap",
            max_test_max,
            50,
        );
        push(
            "month_perfect",
            "Perfekter Monat",
            "Einen ganzen Monat ohne Lücke und ohne Joker geschafft.",
            "star",
            perfect_months,
            1,
        );
    }
    out
}

/// Next milestone based on the number of days done.
pub fn next_milestone(days_done: i64) -> Milestone {
    let current = days_done.max(0);
    for &m in MILESTONES.iter() {
        if current < m {
            let remaining = m - current;
            let name = milestone_name(m);
            let hint = if remaining == 1 {
                format!("Noch 1 Tag bis zur Etappe „{name}“.")
            } else {
                format!("Noch {remaining} Tage bis zur Etappe „{name}“.")
            };
            return Milestone {
                current,
                next: Some(m),
                remaining,
                label: name.to_string(),
                hint,
            };
        }
    }
    Milestone {
        current,
        next: None,
        remaining: 0,
        label: "Alle Etappenziele erreicht".to_string(),
        hint: "Du hast alle Etappenziele geschafft.".to_string(),
    }
}

/// Max-test history with deltas to the previous test.
pub fn max_test_series(max_tests: &[MaxTest]) -> Vec<MaxTestPoint> {
    let mut out: Vec<MaxTestPoint> = Vec::with_capacity(max_tests.len());
    for m in max_tests {
        let delta = out.last().map(|p: &MaxTestPoint| m.value - p.value);
        out.push(MaxTestPoint {
            day_number: m.day_number,
            date: m.date.clone(),
            value: m.value,
            delta,
        });
    }
    out
}

#[cfg(test)]
mod extra_tests {
    use super::*;
    use serde_json::json;

    fn ch(proof_mode: bool) -> Challenge {
        Challenge {
            start_date: "2027-01-01".into(),
            exercise_id: "pushups".into(),
            custom_exercise: None,
            proof_mode,
            reminder_enabled: true,
            reminder_time: "19:00".into(),
        }
    }

    #[test]
    fn total_done_counts_reps_beyond_target() {
        let e: EntryMap = serde_json::from_value(json!({
            "2027-01-01": { "reps": 30, "sets": [10, 10, 10], "extraProof": {
                "hash": "b".repeat(64), "fingerprint": "0123456789abcdef,0123456789abcdef,0123456789abcdef",
                "aiReps": 12, "durationMs": 5000, "engine": "test", "at": "2027-01-01T10:00:00Z", "aiVerified": true } },
            "2027-01-02": { "reps": 2, "sets": [2] }
        })).unwrap();
        let l = compute_ledger(&ch(false), &e, "2027-01-02");
        assert_eq!(l.total_reps, 3); // 1 + 2 Ziel-Wiederholungen
        assert_eq!(l.total_done_all, 32);
        assert_eq!(l.extra_reps_total, 12);
        assert_eq!(l.ai_reps_total, 12);
        assert_eq!(l.verified_days, 0);
        assert_eq!(l.month_totals[0].reps, 3);
        assert_eq!(l.today.as_ref().unwrap().done, 2);
        // 30 gemacht: Tag 1 ist voll (30 gedeckelt), Tag 2 voll, keine Schuld
        assert_eq!(l.days[0].done, 1);
        assert_eq!(l.days[1].open, 0);
        let l3 = compute_ledger(&ch(false), &e, "2027-01-03");
        assert_eq!(l3.today.as_ref().unwrap().target, 3);
    }

    #[test]
    fn extra_proof_counts_only_when_verified() {
        let e: EntryMap = serde_json::from_value(json!({
            "2027-01-01": { "reps": 1, "sets": [1], "extraProof": {
                "hash": "c".repeat(64), "fingerprint": "0123456789abcdef,0123456789abcdef,0123456789abcdef",
                "aiReps": 9, "durationMs": 5000, "engine": "test", "at": "2027-01-01T10:00:00Z", "aiVerified": false } }
        })).unwrap();
        let l = compute_ledger(&ch(false), &e, "2027-01-01");
        assert_eq!(l.extra_reps_total, 0);
        assert_eq!(l.ai_reps_total, 0);
        assert_eq!(l.total_done_all, 1);
    }
}

// ---------------------------------------------------------------------------
// Fingerprint helpers (dHash frames)
// ---------------------------------------------------------------------------

fn is_lower_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn is_valid_fingerprint(fp: &str) -> bool {
    let parts: Vec<&str> = fp.split(',').collect();
    if parts.len() < 3 || parts.len() > 12 {
        return false;
    }
    parts.iter().all(|p| is_lower_hex(p, 16))
}

pub fn is_valid_hash(hash: &str) -> bool {
    is_lower_hex(hash, 64)
}

/// Hamming distance between two 64-bit hex strings (0..=64).
pub fn hamming_hex(a: &str, b: &str) -> u32 {
    if a.len() != b.len() {
        return 64;
    }
    let mut dist: u32 = 0;
    for (ca, cb) in a.bytes().zip(b.bytes()) {
        let da = (ca as char).to_digit(16);
        let db = (cb as char).to_digit(16);
        match (da, db) {
            (Some(x), Some(y)) => dist += (x ^ y).count_ones(),
            _ => return 64,
        }
    }
    dist
}

/// Average per-frame dHash distance between two fingerprints (0..=64).
pub fn fingerprint_distance(a: &str, b: &str) -> f64 {
    let fa: Vec<&str> = a.split(',').collect();
    let fb: Vec<&str> = b.split(',').collect();
    let n = fa.len().min(fb.len());
    if n == 0 {
        return 64.0;
    }
    let mut sum: u64 = 0;
    for i in 0..n {
        sum += hamming_hex(fa[i], fb[i]) as u64;
    }
    sum as f64 / n as f64
}

/// True when two fingerprints look like the same footage (default max. 8 bits average).
pub fn fingerprints_similar(a: &str, b: &str) -> bool {
    fingerprints_similar_with(a, b, 8.0)
}

pub fn fingerprints_similar_with(a: &str, b: &str, max_avg_bits: f64) -> bool {
    if !is_valid_fingerprint(a) || !is_valid_fingerprint(b) {
        return false;
    }
    fingerprint_distance(a, b) <= max_avg_bits
}

// ---------------------------------------------------------------------------
// Formatting (de-DE)
// ---------------------------------------------------------------------------

/// German number format: 66975 -> "66.975".
pub fn format_number(n: f64) -> String {
    let rounded = n.round() as i64;
    let neg = rounded < 0;
    let digits = (rounded as i128).abs().to_string();
    let len = digits.len();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    if neg {
        format!("-{out}")
    } else {
        out
    }
}

/// German percent format: format_percent(3, 100) -> "3 %", (1, 3) -> "33 %", (1, 200) -> "0,5 %".
pub fn format_percent(part: f64, whole: f64) -> String {
    if whole <= 0.0 {
        return "0 %".to_string();
    }
    let p = (part / whole) * 100.0;
    let r = if p >= 10.0 { p.round() } else { (p * 10.0).round() / 10.0 };
    let s = if r.fract() == 0.0 {
        format!("{}", r as i64)
    } else {
        format!("{r:.1}").replace('.', ",")
    };
    format!("{s} %")
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ch(proof_mode: bool) -> Challenge {
        Challenge {
            start_date: "2027-01-01".into(),
            exercise_id: "pushups".into(),
            custom_exercise: None,
            proof_mode,
            reminder_enabled: true,
            reminder_time: "19:00".into(),
        }
    }

    fn entries(v: serde_json::Value) -> EntryMap {
        serde_json::from_value(v).expect("valid entries")
    }

    fn fp(seed: i64) -> String {
        // Deterministic, well-mixed frames far apart in Hamming space.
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

    fn proof_json(ai_reps: i64) -> serde_json::Value {
        json!({
            "hash": "a".repeat(64),
            "fingerprint": "0f0f0f0f0f0f0f0f,".repeat(6).trim_end_matches(','),
            "aiReps": ai_reps,
            "durationMs": 6000,
            "engine": "test",
            "at": "2027-01-01T10:00:00.000Z",
            "aiVerified": true
        })
    }

    #[test]
    fn date_helpers_and_constants() {
        assert_eq!(DAYS, 365);
        assert_eq!(YEAR_GOAL, 66795);
        assert_eq!(add_days("2027-01-01", 364), "2027-12-31");
        assert_eq!(add_days("2027-01-31", 1), "2027-02-01");
        assert_eq!(add_days("2028-02-28", 1), "2028-02-29"); // leap year
        assert_eq!(add_days("2027-02-28", 1), "2027-03-01");
        assert_eq!(day_number_for("2027-01-01", "2027-01-01"), Some(1));
        assert_eq!(day_number_for("2027-01-01", "2027-12-31"), Some(365));
        assert_eq!(day_number_for("2027-01-01", "2028-01-01"), None);
        assert_eq!(day_number_for("2027-01-01", "2026-12-31"), None);
        assert_eq!(season_label("2027-01-01"), "2027");
        assert_eq!(season_label("2027-10-01"), "2027/28");
        assert_eq!(week_start_str("2027-01-01"), "2026-12-28"); // Friday -> Monday
        assert_eq!(week_start_str("2026-12-28"), "2026-12-28"); // Monday
        assert_eq!(week_start_str("2027-01-03"), "2026-12-28"); // Sunday
        assert_eq!(default_start_date("2026-12-31"), "2027-01-01");
        assert_eq!(default_start_date("2027-03-05"), "2027-03-05");
        assert!(is_valid_date_str("2027-02-28"));
        assert!(!is_valid_date_str("2027-02-29"));
        assert!(!is_valid_date_str("2027-13-01"));
        assert!(!is_valid_date_str("2027-1-01"));
        assert!(!is_valid_date_str("kaputt"));
        assert_eq!(diff_days("2027-01-01", "2027-01-04"), 3);
        assert_eq!(month_key("2027-03-15"), "2027-03");
        assert_eq!(month_label("2027-03"), "März");
        assert_eq!(month_label("2027-12"), "Dezember");
    }

    #[test]
    fn exercises_and_custom_name() {
        let def = exercise_for(&ch(false));
        assert_eq!(def.name, "Liegestütze");
        assert_eq!(def.ai_mode, AiMode::Elbow);
        let custom = Challenge { exercise_id: "custom".into(), custom_exercise: Some("  Burpees  ".into()), ..ch(false) };
        assert_eq!(exercise_for(&custom).name, "Burpees");
        let custom_empty = Challenge { exercise_id: "custom".into(), custom_exercise: None, ..ch(false) };
        assert_eq!(exercise_for(&custom_empty).name, "Eigene Übung");
        let unknown = Challenge { exercise_id: "nope".into(), ..ch(false) };
        assert_eq!(exercise_for(&unknown).name, "Liegestütze");
        assert_eq!(EXERCISE_IDS.len(), exercises().len());
        // JSON shape
        let v = serde_json::to_value(&def).unwrap();
        assert_eq!(v["aiMode"], "elbow");
        assert_eq!(v["id"], "pushups");
    }

    #[test]
    fn suggested_sets_split() {
        assert_eq!(suggested_sets(0), Vec::<i64>::new());
        assert_eq!(suggested_sets(-3), Vec::<i64>::new());
        assert_eq!(suggested_sets(1), vec![1]);
        assert_eq!(suggested_sets(5), vec![5]);
        assert_eq!(suggested_sets(42), vec![11, 11, 10, 10]);
        let s100 = suggested_sets(100);
        assert_eq!(s100.len(), 10);
        assert!(s100.iter().all(|&n| n == 10));
        let big = suggested_sets(365);
        assert_eq!(big.len(), 15);
        assert_eq!(big.iter().sum::<i64>(), 365);
        for n in [2, 12, 37, 99, 250, 511, 900] {
            let sets = suggested_sets(n);
            assert_eq!(sets.iter().sum::<i64>(), n);
            assert!((1..=15).contains(&sets.len()));
            let mx = *sets.iter().max().unwrap();
            let mn = *sets.iter().min().unwrap();
            assert!(mx - mn <= 1);
        }
    }

    #[test]
    fn day_one_completes() {
        let e = entries(json!({ "2027-01-01": { "reps": 1, "sets": [1] } }));
        let l = compute_ledger(&ch(false), &e, "2027-01-01");
        let t = l.today.as_ref().unwrap();
        assert_eq!(t.status, DayStatus::Done);
        assert_eq!(t.target, 1);
        assert_eq!(t.done, 1);
        assert_eq!(l.current_streak, 1);
        assert_eq!(l.longest_streak, 1);
        assert_eq!(l.total_reps, 1);
        assert_eq!(l.days_done, 1);
        assert_eq!(l.open_debt, 0);
        assert!(l.joker_available_this_month);
        assert_eq!(l.week_done, 1);
        assert_eq!(l.week_elapsed, 1);
        assert!(l.started);
        assert!(!l.ended);
    }

    #[test]
    fn joker_covers_first_miss_next_miss_carries() {
        let e = entries(json!({ "2027-01-01": { "reps": 1, "sets": [1] } }));
        let l = compute_ledger(&ch(false), &e, "2027-01-04");
        assert_eq!(l.days[0].status, DayStatus::Done);
        assert_eq!(l.days[1].status, DayStatus::Joker);
        assert!(l.days[1].joker_used);
        assert_eq!(l.days[2].status, DayStatus::Open);
        assert_eq!(l.days[2].target, 3);
        assert_eq!(l.days[2].open, 3);
        let t = l.today.as_ref().unwrap();
        assert_eq!(t.date, "2027-01-04");
        assert_eq!(t.status, DayStatus::Pending);
        assert_eq!(t.debt_in, 3);
        assert_eq!(t.target, 7);
        assert_eq!(l.open_debt, 3);
        assert_eq!(l.current_streak, 0);
        assert_eq!(l.longest_streak, 2);
        assert_eq!(l.jokers_used_total, 1);
        assert!(!l.joker_available_this_month);
    }

    #[test]
    fn partial_and_second_miss_accumulate() {
        let e = entries(json!({
            "2027-01-01": { "reps": 1, "sets": [1] },
            "2027-01-04": { "reps": 2, "sets": [2] }
        }));
        let l = compute_ledger(&ch(false), &e, "2027-01-05");
        assert_eq!(l.days[1].status, DayStatus::Joker);
        assert_eq!(l.days[2].status, DayStatus::Open);
        assert_eq!(l.days[3].status, DayStatus::Open);
        assert_eq!(l.days[3].target, 7);
        assert_eq!(l.days[3].open, 5);
        assert_eq!(l.days[3].done, 2);
        assert_eq!(l.today.as_ref().unwrap().target, 10);
        assert_eq!(l.open_debt, 5);
        assert_eq!(l.days_open, 2);
        assert_eq!(l.days_done, 1);
    }

    #[test]
    fn new_month_gives_new_joker_old_debt_stays() {
        let e = entries(json!({ "2027-01-01": { "reps": 1, "sets": [1] } }));
        let l = compute_ledger(&ch(false), &e, "2027-02-02");
        assert_eq!(l.days[30].date, "2027-01-31");
        assert_eq!(l.days[30].status, DayStatus::Open);
        let feb1 = &l.days[31];
        let feb2 = &l.days[32];
        assert_eq!(feb1.date, "2027-02-01");
        assert_eq!(feb1.status, DayStatus::Joker);
        assert!(feb1.joker_used);
        assert_eq!(feb2.debt_in, feb1.debt_in);
        assert_eq!(feb1.open, feb1.target);
        assert_eq!(feb2.base, 33);
        assert_eq!(feb2.target, feb2.base + feb2.debt_in);
        assert_eq!(l.today.as_ref().unwrap().target, feb2.base + feb2.debt_in);
        assert_eq!(l.jokers_used_by_month.get("2027-01"), Some(&1));
        assert_eq!(l.jokers_used_by_month.get("2027-02"), Some(&1));
        assert!(!l.joker_available_this_month);
    }

    #[test]
    fn completed_day_pays_off_all_debt() {
        let e = entries(json!({
            "2027-01-01": { "reps": 1, "sets": [1] },
            "2027-01-04": { "reps": 7, "sets": [4, 3] }
        }));
        let l = compute_ledger(&ch(false), &e, "2027-01-05");
        assert_eq!(l.days[2].status, DayStatus::Open);
        assert_eq!(l.days[3].status, DayStatus::Done);
        let t = l.today.as_ref().unwrap();
        assert_eq!(t.target, 5);
        assert_eq!(t.debt_in, 0);
        assert_eq!(l.open_debt, 0);
        assert_eq!(l.days_done, 2);
        assert_eq!(l.total_reps, 8);
    }

    #[test]
    fn proof_mode_rules() {
        let c = ch(true);

        // Yesterday: full reps, no proof -> not done, closed as joker.
        let e = entries(json!({ "2027-01-01": { "reps": 1, "sets": [1], "proofRequired": true } }));
        let l = compute_ledger(&c, &e, "2027-01-02");
        assert_eq!(l.days[0].status, DayStatus::Joker);
        assert!(l.days[0].proof_required);
        assert!(!l.days[0].proof_ok);
        assert_eq!(l.days[0].open, 0);

        // Yesterday: full reps + verified proof -> done.
        let e = entries(json!({
            "2027-01-01": { "reps": 1, "sets": [1], "proofRequired": true, "proof": proof_json(1) }
        }));
        let l = compute_ledger(&c, &e, "2027-01-02");
        assert_eq!(l.days[0].status, DayStatus::Done);
        assert_eq!(l.verified_days, 1);
        assert_eq!(l.ai_reps_total, 1);
        assert_eq!(l.proof_days, 1);

        // Today: full reps without proof stays pending with 0 open.
        let e = entries(json!({ "2027-01-01": { "reps": 1, "sets": [1] } }));
        let l = compute_ledger(&c, &e, "2027-01-01");
        let t = l.today.as_ref().unwrap();
        assert_eq!(t.status, DayStatus::Pending);
        assert!(t.proof_required);
        assert!(!t.proof_ok);
        assert_eq!(t.open, 0);
        assert_eq!(t.done, 1);

        // Today: proof before reps is fine; with reps it completes.
        let e = entries(json!({ "2027-01-01": { "reps": 1, "sets": [1], "proof": proof_json(5) } }));
        let l = compute_ledger(&c, &e, "2027-01-01");
        assert_eq!(l.today.as_ref().unwrap().status, DayStatus::Done);

        // Entry logged in trust mode stays valid after proof mode is switched on later.
        let e = entries(json!({ "2027-01-01": { "reps": 1, "sets": [1], "proofRequired": false } }));
        let l = compute_ledger(&c, &e, "2027-01-02");
        assert_eq!(l.days[0].status, DayStatus::Done);

        // Switching proof mode off turns a complete, unproven day into done.
        let e = entries(json!({ "2027-01-01": { "reps": 1, "sets": [1], "proofRequired": true } }));
        let l = compute_ledger(&ch(false), &e, "2027-01-02");
        assert_eq!(l.days[0].status, DayStatus::Done);
    }

    #[test]
    fn streak_counts_joker_and_ignores_pending_today() {
        let e = entries(json!({
            "2027-01-01": { "reps": 1, "sets": [1] },
            "2027-01-03": { "reps": 3, "sets": [3] },
            "2027-01-04": { "reps": 4, "sets": [4] }
        }));
        let l = compute_ledger(&ch(false), &e, "2027-01-04");
        assert_eq!(l.days[1].status, DayStatus::Joker);
        assert_eq!(l.current_streak, 4);
        assert_eq!(l.longest_streak, 4);
        assert_eq!(l.days_done, 3);
        assert_eq!(l.days_joker, 1);
        assert_eq!(l.total_reps, 8);
    }

    #[test]
    fn capping_reps_above_target() {
        let e = entries(json!({ "2027-01-01": { "reps": 9, "sets": [9] } }));
        let l = compute_ledger(&ch(false), &e, "2027-01-01");
        assert_eq!(l.today.as_ref().unwrap().done, 1);
        assert_eq!(l.total_reps, 1);
    }

    #[test]
    fn before_start_future_and_after_end() {
        let pre = compute_ledger(&ch(false), &EntryMap::new(), "2026-12-31");
        assert!(!pre.started);
        assert!(pre.today.is_none());
        assert_eq!(pre.total_reps, 0);
        assert!(pre.days.iter().all(|d| d.status == DayStatus::Future));
        assert!(!pre.joker_available_this_month);

        let early = compute_ledger(&ch(false), &EntryMap::new(), "2027-01-01");
        assert_eq!(early.today.as_ref().unwrap().status, DayStatus::Pending);
        assert_eq!(early.days[1].status, DayStatus::Future);
        assert_eq!(early.days[364].status, DayStatus::Future);

        let l = compute_ledger(&ch(false), &EntryMap::new(), "2028-01-01");
        assert!(l.ended);
        assert!(l.today.is_none());
        assert!(l.days.iter().all(|d| d.status != DayStatus::Future));
        assert_eq!(l.days[364].date, "2027-12-31");
    }

    #[test]
    fn best_month_max_tests_totals_and_summary() {
        let e = entries(json!({
            "2027-01-01": { "reps": 1, "sets": [1], "maxTest": 20 },
            "2027-01-02": { "reps": 2, "sets": [2], "maxTest": 25 }
        }));
        let l = compute_ledger(&ch(false), &e, "2027-01-02");
        assert_eq!(l.total_reps, 3);
        assert_eq!(l.days_done, 2);
        assert_eq!(l.best_month.as_ref().unwrap().label, "Januar");
        assert_eq!(l.best_month.as_ref().unwrap().reps, 3);
        assert_eq!(
            l.max_tests,
            vec![
                MaxTest { date: "2027-01-01".into(), day_number: 1, value: 20 },
                MaxTest { date: "2027-01-02".into(), day_number: 2, value: 25 }
            ]
        );
        assert_eq!(l.total_sets, 2);

        let pull = Challenge { exercise_id: "pullups".into(), ..ch(false) };
        let s = build_friend_summary(&pull, &e, "2027-01-02");
        assert_eq!(s.exercise, "Klimmzüge");
        assert_eq!(s.season, "2027");
        assert_eq!(s.days_done, 2);
        assert_eq!(s.percent_days, 0.5);
        assert_eq!(s.total_reps, 3);
        assert_eq!(s.week_done, 2);
        assert_eq!(s.week_elapsed, 2);
        assert_eq!(s.current_streak, 2);
        assert!(s.today_complete);
        assert_eq!(
            s.recent,
            vec![
                RecentDay { date: "2027-01-01".into(), status: DayStatus::Done },
                RecentDay { date: "2027-01-02".into(), status: DayStatus::Done }
            ]
        );
        // JSON field names
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["todayComplete"], true);
        assert_eq!(v["percentDays"], 0.5);
        assert_eq!(v["startDate"], "2027-01-01");
        assert_eq!(v["recent"][0]["status"], "done");
    }

    #[test]
    fn ledger_json_shape() {
        let e = entries(json!({
            "2027-01-01": { "reps": 1, "sets": [1], "proof": proof_json(5) }
        }));
        let l = compute_ledger(&ch(true), &e, "2027-01-01");
        let v = serde_json::to_value(&l).unwrap();
        assert_eq!(v["today"]["status"], "done");
        assert_eq!(v["today"]["dayNumber"], 1);
        assert_eq!(v["today"]["proofRequired"], true);
        assert_eq!(v["dayNumberToday"], 1);
        assert_eq!(v["jokerAvailableThisMonth"], true);
        assert_eq!(v["days"][1]["status"], "future");
        assert!(v["bestMonth"].is_object());
        let entry_v = serde_json::to_value(e.get("2027-01-01").unwrap()).unwrap();
        assert_eq!(entry_v["proof"]["aiVerified"], true);
        assert_eq!(entry_v["proof"]["aiReps"], 5);
        assert_eq!(entry_v["proofRequired"], false);
        assert!(entry_v["maxTest"].is_null());
    }

    #[test]
    fn fingerprint_validation_and_similarity() {
        let a = "0f0f0f0f0f0f0f0f,".repeat(6);
        let a = a.trim_end_matches(',').to_string();
        let one_bit = "0f0f0f0f0f0f0f0e,".repeat(6);
        let one_bit = one_bit.trim_end_matches(',').to_string();
        let far = "ffffffffffffffff,".repeat(6);
        let far = far.trim_end_matches(',').to_string();
        assert!(is_valid_fingerprint(&a));
        assert!(!is_valid_fingerprint("zz"));
        assert!(!is_valid_fingerprint("0f0f0f0f0f0f0f0f")); // only one frame
        assert!(!is_valid_fingerprint(&"0F0F0F0F0F0F0F0F,".repeat(6).trim_end_matches(',').to_string()));
        assert!((fingerprint_distance(&a, &a) - 0.0).abs() < f64::EPSILON);
        assert!(fingerprint_distance(&a, &one_bit) <= 1.0);
        assert!(fingerprints_similar(&a, &one_bit));
        assert!(!fingerprints_similar(&a, &far));
        assert!(!fingerprints_similar(&a, "kaputt"));
        assert_eq!(hamming_hex("0", "f"), 4);
        assert_eq!(hamming_hex("0f", "f0"), 8);
        assert_eq!(hamming_hex("00", "000"), 64);
        assert!(is_valid_hash(&"a".repeat(64)));
        assert!(!is_valid_hash(&"a".repeat(63)));
        assert!(!is_valid_hash(&"g".repeat(64)));
        // Distinct seeds are far apart.
        assert!(!fingerprints_similar(&fp(101), &fp(102)));
        assert!(fingerprints_similar(&fp(101), &fp(101)));
    }

    #[test]
    fn formatting() {
        assert_eq!(format_number(66975.0), "66.975");
        assert_eq!(format_number(5.4), "5");
        assert_eq!(format_number(1234567.0), "1.234.567");
        assert_eq!(format_number(0.0), "0");
        assert_eq!(format_percent(3.0, 100.0), "3 %");
        assert_eq!(format_percent(1.0, 3.0), "33 %");
        assert_eq!(format_percent(1.0, 200.0), "0,5 %");
        assert_eq!(format_percent(1.0, 0.0), "0 %");
        assert_eq!(format_percent(365.0, 365.0), "100 %");
    }

    #[test]
    fn achievements_are_deterministic_and_cover_progress() {
        // Fresh start: nothing earned, all progress 0.
        let none = compute_achievements(&ch(true), &EntryMap::new(), "2027-01-01");
        assert!(none.len() >= 12);
        assert!(none.iter().all(|a| !a.earned));
        assert!(none.iter().all(|a| a.progress == 0.0));
        let ids: std::collections::HashSet<&str> = none.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids.len(), none.len(), "achievement ids are unique");
        for a in &none {
            assert!(!a.title.is_empty() && !a.description.is_empty() && !a.icon.is_empty());
            assert!(a.target >= 1);
            assert!((0.0..=1.0).contains(&a.progress));
        }

        // Day 1 done in trust mode: first_day earned, days_7 in progress.
        let e = entries(json!({ "2027-01-01": { "reps": 1, "sets": [1] } }));
        let first = compute_achievements(&ch(false), &e, "2027-01-01");
        let by_id = |list: &[Achievement], id: &str| list.iter().find(|a| a.id == id).cloned().unwrap();
        let a = by_id(&first, "first_day");
        assert!(a.earned);
        assert_eq!(a.progress, 1.0);
        let w = by_id(&first, "days_7");
        assert!(!w.earned);
        assert_eq!(w.current, 1);
        assert_eq!(w.target, 7);
        assert!((w.progress - 1.0 / 7.0).abs() < 1e-9);
        assert!(by_id(&first, "reps_100").progress > 0.0);

        // 7 days done, one verified proof, one joker, one max test.
        let mut val = serde_json::Map::new();
        for (i, date) in ["2027-01-01", "2027-01-02", "2027-01-03", "2027-01-04", "2027-01-05", "2027-01-06", "2027-01-07"]
            .iter()
            .enumerate()
        {
            let target = (i + 1) as i64;
            let mut entry = json!({ "reps": target, "sets": [target] });
            if i == 0 {
                entry["proof"] = proof_json(6);
                entry["proofRequired"] = json!(true);
            }
            if i == 6 {
                entry["maxTest"] = json!(42);
            }
            val.insert(date.to_string(), entry);
        }
        // Jan 8 is a joker (missed), today is Jan 9 pending.
        let e2: EntryMap = serde_json::from_value(serde_json::Value::Object(val)).unwrap();
        let l2 = compute_ledger(&ch(true), &e2, "2027-01-09");
        assert_eq!(l2.days_done, 7);
        assert_eq!(l2.days_joker, 1);
        assert_eq!(l2.verified_days, 1);
        let list = compute_achievements(&ch(true), &e2, "2027-01-09");
        assert!(by_id(&list, "days_7").earned);
        assert!(by_id(&list, "streak_7").earned);
        assert!(by_id(&list, "joker_first").earned);
        assert!(by_id(&list, "proof_first").earned);
        assert!(by_id(&list, "max_test_first").earned);
        assert!(!by_id(&list, "max_test_50").earned);
        assert_eq!(by_id(&list, "max_test_50").current, 42);
        assert!(!by_id(&list, "days_14").earned);
        assert!(!by_id(&list, "days_30").earned);
        assert!(!by_id(&list, "month_perfect").earned); // January has a joker day
        // Deterministic
        assert_eq!(list, compute_achievements(&ch(true), &e2, "2027-01-09"));
        // JSON shape
        let v = serde_json::to_value(&list).unwrap();
        assert!(v[0]["earned"].is_boolean());
        assert!(v[0]["progress"].is_number());
    }

    #[test]
    fn perfect_month_earned_after_full_clean_month() {
        let mut val = serde_json::Map::new();
        // All 31 days of January done (trust mode), today = Feb 1.
        for day in 1..=31 {
            let date = format!("2027-01-{day:02}");
            val.insert(date, json!({ "reps": day, "sets": [day] }));
        }
        let e: EntryMap = serde_json::from_value(serde_json::Value::Object(val)).unwrap();
        let l = compute_ledger(&ch(false), &e, "2027-02-01");
        assert_eq!(l.days_done, 31);
        let list = compute_achievements(&ch(false), &e, "2027-02-01");
        let pm = list.iter().find(|a| a.id == "month_perfect").unwrap();
        assert!(pm.earned);
        assert_eq!(pm.current, 1);
    }

    #[test]
    fn milestones_sequence() {
        let m0 = next_milestone(0);
        assert_eq!(m0.current, 0);
        assert_eq!(m0.next, Some(7));
        assert_eq!(m0.remaining, 7);
        assert_eq!(m0.label, "Erste Woche");
        assert!(m0.hint.contains("7 Tage"));

        let m = next_milestone(3);
        assert_eq!(m.next, Some(7));
        assert_eq!(m.remaining, 4);
        assert_eq!(m.current, 3);

        assert_eq!(next_milestone(7).next, Some(14));
        assert_eq!(next_milestone(7).remaining, 7);
        assert_eq!(next_milestone(14).next, Some(30));
        assert_eq!(next_milestone(29).remaining, 1);
        assert!(next_milestone(29).hint.contains("1 Tag bis"));
        assert_eq!(next_milestone(30).next, Some(50));
        assert_eq!(next_milestone(99).next, Some(100));
        assert_eq!(next_milestone(100).next, Some(150));
        assert_eq!(next_milestone(300).next, Some(365));
        assert_eq!(next_milestone(364).remaining, 1);

        let done = next_milestone(365);
        assert_eq!(done.next, None);
        assert_eq!(done.remaining, 0);
        assert_eq!(done.current, 365);
        assert!(done.hint.contains("Etappenziele"));
        assert_eq!(next_milestone(500).next, None);
    }

    #[test]
    fn max_test_series_with_deltas() {
        let series = max_test_series(&[]);
        assert!(series.is_empty());
        let tests = vec![
            MaxTest { date: "2027-01-01".into(), day_number: 1, value: 20 },
            MaxTest { date: "2027-04-11".into(), day_number: 101, value: 38 },
            MaxTest { date: "2027-04-12".into(), day_number: 102, value: 35 },
        ];
        let series = max_test_series(&tests);
        assert_eq!(series.len(), 3);
        assert_eq!(series[0].delta, None);
        assert_eq!(series[1].delta, Some(18));
        assert_eq!(series[2].delta, Some(-3));
        assert_eq!(series[2].value, 35);
        let v = serde_json::to_value(&series).unwrap();
        assert_eq!(v[1]["dayNumber"], 101);
        assert_eq!(v[1]["delta"], 18);
        assert!(v[0]["delta"].is_null());
    }

    #[test]
    fn challenge_json_roundtrip() {
        let c = Challenge {
            start_date: "2027-01-01".into(),
            exercise_id: "pushups".into(),
            custom_exercise: None,
            proof_mode: true,
            reminder_enabled: true,
            reminder_time: "19:00".into(),
        };
        let v = serde_json::to_value(&c).unwrap();
        assert_eq!(v["startDate"], "2027-01-01");
        assert_eq!(v["exerciseId"], "pushups");
        assert!(v["customExercise"].is_null());
        assert_eq!(v["proofMode"], true);
        assert_eq!(v["reminderEnabled"], true);
        assert_eq!(v["reminderTime"], "19:00");
        let back: Challenge = serde_json::from_value(v).unwrap();
        assert_eq!(back, c);
        // Defaults when optional fields are missing
        let minimal: Challenge =
            serde_json::from_value(json!({ "startDate": "2027-01-01", "exerciseId": "pushups" })).unwrap();
        assert!(minimal.proof_mode);
        assert!(minimal.reminder_enabled);
        assert_eq!(minimal.reminder_time, "19:00");
        assert!(minimal.custom_exercise.is_none());
    }
}
