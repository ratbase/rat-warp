//! Single-line text field: typing, backspace, paste, Enter to submit, Escape to clear.
//! It has no selection and no IME. That is enough for IPs, hostnames and SSIDs.

use crate::theme::*;
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, KeyDownEvent, SharedString, Window, div,
    prelude::*, px, rgb,
};

pub struct Submit(pub String);

pub struct TextInput {
    text: String,
    placeholder: SharedString,
    focus: FocusHandle,
}

impl EventEmitter<Submit> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextInput {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            text: String::new(),
            placeholder: placeholder.into(),
            focus: cx.focus_handle(),
        }
    }

    /// Emits the trimmed text and clears the field. Empty input is ignored.
    pub fn submit(&mut self, cx: &mut Context<Self>) {
        let value = self.text.trim().to_string();
        if value.is_empty() {
            return;
        }
        self.text.clear();
        cx.emit(Submit(value));
        cx.notify();
    }

    fn on_key(&mut self, ev: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let ctrl = ks.modifiers.control || ks.modifiers.platform;
        match ks.key.as_str() {
            "enter" => self.submit(cx),
            "escape" => self.text.clear(),
            "backspace" if ctrl => self.text.clear(),
            "backspace" => {
                self.text.pop();
            }
            "v" if ctrl => {
                if let Some(clip) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.text
                        .push_str(clip.lines().next().unwrap_or_default().trim());
                }
            }
            _ if !ctrl => match ks.key_char.as_deref() {
                Some(ch) if !ch.chars().any(char::is_control) => self.text.push_str(ch),
                _ => return,
            },
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        let empty = self.text.is_empty();
        let focus = self.focus.clone();

        div()
            .id("input")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_click(move |_, window, cx| window.focus(&focus, cx))
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .h(px(34.))
            .px_3()
            .rounded_lg()
            .bg(rgb(BG))
            .border_1()
            .border_color(rgb(if focused { ORANGE } else { BORDER }))
            .cursor_text()
            .text_sm()
            .font_family(mono_font())
            .overflow_hidden()
            .when(empty && !focused, |d| {
                d.child(div().text_color(rgb(FAINT)).child(self.placeholder.clone()))
            })
            .when(!empty, |d| {
                d.child(div().text_color(rgb(TEXT)).child(self.text.clone()))
            })
            .when(focused, |d| {
                d.child(div().w(px(1.5)).h(px(16.)).bg(rgb(ORANGE)))
            })
    }
}
