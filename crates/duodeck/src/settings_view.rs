// SPDX-License-Identifier: GPL-3.0-or-later

//! GPUI Duo Settings screen: a duodeck-internal replacement for the
//! old QML plugin. Rendered as a direct child of the Render root
//! (like the legend) so paints survive this GPUI build; taps are
//! routed manually in `settings_down`. Backend state lives in
//! `SettingsState` on Keyboard and is loaded through the same CLI
//! helpers the QML panel used.

use std::process::{Command, Stdio};
use std::time::Duration;

use gpui::prelude::*;
use gpui::{div, px, rgba, Context, Div, FontWeight, SharedString};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::ButtonVariants as _;

/// Previous QML button-label size (`Style.font.heading` at the default
/// font base size): button labels keep this size via child divs.
const HEADING_PX: f32 = 16.0;

use duodeck_core::deck::DeckLayout;
use duodeck_core::layout::Rect;
use duodeck_core::settings::{GovernorMode, LockCfg};

use crate::keyboard::Keyboard;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    Lock,
    Pattern,
    Power,
    Reset,
    Shortcuts,
    Buttons,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 6] = [
        SettingsTab::Lock,
        SettingsTab::Pattern,
        SettingsTab::Power,
        SettingsTab::Reset,
        SettingsTab::Shortcuts,
        SettingsTab::Buttons,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SettingsTab::Lock => "Lock",
            SettingsTab::Pattern => "Pattern",
            SettingsTab::Power => "Power",
            SettingsTab::Reset => "Factory Reset",
            SettingsTab::Shortcuts => "Shortcuts",
            SettingsTab::Buttons => "Buttons",
        }
    }

    pub fn icon(self) -> gpui_kit::assets::IconName {
        use gpui_kit::assets::IconName as I;
        match self {
            SettingsTab::Lock => I::Lock,
            SettingsTab::Pattern => I::Grid3x3,
            SettingsTab::Power => I::Gauge,
            SettingsTab::Reset => I::Trash,
            SettingsTab::Shortcuts => I::LayoutGrid,
            SettingsTab::Buttons => I::Gamepad2,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SettingsState {
    pub open: bool,
    pub tab: SettingsTab,
    pub lock_cfg: LockCfg,
    pub governor: GovernorMode,
    pub action_text: String,
    pub scroll_shortcuts: f32,
    pub scroll_buttons: f32,
    pub pins: Vec<String>,
    pub apps: Vec<duodeck_core::apps::AppEntry>,
    pub buttons: std::collections::BTreeMap<
        String,
        std::collections::BTreeMap<String, duodeck_core::settings::ButtonBinding>,
    >,
    pub catalog: Vec<duodeck_core::settings::Preset>,
    pub btn_layer: String,
    pub btn_selected: String,
    pub preset_idx: usize,
    pub drag: Option<(i64, f32, f32)>,
    pub pattern_flow: duodeck_core::pattern::PatternFlow,
    pub pattern_step: u8,
    pub pattern_current: String,
    pub pattern_selected: Vec<usize>,
    pub pattern_drawing: Option<i64>,
    pub pattern_status: String,
    pub pattern_busy: bool,
    pub pattern_pending: String,
    pub pattern_locked: u32,
    pub pattern_tick_n: u32,
    pub pattern_client: Option<std::sync::Arc<PatternClient>>,
}

pub struct SettingsLayout {
    pub rail_tabs: [Rect; 6],
    pub close: Rect,
    pub content: Rect,
}

pub fn settings_layout(w: f32, h: f32) -> SettingsLayout {
    let rail_w = 208.0;
    let mut rail_tabs = [Rect {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
    }; 6];
    for (i, t) in rail_tabs.iter_mut().enumerate() {
        *t = Rect {
            x: 12.0,
            y: 16.0 + i as f32 * 56.0,
            w: rail_w - 24.0,
            h: 48.0,
        };
    }
    SettingsLayout {
        rail_tabs,
        close: Rect {
            x: w - 132.0,
            y: 16.0,
            w: 116.0,
            h: 40.0,
        },
        content: Rect {
            x: rail_w,
            y: 0.0,
            w: w - rail_w,
            h,
        },
    }
}

fn capture(args: &[&str]) -> Option<String> {
    let out = Command::new("timeout")
        .arg("3")
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn home_bin(name: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    format!("{home}/.local/bin/{name}")
}

fn load_lock() -> LockCfg {
    capture(&["/usr/local/bin/duo-lock-config", "get"])
        .and_then(|s| duodeck_core::settings::parse_lock_cfg(&s))
        .unwrap_or_default()
}

fn load_governor() -> GovernorMode {
    let path = home_bin("duo-governor-config");
    capture(&[path.as_str(), "get"])
        .map(|s| GovernorMode::parse(&s))
        .unwrap_or_default()
}

fn load_pins() -> Vec<String> {
    let path = home_bin("duo-pins-config");
    capture(&[path.as_str(), "get"])
        .map(|s| duodeck_core::settings::parse_pins(&s))
        .unwrap_or_default()
}

fn load_buttons(
) -> std::collections::BTreeMap<
    String,
    std::collections::BTreeMap<String, duodeck_core::settings::ButtonBinding>,
> {
    let path = home_bin("duo-buttons-config");
    capture(&[path.as_str(), "get"])
        .map(|s| duodeck_core::settings::parse_buttons_get(&s))
        .unwrap_or_default()
}

fn load_catalog() -> Vec<duodeck_core::settings::Preset> {
    let path = home_bin("duo-buttons-config");
    capture(&[path.as_str(), "catalog"])
        .map(|s| duodeck_core::settings::parse_catalog(&s))
        .unwrap_or_default()
}

impl Keyboard {
    pub fn refresh_settings(&mut self, cx: &mut Context<Self>) {
        self.settings.apps = duodeck_core::settings::settings_app_rows(
            crate::app_store::load_apps(&self.config),
        );
        if self.settings.btn_layer.is_empty() {
            self.settings.btn_layer = "plain".to_string();
        }
        let task = cx.spawn(async move |this, cx| {
            let (lock, gov, pins, buttons, catalog) = cx
                .background_executor()
                .spawn(async move {
                    (
                        load_lock(),
                        load_governor(),
                        load_pins(),
                        load_buttons(),
                        load_catalog(),
                    )
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.settings.lock_cfg = lock;
                this.settings.governor = gov;
                this.settings.pins = pins;
                this.settings.buttons = buttons;
                this.settings.catalog = catalog;
                cx.notify();
            });
        });
        self._tasks.push(task);
    }

    fn settings_exec(&mut self, cx: &mut Context<Self>, args: Vec<String>) {
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .spawn(async move {
                    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                    let _ = capture(&refs);
                })
                .await;
            let _ = this.update(cx, |this, cx| this.refresh_settings(cx));
        });
        self._tasks.push(task);
    }

    pub fn settings_down(&mut self, id: i64, x: f32, y: f32, cx: &mut Context<Self>) {
        let lay = settings_layout(self.width, self.height);
        if lay.close.contains(x, y) {
            self.settings.open = false;
            cx.notify();
            return;
        }
        for (i, t) in lay.rail_tabs.iter().enumerate() {
            if t.contains(x, y) {
                self.settings.tab = SettingsTab::ALL[i];
                self.refresh_settings(cx);
                if SettingsTab::ALL[i] == SettingsTab::Pattern {
                    self.spawn_pattern_client(cx);
                }
                cx.notify();
                return;
            }
        }
        if self.settings.tab == SettingsTab::Pattern {
            let (ox, oy, step) = pattern_geometry(lay.content);
            let pad_rect = Rect {
                x: ox - 110.0,
                y: oy - 110.0,
                w: step * 2.0 + 220.0,
                h: step * 2.0 + 220.0,
            };
            if pad_rect.contains(x, y) {
                if self.settings.pattern_locked == 0 && !self.settings.pattern_busy {
                    self.settings.pattern_drawing = Some(id);
                    let cur = std::mem::take(&mut self.settings.pattern_selected);
                    self.settings.pattern_selected =
                        duodeck_core::pattern::add_point(&cur, x, y, ox, oy, step, 110.0);
                    cx.notify();
                }
                return;
            }
        }
        if matches!(
            self.settings.tab,
            SettingsTab::Shortcuts | SettingsTab::Buttons
        ) {
            let area = settings_list_rect(lay.content, self.settings.tab);
            if area.contains(x, y) {
                let scroll = match self.settings.tab {
                    SettingsTab::Shortcuts => self.settings.scroll_shortcuts,
                    _ => self.settings.scroll_buttons,
                };
                self.settings.drag = Some((id, y, scroll));
                return;
            }
        }
        self.settings_tap(x, y, cx);
    }

    pub fn settings_motion(&mut self, id: i64, x: f32, y: f32, cx: &mut Context<Self>) -> bool {
        let _ = x;
        if self.settings.pattern_drawing == Some(id) {
            let lay = settings_layout(self.width, self.height);
            let (ox, oy, step) = pattern_geometry(lay.content);
            let cur = std::mem::take(&mut self.settings.pattern_selected);
            self.settings.pattern_selected =
                duodeck_core::pattern::add_point(&cur, x, y, ox, oy, step, 110.0);
            cx.notify();
            return true;
        }
        let Some((did, start_y, start_scroll)) = self.settings.drag else {
            return false;
        };
        if did != id {
            return false;
        }
        let lay = settings_layout(self.width, self.height);
        let max = settings_max_scroll(self, &lay);
        let v = (start_scroll + (start_y - y)).clamp(0.0, max);
        match self.settings.tab {
            SettingsTab::Shortcuts => self.settings.scroll_shortcuts = v,
            _ => self.settings.scroll_buttons = v,
        }
        cx.notify();
        true
    }

    pub fn settings_up(&mut self, id: i64, x: f32, y: f32, cx: &mut Context<Self>) -> bool {
        if self.settings.pattern_drawing == Some(id) {
            self.settings.pattern_drawing = None;
            self.pattern_submit_draw(cx);
            return true;
        }
        let Some((did, start_y, _)) = self.settings.drag else {
            return false;
        };
        if did != id {
            return false;
        }
        self.settings.drag = None;
        if (y - start_y).abs() < 10.0 {
            self.settings_tap(x, y, cx);
        }
        true
    }

    fn settings_tap(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let lay = settings_layout(self.width, self.height);
        match self.settings.tab {
            SettingsTab::Lock => self.settings_lock_down(x, y, cx),
            SettingsTab::Power => {
                let c = lay.content;
                let top = c.y + 118.0;
                for (i, mode) in [
                    GovernorMode::Performance,
                    GovernorMode::Balanced,
                    GovernorMode::Powersave,
                ]
                .iter()
                .enumerate()
                {
                    let r = Rect {
                        x: c.x + 32.0,
                        y: top + i as f32 * 64.0,
                        w: c.w - 64.0,
                        h: 52.0,
                    };
                    if r.contains(x, y) {
                        self.settings.governor = *mode;
                        let path = home_bin("duo-governor-config");
                        self.settings_exec(
                            cx,
                            vec![path, "set".to_string(), mode.as_str().to_string()],
                        );
                        cx.notify();
                        return;
                    }
                }
            }
            SettingsTab::Reset => {
                let r = reset_button_rect(lay.content);
                if r.contains(x, y) {
                    self.raise_reset_alert(cx);
                }
            }
            SettingsTab::Shortcuts => self.settings_tap_shortcuts(x, y, cx),
            SettingsTab::Buttons => self.settings_tap_buttons(x, y, cx),
            SettingsTab::Pattern => self.settings_tap_pattern(x, y, cx),
        }
    }

    fn settings_lock_down(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let lay = settings_layout(self.width, self.height);
        let r = lock_rects(lay.content);
        if r.toggle.contains(x, y) {
            let now = !self.settings.lock_cfg.pattern_invisible;
            self.settings.lock_cfg.pattern_invisible = now;
            self.settings_exec(
                cx,
                vec![
                    "/usr/local/bin/duo-lock-config".to_string(),
                    "set".to_string(),
                    "pattern_invisible".to_string(),
                    if now { "1".to_string() } else { "0".to_string() },
                ],
            );
            cx.notify();
            return;
        }
        // (rect, is_plus, key, current, step)
        let steppers: [(Rect, Rect, &str, u32, u32); 3] = [
            (
                r.minus[0],
                r.plus[0],
                "suspend_after",
                self.settings.lock_cfg.suspend_after,
                60,
            ),
            (
                r.minus[1],
                r.plus[1],
                "idle_lock",
                self.settings.lock_cfg.idle_lock,
                60,
            ),
            (
                r.minus[2],
                r.plus[2],
                "idle_screensaver",
                self.settings.lock_cfg.idle_screensaver,
                30,
            ),
        ];
        for (minus, plus, key, cur, step) in steppers {
            let delta: Option<i64> = if minus.contains(x, y) {
                Some(-(step as i64))
            } else if plus.contains(x, y) {
                Some(step as i64)
            } else {
                None
            };
            if let Some(d) = delta {
                let v = (cur as i64 + d).clamp(0, 86400) as u32;
                if v != cur {
                    match key {
                        "suspend_after" => self.settings.lock_cfg.suspend_after = v,
                        "idle_lock" => self.settings.lock_cfg.idle_lock = v,
                        _ => self.settings.lock_cfg.idle_screensaver = v,
                    }
                    self.settings_exec(
                        cx,
                        vec![
                            "/usr/local/bin/duo-lock-config".to_string(),
                            "set".to_string(),
                            key.to_string(),
                            v.to_string(),
                        ],
                    );
                    cx.notify();
                }
                return;
            }
        }
    }
}

struct LockRects {
    title: Rect,
    summaries: [Rect; 4],
    toggle: Rect,
    labels: [Rect; 3],
    minus: [Rect; 3],
    value: [Rect; 3],
    plus: [Rect; 3],
    note: Rect,
}

fn lock_rects(c: Rect) -> LockRects {
    let x0 = c.x + 32.0;
    let cw = c.w - 64.0;
    let title = Rect {
        x: x0,
        y: c.y + 24.0,
        w: cw,
        h: 36.0,
    };
    let zero = Rect {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
    };
    let mut summaries = [zero; 4];
    for (i, s) in summaries.iter_mut().enumerate() {
        *s = Rect {
            x: x0,
            y: c.y + 68.0 + i as f32 * 34.0,
            w: cw,
            h: 30.0,
        };
    }
    let toggle_y = c.y + 212.0;
    let toggle = Rect {
        x: x0 + cw - 60.0,
        y: toggle_y,
        w: 60.0,
        h: 34.0,
    };
    let mut labels = [zero; 3];
    let mut minus = [zero; 3];
    let mut value = [zero; 3];
    let mut plus = [zero; 3];
    for i in 0..3 {
        let top = toggle_y + 34.0 + 16.0 + i as f32 * 88.0;
        labels[i] = Rect {
            x: x0,
            y: top,
            w: cw,
            h: 30.0,
        };
        let cy = top + 36.0;
        minus[i] = Rect {
            x: x0,
            y: cy,
            w: 48.0,
            h: 48.0,
        };
        value[i] = Rect {
            x: x0 + 58.0,
            y: cy,
            w: 48.0,
            h: 48.0,
        };
        plus[i] = Rect {
            x: x0 + 178.0,
            y: cy,
            w: 48.0,
            h: 48.0,
        };
    }
    let note = Rect {
        x: x0,
        y: toggle_y + 34.0 + 16.0 + 2.0 * 88.0 + 36.0 + 48.0 + 12.0,
        w: cw,
        h: 30.0,
    };
    LockRects {
        title,
        summaries,
        toggle,
        labels,
        minus,
        value,
        plus,
        note,
    }
}

fn reset_button_rect(c: Rect) -> Rect {
    Rect {
        x: c.x + 32.0,
        y: c.y + 150.0,
        w: c.w - 64.0,
        h: 52.0,
    }
}

fn text(
    k: &Keyboard,
    s: &str,
    size: f32,
    color: u32,
    bold: bool,
    x: f32,
    y: f32,
    w: f32,
) -> Div {
    div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(w))
        .text_size(px(size))
        .text_color(rgba(color))
        .font_family(SharedString::from(k.config.font_family.clone()))
        .font_weight(if bold {
            FontWeight::BOLD
        } else {
            FontWeight(k.config.font_weight as f32)
        })
        .child(SharedString::from(s.to_string()))
}

