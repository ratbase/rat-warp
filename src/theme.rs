//! Colors, fonts and the small component kit shared by every screen.

use std::sync::OnceLock;

use gpui::{
    AnyView, App, ClickEvent, Context, Div, ElementId, Hsla, Render, Rgba, SharedString, Stateful,
    Window, div, prelude::*, px, rgb,
};

// Dark values of Cloudflare's Kumo design tokens (github.com/cloudflare/kumo),
// so rat-warp looks like the rest of Cloudflare's products.
pub const ORANGE: u32 = 0xf6821f; // text-kumo-brand: connected state and logo
pub const BLUE: u32 = 0x056dff; // kumo-brand: primary actions
pub const AMBER: u32 = 0xff8904; // text-kumo-warning: transitions, managed notices
pub const AMBER_TINT: u32 = 0x2b1a06; // kumo-warning-tint, darkened for long text
pub const BG: u32 = 0x0b0b0b; // kumo-recessed
pub const SURFACE: u32 = 0x141414; // kumo-base, lifted slightly to read without rings
pub const SURFACE_HOVER: u32 = 0x262626; // kumo-fill
pub const SURFACE_PRESS: u32 = 0x333333; // between kumo-fill and kumo-interact
pub const BORDER: u32 = 0x262626; // kumo-hairline
pub const TRACK_OFF: u32 = 0x404040; // kumo-interact
pub const TEXT: u32 = 0xf5f5f5; // text-kumo-default
pub const MUTED: u32 = 0xa1a1a1; // text-kumo-subtle
pub const FAINT: u32 = 0x737373; // text-kumo-placeholder
pub const RED: u32 = 0xff6467; // text-kumo-danger
pub const RED_BG: u32 = 0x2a0a0b; // kumo-danger-tint, darkened for long text
pub const SELECTED_BG: u32 = 0x1f1206; // orange wash behind the selected mode
pub const WHITE: u32 = 0xffffff;

static FONTS: OnceLock<(SharedString, SharedString)> = OnceLock::new();

const UI_FONTS: &[&str] = &["Geist", "Inter", "IBM Plex Sans", "Noto Sans", "Cantarell"];
const MONO_FONTS: &[&str] = &[
    "Geist Mono",
    "JetBrains Mono",
    "Hack",
    "DejaVu Sans Mono",
    "Noto Sans Mono",
];

/// Picks the first installed UI and mono font. Call once at startup.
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

type Handler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    enabled: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .px_3()
        .h(px(34.))
        .flex()
        .items_center()
        .rounded_lg()
        .text_sm()
        .font_weight(gpui::FontWeight::MEDIUM)
        .bg(rgb(SURFACE_PRESS))
        .border_1()
        .border_color(rgb(BORDER))
        .when(enabled, |d| {
            d.cursor_pointer()
                .hover(|s| s.bg(rgb(SURFACE_HOVER)).border_color(rgb(FAINT)))
                .active(|s| s.bg(rgb(BG)))
        })
        .when(!enabled, |d| d.opacity(0.5))
        .child(label.into())
}

