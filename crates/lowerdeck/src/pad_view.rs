// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::prelude::*;
use gpui::{div, px, rgba, Div, FontWeight, SharedString};

use lowerdeck_core::trackpad::{pad_layout, PadButton};

use crate::keyboard::{Keyboard, Mode};
use crate::pad::toggle_rect;

pub fn toggle_button(k: &Keyboard, width: f32) -> Div {
    let bar_h = k.config.candidate_bar_height;
    let gap = k.config.gap;
    let r = toggle_rect(width, bar_h);

    let label = match k.mode {
        Mode::Keys => "\u{f25a} Pad",
        Mode::Pad => "\u{f11c} Keys",
    };

    div()
        .absolute()
        .left(px(r.x + gap / 2.0))
        .top(px(r.y + gap / 2.0))
        .w(px((r.w - gap).max(0.0)))
        .h(px((r.h - gap).max(0.0)))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(k.config.corner_radius))
        .border_1()
        .border_color(rgba(k.theme.key_border.to_u32_rgba()))
        .bg(rgba(k.theme.key_fill.to_u32_rgba()))
        .text_color(rgba(k.theme.text.to_u32_rgba()))
        .text_size(px(k.config.small_font_size))
        .font_family(SharedString::from(k.config.font_family.clone()))
        .font_weight(FontWeight(k.config.font_weight as f32))
        .child(label)
}

pub fn pad_body(k: &Keyboard, width: f32) -> Div {
    let bar_h = k.config.candidate_bar_height;
    let gap = k.config.gap;
    let layout = pad_layout(width, k.config.height, bar_h);

    // 1. Bar status: "Trackpad".
    let status = div()
        .absolute()
        .left(px(0.0))
        .top(px(0.0))
        .w(px((width - 84.0).max(0.0)))
        .h(px(bar_h))
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgba(k.theme.text_dim.to_u32_rgba()))
        .text_size(px(k.config.small_font_size))
        .font_family(SharedString::from(k.config.font_family.clone()))
        .font_weight(FontWeight(k.config.font_weight as f32))
        .child("Trackpad");

    // 2. The trackpad surface.
    let s = layout.surface;
    let surface_border = if k.gesture.active() {
        k.theme.accent.to_u32_rgba()
    } else {
        k.theme.key_border.to_u32_rgba()
    };
    let surface = div()
        .absolute()
        .left(px(s.x + gap / 2.0))
        .top(px(s.y + gap / 2.0))
        .w(px((s.w - gap).max(0.0)))
        .h(px((s.h - gap).max(0.0)))
        .rounded(px(k.config.corner_radius * 2.0))
        .border_1()
        .border_color(rgba(surface_border))
        .bg(rgba(k.theme.key_fill.to_u32_rgba()))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .text_color(rgba(k.theme.text_dim.to_u32_rgba()))
        .text_size(px(k.config.small_font_size))
        .font_family(SharedString::from(k.config.font_family.clone()))
        .font_weight(FontWeight(k.config.font_weight as f32))
        .child(
            "1 finger: move \u{00b7} tap: click \u{00b7} 2 fingers: scroll / right-click",
        );

    let mut container = div()
        .absolute()
        .left(px(0.0))
        .top(px(0.0))
        .w(px(width))
        .h(px(k.config.height))
        .child(status)
        .child(surface);

    // 3. On-surface buttons rendered like keyboard keys.
    for (btn, rect) in &layout.buttons {
        let held = k.pad_held.contains(btn);
        let fill = if held {
            k.theme.key_fill_pressed.to_u32_rgba()
        } else {
            k.theme.key_fill.to_u32_rgba()
        };
        let border = k.theme.key_border.to_u32_rgba();

        let (label, size) = match btn {
            PadButton::Left => ("Left", k.config.small_font_size + 2.0),
            PadButton::Middle => ("Middle", k.config.small_font_size + 2.0),
            PadButton::Right => ("Right", k.config.small_font_size + 2.0),
            PadButton::Keyboard => ("\u{f11c}", k.config.font_size),
        };

        let cell = div()
            .absolute()
            .left(px(rect.x + gap / 2.0))
            .top(px(rect.y + gap / 2.0))
            .w(px((rect.w - gap).max(0.0)))
            .h(px((rect.h - gap).max(0.0)))
            .rounded(px(k.config.corner_radius))
            .border_1()
            .border_color(rgba(border))
            .bg(rgba(fill))
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgba(k.theme.text.to_u32_rgba()))
            .text_size(px(size))
            .font_family(SharedString::from(k.config.font_family.clone()))
            .font_weight(FontWeight(k.config.font_weight as f32))
            .child(label);

        container = container.child(cell);
    }

    container
}
