//! Colors, fonts and the small UI components that all screens use.

use crate::assets::Icon;
use gpui::{
    AnyView, App, ClickEvent, Context, Div, ElementId, FontWeight, Hsla, Render, Rgba,
    SharedString, Stateful, Svg, Window, div, prelude::*, px, rgb, svg,
};

// Dark values of Cloudflare's Kumo design tokens (github.com/cloudflare/kumo),
// so Rat WARP looks like the other Cloudflare products.
pub const ORANGE: u32 = 0xf6821f; // text-kumo-brand: connected state and logo
pub const BLUE: u32 = 0x056dff; // kumo-brand: primary actions
pub const BLUE_HOVER: u32 = 0x1f7dff;
pub const BLUE_EDGE: u32 = 0x4a95ff; // light edge that lifts primary buttons
pub const AMBER: u32 = 0xff8904; // text-kumo-warning: transitions
pub const BG: u32 = 0x0a0a0a;
pub const SURFACE: u32 = 0x111111;
pub const SURFACE_HOVER: u32 = 0x1a1a1a;
pub const SURFACE_PRESS: u32 = 0x232323;
pub const BORDER: u32 = 0x1f1f1f; // hairline around panels
pub const BORDER_STRONG: u32 = 0x2e2e2e; // edge of controls
pub const BORDER_HOVER: u32 = 0x404040;
pub const TRACK_OFF: u32 = 0x2e2e2e;
pub const TEXT: u32 = 0xededed;
pub const MUTED: u32 = 0xa1a1a1;
pub const FAINT: u32 = 0x6e6e6e;
pub const RED: u32 = 0xff6467;
pub const RED_BG: u32 = 0x2a0a0b;
pub const SELECTED_BG: u32 = 0x1a1008; // orange wash behind a selected option
pub const SELECTED_EDGE: u32 = 0x5c3108;
pub const WHITE: u32 = 0xffffff;

/// Built-in fonts, see [`crate::assets::load_fonts`].
pub const UI_FONT: &str = "Geist";
pub const MONO_FONT: &str = "Geist Mono";
pub const PIXEL_FONT: &str = "Geist Pixel";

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

pub fn icon(icon: Icon, size: f32, color: u32) -> Svg {
    svg()
        .path(icon.path())
        .flex_none()
        .size(px(size))
        .text_color(rgb(color))
}

/// Icon that takes `hover` color while the pointer is over its `group` parent.
fn hover_icon(name: Icon, size: f32, color: u32, hover: u32, group: &'static str) -> Svg {
    icon(name, size, color).group_hover(group, move |s| s.text_color(rgb(hover)))
}

fn card(header: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded_xl()
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(BORDER))
        .child(header)
}

pub fn section(title: impl Into<SharedString>) -> Div {
    card(caption(title))
}

/// Section with an info tooltip next to its caption.
pub fn section_info(title: &'static str, about: impl Into<SharedString>) -> Div {
    card(
        div()
            .flex()
            .items_center()
            .gap_1p5()
            .child(caption(title))
            .child(info(SharedString::from(format!("info-{title}")), about)),
    )
}

/// Mono label in capitals behind a small square, the one pixel motif in plain text.
pub fn caption(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1p5()
        .child(div().flex_none().size(px(4.)).bg(rgb(BORDER_HOVER)))
        .font_family(MONO_FONT)
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(FAINT))
        .child(text.into().to_uppercase())
}

