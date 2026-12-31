// HTML preview of the proof card. Mirrors the SVG/PNG card in card_svg.rs.
use leptos::prelude::*;

use crate::card_svg::{card_date_label_iso, seal_text};
use crate::state::CardSnapshot;
use crate::ui::{icon, mark_svg};
use opu_core::format_number;

#[component]
pub fn ProofCardView(data: CardSnapshot, qr_data_url: Option<String>, #[prop(optional)] published: bool) -> impl IntoView {
    let verified = data.verified_days > 0;
    let seal = seal_text(&data);
    let seal_class = if verified { "pcard-seal is-verified" } else { "pcard-seal" };
    let handle = match &data.username {
        Some(u) if !u.is_empty() => format!("@{}", u),
        _ => "Lokal erstellt".to_string(),
    };
    let date_label = card_date_label_iso(&data.issued_at);
    let name = if data.display_name.is_empty() { "Du".to_string() } else { data.display_name.clone() };

    view! {
        <div class="pcard" data-testid="proof-card-preview">
            <div class="pcard-sheen" aria-hidden="true"></div>
            <div class="pcard-arcs" aria-hidden="true"></div>

            <div class="pcard-top">
                <span class="pcard-brand">{mark_svg(16)} " OPEN PUSH-UP"</span>
                <span class="pcard-kind">"BEWEIS-KARTE"</span>
            </div>

            <div class="pcard-main">
                <div class="pcard-person">
                    <div class="pcard-name">{name}</div>
                    <div class="pcard-handle">{handle}</div>
                    <div class="pcard-ex">{format!("{} · {}", data.exercise, data.season)}</div>
                </div>
                <div class="pcard-qr">
                    {match qr_data_url {
                        Some(u) => view! { <img src=u alt="QR-Code zur Prüfseite" /> }.into_any(),
                        None if published => view! {
                            <span class="pcard-qr-seal" aria-label="Auf der Prüfseite ausgestellt">{icon("shield-check", 28, 1.75)}</span>
                        }.into_any(),
                        None => view! { <span class="pcard-qr-none">"Lokal"<br />"erstellt"</span> }.into_any(),
                    }}
                </div>
            </div>

            <div class="pcard-stats">
                <div><span class="pcard-stat-num">{format_number(data.total_reps as f64)}</span><span class="pcard-stat-label">"Wiederholungen"</span></div>
                <div><span class="pcard-stat-num">{data.days_done.to_string()}</span><span class="pcard-stat-label">"Tage erledigt"</span></div>
                <div><span class="pcard-stat-num">{data.longest_streak.to_string()}</span><span class="pcard-stat-label">"Längste Serie"</span></div>
                <div><span class="pcard-stat-num">{data.verified_days.to_string()}</span><span class="pcard-stat-label">"Tage KI-belegt"</span></div>
            </div>

            <div class="pcard-bottom">
                <span class=seal_class>
                    {verified.then(|| icon("shield-check", 12, 2.25))}
                    {seal}
                </span>
                <span class="pcard-date">{format!("Stand {}", date_label)}</span>
            </div>
        </div>
    }
}