pub fn render_settings(k: &Keyboard, deck: &DeckLayout) -> Div {
    let lay = settings_layout(deck.width, deck.height);
    let family = SharedString::from(k.config.font_family.clone());
    let mut root = div()
        .absolute()
        .left(px(0.))
        .top(px(0.))
        .size_full()
        .bg(rgba(k.theme.panel_bg.to_u32_rgba()));

    // Category rail.
    for (i, tab) in SettingsTab::ALL.iter().enumerate() {
        let rect = lay.rail_tabs[i];
        let selected = k.settings.tab == *tab;
        let btn = gpui_kit::component::button::Button::new(format!("settings-tab-{i}"))
            .icon(gpui_kit::component::Icon::new(tab.icon()))
            .child(
                div()
                    .text_size(px(HEADING_PX))
                    .font_family(family.clone())
                    .child(tab.label()),
            )
            .with_size(gpui_kit::component::Size::Medium)
            .w(px(rect.w))
            .h(px(rect.h));
        let btn = if selected { btn.primary() } else { btn.ghost() };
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
                .child(btn),
        );
    }

    // Close button.
    root = root.child(
        div()
            .absolute()
            .left(px(lay.close.x))
            .top(px(lay.close.y))
            .w(px(lay.close.w))
            .h(px(lay.close.h))
            .flex()
            .items_center()
            .justify_center()
            .child(
                gpui_kit::component::button::Button::new("settings-close")
                    .secondary()
                    .child(
                        div()
                            .text_size(px(HEADING_PX))
                            .font_family(family.clone())
                            .child("Close"),
                    )
                    .with_size(gpui_kit::component::Size::Medium)
                    .w(px(lay.close.w))
                    .h(px(lay.close.h)),
            ),
    );

    match k.settings.tab {
        SettingsTab::Lock => root = render_lock_view(k, &lay, root),
        SettingsTab::Power => root = render_power_view(k, &lay, root),
        SettingsTab::Reset => root = render_reset_view(k, &lay, root),
        SettingsTab::Pattern => root = render_pattern_view(k, &lay, root),
        SettingsTab::Shortcuts => root = render_shortcuts_view(k, &lay, root),
        SettingsTab::Buttons => root = render_buttons_view(k, &lay, root),
    }
    root
}