pub fn row(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Div {
    row_with(label, value, UI_FONT)
}

/// Like [`row`], but the value uses the monospace font (IPs, keys).
pub fn mono_row(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Div {
    row_with(label, value, MONO_FONT)
}

fn row_with(
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    font: &'static str,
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

/// Panel whose first row splits into equal columns by hairlines. Values use the mono font so
/// digits keep their width as they change. More children go below the row.
pub fn stats(items: impl IntoIterator<Item = (&'static str, String)>) -> Div {
    let columns =
        div()
            .flex()
            .children(items.into_iter().enumerate().map(|(i, (label, value))| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_3()
                    .py_3()
                    .when(i > 0, |d| d.border_l_1().border_color(rgb(BORDER)))
                    .child(caption(label))
                    .child(
                        div()
                            .font_family(MONO_FONT)
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT))
                            .text_ellipsis()
                            .child(value),
                    )
            }));
    div()
        .flex()
        .flex_col()
        .rounded_xl()
        .bg(rgb(SURFACE))
        .border_1()
        .border_color(rgb(BORDER))
        .child(columns)
}

/// Dot loader and a short message, for content that is still on its way.
pub fn loading(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_sm()
        .text_color(rgb(FAINT))
        .py_1()
        .child(crate::motion::dot_loader(FAINT))
        .child(text.into())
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

fn button_base(id: impl Into<ElementId>, enabled: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .rounded_lg()
        .border_1()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .when(enabled, |d| d.cursor_pointer())
        .when(!enabled, |d| d.opacity(0.5))
}

/// Quiet button with a hairline edge. `icon` sits before the label.
pub fn button(
    id: impl Into<ElementId>,
    icon_name: Option<Icon>,
    label: impl Into<SharedString>,
    enabled: bool,
) -> Stateful<Div> {
    button_base(id, enabled)
        .px_3()
        .bg(rgb(SURFACE))
        .border_color(rgb(BORDER_STRONG))
        .text_color(rgb(TEXT))
        .when_some(icon_name, |d, i| d.pl_2p5().child(icon(i, 14., MUTED)))
        .child(label.into())
        .when(enabled, |d| {
            d.hover(|s| s.bg(rgb(SURFACE_HOVER)).border_color(rgb(BORDER_HOVER)))
                .active(|s| s.bg(rgb(SURFACE_PRESS)))
        })
}

/// Filled blue call to action, one per step or screen. A disabled one counts as busy and
/// shows the dot loader.
pub fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    enabled: bool,
) -> Stateful<Div> {
    button_base(id, enabled)
        .px_4()
        .gap_2()
        .bg(rgb(BLUE))
        .border_color(rgb(BLUE_EDGE))
        .text_color(rgb(WHITE))
        .shadow_sm()
        .when(!enabled, |d| d.child(crate::motion::dot_loader(WHITE)))
        .child(label.into())
        .when(enabled, |d| {
            d.hover(|s| s.bg(rgb(BLUE_HOVER)))
                .active(|s| s.opacity(0.8))
        })
}

/// Square button that shows only an icon. `label` is its tooltip.
pub fn icon_button(
    id: impl Into<ElementId>,
    icon_name: Icon,
    label: &'static str,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_lg()
        .cursor_pointer()
        .group("icon-button")
        .hover(|s| s.bg(rgb(SURFACE_HOVER)))
        .active(|s| s.bg(rgb(SURFACE_PRESS)))
        .tooltip(tip(label))
        .child(hover_icon(icon_name, 16., MUTED, TEXT, "icon-button"))
}

pub fn code_block(text: &str) -> Div {
    div()
        .p_3()
        .rounded_lg()
        .bg(rgb(BG))
        .border_1()
        .border_color(rgb(BORDER))
        .font_family(MONO_FONT)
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
        .p(px(3.))
        .gap(px(3.))
        .rounded_lg()
        .bg(rgb(BG))
        .border_1()
        .border_color(rgb(BORDER))
        .when(!enabled, |d| d.opacity(0.4))
        .children(options.iter().map(|&(value, label)| {
            let active = current == value;
            div()
                .id(SharedString::from(format!("{id}-{value}")))
                .flex_1()
                .flex()
                .justify_center()
                .py(px(5.))
                .rounded_md()
                .border_1()
                .text_sm()
                .when(active, |d| {
                    d.bg(rgb(SURFACE_PRESS))
                        .border_color(rgb(BORDER_STRONG))
                        .text_color(rgb(TEXT))
                        .font_weight(FontWeight::MEDIUM)
                })
                .when(!active, |d| {
                    d.border_color(gpui::transparent_black())
                        .text_color(rgb(MUTED))
                })
                .when(!active && enabled, |d| {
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
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let track = div()
        .w(px(32.))
        .h(px(18.))
        .p(px(2.))
        .rounded_full()
        .flex()
        .when(on, |d| d.justify_end())
        .bg(rgb(if on { ORANGE } else { TRACK_OFF }))
        .child(div().size(px(14.)).rounded_full().bg(rgb(WHITE)));
    div()
        .id(id)
        .flex()
        .justify_between()
        .items_center()
        .text_sm()
        .cursor_pointer()
        .on_click(on_toggle)
        .child(label)
        .child(track)
}

fn remove_button(
    id: SharedString,
    on_remove: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .size(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .group("remove")
        .hover(|s| s.bg(rgb(RED_BG)))
        .on_click(on_remove)
        .child(hover_icon(Icon::Close, 12., FAINT, RED, "remove"))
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
        .pt_3()
        .border_t_1()
        .border_color(rgb(BORDER))
        .text_sm()
        .child(
            div()
                .flex_1()
                .font_family(MONO_FONT)
                .child(value.to_string()),
        )
        .child(div().text_color(rgb(FAINT)).child(description.to_string()))
        .child(remove_button(format!("rm-{value}").into(), on_remove))
}

pub fn chip(
    value: &str,
    on_remove: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_1()
        .pl_2p5()
        .pr_0p5()
        .py_0p5()
        .rounded_md()
        .bg(rgb(BG))
        .border_1()
        .border_color(rgb(BORDER_STRONG))
        .text_xs()
        .font_family(MONO_FONT)
        .text_color(rgb(MUTED))
        .child(value.to_string())
        .child(remove_button(format!("rm-{value}").into(), on_remove))
}

struct Tip(SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(280.))
            .px_2p5()
            .py_1p5()
            .rounded_md()
            .bg(rgb(SURFACE_HOVER))
            .border_1()
            .border_color(rgb(BORDER_STRONG))
            .shadow_lg()
            .font_family(UI_FONT)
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

/// Small info icon that explains something on hover.
pub fn info(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .group("info")
        .tooltip(tip(text))
        .child(hover_icon(Icon::Info, 13., FAINT, TEXT, "info"))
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
