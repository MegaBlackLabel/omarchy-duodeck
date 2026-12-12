// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::prelude::*;
use gpui::{div, px, rgba, Div, FontWeight, SharedString};

use duodeck_core::apps;
use duodeck_core::deck::{deck_hint, DeckView, RoundButton, StripItem, Tile};
use duodeck_core::status::Tone;

use crate::keyboard::Keyboard;
use crate::render::{candidate_strip, key_element};
use gpui_kit::component::Sizable as _;

fn tone_color(k: &Keyboard, tone: Tone) -> u32 {
    match tone {
        Tone::Normal => k.theme.text.to_u32_rgba(),
        Tone::Dim => k.theme.text_dim.to_u32_rgba(),
        Tone::Accent => k.theme.accent.to_u32_rgba(),
        Tone::Warn => 0xe06c75ff,
    }
}

/// Map a bar-widget icon kind to its Lucide (GPUI Kit assets) icon.
fn lucide_icon(kind: duodeck_core::bar::BarIcon) -> gpui_kit::assets::IconName {
    use duodeck_core::bar::BarIcon as K;
    use gpui_kit::assets::IconName as Lucide;
    match kind {
        K::Bot => Lucide::Bot,
        K::Bluetooth => Lucide::Bluetooth,
        K::BluetoothOff => Lucide::BluetoothOff,
        K::Mic => Lucide::Mic,
        K::VolumeX => Lucide::VolumeX,
        K::Volume1 => Lucide::Volume1,
        K::Volume2 => Lucide::Volume2,
        K::Wifi => Lucide::Wifi,
        K::WifiOff => Lucide::WifiOff,
        K::Monitor => Lucide::Monitor,
        K::Camera => Lucide::Camera,
        K::Keyboard => Lucide::Keyboard,
        K::Settings => Lucide::Settings,
        K::BatteryLow => Lucide::BatteryLow,
        K::BatteryMedium => Lucide::BatteryMedium,
        K::BatteryFull => Lucide::BatteryFull,
        K::BatteryCharging => Lucide::BatteryCharging,
        K::BatteryWarning => Lucide::BatteryWarning,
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
                            gpui_kit::component::Icon::new(lucide_icon(icon.kind))
                                .text_color(rgba(color))
                                .with_size(gpui_kit::component::Size::Size(px(size))),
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
    if deck.view == DeckView::Keys {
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
    root = root.child(pad_el);

    // 4. Round buttons.
    for (btn, rect) in &deck.rounds {
        let fg = k.theme.text.to_u32_rgba();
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
                gpui_kit::component::Icon::new(match btn {
                    RoundButton::Mic => gpui_kit::assets::IconName::Mic,
                    RoundButton::Settings => gpui_kit::assets::IconName::Settings,
                    RoundButton::Close => gpui_kit::assets::IconName::X,
                })
                .text_color(rgba(fg))
                .with_size(gpui_kit::component::Size::Size(px(k.font_px() * 1.25))),
            );
        root = root.child(el);
    }

    // 5. Keys/Pad mode tabs (GPUI-Kit TabBar visuals; taps are routed by
    // deck_hit to DeckHit::ModeTab, like every other deck control).
    if !composing && !k.post_space_hint() {
        let (keys_rect, pad_rect) = deck.mode_tabs;
        let x = keys_rect.x;
        let y = keys_rect.y;
        let w = (pad_rect.x + pad_rect.w) - x;
        let h = keys_rect.h.max(pad_rect.h);
        let selected = if deck.view == DeckView::Keys { 0 } else { 1 };
        root = root.child(
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(w))
                .h(px(h))
                .flex()
                .items_center()
                .justify_end()
                .text_color(rgba(k.theme.text.to_u32_rgba()))
                .child(
                    gpui_kit::component::tab::TabBar::new("deck-mode")
                        .underline()
                        .large()
                        .selected_index(selected)
                        .on_click(|_, _, _| {})
                        .child(
                            gpui_kit::component::tab::Tab::new().icon(
                                gpui_kit::component::Icon::new(
                                    gpui_kit::assets::IconName::Keyboard,
                                )
                                .text_color(rgba(k.theme.text.to_u32_rgba())),
                            ),
                        )
                        .child(
                            gpui_kit::component::tab::Tab::new().icon(
                                gpui_kit::component::Icon::new(
                                    gpui_kit::assets::IconName::Mouse,
                                )
                                .text_color(rgba(k.theme.text.to_u32_rgba())),
                            ),
                        ),
                ),
        );
    }



    // 6. Bottom tiles: pinned apps.
    for (tile, rect) in &deck.tiles {
        let glyph = match tile {
            Tile::App(index) => k
                .pinned
                .get(*index)
                .and_then(|id| k.app_by_id(id))
                .map(apps::glyph)
                .unwrap_or_else(|| apps::FALLBACK_GLYPH.to_string()),
        };
        let fg = k.theme.text.to_u32_rgba();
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



    root
}

/// Factory-reset confirmation panel, drawn as a direct child of the
/// Render root (like the legend) so its text and fills paint on this
/// GPUI build. Taps are routed by `reset_alert_hit` in deck_input.
pub fn render_reset_alert(
    k: &Keyboard,
    deck: &duodeck_core::deck::DeckLayout,
) -> Div {
    let win = duodeck_core::layout::Rect {
        x: 0.0,
        y: 0.0,
        w: deck.width,
        h: deck.height,
    };
    let r = duodeck_core::deck::reset_alert_rects(
        win,
        duodeck_core::deck::reset_alert_text_h(k.font_px() * 0.8),
    );
    // Always present in the tree (offscreen when inactive): this GPUI
    // build drops the first text/image elements of a fresh subtree.
    let dy_off = if k.reset_alert { 0. } else { -2000. };
    let family = SharedString::from(k.config.font_family.clone());
    let weight = FontWeight(k.config.font_weight as f32);
    let cr = k.config.corner_radius;
    let mut root = div().absolute().left(px(0.)).top(px(0.)).size_full();
    root = root.child(
        div()
            .absolute()
            .left(px(0.))
            .top(px(dy_off))
            .w(px(deck.width))
            .h(px(deck.height))
            .rounded(px(cr * 2.0))
            .bg(rgba(0x00000099)),
    );
    root = root.child(
        div()
            .absolute()
            .left(px(r.panel.x))
            .top(px(r.panel.y + dy_off))
            .w(px(r.panel.w))
            .h(px(r.panel.h))
            .rounded(px(cr * 2.0))
            .bg(rgba(k.theme.key_fill.to_u32_rgba()))
            .border_1()
            .border_color(rgba(0xe06c7580)),
    );
    // This GPUI build drops the first painting of each text element in
    // a fresh subtree; emit each element twice (same color) so it
    // paints on the same frame.
    // Warning triangle as a text glyph (the Lucide SVG icon does not
    // paint in this subtree on this GPUI build), duplicated like the
    // text lines below.
    for _dup in 0..2 {
        root = root.child(
            div()
                .absolute()
                .left(px(r.panel.x + 24.))
                .top(px(r.panel.y + 18. + dy_off))
                .w(px(28.))
                .h(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(24.))
                        .text_color(rgba(0xe06c75ff))
                        .font_family(family.clone())
                        .child("\u{25b2}"),
                ),
        );
    }
    let line = |top: f32, size: f32, color: u32, text: &str| {
        div()
            .absolute()
            .left(px(r.panel.x + 24.))
            .top(px(top))
            .w(px(r.panel.w - 48.))
            .h(px(size * 1.4))
            .child(
                div()
                    .absolute()
                    .left(px(0.))
                    .top(px(0.))
                    .w(px(r.panel.w - 48.))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .text_size(px(size))
                            .text_color(rgba(color))
                            .font_family(family.clone())
                            .font_weight(weight)
                            .child(SharedString::from(text.to_string())),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .left(px(0.))
                    .top(px(0.))
                    .w(px(r.panel.w - 48.))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .text_size(px(size))
                            .text_color(rgba(color))
                            .font_family(family.clone())
                            .font_weight(weight)
                            .child(SharedString::from(text.to_string())),
                    ),
            )
    };
    let body_size = k.font_px() * 0.8;
    let dy = body_size * 1.35;
    let body_top = r.panel.y + 58. + dy_off;
    root = root.child(line(
        r.panel.y + 18. + dy_off,
        22.,
        k.theme.text.to_u32_rgba(),
        "Factory reset",
    ));
    for (i, s) in [
        "This deletes the unlock pattern and",
        "restores lock settings to defaults.",
        "Your files and apps are kept.",
    ]
    .iter()
    .enumerate()
    {
        root = root.child(line(
            body_top + dy * i as f32,
            body_size,
            k.theme.text.to_u32_rgba(),
            s,
        ));
    }
    for (i, s) in [
        "Warning: after reset, the next lock",
        "will let anyone holding the device",
        "set a new pattern. Only reset when",
        "you are sure.",
    ]
    .iter()
    .enumerate()
    {
        root = root.child(line(
            body_top + dy * 3. + 14. + dy * i as f32,
            body_size,
            0xe06c75ff,
            s,
        ));
    }
    for (rect, label, bg, fg) in [
        (
            r.cancel,
            "Cancel",
            k.theme.key_fill.to_u32_rgba(),
            k.theme.text.to_u32_rgba(),
        ),
        (r.confirm, "Reset", 0xe06c75ff, 0xffffffff),
    ] {
        root = root.child(
            div()
                .absolute()
                .left(px(rect.x))
                .top(px(rect.y + dy_off))
                .w(px(rect.w))
                .h(px(rect.h))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(cr))
                .bg(rgba(bg))
                .text_size(px(k.font_px()))
                .font_family(family.clone())
                .text_color(rgba(fg))
                .child(label),
        );
    }
    root
}
