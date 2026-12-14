
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{Context, Task};
use gpui_linux::raw_touch::{RawTouch, RawTouchPhase};

use duodeck_core::config::Config;
use duodeck_core::layout::{hit_test, place, Layer, PlacedKey};
use duodeck_core::repeat::Repeater;
use duodeck_core::state::{KeyboardState, Output};
use duodeck_core::theme::{Theme, ThemeWatcher};
use duodeck_core::visibility::Visibility;
use duodeck_kimpanel::{CandidateState, Kimpanel, PanelEvent, PanelRequest};
use duodeck_core::apps::AppEntry;
use duodeck_core::deck::{deck_layout_opts, DeckLayout, DeckOptions, DeckView};
use duodeck_core::trackpad::{Gesture, PadButton, PadConfig};
use duodeck_vk::{VirtualKeyboard, VirtualPointer};

use duodeck_core::candidates::{hit, layout_bar, BarKind, Slide};
use crate::pad::{toggle_rect, PadTarget};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Keys,
    Pad,
}

impl Default for Mode {
    fn default() -> Self {
        Mode::Pad
    }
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
    pub pad_hold_task: Option<Task<()>>,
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
    /// Full-screen deck (config height 0): Omarchy Pocket-style arrangement.
    pub full: bool,
    pub height: f32,
    pub deck: Option<DeckLayout>,
    /// Gamepad chord layer held (L1 / R1 / both), mirrored from duopad.
    pub legend: Option<duodeck_core::legend::Layer>,
    /// Label currently drawn on the Pad view's workspace-layout button.
    deck_tile_label: Option<String>,
    /// Bar widget ids mirrored into the strip's right end.
    pub bar: Vec<String>,
    /// Built-in tiles plus the installed desktop entries.
    pub apps: Vec<AppEntry>,
    /// Pinned app ids, at most six.
    pub pinned: Vec<String>,
    /// Candidate-bar slide tracking (select on lift, not on landing).
    /// Just pressed Space while converting: keep the strip as a hint instead of
    /// snapping back to the bar icons.
    pub post_space: Option<Instant>,
    pub cand_slide: Slide,
    cand_area: duodeck_core::layout::Rect,
    deck_opts: Option<DeckOptions>,
    pub active_ws: Option<u8>,
    pub status: duodeck_core::status::Status,
    pub font_scale: f32,
    pub visibility: Visibility,
    pub reset_alert: bool,
    pub settings: crate::settings_view::SettingsState,
    pub lock_inputs: Option<[gpui::Entity<gpui_kit::component::input::InputState>; 3]>,
    pub shortcuts_list:
        Option<gpui::Entity<gpui_kit::component::list::ListState<crate::settings_view::ShortcutsDelegate>>>,
    pub settings_subs: Vec<gpui::Subscription>,
    keys_height: f32,
    keys_mode: Option<Mode>,
    theme_watcher: ThemeWatcher,
    pub(crate) _tasks: Vec<Task<()>>,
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
        let full = config.height <= 0.0;
        let font_scale = if full { config.full_font_scale } else { 1.0 };
        let main_output = config.main_output.clone();
        let apps = crate::app_store::load_apps(&config);
        let pinned = crate::app_store::load_pinned();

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
            pad_hold_task: None,
            vk,
            kimpanel,
            candidates: CandidateState::default(),
            chord: None,
            start: Instant::now(),
            width: 0.0,
            last_touch_at: None,
            mode: Mode::default(),
            vp,
            gesture,
            pad_fingers: HashMap::new(),
            pad_held: HashSet::new(),
            full,
            height: 0.0,
            deck: None,
            legend: None,
            deck_tile_label: None,
            bar: Vec::new(),
            apps,
            pinned,
            post_space: None,
            cand_slide: Slide::default(),
            cand_area: duodeck_core::layout::Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 },
            deck_opts: None,
            active_ws: None,
            status: Default::default(),
            font_scale,
            visibility: Visibility::Shown,
            reset_alert: false,
            settings: Default::default(),
            lock_inputs: None,
            shortcuts_list: None,
            settings_subs: Vec::new(),
            keys_height: 0.0,
            keys_mode: None,
            theme_watcher: ThemeWatcher::new(duodeck_core::theme::theme_dir()),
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

        if k.config.keep_cursor_visible {
            crate::hypr::spawn_cursor_keeper();
        }

        // The gamepad chord legend: duopad writes the held shoulder layer to
        // a runtime file; mirror it onto the deck's screen while it is held.
        let legend_path = std::env::var("XDG_RUNTIME_DIR")
            .map(|dir| format!("{dir}/duopad.layer"))
            .unwrap_or_else(|_| "/tmp/duopad.layer".to_string());
        let legend_task = cx.spawn(async move |this, cx| {
            // Compare in the task: an unchanged poll must not wake the UI
            // thread at all (that was a steady idle CPU burn).
            let mut tracker = duodeck_core::legend::LayerTracker::new();
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let now = std::fs::read_to_string(&legend_path)
                    .ok()
                    .and_then(|text| duodeck_core::legend::parse(&text));
                if tracker.offer(now) {
                    let _ = this.update(cx, |this, cx| {
                        this.legend = now;
                        cx.notify();
                    });
                }
            }
        });
        k._tasks.push(legend_task);

        // Theme hot reload: Omarchy rewrites the active theme's colors.toml /
        // shell.toml when the theme or its alphas change. Poll the two small
        // files and repaint without a restart.
        let theme_task = cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(1000))
                .await;
            let reloaded = this
                .update(cx, |this, cx| match this.theme_watcher.poll() {
                    Some(theme) => {
                        this.theme = theme;
                        crate::sync_popover_colors(cx, &this.theme);
                        cx.notify();
                        true
                    }
                    None => false,
                })
                .unwrap_or(false);
            if reloaded {
                log::info!("duodeck: theme reloaded");
            }
        });
        k._tasks.push(theme_task);

        // Pin-list watch: Duo Settings (Shortcuts tab) edits pinned.toml
        // from outside; pick changes up without a restart.
        let pins_task = cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(1000))
                .await;
            let ids = crate::app_store::load_pinned();
            let _ = this.update(cx, |this, cx| {
                if this.pinned != ids {
                    this.pinned = ids;
                    this.refresh_deck();
                    cx.notify();
                }
            });
        });
        k._tasks.push(pins_task);

        // Factory-reset confirmation request: Duo Settings touches a flag
        // file; show the deck's reset alert when it appears.
        let reset_flag = {
            let home = std::env::var_os("HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or_default();
            let dir = home.join(".local/state/duodeck");
            let _ = std::fs::create_dir_all(&dir);
            dir.join("reset-alert.request")
        };
        let settings_flag = reset_flag.with_file_name("settings.request");
        if k.full {
            let reset_task = cx.spawn(async move |this, cx| loop {
                cx.background_executor()
                    .timer(Duration::from_millis(1000))
                    .await;
                if reset_flag.exists() {
                    let _ = std::fs::remove_file(&reset_flag);
                    let _ = this.update(cx, |this, cx| {
                        this.raise_reset_alert(cx);
                    });
                }
                if settings_flag.exists() {
                    let _ = std::fs::remove_file(&settings_flag);
                    let _ = this.update(cx, |this, cx| {
                        this.settings.open = true;
                        this.refresh_settings(cx);
                        cx.notify();
                    });
                }
            });
            k._tasks.push(reset_task);
        }

        // SIGUSR1 shows the deck, SIGUSR2 hides it (wvkbd convention). The
        // handler only records the signal; the surface is touched here.
        let signal_task = cx.spawn(async move |this, cx| {
            // Primary path: signalfd channel (zero idle wakeups). Fallback:
            // poll the handler-recorded number.
            if let Some(rx) = crate::signals::receiver() {
                while let Ok(signal) = rx.recv().await {
                    let _ = this.update(cx, |this, cx| {
                        let visibility = this.visibility.apply(signal);
                        this.set_visibility(visibility, cx);
                    });
                }
            } else {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(100))
                        .await;
                    if let Some(signal) = crate::signals::take_pending() {
                        let _ = this.update(cx, |this, cx| {
                            let visibility = this.visibility.apply(signal);
                            this.set_visibility(visibility, cx);
                        });
                    }
                }
            }
        });
        k._tasks.push(signal_task);

        // When an Omarchy panel maps a dismiss twin above us, remake our
        // layer surface so we sit on top and keep receiving wl_touch.
        let (rs_tx, rs_rx) = async_channel::unbounded::<()>();
        crate::hypr::spawn_layer_restack_watcher(k.config.output.clone(), move || {
            let _ = rs_tx.try_send(());
        });
        let rs_task = cx.spawn(async move |this, cx| {
            while rs_rx.recv().await.is_ok() {
                gpui_linux::layer_restack::request();
                let _ = this.update(cx, |_, cx| cx.notify());
            }
        });
        k._tasks.push(rs_task);

        // Hyprland workspace watcher (full-screen deck's workspace buttons).
        if k.full {
            let (ws_tx, ws_rx) = async_channel::unbounded::<Option<i64>>();
            crate::hypr::spawn_workspace_watcher(main_output, move |id| {
                let _ = ws_tx.try_send(id);
            });
            let ws_task = cx.spawn(async move |this, cx| {
                while let Ok(id) = ws_rx.recv().await {
                    let _ = this.update(cx, |this, cx| {
                        this.active_ws = id
                            .filter(|i| *i > 0)
                            .map(|i| (((i - 1) % 10) + 1) as u8);
                        cx.notify();
                    });
                }
            });
            k._tasks.push(ws_task);
        }

        // Status icons (battery, Wi-Fi, Bluetooth, volume) for the pad view.
        if k.full {
            let (st_tx, st_rx) = async_channel::unbounded::<duodeck_core::status::Status>();
            let interval = std::time::Duration::from_secs(k.config.status_interval_s.max(1));
            crate::status_watch::spawn_status_watcher(interval, move |st| {
                let _ = st_tx.try_send(st);
            });
            let st_task = cx.spawn(async move |this, cx| {
                while let Ok(st) = st_rx.recv().await {
                    let _ = this.update(cx, |this, cx| {
                        this.bar = st.bar.clone();
                        this.status = st;
                        this.refresh_deck();
                        cx.notify();
                    });
                }
            });
            k._tasks.push(st_task);
        }

        k
    }

    /// True while the "press space again" hint should replace the strip.
    pub fn post_space_hint(&self) -> bool {
        const HINT_MS: u128 = 2500;
        self.post_space
            .map(|t| t.elapsed().as_millis() < HINT_MS)
            .unwrap_or(false)
            && !self.composing()
    }

    pub fn composing(&self) -> bool {
        let c = &self.candidates;
        c.table_visible || (c.preedit_visible && !c.preedit.is_empty()) || !c.candidates.is_empty()
    }

    pub fn font_px(&self) -> f32 {
        self.config.font_size * self.font_scale
    }

    pub fn small_font_px(&self) -> f32 {
        self.config.small_font_size * self.font_scale
    }

    pub fn deck_view(&self) -> DeckView {
        match self.mode {
            Mode::Keys => DeckView::Keys,
            Mode::Pad => DeckView::Pad,
        }
    }

    /// Records the viewport size and recomputes the full-screen deck.
    pub fn set_size(&mut self, width: f32, height: f32) {
        self.width = width;
        self.height = height;
        self.refresh_deck();
    }


    pub fn app_by_id(&self, id: &str) -> Option<&AppEntry> {
        self.apps.iter().find(|entry| entry.id == id)
    }

    pub fn refresh_deck(&mut self) {
        if !self.full || self.width <= 0.0 || self.height <= 0.0 {
            self.deck = None;
            return;
        }
        let view = self.deck_view();
        let label = self
            .status
            .layout
            .unwrap_or(duodeck_core::status::WorkspaceLayout::Tiling)
            .icon()
            .to_string();
        let options = DeckOptions {
            tile_width: None,
            bar_icons: self.bar.len(),
            pinned: self.pinned.len(),
        };
        let stale = match &self.deck {
            Some(d) => {
                d.view != view
                    || (d.width - self.width).abs() > 0.5
                    || (d.height - self.height).abs() > 0.5
            }
            None => true,
        } || self.deck_tile_label.as_deref() != Some(label.as_str())
            || self.deck_opts != Some(options);
        if stale {
            // Hug the label ("floating", "scrolling", ...) instead of a fixed
            // 72px slot; the layout clamps it before the bar icons.
            let label_width =
                label.chars().count() as f32 * (self.small_font_px() * 0.62) + 16.0;
            let tile_width = label_width.max(0.0898 * self.width);
            self.deck = Some(deck_layout_opts(
                self.width,
                self.height,
                view,
                &DeckOptions {
                    tile_width: Some(tile_width),
                    ..options
                },
            ));
            self.deck_tile_label = Some(label);
            self.deck_opts = Some(options);
        }
    }

    pub fn ensure_layout(&mut self, width: f32) {
        let layer = self.state.layer();
        let unchanged = (self.keys_width - width).abs() <= 0.5
            && (self.keys_height - self.height).abs() <= 0.5
            && self.keys_layer == Some(layer)
            && self.keys_mode == Some(self.mode);
        if unchanged && (!self.keys.is_empty() || self.full) {
            return;
        }
        if self.full {
            self.refresh_deck();
            let keys_rect = self.deck.as_ref().and_then(|d| d.keys);
            self.keys = match keys_rect {
                Some(r) => place(layer, width, r.y, r.h / 4.0),
                None => Vec::new(),
            };
        } else {
            let height = if self.height > 0.0 { self.height } else { self.config.height };
            let bar_h = self.config.candidate_bar_height;
            self.keys = place(layer, width, bar_h, (height - bar_h) / 4.0);
        }
        self.keys_layer = Some(layer);
        self.keys_width = width;
        self.keys_height = self.height;
        self.keys_mode = Some(self.mode);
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
        static FIRST_TOUCHES: std::sync::atomic::AtomicU32 =
            std::sync::atomic::AtomicU32::new(0);
        if !matches!(phase, RawTouchPhase::Motion)
            && FIRST_TOUCHES.load(std::sync::atomic::Ordering::Relaxed) < 6
        {
            let n = FIRST_TOUCHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            log::info!(
                "duodeck: touch #{n} {phase:?} id={id} at {x:.0},{y:.0} {} ms after start, mode {:?}",
                self.now_ms(),
                self.mode
            );
        }
        if !matches!(phase, RawTouchPhase::Motion) {
            log::debug!("touch {id} {phase:?} {x:.0},{y:.0} mode {:?}", self.mode);
        }
        if self.full {
            match phase {
                RawTouchPhase::Down => self.deck_down(id, x, y, cx),
                RawTouchPhase::Motion => self.deck_motion(id, x, y, cx),
                RawTouchPhase::Up => self.deck_up(id, x, y, cx),
                RawTouchPhase::Cancel => self.deck_cancel(cx),
            }
            cx.notify();
            return;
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

    pub(crate) fn on_down(&mut self, id: i64, x: f32, y: f32, cx: &mut Context<Self>) {
        if !self.full && y < self.config.candidate_bar_height {
            if toggle_rect(self.width, self.config.candidate_bar_height).contains(x, y) {
                self.set_mode(Mode::Pad, cx);
                return;
            }
            let area = self.compact_candidate_area();
            self.cand_down(id, area, x, y);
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

    pub(crate) fn on_motion(&mut self, id: i64, x: f32, y: f32, _cx: &mut Context<Self>) {
        if self.cand_slide.active_for(id) {
            self.cand_motion(id, x, y);
            return;
        }
        if !self.fingers.contains_key(&id) {
            return;
        }
        self.ensure_layout(self.width);
        let new_idx = if !self.full && y < self.config.candidate_bar_height {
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

    pub(crate) fn on_up(&mut self, id: i64, _cx: &mut Context<Self>) {
        if let Some(kind) = self.cand_up(id) {
            self.apply_candidate(kind);
            return;
        }
        self.repeaters.remove(&id);
        if let Some(Some(i)) = self.fingers.remove(&id) {
            self.lit.remove(&i);
        }
    }

    pub(crate) fn on_cancel(&mut self, _cx: &mut Context<Self>) {
        self.cand_cancel();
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

    pub(crate) fn handle_outputs(&mut self, outputs: Vec<Output>, cx: &mut Context<Self>) {
        let mut batch: Vec<Output> = Vec::new();
        for out in outputs {
            let mut do_push = true;
            match &out {
                Output::Key { .. } | Output::Modifiers { .. } | Output::Text(_) => {}
                Output::ImeToggle => {
                    do_push = false;
                    // The label must not wait for the 5s status poll.
                    self.status.ime = self.status.ime.toggle();
                    cx.notify();
                    if let Err(e) =
                        std::process::Command::new("fcitx5-remote").arg("-t").spawn()
                    {
                        log::warn!("fcitx5-remote spawn failed: {e}");
                    }
                }
                Output::Hide => {
                    do_push = false;
                    self.set_visibility(Visibility::Hidden, cx);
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
            let space = batch.iter().any(|out| {
                matches!(out, Output::Key { code: 57, pressed: true })
            });
            let other_key = batch.iter().any(|out| {
                matches!(out, Output::Key { code, pressed: true } if *code != 57)
                    || matches!(out, Output::Text(_))
            });
            if space && self.composing() {
                self.post_space = Some(Instant::now());
                let hint_task = cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(2500))
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        this.post_space = None;
                        cx.notify();
                    });
                });
                self._tasks.push(hint_task);
                cx.notify();
            } else if other_key {
                self.post_space = None;
            }
            if let Some(vk) = &self.vk {
                vk.emit(batch);
            }
        }
        cx.notify();
    }

    pub(crate) fn set_visibility(&mut self, visibility: Visibility, cx: &mut Context<Self>) {
        if self.visibility == visibility {
            return;
        }
        self.visibility = visibility;
        if visibility.is_shown() {
            gpui_linux::layer_visibility::request(true);
            log::info!("duodeck: deck shown");
        } else {
            // Touches never reach a hidden surface, but a finger that lifted
            // during the change must not stay latched.
            self.fingers.clear();
            self.lit.clear();
            self.repeaters.clear();
            gpui_linux::layer_visibility::request(false);
            log::info!("duodeck: deck hidden");
        }
        cx.notify();
    }

    /// Candidate bar of the compact layout (the full deck passes its strip).
    pub(crate) fn compact_candidate_area(&self) -> duodeck_core::layout::Rect {
        let bar_h = self.config.candidate_bar_height;
        duodeck_core::layout::Rect {
            x: 0.0,
            y: 0.0,
            w: (self.width - toggle_rect(self.width, bar_h).w).max(0.0),
            h: bar_h,
        }
    }

    pub(crate) fn candidate_kind_at(
        &self,
        area: duodeck_core::layout::Rect,
        x: f32,
        y: f32,
    ) -> Option<BarKind> {
        let items = layout_bar(
            area.w,
            area.h,
            self.candidates.preedit_visible && !self.candidates.preedit.is_empty(),
            self.candidates.candidates.len(),
            self.candidates.has_prev,
            self.candidates.has_next,
        );
        hit(&items, x - area.x, y - area.y)
    }

    /// Starts a slide on the candidate bar; the cell is only committed on lift.
    pub(crate) fn cand_down(
        &mut self,
        id: i64,
        area: duodeck_core::layout::Rect,
        x: f32,
        y: f32,
    ) -> bool {
        let kind = self.candidate_kind_at(area, x, y);
        if !self.cand_slide.down(id, kind) {
            return false;
        }
        self.cand_area = area;
        true
    }

    pub(crate) fn cand_motion(&mut self, id: i64, x: f32, y: f32) {
        let area = self.cand_area;
        let kind = self.candidate_kind_at(area, x, y);
        self.cand_slide.motion(id, kind);
    }

    pub(crate) fn cand_up(&mut self, id: i64) -> Option<BarKind> {
        self.cand_slide.up(id)
    }

    pub(crate) fn cand_cancel(&mut self) {
        self.cand_slide.cancel();
    }

    pub(crate) fn apply_candidate(&mut self, kind: BarKind) {
        let Some(kp) = &self.kimpanel else {
            return;
        };
        match kind {
            BarKind::Candidate(i) => {
                // The visible list drops mode/annotation chips, so translate
                // the tapped cell back to the IME's lookup-table index.
                let original = self
                    .candidates
                    .orig
                    .get(i)
                    .copied()
                    .unwrap_or(i as i32);
                log::debug!("duodeck: kimpanel select {original} (cell {i})");
                kp.request(PanelRequest::Select(original));
            }
            BarKind::PrevPage => kp.request(PanelRequest::PageUp),
            BarKind::NextPage => kp.request(PanelRequest::PageDown),
            BarKind::Preedit => {}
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
                                        this.status.ime = this.status.ime.toggle();
                                        cx.notify();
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
                                        this.set_visibility(Visibility::Hidden, cx);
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

    pub(crate) fn ensure_pad_hold_task(&mut self, cx: &mut Context<Self>) {
        let prev = self.pad_hold_task.take();
        drop(prev);
        let task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let cont = this
                    .update(cx, |this, cx| {
                        let now = this.now_ms();
                        let outs = this.gesture.tick(now);
                        if !outs.is_empty() {
                            this.emit_pointer(outs);
                        }
                        cx.notify();
                        this.gesture.has_pending_tap_drag()
                    })
                    .unwrap_or(false);
                if !cont {
                    break;
                }
            }
        });
        self.pad_hold_task = Some(task);
    }
}

#[cfg(test)]
mod tests {
    use super::Mode;

    #[test]
    fn starts_in_pad_mode() {
        assert_eq!(Mode::default(), Mode::Pad);
    }
}
