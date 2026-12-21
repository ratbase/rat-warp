//! Small styling vocabulary shared by every screen.

use std::sync::OnceLock;

use gpui::{App, Div, Hsla, IntoElement, ParentElement, Rgba, SharedString, Styled, div, px, rgb};

pub const ORANGE: u32 = 0xf6821f;
pub const AMBER: u32 = 0xffb84d;
pub const BG: u32 = 0x0e1014;
pub const SURFACE: u32 = 0x171a21;
pub const SURFACE_HOVER: u32 = 0x1f232c;
pub const SURFACE_PRESS: u32 = 0x262b36;
pub const BORDER: u32 = 0x262a34;
pub const TRACK_OFF: u32 = 0x2a2f3b;
pub const TEXT: u32 = 0xeceef3;
pub const MUTED: u32 = 0x9097a7;
pub const FAINT: u32 = 0x5d6372;
pub const RED: u32 = 0xff7b72;
pub const RED_BG: u32 = 0x2a1517;

static FONTS: OnceLock<(SharedString, SharedString)> = OnceLock::new();

const UI_FONTS: &[&str] = &["Geist", "Inter", "IBM Plex Sans", "Noto Sans", "Cantarell"];
const MONO_FONTS: &[&str] = &[
    "Geist Mono",
    "JetBrains Mono",
    "Hack",
    "DejaVu Sans Mono",
    "Noto Sans Mono",
];

/// Pick the first installed UI and mono font. Call once at startup.
pub fn init_fonts(cx: &App) {
    let installed = cx.text_system().all_font_names();
    let pick = |wanted: &[&str], fallback: &str| -> SharedString {
        wanted
            .iter()
            .find(|w| installed.iter().any(|f| f == *w))
            .copied()
            .unwrap_or(fallback)
            .to_string()
            .into()
    };
    FONTS.get_or_init(|| {
        (
            pick(UI_FONTS, ".SystemUIFont"),
            pick(MONO_FONTS, "monospace"),
        )
    });
}

pub fn ui_font() -> SharedString {
    FONTS.get().map_or(".SystemUIFont".into(), |f| f.0.clone())
}

pub fn mono_font() -> SharedString {
    FONTS.get().map_or("monospace".into(), |f| f.1.clone())
}

/// Linear blend between two RGB colors.
pub fn mix(a: u32, b: u32, t: f32) -> Hsla {
    let (a, b): (Rgba, Rgba) = (rgb(a), rgb(b));
    let l = |x: f32, y: f32| x + (y - x) * t;
    Rgba {
        r: l(a.r, b.r),
        g: l(a.g, b.g),
        b: l(a.b, b.b),
        a: 1.0,
    }
    .into()
}

/// Rounded surface with an uppercase caption.
pub fn section(title: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded_xl()
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(BORDER))
        .child(caption(title))
}

pub fn caption(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .text_xs()
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(rgb(MUTED))
        .child(text.into().to_uppercase())
}

/// Label on the left, value on the right.
pub fn row(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Div {
    row_with(label, value, ui_font())
}

/// Like [`row`], but the value uses the monospace font (IPs, keys).
pub fn mono_row(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Div {
    row_with(label, value, mono_font())
}

fn row_with(
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    font: SharedString,
) -> Div {
    div()
        .flex()
        .justify_between()
        .items_center()
        .gap_4()
        .text_sm()
        .child(div().text_color(rgb(MUTED)).child(label.into()))
        .child(
            div()
                .font_family(font)
                .text_color(rgb(TEXT))
                .overflow_hidden()
                .text_ellipsis()
                .child(value.into()),
        )
}

/// One metric tile: big number, small caption.
pub fn tile(
    label: &'static str,
    value: impl Into<SharedString>,
    sub: impl Into<SharedString>,
) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .rounded_lg()
        .bg(rgb(BG))
        .child(div().text_xs().text_color(rgb(MUTED)).child(label))
        .child(
            div()
                .text_lg()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT))
                .child(value.into()),
        )
        .child(div().text_xs().text_color(rgb(FAINT)).child(sub.into()))
}

pub fn empty(text: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .text_color(rgb(FAINT))
        .py_1()
        .child(text.into())
}

pub fn pill(text: impl Into<SharedString>, fg: u32, bg: Hsla) -> Div {
    div()
        .px_2()
        .py(px(2.))
        .rounded_full()
        .text_xs()
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(rgb(fg))
        .bg(bg)
        .child(text.into())
}

pub fn bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1000.0 && i < UNITS.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

pub fn rate(bytes_per_sec: f64) -> String {
    format!("{}/s", bytes(bytes_per_sec.max(0.0) as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(999), "999 B");
        assert_eq!(bytes(1_500), "1.5 KB");
        assert_eq!(bytes(1_515_927_423), "1.5 GB");
    }
}
