
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{Context, Task};
use gpui_linux::raw_touch::{RawTouch, RawTouchPhase};

use lowerdeck_core::config::Config;
use lowerdeck_core::layout::{hit_test, place, Layer, PlacedKey};
use lowerdeck_core::repeat::Repeater;
use lowerdeck_core::state::{KeyboardState, Output};
use lowerdeck_core::theme::Theme;
use lowerdeck_kimpanel::{CandidateState, Kimpanel, PanelEvent, PanelRequest};
use lowerdeck_core::trackpad::{Gesture, PadButton, PadConfig};
use lowerdeck_vk::{VirtualKeyboard, VirtualPointer};

use crate::candidates::{hit, layout_bar, BarKind};
use crate::pad::{toggle_rect, PadTarget};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Keys,
    Pad,
}

/// Finger id used for the pointer (desktop testing).
const MOUSE_ID: i64 = -1000;

pub struct Keyboard {
    pub config: Config,
    pub theme: Theme,
    pub state: KeyboardState,
    pub keys: Vec<PlacedKey>,
    pub keys_layer: Option<Layer>,
    pub keys_width: f32,
    pub fingers: HashMap<i64, Option<usize>>,
    pub lit: HashSet<usize>,
    pub repeaters: HashMap<i64, (usize, Repeater)>,
    pub repeat_task: Option<Task<()>>,
    pub vk: Option<VirtualKeyboard>,
    pub kimpanel: Option<Kimpanel>,
    pub candidates: CandidateState,
    pub chord: Option<(String, Instant)>,
    pub start: Instant,
    pub width: f32,
    /// Last raw touch; GPUI also turns touch taps into synthetic mouse
    /// clicks, which must not press a key a second time.
    pub last_touch_at: Option<Instant>,
    pub mode: Mode,
    pub vp: Option<VirtualPointer>,
    pub gesture: Gesture,
    pub pad_fingers: HashMap<i64, PadTarget>,
    pub pad_held: HashSet<PadButton>,
    _tasks: Vec<Task<()>>,
}

impl Keyboard {
    pub fn new(
        config: Config,
        theme: Theme,
        touches: Rc<RefCell<VecDeque<RawTouch>>>,
        touch_rx: async_channel::Receiver<()>,
        cx: &mut Context<Keyboard>,
    ) -> Keyboard {
        let vk = match VirtualKeyboard::spawn() {
            Ok(v) => Some(v),
            Err(e) => {
                log::warn!("virtual keyboard spawn failed: {e}");
                None
            }
        };

        let vp = match VirtualPointer::spawn() {
            Ok(v) => Some(v),
            Err(e) => {
                log::warn!("virtual pointer spawn failed: {e}");
                None
            }
        };
        let gesture = Gesture::new(PadConfig::from_config(&config));

        let mut kimpanel: Option<Kimpanel> = None;
        let mut cand_rx: Option<async_channel::Receiver<CandidateState>> = None;
        if config.kimpanel {
            let (tx, rx) = async_channel::bounded::<CandidateState>(64);
            let kp = Kimpanel::spawn(move |ev| match ev {
                PanelEvent::Updated(cs) => {
                    let _ = tx.try_send(cs);
                }
                PanelEvent::Error(e) => {
                    log::warn!("kimpanel error: {e}");
                }
            });
            kimpanel = Some(kp);
            cand_rx = Some(rx);
        }

        let mut k = Keyboard {
            config,
            theme,
            state: KeyboardState::default(),
            keys: Vec::new(),
            keys_layer: None,
            keys_width: 0.0,
            fingers: HashMap::new(),
            lit: HashSet::new(),
            repeaters: HashMap::new(),
            repeat_task: None,
            vk,
            kimpanel,
            candidates: CandidateState::default(),
            chord: None,
            start: Instant::now(),
            width: 0.0,
            last_touch_at: None,
            mode: Mode::Keys,
            vp,
            gesture,
            pad_fingers: HashMap::new(),
            pad_held: HashSet::new(),
            _tasks: Vec::new(),
        };

        // Raw-touch drain task: waits on the wake channel, drains the queue,
        // and feeds touches into the view on the main thread.
        let touches_rc = touches.clone();
        let drain_task = cx.spawn(async move |this, cx| {
            while touch_rx.recv().await.is_ok() {
                let batch: Vec<RawTouch> = {
                    let mut q = touches_rc.borrow_mut();
                    q.drain(..).collect()
                };
                if batch.is_empty() {
                    continue;
                }
                let _ = this.update(cx, |this, cx| {
                    for t in batch {
                        this.touch(t.id, t.phase, t.x, t.y, cx);
                    }
                });
            }
        });
        k._tasks.push(drain_task);

        // Kimpanel candidate updates.
        if let Some(rx) = cand_rx {
            let cand_task = cx.spawn(async move |this, cx| {
                while let Ok(cs) = rx.recv().await {
                    let _ = this.update(cx, |this, cx| {
                        this.candidates = cs;
                        cx.notify();
                    });
                }
            });
            k._tasks.push(cand_task);
        }

        k
    }

