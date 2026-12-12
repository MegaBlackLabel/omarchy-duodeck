// SPDX-License-Identifier: GPL-3.0-or-later

//! Touch routing for the full-screen deck (Omarchy Pocket-style arrangement).

use gpui::Context;
use duodeck_core::apps::{self, AppEntry};
use duodeck_core::bar;
use duodeck_core::deck::{deck_hit, DeckHit, RoundButton, StripItem, Tile};
use duodeck_core::keys::{Modifier, Named};
use duodeck_core::trackpad::{Flick, PointerOut};
use duodeck_core::layout::KeyAction;

use crate::keyboard::{Keyboard, Mode};
use crate::pad::PadTarget;

impl Keyboard {
    pub fn deck_down(&mut self, id: i64, x: f32, y: f32, cx: &mut Context<Keyboard>) {
        let Some(deck) = self.deck.clone() else {
            return;
        };
        if !self.composing() && self.post_space_hint() && deck.strip.contains(x, y) {
            self.pad_fingers.insert(id, PadTarget::Ignored);
            return;
        }
        if self.composing() && deck.strip.contains(x, y) {
            // Candibar slide: the highlight follows the finger, the lift selects.
            self.cand_down(id, deck.strip, x, y);
            self.pad_fingers.insert(id, PadTarget::Ignored);
            return;
        }
        match deck_hit(&deck, x, y) {
            DeckHit::Keys => self.on_down(id, x, y, cx),
            DeckHit::Pad => {
                if self.picker.is_some() {
                    // The picker covers the trackpad: gaps swallow the touch.
                    self.pad_fingers.insert(id, PadTarget::Ignored);
                    return;
                }
                self.pad_fingers.insert(id, PadTarget::Surface);
                self.gesture.set_flick(self.composing());
                let t = self.now_ms();
                let outs = self.gesture.down(id, x, y, t);
                self.handle_pad_outputs(outs, cx);
                if self.gesture.has_pending_tap_drag() {
                    self.ensure_pad_hold_task(cx);
                }
            }
            DeckHit::Strip(item) => {
                self.pad_fingers.insert(id, PadTarget::Ignored);
                self.strip_action(item, cx);
            }
            DeckHit::Round(RoundButton::ToPad) => {
                self.pad_fingers.insert(id, PadTarget::Ignored);
                self.set_mode(Mode::Pad, cx);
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
                self.round_action(b, cx);
            }
            DeckHit::Bar(index) => {
                self.pad_fingers.insert(id, PadTarget::Ignored);
                self.bar_action(index);
            }
            DeckHit::Tile(t) => {
                self.pad_fingers.insert(id, PadTarget::Ignored);
                self.tile_action(t);
            }
            DeckHit::Unpin(index) => {
                self.pad_fingers.insert(id, PadTarget::Ignored);
                if index < self.pinned.len() {
                    self.pinned.remove(index);
                    crate::app_store::save_pinned(&self.pinned);
                    self.refresh_deck();
                }
            }
            DeckHit::App(index) => {
                self.pad_fingers.insert(id, PadTarget::Ignored);
                if let Some(entry) = self.page_app(index).cloned() {
                    self.launch_app(&entry);
                    self.picker = None;
                    self.refresh_deck();
                }
            }
            DeckHit::AppPin(index) => {
                self.pad_fingers.insert(id, PadTarget::Ignored);
                if let Some(id) = self.page_app(index).map(|entry| entry.id.clone()) {
                    self.toggle_pin(&id);
                }
            }
            DeckHit::PagePrev => {
                self.pad_fingers.insert(id, PadTarget::Ignored);
                if let Some(page) = self.picker {
                    self.picker = Some(page.saturating_sub(1));
                    self.refresh_deck();
                }
            }
            DeckHit::PageNext => {
                self.pad_fingers.insert(id, PadTarget::Ignored);
                if let Some(page) = self.picker {
                    let last = self.picker_pages().saturating_sub(1);
                    self.picker = Some((page + 1).min(last));
                    self.refresh_deck();
                }
            }
            DeckHit::StripEmpty | DeckHit::None => {
                self.pad_fingers.insert(id, PadTarget::Ignored);
            }
        }
    }

    pub fn deck_motion(&mut self, id: i64, x: f32, y: f32, cx: &mut Context<Keyboard>) {
        if self.cand_slide.active_for(id) {
            self.cand_motion(id, x, y);
            cx.notify();
            return;
        }
        match self.pad_fingers.get(&id) {
            Some(PadTarget::Surface) => {
                self.gesture.set_flick(self.composing());
                let t = self.now_ms();
                let outs = self.gesture.motion(id, x, y, t);
                self.handle_pad_outputs(outs, cx);
            }
            Some(_) => {}
            None => self.on_motion(id, x, y, cx),
        }
    }

    pub fn deck_up(&mut self, id: i64, cx: &mut Context<Keyboard>) {
        if let Some(kind) = self.cand_up(id) {
            self.apply_candidate(kind);
            cx.notify();
            return;
        }
        match self.pad_fingers.remove(&id) {
            Some(PadTarget::Surface) => {
                self.gesture.set_flick(self.composing());
                let t = self.now_ms();
                let outs = self.gesture.up(id, t);
                self.handle_pad_outputs(outs, cx);
            }
            Some(_) => {}
            None => self.on_up(id, cx),
        }
    }

    pub fn deck_cancel(&mut self, cx: &mut Context<Keyboard>) {
        self.cand_cancel();
        self.pad_cancel(cx);
        self.on_cancel(cx);
    }

