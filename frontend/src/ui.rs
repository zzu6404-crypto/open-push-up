// Small shared UI pieces: icons, mark, ring, avatar, sheet, toggle, spinner, toasts.
use leptos::prelude::*;
use wasm_bindgen::closure::Closure;

use crate::bridge;
use crate::icons;

/// Inline SVG icon from the generated Lucide set.
pub fn icon(name: &str, size: i32, stroke: f64) -> impl IntoView {
    let html = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{}</svg>"#,
        icons::icon_body(name)
    );
    view! { <span class="ico" inner_html=html></span> }
}

pub fn mark_svg(size: i32) -> impl IntoView {
    let html = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 48 48" fill="none" aria-hidden="true"><path d="M8 38h32" stroke="var(--accent)" stroke-width="3.2" stroke-linecap="round"/><circle cx="12.5" cy="19" r="3.5" fill="var(--text)"/><path d="M18.5 21.5 36.5 27" stroke="var(--text)" stroke-width="5.2" stroke-linecap="round"/><path d="M20.5 23.5 22.5 38" stroke="var(--accent)" stroke-width="3.6" stroke-linecap="round"/></svg>"#
    );
    view! { <span class="ico" inner_html=html></span> }
}

#[component]
pub fn Wordmark(#[prop(optional)] compact: bool) -> impl IntoView {
    view! {
        <span class="wordmark">
            {mark_svg(if compact { 22 } else { 26 })}
            {(!compact).then(|| view! { <span class="wordmark-text">"Open Push-Up"</span> })}
        </span>
    }
}

/// Progress ring. `value` is 0..=1.
pub fn ring(size: i32, stroke: i32, value: f64, color: Option<&str>, aria_label: &str, center: AnyView) -> AnyView {
    let r = (size as f64 - stroke as f64) / 2.0;
    let c = 2.0 * std::f64::consts::PI * r;
    let clamped = if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
    let dash = format!("{} {}", c, c);
    let offset = format!("{}", c * (1.0 - clamped));
    let transform = format!("rotate(-90 {} {})", size as f64 / 2.0, size as f64 / 2.0);
    let stroke_color = color.unwrap_or("var(--accent)");
    view! {
        <div class="ring" style=format!("width: {}px; height: {}px", size, size) role="img" aria-label=aria_label.to_string()>
            <svg width=size.to_string() height=size.to_string() viewBox=format!("0 0 {} {}", size, size) aria-hidden="true">
                <circle cx=(size as f64 / 2.0).to_string() cy=(size as f64 / 2.0).to_string() r=r.to_string() fill="none" stroke="var(--ring-track)" stroke-width=stroke.to_string() />
                <circle
                    cx=(size as f64 / 2.0).to_string()
                    cy=(size as f64 / 2.0).to_string()
                    r=r.to_string()
                    fill="none"
                    stroke=stroke_color.to_string()
                    stroke-width=stroke.to_string()
                    stroke-linecap="round"
                    stroke-dasharray=dash
                    stroke-dashoffset=offset
                    transform=transform
                    class="ring-fill"
                />
            </svg>
            <div class="ring-center">{center}</div>
        </div>
    }.into_any()
}

pub fn initials_of(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().collect();
    if parts.is_empty() {
        return "?".into();
    }
    let first = parts[0].chars().next().unwrap_or(' ');
    let second = if parts.len() > 1 { parts[parts.len() - 1].chars().next().unwrap_or(' ') } else { ' ' };
    let mut out = String::new();
    out.extend(first.to_uppercase());
    if second != ' ' {
        out.extend(second.to_uppercase());
    }
    if out.is_empty() {
        "?".into()
    } else {
        out
    }
}

pub fn tint_of(name: &str) -> usize {
    let mut sum = 0usize;
    for (i, ch) in name.chars().enumerate() {
        sum = (sum + (ch as usize) * (i + 3)) % 97;
    }
    sum % 5
}

