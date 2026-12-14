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

/// Button-label size for settings controls: 80% of the deck font,
/// clamped so labels stay readable but never overflow the fixed
/// 48px-high buttons (default deck font 28px -> 22.4px labels).
fn settings_btn_px(font_px: f32) -> f32 {
    (font_px * 0.8).clamp(18.0, 24.0)
}

/// Content-button label size: matches the view titles
/// (`font_px * 1.15`), capped so fixed-width buttons still fit.
/// The rail keeps the smaller `settings_btn_px`.
fn content_btn_px(font_px: f32) -> f32 {
    (font_px * 1.15).clamp(18.0, 36.0)
}

/// OK/CANCEL label size in the Buttons Edit dialog: same size as
/// the factory-reset confirmation dialog's buttons
/// (`font_px * 1.15` in `deck_view::render_reset_alert`), clamped
/// like the other content buttons.
fn buttons_alert_label_px(font_px: f32) -> f32 {
    content_btn_px(font_px)
}

/// Lock switch geometry: (track_w, track_h, thumb). Track height is
/// 0.6x the 96px number row height.
fn lock_switch_dims() -> (f32, f32, f32) {
    (106.0, 58.0, 50.0)
}

/// Lock number row geometry: (width, height, stepper button width).
/// Custom-drawn instead of gpui-kit NumberInput: with
/// `Size::Size(38)` the kit renders text at 0.875 * 38 = 33px inside
/// an editor whose line-height is fixed at 1.25rem (20px), so digit
/// tops and bottoms were clipped.
fn lock_num_dims() -> (f32, f32, f32) {
    (340.0, 96.0, 64.0)
}

/// Stepped lock value and its config key for a +/- tap, clamped to
/// 0..=86400. suspend_after / idle_lock step by 60, screensaver by 30.
fn lock_stepped_value(cur: u32, idx: usize, increment: bool) -> (u32, &'static str) {
    let (key, step) = match idx {
        0 => ("suspend_after", 60_i64),
        1 => ("idle_lock", 60),
        _ => ("idle_screensaver", 30),
    };
    let d = if increment { step } else { -step };
    ((cur as i64 + d).clamp(0, 86400) as u32, key)
}

const SHORTCUT_PIN_SIZE: f32 = 72.0;
const BUTTONS_ROW_H: f32 = 112.0;

