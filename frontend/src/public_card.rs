use leptos::prelude::*;

use wasm_bindgen_futures::spawn_local;
use crate::bridge;
use crate::proof_card::ProofCardView;
use crate::state::{server_base, CardSnapshot, REPO_URL};
use crate::ui::{icon, spinner, Wordmark};

/// Public verification page behind the QR code: /c/:token
#[component]
pub fn PublicCardPage(token: String) -> impl IntoView {
    let snapshot = RwSignal::new(None::<CardSnapshot>);
    let loading = RwSignal::new(true);
    let error = RwSignal::new(false);

    let tok = token.clone();
    spawn_local(async move {
        let url = format!("{}/api/public/card/{}", server_base(), crate::state::percent_encode(&tok));
        let res = bridge::http("GET", &url, &[], None, 12_000).await;
        if res.status == 404 {
            snapshot.set(None);
        } else if res.ok {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&res.text) {
                if let Some(s) = v.get("snapshot").cloned().and_then(|s| serde_json::from_value::<CardSnapshot>(s).ok()) {
                    snapshot.set(Some(s));
                }
            }
        } else if res.status != 0 || res.error != "network" {
            error.set(true);
        } else {
            error.set(true);
        }
        loading.set(false);
    });

    let content = move || {
        if loading.get() {
            return view! { <div class="public-loading">{spinner(Some("Karte wird geladen …"))}</div> }.into_any();
        }
        if let Some(snap) = snapshot.get() {
            let date = crate::card_svg::card_date_label_iso(&snap.issued_at);
            let who = match &snap.username {
                Some(u) if !u.is_empty() => format!("@{}", u),
                _ => snap.display_name.clone(),
            };
            view! {
                <div>
                    <div class="public-heading">
                        <p class="eyebrow">"Beweis-Karte · Open Push-Up"</p>
                        <h1 class="public-title">{format!("{} hält durch.", snap.display_name)}</h1>
                    </div>
                    <ProofCardView data=snap.clone() qr_data_url=None published=true />
                    <p class="card-note">
                        {format!("Ausgestellt am {} von Open Push-Up. Die Karte zeigt den Stand, den {} in der App erreicht hat.", date, who)}
                    </p>
                    <div class="glass public-proof-note">
                        <p>
                            <strong>"So funktioniert der KI-Nachweis:"</strong>
                            " Im Beweis-Modus nimmt die App pro Tag einen Clip von 4–15 Sekunden auf. Das Modell MediaPipe Pose zählt die Wiederholungen direkt auf dem Handy. Nur Zahlen, ein Hash und ein Fingerabdruck gehen an den Server – das Video bleibt auf dem Gerät."
                        </p>
                    </div>
                    <a class="btn btn-primary btn-block" href="/">"Selbst mitmachen"</a>
                    <p class="fineprint">
                        "Open Push-Up ist Open Source unter der MIT-Lizenz. "
                        <a href=REPO_URL target="_blank" rel="noreferrer noopener">"Quellcode auf GitHub " {icon("arrow-up-right", 13, 1.75)}</a>
                    </p>
                </div>
            }.into_any()
        } else {
            let msg = if error.get() {
                "Der Server antwortet gerade nicht. Versuche es später noch einmal."
            } else {
                "Diese Karte gibt es nicht oder sie wurde gelöscht."
            };
            view! {
                <div class="glass public-missing">
                    <p class="eyebrow">"Beweis-Karte"</p>
                    <h1 class="display">"Karte nicht gefunden"</h1>
                    <p class="sheet-lede">{msg}</p>
                    <a class="btn btn-glass btn-block" href="/">"Zur App"</a>
                </div>
            }.into_any()
        }
    };

    view! {
        <main class="public-page">
            <div class="public-inner">
                <header class="public-top">
                    <Wordmark />
                    <span class="quiet-tag">"Open Source"</span>
                </header>
                {content}
            </div>
        </main>
    }
}
