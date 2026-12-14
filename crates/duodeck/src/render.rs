
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::prelude::*;
use gpui::{
    div, px, rgba, Context, FontWeight, IntoElement, MouseButton, MouseDownEvent, MouseUpEvent,
    Render, SharedString, Window,
};
use duodeck_core::keys::Modifier;
use duodeck_core::layout::{KeyAction, KeyDef, Layer};
use duodeck_core::layout::Rect;
use duodeck_core::state::ShiftState;
use gpui::Div;

fn is_toggled(k: &crate::keyboard::Keyboard, def: &KeyDef) -> bool {
    match &def.action {
        KeyAction::Modifier(Modifier::Shift) => !matches!(k.state.shift(), ShiftState::Off),
        KeyAction::Modifier(Modifier::Ctrl) => k.state.ctrl(),
        KeyAction::Modifier(Modifier::Alt) => k.state.alt(),
        KeyAction::ImeToggle => false,
        _ => false,
    }
}

fn is_space(def: &KeyDef) -> bool {
    matches!(&def.action, KeyAction::Char(' ')) || def.label.eq_ignore_ascii_case("space")
}

fn layer_status(k: &crate::keyboard::Keyboard) -> String {
    let mut s = match k.state.layer() {
        Layer::Abc => "ABC".to_string(),
        Layer::Num => "123".to_string(),
        Layer::Sym => "#+=".to_string(),
    };
    match k.state.shift() {
        ShiftState::Off => {}
        ShiftState::OneShot => s.push_str(" ⇧"),
        ShiftState::Locked => s.push_str(" ⇪"),
    }
    if k.state.ctrl() {
        s.push_str(" Ctrl");
    }
    if k.state.alt() {
        s.push_str(" Alt");
    }
    s
}


/// One keyboard key, absolutely positioned at its placed rect.
pub fn key_element(k: &crate::keyboard::Keyboard, idx: usize) -> Div {
    let cfg = &k.config;
    let theme = &k.theme;
    let pk = &k.keys[idx];
    let r = pk.rect;
    let inset = cfg.gap / 2.0;
    let mut el = div()
        .absolute()
        .left(px(r.x + inset))
        .top(px(r.y + inset))
        .w(px((r.w - cfg.gap).max(1.0)))
        .h(px((r.h - cfg.gap).max(1.0)))
        .rounded(px(cfg.corner_radius))
        .border_1()
        .flex()
        .items_center()
        .justify_center();

    let pressed = k.lit.contains(&idx);
    if pressed {
        el = el
            .bg(rgba(theme.key_fill_pressed.to_u32_rgba()))
            .border_color(rgba(theme.key_border.to_u32_rgba()));
    } else if is_toggled(k, &pk.def) {
        el = el
            .bg(rgba(theme.key_toggled.to_u32_rgba()))
            .border_color(rgba(theme.key_toggled_border.to_u32_rgba()));
    } else {
        el = el
            .bg(rgba(theme.key_fill.to_u32_rgba()))
            .border_color(rgba(theme.key_border.to_u32_rgba()));
    }

    let shift_active = !matches!(k.state.shift(), ShiftState::Off);
    let mut label = pk.def.label.clone();
    if matches!(pk.def.action, KeyAction::ImeToggle) {
        label = k.status.ime.label().to_string();
    }
    if shift_active {
        if let Some(shifted) = &pk.def.shifted {
            label = shifted.clone();
        }
    }
    if matches!(&pk.def.action, KeyAction::Modifier(Modifier::Shift))
        && matches!(k.state.shift(), ShiftState::Locked)
    {
        label = "⇪".to_string();
    }
    let color = if is_space(&pk.def) { theme.text_dim } else { theme.text };
    let size = if label.chars().count() > 1 { k.small_font_px() } else { k.font_px() };
    el.text_color(rgba(color.to_u32_rgba()))
        .text_size(px(size))
        .font_family(SharedString::from(cfg.font_family.clone()))
        .font_weight(FontWeight(cfg.font_weight as f32))
        .child(label)
}