const SHORTCUT_ROW_H: f32 = 96.0;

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
    pub btn_alert: Option<String>,
    pub btn_alert_selected: Option<usize>,
    pub btn_alert_scroll: f32,
    pub btn_alert_down: Option<(i64, f32, f32, f32)>,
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
    let rail_w = 256.0;
    let mut rail_tabs = [Rect {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
    }; 6];
    for (i, t) in rail_tabs.iter_mut().enumerate() {
        *t = Rect {
            x: 12.0,
            y: 16.0 + i as f32 * 89.6,
            w: rail_w - 24.0,
            h: 76.8,
        };
    }
    SettingsLayout {
        rail_tabs,
        close: Rect {
            x: w - 198.0,
            y: 16.0,
            w: 182.0,
            h: 84.0,
        },
        content: Rect {
            x: rail_w,
            y: 116.0,
            w: w - rail_w,
            h: h - 116.0,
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
        if self.settings.btn_alert.is_some() {
            let rects = self.buttons_alert_rects_now();
            if rects.list.contains(x, y) {
                self.settings.btn_alert_down =
                    Some((id, x, y, self.settings.btn_alert_scroll));
            } else if !rects.panel.contains(x, y) {
                self.close_buttons_alert(cx);
            }
            return;
        }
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
        if self.settings.tab == SettingsTab::Buttons {
            let area = settings_list_rect(lay.content, self.settings.tab);
            if area.contains(x, y) {
                self.settings.drag = Some((id, y, self.settings.scroll_buttons));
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
        if let Some((did, _sx, start_y, start_scroll)) = self.settings.btn_alert_down {
            if did == id {
                let rects = self.buttons_alert_rects_now();
                let count = self.buttons_alert_count();
                let max = (count as f32 * 56.0 - rects.list.h).max(0.0);
                self.settings.btn_alert_scroll =
                    (start_scroll + (start_y - y)).clamp(0.0, max);
                cx.notify();
                return true;
            }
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
        self.settings.scroll_buttons = v;
        cx.notify();
        true
    }

    pub fn settings_up(&mut self, id: i64, x: f32, y: f32, cx: &mut Context<Self>) -> bool {
        if self.settings.pattern_drawing == Some(id) {
            self.settings.pattern_drawing = None;
            self.pattern_submit_draw(cx);
            return true;
        }
        if let Some((did, sx, sy, _)) = self.settings.btn_alert_down {
            if did == id {
                self.settings.btn_alert_down = None;
                if (x - sx).abs() < 14.0 && (y - sy).abs() < 14.0 {
                    self.buttons_alert_tap(x, y, cx);
                }
                cx.notify();
                return true;
            }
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
            SettingsTab::Lock => {}
            SettingsTab::Power => {
                let c = lay.content;
                for (i, mode) in [
                    GovernorMode::Performance,
                    GovernorMode::Balanced,
                    GovernorMode::Powersave,
                ]
                .iter()
                .enumerate()
                {
                    let r = power_button_rect(c, i);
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
            SettingsTab::Shortcuts => {}
            SettingsTab::Buttons => self.settings_tap_buttons(x, y, cx),
            SettingsTab::Pattern => self.settings_tap_pattern(x, y, cx),
        }
    }

}


fn reset_button_rect(c: Rect) -> Rect {
    Rect {
        x: c.x + (c.w - 560.0) / 2.0,
        y: c.y + 280.0,
        w: 560.0,
        h: 84.0,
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

pub fn render_settings(k: &Keyboard, deck: &DeckLayout, kb: gpui::WeakEntity<Keyboard>) -> Div {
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
                    .text_size(px(settings_btn_px(k.font_px())))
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
                            .text_size(px(content_btn_px(k.font_px())))
                            .font_family(family.clone())
                            .child("Close"),
                    )
                    .with_size(gpui_kit::component::Size::Medium)
                    .w(px(lay.close.w))
                    .h(px(lay.close.h)),
            ),
    );

    match k.settings.tab {
        SettingsTab::Lock => root = render_lock_view(k, &lay, root, kb.clone()),
        SettingsTab::Power => root = render_power_view(k, &lay, root),
        SettingsTab::Reset => root = render_reset_view(k, &lay, root),
        SettingsTab::Pattern => root = render_pattern_view(k, &lay, root),
        SettingsTab::Shortcuts => root = render_shortcuts_view(k, &lay, root),
        SettingsTab::Buttons => root = render_buttons_view(k, &lay, root, kb.clone()),
    }
    root
}

fn render_lock_view(
    k: &Keyboard,
    lay: &SettingsLayout,
    mut root: Div,
    kb: gpui::WeakEntity<Keyboard>,
) -> Div {
    let c = lay.content;
    let x0 = c.x + 32.0;
    let cw = c.w - 64.0;
    let cfg = k.settings.lock_cfg;
    let dim = k.theme.text_dim.to_u32_rgba();
    let fg = k.theme.text.to_u32_rgba();
    let heading = k.font_px() * 1.15;
    let label_size = content_btn_px(k.font_px());
    let family = SharedString::from(k.config.font_family.clone());
    let make_label = |text: &'static str| {
        let family = family.clone();
        move |_window: &mut gpui::Window, _cx: &mut gpui::App| {
            div()
                .text_size(px(label_size))
                .text_color(rgba(fg))
                .font_family(family.clone())
                .child(text)
        }
    };

    root = root.child(text(
        k,
        "Lock",
        heading,
        dim,
        true,
        x0,
        c.y + 24.0,
        cw,
    ));

    use gpui::StatefulInteractiveElement as _;
    let mut form = gpui_kit::component::form::Form::horizontal()
        .label_width(px(400.))
        .label_text_size(gpui::rems(k.font_px() / 16.0));
    // Custom stepper rows (see lock_num_dims): digits render at
    // label_size with a normal line-height, so nothing clips.
    let (num_w, num_h, step_w) = lock_num_dims();
    let fill = k.theme.key_fill.to_u32_rgba();
    for idx in 0..3 {
        let label = ["Suspend after (s)", "Idle lock (s)", "Screensaver (s)"][idx];
        let value = k.lock_cfg_value(idx).to_string();
        let step_btn = |kb_btn: gpui::WeakEntity<Keyboard>, inc: bool, glyph: &'static str| {
            let fam = family.clone();
            div()
                .id(SharedString::from(if inc {
                    format!("lock-num-{idx}-plus")
                } else {
                    format!("lock-num-{idx}-minus")
                }))
                .w(px(step_w))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|this| this.bg(rgba(k.theme.key_fill_pressed.to_u32_rgba())))
                .on_click(move |_ev, _w, cx| {
                    if let Some(this) = kb_btn.upgrade() {
                        let _ = this.update(cx, |this, cx| this.step_lock_value(idx, inc, cx));
                    }
                })
                .child(
                    div()
                        .text_size(px(label_size))
                        .text_color(rgba(fg))
                        .font_family(fam)
                        .child(glyph),
                )
        };
        let row = div()
            .flex()
            .flex_row()
            .w(px(num_w))
            .h(px(num_h))
            .rounded(px(10.))
            .bg(rgba(fill))
            .border_1()
            .border_color(rgba(k.theme.text_dim.to_u32_rgba()))
            .child(step_btn(kb.clone(), false, "-"))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_size(px(label_size))
                            .text_color(rgba(fg))
                            .font_family(family.clone())
                            .child(SharedString::from(value)),
                    ),
            )
            .child(step_btn(kb.clone(), true, "+"));
        form = form.child(
            gpui_kit::component::form::field()
                .label_fn(make_label(label))
                .child(row),
        );
    }
    let switch_kb = kb.clone();
    let switch_now = !cfg.pattern_invisible;
    let (track_w, track_h, thumb) = lock_switch_dims();
    use gpui::InteractiveElement as _;
    form = form.child(
        gpui_kit::component::form::field()
            .label_fn(make_label("Hide pattern lines"))
            .child(
                div()
                    .id("settings-hide-lines-switch")
                    .relative()
                    .w(px(track_w))
                    .h(px(track_h))
                    .rounded(px(track_h / 2.0))
                    .bg(rgba(if cfg.pattern_invisible {
                        k.theme.accent.to_u32_rgba()
                    } else {
                        k.theme.key_fill.to_u32_rgba()
                    }))
                    .border_1()
                    .border_color(rgba(k.theme.text_dim.to_u32_rgba()))
                    .cursor_pointer()
                    .on_click(move |_ev, _window, cx| {
                        if let Some(this) = switch_kb.upgrade() {
                            let _ = this.update(cx, |this, cx| {
                                this.set_pattern_invisible(switch_now, cx);
                            });
                        }
                    })
                    .child(
                        div()
                            .absolute()
                            .left(px(if cfg.pattern_invisible {
                                track_w - thumb - 4.
                            } else {
                                4.
                            }))
                            .top(px(4.))
                            .w(px(thumb))
                            .h(px(thumb))
                            .rounded(px(thumb / 2.0))
                            .bg(rgba(0xffffffff)),
                    ),
            ),
    );
    root = root.child(
        div()
            .absolute()
            .left(px(x0))
            .top(px(c.y + 84.0))
            .w(px(cw))
            .child(form),
    );
    root = root.child(text(
        k,
        "Changes save immediately.",
        k.font_px(),
        dim,
        false,
        x0,
        c.y + 560.0,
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
        let r = power_button_rect(c, i);
        let btn = gpui_kit::component::button::Button::new(format!("settings-gov-{i}"))
            .large()
            .child(
                div()
                    .text_size(px(content_btn_px(k.font_px())))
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
                .left(px(r.x))
                .top(px(r.y))
                .w(px(r.w))
                .h(px(r.h))
                .flex()
                .items_center()
                .child(btn.w(px(r.w)).h(px(r.h))),
        );
    }
    root = root.child(text(
        k,
        "Changes save immediately. Performance is applied at boot by default.",
        k.small_font_px(),
        k.theme.text_dim.to_u32_rgba(),
        false,
        x0,
        c.y + 132.0 + 2.0 * 108.0 + 84.0 + 16.0,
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
    root = root.child(
        div()
            .absolute()
            .left(px(x0))
            .top(px(c.y + 104.0))
            .w(px(cw))
            .child(
                gpui_kit::component::alert::Alert::error(
                    "settings-reset-alert",
                    gpui_kit::component::text::Text::from(
                        gpui_kit::component::text::TextView::markdown(
                            "settings-reset-alert-text",
                            "This deletes the unlock pattern and restores lock settings to defaults. Your files and apps are kept.",
                        )
                        .text_size(px(content_btn_px(k.font_px()))),
                    ),
                )
                .with_size(gpui_kit::component::Size::Large)
                .w(px(cw)),
            ),
    );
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
                            .text_size(px(content_btn_px(k.font_px())))
                            .text_color(rgba(0xffffffff))
                            .font_family(SharedString::from(k.config.font_family.clone()))
                            .child("Factory Reset"),
                    )
                    .w(px(r.w))
                    .h(px(r.h)),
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
            y: c.y + 232.0,
            w: c.w - 64.0,
            h: 596.0,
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
    let row_h = match k.settings.tab {
        SettingsTab::Buttons => 112.0,
        _ => 64.0,
    };
    ((rows as f32 * row_h) - area.h).max(0.0)
}


fn buttons_layer_rect(c: Rect, i: usize) -> Rect {
    Rect {
        x: c.x + 32.0 + i as f32 * 228.0,
        y: c.y + 104.0,
        w: 220.0,
        h: 64.0,
    }
}

fn power_button_rect(c: Rect, i: usize) -> Rect {
    let w = (c.w - 64.0) * 0.6;
    Rect {
        x: c.x + (c.w - w) / 2.0,
        y: c.y + 132.0 + i as f32 * 108.0,
        w,
        h: 84.0,
    }
}



fn render_shortcuts_view(k: &Keyboard, lay: &SettingsLayout, mut root: Div) -> Div {
    let c = lay.content;
    let x0 = c.x + 32.0;
    let cw = c.w - 64.0;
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
        "Pinned apps show as deck tiles (max 6).",
        k.font_px(),
        k.theme.text_dim.to_u32_rgba(),
        false,
        x0,
        c.y + 80.0,
        cw,
    ));
    let area = settings_list_rect(c, SettingsTab::Shortcuts);
    if let Some(list) = &k.shortcuts_list {
        root = root.child(
            div()
                .absolute()
                .left(px(area.x))
                .top(px(area.y + 20.))
                .w(px(area.w))
                .h(px(area.h - 40.))
                .child(gpui_kit::component::list::List::new(list).size_full()),
        );
    }
    root
}

