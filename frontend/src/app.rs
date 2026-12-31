use leptos::prelude::*;
use wasm_bindgen::closure::Closure;

use crate::bridge;
use crate::card_overlay::CardOverlay;
use crate::friends::FriendsScreen;
use crate::onboarding::Onboarding;
use crate::profile::ProfileScreen;
use crate::public_card::PublicCardPage;
use crate::state::{AppCtx, Mode, Overlay};
use crate::today::TodayScreen;
use crate::ui::{icon, spinner, toasts_view, Wordmark, Tone};
use crate::util;
use crate::wrapped::WrappedOverlay;
use crate::year::YearScreen;

fn public_token(path: &str) -> Option<String> {
    let rest = path.strip_prefix("/c/")?;
    let token = rest.trim_end_matches('/');
    if token.is_empty() || token.contains('/') {
        return None;
    }
    Some(percent_decode(token))
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

#[component]
pub fn App() -> impl IntoView {
    let path = bridge::pathname();
    if let Some(token) = public_token(&path) {
        let app = expect_context::<AppCtx>();
        return view! {
            <div>
                <PublicCardPage token=token />
                {toasts_view(app.toast)}
            </div>
        }.into_any();
    }

    let app = expect_context::<AppCtx>();

    // Boot once: load local state, exchange a pending OAuth result, restore the session.
    app.boot();

    // Native deep-link callback for OAuth (appUrlOpen).
    if bridge::is_native() {
        let cb = Closure::<dyn FnMut(String)>::new(move |json: String| {
            app.handle_native_oauth(json);
        });
        bridge::oauth_set_native_cb(&cb);
        cb.forget();
    }

    // Keep the local calendar date fresh (midnight rollover) and refresh friends.
    let tick = Closure::<dyn FnMut()>::new(move || {
        app.refresh_today();
    });
    bridge::set_ticker(&tick, 20_000);
    tick.forget();

    // Surface OAuth / boot notices as a toast once.
    Effect::new(move |_| {
        let notice = app.state.with(|s| s.pending_notice.clone());
        if let Some(n) = notice {
            app.state.update(|s| s.pending_notice = None);
            app.toast(&n, Tone::Error);
        }
    });

    let loading = Memo::new(move |_| {
        let st = app.state.get();
        st.mode == Mode::Loading && st.boot_error.is_none()
    });
    let show_onboarding = Memo::new(move |_| {
        let st = app.state.get();
        st.boot_error.is_none() && st.mode == Mode::Onboarding
    });
    let ready = Memo::new(move |_| {
        let st = app.state.get();
        st.boot_error.is_none() && matches!(st.mode, Mode::Local | Mode::Account) && st.challenge().is_some()
    });
    let boot_error = Memo::new(move |_| app.state.with(|s| s.boot_error.clone()));

    let retry_click = move |_| app.retry_boot();
    let logout_click = move |_| app.logout();

    view! {
        <div>
            {move || loading.get().then(|| view! {
                <div class="boot">
                    <Wordmark />
                    {spinner(Some("Einen Moment …"))}
                </div>
            })}

            {move || boot_error.get().map(|err| view! {
                <div class="boot-screen">
                    <div class="glass boot-card">
                        <Wordmark />
                        <h1 class="boot-title">"Server nicht erreichbar"</h1>
                        <p class="sheet-lede">{err}</p>
                        <p class="sheet-lede">
                            "Dein Konto liegt auf dem Server. Ohne Verbindung kommst du nicht an deinen Stand. Du kannst es noch einmal versuchen oder dich abmelden und lokal weitertrainieren."
                        </p>
                        <button type="button" class="btn btn-primary btn-block" on:click=retry_click data-testid="boot-retry">
                            {icon("refresh-cw", 17, 1.75)} " Erneut versuchen"
                        </button>
                        <button type="button" class="btn btn-quiet btn-block" on:click=logout_click>"Abmelden & lokal starten"</button>
                    </div>
                </div>
            })}

            {move || show_onboarding.get().then(|| view! { <Onboarding /> })}

            {move || ready.get().then(|| view! { <Shell /> })}

            {toasts_view(app.toast)}
        </div>
    }.into_any()
}

const TABS: [(&str, &str, &str); 4] = [
    ("today", "Heute", "home"),
    ("year", "Jahr", "calendar-days"),
    ("friends", "Freunde", "users"),
    ("profile", "Profil", "user"),
];

#[component]
fn Shell() -> impl IntoView {
    let app = expect_context::<AppCtx>();
    let tab = RwSignal::new("today");

    let tab_content = move || match tab.get() {
        "today" => view! { <TodayScreen /> }.into_any(),
        "year" => view! { <YearScreen /> }.into_any(),
        "friends" => view! { <FriendsScreen /> }.into_any(),
        _ => view! { <ProfileScreen /> }.into_any(),
    };

    let nav = TABS.into_iter().map(|(id, label, icon_name)| {
        let is_active = move || tab.get() == id;
        view! {
            <button
                type="button"
                class=move || if is_active() { "nav-item is-active" } else { "nav-item" }
                aria-current=move || if is_active() { Some("page") } else { None }
                on:click=move |_| {
                    tab.set(id);
                    bridge::scroll_top();
                }
                data-testid=format!("tab-{}", id)
            >
                {icon(icon_name, 21, 1.75)}
                <span>{label}</span>
            </button>
        }
    }).collect_view();

    let overlay = Memo::new(move |_| app.state.with(|s| s.overlay));
    let close_wrapped = Callback::new(move |_| app.state.update(|s| s.overlay = Overlay::None));
    let close_card = Callback::new(move |_| app.state.update(|s| s.overlay = Overlay::None));

    let _ = util::DEV_TOOLS;

    view! {
        <div class="app-shell">
            <div class="app-bg" aria-hidden="true"></div>
            <main class="app-main">{tab_content}</main>
            <nav class="bottom-nav" aria-label="Hauptnavigation">{nav}</nav>
            {move || (overlay.get() == Overlay::Wrapped).then(|| view! { <WrappedOverlay on_close=close_wrapped /> })}
            {move || (overlay.get() == Overlay::Card).then(|| view! { <CardOverlay on_close=close_card /> })}
        </div>
    }
}