    /// Pointer output from the trackpad. A flick never reaches the virtual
    /// pointer; while converting it shifts the IME candidate instead.
    pub(crate) fn handle_pad_outputs(
        &mut self,
        outs: Vec<PointerOut>,
        cx: &mut Context<Keyboard>,
    ) {
        let mut flick = None;
        let mut rest = Vec::with_capacity(outs.len());
        for out in outs {
            match out {
                PointerOut::Flick(dir) => flick = Some(dir),
                other => rest.push(other),
            }
        }
        self.emit_pointer(rest);
        if let Some(dir) = flick {
            if self.composing() {
                self.flick_convert(dir, cx);
            }
        }
    }

    /// Right flick = Space (next candidate); left = Shift+Space (previous).
    fn flick_convert(&mut self, dir: Flick, cx: &mut Context<Keyboard>) {
        log::info!("duodeck: flick {:?} -> IME candidate shift", dir);
        match dir {
            Flick::Right => self.press_action(KeyAction::Char(' '), cx),
            Flick::Left => {
                self.press_action(KeyAction::Modifier(Modifier::Shift), cx);
                self.press_action(KeyAction::Char(' '), cx);
            }
        }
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

    /// Expands `{shell}` / `{panel}` in a configured command line.
    fn expand(&self, template: &str, panel: Option<&str>) -> String {
        let mut cmd = template.replace("{shell}", &self.config.omarchy_shell);
        if let Some(p) = panel {
            cmd = cmd.replace("{panel}", p);
        }
        cmd
    }

    /// Runs a configured command on the main monitor (so windows and panels
    /// open on the top screen, not on the deck's own).
    fn run_on_main(&self, tag: &str, template: &str, panel: Option<&str>) {
        let cmd = self.expand(template, panel);
        // Panels and menus always open on the main output (the top screen);
        // never on the deck's own screen. Do not change this to DP-1.
        crate::hypr::run_sh(tag, &cmd, Some(&self.config.main_output));
    }

    fn strip_action(&mut self, item: StripItem, cx: &mut Context<Keyboard>) {
        match item {
            StripItem::Menu => {
                let t = self.config.menu_command.clone();
                self.run_on_main("menu", &t, None);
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
            StripItem::Tile => {
                if let Some(layout) = self.status.layout {
                    self.status.layout = Some(layout.next());
                    self.refresh_deck();
                }
                // A deck touch moves focus to DP-1; the toggle must act on the
                // main monitor's workspace, not the deck's empty one.
                self.run_on_main(
                    "layout",
                    "omarchy-hyprland-workspace-layout-toggle",
                    None,
                )
            }
        }
    }

    /// A mirrored bar icon opens the same Omarchy panel the bar does; the
    /// power icon keeps the battery notification fallback.
    fn bar_action(&mut self, index: usize) {
        let Some(id) = self.bar.get(index).cloned() else {
            return;
        };
        if id == "omarchy.power" {
            let cmd = self.config.battery_command.clone();
            self.run_on_main("battery", &cmd, None);
            return;
        }
        match bar::panel(&id) {
            Some(panel) => {
                let cmd = self.config.panel_command.clone();
                self.run_on_main(&id, &cmd, Some(panel));
            }
            None => log::info!("duodeck: bar icon {id}: no panel to open"),
        }
    }

    fn toggle_pin(&mut self, id: &str) {
        if apps::toggle_pinned(&mut self.pinned, id) {
            crate::app_store::save_pinned(&self.pinned);
            self.refresh_deck();
        } else {
            log::info!(
                "duodeck: pinned list is full ({}), {id} not added",
                apps::MAX_PINNED
            );
        }
    }

    fn launch_app(&mut self, entry: &AppEntry) {
        let cmd = apps::launch(entry, &self.config.terminal_command);
        self.run_on_main("app", &cmd, None);
    }

    fn round_action(&mut self, b: RoundButton, cx: &mut Context<Keyboard>) {
        match b {
            RoundButton::Settings => {
                let cmd = self.config.settings_command.clone();
                self.run_on_main("settings", &cmd, None);
            }
            // Close tries a notification dismissal first (synchronous
            // IPC; Escape does not dismiss cards, and layer presence
            // cannot detect cards because QS maps that surface even
            // when empty). Only when no card was dismissed does it
            // Escape an open panel/menu, or close the focused window.
            // (A bare Escape never closes apps, and window.close()
            // ignores panels.)
            RoundButton::Close => {
                let dismissed = crate::hypr::try_dismiss_notification();
                let panel = crate::hypr::panel_open("DSI-1")
                    || crate::hypr::panel_open(&self.config.output);
                match duodeck_core::deck::close_outcome(dismissed, panel) {
                    duodeck_core::deck::CloseOutcome::DismissedNotification => {}
                    duodeck_core::deck::CloseOutcome::EscapePanel => {
                        self.press_action(KeyAction::Named(Named::Escape), cx)
                    }
                    duodeck_core::deck::CloseOutcome::CloseWindow => {
                        crate::hypr::dispatch("hl.dsp.window.close()");
                    }
                }
            }
            RoundButton::Mic => {
                let cmd = self.expand(&self.config.mic_command, None);
                crate::hypr::run_sh("mic", &cmd, None);
            }
            RoundButton::Keyboard | RoundButton::ToPad => {}
        }
    }

    fn tile_action(&mut self, t: Tile) {
        match t {
            Tile::App(index) => {
                if let Some(id) = self.pinned.get(index).cloned() {
                    match self.app_by_id(&id).cloned() {
                        Some(entry) => self.launch_app(&entry),
                        None => log::warn!("duodeck: pinned app {id} is gone"),
                    }
                }
            }
            Tile::Plus => {
                self.picker = Some(0);
                self.refresh_deck();
            }
            Tile::Check => {
                self.picker = None;
                self.refresh_deck();
            }
        }
    }
}