fn render_buttons_view(
    k: &Keyboard,
    lay: &SettingsLayout,
    mut root: Div,
    kb: gpui::WeakEntity<Keyboard>,
) -> Div {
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
                    .text_size(px(content_btn_px(k.font_px())))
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
        let catalog = &k.settings.catalog;
        let layer_name = k.settings.btn_layer.clone();
        let mut row_items: Vec<Div> = Vec::new();
        for (i, (name, binding)) in rows.iter().enumerate() {
            let row_abs_y = area.y + i as f32 * BUTTONS_ROW_H - k.settings.scroll_buttons;
            if row_abs_y > area.y + area.h {
                continue;
            }
            let current_label = binding
                .action
                .as_ref()
                .and_then(|(kind, payload)| {
                    catalog
                        .iter()
                        .find(|p| &p.kind == kind && &p.payload == payload)
                        .map(|p| p.name.clone())
                })
                .unwrap_or_else(|| {
                    duodeck_core::settings::fmt_action(binding.action.as_ref())
                });
            let label_color = if binding.overridden {
                k.theme.accent.to_u32_rgba()
            } else {
                fg
            };
            let kb_edit = kb.clone();
            let name_edit = name.clone();
            let btn = div()
                .flex()
                .items_center()
                .w(px(640.))
                .h(px(101.))
                .px(px(20.))
                .rounded(px(12.))
                .bg(rgba(k.theme.key_fill.to_u32_rgba()))
                .border_1()
                .border_color(rgba(k.theme.key_border.to_u32_rgba()))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(content_btn_px(k.font_px())))
                        .font_family(family.clone())
                        .text_color(rgba(label_color))
                        .truncate()
                        .child(current_label),
                )
                .child(
                    gpui_kit::component::button::Button::new(format!("btn-edit-{name}"))
                        .secondary()
                        .child(
                            div()
                                .text_size(px(content_btn_px(k.font_px())))
                                .font_family(family.clone())
                                .text_color(rgba(fg))
                                .child("Edit"),
                        )
                        .w(px(160.))
                        .h(px(101.))
                        .on_click(move |_ev, _w, cx| {
                            if let Some(this) = kb_edit.upgrade() {
                                let _ = this.update(cx, |this, cx| {
                                    this.open_buttons_alert(&name_edit, cx);
                                });
                            }
                        }),
                );
            let row = div()
                .relative()
                .w_full()
                .h(px(BUTTONS_ROW_H))
                .child(text(
                    k,
                    name,
                    content_btn_px(k.font_px()),
                    fg,
                    true,
                    0.0,
                    30.0,
                    190.0,
                ))
                .child(
                    div()
                        .absolute()
                        .left(px(200.))
                        .top(px(0.))
                        .child(btn),
                );
            row_items.push(row);
        }
        root = root.child(
            div()
                .absolute()
                .left(px(area.x))
                .top(px(area.y))
                .w(px(area.w))
                .h(px(area.h))
                .overflow_hidden()
                .child(
                    div()
                        .relative()
                        .top(px(-k.settings.scroll_buttons))
                        .w_full()
                        .children(row_items),
                ),
        );
    }
    if !k.settings.action_text.is_empty() {
        root = root.child(text(
            k,
            &k.settings.action_text.clone(),
            k.font_px(),
            fg,
            false,
            x0,
            area.y - 56.0,
            cw,
        ));
    }
    root
}

