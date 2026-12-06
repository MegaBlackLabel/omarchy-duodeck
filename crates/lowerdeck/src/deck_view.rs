// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::prelude::*;
use gpui::{div, px, rgba, Div, FontWeight, SharedString};

use lowerdeck_core::deck::{deck_hint, RoundButton, StripItem, Tile};
use lowerdeck_core::status::Tone;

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
            let mut fg: u32;
            let size: f32;
            match item {
                StripItem::Workspace(n) => {
                    if k.active_ws == Some(*n) {
                        bg = k.theme.key_toggled.to_u32_rgba();
                        border = Some(k.theme.key_toggled_border.to_u32_rgba());
                        fg = k.theme.accent.to_u32_rgba();
                    } else {
                        bg = k.theme.key_fill.to_u32_rgba();
                        border = Some(k.theme.key_border.to_u32_rgba());
                        fg = k.theme.text.to_u32_rgba();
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
            match k.status.icon(*item) {
                Some(icon) => {
                    fg = match icon.tone {
                        Tone::Normal => k.theme.text.to_u32_rgba(),
                        Tone::Dim => k.theme.text_dim.to_u32_rgba(),
                        Tone::Accent => k.theme.accent.to_u32_rgba(),
                        Tone::Warn => 0xe06c75ff,
                    };
                    let mut col = div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .text_color(rgba(fg))
                        .child(div().text_size(px(size)).line_height(px(size * 1.15)).child(icon.glyph));
                    if let Some(sub) = icon.sub {
                        let sub_px = k.small_font_px() * 0.8;
                        col = col.child(div().text_size(px(sub_px)).line_height(px(sub_px * 1.1)).child(sub));
                    }
                    cell = cell.child(col);
                }
                None if matches!(item, StripItem::Menu) => {
                    // The official Omarchy mark: glyph U+E900 of the `omarchy`
                    // icon font that Omarchy installs (the bar's menu button).
                    cell = cell
                        .font_family(SharedString::from("omarchy"))
                        .text_size(px(size * 1.15))
                        .child("\u{e900}");
                }
                None if matches!(item, StripItem::Tile) => {
                    let label = k
                        .status
                        .layout
                        .map(|layout| layout.label())
                        .unwrap_or("tile");
                    cell = cell.child(label);
                }
                None => cell = cell.child(item.label()),
            }
            let _ = &mut fg;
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
    let hint_text = deck_hint(deck.view);
    let pad_border = k.theme.key_border.to_u32_rgba();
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
            RoundButton::Keyboard | RoundButton::ToPad => {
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