/// The candidate bar (preedit + candidates + page chips) filling `area`.
/// The hovered cell is drawn pressed while a finger slides across it.
/// Cells are returned flat so they sit directly under the root like keys do:
/// text style refinement only reaches absolute children of the render root.
pub fn candidate_strip(
    k: &crate::keyboard::Keyboard,
    area: Rect,
    hover: Option<duodeck_core::candidates::BarKind>,
) -> Vec<Div> {
    let theme = &k.theme;
    let cand = &k.candidates;
    let items = duodeck_core::candidates::layout_bar(
        area.w,
        area.h,
        cand.preedit_visible && !cand.preedit.is_empty(),
        cand.candidates.len(),
        cand.has_prev,
        cand.has_next,
    );
    let mut cells = Vec::new();
    for item in &items {
        let r = item.rect;
        let mut el = div()
            .absolute()
            .left(px(area.x + r.x))
            .top(px(area.y + r.y))
            .w(px(r.w))
            .h(px(r.h))
            .rounded(px(k.config.corner_radius))
            .flex()
            .items_center()
            .justify_center()
            .font_family(SharedString::from(candidate_font(k)));
        match &item.kind {
            duodeck_core::candidates::BarKind::Preedit => {
                let (size, text) =
                    duodeck_core::candidates::fit_text(k.font_px(), r.w, &cand.preedit);
                el = el
                    .text_color(rgba(theme.accent.to_u32_rgba()))
                    .text_size(px(size))
                    .overflow_hidden()
                    .child(text);
            }
            duodeck_core::candidates::BarKind::Candidate(i) => {
                let idx = *i;
                let raw = cand.candidates.get(idx).cloned().unwrap_or_default();
                let (size, text) = duodeck_core::candidates::fit_text(k.font_px(), r.w, &raw);
                let hovered = hover == Some(duodeck_core::candidates::BarKind::Candidate(idx));
                let original = cand.orig.get(idx).copied().unwrap_or(idx as i32);
                if hovered {
                    el = el.bg(rgba(theme.key_toggled.to_u32_rgba()));
                } else if cand.cursor == original {
                    el = el.bg(rgba(theme.candidate_highlight.to_u32_rgba()));
                }
                el = el
                    .text_color(rgba(theme.text.to_u32_rgba()))
                    .text_size(px(size))
                    .child(text);
            }
            duodeck_core::candidates::BarKind::PrevPage => {
                el = el
                    .text_color(rgba(theme.text.to_u32_rgba()))
                    .text_size(px(k.font_px() * 1.3))
                    .child("‹");
            }
            duodeck_core::candidates::BarKind::NextPage => {
                el = el
                    .text_color(rgba(theme.text.to_u32_rgba()))
                    .text_size(px(k.font_px() * 1.3))
                    .child("›");
            }
        }
        cells.push(el);
    }
    cells
}

/// Candidate font: a CJK-capable family, because gpui paints glyphs pulled
/// from the fallback font at a fixed size, which made shrunk candidates bleed
/// into their neighbours.
fn candidate_font(k: &crate::keyboard::Keyboard) -> String {
    if k.config.candidate_font_family.trim().is_empty() {
        k.config.font_family.clone()
    } else {
        k.config.candidate_font_family.clone()
    }
}

fn with_mouse(root: Div, cx: &mut Context<crate::keyboard::Keyboard>) -> Div {
    root.on_mouse_down(
        MouseButton::Left,
        cx.listener(|this, ev: &MouseDownEvent, _w, cx| {
            this.mouse_down(f32::from(ev.position.x), f32::from(ev.position.y), cx)
        }),
    )
    .on_mouse_up(
        MouseButton::Left,
        cx.listener(|this, _ev: &MouseUpEvent, _w, cx| {
            this.mouse_up(cx);
        }),
    )
}

impl Render for crate::keyboard::Keyboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let width = f32::from(viewport.width);
        let height = f32::from(viewport.height);
        self.set_size(width, height);
        self.ensure_layout(width);

        let root = div()
            .relative()
            .size_full()
            .bg(rgba(self.theme.panel_bg.to_u32_rgba()));

        if self.full {
            // The legend covers the whole deck while held. Draw it as a
            // direct child of the root (like the deck's own cells): nested
            // one level deeper, this GPUI build drops its rounded fills
            // and flex text entirely.
            if let Some(layer) = self.legend {
                return with_mouse(root.child(crate::legend_view::render(self, layer)), cx);
            }
            if self.reset_alert {
                if let Some(d) = &self.deck {
                    let alert = crate::deck_view::render_reset_alert(self, d);
                    return with_mouse(root.child(alert), cx);
                }
            }
            if self.settings.btn_alert.is_some() {
                let alert = crate::settings_view::render_buttons_alert(self, &cx.weak_entity());
                return with_mouse(root.child(alert), cx);
            }
            if self.settings.open {
                self.ensure_settings_entities(window, cx);
                if let Some(d) = &self.deck {
                    let settings = crate::settings_view::render_settings(self, d, cx.weak_entity());
                    return with_mouse(root.child(settings), cx);
                }
            }
            let deck = crate::deck_view::render_deck(self);
            return with_mouse(root.child(deck), cx);
        }

        if self.mode == crate::keyboard::Mode::Pad {
            let root = root
                .child(crate::pad_view::pad_body(self, width))
                .child(crate::pad_view::toggle_button(self, width));
            return with_mouse(root, cx);
        }

        let bar_h = self.config.candidate_bar_height;
        let toggle_w = crate::pad::toggle_rect(width, bar_h).w;
        let mut root = root;
        if self.composing() {
            for cell in candidate_strip(
                self,
                Rect { x: 0.0, y: 0.0, w: width - toggle_w, h: bar_h },
                self.cand_slide.hover(),
            ) {
                root = root.child(cell);
            }
        } else {
            let status_text = match &self.chord {
                Some((s, t)) if t.elapsed().as_secs_f32() < 1.4 => s.clone(),
                _ => layer_status(self),
            };
            root = root.child(
                div()
                    .absolute()
                    .left(px(0.))
                    .top(px(0.))
                    .w(px(width - toggle_w))
                    .h(px(bar_h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgba(self.theme.text_dim.to_u32_rgba()))
                    .text_size(px(self.small_font_px()))
                    .child(status_text),
            );
        }
        for idx in 0..self.keys.len() {
            root = root.child(key_element(self, idx));
        }
        with_mouse(root.child(crate::pad_view::toggle_button(self, width)), cx)
    }
}