fn render_lock_view(k: &Keyboard, lay: &SettingsLayout, mut root: Div) -> Div {
    let c = lay.content;
    let x0 = c.x + 32.0;
    let cw = c.w - 64.0;
    let cfg = k.settings.lock_cfg;
    let dim = k.theme.text_dim.to_u32_rgba();
    let fg = k.theme.text.to_u32_rgba();
    let heading = k.font_px() * 1.15;

    let r = lock_rects(c);
    root = root.child(text(k, "Lock", heading, dim, true, r.title.x, r.title.y, r.title.w));
    let summaries: [(&str, String); 4] = [
        (
            "Hide lines",
            if cfg.pattern_invisible { "On" } else { "Off" }.to_string(),
        ),
        ("Suspend after", format!("{}s", cfg.suspend_after)),
        ("Idle lock", format!("{}s", cfg.idle_lock)),
        ("Screensaver", format!("{}s", cfg.idle_screensaver)),
    ];
    for (i, (label, value)) in summaries.iter().enumerate() {
        let y = r.summaries[i].y;
        root = root.child(
            div()
                .absolute()
                .left(px(x0))
                .top(px(y))
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(k.font_px()))
                        .text_color(rgba(dim))
                        .font_family(SharedString::from(k.config.font_family.clone()))
                        .child(*label),
                )
                .child(
                    div()
                        .text_size(px(k.font_px()))
                        .text_color(rgba(fg))
                        .font_family(SharedString::from(k.config.font_family.clone()))
                        .child(value.clone()),
                ),
        );
    }

    root = root.child(text(
        k,
        "Hide pattern lines",
        k.font_px(),
        fg,
        false,
        x0,
        r.toggle.y + 2.0,
        cw - 72.0,
    ));
    root = root.child(
        div()
            .absolute()
            .left(px(r.toggle.x))
            .top(px(r.toggle.y))
            .w(px(r.toggle.w))
            .h(px(r.toggle.h))
            .flex()
            .items_center()
            .justify_center()
            .child(
                gpui_kit::component::switch::Switch::new("settings-hide-lines")
                    .checked(cfg.pattern_invisible),
            ),
    );

    let steppers: [(&str, u32); 3] = [
        ("Suspend after blank", cfg.suspend_after),
        ("Idle lock delay", cfg.idle_lock),
        ("Idle screensaver delay", cfg.idle_screensaver),
    ];
    for (i, (label, value)) in steppers.iter().enumerate() {
        let top = r.labels[i].y;
        root = root.child(text(k, label, k.font_px(), fg, false, x0, top, cw));
        for (rect, glyph) in [(r.minus[i], "−"), (r.plus[i], "+")] {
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
                    .rounded(px(6.))
                    .bg(rgba(k.theme.key_fill.to_u32_rgba()))
                    .border_1()
                    .border_color(rgba(k.theme.key_border.to_u32_rgba()))
                    .text_size(px(HEADING_PX))
                    .font_family(SharedString::from(k.config.font_family.clone()))
                    .text_color(rgba(k.theme.text.to_u32_rgba()))
                    .child(glyph),
            );
        }
        root = root.child(
            div()
                .absolute()
                .left(px(r.value[i].x))
                .top(px(r.value[i].y))
                .w(px(110.0))
                .h(px(48.0))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(k.font_px()))
                        .text_color(rgba(fg))
                        .font_family(SharedString::from(k.config.font_family.clone()))
                        .child(format!("{value}s")),
                ),
        );
    }

    let note_y = r.note.y;
    root = root.child(text(
        k,
        "Changes save immediately.",
        k.font_px(),
        dim,
        false,
        x0,
        note_y,
        cw,
    ));
    root
}

