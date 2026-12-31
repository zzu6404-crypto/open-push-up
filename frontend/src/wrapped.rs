use leptos::prelude::*;

use crate::bridge;
use crate::state::{AppCtx, Overlay};
use crate::ui::{avatar_static, icon, Wordmark};
use crate::util;
use opu_core::{exercise_for, format_number, season_label, MONTH_SHORT};

const SLIDE_COUNT: usize = 6;

#[component]
pub fn WrappedOverlay(on_close: Callback<()>) -> impl IntoView {
    let app = expect_context::<AppCtx>();
    let index = RwSignal::new(0usize);

    bridge::set_body_overflow("hidden");
    on_cleanup(move || bridge::set_body_overflow(""));

    let prev_click = move |_| index.update(|i| *i = i.saturating_sub(1));
    let next_click = move |_| index.update(|i| *i = (*i + 1).min(SLIDE_COUNT - 1));
    let close_click = move |_| on_close.run(());
    let close_quiet = move |_| on_close.run(());
    let open_card = move |_| app.state.update(|s| s.overlay = Overlay::Card);

    let body = move || {
        let st = app.state.get();
        let (Some(challenge), Some(ledger)) = (st.challenge(), st.ledger()) else {
            return view! { <div></div> }.into_any();
        };
        let exercise = exercise_for(&challenge);
        let season = season_label(&challenge.start_date);
        let percent_year = ((ledger.days_done as f64 / 365.0) * 100.0).round() as i64;
        let tests = ledger.max_tests.clone();
        let first = tests.first().cloned();
        let last = tests.last().cloned();
        let delta_pct = if tests.len() >= 2 {
            match (&first, &last) {
                (Some(f), Some(l)) if f.value > 0 => Some((((l.value - f.value) as f64 / f.value as f64) * 100.0).round() as i64),
                _ => None,
            }
        } else {
            None
        };

        let safe = index.get().min(SLIDE_COUNT - 1);
        let is_last = safe == SLIDE_COUNT - 1;

        let slide: AnyView = match safe {
            0 => view! {
                <div>
                    <p class="wrap-eyebrow">{format!("Dein Jahr {}", season)}</p>
                    <div class="wrap-big" data-testid="wrap-total">{format_number(ledger.total_done_all as f64)}</div>
                    <p class="wrap-unit">{format!("{} insgesamt", exercise.name)}</p>
                    {((ledger.total_done_all - ledger.total_reps) > 0).then(|| view! {
                        <p class="wrap-sub" data-testid="wrap-extra">{format!("{} davon zusätzlich über das Tagesziel hinaus. Stark!", format_number((ledger.total_done_all - ledger.total_reps) as f64))}</p>
                    })}
                    <p class="wrap-sub">{format!("{} von 365 Tagen erledigt. Vom ersten bis zum letzten Tag.", ledger.days_done)}</p>
                </div>
            }.into_any(),
            1 => view! {
                <div>
                    <p class="wrap-eyebrow">"Dranbleiben"</p>
                    <div class="wrap-big">{ledger.days_done.to_string()}</div>
                    <p class="wrap-unit">"Tage erledigt"</p>
                    <div class="wrap-chips">
                        <span class="wrap-chip">{icon("flame", 15, 1.75)} {format!(" Längste Serie {} Tage", ledger.longest_streak)}</span>
                        <span class="wrap-chip">{format!("Joker {}", ledger.days_joker)}</span>
                    </div>
                    <p class="wrap-sub">
                        {if ledger.current_streak > 0 {
                            format!("Deine aktuelle Serie: {} {}.", ledger.current_streak, if ledger.current_streak == 1 { "Tag" } else { "Tage" })
                        } else {
                            "Deine aktuelle Serie: 0 Tage.".to_string()
                        }}
                    </p>
                </div>
            }.into_any(),
            2 => match &ledger.best_month {
                Some(best) => {
                    let totals = &ledger.month_totals;
                    let max = totals.iter().map(|m| m.reps).max().unwrap_or(1).max(1);
                    let bars = totals.iter().map(|m| {
                        let height = ((m.reps as f64 / max as f64) * 100.0).round().max(8.0);
                        let is_best = ledger.best_month.as_ref().map(|b| b.key == m.key).unwrap_or(false);
                        let cls = if is_best { "wrap-bar-fill is-best" } else { "wrap-bar-fill" };
                        let label = MONTH_SHORT[(m.month - 1).clamp(0, 11) as usize];
                        let label_first = label.chars().next().map(|c| c.to_string()).unwrap_or_default();
                        view! {
                            <div class="wrap-bar-col" title=format!("{}: {}", m.label, format_number(m.reps as f64))>
                                <span class=cls style=format!("height: {}%", height)></span>
                                <span class="wrap-bar-label">{label_first}</span>
                            </div>
                        }
                    }).collect_view();
                    view! {
                        <div>
                            <p class="wrap-eyebrow">"Dein stärkster Monat"</p>
                            <div class="wrap-big">{format_number(best.reps as f64)}</div>
                            <p class="wrap-unit">{format!("{} {}", best.label, best.year)}</p>
                            <div class="wrap-bars" aria-label="Wiederholungen pro Monat">{bars}</div>
                            <p class="wrap-sub">"Wiederholungen in diesem Monat."</p>
                        </div>
                    }.into_any()
                }
                None => view! {
                    <div>
                        <p class="wrap-eyebrow">"Dein stärkster Monat"</p>
                        <div class="wrap-big">"—"</div>
                        <p class="wrap-unit">"Noch keine Daten"</p>
                        <p class="wrap-sub">"Sobald du die ersten Wiederholungen einträgst, wächst hier dein Jahr."</p>
                    </div>
                }.into_any(),
            },
            3 => {
                if tests.len() >= 2 {
                    if let (Some(f), Some(l)) = (&first, &last) {
                        let delta_label = match delta_pct {
                            Some(d) => format!("{}{} %", if d > 0 { "+" } else { "" }, d),
                            None => "—".to_string(),
                        };
                        view! {
                            <div>
                                <p class="wrap-eyebrow">"Stärker geworden"</p>
                                <div class="wrap-big">{delta_label}</div>
                                <p class="wrap-unit">"Veränderung beim Max-Test"</p>
                                <div class="wrap-compare">
                                    <div><span class="wrap-compare-value">{f.value.to_string()}</span><span class="wrap-compare-label">{format!("Tag {}", f.day_number)}</span></div>
                                    {icon("arrow-up-right", 22, 1.75)}
                                    <div><span class="wrap-compare-value is-now">{l.value.to_string()}</span><span class="wrap-compare-label">{format!("Tag {}", l.day_number)}</span></div>
                                </div>
                                <p class="wrap-sub">{format!("So viele {} am Stück. Der Vergleich misst deinen Max-Test.", exercise.name)}</p>
                            </div>
                        }.into_any()
                    } else {
                        view! { <div></div> }.into_any()
                    }
                } else if let Some(f) = &first {
                    view! {
                        <div>
                            <p class="wrap-eyebrow">"Dein Max-Test"</p>
                            <div class="wrap-big">{f.value.to_string()}</div>
                            <p class="wrap-unit">{format!("am Stück · Tag {}", f.day_number)}</p>
                            <p class="wrap-sub">"Ein zweiter Test zeigt dir deinen Fortschritt. Den nächsten trag im Profil ein."</p>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div>
                            <p class="wrap-eyebrow">"Wie stark bist du geworden?"</p>
                            <div class="wrap-big">"—"</div>
                            <p class="wrap-unit">"Noch kein Max-Test"</p>
                            <p class="wrap-sub">{format!("Trag im Profil ein, wie viele {} du am Stück schaffst. Dann zeigt dein Rückblick, wie viel besser du geworden bist.", exercise.name)}</p>
                        </div>
                    }.into_any()
                }
            }
            4 => {
                if ledger.verified_days > 0 {
                    view! {
                        <div>
                            <p class="wrap-eyebrow">"KI-geprüft"</p>
                            <div class="wrap-big">{ledger.verified_days.to_string()}</div>
                            <p class="wrap-unit">"Tage mit Videobeweis"</p>
                            <div class="wrap-chips">
                                <span class="wrap-chip">{icon("shield-check", 15, 1.75)} " MediaPipe Pose"</span>
                                <span class="wrap-chip">{format!("{} Wiederholungen erkannt", format_number(ledger.ai_reps_total as f64))}</span>
                            </div>
                            <p class="wrap-sub">"Die KI hat jeden Clip auf deinem Gerät geprüft. Kein Video wurde hochgeladen."</p>
                        </div>
                    }.into_any()
                } else if challenge.proof_mode {
                    view! {
                        <div>
                            <p class="wrap-eyebrow">"Videobeweis"</p>
                            <div class="wrap-big">"0"</div>
                            <p class="wrap-unit">"Noch kein Clip"</p>
                            <p class="wrap-sub">"Im Beweis-Modus zählt ein Tag erst mit bestandenem Clip. Die KI prüft auf deinem Gerät."</p>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div>
                            <p class="wrap-eyebrow">"Ohne Videobeweis"</p>
                            <div class="wrap-big">{ledger.days_done.to_string()}</div>
                            <p class="wrap-unit">"Tage erledigt"</p>
                            <p class="wrap-sub">"Du trainierst im Vertrauensmodus. Den Videobeweis mit KI kannst du im Profil anschalten."</p>
                        </div>
                    }.into_any()
                }
            }
            _ => {
                let display_name = st.display_name();
                let user = st.user();
                let sub = match &user {
                    Some(u) => format!("@{}", u.username),
                    None => "Lokal auf diesem Gerät".to_string(),
                };
                view! {
                    <div>
                        <p class="wrap-eyebrow">"Zum Herzeigen"</p>
                        <div class="wrap-final">
                            {avatar_static(&display_name, 64)}
                            <div class="wrap-final-name">{display_name.clone()}</div>
                            <div class="wrap-final-sub">{sub}</div>
                            <div class="wrap-final-percent">{format!("{} %", percent_year)}</div>
                            <p class="wrap-sub">"des Jahres erledigt. Deine Beweis-Karte hält es fest – als Bild zum Teilen."</p>
                        </div>
                        <button type="button" class="btn btn-primary btn-block" on:click=open_card data-testid="wrapped-card">"Beweis-Karte ansehen"</button>
                        <button type="button" class="btn btn-quiet btn-block" on:click=close_quiet>"Rückblick schließen"</button>
                    </div>
                }.into_any()
            }
        };

        let segs = (0..SLIDE_COUNT).map(|i| {
            let cls = if i <= safe { "wrap-seg is-active" } else { "wrap-seg" };
            view! { <span class=cls></span> }
        }).collect_view();

        let controls = (!is_last).then(|| view! {
            <footer class="wrapped-controls">
                <button type="button" class="icon-btn wrap-prev" on:click=prev_click disabled=safe == 0 aria-label="Zurück" data-testid="wrapped-prev">
                    {icon("chevron-left", 20, 1.75)}
                </button>
                <button type="button" class="btn btn-primary wrap-next" on:click=next_click data-testid="wrapped-next">
                    "Weiter " {icon("chevron-right", 18, 1.75)}
                </button>
            </footer>
        });

        view! {
            <div class="wrapped-inner">
                <header class="wrapped-top">
                    <Wordmark compact=true />
                    <span class="wrapped-title">{format!("Rückblick {}", season)}</span>
                    <button type="button" class="icon-btn" on:click=close_click aria-label="Rückblick schließen" data-testid="wrapped-close">
                        {icon("x", 20, 1.75)}
                    </button>
                </header>
                <div class="wrapped-progress" aria-hidden="true">{segs}</div>
                <div class="wrapped-slide" data-testid=format!("wrapped-slide-{}", safe)>{slide}</div>
                {controls}
            </div>
        }.into_any()
    };

    view! {
        <div class="wrapped" role="dialog" aria-modal="true" aria-label="Jahres-Rückblick">
            {body}
        </div>
    }
}

pub fn _keep() {
    let _ = bridge::now_ms();
    let _ = util::fmt_int(1);
}
