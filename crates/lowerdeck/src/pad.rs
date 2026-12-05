// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::Context;
use lowerdeck_core::layout::Rect;
use lowerdeck_core::trackpad::{hit_button, pad_layout, PadButton, PointerOut};

use crate::keyboard::{Keyboard, Mode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadTarget {
    Surface,
    Button(PadButton),
    Ignored,
}

/// The mode toggle button at the right end of the top bar, in both modes.
pub fn toggle_rect(width: f32, bar_h: f32) -> Rect {
    Rect {
        x: width - 84.0,
        y: 0.0,
        w: 84.0,
        h: bar_h,
    }
}

impl Keyboard {
    pub fn emit_pointer(&self, outs: Vec<PointerOut>) {
        if outs.is_empty() {
            return;
        }
        if let Some(vp) = &self.vp {
            vp.emit(outs);
        }
    }

    pub fn set_mode(&mut self, mode: Mode, cx: &mut Context<Keyboard>) {
        if self.mode == mode {
            return;
        }

        let outs = self.gesture.cancel();
        self.emit_pointer(outs);

        let held: Vec<PadButton> = self.pad_held.iter().copied().collect();
        let mut releases = Vec::new();
        for b in held {
            if let Some(btn) = b.button() {
                releases.push(PointerOut::Button {
                    button: btn,
                    pressed: false,
                });
            }
        }
        self.emit_pointer(releases);

        self.pad_held.clear();
        self.pad_fingers.clear();
        self.fingers.clear();
        self.lit.clear();
        self.repeaters.clear();

        if self.hold_drag {
            self.hold_drag = false;
            self.emit_pointer(vec![PointerOut::Button {
                button: lowerdeck_core::trackpad::Button::Left,
                pressed: false,
            }]);
        }

        self.mode = mode;
        self.refresh_deck();
        let width = self.width;
        self.ensure_layout(width);
        log::info!("lowerdeck: mode {:?}", mode);
        cx.notify();
    }

    pub fn pad_down(&mut self, id: i64, x: f32, y: f32, cx: &mut Context<Keyboard>) {
        let bar_h = self.config.candidate_bar_height;

        if y < bar_h {
            if toggle_rect(self.width, bar_h).contains(x, y) {
                self.set_mode(Mode::Keys, cx);
            } else {
                self.pad_fingers.insert(id, PadTarget::Ignored);
            }
            return;
        }

        let layout = pad_layout(self.width, self.config.height, bar_h);
        match hit_button(&layout, x, y) {
            Some(PadButton::Keyboard) => {
                // Switch to Keys mode; set_mode cleared all pad state —
                // do not record this finger.
                self.set_mode(Mode::Keys, cx);
            }
            Some(b) => {
                self.pad_fingers.insert(id, PadTarget::Button(b));
                if !self.pad_held.contains(&b) {
                    self.pad_held.insert(b);
                    if let Some(btn) = b.button() {
                        self.emit_pointer(vec![PointerOut::Button {
                            button: btn,
                            pressed: true,
                        }]);
                    }
                }
                cx.notify();
            }
            None => {
                if layout.surface.contains(x, y) {
                    self.pad_fingers.insert(id, PadTarget::Surface);
                    let t = self.now_ms();
                    let outs = self.gesture.down(id, x, y, t);
                    self.emit_pointer(outs);
                    if self.gesture.has_pending_tap_drag() {
                        self.ensure_pad_hold_task(cx);
                    }
                } else {
                    self.pad_fingers.insert(id, PadTarget::Ignored);
                }
                cx.notify();
            }
        }
    }

    pub fn pad_motion(&mut self, id: i64, x: f32, y: f32, cx: &mut Context<Keyboard>) {
        let target = match self.pad_fingers.get(&id) {
            Some(t) => *t,
            None => return,
        };
        if target == PadTarget::Surface {
            let t = self.now_ms();
            let outs = self.gesture.motion(id, x, y, t);
            self.emit_pointer(outs);
            cx.notify();
        }
    }

    pub fn pad_up(&mut self, id: i64, cx: &mut Context<Keyboard>) {
        let target = match self.pad_fingers.remove(&id) {
            Some(t) => t,
            None => return,
        };

        match target {
            PadTarget::Surface => {
                let t = self.now_ms();
                let outs = self.gesture.up(id, t);
                self.emit_pointer(outs);
            }
            PadTarget::Button(b) => {
                let still = self
                    .pad_fingers
                    .values()
                    .any(|t| *t == PadTarget::Button(b));
                if !still && self.pad_held.remove(&b) {
                    if let Some(btn) = b.button() {
                        self.emit_pointer(vec![PointerOut::Button {
                            button: btn,
                            pressed: false,
                        }]);
                    }
                }
            }
            PadTarget::Ignored => {}
        }

        cx.notify();
    }

    pub fn pad_cancel(&mut self, cx: &mut Context<Keyboard>) {
        let outs = self.gesture.cancel();
        self.emit_pointer(outs);

        let held: Vec<PadButton> = self.pad_held.iter().copied().collect();
        let mut releases = Vec::new();
        for b in held {
            if let Some(btn) = b.button() {
                releases.push(PointerOut::Button {
                    button: btn,
                    pressed: false,
                });
            }
        }
        self.emit_pointer(releases);

        self.pad_fingers.clear();
        self.pad_held.clear();
        cx.notify();
    }
}