fn render_power_view(k: &Keyboard, lay: &SettingsLayout, mut root: Div) -> Div {
    let c = lay.content;
    let x0 = c.x + 32.0;
    let cw = c.w - 64.0;
    let fg = k.theme.text.to_u32_rgba();
    root = root.child(text(
        k,
        "Power",
        k.font_px() * 1.15,
        k.theme.text_dim.to_u32_rgba(),
        true,
        x0,
        c.y + 24.0,
        cw,
    ));
    root = root.child(text(
        k,
        &format!("Mode: {}", k.settings.governor.as_str()),
        k.font_px(),
        fg,
        false,
        x0,
        c.y + 72.0,
        cw,
    ));
    for (i, mode) in [
        GovernorMode::Performance,
        GovernorMode::Balanced,
        GovernorMode::Powersave,
    ]
    .iter()
    .enumerate()
    {
        let y = c.y + 118.0 + i as f32 * 64.0;
        let btn = gpui_kit::component::button::Button::new(format!("settings-gov-{i}"))
            .large()
            .child(
                div()
                    .text_size(px(HEADING_PX))
                    .font_family(SharedString::from(k.config.font_family.clone()))
                    .child(mode.as_str()),
            );
        let btn = if k.settings.governor == *mode {
            btn.primary()
        } else {
            btn.secondary()
        };
        root = root.child(
            div()
                .absolute()
                .left(px(x0))
                .top(px(y))
                .w(px(cw))
                .h(px(52.0))
                .flex()
                .items_center()
                .child(btn.w(px(cw))),
        );
    }
    root = root.child(text(
        k,
        "Changes save immediately. Performance is applied at boot by default.",
        k.small_font_px(),
        k.theme.text_dim.to_u32_rgba(),
        false,
        x0,
        c.y + 118.0 + 3.0 * 64.0 + 8.0,
        cw,
    ));
    root
}

fn render_reset_view(k: &Keyboard, lay: &SettingsLayout, mut root: Div) -> Div {
    let c = lay.content;
    let x0 = c.x + 32.0;
    let cw = c.w - 64.0;
    let fg = k.theme.text.to_u32_rgba();
    root = root.child(text(
        k,
        "Factory Reset",
        k.font_px() * 1.15,
        k.theme.text_dim.to_u32_rgba(),
        true,
        x0,
        c.y + 24.0,
        cw,
    ));
    let size = k.font_px() * 0.95;
    let dy = size * 1.35;
    for (i, line) in [
        "This deletes the unlock pattern and restores",
        "lock settings to defaults. Your files and",
        "apps are kept.",
    ]
    .iter()
    .enumerate()
    {
        root = root.child(text(
            k,
            line,
            size,
            fg,
            false,
            x0,
            c.y + 72.0 + dy * i as f32,
            cw,
        ));
    }
    let r = reset_button_rect(c);
    root = root.child(
        div()
            .absolute()
            .left(px(r.x))
            .top(px(r.y))
            .w(px(r.w))
            .h(px(r.h))
            .flex()
            .items_center()
            .child(
                gpui_kit::component::button::Button::new("settings-reset")
                    .large()
                    .danger()
                    .child(
                        div()
                            .text_size(px(HEADING_PX))
                            .font_family(SharedString::from(k.config.font_family.clone()))
                            .child("Reset lock settings & pattern"),
                    ),
            ),
    );
    if !k.settings.action_text.is_empty() {
        root = root.child(text(
            k,
            &k.settings.action_text.clone(),
            k.font_px(),
            fg,
            false,
            x0,
            r.y + r.h + 14.0,
            cw,
        ));
    }
    root
}

