use leptos::prelude::*;
use std::collections::HashMap;

use crate::bridge;
use crate::icons;
use crate::state::{AppCtx, Overlay};
use crate::ui::icon;
use crate::util::{self, date_str, day_of_week_mon0, days_in_month, parse_ymd};
use opu_core::{
    add_days, compute_achievements, exercise_for, format_number, max_test_series, season_label, DayStatus, Ledger,
    MaxTestPoint, MONTH_SHORT, YEAR_GOAL,
};

fn status_class(s: DayStatus) -> &'static str {
    match s {
        DayStatus::Done => "done",
        DayStatus::Joker => "joker",
        DayStatus::Open => "open",
        DayStatus::Pending => "pending",
        DayStatus::Future => "future",
    }
}

fn status_label(s: DayStatus) -> &'static str {
    match s {
        DayStatus::Done => "Erledigt",
        DayStatus::Joker => "Joker",
        DayStatus::Open => "Offen",
        DayStatus::Pending => "Heute",
        DayStatus::Future => "Kommt noch",
    }
}

struct HeatMonth {
    key: String,
    label: String,
    cells: Vec<(Option<String>, Option<DayStatus>)>,
}

fn build_months(start: &str, ledger: &Ledger, today: &str) -> Vec<HeatMonth> {
    let Some((sy, sm, _)) = parse_ymd(start) else { return vec![] };
    let end = add_days(start, 364);
    let Some((ey, em, _)) = parse_ymd(&end) else { return vec![] };
    let span_years = sy != ey;
    let mut by_date: HashMap<&str, DayStatus> = HashMap::new();
    for d in &ledger.days {
        by_date.insert(d.date.as_str(), d.status);
    }
    let mut out = Vec::new();
    let (mut y, mut m) = (sy, sm);
    while y < ey || (y == ey && m <= em) {
        let first = date_str(y, m, 1);
        let lead = day_of_week_mon0(&first);
        let dim = days_in_month(y, m);
        let mut cells: Vec<(Option<String>, Option<DayStatus>)> = Vec::new();
        for _ in 0..lead {
            cells.push((None, None));
        }
        for d in 1..=dim {
            let date = date_str(y, m, d);
            let status = by_date.get(date.as_str()).copied();
            cells.push((Some(date), status));
        }
        let label = format!(
            "{}{}",
            MONTH_SHORT[(m - 1) as usize],
            if span_years {
                let yy = format!("{:04}", y);
                format!(" {}", &yy[2..])
            } else {
                String::new()
            }
        );
        out.push(HeatMonth { key: format!("{}-{}", y, m), label, cells });
        m += 1;
        if m > 11 {
            m = 1;
            y += 1;
        }
    }
    out
}