/// Filled orange call to action, one per step or screen.
pub fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    enabled: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .px_4()
        .h(px(34.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_lg()
        .text_sm()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .bg(rgb(BLUE))
        .text_color(rgb(WHITE))
        .when(enabled, |d| {
            d.cursor_pointer()
                .hover(|s| s.opacity(0.9))
                .active(|s| s.opacity(0.75))
        })
        .when(!enabled, |d| d.opacity(0.5))
        .child(label.into())
}

pub fn code_block(text: &str) -> Div {
    div()
        .p_3()
        .rounded_lg()
        .bg(rgb(BG))
        .border_1()
        .border_color(rgb(BORDER))
        .font_family(mono_font())
        .text_xs()
        .text_color(rgb(MUTED))
        .children(text.lines().map(|l| div().child(l.to_string())))
}

pub fn link(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .text_sm()
        .text_color(rgb(ORANGE))
        .cursor_pointer()
        .hover(|s| s.opacity(0.8))
        .child(label.into())
}

/// Amber callout for "managed by your organization" style explanations.
pub fn notice(text: impl Into<SharedString>) -> Div {
    div()
        .p_3()
        .rounded_lg()
        .bg(rgb(AMBER_TINT))
        .text_sm()
        .text_color(rgb(AMBER))
        .child(text.into())
}

/// Row of mutually exclusive options. `on_pick` builds the click handler for a value.
pub fn segmented<H>(
    id: &'static str,
    options: &[(&'static str, &'static str)],
    current: &str,
    enabled: bool,
    on_pick: impl Fn(&'static str) -> H,
) -> Div
where
    H: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    div()
        .flex()
        .p_1()
        .gap_1()
        .rounded_lg()
        .bg(rgb(BG))
        .when(!enabled, |d| d.opacity(0.5))
        .children(options.iter().map(|&(value, label)| {
            let active = current == value;
            div()
                .id(SharedString::from(format!("{id}-{value}")))
                .flex_1()
                .flex()
                .justify_center()
                .py_1()
                .rounded_md()
                .text_sm()
                .when(active, |d| d.bg(rgb(SURFACE_PRESS)).text_color(rgb(TEXT)))
                .when(!active, |d| d.text_color(rgb(MUTED)))
                .when(enabled && !active, |d| {
                    d.cursor_pointer()
                        .hover(|s| s.text_color(rgb(TEXT)))
                        .on_click(on_pick(value))
                })
                .child(label)
        }))
}

pub fn toggle_row(
    id: &'static str,
    label: &'static str,
    on: bool,
    enabled: bool,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let track = div()
        .w(px(34.))
        .h(px(20.))
        .p(px(2.))
        .rounded_full()
        .flex()
        .when(on, |d| d.justify_end())
        .bg(rgb(if on { ORANGE } else { TRACK_OFF }))
        .child(div().size(px(16.)).rounded_full().bg(rgb(WHITE)));
    div()
        .id(id)
        .flex()
        .justify_between()
        .items_center()
        .text_sm()
        .when(!enabled, |d| d.opacity(0.5))
        .when(enabled, |d| d.cursor_pointer().on_click(on_toggle))
        .child(label)
        .child(track)
}

fn remove_button(id: SharedString, on_remove: Handler) -> impl IntoElement {
    div()
        .id(id)
        .px_1()
        .rounded_sm()
        .text_color(rgb(FAINT))
        .cursor_pointer()
        .hover(|s| s.text_color(rgb(RED)).bg(rgb(RED_BG)))
        .on_click(on_remove)
        .child("✕")
}

pub fn removable_row(
    value: &str,
    description: &str,
    on_remove: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_3()
        .text_sm()
        .child(
            div()
                .flex_1()
                .font_family(mono_font())
                .child(value.to_string()),
        )
        .child(div().text_color(rgb(FAINT)).child(description.to_string()))
        .child(remove_button(
            format!("rm-{value}").into(),
            Box::new(on_remove),
        ))
}

pub fn chip(
    value: &str,
    on_remove: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_1()
        .pl_2()
        .pr_1()
        .py(px(2.))
        .rounded_full()
        .bg(rgb(BG))
        .text_xs()
        .font_family(mono_font())
        .text_color(rgb(MUTED))
        .child(value.to_string())
        .child(remove_button(
            format!("rm-{value}").into(),
            Box::new(on_remove),
        ))
}

struct Tip(SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(280.))
            .px_3()
            .py_2()
            .rounded_lg()
            .bg(rgb(SURFACE_PRESS))
            .border_1()
            .border_color(rgb(BORDER))
            .shadow_md()
            .font_family(ui_font())
            .text_xs()
            .text_color(rgb(TEXT))
            .child(self.0.clone())
    }
}

/// Tooltip builder for `.tooltip(...)`.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}

/// Small "i" badge that explains something on hover.
pub fn info(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(16.))
        .flex_none()
        .rounded_full()
        .border_1()
        .border_color(rgb(FAINT))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(10.))
        .text_color(rgb(MUTED))
        .cursor_default()
        .hover(|s| s.border_color(rgb(MUTED)).text_color(rgb(TEXT)))
        .tooltip(tip(text))
        .child("i")
}

/// Section whose caption carries an info tooltip instead of an inline subtitle.
pub fn section_info(title: &'static str, about: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded_xl()
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(BORDER))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(caption(title))
                .child(info(SharedString::from(format!("info-{title}")), about)),
        )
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