pub fn avatar_static(name: &str, size: i32) -> impl IntoView {
    let n = name.to_string();
    view! {
        <span
            class=format!("avatar tint-{}", tint_of(name))
            style=format!("width: {}px; height: {}px; font-size: {}px", size, size, (size as f64 * 0.36).round().max(12.0) as i32)
            aria-hidden="true"
        >
            {initials_of(&n)}
        </span>
    }
}

#[component]
pub fn Sheet(
    #[prop(optional)] title: Option<String>,
    on_close: Callback<()>,
    children: Children,
) -> impl IntoView {
    let backdrop_down = move |ev: web_sys::MouseEvent| {
        let target = ev.target();
        let current = ev.current_target();
        if target.is_some() && target == current {
            on_close.run(());
        }
    };
    let close_click = move |_| on_close.run(());
    view! {
        <div class="sheet-backdrop" on:mousedown=backdrop_down>
            <div class="sheet" role="dialog" aria-modal="true" aria-label=title.clone().unwrap_or_default()>
                <div class="sheet-grab" aria-hidden="true"></div>
                <div class="sheet-head">
                    {match title.clone() {
                        Some(t) => view! { <h2 class="sheet-title">{t}</h2> }.into_any(),
                        None => view! { <span></span> }.into_any(),
                    }}
                    <button type="button" class="icon-btn" on:click=close_click aria-label="Schließen">
                        {icon("x", 20, 1.75)}
                    </button>
                </div>
                <div class="sheet-body">{children()}</div>
            </div>
        </div>
    }
}

pub fn toggle(checked: bool, on_change: impl Fn(bool) + 'static, label: &'static str) -> impl IntoView {
    view! {
        <button
            type="button"
            role="switch"
            aria-checked=checked.to_string()
            aria-label=label
            class=if checked { "toggle is-on" } else { "toggle" }
            on:click=move |_| on_change(!checked)
        >
            <span class="toggle-knob"></span>
        </button>
    }
}

pub fn spinner(label: Option<&'static str>) -> impl IntoView {
    view! {
        <div class="spinner-wrap" role="status">
            <span class="spinner" aria-hidden="true"></span>
            {label.map(|l| view! { <span>{l}</span> })}
        </div>
    }
}

// ---------- toasts ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Default,
    Success,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToastItem {
    pub id: u32,
    pub message: String,
    pub tone: Tone,
}

#[derive(Clone, Copy)]
pub struct ToastCtx {
    pub items: RwSignal<Vec<ToastItem>>,
}

impl ToastCtx {
    pub fn new() -> Self {
        ToastCtx { items: RwSignal::new(Vec::new()) }
    }

    pub fn push(&self, msg: &str, tone: Tone) {
        let items = self.items;
        let id = (bridge::now_ms() as u32).wrapping_add(items.get_untracked().len() as u32 * 7919);
        items.update(|v| {
            if v.len() >= 3 {
                v.remove(0);
            }
            v.push(ToastItem { id, message: msg.to_string(), tone });
        });
        let cb = Closure::<dyn FnMut()>::new(move || {
            items.update(|v| v.retain(|t| t.id != id));
        });
        bridge::set_timer(&cb, 3400);
        cb.forget();
    }
}

pub fn toasts_view(toast: ToastCtx) -> impl IntoView {
    view! {
        <div class="toasts" aria-live="polite" aria-atomic="false">
            <For each=move || toast.items.get() key=|t| t.id children=move |t| {
                let tone_class = match t.tone {
                    Tone::Default => "toast toast-default",
                    Tone::Success => "toast toast-success",
                    Tone::Error => "toast toast-error",
                };
                view! {
                    <div class=tone_class role="status">
                        {match t.tone {
                            Tone::Error => Some(icon("alert-circle", 16, 1.75)),
                            Tone::Success => Some(icon("check", 16, 2.0)),
                            Tone::Default => None,
                        }}
                        <span>{t.message.clone()}</span>
                    </div>
                }
            }/>
        </div>
    }
}
