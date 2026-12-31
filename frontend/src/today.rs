use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;
use wasm_bindgen::closure::Closure;

use crate::bridge;
use crate::max_test::MaxTestSheet;
use crate::proof_sheet::ProofSheet;
use crate::state::{AppCtx, Overlay};
use crate::ui::{icon, ring, spinner, Tone};
use crate::util;
use opu_core::{
    build_friend_summary, diff_days, exercise_for, format_number, next_milestone, suggested_sets, DayStatus, MILESTONES,
};

const TEST_DAYS: [i64; 4] = [1, 100, 200, 365];
const REST_MS: f64 = 60_000.0;

#[component]
pub fn TodayScreen() -> impl IntoView {
    let app = expect_context::<AppCtx>();
    let proof_open = RwSignal::new(false);
    let max_test_open = RwSignal::new(false);

    let rest_end = RwSignal::new(None::<f64>);
    let rest_total = RwSignal::new(REST_MS);
    let now = RwSignal::new(bridge::now_ms());
    let ticker_id = RwSignal::new(None::<i32>);
    
    let stop_rest = move || {
        if let Some(id) = ticker_id.get_untracked() {
            bridge::clear_timer(id);
            ticker_id.set(None);
        }
        rest_end.set(None);
    };

    let start_rest = move || {
        if let Some(id) = ticker_id.get_untracked() {
            bridge::clear_timer(id);
            ticker_id.set(None);
        }
        let start = bridge::now_ms();
        rest_total.set(REST_MS);
        now.set(start);
        rest_end.set(Some(start + REST_MS));
        let cb = Closure::<dyn FnMut()>::new(move || {
            let t = bridge::now_ms();
            now.set(t);
            if let Some(end) = rest_end.get_untracked() {
                if t >= end {
                    if let Some(id) = ticker_id.get_untracked() {
                        bridge::clear_timer(id);
                        ticker_id.set(None);
                    }
                    rest_end.set(None);
                }
            }
        });
        let id = bridge::set_ticker(&cb, 250);
        ticker_id.set(Some(id));
        cb.forget();
    };

    let after_add = move |remaining_after: i64| {
        spawn_local(async move {
            if remaining_after > 0 {
                return;
            }
            let st = app.state.get_untracked();
            let proof_required = st.challenge().map(|c| c.proof_mode).unwrap_or(false);
            let has_proof = st.entries().get(&st.today).map(|e| e.proof.as_ref().map(|p| p.ai_verified).unwrap_or(false)).unwrap_or(false);
            if proof_required && !has_proof {
                proof_open.set(true);
            } else {
                app.toast("Tag geschafft", Tone::Success);
            }
        });
    };

    let handle_set = move |_| {
        let st = app.state.get_untracked();
        let Some(ledger) = st.ledger() else { return };
        let Some(day) = ledger.today else { return };
        let done = day.status == DayStatus::Done;
        let remaining = (day.target - day.done).max(0);
        let plan = suggested_sets(remaining);
        let amount = if remaining > 0 { *plan.first().unwrap_or(&remaining) } else if done { 5 } else { 0 };
        if amount <= 0 {
            return;
        }
        let remaining_after = (remaining - amount).max(0);
        stop_rest();
        spawn_local(async move {
            match app.add_reps_inner(amount).await {
                Ok(()) => {
                    if remaining_after > 0 {
                        start_rest();
                    } else {
                        after_add(remaining_after);
                    }
                }
                Err(e) => app.toast(&e.message, Tone::Error),
            }
        });
    };

    let handle_quick = move |amount: i64| {
        let st = app.state.get_untracked();
        let Some(ledger) = st.ledger() else { return };
        let Some(day) = ledger.today else { return };
        let remaining = (day.target - day.done).max(0);
        if day.status == DayStatus::Done && !ledger.ended {
            // Tag ist fertig: weitere Wiederholungen sind Zusatz und werden gezählt.
        } else if remaining <= 0 {
            return;
        }
        let add = amount;
        let remaining_after = if day.done + add >= day.target { 0 } else { remaining - add };
        spawn_local(async move {
            match app.add_reps_inner(add).await {
                Ok(()) => {
                    stop_rest();
                    after_add(remaining_after);
                }
                Err(e) => app.toast(&e.message, Tone::Error),
            }
        });
    };

    let handle_all = move |_| {
        let st = app.state.get_untracked();
        let Some(ledger) = st.ledger() else { return };
        let Some(day) = ledger.today else { return };
        let remaining = (day.target - day.done).max(0);
        if remaining <= 0 {
            return;
        }
        stop_rest();
        spawn_local(async move {
            match app.add_reps_inner(remaining).await {
                Ok(()) => after_add(0),
                Err(e) => app.toast(&e.message, Tone::Error),
            }
        });
    };

    let handle_undo = move |_| {
        spawn_local(async move {
            if let Err(e) = app.undo_last_inner().await {
                app.toast(&e.message, Tone::Error);
            }
        });
    };

    let rest_plus = move |_| {
        if let Some(end) = rest_end.get_untracked() {
            let start = bridge::now_ms();
            rest_end.set(Some(end.max(start) + 30_000.0));
            rest_total.update(|t| *t += 30_000.0);
        }
    };
    let rest_skip = move |_| stop_rest();

    let open_proof = move |_| proof_open.set(true);
    let open_max = move |_| max_test_open.set(true);
    let open_wrapped = move |_| app.state.update(|s| s.overlay = Overlay::Wrapped);
    let open_card = move |_| app.state.update(|s| s.overlay = Overlay::Card);

    let content = move || {
        let st = app.state.get();
        let (Some(challenge), Some(ledger)) = (st.challenge(), st.ledger()) else {
            return view! { <div class="screen"></div> }.into_any();
        };
        let today = st.today.clone();
        let entries = st.entries();
        let exercise = exercise_for(&challenge);
        let nudges = st.friends.as_ref().map(|f| f.nudges.clone()).unwrap_or_default();
        let date_label = bridge::format_date(&today, "weekday");

        let nudge_banner = (!nudges.is_empty()).then(|| {
            let first_name = nudges[0].display_name.clone();
            let extra = if nudges.len() > 1 { format!(" · +{}", nudges.len() - 1) } else { String::new() };
            let ids: Vec<i64> = nudges.iter().map(|n| n.id).collect();
            view! {
                <div class="nudge-banner glass" role="status">
                    <span class="nudge-icon" aria-hidden="true">{icon("hand", 18, 1.75)}</span>
                    <div class="nudge-copy">
                        <strong>{first_name}</strong>
                        {format!(" hat dich angestupst{}", extra)}
                    </div>
                    <button type="button" class="btn-quiet btn-small" on:click=move |_| { let app = app; let ids = ids.clone(); spawn_local(async move { app.mark_nudges_seen(Some(ids)).await; }); }>
                        "Gesehen"
                    </button>
                </div>
            }
        });

        // ---------- before the start date ----------
        if !ledger.started {
            let days_left = diff_days(&today, &challenge.start_date);
            let caption = if days_left == 1 { "Start in 1 Tag".to_string() } else { format!("Start in {} Tagen", days_left) };
            let center = view! {
                <span class="hero-caption">"Tag 1 von 365"</span>
                <span class="hero-number is-2">"1"</span>
                <span class="hero-unit">{exercise.name.clone()}</span>
            }.into_any();
            let proof_label = if challenge.proof_mode { "Video mit KI" } else { "Vertrauensmodus" };
            let reminder_label = if challenge.reminder_enabled { format!("{} Uhr", challenge.reminder_time) } else { "Aus".to_string() };
            return view! {
                <div class="screen">
                    <header class="screen-head">
                        <div>
                            <h1 class="screen-title">"Heute"</h1>
                            <p class="screen-sub">{date_label}</p>
                        </div>
                    </header>
                    {nudge_banner}
                    <section class="glass prestart">
                        <p class="eyebrow">{caption}</p>
                        <div class="prestart-ring">
                            {ring(212, 12, 0.0, Some("var(--accent-dim)"), "Tag 1 wartet", center)}
                        </div>
                        <h2 class="prestart-title">{format!("Los geht’s am {}", bridge::format_date(&challenge.start_date, "long"))}</h2>
                        <p class="muted prestart-copy">
                            {format!("Tag 1 wartet: 1 {}. Danach jeden Tag eine Wiederholung mehr, bis Tag 365.", exercise.name)}
                        </p>
                        <div class="prestart-meta">
                            <div>
                                <span class="meta-label">"Beweis"</span>
                                <span class="meta-value">{proof_label}</span>
                            </div>
                            <div>
                                <span class="meta-label">"Erinnerung"</span>
                                <span class="meta-value">{reminder_label}</span>
                            </div>
                        </div>
                    </section>
                </div>
            }.into_any();
        }

        // ---------- challenge finished ----------
        let Some(day) = ledger.today.clone() else {
            let center = view! {
                <span class="hero-caption">"365 Tage"</span>
                <span class="hero-number is-2">"365"</span>
                <span class="hero-unit">{exercise.name.clone()}</span>
            }.into_any();
            return view! {
                <div class="screen">
                    <header class="screen-head">
                        <div>
                            <h1 class="screen-title">"Heute"</h1>
                            <p class="screen-sub">{date_label}</p>
                        </div>
                    </header>
                    {nudge_banner}
                    <section class="glass ended-card">
                        {ring(220, 14, 1.0, None, "365 Tage geschafft", center)}
                        <h2 class="prestart-title">"Jahr vollbracht"</h2>
                        <p class="muted prestart-copy">
                            {format!("{} {} in 365 Tagen. Sieh dir an, was du geschafft hast.", format_number(ledger.total_done_all as f64), exercise.name)}
                        </p>
                        <div class="btn-row">
                            <button type="button" class="btn btn-primary" on:click=open_wrapped>"Jahres-Rückblick"</button>
                            <button type="button" class="btn btn-glass" on:click=open_card>"Beweis-Karte"</button>
                        </div>
                    </section>
                </div>
            }.into_any();
        };

        // ---------- normal day ----------
        let done = day.status == DayStatus::Done;
        let remaining = (day.target - day.done).max(0);
        let plan = if remaining > 0 { suggested_sets(remaining) } else { vec![] };
        let next_set = plan.first().copied().unwrap_or(remaining);
        let progress_value = if day.target > 0 { day.done as f64 / day.target as f64 } else { 0.0 };
        let day_entry = entries.get(&today).cloned();
        let logged_reps = day_entry.as_ref().map(|e| e.reps).unwrap_or(0);
        let extra_proof = day_entry.as_ref().and_then(|e| e.extra_proof.clone());
        let extra_proof_ok = extra_proof.as_ref().map(|p| p.ai_reps >= logged_reps).unwrap_or(false);
        let proof = day_entry.as_ref().and_then(|e| e.proof.clone());
        let proof_required = challenge.proof_mode;
        let proof_missing = proof_required && !day.proof_ok;
        let reps_complete = remaining == 0;
        let is_test_day = TEST_DAYS.contains(&day.day_number);
        let today_max_test = day_entry.as_ref().and_then(|e| e.max_test);

        let hero_class = if day.target >= 100 { "hero-number is-3" } else if day.target >= 10 { "hero-number is-2" } else { "hero-number" };
        let hero_center = view! {
            <span class="hero-caption">{format!("Tag {}", day.day_number)}</span>
            <span class=hero_class>{day.target.to_string()}</span>
            <span class="hero-unit">{format!("{} heute", exercise.name)}</span>
            {done.then(|| view! { <span class="hero-done">{icon("check", 14, 2.25)} " Erledigt"</span> })}
        }.into_any();

        let pill_class = if ledger.joker_available_this_month { "pill pill-joker" } else { "pill pill-muted" };
        let pill_text = if ledger.joker_available_this_month { "Joker frei" } else { "Joker genutzt" };

        // Milestone strip (new in 2.0)
        let ms = next_milestone(ledger.days_done);
        let ms_next = ms.next;
        let ms_pct = ms_next.map(|n| if n > 0 { (ledger.days_done as f64 / n as f64 * 100.0).clamp(0.0, 100.0) } else { 100.0 }).unwrap_or(100.0);
        let ms_steps = MILESTONES.iter().map(|&m| {
            let class = if ledger.days_done >= m { "ms-step is-done" } else if Some(m) == ms_next { "ms-step is-next" } else { "ms-step" };
            view! { <span class=class title=format!("Tag {}", m)><i></i><b>{m.to_string()}</b></span> }
        }).collect_view();
        let milestone_card = view! {
            <section class="glass milestone-card" data-testid="milestone">
                <div class="milestone-top">
                    <span class="milestone-icon" aria-hidden="true">{icon("flag", 18, 1.75)}</span>
                    <div class="milestone-copy">
                        <div class="milestone-title">
                            {match ms_next {
                                Some(n) => format!("Nächstes Etappenziel: {} (Tag {})", ms.label, n),
                                None => ms.label.clone(),
                            }}
                        </div>
                        <p class="milestone-desc">{ms.hint.clone()}</p>
                    </div>
                    {ms_next.map(|n| view! { <span class="milestone-badge">{format!("{} / {}", ms.current, n)}</span> })}
                </div>
                <div class="progress" aria-hidden="true">
                    <span class="progress-fill" style=format!("width: {}%", ms_pct.max(if ms.next.is_some() { 2.0 } else { 100.0 }))></span>
                </div>
                <div class="ms-steps" aria-hidden="true">{ms_steps}</div>
            </section>
        };

        let rest_view = {
            let end = rest_end.get();
            end.map(|end_at| {
                let total = rest_total.get().max(1.0);
                let left = (end_at - now.get()).max(0.0);
                let rest_progress = 1.0 - left / total;
                view! {
                    <div class="glass rest-card" role="timer" aria-live="off">
                        <div class="rest-top">
                            <span class="rest-label">{icon("clock", 15, 1.75)} " Pause"</span>
                            <span class="rest-time" data-testid="rest-time">{util::minutes_secs(left)}</span>
                        </div>
                        <div class="progress" aria-hidden="true">
                            <span class="progress-fill" style=format!("width: {}%", (rest_progress * 100.0).round())></span>
                        </div>
                        <div class="rest-actions">
                            <button type="button" class="btn-quiet btn-small" on:click=rest_plus>"+30 s"</button>
                            <button type="button" class="btn-quiet btn-small" on:click=rest_skip>"Weiter"</button>
                        </div>
                    </div>
                }
            })
        };

        let actions = if !done {
            if reps_complete && proof_missing {
                view! {
                    <section class="today-actions" aria-label="Wiederholungen eintragen">
                        <div class="glass finish-card">
                            <div class="finish-copy">
                                <div class="finish-title">"Wiederholungen voll"</div>
                                <p class="finish-desc">"Jetzt noch der kurze Videobeweis. Die KI prüft ihn auf deinem Gerät."</p>
                            </div>
                            <button type="button" class="btn btn-primary btn-block" on:click=open_proof data-testid="open-proof">
                                {icon("video", 18, 1.75)} " Video-Beweis aufnehmen"
                            </button>
                        </div>
                    </section>
                }.into_any()
            } else {
                let plan_chips = plan.iter().enumerate().map(|(i, size)| {
                    let class = if i == 0 { "set-chip is-next" } else { "set-chip" };
                    view! { <span class=class>{size.to_string()}</span> }
                }).collect_view();
                let plan_count = plan.len();
                // Zusätzliche Wiederholungen sind immer möglich (bis zum Tagesmaximum).
                view! {
                    <section class="today-actions" aria-label="Wiederholungen eintragen">
                        {(plan_count > 0).then(|| view! {
                            <div class="set-plan">
                                <div class="set-plan-head">
                                    <span class="set-plan-label">"Satzvorschlag"</span>
                                    <span class="set-plan-meta">{format!("noch {} {}", plan_count, if plan_count == 1 { "Satz" } else { "Sätze" })}</span>
                                </div>
                                <div class="set-chips" data-testid="set-plan">{plan_chips}</div>
                            </div>
                        })}
                        <div class="quick-row" role="group" aria-label="Schnell eintragen">
                            <button type="button" class="btn btn-glass quick-btn" on:click=move |_| handle_quick(1) data-testid="quick-1">"+1"</button>
                            <button type="button" class="btn btn-glass quick-btn" on:click=move |_| handle_quick(5) data-testid="quick-5">"+5"</button>
                            <button type="button" class="btn btn-glass quick-btn" on:click=move |_| handle_quick(10) data-testid="quick-10">"+10"</button>
                        </div>
                        <button type="button" class="btn btn-primary btn-block btn-set" on:click=handle_set data-testid="log-set">
                            {format!("Satz erledigt · {}", next_set)}
                        </button>
                        {(logged_reps > 0).then(|| view! {
                            <p class="field-hint" data-testid="logged-reps">{format!("Heute eingetragen: {} {}", format_number(logged_reps as f64), exercise.name)}</p>
                        })}
                        {rest_view}
                        <div class="quiet-row">
                            <button type="button" class="btn-quiet btn-small" on:click=handle_all data-testid="finish-all">"Alles geschafft"</button>
                            {(day.done > 0).then(|| view! {
                                <button type="button" class="btn-quiet btn-small" on:click=handle_undo data-testid="undo">
                                    {icon("undo-2", 14, 1.75)} " Rückgängig"
                                </button>
                            })}
                        </div>
                    </section>
                }.into_any()
            }
        } else if !ledger.ended {
            view! {
                <section class="today-actions" aria-label="Zusätzliche Wiederholungen eintragen">
                    <div class="quiet-row">
                        <button type="button" class="btn-quiet btn-small" on:click=handle_undo data-testid="undo">
                            {icon("undo-2", 14, 1.75)} " Rückgängig"
                        </button>
                    </div>
                    <div class="quick-row" role="group" aria-label="Zusätzlich eintragen">
                        <button type="button" class="btn btn-glass quick-btn" on:click=move |_| handle_quick(1) data-testid="extra-1">"+1"</button>
                        <button type="button" class="btn btn-glass quick-btn" on:click=move |_| handle_quick(5) data-testid="extra-5">"+5"</button>
                        <button type="button" class="btn btn-glass quick-btn" on:click=move |_| handle_quick(10) data-testid="extra-10">"+10"</button>
                    </div>
                </section>
            }.into_any()
        } else {
            view! { <span></span> }.into_any()
        };

        let done_note = done.then(|| {
            let streak = ledger.current_streak;
            view! {
                <div class="glass done-note">
                    <span class="done-check" aria-hidden="true">{icon("check", 18, 2.25)}</span>
                    <div>
                        <div class="done-title">{format!("Tag {} abgeschlossen", day.day_number)}</div>
                        <p class="done-desc">{format!("Bis morgen. Deine Serie liegt bei {} {}.", streak, if streak == 1 { "Tag" } else { "Tagen" })}</p>
                    </div>
                </div>
            }
        });

        let proof_icon = if proof_required {
            if proof.is_some() { icon("shield-check", 20, 1.75) } else { icon("video", 20, 1.75) }
        } else {
            icon("shield-off", 20, 1.75)
        };
        let proof_icon_class = if proof_required && proof.is_some() { "proof-card-icon is-ok" } else { "proof-card-icon" };
        let proof_title = if proof_required {
            if proof.is_some() { "KI-geprüft" } else { "Videobeweis offen" }
        } else {
            "Vertrauensmodus"
        };
        let proof_desc = match (&proof, proof_required) {
            (Some(p), true) => format!(
                "{} {} erkannt · {} s Clip{}",
                p.ai_reps,
                if p.ai_reps == 1 { "Wiederholung" } else { "Wiederholungen" },
                (p.duration_ms as f64 / 1000.0).round() as i64,
                if extra_proof_ok { format!(" · Zusatz mit {} erkannt", extra_proof.as_ref().map(|x| x.ai_reps).unwrap_or(0)) } else { String::new() }
            ),
            (None, true) => "Beim Abschluss nimmst du 4–15 s auf. Die KI zählt auf deinem Gerät.".to_string(),
            _ => "Kein Video nötig. Du kannst den Videobeweis im Profil anschalten.".to_string(),
        };

        let show_video_btn = proof_required && proof.is_none() && !done && !(reps_complete && proof_missing);
        let test_card = is_test_day.then(|| {
            let title = match today_max_test {
                Some(v) => format!("Max-Test: {} am Stück", v),
                None => "Max-Test heute".to_string(),
            };
            let desc = match today_max_test {
                Some(_) => "Stark. Der Wert erscheint in deinem Jahres-Rückblick.".to_string(),
                None => format!("Wie viele {} schaffst du gerade am Stück?", exercise.name),
            };
            view! {
                <div class="glass proof-card">
                    <div class="proof-copy">
                        <div class="proof-title">{title}</div>
                        <p class="proof-desc">{desc}</p>
                    </div>
                    {today_max_test.is_none().then(|| view! {
                        <button type="button" class="btn btn-glass btn-small" on:click=open_max data-testid="max-test-open">"Eintragen"</button>
                    })}
                </div>
            }
        });

        let extra_card = {
            let reps_now = day_entry.as_ref().map(|e| e.reps).unwrap_or(0);
            let over = (reps_now - day.target).max(0);
            if over > 0 {
                let text = if challenge.proof_mode {
                    if extra_proof_ok {
                        format!("{} zusätzliche {} · KI-geprüft ({} erkannt). Zählt zur Jahressumme.", over, if over == 1 { "Wiederholung" } else { "Wiederholungen" }, extra_proof.as_ref().map(|p| p.ai_reps).unwrap_or(0))
                    } else if proof.is_some() {
                        format!("{} zusätzliche {} eingetragen. Für mehr als das Tagesziel brauchst du ein kurzes Zusatz-Video.", over, if over == 1 { "Wiederholung" } else { "Wiederholungen" })
                    } else {
                        format!("{} zusätzliche {} eingetragen. Zählt zur Jahressumme, sobald der KI-Beweis da ist.", over, if over == 1 { "Wiederholung" } else { "Wiederholungen" })
                    }
                } else {
                    format!("{} zusätzliche {} eingetragen. Zählt zur Jahressumme.", over, if over == 1 { "Wiederholung" } else { "Wiederholungen" })
                };
                let need_btn = challenge.proof_mode && !extra_proof_ok && proof.is_some() && !ledger.ended;
                view! {
                    <div class="glass proof-card" data-testid="extra-card">
                        <span class="proof-card-icon is-ok" aria-hidden="true">{icon("dumbbell", 20, 1.75)}</span>
                        <div class="proof-copy">
                            <div class="proof-title">"Heute mehr geschafft"</div>
                            <p class="proof-desc">{text}</p>
                        </div>
                        {(need_btn && !ledger.ended).then(|| view! {
                            <button type="button" class="btn btn-glass btn-small" on:click=open_proof data-testid="extra-video">"Zusatz-Video"</button>
                        })}
                    </div>
                }.into_any()
            } else if done && !ledger.ended {
                view! {
                    <div class="glass proof-card" data-testid="extra-hint">
                        <span class="proof-card-icon is-ok" aria-hidden="true">{icon("plus", 20, 1.75)}</span>
                        <div class="proof-copy">
                            <div class="proof-title">"Mehr gemacht?"</div>
                            <p class="proof-desc">"Du kannst auch mehr als das Tagesziel eintragen. Die zusätzlichen Wiederholungen zählen am Ende des Jahres mit."</p>
                        </div>
                    </div>
                }.into_any()
            } else {
                view! { <span></span> }.into_any()
            }
        };

        let debt_chip = (day.debt_in > 0 && !done).then(|| {
            view! { <span class="debt-chip">{format!("{} offen aus verpassten Tagen", format_number(day.debt_in as f64))}</span> }
        });

        view! {
            <div class="screen">
                <header class="screen-head">
                    <div>
                        <h1 class="screen-title">"Heute"</h1>
                        <p class="screen-sub">{format!("{} · Tag {} von 365", date_label, day.day_number)}</p>
                    </div>
                    <span class=pill_class title="Ein Joker pro Monat hält deine Serie, wenn du einen Tag auslässt. Offene Wiederholungen bleiben trotzdem.">
                        <span class="pill-dot" aria-hidden="true"></span>{pill_text}
                    </span>
                </header>

                {nudge_banner}

                <section class="today-hero">
                    <div class="hero-glow" aria-hidden="true"></div>
                    {ring(268, 14, progress_value, None, &format!("{} von {} {} erledigt", day.done, day.target, exercise.name), hero_center)}
                    <div class="hero-sub">
                        <span>{format!("{} von {} erledigt", format_number(day.done as f64), format_number(day.target as f64))}</span>
                        {debt_chip}
                    </div>
                </section>

                {actions}
                {done_note}
                {milestone_card}

                <div class="glass proof-card">
                    <span class=proof_icon_class aria-hidden="true">{proof_icon}</span>
                    <div class="proof-copy">
                        <div class="proof-title">{proof_title}</div>
                        <p class="proof-desc">{proof_desc}</p>
                    </div>
                    {show_video_btn.then(|| view! {
                        <button type="button" class="btn btn-glass btn-small" on:click=open_proof>"Video"</button>
                    })}
                </div>

                {extra_card}

                {test_card}
            </div>
        }.into_any()
    };

    view! {
        <div class="today-root">
            {content}
            {move || proof_open.get().then(|| view! { <ProofSheet on_close=Callback::new(move |_| proof_open.set(false)) /> })}
            {move || max_test_open.get().then(|| view! { <MaxTestSheet on_close=Callback::new(move |_| max_test_open.set(false)) /> })}
        </div>
    }
}

pub fn _unused_imports() {
    let _ = build_friend_summary;
    let _ = spinner(None);
}
