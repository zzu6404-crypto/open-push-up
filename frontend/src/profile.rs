use leptos::prelude::*;

use wasm_bindgen_futures::spawn_local;
use crate::auth::AuthSheet;
use crate::bridge;
use crate::max_test::MaxTestSheet;
use crate::state::{server_base, AppCtx, Mode, REPO_URL};
use crate::ui::{avatar_static, icon, toggle, Tone};
use crate::util::{self, DEV_TOOLS};
use opu_core::exercise_for;

#[component]
pub fn ProfileScreen() -> impl IntoView {
    let app = expect_context::<AppCtx>();
    let max_test_open = RwSignal::new(false);
    let auth_mode = RwSignal::new(None::<&'static str>);
    let editing_name = RwSignal::new(false);
    let name_input = RwSignal::new(app.state.get_untracked().display_name());
    let server_input = RwSignal::new(server_base());
    let dev_date_input = RwSignal::new(util::dev_date().unwrap_or_else(util::get_today));

    let save_name = move |_| {
        let clean = name_input.get_untracked().trim().to_string();
        if clean.is_empty() {
            app.toast("Bitte gib einen Namen ein.", Tone::Error);
            return;
        }
        spawn_local(async move {
            match app.set_display_name_inner(clean).await {
                Ok(()) => {
                    app.toast("Name gespeichert", Tone::Success);
                    editing_name.set(false);
                }
                Err(e) => app.toast(&e.message, Tone::Error),
            }
        });
    };
    let edit_name = move |_| {
        name_input.set(app.state.get_untracked().display_name());
        editing_name.set(true);
    };
    let cancel_edit = move |_| {
        name_input.set(app.state.get_untracked().display_name());
        editing_name.set(false);
    };
    let name_on_input = move |ev| name_input.set(event_target_value(&ev));
    let server_on_input = move |ev| server_input.set(event_target_value(&ev));
    let dev_date_on_input = move |ev| dev_date_input.set(event_target_value(&ev));

    let change_server = move |_| {
        let v = server_input.get_untracked();
        if !v.trim().is_empty() {
            app.change_server(&v);
        }
    };

    let apply_dev_date = move |_| {
        let v = dev_date_input.get_untracked();
        if !opu_core::is_valid_date_str(&v) {
            app.toast("Bitte ein Datum wie 2027-03-14 eingeben.", Tone::Error);
            return;
        }
        app.dev_set_date(Some(v.clone()));
        app.toast(&format!("Testdatum: {}", v), Tone::Default);
    };
    let reset_dev_date = move |_| {
        app.dev_set_date(None);
        dev_date_input.set(util::get_today());
        app.toast("Zurück zum echten Datum", Tone::Default);
    };

    let content = move || {
        let st = app.state.get();
        let (Some(challenge), Some(ledger)) = (st.challenge(), st.ledger()) else {
            return view! { <div class="screen"></div> }.into_any();
        };
        let exercise = exercise_for(&challenge);
        let tests = ledger.max_tests.clone();
        let today_test = st.entries().get(&st.today).and_then(|e| e.max_test);
        let is_account = st.mode == Mode::Account;
        let user = st.user();
        let display_name = st.display_name();
        let today = st.today.clone();

        let tests_view = if tests.is_empty() {
            view! {
                <p class="sheet-lede">"Noch kein Test eingetragen. Ein Test an Tag 1, 100, 200 und 365 zeigt dir im Rückblick, wie viel stärker du geworden bist."</p>
            }.into_any()
        } else {
            let items = tests.iter().rev().take(4).map(|t| {
                view! {
                    <div>
                        <span>{format!("Tag {} · {}", t.day_number, bridge::format_date(&t.date, "shortNoYear"))}</span>
                        <strong>{format!("{} am Stück", t.value)}</strong>
                    </div>
                }
            }).collect_view();
            view! { <div class="stat-list">{items}</div> }.into_any()
        };

        let account_handle = user.as_ref().map(|u| u.username.clone()).unwrap_or_default();
        let account_email = user.as_ref().map(|u| u.email.clone()).unwrap_or_default();
        let proof_desc = if challenge.proof_mode {
            format!("An: Jeder Tag braucht einen Clip mit 4–15 Sekunden. Die KI prüft {} auf deinem Gerät.", exercise.name)
        } else {
            "Aus: Vertrauensmodus. Kein Clip nötig, die Karte zeigt „Vertrauensmodus“.".to_string()
        };
        let reminder_desc = if challenge.reminder_enabled {
            if bridge::is_native() {
                format!("Jeden Tag um {} Uhr, nur wenn der Tag noch offen ist.", challenge.reminder_time)
            } else {
                format!("Gespeichert für {} Uhr. Geplant wird die Erinnerung in der Android-App.", challenge.reminder_time)
            }
        } else {
            "Aus. Du öffnest die App, wann du willst.".to_string()
        };

        let proof_toggle = {
            move |next: bool| {
                spawn_local(async move {
                    match app.set_proof_mode_inner(next).await {
                        Ok(()) => app.toast(if next { "Video-Beweis an" } else { "Vertrauensmodus an" }, Tone::Default),
                        Err(e) => app.toast(&e.message, Tone::Error),
                    }
                });
            }
        };
        let reminder_toggle = {
            let time = challenge.reminder_time.clone();
            move |next: bool| {
                let time = time.clone();
                spawn_local(async move {
                    if let Err(e) = app.set_reminder_inner(next, time).await {
                        app.toast(&e.message, Tone::Error);
                    }
                });
            }
        };
        let reminder_time_change = move |ev| {
            let v = event_target_value(&ev);
            if !v.is_empty() {
                spawn_local(async move {
                    if let Err(e) = app.set_reminder_inner(true, v).await {
                        app.toast(&e.message, Tone::Error);
                    }
                });
            }
        };

        let is_account_with_user = is_account && user.is_some();
        let sub_line = if is_account_with_user {
            format!("@{} · {}", account_handle, account_email)
        } else {
            "Lokal auf diesem Gerät".to_string()
        };
        let name_for_profile = display_name.clone();
        let profile_id = view! {
            <section class="glass profile-id">
                {avatar_static(&display_name, 56)}
                <div class="profile-id-copy">
                    {move || {
                        if editing_name.get() {
                            view! {
                                <div class="name-edit">
                                    <input class="input" maxlength="30" aria-label="Dein Name" prop:value=move || name_input.get() on:input=name_on_input data-testid="profile-name-input" />
                                    <div class="name-edit-actions">
                                        <button type="button" class="btn btn-primary btn-small" on:click=save_name data-testid="profile-name-save">
                                            {icon("check", 15, 2.0)} " Speichern"
                                        </button>
                                        <button type="button" class="btn-quiet btn-small" on:click=cancel_edit>"Abbrechen"</button>
                                    </div>
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="profile-name">{name_for_profile.clone()}</div>
                                <div class="profile-sub">{sub_line.clone()}</div>
                            }.into_any()
                        }
                    }}
                </div>
                {move || (!editing_name.get()).then(|| view! {
                    <button type="button" class="icon-btn" aria-label="Namen ändern" on:click=edit_name>{icon("pencil", 17, 1.75)}</button>
                })}
            </section>
        };

        let account_card = if is_account && user.is_some() {
            view! {
                <p class="sheet-lede">"Angemeldet als "<strong>{format!("@{}", account_handle)}</strong>". Freunde sehen deinen Fortschritt, deine Videos bleiben auf dem Gerät."</p>
                <button type="button" class="btn btn-glass btn-block" on:click=move |_| { app.logout(); app.toast("Abgemeldet", Tone::Default); } data-testid="logout">
                    {icon("log-out", 17, 1.75)} " Abmelden"
                </button>
            }.into_any()
        } else {
            view! {
                <p class="sheet-lede">"Du trainierst lokal auf diesem Gerät. Für Freunde, Bestenliste und die Prüfseite deiner Karte brauchst du ein Konto. Dein Fortschritt wird übernommen."</p>
                <div class="btn-row">
                    <button type="button" class="btn btn-primary" on:click=move |_| auth_mode.set(Some("register")) data-testid="profile-register">"Konto erstellen"</button>
                    <button type="button" class="btn btn-glass" on:click=move |_| auth_mode.set(Some("login")) data-testid="profile-login">"Anmelden"</button>
                </div>
            }.into_any()
        };

        let dev_card = DEV_TOOLS.then(|| {
            let active = if app.state.get_untracked().mode == Mode::Account { "Konto" } else { "lokal" };
            view! {
                <section class="glass settings-card dev-card">
                    <div class="card-head">
                        <h2 class="card-title">"Entwickler"</h2>
                        <span class="card-caption">"nur Vorschau"</span>
                    </div>
                    <p class="sheet-lede">"Zeitreise und Demo-Daten für Tests. In der Android-App sind diese Werkzeuge nicht enthalten. Demo-Daten wechseln in den lokalen Modus."</p>
                    <div class="dev-row">
                        <input class="input" type="date" aria-label="Testdatum" prop:value=move || dev_date_input.get() on:input=dev_date_on_input data-testid="dev-date-input" />
                        <button type="button" class="btn btn-glass btn-small" on:click=apply_dev_date data-testid="dev-date-set">"Setzen"</button>
                        <button type="button" class="btn-quiet btn-small" on:click=reset_dev_date data-testid="dev-date-reset">"Heute"</button>
                    </div>
                    <div class="btn-row">
                        <button type="button" class="btn btn-glass btn-small" on:click=move |_| app.dev_load_demo() data-testid="dev-demo">"Demo-Daten laden"</button>
                        <button type="button" class="btn btn-glass btn-small" on:click=move |_| app.dev_reset() data-testid="dev-reset">"Lokal zurücksetzen"</button>
                    </div>
                    <p class="field-hint">{format!("Aktiv: {} · App-Datum {}", active, app.state.get_untracked().today)}</p>
                </section>
            }
        });

        view! {
            <div class="screen">
                <header class="screen-head">
                    <div>
                        <h1 class="screen-title">"Profil"</h1>
                        <p class="screen-sub">"Dein Stand & Einstellungen"</p>
                    </div>
                </header>

                {profile_id}

                <section class="glass settings-card">
                    <div class="card-head">
                        <h2 class="card-title">"Max-Test"</h2>
                        <span class="card-caption">"Wie viele am Stück?"</span>
                    </div>
                    {tests_view}
                    <button type="button" class="btn btn-glass btn-block" on:click=move |_| max_test_open.set(true) data-testid="profile-max-test">
                        {match today_test {
                            Some(v) => format!("Heute: {} am Stück · ändern", v),
                            None => "Test eintragen".to_string(),
                        }}
                    </button>
                </section>

                <section class="glass settings-card">
                    <h2 class="card-title">"Einstellungen"</h2>
                    <div class="setting-row">
                        <div class="setting-copy">
                            <div class="setting-title">"Video-Beweis mit KI"</div>
                            <p class="setting-desc">{proof_desc}</p>
                        </div>
                        {toggle(challenge.proof_mode, proof_toggle, "Video-Beweis mit KI")}
                    </div>
                    <div class="hairline"></div>
                    <div class="setting-row">
                        <div class="setting-copy">
                            <div class="setting-title">"Tägliche Erinnerung"</div>
                            <p class="setting-desc">{reminder_desc}</p>
                        </div>
                        {toggle(challenge.reminder_enabled, reminder_toggle, "Tägliche Erinnerung")}
                    </div>
                    {challenge.reminder_enabled.then(|| {
                        let time = challenge.reminder_time.clone();
                        view! {
                            <label class="field field-inline reminder-time">
                                <span class="field-label">{icon("clock", 14, 1.75)} " Uhrzeit"</span>
                                <input class="input input-time" type="time" value=time on:change=reminder_time_change aria-label="Uhrzeit der Erinnerung" data-testid="reminder-time" />
                            </label>
                        }
                    })}
                    <div class="hairline"></div>
                    <div class="stat-list stat-list-compact">
                        <div><span>"Übung"</span><strong>{exercise.name.clone()}</strong></div>
                        <div><span>"Start"</span><strong>{bridge::format_date(&challenge.start_date, "long")}</strong></div>
                    </div>
                </section>

                <section class="glass settings-card">
                    <h2 class="card-title">"Konto"</h2>
                    {account_card}
                </section>

                <details class="glass details-card">
                    <summary>
                        <span>{icon("server", 16, 1.75)} " Server & App"</span>
                    </summary>
                    <div class="details-body">
                        <label class="field">
                            <span class="field-label">"Server-Adresse"</span>
                            <input class="input input-mono" spellcheck="false" autocapitalize="none" aria-label="Server-Adresse" prop:value=move || server_input.get() on:input=server_on_input />
                            <p class="field-hint">"Für Freunde braucht die App einen erreichbaren Server. Nur ändern, wenn du Open Push-Up selbst hostest."</p>
                        </label>
                        <button type="button" class="btn btn-glass btn-small" on:click=change_server disabled=move || server_input.get().trim().is_empty()>"Server wechseln & neu laden"</button>
                        <div class="hairline"></div>
                        <div class="about-lines">
                            <span>"Open Push-Up 2.0.0 · MIT-Lizenz · Rust + WebAssembly"</span>
                            <span>"KI: MediaPipe Pose Landmarker Lite (Apache-2.0), läuft auf dem Gerät."</span>
                            <a href=REPO_URL target="_blank" rel="noreferrer noopener">"Quellcode auf GitHub " {icon("arrow-up-right", 14, 1.75)}</a>
                        </div>
                    </div>
                </details>

                {dev_card}

                <p class="fineprint profile-foot">
                    {icon("shield-check", 13, 1.75)} " Keine Werbung, kein Tracking. Deine Videos bleiben auf dem Gerät."
                </p>
            </div>
        }.into_any()
    };

    view! {
        <div class="profile-root">
            {content}
            {move || max_test_open.get().then(|| view! { <MaxTestSheet on_close=Callback::new(move |_| max_test_open.set(false)) /> })}
            {move || auth_mode.get().map(|m| view! { <AuthSheet initial_mode=m on_close=Callback::new(move |_| auth_mode.set(None)) /> })}
        </div>
    }
}
