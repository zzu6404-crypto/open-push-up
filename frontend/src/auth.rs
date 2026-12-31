use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen_futures::spawn_local;

use crate::bridge;
use crate::state::{AppCtx, Providers};
use crate::ui::{icon, Sheet, Tone};

const GOOGLE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" aria-hidden="true"><path fill="#4285F4" d="M23.49 12.27c0-.79-.07-1.54-.19-2.27H12v4.51h6.47c-.29 1.48-1.14 2.73-2.4 3.58v3h3.86c2.26-2.09 3.56-5.17 3.56-8.82z"/><path fill="#34A853" d="M12 24c3.24 0 5.95-1.08 7.93-2.91l-3.86-3c-1.08.72-2.45 1.16-4.07 1.16-3.13 0-5.78-2.11-6.73-4.96H1.29v3.09C3.26 21.3 7.31 24 12 24z"/><path fill="#FBBC05" d="M5.27 14.29c-.25-.72-.38-1.49-.38-2.29s.13-1.57.38-2.29V6.62H1.29C.47 8.24 0 10.06 0 12s.47 3.76 1.29 5.38l3.98-3.09z"/><path fill="#EA4335" d="M12 4.75c1.77 0 3.35.61 4.6 1.8l3.42-3.42C17.95 1.19 15.24 0 12 0 7.31 0 3.26 2.7 1.29 6.62l3.98 3.09c.95-2.85 3.6-4.96 6.73-4.96z"/></svg>"##;

const GITHUB_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12"/></svg>"##;

pub fn provider_label(provider: &str) -> &'static str {
    match provider {
        "google" => "Google",
        "github" => "GitHub",
        _ => "Diesen Anbieter",
    }
}