impl Keyboard {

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
    let top = c.y + 202.0;
    (cx - size / 2.0, top, size / 2.0)
}

fn pattern_change_again_rect(c: Rect) -> Rect {
    Rect {
        x: c.x + c.w / 2.0 - 110.0,
        y: c.y + 792.0,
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
                                .text_size(px(content_btn_px(k.font_px())))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn btn_label_px_scales_with_font_and_clamps() {
        // Default full-deck font is 28px (20 * 1.4): buttons get 80%.
        assert!((settings_btn_px(28.0) - 22.4).abs() < 0.01);
        // Clamped so fixed 48px-high buttons never overflow.
        assert_eq!(settings_btn_px(40.0), 24.0);
        assert_eq!(settings_btn_px(16.0), 18.0);
    }

    #[test]
    fn rail_tabs_are_taller_for_easy_tapping() {
        let lay = settings_layout(1280.0, 960.0);
        // x1.6 height/step over the previous 48px/56px.
        assert!((lay.rail_tabs[0].h - 76.8).abs() < 0.01);
        assert!((lay.rail_tabs[1].y - lay.rail_tabs[0].y - 89.6).abs() < 0.01);
        let last = lay.rail_tabs[5];
        assert!(last.y + last.h <= 960.0);
    }

    #[test]
    fn content_btn_px_matches_title_size() {
        // Titles render at font_px * 1.15; content buttons match them.
        assert!((content_btn_px(28.0) - 32.2).abs() < 0.01);
    }

    #[test]
    fn buttons_alert_label_px_matches_factory_reset_dialog() {
        // The factory-reset confirmation dialog (render_reset_alert)
        // labels its buttons at font_px * 1.15; the Buttons Edit
        // dialog's OK/CANCEL must use that same size, not the kit
        // default label size.
        assert!((buttons_alert_label_px(28.0) - 28.0 * 1.15).abs() < 0.01);
        assert!((buttons_alert_label_px(20.0) - 20.0 * 1.15).abs() < 0.01);
    }

    #[test]
    fn power_button_rect_is_sixty_percent() {
        let c = Rect {
            x: 256.0,
            y: 0.0,
            w: 1024.0,
            h: 960.0,
        };
        let r = power_button_rect(c, 0);
        assert!((r.w - (1024.0 - 64.0) * 0.6).abs() < 0.01);
        assert!(r.h >= 64.0);
    }

    #[test]
    fn layer_buttons_fit_title_size_labels() {
        let c = Rect {
            x: 256.0,
            y: 0.0,
            w: 1024.0,
            h: 960.0,
        };
        // "workspace" at the 32.2px title size needs ~174px + padding.
        assert!(buttons_layer_rect(c, 3).w >= 200.0);
    }

    #[test]
    fn close_button_is_one_point_five_times_taller() {
        let lay = settings_layout(1280.0, 960.0);
        assert!((lay.close.h - 84.0).abs() < 0.01);
    }

    #[test]
    fn power_buttons_centered_with_gaps() {
        let c = Rect {
            x: 256.0,
            y: 0.0,
            w: 1024.0,
            h: 960.0,
        };
        let r0 = power_button_rect(c, 0);
        let r1 = power_button_rect(c, 1);
        assert!((r0.x - (c.x + (c.w - r0.w) / 2.0)).abs() < 0.01);
        assert!((r1.y - r0.y - (r0.h + 24.0)).abs() < 0.01);
    }

    #[test]
    fn reset_button_centered_horizontally() {
        let c = Rect {
            x: 256.0,
            y: 0.0,
            w: 1024.0,
            h: 960.0,
        };
        let r = reset_button_rect(c);
        assert!((r.x - (c.x + (c.w - r.w) / 2.0)).abs() < 0.01);
    }

    #[test]
    fn content_starts_below_close_button() {
        let lay = settings_layout(1280.0, 960.0);
        // Close occupies y 16..100; content begins 16px below it.
        assert!((lay.content.y - 116.0).abs() < 0.01);
        assert!((lay.content.h - 844.0).abs() < 0.01);
        assert!(lay.content.y >= lay.close.y + lay.close.h + 15.0);
    }

    #[test]
    fn power_and_reset_buttons_match_close_height() {
        let lay = settings_layout(1280.0, 960.0);
        let c = Rect {
            x: 256.0,
            y: 0.0,
            w: 1024.0,
            h: 844.0,
        };
        assert!((power_button_rect(c, 0).h - lay.close.h).abs() < 0.01);
        assert!((reset_button_rect(c).h - lay.close.h).abs() < 0.01);
    }

    #[test]
    fn buttons_list_clears_layer_row_by_one_button() {
        let c = Rect {
            x: 256.0,
            y: 0.0,
            w: 1024.0,
            h: 844.0,
        };
        let layer_bottom = buttons_layer_rect(c, 0).y + buttons_layer_rect(c, 0).h;
        let area = settings_list_rect(c, SettingsTab::Buttons);
        // One layer-button height (64px) of margin below the layer row.
        assert!((area.y - layer_bottom - 64.0).abs() < 0.01);
        assert!(area.y + area.h <= c.h - 16.0);
    }

    #[test]
    fn lock_switch_is_point_six_of_input_height() {
        let (track_w, track_h, thumb) = lock_switch_dims();
        // Input rows are 96px; the switch track is 0.6x that height.
        assert!((track_h - 58.0).abs() < 0.01);
        assert!((thumb - (track_h - 8.0)).abs() < 0.01);
        assert!(track_w > thumb);
    }

    #[test]
    fn lock_number_row_dims_fit_value_and_steppers() {
        let (w, h, btn_w) = lock_num_dims();
        assert!((w - 340.0).abs() < 0.01);
        assert!((h - 96.0).abs() < 0.01);
        // Stepper buttons stay finger-sized, value area keeps room for digits.
        assert!(btn_w >= 56.0);
        assert!(w - 2.0 * btn_w >= 180.0);
    }

    #[test]
    fn lock_stepped_value_steps_and_clamps() {
        // suspend_after / idle_lock step by 60, screensaver by 30.
        assert_eq!(lock_stepped_value(300, 0, true), (360, "suspend_after"));
        assert_eq!(lock_stepped_value(300, 0, false), (240, "suspend_after"));
        assert_eq!(lock_stepped_value(120, 1, true), (180, "idle_lock"));
        assert_eq!(lock_stepped_value(0, 2, true), (30, "idle_screensaver"));
        // Clamped to 0..=86400.
        assert_eq!(lock_stepped_value(0, 1, false), (0, "idle_lock"));
        assert_eq!(lock_stepped_value(86370, 0, true), (86400, "suspend_after"));
    }

    #[test]
    fn shortcut_rows_fit_enlarged_pin() {
        assert!((SHORTCUT_PIN_SIZE - 72.0).abs() < 0.01);
        assert!(SHORTCUT_ROW_H >= SHORTCUT_PIN_SIZE + 16.0);
    }
}


impl Keyboard {
    fn lock_cfg_value(&self, idx: usize) -> u32 {
        match idx {
            0 => self.settings.lock_cfg.suspend_after,
            1 => self.settings.lock_cfg.idle_lock,
            _ => self.settings.lock_cfg.idle_screensaver,
        }
    }

    fn set_pattern_invisible(&mut self, now: bool, cx: &mut Context<Self>) {
        if self.settings.lock_cfg.pattern_invisible == now {
            return;
        }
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
    }

    fn step_lock_value(&mut self, idx: usize, increment: bool, cx: &mut Context<Self>) {
        let cur = self.lock_cfg_value(idx);
        let (v, key) = lock_stepped_value(cur, idx, increment);
        if v == cur {
            return;
        }
        match idx {
            0 => self.settings.lock_cfg.suspend_after = v,
            1 => self.settings.lock_cfg.idle_lock = v,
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

    fn toggle_pin(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(pos) = self.settings.pins.iter().position(|p| p == id) {
            self.settings.pins.remove(pos);
        } else if self.settings.pins.len() < 6 {
            self.settings.pins.push(id.to_string());
        }
        let path = home_bin("duo-pins-config");
        self.settings_exec(cx, vec![path, "toggle".to_string(), id.to_string()]);
        self.refresh_shortcuts_delegate(cx);
        cx.notify();
    }

    fn refresh_shortcuts_delegate(&mut self, cx: &mut Context<Self>) {
        if let Some(list) = &self.shortcuts_list {
            let apps = self.settings.apps.clone();
            let pins = self.settings.pins.clone();
            list.update(cx, |state, cx| {
                let d = state.delegate_mut();
                if d.apps.len() != apps.len()
                    || d.pins != pins
                    || d.apps
                        .first()
                        .map(|a| a.id.clone())
                        != apps.first().map(|a| a.id.clone())
                {
                    d.apps = apps;
                    d.pins = pins;
                    cx.notify();
                }
            });
        }
    }

    pub fn ensure_settings_entities(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        if self.shortcuts_list.is_none() {
            let delegate = ShortcutsDelegate {
                apps: self.settings.apps.clone(),
                pins: self.settings.pins.clone(),
                kb: cx.weak_entity(),
                font_family: SharedString::from(self.config.font_family.clone()),
                accent: self.theme.accent.to_u32_rgba(),
                dark_fill: self.theme.key_fill.to_u32_rgba(),
                muted: self.theme.text_dim.to_u32_rgba(),
                text: self.theme.text.to_u32_rgba(),
                font_px: self.font_px(),
            };
            let list = cx.new(|cx| {
                let mut state = gpui_kit::component::list::ListState::new(delegate, window, cx);
                state.set_selectable(false, cx);
                state
            });
            self.shortcuts_list = Some(list);
        } else {
            self.refresh_shortcuts_delegate(cx);
        }
    }
}

pub struct ShortcutsDelegate {
    apps: Vec<duodeck_core::apps::AppEntry>,
    pins: Vec<String>,
    kb: gpui::WeakEntity<Keyboard>,
    font_family: SharedString,
    accent: u32,
    dark_fill: u32,
    muted: u32,
    text: u32,
    font_px: f32,
}

impl gpui_kit::component::list::ListDelegate for ShortcutsDelegate {
    type Item = gpui_kit::component::list::ListItem;

    fn items_count(&self, _section: usize, _cx: &gpui::App) -> usize {
        self.apps.len()
    }

    fn set_selected_index(
        &mut self,
        _selected: Option<gpui_kit::component::IndexPath>,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<gpui_kit::component::list::ListState<Self>>,
    ) {
    }

    fn render_item(
        &mut self,
        index: gpui_kit::component::IndexPath,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<gpui_kit::component::list::ListState<Self>>,
    ) -> Option<Self::Item> {
        use gpui::InteractiveElement as _;
        let app = self.apps.get(index.row)?.clone();
        let text_px = self.font_px * 1.5;
        let pinned = self.pins.iter().any(|p| p == &app.id);
        let kb = self.kb.clone();
        let id = app.id.clone();
        let row = div()
            .flex()
            .items_center()
            .gap(px(14.))
            .w_full()
            .h(px(SHORTCUT_ROW_H))
            .child(
                div()
                    .id(format!("pin-{id}"))
                    .w(px(SHORTCUT_PIN_SIZE))
                    .h(px(SHORTCUT_PIN_SIZE))
                    .rounded(px(15.))
                    .bg(rgba(if pinned { self.accent } else { self.dark_fill }))
                    .border_1()
                    .border_color(rgba(self.muted))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_click(move |_ev, _window, cx| {
                        let id = id.clone();
                        if let Some(this) = kb.upgrade() {
                            let _ = this.update(cx, |this, cx| {
                                this.toggle_pin(&id, cx);
                            });
                        }
                    })
                    .child(
                        gpui_kit::component::Icon::new(if pinned {
                            gpui_kit::assets::IconName::Pin
                        } else {
                            gpui_kit::assets::IconName::PinOff
                        })
                        .size(px(39.))
                        .text_color(rgba(if pinned { 0xffffffff } else { self.text })),
                    ),
            )
            .child(
                div()
                    .w(px(60.))
                    .flex()
                    .justify_center()
                    .text_size(px(text_px))
                    .text_color(rgba(self.text))
                    .font_family(self.font_family.clone())
                    .child(duodeck_core::apps::glyph(&app)),
            )
            .child(
                div()
                    .text_size(px(text_px))
                    .text_color(rgba(self.text))
                    .font_family(self.font_family.clone())
                    .child(app.name.clone()),
            );
        Some(
            gpui_kit::component::list::ListItem::new(index.row)
                .h(px(SHORTCUT_ROW_H))
                .child(row),
        )
    }
}

impl Keyboard {
    fn buttons_alert_count(&self) -> usize {
        let extra = self
            .settings
            .btn_alert
            .as_ref()
            .and_then(|name| {
                self.settings
                    .buttons
                    .get(&self.settings.btn_layer)
                    .and_then(|m| m.get(name))
            })
            .is_some_and(|b| b.overridden) as usize;
        self.settings.catalog.len() + extra
    }

    fn buttons_alert_rects_now(&self) -> duodeck_core::deck::ButtonsAlertRects {
        let win = Rect {
            x: 0.0,
            y: 0.0,
            w: self.width,
            h: self.height,
        };
        duodeck_core::deck::buttons_alert_rects(win, self.buttons_alert_count() as f32 * 56.0)
    }

    fn open_buttons_alert(&mut self, name: &str, cx: &mut Context<Self>) {
        let layer = self.settings.btn_layer.clone();
        let selected = self
            .settings
            .buttons
            .get(&layer)
            .and_then(|m| m.get(name))
            .and_then(|b| b.action.as_ref())
            .and_then(|(k, pl)| {
                self.settings
                    .catalog
                    .iter()
                    .position(|p| &p.kind == k && &p.payload == pl)
            });
        self.settings.btn_alert = Some(name.to_string());
        self.settings.btn_alert_selected = selected;
        let rects = self.buttons_alert_rects_now();
        let max = (self.buttons_alert_count() as f32 * 56.0 - rects.list.h).max(0.0);
        self.settings.btn_alert_scroll = selected
            .map(|i| (i as f32 * 56.0 - rects.list.h / 2.0).clamp(0.0, max))
            .unwrap_or(0.0);
        self.settings.btn_alert_down = None;
        // A stale pattern finger must not submit while the modal is open.
        self.settings.pattern_drawing = None;
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(80))
                .await;
            let _ = this.update(cx, |this, cx| cx.notify());
        });
        self._tasks.push(task);
        cx.notify();
    }

    fn close_buttons_alert(&mut self, cx: &mut Context<Self>) {
        self.settings.btn_alert = None;
        self.settings.btn_alert_down = None;
        cx.notify();
    }

    fn apply_buttons_alert(&mut self, cx: &mut Context<Self>) {
        let Some(name) = self.settings.btn_alert.take() else {
            return;
        };
        self.settings.btn_alert_down = None;
        let Some(idx) = self.settings.btn_alert_selected else {
            cx.notify();
            return;
        };
        let layer = self.settings.btn_layer.clone();
        let path = home_bin("duo-buttons-config");
        if idx < self.settings.catalog.len() {
            let pname = self.settings.catalog[idx].name.clone();
            self.settings_exec(
                cx,
                vec![path, "set".to_string(), layer, name, pname],
            );
        } else {
            self.settings_exec(cx, vec![path, "reset".to_string(), layer, name]);
        }
        cx.notify();
    }

    fn buttons_alert_tap(&mut self, x: f32, y: f32, cx: &mut Context<Self>) {
        let rects = self.buttons_alert_rects_now();
        if !rects.list.contains(x, y) {
            return;
        }
        let idx = ((y - rects.list.y + self.settings.btn_alert_scroll) / 56.0).floor() as i64;
        if idx < 0 || idx as usize >= self.buttons_alert_count() {
            return;
        }
        let row_y = rects.list.y + idx as f32 * 56.0 - self.settings.btn_alert_scroll;
        if row_y < rects.list.y || row_y + 56.0 > rects.list.y + rects.list.h {
            return;
        }
        self.settings.btn_alert_selected = Some(idx as usize);
        cx.notify();
    }
}



