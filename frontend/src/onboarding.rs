use leptos::prelude::*;

use crate::state::{AppCtx, StartInput};
use crate::ui::{icon, toggle, Wordmark};
use opu_core::{exercises, CHALLENGE_DEFAULT_START};

#[component]
pub fn Onboarding() -> impl IntoView {
    let app = expect_context::<AppCtx>();
    let today = app.state.get_untracked().today;
    let before_new_year = today.as_str() < CHALLENGE_DEFAULT_START;

    let display_name = RwSignal::new(app.state.get_untracked().display_name());
    let exercise_id = RwSignal::new("pushups".to_string());
    let custom_exercise = RwSignal::new(String::new());
    let start_choice = RwSignal::new(if before_new_year { "newyear" } else { "today" });
    let proof_mode = RwSignal::new(true);
    let reminder_enabled = RwSignal::new(true);
    let reminder_time = RwSignal::new("19:00".to_string());
    let error = RwSignal::new(String::new());

    let list = exercises();
    let ex_for_mode = list.clone();

    let submit = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let name = display_name.get_untracked().trim().to_string();
        let ex = exercise_id.get_untracked();
        let custom = custom_exercise.get_untracked();
        if name.is_empty() {
            error.set("Bitte gib deinen Namen ein.".into());
            return;
        }
        if ex == "custom" && custom.trim().is_empty() {
            error.set("Bitte gib deine eigene Übung ein.".into());
            return;
        }
        let start_date = if before_new_year && start_choice.get_untracked() == "newyear" {
            CHALLENGE_DEFAULT_START.to_string()
        } else {
            today.clone()
        };
        let custom_clean: String = custom.trim().chars().take(30).collect();
        app.start_challenge(StartInput {
            display_name: name,
            exercise_id: ex,
            custom_exercise: custom_clean,
            start_date,
            proof_mode: proof_mode.get_untracked(),
            reminder_enabled: reminder_enabled.get_untracked(),
            reminder_time: reminder_time.get_untracked(),
        });
    };

    let name_input = move |ev| {
        display_name.set(event_target_value(&ev));
        if !error.get_untracked().is_empty() {
            error.set(String::new());
        }
    };
    let custom_input = move |ev| custom_exercise.set(event_target_value(&ev));
    let time_input = move |ev| reminder_time.set(event_target_value(&ev));

    view! {
        <main class="onboard">
            <div class="onboard-inner">
                <header class="onboard-top">
                    <Wordmark />
                    <span class="quiet-tag">"Open Source"</span>
                </header>

                <section class="onboard-hero">
                    <p class="eyebrow">"Deine Jahres-Challenge"</p>
                    <h1 class="display">"Jeden Tag"<br />"eins mehr."</h1>
                    <p class="lede">
                        "Tag 1: 1 Liegestütz. Tag 2: 2. Und so weiter bis Tag 365. Ein Jahr, eine Zahl pro Tag."
                    </p>
                    <div class="rule-strip" aria-hidden="true">
                        <span class="rule-day">
                            <span class="rule-num">"1"</span>
                            <span class="rule-label">"Tag 1"</span>
                        </span>
                        <span class="rule-line"><span class="rule-dot"></span></span>
                        <span class="rule-day">
                            <span class="rule-num">"365"</span>
                            <span class="rule-label">"Tag 365"</span>
                        </span>
                    </div>
                </section>

                <form class="glass onboard-form" on:submit=submit novalidate>
                    <label class="field">
                        <span class="field-label">"Dein Name"</span>
                        <input class="input" placeholder="So steht er auf deiner Karte" maxlength="30" autocomplete="name" name="name" prop:value=move || display_name.get() on:input=name_input />
                    </label>

                    <fieldset class="field">
                        <legend class="field-label">"Übung"</legend>
                        <div class="chip-row" role="group" aria-label="Übung wählen">
                            {list.into_iter().map(|exercise| {
                                let id = exercise.id.clone();
                                let id_click = exercise.id.clone();
                                let id_class = exercise.id.clone();
                                let label = if exercise.id == "custom" { "Eigene".to_string() } else { exercise.name.clone() };
                                view! {
                                    <button
                                        type="button"
                                        class=move || if exercise_id.get() == id_class { "chip is-active" } else { "chip" }
                                        aria-pressed=move || if exercise_id.get() == id { "true" } else { "false" }
                                        on:click=move |_| {
                                            exercise_id.set(id_click.clone());
                                            if !error.get_untracked().is_empty() { error.set(String::new()); }
                                        }
                                    >
                                        {label}
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                        {move || {
                            (exercise_id.get() == "custom").then(|| view! {
                                <input class="input input-sub" placeholder="z. B. Bankdrücken" maxlength="30" aria-label="Eigene Übung" prop:value=move || custom_exercise.get() on:input=custom_input />
                            })
                        }}
                        <p class="field-hint">"Standard ist Liegestütze. Die Übung gilt für das ganze Jahr."</p>
                    </fieldset>

                    <fieldset class="field">
                        <legend class="field-label">"Start"</legend>
                        {if before_new_year {
                            view! {
                                <div class="segmented" role="group" aria-label="Startdatum wählen">
                                    <button type="button" class=move || if start_choice.get() == "newyear" { "segment is-active" } else { "segment" } aria-pressed=move || if start_choice.get() == "newyear" { "true" } else { "false" } on:click=move |_| start_choice.set("newyear")>
                                        "1. Januar 2027"
                                    </button>
                                    <button type="button" class=move || if start_choice.get() == "today" { "segment is-active" } else { "segment" } aria-pressed=move || if start_choice.get() == "today" { "true" } else { "false" } on:click=move |_| start_choice.set("today")>
                                        "Heute starten"
                                    </button>
                                </div>
                            }.into_any()
                        } else {
                            view! { <p class="field-static">"Heute · Tag 1"</p> }.into_any()
                        }}
                        <p class="field-hint">
                            {move || {
                                if before_new_year && start_choice.get() == "newyear" {
                                    "365 Tage bis zum 31. Dezember 2027."
                                } else {
                                    "Dein Jahr beginnt heute mit Tag 1."
                                }
                            }}
                        </p>
                    </fieldset>

                    <div class="setting-row">
                        <div class="setting-copy">
                            <div class="setting-title">"Video-Beweis mit KI"</div>
                            <p class="setting-desc">"Kurzer Clip pro Tag, 4–15 Sekunden. Die KI zählt deine Wiederholungen direkt auf dem Gerät. Abschalten = Vertrauensmodus."</p>
                        </div>
                        {move || toggle(proof_mode.get(), move |v| proof_mode.set(v), "Video-Beweis mit KI")}
                    </div>

                    <div class="setting-row">
                        <div class="setting-copy">
                            <div class="setting-title">"Tägliche Erinnerung"</div>
                            <p class="setting-desc">"Eine ruhige Erinnerung zur Uhrzeit deiner Wahl."</p>
                        </div>
                        {move || toggle(reminder_enabled.get(), move |v| reminder_enabled.set(v), "Tägliche Erinnerung")}
                    </div>

                    {move || {
                        reminder_enabled.get().then(|| view! {
                            <label class="field field-inline">
                                <span class="field-label">{icon("clock", 14, 1.75)} " Uhrzeit"</span>
                                <input class="input input-time" type="time" aria-label="Erinnerungszeit" prop:value=move || reminder_time.get() on:input=time_input />
                            </label>
                        })
                    }}

                    {move || {
                        let e = error.get();
                        (!e.is_empty()).then(|| view! { <p class="form-error" role="alert">{e}</p> })
                    }}

                    <button type="submit" class="btn btn-primary btn-block" data-testid="start-challenge">
                        "Challenge starten"
                        {icon("arrow-right", 18, 1.75)}
                    </button>
                    <p class="form-foot">
                        {move || {
                            let ex = exercise_id.get();
                            let elbow = ex_for_mode.iter().find(|e| e.id == ex).map(|e| matches!(e.ai_mode, opu_core::AiMode::Elbow)).unwrap_or(true);
                            if elbow {
                                "Die KI erkennt Knie- und Armwinkel. Film dich so, dass Oberkörper und Arme sichtbar sind. "
                            } else {
                                "Die KI erkennt deine Kniebeuge über den Knie- und Hüftwinkel. Film dich von der Seite. "
                            }
                        }}
                        "Allein trainieren geht sofort und offline. Für Freunde legst du später ein Konto an."
                    </p>
                </form>
            </div>
        </main>
    }
}
