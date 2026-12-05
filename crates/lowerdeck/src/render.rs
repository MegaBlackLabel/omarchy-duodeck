
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::prelude::*;
use gpui::{
    div, px, rgba, Context, FontWeight, IntoElement, MouseButton, MouseDownEvent, MouseUpEvent,
    Render, SharedString, Window,
};
use lowerdeck_core::keys::Modifier;
use lowerdeck_core::layout::{KeyAction, KeyDef, Layer};
use lowerdeck_core::state::ShiftState;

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

impl Render for crate::keyboard::Keyboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let width = f32::from(viewport.width);
        self.ensure_layout(width);
        self.width = width;

        if self.mode == crate::keyboard::Mode::Pad {
            let root = div()
                .relative()
                .size_full()
                .bg(rgba(self.theme.panel_bg.to_u32_rgba()))
                .child(crate::pad_view::pad_body(self, width))
                .child(crate::pad_view::toggle_button(self, width));
            return root
                .on_mouse_down(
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
                );
        }

        let cfg = &self.config;
        let theme = &self.theme;
        let bar_h = cfg.candidate_bar_height;

        let cand = &self.candidates;
        let show_bar = cand.table_visible
            || cand.preedit_visible
            || !cand.candidates.is_empty();

        let toggle_w = crate::pad::toggle_rect(width, bar_h).w;
        let bar_items = crate::candidates::layout_bar(
            width - toggle_w,
            bar_h,
            cand.preedit_visible && !cand.preedit.is_empty(),
            cand.candidates.len(),
            cand.has_prev,
            cand.has_next,
        );

        let mut bar = div()
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .w(px(width - toggle_w))
            .h(px(bar_h))
            .relative();

        if show_bar {
            for item in &bar_items {
                let r = item.rect;
                let mut el = div()
                    .absolute()
                    .left(px(r.x))
                    .top(px(r.y))
                    .w(px(r.w))
                    .h(px(r.h))
                    .flex()
                    .items_center()
                    .justify_center();

                match &item.kind {
                    crate::candidates::BarKind::Preedit => {
                        el = el
                            .text_color(rgba(theme.accent.to_u32_rgba()))
                            .text_size(px(cfg.font_size));
                        bar = bar.child(el.child(cand.preedit.clone()));
                    }
                    crate::candidates::BarKind::Candidate(i) => {
                        let idx = *i;
                        let text = cand.candidates.get(idx).cloned().unwrap_or_default();
                        if cand.cursor == idx as i32 {
                            el = el.bg(rgba(theme.candidate_highlight.to_u32_rgba()));
                        }
                        el = el
                            .text_color(rgba(theme.text.to_u32_rgba()))
                            .text_size(px(cfg.font_size));
                        bar = bar.child(el.child(text));
                    }
                    crate::candidates::BarKind::PrevPage => {
                        el = el
                            .text_color(rgba(theme.text.to_u32_rgba()))
                            .text_size(px(cfg.small_font_size));
                        bar = bar.child(el.child("‹"));
                    }
                    crate::candidates::BarKind::NextPage => {
                        el = el
                            .text_color(rgba(theme.text.to_u32_rgba()))
                            .text_size(px(cfg.small_font_size));
                        bar = bar.child(el.child("›"));
                    }
                }
            }
        } else {
            let status_text = if let Some((s, t)) = &self.chord {
                if t.elapsed().as_secs_f32() < 1.4 {
                    s.clone()
                } else {
                    layer_status(self)
                }
            } else {
                layer_status(self)
            };

            bar = bar.child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgba(theme.text_dim.to_u32_rgba()))
                    .text_size(px(cfg.small_font_size))
                    .child(status_text),
            );
        }

        let mut root = div()
            .relative()
            .size_full()
            .bg(rgba(theme.panel_bg.to_u32_rgba()))
            .child(bar)
            .child(crate::pad_view::toggle_button(self, width));

        let shift_active = !matches!(self.state.shift(), ShiftState::Off);
        let inset = cfg.gap / 2.0;

        for (idx, pk) in self.keys.iter().enumerate() {
            let r = pk.rect;
            let x = r.x + inset;
            let y = r.y + inset;
            let w = (r.w - cfg.gap).max(1.0);
            let h = (r.h - cfg.gap).max(1.0);

            let mut el = div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(w))
                .h(px(h))
                .rounded(px(cfg.corner_radius))
                .border_1()
                .flex()
                .items_center()
                .justify_center();

            let pressed = self.lit.contains(&idx);
            let toggled = is_toggled(self, &pk.def);

            if pressed {
                el = el
                    .bg(rgba(theme.key_fill_pressed.to_u32_rgba()))
                    .border_color(rgba(theme.key_border.to_u32_rgba()));
            } else if toggled {
                el = el
                    .bg(rgba(theme.key_toggled.to_u32_rgba()))
                    .border_color(rgba(theme.key_toggled_border.to_u32_rgba()));
            } else {
                el = el
                    .bg(rgba(theme.key_fill.to_u32_rgba()))
                    .border_color(rgba(theme.key_border.to_u32_rgba()));
            }

            let mut label = pk.def.label.clone();
            if shift_active {
                if let Some(shifted) = &pk.def.shifted {
                    label = shifted.clone();
                }
            }
            if matches!(&pk.def.action, KeyAction::Modifier(Modifier::Shift))
                && matches!(self.state.shift(), ShiftState::Locked)
            {
                label = "⇪".to_string();
            }

            let color = if is_space(&pk.def) {
                theme.text_dim
            } else {
                theme.text
            };
            let size = if label.chars().count() > 1 {
                cfg.small_font_size
            } else {
                cfg.font_size
            };

            el = el
                .text_color(rgba(color.to_u32_rgba()))
                .text_size(px(size))
                .font_family(SharedString::from(cfg.font_family.clone()))
                .font_weight(FontWeight(cfg.font_weight as f32))
                .child(label);

            root = root.child(el);
        }

        root.on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, ev: &MouseDownEvent, _w, cx| {
                this.mouse_down(
                    f32::from(ev.position.x),
                    f32::from(ev.position.y),
                    cx,
                )
            }),
        )
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _ev: &MouseUpEvent, _w, cx| {
                this.mouse_up(cx);
            }),
        )
    }
}