fn settings_list_rect(c: Rect, tab: SettingsTab) -> Rect {
    match tab {
        SettingsTab::Shortcuts => Rect {
            x: c.x + 32.0,
            y: c.y + 120.0,
            w: c.w - 64.0,
            h: c.h - 144.0,
        },
        SettingsTab::Buttons => Rect {
            x: c.x + 32.0,
            y: c.y + 156.0,
            w: c.w - 64.0,
            h: 340.0,
        },
        _ => Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        },
    }
}

fn settings_max_scroll(k: &Keyboard, lay: &SettingsLayout) -> f32 {
    let area = settings_list_rect(lay.content, k.settings.tab);
    let rows = match k.settings.tab {
        SettingsTab::Shortcuts => k.settings.apps.len(),
        SettingsTab::Buttons => k
            .settings
            .buttons
            .get(&k.settings.btn_layer)
            .map(|m| m.len())
            .unwrap_or(0),
        _ => return 0.0,
    };
    ((rows as f32 * 64.0) - area.h).max(0.0)
}

fn shortcuts_pin_rect(area: Rect, i: usize, scroll: f32) -> Rect {
    Rect {
        x: area.x,
        y: area.y + i as f32 * 64.0 - scroll + 4.0,
        w: 48.0,
        h: 48.0,
    }
}

fn buttons_layer_rect(c: Rect, i: usize) -> Rect {
    Rect {
        x: c.x + 32.0 + i as f32 * 132.0,
        y: c.y + 76.0,
        w: 124.0,
        h: 48.0,
    }
}

fn buttons_edit_rect(area: Rect, i: usize, scroll: f32) -> Rect {
    Rect {
        x: area.x + area.w - 140.0,
        y: area.y + i as f32 * 64.0 - scroll + 4.0,
        w: 140.0,
        h: 48.0,
    }
}

fn buttons_editor_rects(c: Rect) -> (Rect, Rect, Rect) {
    let y = c.y + 600.0;
    let x0 = c.x + 32.0;
    (
        Rect {
            x: x0 + 300.0,
            y,
            w: 260.0,
            h: 48.0,
        },
        Rect {
            x: x0 + 570.0,
            y,
            w: 90.0,
            h: 48.0,
        },
        Rect {
            x: x0 + 670.0,
            y,
            w: 90.0,
            h: 48.0,
        },
    )
}

fn render_shortcuts_view(k: &Keyboard, lay: &SettingsLayout, mut root: Div) -> Div {
    let c = lay.content;
    let x0 = c.x + 32.0;
    let cw = c.w - 64.0;
    let fg = k.theme.text.to_u32_rgba();
    root = root.child(text(
        k,
        "Shortcuts",
        k.font_px() * 1.15,
        k.theme.text_dim.to_u32_rgba(),
        true,
        x0,
        c.y + 24.0,
        cw,
    ));
    root = root.child(text(
        k,
        "Pinned apps appear as tiles on the deck (max 6).",
        k.font_px(),
        k.theme.text_dim.to_u32_rgba(),
        false,
        x0,
        c.y + 80.0,
        cw,
    ));
    let area = settings_list_rect(c, SettingsTab::Shortcuts);
    for (i, app) in k.settings.apps.iter().enumerate() {
        let y = area.y + i as f32 * 64.0 - k.settings.scroll_shortcuts;
        if y + 56.0 < area.y || y > area.y + area.h {
            continue;
        }
        let pinned = k.settings.pins.iter().any(|p| p == &app.id);
        let pin_rect = shortcuts_pin_rect(area, i, k.settings.scroll_shortcuts);
        root = root.child(
            div()
                .absolute()
                .left(px(pin_rect.x))
                .top(px(pin_rect.y))
                .w(px(48.))
                .h(px(48.))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    gpui_kit::component::button::Button::new(format!("pin-{i}"))
                        .ghost()
                        .icon(
                            gpui_kit::component::Icon::new(if pinned {
                                gpui_kit::assets::IconName::Pin
                            } else {
                                gpui_kit::assets::IconName::PinOff
                            })
                            .text_color(rgba(if pinned { 0xffffffff } else { fg })),
                        )
                        .with_size(gpui_kit::component::Size::Size(px(40.)))
                        .rounded(gpui_kit::component::button::ButtonRounded::Size(px(12.))),
                ),
        );
        root = root.child(
            div()
                .absolute()
                .left(px(area.x + 56.0))
                .top(px(y + 8.))
                .w(px(40.))
                .h(px(40.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(k.font_px()))
                .text_color(rgba(fg))
                .font_family(SharedString::from(k.config.font_family.clone()))
                .child(duodeck_core::apps::glyph(app)),
        );
        root = root.child(text(
            k,
            &app.name,
            k.font_px(),
            fg,
            false,
            area.x + 104.0,
            y + 14.0,
            area.w - 104.0,
        ));
    }
    root
}

