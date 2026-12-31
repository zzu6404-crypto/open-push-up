// Date helpers (pure Rust, no JS Date needed) and small formatting utilities.
use crate::bridge;

pub const DEV_TOOLS: bool = !cfg!(target_os = "android")
    && (cfg!(debug_assertions) || option_env!("OPU_DEV_TOOLS").is_some());

const DEV_DATE_KEY: &str = "opu_dev_date";

pub fn parse_ymd(s: &str) -> Option<(i32, u32, u32)> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let y: i32 = s[0..4].parse().ok()?;
    let m: u32 = s[5..7].parse().ok()?;
    let d: u32 = s[8..10].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some((y, m, d))
}

/// Days since 1970-01-01 (Howard Hinnant's civil calendar algorithm).
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = ((m as i64) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn day_of_week_mon0(date: &str) -> u32 {
    // 1970-01-01 was a Thursday (index 3 with Monday = 0).
    let days = days_from_civil_str(date);
    (((days + 3) % 7 + 7) % 7) as u32
}

pub fn days_from_civil_str(date: &str) -> i64 {
    match parse_ymd(date) {
        Some((y, m, d)) => days_from_civil(y, m, d),
        None => 0,
    }
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

pub fn date_str(y: i32, m: u32, d: u32) -> String {
    format!("{:04}-{:02}-{:02}", y, m, d)
}

fn is_valid_date(s: &str) -> bool {
    if let Some((y, m, d)) = parse_ymd(s) {
        d >= 1 && d <= days_in_month(y, m)
    } else {
        false
    }
}

pub fn init_dev_date() {
    if !DEV_TOOLS {
        return;
    }
    let search = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .unwrap_or_default();
    // ?devDate=YYYY-MM-DD
    if let Some(pos) = search.find("devDate=") {
        let rest = &search[pos + 8..];
        let val: String = rest.chars().take_while(|c| *c != '&').collect();
        let decoded = val.replace("%2D", "-").replace("%2d", "-");
        if is_valid_date(&decoded) {
            bridge::ls_set(DEV_DATE_KEY, &decoded);
        }
    }
}

pub fn dev_date() -> Option<String> {
    if !DEV_TOOLS {
        return None;
    }
    bridge::ls_get(DEV_DATE_KEY).filter(|v| is_valid_date(v))
}

pub fn set_dev_date(date: Option<&str>) {
    if !DEV_TOOLS {
        return;
    }
    match date {
        Some(d) => bridge::ls_set(DEV_DATE_KEY, d),
        None => bridge::ls_remove(DEV_DATE_KEY),
    }
}

pub fn get_today() -> String {
    if let Some(d) = dev_date() {
        return d;
    }
    bridge::today_local()
}

/// German number formatting: 12345 -> "12.345".
pub fn fmt_num(n: f64) -> String {
    opu_core::format_number(n)
}

pub fn fmt_int(n: i64) -> String {
    opu_core::format_number(n as f64)
}

/// Escapes text for SVG/XML.
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn minutes_secs(ms: f64) -> String {
    let total = ((ms.max(0.0)) / 1000.0).ceil() as i64;
    format!("{}:{:02}", total / 60, total % 60)
}

/// Text width estimate (Manrope, weight 600, in px) used to fit long names in the SVG card.
pub fn estimate_text_width(text: &str, size: f64) -> f64 {
    let mut w = 0.0;
    for c in text.chars() {
        let f = if c.is_whitespace() {
            0.28
        } else if c.is_uppercase() {
            0.70
        } else if c.is_ascii_digit() {
            0.60
        } else if "iljtfI.,:;'!|".contains(c) {
            0.30
        } else if "mwMW@".contains(c) {
            0.88
        } else if c as u32 > 127 {
            // Umlauts and other Latin extras
            0.60
        } else {
            0.56
        };
        w += f * size;
    }
    w
}
