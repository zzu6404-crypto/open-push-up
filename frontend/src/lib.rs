// Open Push-Up — web app in Rust (Leptos 0.8 CSR, compiled to WebAssembly).
mod app;
mod auth;
mod bridge;
mod card_overlay;
mod card_svg;
mod friends;
mod icons;
mod max_test;
mod onboarding;
mod profile;
mod proof;
mod proof_card;
mod proof_sheet;
mod public_card;
mod reps;
mod state;
mod today;
mod ui;
mod util;
mod wrapped;
mod year;

use leptos::prelude::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn start() {
    util::init_dev_date();
    leptos::mount::mount_to_body(|| {
        let ctx = state::AppCtx::new();
        provide_context(ctx);
        view! { <app::App /> }
    });
}
