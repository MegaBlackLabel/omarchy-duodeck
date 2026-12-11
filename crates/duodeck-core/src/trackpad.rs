// SPDX-License-Identifier: GPL-3.0-or-later

use crate::config::Config;
use crate::layout::Rect;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

impl Button {
    pub fn code(self) -> u32 {
        match self {
            Button::Left => 0x110,
            Button::Right => 0x111,
            Button::Middle => 0x112,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flick {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PointerOut {
    Motion { dx: f64, dy: f64 },
    Button { button: Button, pressed: bool },
    Scroll { dx: f64, dy: f64 },
    ScrollStop,
    /// Wheel-style steps from a three-finger swipe; dy > 0 = scroll down, dx > 0 = right.
    ScrollDiscrete { dx: i32, dy: i32 },
    /// A fast horizontal one-finger swipe; the app turns this into IME
    /// space shifts while converting.
    Flick(Flick),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadConfig {
    pub sensitivity: f32,
    pub acceleration: f32,
    pub scroll_speed: f32,
    pub natural_scroll: bool,
    pub tap_ms: u64,
    pub tap_slop: f32,
    pub tap_drag: bool,
    pub tap_drag_ms: u64,
    /// How long the second touch must stay within `tap_slop` before tap-drag engages.
    pub tap_drag_hold_ms: u64,
    /// Hold a single touch still this long, then move to drag with the button held.
    pub long_press_drag_ms: u64,
    /// Hold two fingers still this long to open the context menu,
    /// then drag and release to pick an item.
    pub menu_hold_ms: u64,
    /// Max centroid drift while the two-finger hold arms.
    pub menu_hold_slop: f32,
    /// Finger travel (px, mean of the fingers) per wheel step of a three-finger swipe.
    pub swipe_step: f32,
    pub ghost_ms: u64,
    pub ghost_distance: f32,
}

impl Default for PadConfig {
    fn default() -> Self {
        Self {
            sensitivity: 1.0,
            acceleration: 1.0,
            scroll_speed: 1.0,
            natural_scroll: true,
            tap_ms: 200,
            tap_slop: 8.0,
            tap_drag: true,
            tap_drag_ms: 200,
            tap_drag_hold_ms: 180,
            long_press_drag_ms: 800,
            menu_hold_ms: 350,
            menu_hold_slop: 24.0,
            swipe_step: 30.0,
            ghost_ms: 30,
            ghost_distance: 30.0,
        }
    }
}

impl PadConfig {
    pub fn from_config(c: &Config) -> Self {
        Self {
            sensitivity: c.pad_sensitivity,
            acceleration: c.pad_acceleration,
            scroll_speed: c.scroll_speed,
            natural_scroll: c.natural_scroll,
            tap_ms: c.tap_ms,
            tap_slop: c.tap_slop,
            tap_drag: c.tap_drag,
            tap_drag_ms: c.tap_drag_ms,
            tap_drag_hold_ms: c.tap_drag_hold_ms,
            long_press_drag_ms: c.long_press_drag_ms,
            menu_hold_ms: c.pad_menu_hold_ms,
            menu_hold_slop: c.tap_slop * 3.0,
            swipe_step: c.swipe_step,
            ghost_ms: c.ghost_ms,
            ghost_distance: c.ghost_distance,
        }
    }
}

pub fn gain(cfg: &PadConfig, speed_px_per_ms: f32) -> f32 {
    let t = ((speed_px_per_ms - 0.05) / 0.95).clamp(0.0, 1.0);
    cfg.sensitivity * (1.1 + cfg.acceleration * 2.1 * t)
}

/// A one-finger swipe shorter than this is still pointer motion.
pub const FLICK_MIN_DISTANCE: f32 = 28.0;
/// Horizontal travel must dominate vertical by this factor.
pub const FLICK_DOMINANCE: f32 = 1.5;
/// Slower swipes are pointer drags, not flicks.
pub const FLICK_MAX_MS: u64 = 300;

#[derive(Clone, Copy, Debug)]
struct Finger {
    start_x: f32,
    start_y: f32,
    last_x: f32,
    last_y: f32,
    last_t: u64,
    down_t: u64,
    confirmed: bool,
}

pub struct Gesture {
    cfg: PadConfig,
    fingers: HashMap<i64, Finger>,
    gesture_start: u64,
    max_fingers: usize,
    moved: bool,
    multi: bool,
    scrolling: bool,
    scroll_travel_x: f32,
    scroll_travel_y: f32,
    swipe_acc_x: f32,
    swipe_acc_y: f32,
    drag: bool,
    drag_id: Option<i64>,
    drag_button_held: bool,
    drag_happened: bool,
    drag_pending: bool,
    last_tap_up: Option<u64>,
    /// Enabled by the app while the IME is converting.
    flick: bool,
    flicking: bool,
    flick_dir: Flick,
    /// Two-finger hold fired a right click; sliding moves the pointer
    /// and lifting the fingers clicks under it (context-menu picking).
    menu_drag: bool,
    menu_dead: bool,
    menu_travel_x: f32,
    menu_travel_y: f32,
}

impl Gesture {
    pub fn new(cfg: PadConfig) -> Self {
        Self {
            cfg,
            fingers: HashMap::new(),
            gesture_start: 0,
            max_fingers: 0,
            moved: false,
            multi: false,
            scrolling: false,
            scroll_travel_x: 0.0,
            scroll_travel_y: 0.0,
            swipe_acc_x: 0.0,
            swipe_acc_y: 0.0,
            drag: false,
            drag_id: None,
            drag_button_held: false,
            drag_happened: false,
            drag_pending: false,
            last_tap_up: None,
            flick: false,
            flicking: false,
            flick_dir: Flick::Right,
            menu_drag: false,
            menu_dead: false,
            menu_travel_x: 0.0,
            menu_travel_y: 0.0,
        }
    }

    pub fn set_config(&mut self, cfg: PadConfig) {
        self.cfg = cfg;
    }

    /// While the IME is converting, a fast horizontal one-finger swipe turns
    /// into a candidate shift instead of pointer travel.
    pub fn set_flick(&mut self, enabled: bool) {
        self.flick = enabled;
        if !enabled {
            self.flicking = false;
        }
    }

    fn confirmed_count(&self) -> usize {
        self.fingers.values().filter(|f| f.confirmed).count()
    }

    fn promote_unconfirmed(&mut self, t_ms: u64) {
        loop {
            let confirmed_positions: Vec<(f32, f32)> = self
                .fingers
                .values()
                .filter(|f| f.confirmed)
                .map(|f| (f.last_x, f.last_y))
                .collect();

            if confirmed_positions.is_empty() {
                break;
            }

            let mut promote_id = None;
            for (&id, f) in self.fingers.iter() {
                if f.confirmed {
                    continue;
                }
                if t_ms.saturating_sub(f.down_t) < self.cfg.ghost_ms {
                    continue;
                }

                let mut min_d2 = f32::INFINITY;
                for &(cx, cy) in &confirmed_positions {
                    let dx = f.last_x - cx;
                    let dy = f.last_y - cy;
                    let d2 = dx * dx + dy * dy;
                    if d2 < min_d2 {
                        min_d2 = d2;
                    }
                }

                let gd = self.cfg.ghost_distance;
                if min_d2 >= gd * gd {
                    promote_id = Some(id);
                    break;
                }
            }

            let Some(id) = promote_id else {
                break;
            };

            if let Some(f) = self.fingers.get_mut(&id) {
                f.confirmed = true;
            }

            let cc = self.confirmed_count();
            if !self.drag {
                self.multi = true;
            }
            if cc > self.max_fingers {
                self.max_fingers = cc;
            }
        }
    }

    fn reset_gesture(&mut self) {
        self.fingers.clear();
        self.gesture_start = 0;
        self.max_fingers = 0;
        self.moved = false;
        self.multi = false;
        self.scrolling = false;
        self.scroll_travel_x = 0.0;
        self.scroll_travel_y = 0.0;
        self.swipe_acc_x = 0.0;
        self.swipe_acc_y = 0.0;
        self.drag = false;
        self.drag_id = None;
        self.drag_button_held = false;
        self.drag_happened = false;
        self.drag_pending = false;
        self.flicking = false;
        self.menu_drag = false;
        self.menu_dead = false;
        self.menu_travel_x = 0.0;
        self.menu_travel_y = 0.0;
    }

    pub fn down(&mut self, id: i64, x: f32, y: f32, t_ms: u64) -> Vec<PointerOut> {
        if self.fingers.contains_key(&id) {
            return self.motion(id, x, y, t_ms);
        }

        let out = Vec::new();
        let is_new_gesture = self.fingers.is_empty();

        if is_new_gesture {
            self.gesture_start = t_ms;
            self.max_fingers = 0;
            self.moved = false;
            self.multi = false;
            self.scrolling = false;
            self.scroll_travel_x = 0.0;
            self.scroll_travel_y = 0.0;
            self.swipe_acc_x = 0.0;
            self.swipe_acc_y = 0.0;
            self.drag = false;
            self.drag_id = None;
            self.drag_button_held = false;
            self.drag_happened = false;
            self.drag_pending = false;
            self.flicking = false;
            self.menu_drag = false;
            self.menu_dead = false;
            self.menu_travel_x = 0.0;
            self.menu_travel_y = 0.0;

            if let Some(lt) = self.last_tap_up.take() {
                if self.cfg.tap_drag && t_ms >= lt && t_ms - lt <= self.cfg.tap_drag_ms {
                    // Do not press on the second touch-down. Hold-to-engage
                    // (tick/motion) or a quick lift (second click) decides later.
                    self.drag_pending = true;
                    self.drag_id = Some(id);
                }
            }
        }

        let confirmed = is_new_gesture || self.drag || self.drag_happened || self.drag_pending;

        self.fingers.insert(
            id,
            Finger {
                start_x: x,
                start_y: y,
                last_x: x,
                last_y: y,
                last_t: t_ms,
                down_t: t_ms,
                confirmed,
            },
        );

        if confirmed {
            let cc = self.confirmed_count();
            if cc > self.max_fingers {
                self.max_fingers = cc;
            }
        }

        out
    }

    pub fn motion(&mut self, id: i64, x: f32, y: f32, t_ms: u64) -> Vec<PointerOut> {
        self.promote_unconfirmed(t_ms);

        let Some(f) = self.fingers.get(&id).copied() else {
            return Vec::new();
        };

        if !f.confirmed {
            if let Some(fp) = self.fingers.get_mut(&id) {
                fp.last_x = x;
                fp.last_y = y;
                fp.last_t = t_ms;
            }
            return Vec::new();
        }

        let mut out = Vec::new();

        if self.drag_pending && Some(id) == self.drag_id {
            let dist = {
                let dx = x - f.start_x;
                let dy = y - f.start_y;
                (dx * dx + dy * dy).sqrt()
            };
            let elapsed = t_ms.saturating_sub(f.down_t);
            if elapsed >= self.cfg.tap_drag_hold_ms {
                self.engage_drag();
                out.push(PointerOut::Button {
                    button: Button::Left,
                    pressed: true,
                });
                // Fall through to the drag motion path below.
            } else if dist > self.cfg.tap_slop {
                self.drag_pending = false;
                self.drag_id = None;
                // Fall through to ordinary single-finger pointer motion.
            } else {
                if let Some(fp) = self.fingers.get_mut(&id) {
                    fp.last_x = x;
                    fp.last_y = y;
                    fp.last_t = t_ms;
                }
                return out;
            }
        }

        if self.drag {
            if Some(id) != self.drag_id {
                if let Some(fp) = self.fingers.get_mut(&id) {
                    fp.last_x = x;
                    fp.last_y = y;
                    fp.last_t = t_ms;
                }
                return out;
            }

            let dx = x - f.last_x;
            let dy = y - f.last_y;
            let dt = t_ms.saturating_sub(f.last_t).max(1) as f32;
            let speed = (dx * dx + dy * dy).sqrt() / dt;
            let g = gain(&self.cfg, speed);
            out.push(PointerOut::Motion {
                dx: (dx * g) as f64,
                dy: (dy * g) as f64,
            });

            if let Some(fp) = self.fingers.get_mut(&id) {
                fp.last_x = x;
                fp.last_y = y;
                fp.last_t = t_ms;
            }
            return out;
        }

        if self.drag_happened {
            if let Some(fp) = self.fingers.get_mut(&id) {
                fp.last_x = x;
                fp.last_y = y;
                fp.last_t = t_ms;
            }
            return out;
        }

        if self.multi {
            if self.menu_drag && self.confirmed_count() > 2 {
                self.menu_drag = false;
            }
            if self.menu_drag || self.try_fire_menu_hold(t_ms) {
                let dx = x - f.last_x;
                let dy = y - f.last_y;
                let n = self.confirmed_count().max(1) as f32;
                let mean_x = dx / n;
                let mean_y = dy / n;
                self.menu_travel_x += mean_x;
                self.menu_travel_y += mean_y;
                if mean_x != 0.0 || mean_y != 0.0 {
                    out.push(PointerOut::Motion {
                        dx: mean_x as f64,
                        dy: mean_y as f64,
                    });
                }
                if let Some(fp) = self.fingers.get_mut(&id) {
                    fp.last_x = x;
                    fp.last_y = y;
                    fp.last_t = t_ms;
                }
                return out;
            }
            if self.confirmed_count() == 2
                && self.menu_centroid_displacement() > self.cfg.menu_hold_slop
            {
                self.menu_dead = true;
            }
            let dx = x - f.last_x;
            let dy = y - f.last_y;
            let n = self.confirmed_count() as f32;
            let mean_x = dx / n;
            let mean_y = dy / n;

            self.scroll_travel_x += mean_x;
            self.scroll_travel_y += mean_y;

            if !self.scrolling {
                let len = (self.scroll_travel_x * self.scroll_travel_x
                    + self.scroll_travel_y * self.scroll_travel_y)
                    .sqrt();
                if len > self.cfg.tap_slop {
                    self.scrolling = true;
                    self.moved = true;
                }
            }

            if self.scrolling && self.max_fingers >= 3 {
                // Three-finger swipe: wheel steps along the dominant axis.
                self.swipe_acc_x += mean_x;
                self.swipe_acc_y += mean_y;
                let step = self.cfg.swipe_step.max(1.0);
                let sign = if self.cfg.natural_scroll { -1.0 } else { 1.0 };
                if self.swipe_acc_y.abs() >= self.swipe_acc_x.abs() {
                    let n = (self.swipe_acc_y / step).trunc();
                    if n != 0.0 {
                        self.swipe_acc_y -= n * step;
                        self.swipe_acc_x = 0.0;
                        out.push(PointerOut::ScrollDiscrete {
                            dx: 0,
                            dy: (n * sign) as i32,
                        });
                    }
                } else {
                    let n = (self.swipe_acc_x / step).trunc();
                    if n != 0.0 {
                        self.swipe_acc_x -= n * step;
                        self.swipe_acc_y = 0.0;
                        out.push(PointerOut::ScrollDiscrete {
                            dx: (n * sign) as i32,
                            dy: 0,
                        });
                    }
                }
            } else if self.scrolling {
                let (out_dx, out_dy) = if self.cfg.natural_scroll {
                    (-mean_x * self.cfg.scroll_speed, -mean_y * self.cfg.scroll_speed)
                } else {
                    (mean_x * self.cfg.scroll_speed, mean_y * self.cfg.scroll_speed)
                };
                out.push(PointerOut::Scroll {
                    dx: out_dx as f64,
                    dy: out_dy as f64,
                });
            }

            if let Some(fp) = self.fingers.get_mut(&id) {
                fp.last_x = x;
                fp.last_y = y;
                fp.last_t = t_ms;
            }
            return out;
        }

        if self.flicking {
            if let Some(fp) = self.fingers.get_mut(&id) {
                fp.last_x = x;
                fp.last_y = y;
                fp.last_t = t_ms;
            }
            return out;
        }

        if self.flick && self.max_fingers == 1 {
            let total_x = x - f.start_x;
            let total_y = y - f.start_y;
            let elapsed = t_ms.saturating_sub(f.down_t);
            if total_x.abs() >= FLICK_MIN_DISTANCE
                && total_x.abs() >= total_y.abs() * FLICK_DOMINANCE
                && elapsed <= FLICK_MAX_MS
            {
                self.flicking = true;
                self.flick_dir = if total_x > 0.0 { Flick::Right } else { Flick::Left };
                self.moved = true;
                if let Some(fp) = self.fingers.get_mut(&id) {
                    fp.last_x = x;
                    fp.last_y = y;
                    fp.last_t = t_ms;
                }
                return out;
            }
        }

        // Single-finger pointer motion.
        let dx = x - f.last_x;
        let dy = y - f.last_y;
        let dt = t_ms.saturating_sub(f.last_t).max(1) as f32;

        if let Some(fp) = self.fingers.get_mut(&id) {
            fp.last_x = x;
            fp.last_y = y;
            fp.last_t = t_ms;
        }

        if !self.moved {
            let dist_x = x - f.start_x;
            let dist_y = y - f.start_y;
            let dist = (dist_x * dist_x + dist_y * dist_y).sqrt();
            if dist > self.cfg.tap_slop {
                self.moved = true;
            } else {
                return out;
            }
        }

        if self.moved {
            let speed = (dx * dx + dy * dy).sqrt() / dt;
            let g = gain(&self.cfg, speed);
            out.push(PointerOut::Motion {
                dx: (dx * g) as f64,
                dy: (dy * g) as f64,
            });
        }

        out
    }

    pub fn up(&mut self, id: i64, t_ms: u64) -> Vec<PointerOut> {
        self.promote_unconfirmed(t_ms);

        let Some(was_confirmed) = self.fingers.get(&id).map(|f| f.confirmed) else {
            return Vec::new();
        };

        if !was_confirmed {
            self.fingers.remove(&id);
            if self.fingers.is_empty() {
                self.reset_gesture();
            }
            return Vec::new();
        }

        self.fingers.remove(&id);

        let mut out = Vec::new();

        if self.drag_pending && Some(id) == self.drag_id {
            self.drag_pending = false;
            self.drag_id = None;
            out.push(PointerOut::Button {
                button: Button::Left,
                pressed: true,
            });
            out.push(PointerOut::Button {
                button: Button::Left,
                pressed: false,
            });
            if self.fingers.is_empty() {
                self.reset_gesture();
            }
            return out;
        }

        if self.drag {
            if Some(id) == self.drag_id {
                self.drag_button_held = false;
                self.drag = false;
                self.drag_id = None;
                out.push(PointerOut::Button {
                    button: Button::Left,
                    pressed: false,
                });
                if self.fingers.is_empty() {
                    self.reset_gesture();
                }
                return out;
            } else {
                if self.fingers.is_empty() {
                    self.reset_gesture();
                }
                return out;
            }
        }

        if self.menu_drag {
            if self.fingers.is_empty() {
                let travel =
                    (self.menu_travel_x * self.menu_travel_x + self.menu_travel_y * self.menu_travel_y)
                        .sqrt();
                self.menu_drag = false;
                if travel > self.cfg.menu_hold_slop && self.max_fingers == 2 {
                    out.push(PointerOut::Button {
                        button: Button::Left,
                        pressed: true,
                    });
                    out.push(PointerOut::Button {
                        button: Button::Left,
                        pressed: false,
                    });
                }
                self.reset_gesture();
            }
            return out;
        }

        if self.fingers.is_empty() {
            let duration = t_ms.saturating_sub(self.gesture_start);

            if self.flicking {
                self.flicking = false;
                out.push(PointerOut::Flick(self.flick_dir));
                self.reset_gesture();
                return out;
            }

            if self.drag_happened {
                // no click
            } else if self.multi {
                if self.scrolling && self.max_fingers >= 3 {
                    // discrete swipe: nothing to stop
                } else if self.scrolling {
                    out.push(PointerOut::ScrollStop);
                } else if duration <= self.cfg.tap_ms {
                    if self.max_fingers == 2 {
                        out.push(PointerOut::Button {
                            button: Button::Right,
                            pressed: true,
                        });
                        out.push(PointerOut::Button {
                            button: Button::Right,
                            pressed: false,
                        });
                    } else if self.max_fingers >= 3 {
                        out.push(PointerOut::Button {
                            button: Button::Middle,
                            pressed: true,
                        });
                        out.push(PointerOut::Button {
                            button: Button::Middle,
                            pressed: false,
                        });
                    }
                }
            } else {
                if self.max_fingers == 1 && !self.moved && duration <= self.cfg.tap_ms {
                    out.push(PointerOut::Button {
                        button: Button::Left,
                        pressed: true,
                    });
                    out.push(PointerOut::Button {
                        button: Button::Left,
                        pressed: false,
                    });
                    if self.cfg.tap_drag {
                        self.last_tap_up = Some(t_ms);
                    }
                }
            }

            self.reset_gesture();
        }

        out
    }

    pub fn cancel(&mut self) -> Vec<PointerOut> {
        let mut out = Vec::new();
        if self.drag_button_held {
            out.push(PointerOut::Button {
                button: Button::Left,
                pressed: false,
            });
        }
        self.fingers.clear();
        self.reset_gesture();
        self.last_tap_up = None;
        out
    }

    pub fn active(&self) -> bool {
        !self.fingers.is_empty()
    }

    pub fn has_pending_tap_drag(&self) -> bool {
        if self.drag_pending {
            return true;
        }
        if self.menu_drag
            || (!self.menu_dead && !self.scrolling && self.confirmed_count() == 2)
        {
            return true;
        }
        !self.drag
            && !self.drag_happened
            && !self.multi
            && self.confirmed_count() == 1
            && self.fingers.values().any(|f| f.confirmed)
    }

    /// Distance between the confirmed fingers' start centroid and their
    /// current centroid.
    fn menu_centroid_displacement(&self) -> f32 {
        let mut sx = 0.0;
        let mut sy = 0.0;
        let mut lx = 0.0;
        let mut ly = 0.0;
        let mut n = 0.0;
        for f in self.fingers.values().filter(|f| f.confirmed) {
            sx += f.start_x;
            sy += f.start_y;
            lx += f.last_x;
            ly += f.last_y;
            n += 1.0;
        }
        if n == 0.0 {
            return 0.0;
        }
        let dx = lx / n - sx / n;
        let dy = ly / n - sy / n;
        (dx * dx + dy * dy).sqrt()
    }

    /// Fire the two-finger hold once both fingers have stayed still past
    /// `menu_hold_ms`. Any earlier slide (scroll intent) disarms it.
    fn try_fire_menu_hold(&mut self, t_ms: u64) -> bool {
        if self.menu_drag
            || self.menu_dead
            || self.drag_pending
            || self.drag
            || self.drag_happened
            || self.scrolling
            || self.flicking
        {
            return false;
        }
        let mut count = 0usize;
        let mut t0 = 0u64;
        for f in self.fingers.values().filter(|f| f.confirmed) {
            count += 1;
            t0 = t0.max(f.down_t);
        }
        if count != 2 {
            return false;
        }
        if t_ms.saturating_sub(t0) < self.cfg.menu_hold_ms {
            return false;
        }
        if self.menu_centroid_displacement() > self.cfg.menu_hold_slop {
            self.menu_dead = true;
            return false;
        }
        self.menu_drag = true;
        self.menu_travel_x = 0.0;
        self.menu_travel_y = 0.0;
        true
    }

    fn engage_drag(&mut self) {
        self.drag_pending = false;
        self.drag = true;
        self.drag_button_held = true;
        self.drag_happened = true;
    }

    /// Engage delayed tap-drag once the second touch has stayed within slop
    /// for `tap_drag_hold_ms`. Safe to call at any time.
    pub fn tick(&mut self, t_ms: u64) -> Vec<PointerOut> {
        self.promote_unconfirmed(t_ms);
        if self.try_fire_menu_hold(t_ms) {
            return vec![
                PointerOut::Button {
                    button: Button::Right,
                    pressed: true,
                },
                PointerOut::Button {
                    button: Button::Right,
                    pressed: false,
                },
            ];
        }
        if !self.drag_pending {
            // Long-press drag: a single touch held still past the threshold
            // engages the button so the following move drags.
            if self.drag || self.drag_happened || self.multi || self.confirmed_count() != 1 {
                return Vec::new();
            }
            let Some((&id, f)) = self.fingers.iter().next() else {
                return Vec::new();
            };
            if !f.confirmed || t_ms.saturating_sub(f.down_t) < self.cfg.long_press_drag_ms {
                return Vec::new();
            }
            let dx = f.last_x - f.start_x;
            let dy = f.last_y - f.start_y;
            if (dx * dx + dy * dy).sqrt() > self.cfg.tap_slop {
                return Vec::new();
            }
            self.drag_id = Some(id);
            self.engage_drag();
            return vec![PointerOut::Button {
                button: Button::Left,
                pressed: true,
            }];
        }
        let Some(id) = self.drag_id else {
            return Vec::new();
        };
        let Some(f) = self.fingers.get(&id).copied() else {
            return Vec::new();
        };
        let dist = {
            let dx = f.last_x - f.start_x;
            let dy = f.last_y - f.start_y;
            (dx * dx + dy * dy).sqrt()
        };
        if dist > self.cfg.tap_slop {
            return Vec::new();
        }
        if t_ms.saturating_sub(f.down_t) < self.cfg.tap_drag_hold_ms {
            return Vec::new();
        }
        self.engage_drag();
        vec![PointerOut::Button {
            button: Button::Left,
            pressed: true,
        }]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PadButton {
    Left,
    Middle,
    Right,
    Keyboard,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PadLayout {
    pub surface: Rect,
    pub buttons: Vec<(PadButton, Rect)>,
}

pub fn pad_layout(width: f32, height: f32, bar_h: f32) -> PadLayout {
    let row_h = ((height - bar_h) / 3.0).min(64.0);
    let surface = Rect {
        x: 0.0,
        y: bar_h,
        w: width,
        h: height - bar_h - row_h,
    };

    let y = height - row_h;
    let x_mid = width * 38.0 / 100.0;
    let x_right = width * 54.0 / 100.0;
    let x_kb = width * 90.0 / 100.0;

    let buttons = vec![
        (
            PadButton::Left,
            Rect {
                x: 0.0,
                y,
                w: x_mid,
                h: row_h,
            },
        ),
        (
            PadButton::Middle,
            Rect {
                x: x_mid,
                y,
                w: x_right - x_mid,
                h: row_h,
            },
        ),
        (
            PadButton::Right,
            Rect {
                x: x_right,
                y,
                w: x_kb - x_right,
                h: row_h,
            },
        ),
        (
            PadButton::Keyboard,
            Rect {
                x: x_kb,
                y,
                w: width - x_kb,
                h: row_h,
            },
        ),
    ];

    PadLayout { surface, buttons }
}

pub fn hit_button(layout: &PadLayout, x: f32, y: f32) -> Option<PadButton> {
    for (btn, rect) in &layout.buttons {
        if rect.contains(x, y) {
            return Some(*btn);
        }
    }
    None
}

impl PadButton {
    pub fn button(self) -> Option<Button> {
        match self {
            PadButton::Left => Some(Button::Left),
            PadButton::Middle => Some(Button::Middle),
            PadButton::Right => Some(Button::Right),
            PadButton::Keyboard => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PadButton::Left => "L",
            PadButton::Middle => "M",
            PadButton::Right => "R",
            PadButton::Keyboard => "⌨",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg_accel0() -> PadConfig {
        PadConfig {
            acceleration: 0.0,
            ..Default::default()
        }
    }

    #[test]
    fn gain_range() {
        let cfg = PadConfig {
            acceleration: 1.0,
            ..Default::default()
        };
        assert!((gain(&cfg, 0.0) - 1.1).abs() < 1e-6);
        assert!((gain(&cfg, 1.0) - 3.2).abs() < 1e-6);
        assert!((gain(&cfg, 5.0) - 3.2).abs() < 1e-6);

        let cfg0 = PadConfig {
            acceleration: 0.0,
            ..Default::default()
        };
        assert!((gain(&cfg0, 0.5) - 1.1).abs() < 1e-6);

        let cfg2 = PadConfig {
            acceleration: 0.0,
            sensitivity: 2.0,
            ..Default::default()
        };
        assert!((gain(&cfg2, 0.5) - 2.2).abs() < 1e-6);
    }

    #[test]
    fn tap_is_left_click() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        let out = g.up(1, 50);
        assert_eq!(
            out,
            vec![
                PointerOut::Button {
                    button: Button::Left,
                    pressed: true
                },
                PointerOut::Button {
                    button: Button::Left,
                    pressed: false
                },
            ]
        );
    }

    #[test]
    fn slow_press_is_not_a_click() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        let out = g.up(1, 201);
        assert!(out.is_empty());
    }

    #[test]
    fn move_beyond_slop_moves_pointer_and_no_click() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 0.0, 0.0, 0).is_empty());
        assert!(g.motion(1, 3.0, 0.0, 10).is_empty());

        let out = g.motion(1, 20.0, 0.0, 20);
        assert_eq!(out.len(), 1);
        match &out[0] {
            PointerOut::Motion { dx, dy } => {
                assert!(*dx > 0.0);
                assert!(dy.abs() < 1e-9);
            }
            _ => panic!("expected motion"),
        }

        assert!(g.up(1, 30).is_empty());
    }

    #[test]
    fn motion_uses_gain() {
        let mut g = Gesture::new(cfg_accel0());
        assert!(g.down(1, 0.0, 0.0, 0).is_empty());
        let _ = g.motion(1, 20.0, 0.0, 10);
        let out = g.motion(1, 30.0, 5.0, 20);
        assert_eq!(out.len(), 1);
        match out[0] {
            PointerOut::Motion { dx, dy } => {
                assert!((dx - 11.0).abs() < 1e-4);
                assert!((dy - 5.5).abs() < 1e-4);
            }
            _ => panic!("expected motion"),
        }
    }

    #[test]
    fn two_finger_tap_is_right_click() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        assert!(g.down(2, 50.0, 10.0, 10).is_empty());
        assert!(g.up(1, 60).is_empty());
        let out = g.up(2, 100);
        assert_eq!(
            out,
            vec![
                PointerOut::Button {
                    button: Button::Right,
                    pressed: true
                },
                PointerOut::Button {
                    button: Button::Right,
                    pressed: false
                },
            ]
        );
    }

    #[test]
    fn three_finger_tap_is_middle_click() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        assert!(g.down(2, 50.0, 10.0, 10).is_empty());
        assert!(g.down(3, 90.0, 10.0, 20).is_empty());
        assert!(g.up(1, 80).is_empty());
        assert!(g.up(2, 90).is_empty());
        let out = g.up(3, 100);
        assert_eq!(
            out,
            vec![
                PointerOut::Button {
                    button: Button::Middle,
                    pressed: true
                },
                PointerOut::Button {
                    button: Button::Middle,
                    pressed: false
                },
            ]
        );
    }

    #[test]
    fn two_finger_drag_scrolls_natural() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 100.0, 100.0, 0).is_empty());
        assert!(g.down(2, 200.0, 200.0, 10).is_empty());

        let mut events = Vec::new();
        for i in 0..3 {
            let t = 40 + i * 10;
            events.extend(g.motion(1, 100.0, 90.0 - (i as f32) * 10.0, t));
            events.extend(g.motion(2, 200.0, 190.0 - (i as f32) * 10.0, t + 1));
        }

        let mut total_dy = 0.0;
        for e in &events {
            match e {
                PointerOut::Scroll { dy, .. } => total_dy += dy,
                PointerOut::Motion { .. } => panic!("unexpected motion"),
                _ => {}
            }
        }
        assert!(total_dy > 0.0, "total_dy = {}", total_dy);

        assert!(g.up(1, 100).is_empty());
        let out = g.up(2, 110);
        assert_eq!(out, vec![PointerOut::ScrollStop]);
    }

