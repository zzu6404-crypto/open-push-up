use leptos::prelude::*;

use wasm_bindgen_futures::spawn_local;
use crate::bridge;
use crate::card_svg::{build_card_svg, qr_svg_data_url};
use crate::proof_card::ProofCardView;
use crate::state::{server_base, AppCtx, CardSnapshot, Mode};
use crate::ui::{icon, spinner, Tone};

#[component]
pub fn CardOverlay(on_close: Callback<()>) -> impl IntoView {
    let app = expect_context::<AppCtx>();
    let data = RwSignal::new(None::<CardSnapshot>);
    let qr = RwSignal::new(None::<String>);
    let qr_url = RwSignal::new(None::<String>);
    let loading = RwSignal::new(true);
    let notice = RwSignal::new(None::<String>);
    let png_ready = RwSignal::new(false);
    let img_error = RwSignal::new(None::<String>);
    let sharing = RwSignal::new(false);
    let reload_key = RwSignal::new(0i32);

    bridge::set_body_overflow("hidden");
    on_cleanup(move || bridge::set_body_overflow(""));
    let _ = on_close;

    let render_png = move |snapshot: CardSnapshot, url: Option<String>| {
        png_ready.set(false);
        img_error.set(None);
        spawn_local(async move {
            let svg = build_card_svg(&snapshot, url.as_deref());
            match bridge::wait(bridge::card_render(&svg)).await {
                Ok(v) if v.as_bool().unwrap_or(false) => png_ready.set(true),
                _ => img_error.set(Some("Das Bild konnte nicht erstellt werden.".into())),
            }
        });
    };

    Effect::new(move |_| {
        reload_key.get();
        loading.set(true);
        notice.set(None);
        qr.set(None);
        qr_url.set(None);
        data.set(None);
        png_ready.set(false);
        img_error.set(None);
        spawn_local(async move {
            let local = app.local_snapshot();
            let st = app.state.get_untracked();
            if st.mode == Mode::Account {
                match app.publish_card().await {
                    Ok(res) => {
                        let url = format!("{}{}", server_base(), res.path);
                        let snapshot = res.snapshot.clone();
                        data.set(Some(res.snapshot));
                        qr_url.set(Some(url.clone()));
                        qr.set(qr_svg_data_url(&url));
                        render_png(snapshot, Some(url));
                    }
                    Err(e) => {
                        if let Some(local) = local {
                            let mut snap = local;
                            snap.username = st.user().map(|u| u.username);
                            data.set(Some(snap.clone()));
                            notice.set(Some("Die Prüfseite ist gerade nicht erreichbar. Die Karte wird ohne QR-Code erstellt.".into()));
                            render_png(snap, None);
                        } else {
                            notice.set(Some(e.message));
                        }
                    }
                }
            } else if let Some(local) = local {
                data.set(Some(local.clone()));
                render_png(local, None);
            } else {
                notice.set(Some("Keine Challenge gefunden.".into()));
            }
            loading.set(false);
        });
    });

    let filename = move || format!("open-push-up-karte-{}.png", app.today());

    let share_click = move |_| {
        if !png_ready.get_untracked() {
            app.toast("Die Karte wird noch vorbereitet.", Tone::Default);
            return;
        }
        if sharing.get_untracked() {
            return;
        }
        sharing.set(true);
        let fname = filename();
        spawn_local(async move {
            let result = bridge::wait(bridge::card_share(&fname)).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
            if result == "downloaded" {
                app.toast("Karte gespeichert", Tone::Success);
            } else if result == "none" {
                app.toast("Die Karte wird noch vorbereitet.", Tone::Default);
            }
            sharing.set(false);
        });
    };

    let download_click = move |_| {
        if png_ready.get_untracked() {
            let fname = filename();
            if bridge::card_download(&fname) {
                app.toast("Karte gespeichert", Tone::Success);
            }
        }
    };

    let close_click = move |_| on_close.run(());
    let retry_click = move |_| reload_key.update(|k| *k += 1);

    let body = move || {
        if loading.get() {
            view! {
                <div class="glass card-loading">{spinner(Some("Karte wird ausgestellt …"))}</div>
            }.into_any()
        } else if let Some(snapshot) = data.get() {
            let has_qr = qr.get();
            let qr_url_now = qr_url.get();
            let handle = snapshot.username.clone();
            view! {
                <div>
                    <ProofCardView data=snapshot.clone() qr_data_url=has_qr />
                    {match qr_url_now {
                        Some(url) => view! {
                            <p class="card-note">
                                "Der QR-Code führt auf die Prüfseite. Freunde ohne App sehen deinen Stand:"
                                <span class="card-url">{url}</span>
                            </p>
                        }.into_any(),
                        None => view! {
                            <p class="card-note">
                                {if handle.is_some() {
                                    "Diese Karte gilt nur auf diesem Gerät, weil die Prüfseite nicht erreichbar ist."
                                } else {
                                    "Ohne Konto bleibt die Karte lokal. Mit Konto bekommt sie einen QR-Code zur Prüfseite."
                                }}
                            </p>
                        }.into_any(),
                    }}
                    {move || notice.get().map(|n| view! { <p class="card-notice" role="status">{n}</p> })}
                    {move || img_error.get().map(|n| view! { <p class="form-error" role="alert">{n}</p> })}
                    <div class="card-actions">
                        <button type="button" class="btn btn-primary btn-block" on:click=share_click disabled=move || !png_ready.get() || sharing.get() data-testid="card-share">
                            {icon("share-2", 18, 1.75)}
                            {move || if sharing.get() { " Einen Moment …" } else { " Teilen" }}
                        </button>
                        {(!bridge::is_native()).then(|| view! {
                            <button type="button" class="btn btn-glass btn-block" on:click=download_click disabled=move || !png_ready.get() data-testid="card-download">
                                {icon("download", 18, 1.75)} " Als Bild speichern"
                            </button>
                        })}
                    </div>
                    {move || (!png_ready.get() && img_error.get().is_none()).then(|| view! {
                        <p class="fineprint">"Bild wird vorbereitet …"</p>
                    })}
                    <p class="fineprint">"Auf der Karte stehen nur dein Name, Zahlen und der KI-Nachweis. Keine Videos, keine E-Mail."</p>
                </div>
            }.into_any()
        } else {
            view! {
                <div class="glass card-loading">
                    <p class="sheet-lede">{notice.get().unwrap_or_else(|| "Karte konnte nicht erstellt werden.".to_string())}</p>
                    <button type="button" class="btn btn-glass" on:click=retry_click>
                        {icon("refresh-cw", 16, 1.75)} " Erneut versuchen"
                    </button>
                </div>
            }.into_any()
        }
    };

    view! {
        <div class="overlay card-overlay" role="dialog" aria-modal="true" aria-label="Beweis-Karte">
            <div class="overlay-inner">
                <header class="overlay-top">
                    <div>
                        <p class="eyebrow">"Zum Teilen"</p>
                        <h2 class="overlay-title">"Beweis-Karte"</h2>
                    </div>
                    <button type="button" class="icon-btn" on:click=close_click aria-label="Karte schließen" data-testid="card-overlay-close">
                        {icon("x", 20, 1.75)}
                    </button>
                </header>
                <div class="overlay-body">{body}</div>
            </div>
        </div>
    }
}
