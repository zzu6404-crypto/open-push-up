use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

use crate::bridge;
use crate::proof::{analyze_blob, ProofAnalysis};
use crate::state::AppCtx;
use crate::ui::{icon, spinner, Sheet, Tone};
use opu_core::{exercise_for, AiMode, ExerciseDef};

const MIN_RECORD_MS: f64 = 3900.0;
const MAX_RECORD_MS: f64 = 15_800.0;

fn pick_file() {
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        if let Some(el) = doc.get_element_by_id("proof-file-input") {
            if let Ok(input) = el.dyn_into::<web_sys::HtmlInputElement>() {
                input.click();
            }
        }
    }
}

#[component]
pub fn ProofSheet(on_close: Callback<()>) -> impl IntoView {
    let app = expect_context::<AppCtx>();
    let exercise: ExerciseDef = app
        .state
        .get_untracked()
        .challenge()
        .map(|c| exercise_for(&c))
        .unwrap_or_else(|| ExerciseDef { id: "pushups".into(), name: "Liegestütze".into(), ai_mode: AiMode::Elbow });
    let exercise_name = exercise.name.clone();
    let ai_mode = exercise.ai_mode;

    let stage = RwSignal::new("idle");
    let error = RwSignal::new(String::new());
    let analysis = RwSignal::new(None::<ProofAnalysis>);
    let progress = RwSignal::new(0.0f64);
    let elapsed_ms = RwSignal::new(0.0f64);
    
    let run_analysis = move |blob: web_sys::Blob, duration_ms: f64| {
        spawn_local(async move {
            bridge::recorder_cancel();
            analysis.set(None);
            error.set(String::new());
            progress.set(0.0);
            stage.set("analyzing");
            let result = analyze_blob(&blob, ai_mode, duration_ms, move |p| progress.set(p)).await;
            if result.ok {
                analysis.set(Some(result));
                stage.set("passed");
            } else {
                error.set(result.message.clone());
                analysis.set(Some(result));
                stage.set("failed");
            }
        });
    };

    let start_recording = move || {
        if !bridge::is_native() && !web_sys::window().map(|w| w.is_secure_context()).unwrap_or(false) && web_sys::window().and_then(|w| w.location().hostname().ok()).map(|h| h != "localhost" && h != "127.0.0.1").unwrap_or(true) {
            // Camera APIs need a secure context; still try and show the bridge's message on failure.
        }
        error.set(String::new());
        analysis.set(None);
        stage.set("requesting");
        let update = Closure::<dyn FnMut(String, f64)>::new(move |state: String, elapsed: f64| {
            if state == "recording" {
                stage.set("recording");
                elapsed_ms.set(elapsed);
            } else if state == "requesting" {
                stage.set("requesting");
            }
        });
        let done = Closure::<dyn FnMut(web_sys::Blob, f64)>::new(move |blob: web_sys::Blob, duration: f64| {
            let capped = duration.min(16_000.0);
            run_analysis(blob, capped);
        });
        let error_cb = Closure::<dyn FnMut(String)>::new(move |code: String| {
            let msg = match code.as_str() {
                "too_short" => "Bitte nimm mindestens 4 Sekunden auf.",
                "camera" => "Kamera nicht verfügbar oder Zugriff verweigert. Du kannst stattdessen ein Video auswählen.",
                _ => "Die Aufnahme ist fehlgeschlagen. Bitte versuche es noch einmal.",
            };
            error.set(msg.to_string());
            stage.set("failed");
        });
        bridge::recorder_start(&update, &done, &error_cb);
        update.forget();
        done.forget();
        error_cb.forget();
    };

    let handle_stop = move |_| {
        if elapsed_ms.get_untracked() >= MIN_RECORD_MS {
            bridge::recorder_stop();
        }
    };

    let handle_file = move |_| {
        let Some(blob) = crate::proof::file_from_input("proof-file-input") else { return };
        if blob.size() > 80.0 * 1024.0 * 1024.0 {
            error.set("Das Video ist zu groß (maximal 80 MB).".into());
            stage.set("failed");
            return;
        }
        run_analysis(blob, 0.0);
    };

    let save_proof = move |_| {
        let Some(a) = analysis.get_untracked() else { return };
        if !a.ok {
            return;
        }
        stage.set("saving");
        error.set(String::new());
        let proof = a.to_proof();
        spawn_local(async move {
            match app.set_proof_inner(proof).await {
                Ok(()) => {
                    let st = app.state.get_untracked();
                    let done_today = st.ledger().and_then(|l| l.today).map(|d| d.status == opu_core::DayStatus::Done).unwrap_or(false);
                    let extra_done = st.entries().get(&st.today).map(|e| {
                        let target = app.day_target_for(&st.today);
                        let extra_ok = e.extra_proof.as_ref().map(|p| p.ai_reps >= e.reps).unwrap_or(false);
                        target > 0 && e.reps > target && extra_ok
                    }).unwrap_or(false);
                    let msg = if done_today && extra_done { "Tag geschafft · Zusatz zählt" } else if done_today { "Tag geschafft" } else if extra_done { "Zusatz-Beweis gespeichert" } else { "Beweis gespeichert" };
                    app.toast(msg, Tone::Success);
                    on_close.run(());
                }
                Err(e) => {
                    let msg = e.message;
                    error.set(if msg.contains("schon einmal verwendet") || msg.contains("zu ähnlich") {
                        format!("{} Nimm ein neues Video auf.", msg)
                    } else {
                        msg
                    });
                    stage.set("failed");
                }
            }
        });
    };

    let handle_close = move |_| {
        bridge::recorder_cancel();
        on_close.run(());
    };
    let on_close_btn = Callback::new(move |_| handle_close(()));
    let record_click = move |_| start_recording();
    let stop_click = handle_stop;
    let save_click = save_proof;
    let cancel_click = move |_| handle_close(());
    let pick_click = move |_| pick_file();
    let pick_click2 = move |_| pick_file();

    let is_live = move || {
        let s = stage.get();
        s == "requesting" || s == "recording"
    };
    let stage_class = move || if is_live() { "proof-stage" } else { "proof-stage is-hidden" };

    view! {
        <Sheet title="Videobeweis".to_string() on_close=on_close_btn>
            <div class="proof">
                <div class=stage_class>
                    <video id="proof-video" class="proof-video" muted=true playsinline=true autoplay=true></video>
                    <div class="proof-stage-top">
                        <span class=move || if stage.get() == "recording" { "rec-pill is-recording" } else { "rec-pill" }>
                            <span class="rec-dot"></span>
                            {move || if stage.get() == "recording" {
                                format!("{} s / {} s", (elapsed_ms.get() / 1000.0).floor() as i64, (MAX_RECORD_MS / 1000.0).round() as i64)
                            } else {
                                "Kamera wird geöffnet".to_string()
                            }}
                        </span>
                    </div>
                </div>

                <input id="proof-file-input" type="file" accept="video/*" class="visually-hidden" tabindex="-1" aria-hidden="true" data-testid="proof-file-input" on:change=handle_file />

                {move || match stage.get() {
                    "idle" => view! {
                        <div>
                            <div class="proof-hero">{icon("scan-face", 36, 1.5)}</div>
                            <p class="sheet-lede">
                                {format!("Nimm 4–15 Sekunden auf, während du ein paar {} machst. Die KI zählt die Wiederholungen direkt auf deinem Gerät. Das Video verlässt dein Handy nicht.", exercise_name)}
                            </p>
                            <ul class="proof-tips">
                                <li>"Ganzer Körper ist sichtbar, am besten von der Seite oder schräg von vorn."</li>
                                <li>"Mindestens 3 saubere Wiederholungen."</li>
                                <li>"Gleiche Videos werden erkannt und abgelehnt."</li>
                            </ul>
                            <button type="button" class="btn btn-primary btn-block" on:click=record_click data-testid="proof-record">
                                {icon("camera", 18, 1.75)} " Video aufnehmen"
                            </button>
                            <button type="button" class="btn btn-quiet btn-block" on:click=pick_click>"Video auswählen"</button>
                        </div>
                    }.into_any(),
                    "requesting" => view! {
                        <p class="proof-hint">"Erlaube den Kamerazugriff. Die Aufnahme startet danach automatisch."</p>
                    }.into_any(),
                    "recording" => {
                        let stop_enabled = move || elapsed_ms.get() >= MIN_RECORD_MS;
                        let hint = move || {
                            let e = elapsed_ms.get();
                            if e >= MIN_RECORD_MS {
                                "Fertig? Dann stoppe die Aufnahme.".to_string()
                            } else {
                                format!("Noch {} s aufnehmen …", ((MIN_RECORD_MS - e) / 1000.0).ceil().max(0.0) as i64)
                            }
                        };
                        view! {
                            <div>
                                <p class="proof-hint">{hint}</p>
                                <button type="button" class="record-btn" on:click=stop_click disabled=move || !stop_enabled() aria-label="Aufnahme stoppen" data-testid="proof-stop">
                                    <span class="record-btn-inner"></span>
                                </button>
                                <button type="button" class="btn btn-quiet btn-block" on:click=cancel_click>"Abbrechen"</button>
                            </div>
                        }.into_any()
                    },
                    "analyzing" => {
                        let pct = move || ((progress.get().clamp(0.0, 1.0)) * 100.0).round() as i64;
                        view! {
                            <div class="proof-analyzing">
                                {spinner(None)}
                                <h3 class="proof-title">"KI prüft dein Video …"</h3>
                                <p class="sheet-lede">"MediaPipe Pose zählt die Wiederholungen auf deinem Gerät. Das dauert ungefähr so lange wie das Video."</p>
                                <div class="progress" aria-hidden="true">
                                    <span class="progress-fill" style=move || format!("width: {}%", pct().max(4))></span>
                                </div>
                                <p class="proof-percent" data-testid="proof-progress">{move || format!("{} %", pct())}</p>
                            </div>
                        }.into_any()
                    },
                    s => {
                        // failed | passed | saving
                        let failed = s == "failed";
                        let saving = s == "saving";
                        let passed_view = {
                            let a = if failed { None } else { analysis.get() };
                            a.filter(|a| a.ok).map(|a| {
                                let reps = a.reps;
                                view! {
                                    <div class="proof-result is-pass">
                                        <span class="result-badge is-pass">{icon("shield-check", 30, 1.75)}</span>
                                        <h3 class="proof-title">"KI-Prüfung bestanden"</h3>
                                        <p class="proof-big" data-testid="proof-reps">{reps.to_string()}</p>
                                        <p class="proof-unit">{if reps == 1 { "Wiederholung erkannt" } else { "Wiederholungen erkannt" }}</p>
                                        <p class="proof-meta">{format!("{} s Clip · MediaPipe Pose auf dem Gerät", (a.duration_ms as f64 / 1000.0).round() as i64)}</p>
                                    </div>
                                }
                            })
                        };
                        view! {
                            <div>
                                {failed.then(|| view! {
                                    <div class="proof-result is-fail" role="alert">
                                        <span class="result-badge">{icon("alert-circle", 28, 1.75)}</span>
                                        <h3 class="proof-title">"Nicht bestanden"</h3>
                                        <p class="proof-message" data-testid="proof-error">{move || error.get()}</p>
                                    </div>
                                })}
                                {passed_view}
                                <div class="sheet-actions">
                                    {if failed {
                                        view! {
                                            <button type="button" class="btn btn-primary btn-block" on:click=record_click>
                                                {icon("camera", 18, 1.75)} " Nochmal aufnehmen"
                                            </button>
                                            <button type="button" class="btn btn-quiet btn-block" on:click=pick_click2>"Video auswählen"</button>
                                        }.into_any()
                                    } else {
                                        view! {
                                            <button type="button" class="btn btn-primary btn-block" on:click=save_click disabled=saving data-testid="proof-save">
                                                {if saving { "Wird gespeichert …".to_string() } else { "Beweis speichern".to_string() }}
                                            </button>
                                            <button type="button" class="btn btn-quiet btn-block" on:click=record_click disabled=saving>"Neu aufnehmen"</button>
                                        }.into_any()
                                    }}
                                </div>
                            </div>
                        }.into_any()
                    }
                }}
            </div>
        </Sheet>
    }
}