fn render_buttons_view(k: &Keyboard, lay: &SettingsLayout, mut root: Div) -> Div {
    let c = lay.content;
    let x0 = c.x + 32.0;
    let cw = c.w - 64.0;
    let fg = k.theme.text.to_u32_rgba();
    let dim = k.theme.text_dim.to_u32_rgba();
    let family = SharedString::from(k.config.font_family.clone());
    root = root.child(text(
        k,
        "Buttons",
        k.font_px() * 1.15,
        dim,
        true,
        x0,
        c.y + 24.0,
        cw,
    ));
    for (i, layer) in ["plain", "window", "move", "workspace"].iter().enumerate() {
        let rect = buttons_layer_rect(c, i);
        let btn_fg = if k.settings.btn_layer == *layer {
            0x14181dff
        } else {
            fg
        };
        let btn = gpui_kit::component::button::Button::new(format!("btn-layer-{layer}"))
            .child(
                div()
                    .text_size(px(HEADING_PX))
                    .font_family(family.clone())
                    .text_color(rgba(btn_fg))
                    .child(*layer),
            )
            .w(px(rect.w))
            .h(px(rect.h));
        let btn = if k.settings.btn_layer == *layer {
            btn.primary()
        } else {
            btn.secondary()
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
                .child(btn),
        );
    }

    let area = settings_list_rect(c, SettingsTab::Buttons);
    if let Some(rows) = k.settings.buttons.get(&k.settings.btn_layer) {
        for (i, (name, binding)) in rows.iter().enumerate() {
            let y = area.y + i as f32 * 64.0 - k.settings.scroll_buttons;
            if y + 56.0 < area.y || y > area.y + area.h {
                continue;
            }
            let act = duodeck_core::settings::fmt_action(binding.action.as_ref());
            let act_color = if binding.overridden {
                k.theme.accent.to_u32_rgba()
            } else {
                dim
            };
            root = root.child(text(k, name, k.font_px(), fg, true, area.x, y + 14.0, 110.0));
            root = root.child(text(
                k,
                &act,
                k.font_px(),
                act_color,
                false,
                area.x + 120.0,
                y + 14.0,
                area.w - 120.0 - 150.0,
            ));
            let er = buttons_edit_rect(area, i, k.settings.scroll_buttons);
            root = root.child(
                div()
                    .absolute()
                    .left(px(er.x))
                    .top(px(er.y))
                    .w(px(er.w))
                    .h(px(er.h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        gpui_kit::component::button::Button::new(format!("btn-edit-{name}"))
                            .secondary()
                            .child(
                                div()
                                    .text_size(px(HEADING_PX))
                                    .font_family(family.clone())
                                    .child("Edit"),
                            )
                            .w(px(er.w))
                            .h(px(er.h)),
                    ),
            );
        }
    }

    if !k.settings.btn_selected.is_empty() {
        let (preset_rect, apply_rect, reset_rect) = buttons_editor_rects(c);
        root = root.child(text(
            k,
            &format!("{}.{}:", k.settings.btn_layer, k.settings.btn_selected),
            k.font_px(),
            fg,
            true,
            x0,
            preset_rect.y + 10.0,
            280.0,
        ));
        let preset_name = k
            .settings
            .catalog
            .get(k.settings.preset_idx)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "…".to_string());
        root = root.child(
            div()
                .absolute()
                .left(px(preset_rect.x))
                .top(px(preset_rect.y))
                .w(px(preset_rect.w))
                .h(px(preset_rect.h))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    gpui_kit::component::button::Button::new("preset-cycle")
                        .secondary()
                        .child(
                            div()
                                .text_size(px(HEADING_PX))
                                .font_family(family.clone())
                                .text_color(rgba(fg))
                                .child(preset_name),
                        )
                        .w(px(preset_rect.w))
                        .h(px(preset_rect.h)),
                ),
        );
        root = root.child(
            div()
                .absolute()
                .left(px(apply_rect.x))
                .top(px(apply_rect.y))
                .w(px(apply_rect.w))
                .h(px(apply_rect.h))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    gpui_kit::component::button::Button::new("preset-apply")
                        .primary()
                        .child(
                            div()
                                .text_size(px(HEADING_PX))
                                .font_family(family.clone())
                                .text_color(rgba(0x14181dff))
                                .child("Apply"),
                        )
                        .w(px(apply_rect.w))
                        .h(px(apply_rect.h)),
                ),
        );
        let overridden = k
            .settings
            .buttons
            .get(&k.settings.btn_layer)
            .and_then(|m| m.get(&k.settings.btn_selected))
            .map(|b| b.overridden)
            .unwrap_or(false);
        if overridden {
            root = root.child(
                div()
                    .absolute()
                    .left(px(reset_rect.x))
                    .top(px(reset_rect.y))
                    .w(px(reset_rect.w))
                    .h(px(reset_rect.h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        gpui_kit::component::button::Button::new("preset-reset")
                            .danger()
                            .child(
                                div()
                                    .text_size(px(HEADING_PX))
                                    .font_family(family.clone())
                                .text_color(rgba(fg))
                                    .child("Reset"),
                            )
                            .w(px(reset_rect.w))
                            .h(px(reset_rect.h)),
                    ),
            );
        }
    }
    if !k.settings.action_text.is_empty() {
        root = root.child(text(
            k,
            &k.settings.action_text.clone(),
            k.font_px(),
            fg,
            false,
            x0,
            c.y + 664.0,
            cw,
        ));
    }
    root
}

impl Keyboard {
    fn settings_tap_shortcuts(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let lay = settings_layout(self.width, self.height);
        let area = settings_list_rect(lay.content, SettingsTab::Shortcuts);
        for (i, app) in self.settings.apps.iter().enumerate() {
            let r = shortcuts_pin_rect(area, i, self.settings.scroll_shortcuts);
            if r.contains(x, y) {
                let id = app.id.clone();
                if let Some(pos) = self.settings.pins.iter().position(|p| p == &id) {
                    self.settings.pins.remove(pos);
                } else if self.settings.pins.len() < 6 {
                    self.settings.pins.push(id.clone());
                }
                let path = home_bin("duo-pins-config");
                self.settings_exec(cx, vec![path, "toggle".to_string(), id]);
                cx.notify();
                return;
            }
        }
    }

    fn settings_tap_buttons(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let lay = settings_layout(self.width, self.height);
        let c = lay.content;
        for (i, layer) in ["plain", "window", "move", "workspace"].iter().enumerate() {
            if buttons_layer_rect(c, i).contains(x, y) {
                self.settings.btn_layer = layer.to_string();
                self.settings.btn_selected.clear();
                cx.notify();
                return;
            }
        }
        let (preset_rect, apply_rect, reset_rect) = buttons_editor_rects(c);
        if !self.settings.btn_selected.is_empty() {
            if preset_rect.contains(x, y) {
                if !self.settings.catalog.is_empty() {
                    self.settings.preset_idx =
                        (self.settings.preset_idx + 1) % self.settings.catalog.len();
                    cx.notify();
                }
                return;
            }
            if apply_rect.contains(x, y) {
                if let Some(p) = self.settings.catalog.get(self.settings.preset_idx) {
                    let name = p.name.clone();
                    let path = home_bin("duo-buttons-config");
                    self.settings_exec(
                        cx,
                        vec![
                            path,
                            "set".to_string(),
                            self.settings.btn_layer.clone(),
                            self.settings.btn_selected.clone(),
                            name,
                        ],
                    );
                }
                return;
            }
            if reset_rect.contains(x, y) {
                let path = home_bin("duo-buttons-config");
                self.settings_exec(
                    cx,
                    vec![
                        path,
                        "reset".to_string(),
                        self.settings.btn_layer.clone(),
                        self.settings.btn_selected.clone(),
                    ],
                );
                return;
            }
        }
        let area = settings_list_rect(c, SettingsTab::Buttons);
        let layer = self.settings.btn_layer.clone();
        let Some(rows) = self.settings.buttons.get(&layer).cloned() else {
            return;
        };
        for (i, name) in rows.keys().enumerate() {
            if buttons_edit_rect(area, i, self.settings.scroll_buttons).contains(x, y) {
                let action = rows.get(name).and_then(|b| b.action.clone());
                self.settings.btn_selected = name.clone();
                self.settings.preset_idx = match &action {
                    Some((kind, payload)) => self
                        .settings
                        .catalog
                        .iter()
                        .position(|p| &p.kind == kind && &p.payload == payload)
                        .unwrap_or(0),
                    None => 0,
                };
                cx.notify();
                return;
            }
        }
    }
}

