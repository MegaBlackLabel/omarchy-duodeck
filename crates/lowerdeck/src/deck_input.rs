// SPDX-License-Identifier: GPL-3.0-or-later

//! Touch routing for the full-screen deck (Omarchy Pocket-style arrangement).

use gpui::Context;
use lowerdeck_core::deck::{deck_hit, DeckHit, RoundButton, StripItem, Tile};
use lowerdeck_core::keys::{Modifier, Named};
use lowerdeck_core::layout::KeyAction;
use lowerdeck_core::trackpad::{Button, PointerOut};

use crate::keyboard::{Keyboard, Mode};
use crate::pad::PadTarget;

impl Keyboard {
    pub fn deck_down(&mut self, id: i64, x: f32, y: f32, cx: &mut Context<Keyboard>) {
        let Some(deck) = self.deck.clone() else {
            return;
        };
        if self.composing() && deck.strip.contains(x, y) {
            self.handle_candidate_tap_in(deck.strip, x, y);
            self.pad_fingers.insert(id, PadTarget::Ignored);
            return;
        }
        match deck_hit(&deck, x, y) {
            DeckHit::Keys => self.on_down(id, x, y, cx),
            DeckHit::Pad => {
                self.pad_fingers.insert(id, PadTarget::Surface);
                let t = self.now_ms();
                let outs = self.gesture.down(id, x, y, t);
                self.emit_pointer(outs);
            }
            DeckHit::Strip(item) => {
                self.pad_fingers.insert(id, PadTarget::Ignored);
                self.strip_action(item, cx);
            }
            DeckHit::Round(RoundButton::Keyboard) => {
                let next = match self.mode {
                    Mode::Keys => Mode::Pad,
                    Mode::Pad => Mode::Keys,
                };
                self.set_mode(next, cx);
            }
            DeckHit::Round(b) => {
                self.pad_fingers.insert(id, PadTarget::Ignored);
                self.round_action(b);
            }
            DeckHit::Tile(t) => {
                self.pad_fingers.insert(id, PadTarget::Ignored);
                self.tile_action(t);
            }
            DeckHit::StripEmpty | DeckHit::None => {
                self.pad_fingers.insert(id, PadTarget::Ignored);
            }
        }
    }

    pub fn deck_motion(&mut self, id: i64, x: f32, y: f32, cx: &mut Context<Keyboard>) {
        match self.pad_fingers.get(&id) {
            Some(PadTarget::Surface) => {
                let t = self.now_ms();
                let outs = self.gesture.motion(id, x, y, t);
                self.emit_pointer(outs);
            }
            Some(_) => {}
            None => self.on_motion(id, x, y, cx),
        }
    }

    pub fn deck_up(&mut self, id: i64, cx: &mut Context<Keyboard>) {
        match self.pad_fingers.remove(&id) {
            Some(PadTarget::Surface) => {
                let t = self.now_ms();
                let outs = self.gesture.up(id, t);
                self.emit_pointer(outs);
            }
            Some(_) => {}
            None => self.on_up(id, cx),
        }
    }

    pub fn deck_cancel(&mut self, cx: &mut Context<Keyboard>) {
        self.pad_cancel(cx);
        self.on_cancel(cx);
    }

    fn press_action(&mut self, action: KeyAction, cx: &mut Context<Keyboard>) {
        let now = self.now_ms();
        let outputs = self.state.press(&action, None, now);
        self.handle_outputs(outputs, cx);
    }

    fn ctrl_chord(&mut self, c: char, cx: &mut Context<Keyboard>) {
        if !self.state.ctrl() {
            self.press_action(KeyAction::Modifier(Modifier::Ctrl), cx);
        }
        self.press_action(KeyAction::Char(c), cx);
        self.chord = Some((format!("sent ^{}", c.to_ascii_uppercase()), std::time::Instant::now()));
    }

    fn strip_action(&mut self, item: StripItem, cx: &mut Context<Keyboard>) {
        match item {
            StripItem::Menu => {
                let cmd = self.config.menu_command.clone();
                crate::hypr::spawn_cmd(&cmd, &[]);
            }
            StripItem::Esc => self.press_action(KeyAction::Named(Named::Escape), cx),
            StripItem::Tab => self.press_action(KeyAction::Named(Named::Tab), cx),
            StripItem::CtrlC => self.ctrl_chord('c', cx),
            StripItem::CtrlD => self.ctrl_chord('d', cx),
            StripItem::CtrlL => self.ctrl_chord('l', cx),
            StripItem::CtrlR => self.ctrl_chord('r', cx),
            StripItem::Workspace(n) => {
                // The main monitor owns workspace ids 1-10 (Omarchy's
                // per-monitor blocks), so slot n is id n there.
                let monitor = self.config.main_output.clone();
                crate::hypr::focus_workspace(&monitor, n as u32);
                self.active_ws = Some(n);
            }
            StripItem::Tile => crate::hypr::spawn_cmd("omarchy-hyprland-workspace-layout-toggle", &[]),
            other => log::info!("lowerdeck: {:?} panel is not implemented yet", other),
        }
    }

    fn round_action(&mut self, b: RoundButton) {
        match b {
            RoundButton::Move => {
                self.hold_drag = !self.hold_drag;
                let pressed = self.hold_drag;
                self.emit_pointer(vec![PointerOut::Button { button: Button::Left, pressed }]);
            }
            RoundButton::Close => crate::hypr::dispatch("hl.dsp.window.close()"),
            RoundButton::Mic => log::info!("lowerdeck: voice input is not implemented yet"),
            RoundButton::Keyboard => {}
        }
    }

    fn tile_action(&mut self, t: Tile) {
        match t {
            Tile::Terminal => {
                let cmd = self.config.terminal.clone();
                crate::hypr::spawn_cmd(&cmd, &[]);
            }
            Tile::Bot | Tile::Plus => log::info!("lowerdeck: {:?} tile is not implemented yet", t),
        }
    }
}