/// Sign-in sheet: Google + GitHub first, e-mail form hidden behind "Mit E-Mail anmelden".
#[component]
pub fn AuthSheet(#[prop(optional)] initial_mode: Option<&'static str>, on_close: Callback<()>) -> impl IntoView {
    let app = expect_context::<AppCtx>();
    let mode = RwSignal::new(initial_mode.unwrap_or("login"));
    let show_email = RwSignal::new(false);
    let email = RwSignal::new(String::new());
    let username = RwSignal::new(String::new());
    let login = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let providers = RwSignal::new(None::<Providers>);

    // Ask the server which providers are configured (so we can explain missing ones).
    spawn_local(async move {
        if let Ok(p) = app.fetch_providers().await {
            providers.set(Some(p));
        }
    });

    let start_oauth = move |provider: &'static str| {
        if busy.get_untracked() {
            return;
        }
        error.set(String::new());
        busy.set(true);
        spawn_local(async move {
            let known = providers.get_untracked();
            let configured = match (&known, provider) {
                (Some(p), "google") => Some(p.google),
                (Some(p), "github") => Some(p.github),
                (Some(_), _) => Some(false),
                (None, _) => None,
            };
            let configured = match configured {
                Some(c) => c,
                None => match app.fetch_providers().await {
                    Ok(p) => {
                        providers.set(Some(p.clone()));
                        if provider == "google" { p.google } else { p.github }
                    }
                    Err(e) => {
                        busy.set(false);
                        error.set(e.message);
                        return;
                    }
                },
            };
            if !configured {
                busy.set(false);
                error.set(format!(
                    "{} ist auf diesem Server noch nicht eingerichtet. Nutze E-Mail oder frage den Betreiber des Servers.",
                    provider_label(provider)
                ));
                return;
            }
            let native_cb = if bridge::is_native() {
                Some(Closure::<dyn FnMut(String)>::new(move |json: String| {
                    app.handle_native_oauth(json);
                }))
            } else {
                None
            };
            app.oauth_begin(provider, native_cb).await;
            busy.set(false);
        });
    };

    let google_click = move |_| start_oauth("google");
    let github_click = move |_| start_oauth("github");

    let toggle_email = move |_| {
        error.set(String::new());
        show_email.update(|v| *v = !*v);
    };

    let switch_mode = move |_| {
        error.set(String::new());
        mode.update(|m| *m = if *m == "register" { "login" } else { "register" });
    };

    let submit = move |ev: web_sys::SubmitEvent| {
        ev.prevent_default();
        error.set(String::new());
        let m = mode.get_untracked();
        let em = email.get_untracked().trim().to_string();
        let un = username.get_untracked().trim().to_string();
        let lg = login.get_untracked().trim().to_string();
        let pw = password.get_untracked();
        if m == "register" {
            if em.is_empty() || un.is_empty() {
                error.set("Bitte E-Mail und @Name eingeben.".into());
                return;
            }
            if pw.chars().count() < 8 {
                error.set("Das Passwort braucht mindestens 8 Zeichen.".into());
                return;
            }
        } else if lg.is_empty() || pw.is_empty() {
            error.set("Bitte E-Mail oder @Name und Passwort eingeben.".into());
            return;
        }
        busy.set(true);
        spawn_local(async move {
            let res = if m == "register" {
                app.register(em, un, pw).await.map(|_| "Konto erstellt. Dein Fortschritt ist dabei.")
            } else {
                app.login(lg, pw).await.map(|_| "Angemeldet")
            };
            busy.set(false);
            match res {
                Ok(msg) => {
                    app.toast(msg, Tone::Success);
                    on_close.run(());
                }
                Err(e) => error.set(e.message),
            }
        });
    };

    let email_click = move |_| toggle_email(());
    let switch_click = move |_| switch_mode(());
    let back_click = move |_| toggle_email(());

    let email_input = move |ev: web_sys::Event| email.set(event_target_value(&ev));
    let username_input = move |ev: web_sys::Event| {
        let clean: String = event_target_value(&ev)
            .to_lowercase()
            .chars()
            .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_')
            .take(20)
            .collect();
        username.set(clean);
    };
    let login_input = move |ev: web_sys::Event| login.set(event_target_value(&ev));
    let password_input = move |ev: web_sys::Event| password.set(event_target_value(&ev));

    view! {
        <Sheet title="Anmelden".to_string() on_close=on_close>
            <div class="form-stack">
                <p class="sheet-lede">
                    "Melde dich an, um Freunde, Bestenliste und Karte zu nutzen. Dein Fortschritt von diesem Gerät wird übernommen, deine Videos bleiben auf dem Handy."
                </p>

                <div class="auth-social">
                    <button type="button" class="btn btn-social btn-google" on:click=google_click disabled=move || busy.get() data-testid="auth-google">
                        <span class="social-ico" inner_html=GOOGLE_SVG></span>
                        <span>"Mit Google anmelden"</span>
                    </button>
                    <button type="button" class="btn btn-social btn-github" on:click=github_click disabled=move || busy.get() data-testid="auth-github">
                        <span class="social-ico" inner_html=GITHUB_SVG></span>
                        <span>"Mit GitHub anmelden"</span>
                    </button>
                </div>

                {move || {
                    let e = error.get();
                    (!e.is_empty()).then(|| view! { <p class="form-error" role="alert" data-testid="auth-error">{e}</p> })
                }}

                <div class="auth-divider" aria-hidden="true"><span>"oder"</span></div>

                {move || {
                    if !show_email.get() {
                        view! {
                            <button type="button" class="btn btn-glass btn-block auth-email-toggle" on:click=email_click data-testid="auth-email-toggle">
                                <span class="social-ico">{icon("mail", 18, 1.75)}</span>
                                <span>"Mit E-Mail anmelden"</span>
                            </button>
                        }.into_any()
                    } else {
                        view! {
                            <form class="form-stack auth-email-form" on:submit=submit novalidate>
                                {move || {
                                    if mode.get() == "register" {
                                        view! {
                                            <label class="field">
                                                <span class="field-label">"E-Mail"</span>
                                                <input class="input" type="email" inputmode="email" autocomplete="email" placeholder="du@beispiel.de" prop:value=move || email.get() on:input=email_input data-testid="auth-email" />
                                            </label>
                                            <label class="field">
                                                <span class="field-label">"@Name"</span>
                                                <div class="input-wrap">
                                                    <span class="input-prefix" aria-hidden="true">"@"</span>
                                                    <input class="input input-with-prefix" autocapitalize="none" autocomplete="username" spellcheck="false" placeholder="deinname" prop:value=move || username.get() on:input=username_input data-testid="auth-username" />
                                                </div>
                                                <p class="field-hint">"3–20 Zeichen: Kleinbuchstaben, Zahlen, Unterstrich."</p>
                                            </label>
                                        }.into_any()
                                    } else {
                                        view! {
                                            <label class="field">
                                                <span class="field-label">"E-Mail oder @Name"</span>
                                                <input class="input" autocapitalize="none" autocomplete="username" spellcheck="false" placeholder="du@beispiel.de oder @deinname" prop:value=move || login.get() on:input=login_input data-testid="auth-login" />
                                            </label>
                                        }.into_any()
                                    }
                                }}
                                <label class="field">
                                    <span class="field-label">"Passwort"</span>
                                    <input class="input" type="password" autocomplete="current-password" placeholder=move || if mode.get() == "register" { "Mindestens 8 Zeichen" } else { "Dein Passwort" } prop:value=move || password.get() on:input=password_input data-testid="auth-password" />
                                </label>
                                <button type="submit" class="btn btn-primary btn-block" disabled=move || busy.get() data-testid="auth-submit">
                                    {move || if busy.get() { "Einen Moment …".to_string() } else if mode.get() == "register" { "Konto erstellen".to_string() } else { "Anmelden".to_string() }}
                                </button>
                                <button type="button" class="btn-quiet btn-block btn-small" on:click=switch_click data-testid="auth-switch">
                                    {move || if mode.get() == "register" { "Du hast schon ein Konto? Anmelden" } else { "Noch kein Konto? Erstellen" }}
                                </button>
                                <button type="button" class="btn-quiet btn-block btn-small auth-back" on:click=back_click data-testid="auth-email-hide">
                                    "Lieber mit Google oder GitHub anmelden"
                                </button>
                            </form>
                        }.into_any()
                    }
                }}

                <p class="form-foot">{move || app.state.get().friends_error.unwrap_or_else(|| "Open Source. Keine Werbung. Kein Tracking.".into())}</p>
            </div>
        </Sheet>
    }
}