fn max_test_svg(points: &[MaxTestPoint]) -> String {
    let w = 360.0;
    let h = 168.0;
    let left = 28.0;
    let right = 28.0;
    let top = 20.0;
    let bottom = 30.0;
    if points.is_empty() {
        return String::new();
    }
    let max_v = points.iter().map(|p| p.value).max().unwrap_or(1) as f64;
    let min_v = points.iter().map(|p| p.value).min().unwrap_or(0) as f64;
    let lo = (min_v * 0.82).max(0.0);
    let hi = (max_v * 1.08).max(lo + 1.0);
    let n = points.len();
    let xy = |i: usize, v: i64| -> (f64, f64) {
        let x = if n <= 1 {
            left + (w - left - right) / 2.0
        } else {
            left + (w - left - right) * (i as f64) / ((n - 1) as f64)
        };
        let yv = top + (h - top - bottom) * (1.0 - (v as f64 - lo) / (hi - lo));
        (x, yv)
    };
    let coords: Vec<(f64, f64)> = points.iter().enumerate().map(|(i, p)| xy(i, p.value)).collect();
    let mut out = String::new();
    out.push_str(&format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" role="img" aria-label="Max-Test-Verlauf">"#));
    out.push_str(
        r##"<defs><linearGradient id="mtg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#c8f560" stop-opacity="0.32"/><stop offset="1" stop-color="#c8f560" stop-opacity="0"/></linearGradient></defs>"##,
    );
    // Horizontal guide lines
    for k in 0..=2 {
        let y = top + (h - top - bottom) * (k as f64 / 2.0);
        out.push_str(&format!(
            r##"<line x1="{left}" y1="{y:.1}" x2="{:.1}" y2="{y:.1}" stroke="rgba(255,255,255,0.08)" stroke-width="1"/>"##,
            w - right
        ));
    }
    if n >= 2 {
        let line: Vec<String> = coords.iter().map(|(x, y)| format!("{:.1},{:.1}", x, y)).collect();
        let mut area = format!("M {:.1} {:.1} ", coords[0].0, h - bottom);
        for (x, y) in &coords {
            area.push_str(&format!("L {:.1} {:.1} ", x, y));
        }
        area.push_str(&format!("L {:.1} {:.1} Z", coords[n - 1].0, h - bottom));
        out.push_str(&format!(r##"<path d="{area}" fill="url(#mtg)"/>"##));
        out.push_str(&format!(
            r##"<polyline points="{}" fill="none" stroke="#c8f560" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>"##,
            line.join(" ")
        ));
    }
    for (i, (x, y)) in coords.iter().enumerate() {
        let p = &points[i];
        let is_last = i == n - 1;
        out.push_str(&format!(
            r##"<circle cx="{x:.1}" cy="{y:.1}" r="{}" fill="{}" stroke="{}" stroke-width="2.5"/>"##,
            if is_last { 6.0 } else { 4.5 },
            if is_last { "#c8f560" } else { "#0d100c" },
            "#c8f560"
        ));
        // value label above the point
        out.push_str(&format!(
            r##"<text x="{x:.1}" y="{:.1}" text-anchor="middle" font-family="Manrope, system-ui, sans-serif" font-size="13" font-weight="700" fill="#f5f6f2">{}</text>"##,
            y - 11.0,
            p.value
        ));
        // day label below the axis (first, last, and all if few points)
        if n <= 6 || i == 0 || is_last {
            out.push_str(&format!(
                r##"<text x="{x:.1}" y="{:.1}" text-anchor="middle" font-family="Manrope, system-ui, sans-serif" font-size="11" font-weight="600" fill="rgba(245,246,242,0.5)">Tag {}</text>"##,
                h - 10.0,
                p.day_number
            ));
        }
    }
    out.push_str("</svg>");
    out
}

#[component]
pub fn YearScreen() -> impl IntoView {
    let app = expect_context::<AppCtx>();

    let open_wrapped = move |_| app.state.update(|s| s.overlay = Overlay::Wrapped);
    let open_card = move |_| app.state.update(|s| s.overlay = Overlay::Card);

    let content = move || {
        let st = app.state.get();
        let (Some(challenge), Some(ledger), Some(me)) = (st.challenge(), st.ledger(), st.me_summary()) else {
            return view! { <div class="screen"></div> }.into_any();
        };
        let today = st.today.clone();
        let entries = st.entries();
        let exercise = exercise_for(&challenge);
        let percent_year = ((ledger.days_done as f64 / 365.0) * 100.0).round() as i64;
        let months = build_months(&challenge.start_date, &ledger, &today);

        let months_view = months.into_iter().map(|month| {
            let cells = month.cells.into_iter().map(|(date, status)| {
                match date {
                    Some(d) => {
                        let st = status.unwrap_or(DayStatus::Future);
                        let mut class = format!("hm-cell hm-{}", status_class(st));
                        if d == today {
                            class.push_str(" is-today");
                        }
                        let day_num = d.get(8..10).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
                        let title = format!("{}. {} · {}", day_num, month.label, status_label(st));
                        view! { <span class=class title=title></span> }.into_any()
                    }
                    None => view! { <span class="hm-cell hm-none" aria-hidden="true"></span> }.into_any(),
                }
            }).collect_view();
            view! {
                <div class="hm-month">
                    <div class="hm-month-label">{month.label.clone()}</div>
                    <div class="hm-grid" role="img" aria-label=format!("Monat {}", month.label)>{cells}</div>
                </div>
            }
        }).collect_view();

        // Month bars
        let bars = &ledger.month_totals;
        let max_reps = bars.iter().map(|m| m.reps).max().unwrap_or(1).max(1);
        let bars_view = bars.iter().map(|m| {
            let height = ((m.reps as f64 / max_reps as f64) * 100.0).round().max(6.0);
            let is_best = ledger.best_month.as_ref().map(|b| b.key == m.key).unwrap_or(false);
            let class = if is_best { "month-bar-fill is-best" } else { "month-bar-fill" };
            let label = MONTH_SHORT[(m.month - 1).clamp(0, 11) as usize];
            let title = format!("{}: {}", m.label, format_number(m.reps as f64));
            view! {
                <div class="month-bar" title=title>
                    <span class=class style=format!("height: {}%", height)></span>
                    <span class="month-bar-label">{label}</span>
                </div>
            }
        }).collect_view();

        let stats = view! {
            <div class="stat-list">
                <div><span>"Erledigt"</span><strong>{format!("{} Tage", ledger.days_done)}</strong></div>
                <div><span>"Joker genutzt"</span><strong>{ledger.days_joker.to_string()}</strong></div>
                <div><span>"Offene Tage"</span><strong>{ledger.days_open.to_string()}</strong></div>
                <div><span>"Längste Serie"</span><strong>{format!("{} Tage", ledger.longest_streak)}</strong></div>
                <div>
                    <span>"Bester Monat"</span>
                    <strong>{match &ledger.best_month {
                        Some(b) => format!("{} · {}", b.label, format_number(b.reps as f64)),
                        None => "—".to_string(),
                    }}</strong>
                </div>
                {(ledger.open_debt > 0).then(|| view! {
                    <div class="is-warn"><span>"Nachholen offen"</span><strong>{format!("+{} Wiederholungen", format_number(ledger.open_debt as f64))}</strong></div>
                })}
            </div>
        };

        // ---------- new: achievements ----------
        let achievements = compute_achievements(&challenge, &entries, &today);
        let earned_count = achievements.iter().filter(|a| a.earned).count();
        let ach_total = achievements.len();
        let ach_view = achievements.into_iter().map(|a| {
            let icon_name = a.icon.clone();
            let body = icons::icon_body(&icon_name);
            let html = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{}</svg>"#,
                body
            );
            let pct = (a.progress.clamp(0.0, 1.0) * 100.0).round();
            let class = if a.earned { "ach-item is-earned" } else { "ach-item" };
            view! {
                <div class=class title=a.description.clone() data-testid=format!("achievement-{}", a.id)>
                    <span class="ach-icon" inner_html=html></span>
                    <div class="ach-copy">
                        <div class="ach-title">{a.title.clone()}</div>
                        <div class="ach-desc">{a.description.clone()}</div>
                        {if a.earned {
                            view! { <span class="ach-state">{icon("check", 12, 2.5)} " Erreicht"</span> }.into_any()
                        } else {
                            view! {
                                <div class="ach-progress">
                                    <div class="progress" aria-hidden="true">
                                        <span class="progress-fill" style=format!("width: {}%", pct)></span>
                                    </div>
                                    <span class="ach-count">{format!("{} / {}", a.current, a.target)}</span>
                                </div>
                            }.into_any()
                        }}
                    </div>
                </div>
            }
        }).collect_view();

        // ---------- new: max-test history ----------
        let series = max_test_series(&ledger.max_tests);
        let first = series.first().cloned();
        let last = series.last().cloned();
        let delta_text = match (&first, &last) {
            (Some(f), Some(l)) if series.len() >= 2 => {
                let d = l.value - f.value;
                format!("{} am Stück seit Tag {}", if d > 0 { format!("+{}", d) } else { d.to_string() }, f.day_number)
            }
            _ => "Wie viel stärker bist du geworden?".to_string(),
        };
        let chart_html = max_test_svg(&series);
        let chart_class = if series.len() >= 2 { "mt-svg" } else { "mt-svg is-single" };
        let series_chips = series.iter().map(|p| {
            let delta = p.delta.map(|d| {
                let cls = if d >= 0 { "mt-chip-delta is-up" } else { "mt-chip-delta" };
                view! { <em class=cls>{format!("{}{}", if d > 0 { "+" } else { "" }, d)}</em> }
            });
            view! {
                <span class="mt-chip">
                    <b>{format!("Tag {} · {}", p.day_number, util::fmt_int(p.value))}</b>
                    {delta}
                </span>
            }
        }).collect_view();
        let chart_view = if series.is_empty() {
            view! {
                <p class="sheet-lede">"Noch kein Max-Test eingetragen. Trag im Profil ein, wie viele am Stück du schaffst. Dann zeigt dir die Kurve, wie viel stärker du geworden bist."</p>
            }.into_any()
        } else {
            view! {
                <div class=chart_class inner_html=chart_html></div>
                <div class="mt-chips">{series_chips}</div>
            }.into_any()
        };

        view! {
            <div class="screen">
                <header class="screen-head">
                    <div>
                        <h1 class="screen-title">"Dein Jahr"</h1>
                        <p class="screen-sub">{format!("{} · {}", season_label(&challenge.start_date), exercise.name)}</p>
                    </div>
                </header>

                <section class="glass year-summary">
                    <p class="eyebrow">"Gesamt"</p>
                    <div class="total-line">
                        <span class="total-num" data-testid="year-total">{format_number(ledger.total_done_all as f64)}</span>
                        <span class="total-unit">{exercise.name.clone()}</span>
                    </div>
                    <p class="muted">
                        {format!("{} von 365 Tagen erledigt{}", ledger.days_done, if ledger.ended { " · Jahr abgeschlossen" } else { "" })}
                    </p>
                    {((ledger.total_done_all - ledger.total_reps) > 0).then(|| view! {
                        <p class="muted" data-testid="year-extra">{format!("{} davon zusätzlich über das Tagesziel hinaus", format_number((ledger.total_done_all - ledger.total_reps) as f64))}</p>
                    })}
                    <div class="progress" aria-hidden="true">
                        <span class="progress-fill" style=format!("width: {}%", percent_year.max(if ledger.total_done_all > 0 { 2 } else { 0 }))></span>
                    </div>
                    <div class="summary-stats">
                        <div><span class="summary-num">{ledger.days_done.to_string()}</span><span class="summary-label">"Tage erledigt"</span></div>
                        <div><span class="summary-num">{ledger.current_streak.to_string()}</span><span class="summary-label">"Serie aktuell"</span></div>
                        <div><span class="summary-num">{ledger.longest_streak.to_string()}</span><span class="summary-label">"Längste Serie"</span></div>
                    </div>
                </section>

                <section class="glass heatmap-card">
                    <div class="card-head">
                        <h2 class="card-title">"Jahreskarte"</h2>
                        <span class="card-caption">{format!("{} / 365", ledger.days_done)}</span>
                    </div>
                    <div class="heatmap-months">{months_view}</div>
                    <div class="hm-legend" aria-hidden="true">
                        <span><i class="hm-dot hm-done"></i> " Erledigt"</span>
                        <span><i class="hm-dot hm-joker"></i> " Joker"</span>
                        <span><i class="hm-dot hm-open"></i> " Offen"</span>
                        <span><i class="hm-dot hm-future"></i> " Kommt"</span>
                    </div>
                </section>

                <section class="glass mt-chart-card" data-testid="max-test-chart">
                    <div class="card-head">
                        <h2 class="card-title">"Max-Test-Verlauf"</h2>
                        <span class="card-caption">{delta_text}</span>
                    </div>
                    {chart_view}
                </section>

                <section class="glass achievements-card" data-testid="achievements">
                    <div class="card-head">
                        <h2 class="card-title">"Abzeichen"</h2>
                        <span class="card-caption">{format!("{} / {} erreicht", earned_count, ach_total)}</span>
                    </div>
                    <div class="ach-grid">{ach_view}</div>
                </section>

                <section class="glass stat-card">
                    {stats}
                    {(!bars.is_empty()).then(|| view! {
                        <div class="month-bars" aria-label="Wiederholungen pro Monat">{bars_view}</div>
                    })}
                </section>

                <div class="year-actions">
                    <button type="button" class="btn btn-primary btn-block" on:click=open_wrapped data-testid="open-wrapped">
                        {icon("sparkle", 18, 1.75)} " Jahres-Rückblick"
                    </button>
                    <button type="button" class="btn btn-glass btn-block" on:click=open_card data-testid="open-card">
                        {icon("qr-code", 18, 1.75)} " Beweis-Karte"
                    </button>
                </div>

                <p class="fineprint">
                    {icon("trophy", 13, 1.75)}
                    {format!(" {} von {} Wiederholungen im Jahresziel", format_number(ledger.total_done_all as f64), format_number(YEAR_GOAL as f64))}
                    {(ledger.current_streak > 0).then(|| view! {
                        {format!(" · {} Tage Serie ", ledger.current_streak)}
                        {icon("flame", 13, 1.75)}
                    })}
                    {icon("arrow-up-right", 13, 1.75)}
                </p>
            </div>
        }.into_any()
    };

    view! { <div class="year-root">{content}</div> }
}

pub fn _keep() {
    let _ = bridge::now_ms();
}