    pub fn ensure_layout(&mut self, width: f32) {
        let layer = self.state.layer();
        let width_changed = (self.keys_width - width).abs() > 0.5;
        let layer_changed = self.keys_layer != Some(layer);
        if !width_changed && !layer_changed && !self.keys.is_empty() {
            return;
        }
        let row_height = (self.config.height - self.config.candidate_bar_height) / 4.0;
        self.keys = place(layer, width, self.config.candidate_bar_height, row_height);
        self.keys_layer = Some(layer);
        self.keys_width = width;
    }

    fn recent_touch(&self) -> bool {
        self.last_touch_at
            .map(|t| t.elapsed() < Duration::from_millis(1500))
            .unwrap_or(false)
    }

    pub(crate) fn now_ms(&self) -> u64 {
        Instant::now().duration_since(self.start).as_millis() as u64
    }

    pub fn touch(
        &mut self,
        id: i64,
        phase: RawTouchPhase,
        x: f32,
        y: f32,
        cx: &mut Context<Self>,
    ) {
        if id != MOUSE_ID {
            self.last_touch_at = Some(Instant::now());
        }
        if !matches!(phase, RawTouchPhase::Motion) {
            log::debug!("touch {id} {phase:?} {x:.0},{y:.0} mode {:?}", self.mode);
        }
        if self.mode == Mode::Pad {
            match phase {
                RawTouchPhase::Down => self.pad_down(id, x, y, cx),
                RawTouchPhase::Motion => self.pad_motion(id, x, y, cx),
                RawTouchPhase::Up => self.pad_up(id, cx),
                RawTouchPhase::Cancel => self.pad_cancel(cx),
            }
            cx.notify();
            return;
        }
        match phase {
            RawTouchPhase::Down => self.on_down(id, x, y, cx),
            RawTouchPhase::Motion => self.on_motion(id, x, y, cx),
            RawTouchPhase::Up => self.on_up(id, cx),
            RawTouchPhase::Cancel => self.on_cancel(cx),
        }
        cx.notify();
    }

    pub fn mouse_down(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        log::debug!("mouse down {x:.0},{y:.0} recent_touch {}", self.recent_touch());
        if self.recent_touch() {
            return;
        }
        self.touch(MOUSE_ID, RawTouchPhase::Down, x, y, cx);
    }

    pub fn mouse_up(&mut self, cx: &mut Context<Self>) {
        if !self.fingers.contains_key(&MOUSE_ID) && !self.pad_fingers.contains_key(&MOUSE_ID) {
            return;
        }
        self.touch(MOUSE_ID, RawTouchPhase::Up, 0.0, 0.0, cx);
    }

    fn on_down(&mut self, id: i64, x: f32, y: f32, cx: &mut Context<Self>) {
        if y < self.config.candidate_bar_height {
            if toggle_rect(self.width, self.config.candidate_bar_height).contains(x, y) {
                self.set_mode(Mode::Pad, cx);
                return;
            }
            self.handle_candidate_tap(x, y);
            return;
        }
        self.ensure_layout(self.width);
        let idx = hit_test(&self.keys, x, y);
        match idx {
            Some(i) => {
                self.lit.insert(i);
                self.fingers.insert(id, Some(i));
                self.press_key(i, cx);
                let repeat = self.keys.get(i).map(|k| k.def.repeat).unwrap_or(false);
                if repeat {
                    let mut r = Repeater::new(
                        self.config.repeat_delay_ms,
                        self.config.repeat_interval_ms,
                        self.config.repeat_max,
                    );
                    r.start(self.now_ms());
                    self.repeaters.insert(id, (i, r));
                    self.ensure_repeat_task(cx);
                }
            }
            None => {
                self.fingers.insert(id, None);
            }
        }
    }

    fn on_motion(&mut self, id: i64, x: f32, y: f32, _cx: &mut Context<Self>) {
        if !self.fingers.contains_key(&id) {
            return;
        }
        self.ensure_layout(self.width);
        let new_idx = if y < self.config.candidate_bar_height {
            None
        } else {
            hit_test(&self.keys, x, y)
        };
        if let Some(old) = self.fingers.get(&id).copied().flatten() {
            self.lit.remove(&old);
        }
        if let Some(i) = new_idx {
            self.lit.insert(i);
        }
        self.fingers.insert(id, new_idx);
        let should_stop = if let Some((old_idx, _)) = self.repeaters.get(&id) {
            Some(*old_idx) != new_idx
        } else {
            false
        };
        if should_stop {
            self.repeaters.remove(&id);
        }
    }