pub fn render_buttons_alert(k: &Keyboard, kb: &gpui::WeakEntity<Keyboard>) -> Div {
    let lay = settings_layout(k.width, k.height);
    let win = Rect {
        x: 0.0,
        y: 0.0,
        w: lay.content.x + lay.content.w,
        h: lay.content.y + lay.content.h,
    };
    let count = k.buttons_alert_count();
    let rects = duodeck_core::deck::buttons_alert_rects(win, count as f32 * 56.0);
    let fg = k.theme.text.to_u32_rgba();
    let dim = k.theme.text_dim.to_u32_rgba();
    let accent = k.theme.accent.to_u32_rgba();
    let family = SharedString::from(k.config.font_family.clone());
    let title_px = content_btn_px(k.font_px());

    let mut root = div()
        .absolute()
        .left(px(0.))
        .top(px(0.))
        .w(px(win.w))
        .h(px(win.h));
    // Backdrop and panel emitted twice (fresh-subtree paint drop quirk,
    // same workaround as render_reset_alert).
    for _dup in 0..2 {
        root = root.child(
            div()
                .absolute()
                .left(px(0.))
                .top(px(0.))
                .w(px(win.w))
                .h(px(win.h))
                .bg(rgba(0x00000099)),
        );
        root = root.child(
            div()
                .absolute()
                .left(px(rects.panel.x))
                .top(px(rects.panel.y))
                .w(px(rects.panel.w))
                .h(px(rects.panel.h))
                .rounded(px(16.))
                .bg(rgba(k.theme.panel_bg.to_u32_rgba()))
                .border_1()
                .border_color(rgba(accent)),
        );
    }
    let duo_text = |root: Div, x: f32, y: f32, size: f32, color: u32, bold: bool, label: String| -> Div {
        let mut root = root;
        for _ in 0..2 {
            root = root.child(
                div()
                    .absolute()
                    .left(px(x))
                    .top(px(y))
                    .w(px(rects.panel.w - 48.0))
                    .h(px(size * 1.4))
                    .child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .top(px(0.))
                            .w(px(rects.panel.w - 48.0))
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .text_size(px(size))
                                    .text_color(rgba(color))
                                    .font_family(family.clone())
                                    .font_weight(if bold {
                                        FontWeight::BOLD
                                    } else {
                                        FontWeight(k.config.font_weight as f32)
                                    })
                                    .child(SharedString::from(label.clone())),
                            ),
                    ),
            );
        }
        root
    };
    root = duo_text(
        root,
        rects.panel.x + 24.0,
        rects.panel.y + 20.0,
        title_px,
        fg,
        true,
        "Assign function".to_string(),
    );
    let binding_name = k.settings.btn_alert.clone().unwrap_or_default();
    root = duo_text(
        root,
        rects.panel.x + 24.0,
        rects.panel.y + 20.0 + title_px * 1.35,
        k.font_px(),
        dim,
        false,
        format!("{}.{}", k.settings.btn_layer, binding_name),
    );

    let binding = k
        .settings
        .btn_alert
        .as_ref()
        .and_then(|name| {
            k.settings
                .buttons
                .get(&k.settings.btn_layer)
                .and_then(|m| m.get(name))
        })
        .cloned();
    let mut texts: Vec<(String, u32)> = Vec::new();
    for preset in &k.settings.catalog {
        let is_current = binding
            .as_ref()
            .and_then(|b| b.action.as_ref())
            .is_some_and(|(bk, pl)| *bk == preset.kind && *pl == preset.payload);
        texts.push((
            format!(
                "{} {}",
                if is_current { "\u{2713}" } else { " " },
                preset.name
            ),
            if is_current && binding.as_ref().is_some_and(|b| b.overridden) {
                accent
            } else {
                fg
            },
        ));
    }
    if binding.as_ref().is_some_and(|b| b.overridden) {
        texts.push(("Reset to default".to_string(), 0xe06c75ff));
    }
    for (idx, (label, color)) in texts.iter().enumerate() {
        let iy = rects.list.y + idx as f32 * 56.0 - k.settings.btn_alert_scroll;
        if iy < rects.list.y || iy + 56.0 > rects.list.y + rects.list.h {
            continue;
        }
        if k.settings.btn_alert_selected == Some(idx) {
            root = root.child(
                div()
                    .absolute()
                    .left(px(rects.list.x))
                    .top(px(iy))
                    .w(px(rects.list.w))
                    .h(px(56.))
                    .rounded(px(8.))
                    .bg(rgba(k.theme.key_fill_pressed.to_u32_rgba())),
            );
        }
        root = duo_text(
            root,
            rects.list.x + 20.0,
            iy + 11.0,
            k.font_px(),
            *color,
            false,
            label.clone(),
        );
    }

    let kb_cancel = kb.clone();
    root = root.child(
        div()
            .absolute()
            .left(px(rects.cancel.x))
            .top(px(rects.cancel.y))
            .w(px(rects.cancel.w))
            .h(px(rects.cancel.h))
            .child(
                gpui_kit::component::button::Button::new("btn-alert-cancel")
                    .secondary()
                    .large()
                    .child(
                        div()
                            .text_size(px(buttons_alert_label_px(k.font_px())))
                            .font_family(family.clone())
                            .child("CANCEL"),
                    )
                    .w(px(rects.cancel.w))
                    .h(px(rects.cancel.h))
                    .on_click(move |_ev, _w, cx| {
                        if let Some(this) = kb_cancel.upgrade() {
                            let _ = this.update(cx, |this, cx| this.close_buttons_alert(cx));
                        }
                    }),
            ),
    );
    let kb_ok = kb.clone();
    root = root.child(
        div()
            .absolute()
            .left(px(rects.ok.x))
            .top(px(rects.ok.y))
            .w(px(rects.ok.w))
            .h(px(rects.ok.h))
            .child(
                gpui_kit::component::button::Button::new("btn-alert-ok")
                    .primary()
                    .large()
                    .child(
                        div()
                            .text_size(px(buttons_alert_label_px(k.font_px())))
                            .font_family(family.clone())
                            .child("OK"),
                    )
                    .w(px(rects.ok.w))
                    .h(px(rects.ok.h))
                    .on_click(move |_ev, _w, cx| {
                        if let Some(this) = kb_ok.upgrade() {
                            let _ = this.update(cx, |this, cx| this.apply_buttons_alert(cx));
                        }
                    }),
            ),
    );
    root
}