pub struct PatternClient {
    tx: std::sync::Mutex<Option<std::sync::mpsc::Sender<String>>>,
}

impl PatternClient {
    fn send(&self, line: String) {
        if let Ok(g) = self.tx.lock() {
            if let Some(tx) = g.as_ref() {
                let _ = tx.send(line);
            }
        }
    }
}

impl std::fmt::Debug for PatternClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PatternClient").finish_non_exhaustive()
    }
}

fn pattern_geometry(c: Rect) -> (f32, f32, f32) {
    let size = 560.0;
    let cx = c.x + c.w / 2.0;
    let top = c.y + 210.0;
    (cx - size / 2.0, top, size / 2.0)
}

fn pattern_change_again_rect(c: Rect) -> Rect {
    Rect {
        x: c.x + c.w / 2.0 - 110.0,
        y: c.y + 800.0,
        w: 220.0,
        h: 48.0,
    }
}

fn pattern_reply_num(compact: &str, key: &str) -> Option<i64> {
    let pat = format!("\"{key}\":");
    let start = compact.find(&pat)? + pat.len();
    let rest = &compact[start..];
    let digits: String = rest
        .chars()
        .take_while(|ch| ch.is_ascii_digit() || *ch == '-')
        .collect();
    digits.parse().ok()
}

