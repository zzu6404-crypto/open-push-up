// Proof card rendering as standalone SVG (1080 × 680); the browser bridge rasterizes it to PNG.
use base64::Engine;
use qrcodegen::{QrCode, QrCodeEcc};

use crate::bridge;
use crate::state::CardSnapshot;
use crate::util::{esc, estimate_text_width};

const CARD_W: i32 = 1080;
const CARD_H: i32 = 680;
const TEXT: &str = "#F5F6F2";
const ACCENT: &str = "#C8F560";
const MUTED: &str = "rgba(245,246,242,0.60)";
const HAIRLINE: &str = "rgba(255,255,255,0.12)";
const FONT_B64: &str = include_str!("font_b64.txt");

pub fn seal_text(data: &CardSnapshot) -> String {
    if data.verified_days > 0 {
        format!(
            "KI-geprüft · {} {}",
            data.verified_days,
            if data.verified_days == 1 { "Tag" } else { "Tage" }
        )
    } else if data.proof_mode {
        "Video-Beweis · noch offen".into()
    } else {
        "Vertrauensmodus".into()
    }
}

pub fn card_date_label_iso(issued_at: &str) -> String {
    bridge::card_date_label(issued_at)
}

/// QR code as an SVG data URL (used for the HTML preview card).
pub fn qr_svg_data_url(url: &str) -> Option<String> {
    let qr = QrCode::encode_text(url, QrCodeEcc::Medium).ok()?;
    let n = qr.size();
    let total = n + 2;
    let mut path = String::new();
    for y in 0..n {
        for x in 0..n {
            if qr.get_module(x, y) {
                path.push_str(&format!("M{} {}h1v1h-1z", x + 1, y + 1));
            }
        }
    }
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {total} {total}" shape-rendering="crispEdges"><rect width="{total}" height="{total}" fill="#f5f6f2"/><path d="{path}" fill="#0b0d0b"/></svg>"##
    );
    let b64 = base64::engine::general_purpose::STANDARD.encode(svg.as_bytes());
    Some(format!("data:image/svg+xml;base64,{}", b64))
}

