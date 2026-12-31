use leptos::prelude::*;

use crate::state::AppCtx;
use crate::ui::{Sheet, Tone};
use opu_core::exercise_for;

#[component]
pub fn MaxTestSheet(on_close: Callback<()>) -> impl IntoView {
    let app = expect_context::<AppCtx>();
    let initial = app
        .state
        .get_untracked()
        .entries()
        .get(&app.state.get_untracked().today)
        .and_then(|e| e.max_test);
    let exercise_name = app
        .state
        .get_untracked()
        .challenge()
        .map(|c| exercise_for(&c).name)
        .unwrap_or_else(|| "Wiederholungen".into());
    let value = RwSignal::new(initial.map(|v| v.to_string()).unwrap_or_default());
    let error = RwSignal::new(String::new());
    let busy = RwSignal::new(false);

    let on_input = move |ev| {
        let clean: String = event_target_value(&ev).chars().filter(|c| c.is_ascii_digit()).take(4).collect();
        value.set(clean);
        if !error.get_untracked().is_empty() {
            error.set(String::new());
        }
    };

    let save = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        let parsed: Result<i64, _> = value.get_untracked().parse();
        let v = match parsed {
            Ok(v) if (1..=1000).contains(&v) => v,
            _ => {
                error.set("Bitte gib eine Zahl zwischen 1 und 1000 ein.".into());
                return;
            }
        };
        busy.set(true);
        error.set(String::new());
        app.set_max_test(v, move || {
            app.toast(&format!("Max-Test gespeichert: {} am Stück", v), Tone::Success);
            busy.set(false);
            on_close.run(());
        });
    };

    view! {
        <Sheet title="Max-Test".to_string() on_close=on_close>
            <form class="form-stack" on:submit=save>
                <p class="sheet-lede">
                    {format!("Wie viele {} schaffst du gerade am Stück? Der Wert zeigt dir im Jahres-Rückblick, wie viel stärker du geworden bist.", exercise_name)}
                </p>
                <label class="field">
                    <span class="field-label">"Am Stück"</span>
                    <input class="input input-test" inputmode="numeric" pattern="[0-9]*" autofocus placeholder="z. B. 25" aria-label="Wiederholungen am Stück" prop:value=move || value.get() on:input=on_input data-testid="max-test-input" />
                </label>
                {move || {
                    let e = error.get();
                    (!e.is_empty()).then(|| view! { <p class="form-error" role="alert">{e}</p> })
                }}
                <button type="submit" class="btn btn-primary btn-block" disabled=move || busy.get() data-testid="max-test-save">
                    {move || if busy.get() { "Wird gespeichert…" } else { "Test speichern" }}
                </button>
            </form>
        </Sheet>
    }
}
