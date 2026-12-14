
// SPDX-License-Identifier: GPL-3.0-or-later

mod app_store;
mod deck_input;
mod deck_view;
mod hypr;
mod keyboard;
mod legend_view;
mod pad;
mod pad_view;
mod render;
mod settings_view;
mod signals;
mod status_watch;

use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
use gpui::{
    point, px, App, Bounds, PlatformDisplay, Size, WindowBackgroundAppearance, WindowBounds,
    WindowKind, WindowOptions,
};
use gpui::prelude::*;
use gpui_platform::application;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

/// Sync gpui-kit popover/menu surface colors from the duodeck
/// (Omarchy-derived) theme so Kit menus match the deck panel.
pub(crate) fn sync_popover_colors(cx: &mut App, theme: &duodeck_core::theme::Theme) {
    let bg: gpui::Hsla = gpui::rgba(theme.panel_bg.to_u32_rgba()).into();
    let fg: gpui::Hsla = gpui::rgba(theme.text.to_u32_rgba()).into();
    let t = gpui_kit::component::theme::Theme::global_mut(cx);
    t.popover = bg;
    t.popover_foreground = fg;
}

fn main() {
    env_logger::init();
    signals::install();

    let config = duodeck_core::config::load();
    let theme = duodeck_core::theme::load_theme();

    application().with_assets(gpui_kit::assets::AllAssets).run(move |cx: &mut App| {
        gpui_kit::init(cx);
        gpui_kit::component::theme::Theme::change(
            gpui_kit::component::theme::ThemeMode::Dark,
            None,
            cx,
        );
        // Omarchy palette onto the Kit theme tokens: Kit components
        // render in Omarchy colors (sizes/padding stay Kit defaults).
        {
            let c = &mut gpui_kit::component::theme::Theme::global_mut(cx).colors;
            let bg: gpui::Hsla = gpui::rgba(theme.panel_bg.to_u32_rgba()).into();
            let fg: gpui::Hsla = gpui::rgba(theme.text.to_u32_rgba()).into();
            let dim: gpui::Hsla = gpui::rgba(theme.text_dim.to_u32_rgba()).into();
            let accent: gpui::Hsla = gpui::rgba(theme.accent.to_u32_rgba()).into();
            let fill: gpui::Hsla = gpui::rgba(theme.key_fill.to_u32_rgba()).into();
            let fill_pressed: gpui::Hsla = gpui::rgba(theme.key_fill_pressed.to_u32_rgba()).into();
            let toggled: gpui::Hsla = gpui::rgba(theme.key_toggled.to_u32_rgba()).into();
            let border_c: gpui::Hsla = gpui::rgba(theme.key_border.to_u32_rgba()).into();
            let danger: gpui::Hsla = gpui::rgba(0xe06c75ff).into();
            c.background = bg;
            c.foreground = fg;
            c.accent = accent;
            c.accent_foreground = bg;
            c.primary = accent;
            c.primary_foreground = bg;
            c.muted = dim;
            c.muted_foreground = dim;
            c.border = border_c;
            c.ring = accent;
            c.danger = danger;
            c.button = fill;
            c.button_foreground = fg;
            c.button_hover = fill_pressed;
            c.button_active = toggled;
            c.button_secondary = fill;
            c.button_secondary_foreground = fg;
            c.button_secondary_hover = fill_pressed;
            c.button_secondary_active = toggled;
            c.button_primary = accent;
            c.button_primary_foreground = bg;
            c.button_primary_hover = accent;
            c.button_primary_active = accent;
            c.button_danger = danger;
            c.button_danger_foreground = fg;
            c.button_danger_hover = danger;
            c.button_danger_active = danger;
            c.button_info = accent;
            c.button_info_foreground = bg;
            c.button_success = accent;
            c.button_success_foreground = bg;
            c.button_warning = danger;
            c.button_warning_foreground = fg;
        }
        sync_popover_colors(cx, &theme);
        let touches: Rc<RefCell<VecDeque<gpui_linux::raw_touch::RawTouch>>> =
            Rc::new(RefCell::new(VecDeque::new()));
        let (touch_tx, touch_rx) = async_channel::unbounded::<()>();

        let touches_for_hook = touches.clone();
        gpui_linux::raw_touch::set_raw_touch_hook(move |touch| {
            touches_for_hook.borrow_mut().push_back(touch);
            let _ = touch_tx.try_send(());
        });

        let expected_uuid = uuid::Uuid::new_v5(
            &uuid::Uuid::NAMESPACE_DNS,
            config.output.as_bytes(),
        );

        let displays = cx.displays();
        let mut selected: Option<Rc<dyn PlatformDisplay>> = None;

        for display in &displays {
            if let Ok(uuid) = display.uuid() {
                if uuid == expected_uuid {
                    selected = Some(display.clone());
                    break;
                }
            }
        }

        let selected = selected.or_else(|| {
            log::warn!(
                "output {} was not found; falling back to the lowest display",
                config.output
            );

            displays
                .iter()
                .max_by(|a, b| {
                    let ay = f32::from(a.bounds().origin.y);
                    let by = f32::from(b.bounds().origin.y);
                    ay.partial_cmp(&by).unwrap_or(std::cmp::Ordering::Equal)
                })
                .cloned()
        });

        let selected = selected.expect("no displays available");
        let display_id = selected.id();
        let display_width = f32::from(selected.bounds().size.width);
        let width = if display_width > 0.0 {
            display_width
        } else {
            800.0
        };
        let full = config.height <= 0.0;
        let display_height = f32::from(selected.bounds().size.height);
        let height = if full {
            if display_height > 0.0 { display_height } else { 600.0 }
        } else {
            config.height
        };
        // Full screen: all four edges (the patched gpui asks for size 0 on
        // doubly-anchored axes, so the compositor sizes it to the output) and
        // exclusive zone -1, so other surfaces' zones don't shrink it.
        let (anchor, exclusive_zone) = if full {
            (Anchor::LEFT | Anchor::RIGHT | Anchor::TOP | Anchor::BOTTOM, px(-1.))
        } else {
            (Anchor::LEFT | Anchor::RIGHT | Anchor::BOTTOM, px(height))
        };

        cx.open_window(
            WindowOptions {
                titlebar: None,
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: point(px(0.), px(0.)),
                    size: Size::new(px(width), px(height)),
                })),
                app_id: Some("omarchy-duodeck".to_string()),
                window_background: WindowBackgroundAppearance::Opaque,
                kind: WindowKind::LayerShell(LayerShellOptions {
                    namespace: "duodeck".to_string(),
                    layer: Layer::Overlay,
                    anchor,
                    exclusive_zone: Some(exclusive_zone),
                    keyboard_interactivity: KeyboardInteractivity::None,
                    ..Default::default()
                }),
                display_id: Some(display_id),
                ..Default::default()
            },
            move |_, cx| {
                cx.new(move |cx| {
                    keyboard::Keyboard::new(config, theme, touches, touch_rx, cx)
                })
            },
        )
        .detach_and_log_err(cx);
    });
}