fn qr_modules_svg(url: &str, x: f64, y: f64, size: f64) -> Option<String> {
    let qr = QrCode::encode_text(url, QrCodeEcc::Medium).ok()?;
    let n = qr.size();
    let total = (n + 2) as f64;
    let cell = size / total;
    let mut out = String::new();
    out.push_str(r##"<g shape-rendering="crispEdges">"##);
    for my in 0..n {
        for mx in 0..n {
            if qr.get_module(mx, my) {
                let rx = x + (mx as f64 + 1.0) * cell;
                let ry = y + (my as f64 + 1.0) * cell;
                out.push_str(&format!(
                    r##"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="#0b0d0b"/>"##,
                    rx,
                    ry,
                    cell + 0.05,
                    cell + 0.05
                ));
            }
        }
    }
    out.push_str("</g>");
    Some(out)
}

fn fit_size(text: &str, max_width: f64, start: f64, min: f64) -> f64 {
    let mut size = start;
    while size > min && estimate_text_width(text, size) > max_width {
        size -= 2.0;
    }
    size
}

fn monogram(x: f64, y: f64, size: f64) -> String {
    let s = size / 48.0;
    format!(
        r##"<g transform="translate({x} {y}) scale({s:.4})" fill="none" stroke-linecap="round"><path d="M8 38h32" stroke="{ACCENT}" stroke-width="3.2"/><circle cx="12.5" cy="19" r="3.5" fill="{TEXT}" stroke="none"/><path d="M18.5 21.5 36.5 27" stroke="{TEXT}" stroke-width="5.2"/><path d="M20.5 23.5 22.5 38" stroke="{ACCENT}" stroke-width="3.6"/></g>"##
    )
}

/// Builds the complete 1080×680 card as an SVG document with embedded Manrope font.
pub fn build_card_svg(data: &CardSnapshot, qr_url: Option<&str>) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{CARD_W}" height="{CARD_H}" viewBox="0 0 {CARD_W} {CARD_H}">"##
    ));
    s.push_str(&format!(
        r##"<defs><style>@font-face{{font-family:'ManropeCard';src:url(data:font/woff2;base64,{FONT_B64}) format('woff2');font-weight:200 800;}}text{{font-family:'ManropeCard','Manrope','Segoe UI',system-ui,sans-serif;}}</style>"##
    ));
    s.push_str(
        r##"<linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#171C14"/><stop offset="0.5" stop-color="#0D100C"/><stop offset="1" stop-color="#080A08"/></linearGradient>"##,
    );
    s.push_str(
        r##"<linearGradient id="sheen" x1="1080" y1="0" x2="620" y2="460" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#C8F560" stop-opacity="0.22"/><stop offset="1" stop-color="#C8F560" stop-opacity="0"/></linearGradient>"##,
    );
    s.push_str(
        r##"<clipPath id="card"><rect x="0" y="0" width="1080" height="680" rx="52"/></clipPath></defs>"##,
    );

    // Background + sheen + arcs, clipped to rounded corners
    s.push_str(r##"<g clip-path="url(#card)">"##);
    s.push_str(r##"<rect x="0" y="0" width="1080" height="680" fill="url(#bg)"/>"##);
    s.push_str(r##"<rect x="0" y="0" width="1080" height="680" fill="url(#sheen)"/>"##);
    s.push_str(r##"<circle cx="1120" cy="10" r="220" fill="none" stroke="rgba(200,245,96,0.22)" stroke-width="2.5"/>"##);
    s.push_str(r##"<circle cx="1120" cy="10" r="290" fill="none" stroke="rgba(245,246,242,0.10)" stroke-width="2.5"/>"##);
    s.push_str("</g>");

    // Top row
    s.push_str(&monogram(64.0, 50.0, 40.0));
    s.push_str(&format!(
        r##"<text x="118" y="72" dominant-baseline="central" font-size="24" font-weight="600" fill="{TEXT}" letter-spacing="0.5">OPEN PUSH-UP</text>"##
    ));
    s.push_str(&format!(
        r##"<text x="1016" y="72" text-anchor="end" dominant-baseline="central" font-size="20" font-weight="500" fill="{MUTED}" letter-spacing="0.5">BEWEIS-KARTE</text>"##
    ));

    // Person
    let name = if data.display_name.trim().is_empty() { "Du".to_string() } else { data.display_name.clone() };
    let name_size = fit_size(&name, 640.0, 66.0, 34.0);
    s.push_str(&format!(
        r##"<text x="64" y="180" font-size="{name_size}" font-weight="600" fill="{TEXT}">{}</text>"##,
        esc(&name)
    ));
    let handle = match &data.username {
        Some(u) if !u.is_empty() => format!("@{}", u),
        _ => "Lokal erstellt".to_string(),
    };
    s.push_str(&format!(
        r##"<text x="64" y="220" font-size="26" font-weight="500" fill="{MUTED}">{}</text>"##,
        esc(&handle)
    ));
    s.push_str(&format!(
        r##"<text x="64" y="270" font-size="24" font-weight="600" fill="{ACCENT}">{}</text>"##,
        esc(&format!("{} · {}", data.exercise, data.season))
    ));

    // QR block
    let qx = 846.0;
    let qy = 150.0;
    let qw = 170.0;
    let qh = 170.0;
    match qr_url.and_then(|u| qr_modules_svg(u, qx + 12.0, qy + 12.0, qw - 24.0)) {
        Some(modules) => {
            s.push_str(&format!(
                r##"<rect x="{qx}" y="{qy}" width="{qw}" height="{qh}" rx="26" fill="{TEXT}"/>"##
            ));
            s.push_str(&modules);
        }
        None => {
            s.push_str(&format!(
                r##"<rect x="{qx}" y="{qy}" width="{qw}" height="{qh}" rx="26" fill="rgba(255,255,255,0.05)" stroke="{HAIRLINE}" stroke-width="2"/>"##
            ));
            s.push_str(&format!(
                r##"<text x="{:.1}" y="{:.1}" text-anchor="middle" dominant-baseline="central" font-size="20" font-weight="500" fill="{MUTED}">Lokal</text>"##,
                qx + qw / 2.0,
                qy + qh / 2.0 - 14.0
            ));
            s.push_str(&format!(
                r##"<text x="{:.1}" y="{:.1}" text-anchor="middle" dominant-baseline="central" font-size="20" font-weight="500" fill="{MUTED}">erstellt</text>"##,
                qx + qw / 2.0,
                qy + qh / 2.0 + 14.0
            ));
        }
    }

    // Stats
    let stats: [(&str, String); 4] = [
        ("Wiederholungen", opu_core::format_number(data.total_reps as f64)),
        ("Tage erledigt", data.days_done.to_string()),
        ("Längste Serie", data.longest_streak.to_string()),
        ("Tage KI-belegt", data.verified_days.to_string()),
    ];
    let col_x = [64.0, 330.0, 596.0, 840.0];
    for (i, (label, value)) in stats.iter().enumerate() {
        s.push_str(&format!(
            r##"<text x="{:.0}" y="410" font-size="54" font-weight="600" fill="{TEXT}">{}</text>"##,
            col_x[i],
            esc(value)
        ));
        s.push_str(&format!(
            r##"<text x="{:.0}" y="448" font-size="21" font-weight="500" fill="{MUTED}">{}</text>"##,
            col_x[i],
            esc(label)
        ));
    }

    // Divider
    s.push_str(&format!(
        r##"<line x1="64" y1="492" x2="1016" y2="492" stroke="{HAIRLINE}" stroke-width="2"/>"##
    ));

    // Seal pill
    let verified = data.verified_days > 0;
    let seal = seal_text(data);
    let seal_w = estimate_text_width(&seal, 22.0) * 1.03 + 60.0;
    if verified {
        s.push_str(&format!(
            r##"<rect x="64" y="574" width="{seal_w:.1}" height="48" rx="24" fill="{ACCENT}"/>"##
        ));
    } else {
        s.push_str(&format!(
            r##"<rect x="64" y="574" width="{seal_w:.1}" height="48" rx="24" fill="rgba(255,255,255,0.04)" stroke="rgba(255,255,255,0.20)" stroke-width="2"/>"##
        ));
    }
    let seal_color = if verified { "#0A0C0A" } else { MUTED };
    s.push_str(&format!(
        r##"<text x="94" y="599" dominant-baseline="central" font-size="22" font-weight="600" fill="{seal_color}">{}</text>"##,
        esc(&seal)
    ));

    // Date
    s.push_str(&format!(
        r##"<text x="1016" y="599" text-anchor="end" dominant-baseline="central" font-size="21" font-weight="500" fill="{MUTED}">Stand {}</text>"##,
        esc(&card_date_label_iso(&data.issued_at))
    ));

    // Inner border
    s.push_str(r##"<rect x="2.5" y="2.5" width="1075" height="675" rx="50" fill="none" stroke="rgba(255,255,255,0.14)" stroke-width="3"/>"##);
    s.push_str("</svg>");
    s
}
