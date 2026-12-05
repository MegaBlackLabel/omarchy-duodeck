// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::prelude::*;
use gpui::{div, px, rgba, Div, FontWeight, SharedString};

use lowerdeck_core::deck::{DeckView, RoundButton, StripItem, Tile};

use crate::keyboard::Keyboard;
use crate::render::{candidate_strip, key_element};

pub fn render_deck(k: &Keyboard) -> Div {
    let mut root = div().absolute().left(px(0.)).top(px(0.)).size_full();

    let deck = match &k.deck {
        Some(d) => d,
        None => return root,
    };

    let g = k.config.gap;
    let cr = k.config.corner_radius;
    let family = SharedString::from(k.config.font_family.clone());
    let weight = FontWeight(k.config.font_weight as f32);

    // 1. Top band: candidate strip or strip items.
    if k.composing() {
        root = root.child(candidate_strip(k, deck.strip));
    } else {
        for (item, rect) in &deck.strip_items {
            let bg: u32;
            let border: Option<u32>;
            let fg: u32;
            let size: f32;
            match item {
                StripItem::Workspace(n) => {
                    if k.active_ws == Some(*n) {
                        bg = k.theme.key_toggled.to_u32_rgba();
                        border = Some(k.theme.key_toggled_border.to_u32_rgba());
                        fg = k.theme.accent.to_u32_rgba();
                    } else {
                        bg = k.theme.key_fill.to_u32_rgba();
                        border = None;
                        fg = k.theme.text_dim.to_u32_rgba();
                    }
                    size = k.font_px();
                }
                StripItem::Esc
                | StripItem::Tab
                | StripItem::CtrlC
                | StripItem::CtrlD
                | StripItem::CtrlL
                | StripItem::CtrlR
                | StripItem::Tile => {
                    bg = k.theme.key_fill.to_u32_rgba();
                    border = None;
                    fg = k.theme.text.to_u32_rgba();
                    size = k.small_font_px() * 1.15;
                }
                StripItem::Menu
                | StripItem::Display
                | StripItem::Link
                | StripItem::Bluetooth
                | StripItem::Wifi
                | StripItem::Volume
                | StripItem::Battery => {
                    bg = k.theme.key_fill.to_u32_rgba();
                    border = None;
                    fg = k.theme.text.to_u32_rgba();
                    size = k.font_px();
                }
            }

            let mut cell = div()
                .absolute()
                .left(px(rect.x + g / 2.0))
                .top(px(rect.y + g / 2.0))
                .w(px(rect.w - g))
                .h(px(rect.h - g))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(cr))
                .bg(rgba(bg))
                .text_color(rgba(fg))
                .text_size(px(size))
                .font_family(family.clone())
                .font_weight(weight);
            if let Some(b) = border {
                cell = cell.border_1().border_color(rgba(b));
            }
            cell = cell.child(item.label());
            root = root.child(cell);
        }
    }

    // 2. Keys view.
    for i in 0..k.keys.len() {
        root = root.child(key_element(k, i));
    }

    // 3. Trackpad surface.
    let pad = &deck.pad;
    let small = k.small_font_px();
    let hint_text: &'static str = match deck.view {
        DeckView::Keys => "tap to click · two fingers scroll",
        DeckView::Pad => "tap to click · two fingers scroll · two-finger tap right-clicks",
    };
    let pad_border = if k.gesture.active() {
        k.theme.accent.to_u32_rgba()
    } else {
        k.theme.key_border.to_u32_rgba()
    };
    let hint = div()
        .absolute()
        .left(px(0.))
        .top(px(pad.h - small * 2.6))
        .w(px(pad.w))
        .h(px(small * 2.0))
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgba(k.theme.text_dim.to_u32_rgba()))
        .text_size(px(small))
        .font_family(family.clone())
        .font_weight(weight)
        .child(hint_text);
    let pad_el = div()
        .absolute()
        .left(px(pad.x))
        .top(px(pad.y))
        .w(px(pad.w))
        .h(px(pad.h))
        .rounded(px(cr * 2.0))
        .bg(rgba(k.theme.key_fill.to_u32_rgba()))
        .border_1()
        .border_color(rgba(pad_border))
        .child(hint);
    root = root.child(pad_el);

    // 4. Round buttons.
    for (btn, rect) in &deck.rounds {
        let bg: u32;
        let border: Option<u32>;
        let fg: u32;
        match btn {
            RoundButton::Move if k.hold_drag => {
                bg = k.theme.key_toggled.to_u32_rgba();
                border = Some(k.theme.key_toggled_border.to_u32_rgba());
                fg = k.theme.text.to_u32_rgba();
            }
            RoundButton::Keyboard => {
                bg = k.theme.key_fill.to_u32_rgba();
                border = None;
                fg = k.theme.accent.to_u32_rgba();
            }
            _ => {
                bg = k.theme.key_fill.to_u32_rgba();
                border = None;
                fg = k.theme.text.to_u32_rgba();
            }
        }
        let mut el = div()
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .rounded_full()
            .bg(rgba(bg))
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgba(fg))
            .text_size(px(k.font_px() * 1.25))
            .font_family(family.clone())
            .font_weight(weight);
        if let Some(b) = border {
            el = el.border_1().border_color(rgba(b));
        }
        el = el.child(btn.label());
        root = root.child(el);
    }

    // 5. Tiles (Pad view).
    for (tile, rect) in &deck.tiles {
        let fg = match tile {
            Tile::Plus => k.theme.text_dim.to_u32_rgba(),
            _ => k.theme.text.to_u32_rgba(),
        };
        let el = div()
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .rounded(px(cr))
            .bg(rgba(k.theme.key_fill.to_u32_rgba()))
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgba(fg))
            .text_size(px(k.font_px() * 1.15))
            .font_family(family.clone())
            .font_weight(weight)
            .child(tile.label());
        root = root.child(el);
    }

    root
}