    #[test]
    fn scroll_not_natural_inverts_sign() {
        let mut cfg = PadConfig::default();
        cfg.natural_scroll = false;
        let mut g = Gesture::new(cfg);
        assert!(g.down(1, 100.0, 100.0, 0).is_empty());
        assert!(g.down(2, 200.0, 200.0, 10).is_empty());

        let mut events = Vec::new();
        for i in 0..3 {
            let t = 40 + i * 10;
            events.extend(g.motion(1, 100.0, 90.0 - (i as f32) * 10.0, t));
            events.extend(g.motion(2, 200.0, 190.0 - (i as f32) * 10.0, t + 1));
        }

        let mut total_dy = 0.0;
        for e in &events {
            match e {
                PointerOut::Scroll { dy, .. } => total_dy += dy,
                PointerOut::Motion { .. } => panic!("unexpected motion"),
                _ => {}
            }
        }
        assert!(total_dy < 0.0, "total_dy = {}", total_dy);
    }


    #[test]
    fn two_finger_hold_opens_menu_drag_and_release_clicks() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 100.0, 100.0, 0).is_empty());
        assert!(g.down(2, 200.0, 100.0, 10).is_empty());
        // Holding both fingers still past the hold threshold fires a right
        // click (context menu opens) with the fingers still down.
        let out = g.tick(400);
        assert_eq!(
            out,
            vec![
                PointerOut::Button {
                    button: Button::Right,
                    pressed: true
                },
                PointerOut::Button {
                    button: Button::Right,
                    pressed: false
                },
            ]
        );
        // Sliding without a new touch-down moves the pointer (no scroll).
        let mut dy = 0.0;
        for e in g.motion(1, 100.0, 140.0, 420) {
            match e {
                PointerOut::Motion { dy: ddy, .. } => dy += ddy as f32,
                PointerOut::Scroll { .. } => panic!("unexpected scroll"),
                _ => {}
            }
        }
        for e in g.motion(2, 200.0, 140.0, 421) {
            match e {
                PointerOut::Motion { dy: ddy, .. } => dy += ddy as f32,
                PointerOut::Scroll { .. } => panic!("unexpected scroll"),
                _ => {}
            }
        }
        assert!((dy - 40.0).abs() < 0.01, "dy = {}", dy);
        // Lifting the fingers clicks whatever is under the pointer.
        assert!(g.up(1, 450).is_empty());
        let out = g.up(2, 460);
        assert_eq!(
            out,
            vec![
                PointerOut::Button {
                    button: Button::Left,
                    pressed: true
                },
                PointerOut::Button {
                    button: Button::Left,
                    pressed: false
                },
            ]
        );
    }

    #[test]
    fn two_finger_early_move_disarms_menu_hold() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 100.0, 100.0, 0).is_empty());
        assert!(g.down(2, 200.0, 200.0, 10).is_empty());
        let mut total_dy = 0.0;
        for i in 0..3 {
            let t = 40 + i * 10;
            for e in g.motion(1, 100.0, 90.0 - (i as f32) * 15.0, t) {
                if let PointerOut::Scroll { dy, .. } = e {
                    total_dy += dy as f32;
                }
            }
            for e in g.motion(2, 200.0, 190.0 - (i as f32) * 15.0, t + 1) {
                if let PointerOut::Scroll { dy, .. } = e {
                    total_dy += dy as f32;
                }
            }
        }
        assert!(total_dy > 0.0, "total_dy = {}", total_dy);
        // The hold must not fire a right click once scrolling has begun.
        assert!(g.tick(600).is_empty());
    }

    #[test]
    fn menu_hold_release_without_move_does_not_click() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 100.0, 100.0, 0).is_empty());
        assert!(g.down(2, 200.0, 100.0, 10).is_empty());
        assert_eq!(g.tick(400).len(), 2);
        assert!(g.up(1, 450).is_empty());
        assert!(g.up(2, 460).is_empty());
    }

    #[test]
    fn third_finger_cancels_menu_drag_click() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 100.0, 100.0, 0).is_empty());
        assert!(g.down(2, 200.0, 100.0, 10).is_empty());
        assert_eq!(g.tick(400).len(), 2);
        assert!(g.down(3, 300.0, 100.0, 420).is_empty());
        let _ = g.motion(3, 300.0, 150.0, 440);
        let _ = g.motion(1, 100.0, 150.0, 450);
        let mut outs = Vec::new();
        outs.extend(g.up(1, 460));
        outs.extend(g.up(2, 470));
        outs.extend(g.up(3, 480));
        assert!(
            !outs.iter().any(|e| matches!(
                e,
                PointerOut::Button {
                    button: Button::Left,
                    pressed: true
                }
            )),
            "outs = {:?}",
            outs
        );
    }

    #[test]
    fn menu_hold_keeps_hold_task_alive_until_disarmed() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 100.0, 100.0, 0).is_empty());
        assert!(g.down(2, 200.0, 100.0, 10).is_empty());
        // Promote the second finger without moving much.
        let _ = g.motion(2, 202.0, 101.0, 50);
        assert!(g.has_pending_tap_drag());
        // A big slide engages scrolling and disarms the hold.
        let _ = g.motion(1, 100.0, 160.0, 80);
        let _ = g.motion(2, 202.0, 161.0, 81);
        assert!(!g.has_pending_tap_drag());
    }

    #[test]
    fn tap_then_drag() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        let out = g.up(1, 50);
        assert_eq!(
            out,
            vec![
                PointerOut::Button {
                    button: Button::Left,
                    pressed: true
                },
                PointerOut::Button {
                    button: Button::Left,
                    pressed: false
                },
            ]
        );

        let out = g.down(1, 10.0, 10.0, 60);
        assert!(out.is_empty());

        let out = g.tick(240);
        assert_eq!(
            out,
            vec![PointerOut::Button {
                button: Button::Left,
                pressed: true
            }]
        );

        let out = g.motion(1, 20.0, 10.0, 250);
        assert_eq!(out.len(), 1);
        assert!(matches!(out[0], PointerOut::Motion { .. }));

        let out = g.up(1, 260);
        assert_eq!(
            out,
            vec![PointerOut::Button {
                button: Button::Left,
                pressed: false
            }]
        );
    }

    #[test]
    fn tap_drag_disabled() {
        let mut cfg = PadConfig::default();
        cfg.tap_drag = false;
        let mut g = Gesture::new(cfg);

        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        let out = g.up(1, 50);
        assert_eq!(
            out,
            vec![
                PointerOut::Button {
                    button: Button::Left,
                    pressed: true
                },
                PointerOut::Button {
                    button: Button::Left,
                    pressed: false
                },
            ]
        );

        let out = g.down(1, 10.0, 10.0, 60);
        assert!(out.is_empty());

        let out = g.up(1, 80);
        assert_eq!(
            out,
            vec![
                PointerOut::Button {
                    button: Button::Left,
                    pressed: true
                },
                PointerOut::Button {
                    button: Button::Left,
                    pressed: false
                },
            ]
        );
    }

    #[test]
    fn late_second_down_is_not_drag() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        assert!(g.up(1, 50).len() == 2);

        let out = g.down(1, 10.0, 10.0, 251);
        assert!(out.is_empty());

        let out = g.up(1, 350);
        assert_eq!(
            out,
            vec![
                PointerOut::Button {
                    button: Button::Left,
                    pressed: true
                },
                PointerOut::Button {
                    button: Button::Left,
                    pressed: false
                },
            ]
        );
    }

    #[test]
    fn double_tap_is_two_clicks_then_third_is_plain() {
        let mut g = Gesture::new(PadConfig::default());

        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        let out = g.up(1, 50);
        assert_eq!(
            out,
            vec![
                PointerOut::Button {
                    button: Button::Left,
                    pressed: true
                },
                PointerOut::Button {
                    button: Button::Left,
                    pressed: false
                },
            ]
        );

        let out = g.down(1, 10.0, 10.0, 60);
        assert!(out.is_empty());
        let out = g.up(1, 70);
        assert_eq!(
            out,
            vec![
                PointerOut::Button {
                    button: Button::Left,
                    pressed: true
                },
                PointerOut::Button {
                    button: Button::Left,
                    pressed: false
                },
            ]
        );

        let out = g.down(1, 10.0, 10.0, 80);
        assert!(out.is_empty());
        let out = g.up(1, 90);
        assert_eq!(
            out,
            vec![
                PointerOut::Button {
                    button: Button::Left,
                    pressed: true
                },
                PointerOut::Button {
                    button: Button::Left,
                    pressed: false
                },
            ]
        );
    }

    #[test]
    fn cancel_releases_drag() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        let _ = g.up(1, 50);
        let out = g.down(1, 10.0, 10.0, 60);
        assert!(out.is_empty());
        let out = g.tick(240);
        assert_eq!(
            out,
            vec![PointerOut::Button {
                button: Button::Left,
                pressed: true
            }]
        );

        let out = g.cancel();
        assert_eq!(
            out,
            vec![PointerOut::Button {
                button: Button::Left,
                pressed: false
            }]
        );
        assert!(!g.active());
    }

    #[test]
    fn tap_then_immediate_move_is_pointer_not_drag() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        assert_eq!(g.up(1, 50).len(), 2);

        assert!(g.down(1, 10.0, 10.0, 60).is_empty());
        let out = g.motion(1, 30.0, 10.0, 80);
        assert!(out.iter().all(|e| !matches!(e, PointerOut::Button { .. })));
        assert!(out.iter().any(|e| matches!(e, PointerOut::Motion { .. })));
        let out = g.up(1, 100);
        assert!(out.is_empty());
    }

    #[test]
    fn tap_then_hold_then_move_drags() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        assert_eq!(g.up(1, 50).len(), 2);

        assert!(g.down(1, 10.0, 10.0, 60).is_empty());
        let out = g.tick(240);
        assert_eq!(
            out,
            vec![PointerOut::Button {
                button: Button::Left,
                pressed: true
            }]
        );
        let out = g.motion(1, 20.0, 10.0, 250);
        assert_eq!(out.len(), 1);
        assert!(matches!(out[0], PointerOut::Motion { .. }));
        let out = g.up(1, 260);
        assert_eq!(
            out,
            vec![PointerOut::Button {
                button: Button::Left,
                pressed: false
            }]
        );
    }

    #[test]
    fn tick_before_hold_is_idle() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        assert_eq!(g.up(1, 50).len(), 2);
        assert!(g.down(1, 10.0, 10.0, 60).is_empty());
        assert!(g.tick(239).is_empty());
        assert!(g.has_pending_tap_drag());
    }

    #[test]
    fn long_press_then_move_drags() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        let out = g.tick(900);
        assert_eq!(
            out,
            vec![PointerOut::Button {
                button: Button::Left,
                pressed: true
            }]
        );
        let out = g.motion(1, 30.0, 10.0, 520);
        assert_eq!(out.len(), 1);
        assert!(matches!(out[0], PointerOut::Motion { .. }));
        let out = g.up(1, 540);
        assert_eq!(
            out,
            vec![PointerOut::Button {
                button: Button::Left,
                pressed: false
            }]
        );
    }

    #[test]
    fn quick_slide_does_not_drag() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        let out = g.motion(1, 60.0, 10.0, 50);
        assert!(
            out.iter()
                .all(|o| !matches!(o, PointerOut::Button { .. })),
            "quick slide must stay plain pointer motion, got {out:?}"
        );
    }

    #[test]
    fn unknown_id_ignored() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.motion(99, 1.0, 1.0, 10).is_empty());
        assert!(g.up(99, 20).is_empty());
    }

    #[test]
    fn layout_buttons() {
        let layout = pad_layout(800.0, 300.0, 40.0);
        assert!((layout.surface.h - 196.0).abs() < 1e-4);

        let kb = layout
            .buttons
            .iter()
            .find(|(b, _)| *b == PadButton::Keyboard)
            .unwrap()
            .1;
        assert!((kb.x - 720.0).abs() < 1e-4);
        assert!((kb.w - 80.0).abs() < 1e-4);

        assert_eq!(hit_button(&layout, 30.0, 270.0), Some(PadButton::Left));
        assert_eq!(hit_button(&layout, 400.0, 100.0), None);
    }

    fn three_down(g: &mut Gesture, y: f32, t: u64) {
        g.down(1, 100.0, y, t);
        g.down(2, 150.0, y, t);
        g.down(3, 200.0, y, t);
    }

    #[test]
    fn three_finger_swipe_up_scrolls_in_wheel_steps() {
        let mut g = Gesture::new(PadConfig::default());
        three_down(&mut g, 300.0, 0);
        let mut out = Vec::new();
        for i in 1..=10 {
            let y = 300.0 - 10.0 * i as f32;
            let t = 32 + i * 16;
            for id in 1..=3 {
                out.extend(g.motion(id, 50.0 * id as f32 + 50.0, y, t));
            }
        }
        out.extend(g.up(1, 200));
        out.extend(g.up(2, 200));
        out.extend(g.up(3, 200));
        let steps: i32 = out
            .iter()
            .map(|o| match o {
                PointerOut::ScrollDiscrete { dx, dy } => {
                    assert_eq!(*dx, 0);
                    *dy
                }
                PointerOut::Motion { .. } | PointerOut::Scroll { .. } => panic!("unexpected {o:?}"),
                PointerOut::Button { .. } => panic!("no click after a swipe"),
                PointerOut::ScrollStop => panic!("no stop for a swipe"),
                PointerOut::Flick(_) => panic!("no flick for a three-finger swipe"),
            })
            .sum();
        // 100 px of travel, minus the part before the slop, at 30 px a step;
        // natural scrolling: fingers up -> content down -> dy > 0.
        assert!(steps >= 2 && steps <= 3, "steps {steps}");
    }

    #[test]
    fn three_finger_swipe_left_is_horizontal() {
        let mut cfg = PadConfig::default();
        cfg.natural_scroll = false;
        let mut g = Gesture::new(cfg);
        three_down(&mut g, 300.0, 0);
        let mut dxs = 0;
        for i in 1..=8 {
            let dx = -12.0 * i as f32;
            let t = 32 + i * 16;
            for id in 1..=3 {
                for o in g.motion(id, 50.0 * id as f32 + 50.0 + dx, 300.0, t) {
                    if let PointerOut::ScrollDiscrete { dx, dy } = o {
                        assert_eq!(dy, 0);
                        dxs += dx;
                    }
                }
            }
        }
        assert!(dxs <= -2, "dx steps {dxs}");
    }

    #[test]
    fn three_finger_tap_still_middle_clicks() {
        let mut g = Gesture::new(PadConfig::default());
        three_down(&mut g, 300.0, 0);
        g.up(1, 60);
        g.up(2, 60);
        let out = g.up(3, 60);
        assert!(out.contains(&PointerOut::Button {
            button: Button::Middle,
            pressed: true
        }));
    }

    #[test]
    fn ghost_contact_close_to_first_finger_is_ignored() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        assert!(g.down(2, 20.0, 10.0, 5).is_empty());

        let out = g.motion(1, 30.0, 10.0, 20);
        assert_eq!(out.len(), 1);
        assert!(matches!(out[0], PointerOut::Motion { .. }));

        assert!(g.up(2, 105).is_empty());
        assert!(g.up(1, 120).is_empty());
    }

    #[test]
    fn brief_ghost_below_ghost_ms_is_ignored() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        assert!(g.down(2, 110.0, 10.0, 10).is_empty());
        assert!(g.up(2, 20).is_empty());

        let out = g.up(1, 50);
        assert_eq!(
            out,
            vec![
                PointerOut::Button {
                    button: Button::Left,
                    pressed: true
                },
                PointerOut::Button {
                    button: Button::Left,
                    pressed: false
                },
            ]
        );
    }

    #[test]
    fn real_two_finger_tap_still_right_clicks() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 10.0, 10.0, 0).is_empty());
        assert!(g.down(2, 110.0, 10.0, 10).is_empty());
        assert!(g.up(1, 90).is_empty());

        let out = g.up(2, 100);
        assert_eq!(
            out,
            vec![
                PointerOut::Button {
                    button: Button::Right,
                    pressed: true
                },
                PointerOut::Button {
                    button: Button::Right,
                    pressed: false
                },
            ]
        );
    }

    #[test]
    fn late_confirmation_switches_to_scroll() {
        let mut g = Gesture::new(PadConfig::default());
        assert!(g.down(1, 100.0, 100.0, 0).is_empty());

        let out = g.motion(1, 120.0, 100.0, 10);
        assert_eq!(out.len(), 1);
        assert!(matches!(out[0], PointerOut::Motion { .. }));

        assert!(g.down(2, 220.0, 100.0, 20).is_empty());

        let mut after = Vec::new();
        after.extend(g.motion(1, 120.0, 90.0, 70));
        after.extend(g.motion(2, 220.0, 90.0, 71));
        after.extend(g.motion(1, 120.0, 80.0, 80));
        after.extend(g.motion(2, 220.0, 80.0, 81));

        assert!(!after
            .iter()
            .any(|e| matches!(e, PointerOut::Motion { .. })));
        assert!(after
            .iter()
            .any(|e| matches!(e, PointerOut::Scroll { .. })));
    }

    fn flick_gesture(right: bool, enable: bool) -> Vec<PointerOut> {
        let mut g = Gesture::new(PadConfig::default());
        g.set_flick(enable);
        let sign = if right { 1.0 } else { -1.0 };
        let mut out = g.down(1, 400.0, 300.0, 0);
        out.extend(g.motion(1, 400.0 + sign * 34.0, 302.0, 40));
        out.extend(g.motion(1, 400.0 + sign * 68.0, 303.0, 80));
        out.extend(g.motion(1, 400.0 + sign * 150.0, 305.0, 120));
        out.extend(g.up(1, 140));
        out
    }

    #[test]
    fn right_flick_converts_and_stops_pointer_motion() {
        let out = flick_gesture(true, true);
        assert_eq!(
            out.iter()
                .filter(|o| matches!(o, PointerOut::Flick(_)))
                .count(),
            1,
            "{out:?}"
        );
        assert!(matches!(out.last(), Some(PointerOut::Flick(Flick::Right))));
        assert!(!out.iter().any(|o| matches!(o, PointerOut::Button { .. })));
        assert!(
            !out.iter().any(|o| matches!(o, PointerOut::Motion { .. })),
            "the swipe must not also drag the pointer: {out:?}"
        );
    }

    #[test]
    fn left_flick_reports_left() {
        let out = flick_gesture(false, true);
        assert!(matches!(out.last(), Some(PointerOut::Flick(Flick::Left))));
    }

    #[test]
    fn flicks_only_exist_while_converting() {
        let out = flick_gesture(true, false);
        assert!(!out.iter().any(|o| matches!(o, PointerOut::Flick(_))));
        assert!(out.iter().any(|o| matches!(o, PointerOut::Motion { .. })));
    }

    #[test]
    fn a_slow_horizontal_drag_is_not_a_flick() {
        let mut g = Gesture::new(PadConfig::default());
        g.set_flick(true);
        let mut out = g.down(1, 400.0, 300.0, 0);
        out.extend(g.motion(1, 410.0, 300.0, 100));
        out.extend(g.motion(1, 450.0, 301.0, 350));
        out.extend(g.motion(1, 470.0, 302.0, 500));
        out.extend(g.up(1, 600));
        assert!(!out.iter().any(|o| matches!(o, PointerOut::Flick(_))));
    }

    #[test]
    fn a_fast_vertical_swipe_is_not_a_flick() {
        let mut g = Gesture::new(PadConfig::default());
        g.set_flick(true);
        let mut out = g.down(1, 400.0, 300.0, 0);
        out.extend(g.motion(1, 402.0, 340.0, 40));
        out.extend(g.motion(1, 404.0, 380.0, 80));
        out.extend(g.up(1, 100));
        assert!(!out.iter().any(|o| matches!(o, PointerOut::Flick(_))));
    }

    #[test]
    fn two_finger_scroll_is_never_a_flick() {
        let mut g = Gesture::new(PadConfig::default());
        g.set_flick(true);
        let mut out = g.down(1, 400.0, 300.0, 0);
        out.extend(g.down(2, 500.0, 300.0, 5));
        out.extend(g.motion(1, 460.0, 302.0, 40));
        out.extend(g.motion(2, 560.0, 302.0, 45));
        out.extend(g.motion(1, 520.0, 304.0, 80));
        out.extend(g.motion(2, 620.0, 304.0, 85));
        out.extend(g.up(1, 120));
        out.extend(g.up(2, 125));
        assert!(!out.iter().any(|o| matches!(o, PointerOut::Flick(_))));
    }
}