    fn on_up(&mut self, id: i64, _cx: &mut Context<Self>) {
        self.repeaters.remove(&id);
        if let Some(Some(i)) = self.fingers.remove(&id) {
            self.lit.remove(&i);
        }
    }

    fn on_cancel(&mut self, _cx: &mut Context<Self>) {
        self.fingers.clear();
        self.lit.clear();
        self.repeaters.clear();
    }

    fn press_key(&mut self, idx: usize, cx: &mut Context<Self>) {
        let (action, shifted) = match self.keys.get(idx) {
            Some(k) => (k.def.action.clone(), k.def.shifted_char),
            None => return,
        };
        if let Some(label) = self.state.chord_label(&action) {
            self.chord = Some((label, Instant::now()));
        }
        let now = self.now_ms();
        let outputs = self.state.press(&action, shifted, now);
        self.handle_outputs(outputs, cx);
    }

    fn handle_outputs(&mut self, outputs: Vec<Output>, cx: &mut Context<Self>) {
        let mut batch: Vec<Output> = Vec::new();
        for out in outputs {
            let mut do_push = true;
            match &out {
                Output::Key { .. } | Output::Modifiers { .. } | Output::Text(_) => {}
                Output::ImeToggle => {
                    do_push = false;
                    if let Err(e) =
                        std::process::Command::new("fcitx5-remote").arg("-t").spawn()
                    {
                        log::warn!("fcitx5-remote spawn failed: {e}");
                    }
                }
                Output::Hide => {
                    do_push = false;
                    log::info!("lowerdeck: Hide requested (stub)");
                }
                Output::SwitchedLayer(_) => {
                    do_push = false;
                    // Force a layout rebuild on next ensure_layout.
                    self.keys_layer = None;
                }
            }
            if do_push {
                batch.push(out);
            }
        }
        if !batch.is_empty() {
            if let Some(vk) = &self.vk {
                vk.emit(batch);
            }
        }
        cx.notify();
    }

    fn handle_candidate_tap(&mut self, x: f32, y: f32) {
        let Some(kp) = &self.kimpanel else {
            return;
        };
        let items = layout_bar(
            self.width - toggle_rect(self.width, self.config.candidate_bar_height).w,
            self.config.candidate_bar_height,
            self.candidates.preedit_visible && !self.candidates.preedit.is_empty(),
            self.candidates.candidates.len(),
            self.candidates.has_prev,
            self.candidates.has_next,
        );
        if let Some(kind) = hit(&items, x, y) {
            match kind {
                BarKind::Candidate(i) => kp.request(PanelRequest::Select(i as i32)),
                BarKind::PrevPage => kp.request(PanelRequest::PageUp),
                BarKind::NextPage => kp.request(PanelRequest::PageDown),
                BarKind::Preedit => {}
            }
        }
    }

    fn ensure_repeat_task(&mut self, cx: &mut Context<Self>) {
        // Replace any previous (possibly finished) task.
        let prev = self.repeat_task.take();
        drop(prev);
        let task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let cont = this
                    .update(cx, |this, cx| {
                        let now = this.now_ms();
                        let mut any = false;
                        let mut presses: Vec<usize> = Vec::new();
                        for v in this.repeaters.values_mut() {
                            let (idx, rep) = v;
                            if rep.is_active() {
                                any = true;
                                let n = rep.poll(now);
                                for _ in 0..n {
                                    presses.push(*idx);
                                }
                            }
                        }
                        for idx in presses {
                            let (action, shifted) = match this.keys.get(idx) {
                                Some(k) => (k.def.action.clone(), k.def.shifted_char),
                                None => continue,
                            };
                            let outputs = this.state.press(&action, shifted, now);
                            let mut batch: Vec<Output> = Vec::new();
                            for out in outputs {
                                let mut do_push = true;
                                match &out {
                                    Output::Key { .. }
                                    | Output::Modifiers { .. }
                                    | Output::Text(_) => {}
                                    Output::ImeToggle => {
                                        do_push = false;
                                        if let Err(e) = std::process::Command::new(
                                            "fcitx5-remote",
                                        )
                                        .arg("-t")
                                        .spawn()
                                        {
                                            log::warn!("fcitx5-remote spawn failed: {e}");
                                        }
                                    }
                                    Output::Hide => {
                                        do_push = false;
                                    }
                                    Output::SwitchedLayer(_) => {
                                        do_push = false;
                                        this.keys_layer = None;
                                    }
                                }
                                if do_push {
                                    batch.push(out);
                                }
                            }
                            if !batch.is_empty() {
                                if let Some(vk) = &this.vk {
                                    vk.emit(batch);
                                }
                            }
                        }
                        cx.notify();
                        any
                    })
                    .unwrap_or(false);
                if !cont {
                    break;
                }
            }
        });
        self.repeat_task = Some(task);
    }
}
