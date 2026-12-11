// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::prelude::*;
use gpui::{div, px, rgba, Div, FontWeight, SharedString};

use duodeck_core::apps;
use duodeck_core::deck::{deck_hint, DeckView, RoundButton, StripItem, Tile};
use duodeck_core::status::Tone;

use crate::keyboard::Keyboard;
use crate::render::{candidate_strip, key_element};

/// Shortens a name to what its row can show, with an ellipsis.
fn fit(name: &str, max_chars: usize) -> String {
    if name.chars().count() <= max_chars {
        return name.to_string();
    }
    let mut out: String = name.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('\u{2026}');
    out
}

fn tone_color(k: &Keyboard, tone: Tone) -> u32 {
    match tone {
        Tone::Normal => k.theme.text.to_u32_rgba(),
        Tone::Dim => k.theme.text_dim.to_u32_rgba(),
        Tone::Accent => k.theme.accent.to_u32_rgba(),
        Tone::Warn => 0xe06c75ff,
    }
}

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
    let composing = k.composing();

    // 1. Top band: candidate strip or strip items plus the mirrored bar icons.
    if composing {
        for cell in candidate_strip(k, deck.strip, k.cand_slide.hover()) {
            root = root.child(cell);
        }
    } else if k.post_space_hint() {
        // Space just committed the prediction; keep the strip as a hint
        // instead of snapping back to the bar icons.
        let strip = &deck.strip;
        root = root.child(
            div()
                .absolute()
                .left(px(strip.x + g / 2.0))
                .top(px(strip.y + g / 2.0))
                .w(px(strip.w - g))
                .h(px(strip.h - g))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(cr))
                .bg(rgba(k.theme.key_fill.to_u32_rgba()))
                .text_color(rgba(k.theme.text_dim.to_u32_rgba()))
                .text_size(px(k.small_font_px()))
                .font_family(family.clone())
                .font_weight(weight)
                .child("もう一度スペースで変換"),
        );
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
                        bg = k.theme.key_fill_pressed.to_u32_rgba();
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
                StripItem::Menu => {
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
            match item {
                StripItem::Menu => {
                    // The official Omarchy mark: glyph U+E900 of the `omarchy`
                    // icon font that Omarchy installs (the bar's menu button).
                    cell = cell
                        .font_family(SharedString::from("omarchy"))
                        .text_size(px(size * 1.15))
                        .child("\u{e900}");
                }
                StripItem::Tile => {
                    let layout = k
                        .status
                        .layout
                        .unwrap_or(duodeck_core::status::WorkspaceLayout::Tiling);
                    cell = cell.child(layout.icon());
                }
                _ => cell = cell.child(item.label()),
            }
            root = root.child(cell);
        }

        // Bar widgets mirrored from the top bar's right section.
        for (index, rect) in &deck.bar_icons {
            let Some(id) = k.bar.get(*index) else {
                continue;
            };
            let icon = k.status.icon(id);
            let color = tone_color(k, icon.tone);
            let size = k.font_px();
            let mut col = div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .text_color(rgba(color))
                .child(
                    // Fixed-height centered box: glyphs from different
                    // icon fonts sit at different offsets inside their
                    // line box, so raw text lines drift off-center.
                    div()
                        .h(px(size * 1.15))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .relative()
                                .left(px(icon.dx_em * size))
                                .text_size(px(size))
                                .line_height(px(size))
                                .child(icon.glyph),
                        ),
                );
            let sub_px = k.small_font_px() * 0.8;
            if let Some(sub) = icon.sub {
                col = col.child(
                    div()
                        .text_size(px(sub_px))
                        .line_height(px(sub_px))
                        .child(sub),
                );
            } else {
                // Reserve the sub line so glyphs without a sub sit at the
                // same height as glyphs with one.
                col = col.child(div().h(px(sub_px)));
            }
            let cell = div()
                .absolute()
                .left(px(rect.x + g / 2.0))
                .top(px(rect.y + g / 2.0))
                .w(px(rect.w - g))
                .h(px(rect.h - g))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(cr))
                .bg(rgba(k.theme.key_fill.to_u32_rgba()))
                .font_family(family.clone())
                .font_weight(weight)
                .child(col);
            root = root.child(cell);
        }
    }

    // 2. Keys view.
    for i in 0..k.keys.len() {
        root = root.child(key_element(k, i));
    }

    // 3. Trackpad surface, or the app picker that replaces it.
    let pad = &deck.pad;
    let small = k.small_font_px();
    let pad_border = k.theme.key_border.to_u32_rgba();
    let mut pad_el = div()
        .absolute()
        .left(px(pad.x))
        .top(px(pad.y))
        .w(px(pad.w))
        .h(px(pad.h))
        .rounded(px(cr * 2.0))
        .bg(rgba(k.theme.key_fill.to_u32_rgba()))
        .border_1()
        .border_color(rgba(pad_border));
    if k.picker.is_none() && deck.view == DeckView::Keys {
        pad_el = pad_el.child(
            div()
                .absolute()
                .left(px(0.))
                .top(px(pad.h * 0.22))
                .w(px(pad.w))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.))
                .text_color(rgba(k.theme.text_dim.to_u32_rgba()))
                .text_size(px(small))
                .font_family(family.clone())
                .font_weight(weight)
                .child("A Enter \u{00B7} B Backspace \u{00B7} X Tab")
                .child("Y Space \u{00B7} START Esc"),
        );
    }
    if k.picker.is_none() {
        pad_el = pad_el.child(
            div()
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
                .child(deck_hint(deck.view)),
        );
    }
    root = root.child(pad_el);

    // 4. Round buttons.
    for (btn, rect) in &deck.rounds {
        // While converting, the bar is candidates only: the top-right
        // trackpad chip used to sit on top of the last cells.
        if (composing || k.post_space_hint()) && *btn == RoundButton::ToPad {
            continue;
        }
        let fg = match btn {
            RoundButton::Keyboard | RoundButton::ToPad => k.theme.accent.to_u32_rgba(),
            _ => k.theme.text.to_u32_rgba(),
        };
        let el = div()
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .rounded_full()
            .bg(rgba(k.theme.key_fill.to_u32_rgba()))
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgba(fg))
            .text_size(px(k.font_px() * 1.25))
            .font_family(family.clone())
            .font_weight(weight)
            .child(
                div()
                    .w(px(rect.w))
                    .h(px(rect.h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .relative()
                            .left(px(btn.optical_dx_em() * k.font_px() * 1.25))
                            .text_size(px(k.font_px() * 1.25))
                            .line_height(px(k.font_px() * 1.25))
                            .child(btn.label()),
                    ),
            );
        root = root.child(el);
    }

    // 5. Picker grid: icon + name per row, a pin toggle on the right.
    for (index, rect) in &deck.app_rows {
        let Some(entry) = k.page_app(*index) else {
            continue;
        };
        let pinned = k.pinned.iter().any(|id| id == &entry.id);
        let pin_color = if pinned {
            k.theme.accent.to_u32_rgba()
        } else {
            k.theme.text_dim.to_u32_rgba()
        };
        let pin_rect = deck
            .app_pins
            .iter()
            .find(|(i, _)| i == index)
            .map(|(_, r)| *r);
        let label_size = k.small_font_px() * 1.2;
        let glyph_w = rect.h * 0.95;
        let pin_w = pin_rect.map(|p| p.w).unwrap_or(0.0);
        let avail = (rect.w - glyph_w - pin_w - 8.0).max(10.0);
        let max_chars = (avail / (label_size * 0.62)).floor().max(1.0) as usize;
        let name = fit(&entry.name, max_chars);
        let mut row = div()
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .flex()
            .items_center()
            .rounded(px(cr))
            .border_1()
            .border_color(rgba(k.theme.key_border.to_u32_rgba()))
            .bg(rgba(k.theme.key_fill_pressed.to_u32_rgba()))
            .overflow_hidden()
            .text_color(rgba(k.theme.text.to_u32_rgba()))
            .text_size(px(label_size))
            .font_family(family.clone())
            .font_weight(weight)
            .child(
                div()
                    .w(px(rect.h * 0.95))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(k.font_px() * 1.1))
                    .child(apps::glyph(entry)),
            )
            .child(
                div()
                    .flex_1()
                    .h(px(rect.h))
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .line_height(px(label_size * 1.15))
                    .child(name),
            );
        if let Some(pin) = pin_rect {
            row = row.child(
                div()
                    .w(px(pin.w))
                    .h(px(pin.h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgba(pin_color))
                    .text_size(px(k.font_px()))
                    .child("\u{f0403}"),
            );
        }
        root = root.child(row);
    }

    // Page arrows below the grid.
    if let Some((prev, next)) = &deck.pager {
        for (rect, glyph, enabled) in [
            (prev, "\u{25c0}", k.picker.unwrap_or(0) > 0),
            (
                next,
                "\u{25b6}",
                k.picker.is_some_and(|page| page + 1 < k.picker_pages()),
            ),
        ] {
            let color = if enabled {
                k.theme.text.to_u32_rgba()
            } else {
                k.theme.text_dim.to_u32_rgba()
            };
            root = root.child(
                div()
                    .absolute()
                    .left(px(rect.x))
                    .top(px(rect.y))
                    .w(px(rect.w))
                    .h(px(rect.h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(cr))
                    .bg(rgba(k.theme.key_fill_pressed.to_u32_rgba()))
                    .text_color(rgba(color))
                    .text_size(px(k.small_font_px()))
                    .font_family(family.clone())
                    .font_weight(weight)
                    .child(glyph),
            );
        }
    }

    // 6. Bottom tiles: pinned apps, then + (picker closed) or ✓ (open).
    for (tile, rect) in &deck.tiles {
        let glyph = match tile {
            Tile::App(index) => k
                .pinned
                .get(*index)
                .and_then(|id| k.app_by_id(id))
                .map(apps::glyph)
                .unwrap_or_else(|| apps::FALLBACK_GLYPH.to_string()),
            Tile::Plus | Tile::Check => tile.label().to_string(),
        };
        let fg = match tile {
            Tile::Plus | Tile::Check => k.theme.text_dim.to_u32_rgba(),
            Tile::App(_) => k.theme.text.to_u32_rgba(),
        };
        let el = div()
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(cr))
            .bg(rgba(k.theme.key_fill.to_u32_rgba()))
            .text_color(rgba(fg))
            .text_size(px(k.font_px() * 1.15))
            .font_family(family.clone())
            .font_weight(weight)
            .child(glyph);
        root = root.child(el);
    }

    // Unpin badges over the pinned tiles while the picker is open.
    for (_, rect) in &deck.unpins {
        root = root.child(
            div()
                .absolute()
                .left(px(rect.x))
                .top(px(rect.y))
                .w(px(rect.w))
                .h(px(rect.h))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(rgba(k.theme.key_toggled.to_u32_rgba()))
                .text_color(rgba(k.theme.text_dim.to_u32_rgba()))
                .text_size(px(k.small_font_px() * 0.9))
                .font_family(family.clone())
                .font_weight(weight)
                .child("\u{2715}"),
        );
    }

    root
}