fn pattern_reply_error(compact: &str) -> Option<String> {
    let start = compact.find("\"error\":\"")? + 9;
    let rest = &compact[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

impl Keyboard {
    fn spawn_pattern_client(&mut self, cx: &mut Context<Self>) {
        if self.settings.pattern_client.is_some() {
            return;
        }
        let mut child = match std::process::Command::new("/usr/local/bin/duo-pattern-client")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(_) => {
                self.settings.pattern_status = "Pattern client unavailable".to_string();
                return;
            }
        };
        let Some(mut stdin) = child.stdin.take() else {
            return;
        };
        let Some(stdout) = child.stdout.take() else {
            return;
        };
        let (send_tx, send_rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            use std::io::Write as _;
            for line in send_rx {
                if writeln!(stdin, "{line}").is_err() || stdin.flush().is_err() {
                    break;
                }
            }
        });
        let (line_tx, line_rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            use std::io::BufRead as _;
            let mut reader = std::io::BufReader::new(stdout);
            let mut buf = String::new();
            loop {
                buf.clear();
                match reader.read_line(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if line_tx.send(buf.clone()).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        self.settings.pattern_client = Some(std::sync::Arc::new(PatternClient {
            tx: std::sync::Mutex::new(Some(send_tx)),
        }));
        let task = cx.spawn(async move |this, cx| {
            loop {
                match line_rx.try_recv() {
                    Ok(line) => {
                        let _ = this.update(cx, |this, cx| {
                            this.handle_pattern_reply(&line, cx);
                        });
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(80))
                            .await;
                        let _ = this.update(cx, |this, cx| {
                            this.pattern_tick(cx);
                        });
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        let _ = this.update(cx, |this, cx| {
                            this.settings.pattern_client = None;
                            this.settings.pattern_busy = false;
                            this.settings.pattern_status = "Pattern client exited".to_string();
                            cx.notify();
                        });
                        break;
                    }
                }
            }
        });
        self._tasks.push(task);
        self.pattern_request("status", "{\"op\":\"status\"}".to_string());
    }

    fn pattern_request(&mut self, op: &str, payload: String) {
        self.settings.pattern_pending = op.to_string();
        self.settings.pattern_busy = op != "status";
        if let Some(client) = &self.settings.pattern_client {
            client.send(payload);
        }
    }

    fn pattern_default_status(&self) -> String {
        use duodeck_core::pattern::PatternMode;
        match (self.settings.pattern_step, self.settings.pattern_flow.mode()) {
            (2, PatternMode::Set) => "Set a new pattern".to_string(),
            (2, _) => "Draw the new pattern".to_string(),
            _ => "Draw pattern".to_string(),
        }
    }

    fn pattern_tick(&mut self, cx: &mut Context<Self>) {
        if self.settings.pattern_locked == 0 {
            return;
        }
        self.settings.pattern_tick_n += 1;
        if self.settings.pattern_tick_n >= 12 {
            self.settings.pattern_tick_n = 0;
            self.settings.pattern_locked = self.settings.pattern_locked.saturating_sub(1);
            self.settings.pattern_status = if self.settings.pattern_locked > 0 {
                format!("Locked {}s", self.settings.pattern_locked)
            } else {
                self.pattern_default_status()
            };
            cx.notify();
        }
    }

    fn pattern_submit_draw(&mut self, cx: &mut Context<Self>) {
        use duodeck_core::pattern::{PatternMode, SubmitOutcome};
        let seq = std::mem::take(&mut self.settings.pattern_selected);
        if self.settings.pattern_locked > 0 || self.settings.pattern_busy {
            cx.notify();
            return;
        }
        match self.settings.pattern_flow.submit(&seq) {
            SubmitOutcome::TooShort => {
                self.settings.pattern_status = if self.settings.pattern_flow.mode() == PatternMode::Verify
                {
                    "Use 4+ dots".to_string()
                } else {
                    "Use 6+ dots".to_string()
                };
            }
            SubmitOutcome::FirstRecorded => {
                self.settings.pattern_status = "Draw it again".to_string();
            }
            SubmitOutcome::Mismatch => {
                self.settings.pattern_status = "Mismatch, start over".to_string();
            }
            SubmitOutcome::ReadyVerify(enc) => {
                self.settings.pattern_current = enc.clone();
                self.pattern_request(
                    "verify",
                    format!("{{\"op\":\"verify\",\"pattern\":\"{enc}\"}}"),
                );
            }
            SubmitOutcome::ReadySet(enc) => {
                self.pattern_request("set", format!("{{\"op\":\"set\",\"pattern\":\"{enc}\"}}"));
            }
            SubmitOutcome::ReadyChange(enc) => {
                let cur = self.settings.pattern_current.clone();
                self.pattern_request(
                    "change",
                    format!("{{\"op\":\"change\",\"current\":\"{cur}\",\"pattern\":\"{enc}\"}}"),
                );
            }
        }
        cx.notify();
    }

    fn handle_pattern_reply(&mut self, line: &str, cx: &mut Context<Self>) {
        use duodeck_core::pattern::PatternMode;
        let compact: String = line.chars().filter(|ch| *ch != ' ').collect();
        let ok = compact.contains("\"ok\":true");
        self.settings.pattern_busy = false;
        match self.settings.pattern_pending.as_str() {
            "status" => {
                if compact.contains("\"pattern\":false") {
                    self.settings.pattern_flow.set_mode(PatternMode::Set);
                    self.settings.pattern_step = 2;
                    self.settings.pattern_status = "Set a new pattern".to_string();
                } else {
                    self.settings.pattern_status = "Draw pattern".to_string();
                }
                if let Some(n) = pattern_reply_num(&compact, "locked") {
                    if n > 0 {
                        self.settings.pattern_locked = n as u32;
                        self.settings.pattern_status = format!("Locked {n}s");
                    }
                }
            }
            "verify" => {
                if ok {
                    self.settings.pattern_flow.set_mode(PatternMode::Change);
                    self.settings.pattern_step = 2;
                    self.settings.pattern_status = "Draw the new pattern".to_string();
                } else if let Some(n) = pattern_reply_num(&compact, "locked") {
                    if n > 0 {
                        self.settings.pattern_locked = n as u32;
                        self.settings.pattern_status = format!("Locked {n}s");
                    }
                } else if let Some(n) = pattern_reply_num(&compact, "remaining") {
                    self.settings.pattern_status = format!("Wrong (left {n})");
                } else if compact.contains("\"no_pattern\":true") {
                    self.settings.pattern_flow.set_mode(PatternMode::Set);
                    self.settings.pattern_step = 2;
                    self.settings.pattern_status = "Set a new pattern".to_string();
                } else {
                    self.settings.pattern_status = "Error".to_string();
                }
            }
            "set" => {
                if ok {
                    self.settings.pattern_step = 3;
                    self.settings.pattern_status = "Pattern set".to_string();
                } else {
                    self.settings.pattern_status = "Set failed".to_string();
                }
            }
            "change" => {
                if ok {
                    self.settings.pattern_step = 3;
                    self.settings.pattern_status = "Pattern changed".to_string();
                } else if let Some(n) = pattern_reply_num(&compact, "locked") {
                    if n > 0 {
                        self.settings.pattern_locked = n as u32;
                        self.settings.pattern_status = format!("Locked {n}s");
                    }
                } else if let Some(n) = pattern_reply_num(&compact, "remaining") {
                    self.settings.pattern_status = format!("Wrong current (left {n})");
                } else if let Some(e) = pattern_reply_error(&compact) {
                    self.settings.pattern_status = format!("Error: {e}");
                } else {
                    self.settings.pattern_status = "Error".to_string();
                }
            }
            _ => {}
        }
        cx.notify();
    }

    fn settings_tap_pattern(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        use duodeck_core::pattern::PatternMode;
        if self.settings.pattern_step != 3 {
            return;
        }
        let lay = settings_layout(self.width, self.height);
        if pattern_change_again_rect(lay.content).contains(x, y) {
            self.settings
                .pattern_flow
                .set_mode(PatternMode::Verify);
            self.settings.pattern_step = 1;
            self.settings.pattern_current.clear();
            self.settings.pattern_selected.clear();
            self.settings.pattern_status = "Draw pattern".to_string();
            cx.notify();
        }
    }
}

fn render_pattern_view(k: &Keyboard, lay: &SettingsLayout, mut root: Div) -> Div {
    let c = lay.content;
    let x0 = c.x + 32.0;
    let cw = c.w - 64.0;
    let fg = k.theme.text.to_u32_rgba();
    let dim = k.theme.text_dim.to_u32_rgba();
    let family = SharedString::from(k.config.font_family.clone());
    root = root.child(text(
        k,
        "Pattern",
        k.font_px() * 1.15,
        dim,
        true,
        x0,
        c.y + 24.0,
        cw,
    ));
    let hint = match k.settings.pattern_step {
        2 => "2) Draw the new pattern (twice)",
        3 => "Unlock pattern",
        _ => "1) Draw the current pattern",
    };
    root = root.child(text(k, hint, k.font_px(), fg, false, x0, c.y + 80.0, cw));
    if !k.settings.pattern_status.is_empty() {
        root = root.child(text(
            k,
            &k.settings.pattern_status.clone(),
            k.font_px(),
            k.theme.accent.to_u32_rgba(),
            true,
            x0,
            c.y + 120.0,
            cw,
        ));
    }
    let (ox, oy, step) = pattern_geometry(c);
    let dot_r = 26.0;
    for i in 0..9 {
        let (cx, cy) = duodeck_core::pattern::dot_center(i, ox, oy, step);
        let selected = k.settings.pattern_selected.contains(&i);
        let col = if selected {
            k.theme.accent.to_u32_rgba()
        } else {
            dim
        };
        root = root.child(
            div()
                .absolute()
                .left(px(cx - dot_r))
                .top(px(cy - dot_r))
                .w(px(dot_r * 2.0))
                .h(px(dot_r * 2.0))
                .rounded(px(dot_r))
                .bg(rgba(col)),
        );
    }
    if k.settings.pattern_step == 3 {
        let r = pattern_change_again_rect(c);
        root = root.child(
            div()
                .absolute()
                .left(px(r.x))
                .top(px(r.y))
                .w(px(r.w))
                .h(px(r.h))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    gpui_kit::component::button::Button::new("pattern-again")
                        .secondary()
                        .child(
                            div()
                                .text_size(px(HEADING_PX))
                                .font_family(family.clone())
                                .text_color(rgba(fg))
                                .child("Change again"),
                        )
                        .w(px(r.w))
                        .h(px(r.h)),
                ),
        );
    }
    root
}
