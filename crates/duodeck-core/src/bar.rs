// SPDX-License-Identifier: GPL-3.0-or-later

//! Mirror of the Omarchy bar's right-hand status widgets.
//!
//! The pad view used to draw a hard-coded set (display, Bluetooth, Wi-Fi,
//! volume, battery). The owner wants the deck to show whatever the top bar's
//! right section really holds, minus the tray drawer, the camera (its bar
//! widget only exists while a camera is being tuned) and tailscale (no
//! glyph or panel; rendered as a dead fallback gear), capped at six icons.
//! Parsing lives here; the app decides visibility of mv7plus/keyboard-layout
//! by probing the machine (see `status_watch`).

use serde::Deserialize;

pub const MAX_ICONS: usize = 6;

/// Icon the deck draws for a bar widget. The app maps each kind to a
/// Lucide icon from the GPUI Kit assets; unknown widgets fall back to
/// `Settings`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarIcon {
    Bot,
    Bluetooth,
    BluetoothOff,
    Mic,
    VolumeX,
    Volume1,
    Volume2,
    Wifi,
    WifiOff,
    Monitor,
    Camera,
    Keyboard,
    Settings,
    BatteryLow,
    BatteryMedium,
    BatteryFull,
    BatteryCharging,
    BatteryWarning,
}

impl BarIcon {
    /// Battery bucket for a live reading.
    pub fn battery(percent: u8, charging: bool) -> Self {
        if charging {
            BarIcon::BatteryCharging
        } else if percent <= 15 {
            BarIcon::BatteryWarning
        } else if percent < 40 {
            BarIcon::BatteryLow
        } else if percent < 85 {
            BarIcon::BatteryMedium
        } else {
            BarIcon::BatteryFull
        }
    }
}

#[derive(Deserialize)]
struct Shell {
    bar: Option<Bar>,
}

#[derive(Deserialize)]
struct Bar {
    layout: Option<Layout>,
}

#[derive(Deserialize)]
struct Layout {
    right: Option<Vec<Entry>>,
}

#[derive(Deserialize)]
struct Entry {
    id: String,
}

/// Widget ids of `bar.layout.right`, in bar order.
pub fn parse_right(json: &str) -> Result<Vec<String>, String> {
    let shell: Shell = serde_json::from_str(json).map_err(|error| error.to_string())?;
    Ok(shell
        .bar
        .and_then(|bar| bar.layout)
        .and_then(|layout| layout.right)
        .map(|entries| entries.into_iter().map(|entry| entry.id).collect())
        .unwrap_or_default())
}

/// Whether the deck never mirrors the widget: the tray drawer is a chevron,
/// the camera widget only appears while a camera is active, and tailscale
/// has neither a glyph nor a panel here (it rendered as the fallback gear
/// and did nothing on tap).
pub fn is_never_mirrored(id: &str) -> bool {
    matches!(id, "omarchy.tray" | "omarchy.camera" | "omarchy.tailscale")
}

/// Applies the per-widget visibility probe, then keeps the rightmost `max`
/// so the battery/power icon survives a crowded bar.
pub fn visible_ids(all: &[String], hidden: &dyn Fn(&str) -> bool, max: usize) -> Vec<String> {
    let mut ids: Vec<String> = all
        .iter()
        .filter(|id| !is_never_mirrored(id) && !hidden(id))
        .cloned()
        .collect();
    if ids.len() > max {
        ids.drain(0..ids.len() - max);
    }
    ids
}

pub fn icon_kind(id: &str) -> BarIcon {
    match id {
        "omarchy.agents" => BarIcon::Bot,
        "omarchy.bluetooth" => BarIcon::Bluetooth,
        "omarchy.mv7plus" | "omarchy.microphone" => BarIcon::Mic,
        "omarchy.audio" => BarIcon::Volume2,
        "omarchy.network" => BarIcon::Wifi,
        "omarchy.monitor" => BarIcon::Monitor,
        "omarchy.power" => BarIcon::BatteryMedium,
        "omarchy.camera" => BarIcon::Camera,
        "omarchy.keyboard-layout" => BarIcon::Keyboard,
        _ => BarIcon::Settings,
    }
}

/// The Omarchy shell panel the widget opens, when it has one.
pub fn panel(id: &str) -> Option<&'static str> {
    match id {
        "omarchy.agents" => Some("omarchy.agents"),
        "omarchy.bluetooth" => Some("omarchy.bluetooth"),
        "omarchy.mv7plus" => Some("omarchy.mv7plus"),
        "omarchy.microphone" => Some("omarchy.microphone"),
        "omarchy.audio" => Some("omarchy.audio"),
        "omarchy.network" => Some("omarchy.network"),
        "omarchy.monitor" => Some("omarchy.monitor"),
        "omarchy.power" => Some("omarchy.power"),
        "omarchy.camera" => Some("omarchy.camera"),
        _ => None,
    }
}

/// The small line under the glyph: battery percent for power, nothing else.
pub fn sub_label(id: &str, battery: Option<(u8, bool)>) -> Option<String> {
    match (id, battery) {
        ("omarchy.power", Some((percent, _))) => Some(format!("{percent}%")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHELL_JSON: &str = r#"{
      "bar": {
        "layout": {
          "left": [{"id": "omarchy.menu"}, {"id": "omarchy.workspaces"}],
          "right": [
            {"id": "omarchy.tray"},
            {"id": "omarchy.camera"},
            {"id": "omarchy.keyboard-layout"},
            {"id": "omarchy.agents"},
            {"id": "omarchy.bluetooth"},
            {"id": "omarchy.mv7plus"},
            {"id": "omarchy.audio"},
            {"id": "omarchy.network"},
            {"id": "omarchy.monitor"},
            {"id": "omarchy.power"}
          ],
          "tray": []
        }
      }
    }"#;

    #[test]
    fn reads_the_right_section_in_order() {
        let ids = parse_right(SHELL_JSON).unwrap();
        assert_eq!(ids.first().unwrap(), "omarchy.tray");
        assert_eq!(ids.last().unwrap(), "omarchy.power");
        assert_eq!(ids.len(), 10);
        assert!(!ids.iter().any(|id| id == "omarchy.menu"));
    }

    #[test]
    fn a_shell_json_without_a_right_section_is_empty() {
        assert_eq!(
            parse_right(r#"{"bar":{"layout":{}}}"#).unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(parse_right(r#"{}"#).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn malformed_json_is_an_error() {
        assert!(parse_right("{not json").is_err());
    }

    #[test]
    fn selection_drops_the_drawer_and_the_camera() {
        let all = parse_right(SHELL_JSON).unwrap();
        let ids = visible_ids(&all, &|_| false, MAX_ICONS);
        assert_eq!(
            ids,
            vec![
                "omarchy.bluetooth",
                "omarchy.mv7plus",
                "omarchy.audio",
                "omarchy.network",
                "omarchy.monitor",
                "omarchy.power",
            ]
        );
    }

    #[test]
    fn selection_applies_the_probe_and_keeps_the_rightmost() {
        let all = parse_right(SHELL_JSON).unwrap();
        let hidden = |id: &str| id == "omarchy.keyboard-layout" || id == "omarchy.mv7plus";
        let ids = visible_ids(&all, &hidden, MAX_ICONS);
        assert_eq!(
            ids,
            vec![
                "omarchy.agents",
                "omarchy.bluetooth",
                "omarchy.audio",
                "omarchy.network",
                "omarchy.monitor",
                "omarchy.power",
            ]
        );
    }

    #[test]
    fn selection_keeps_the_rightmost_six() {
        let all = parse_right(SHELL_JSON).unwrap();
        let ids = visible_ids(&all, &|_| false, 2);
        assert_eq!(ids, vec!["omarchy.monitor", "omarchy.power"]);
    }

    #[test]
    fn every_known_widget_has_an_icon_kind_and_an_unknown_one_falls_back() {
        assert_eq!(icon_kind("omarchy.agents"), BarIcon::Bot);
        assert_eq!(icon_kind("omarchy.bluetooth"), BarIcon::Bluetooth);
        assert_eq!(icon_kind("omarchy.mv7plus"), BarIcon::Mic);
        assert_eq!(icon_kind("omarchy.microphone"), BarIcon::Mic);
        assert_eq!(icon_kind("omarchy.audio"), BarIcon::Volume2);
        assert_eq!(icon_kind("omarchy.network"), BarIcon::Wifi);
        assert_eq!(icon_kind("omarchy.monitor"), BarIcon::Monitor);
        assert_eq!(icon_kind("omarchy.camera"), BarIcon::Camera);
        assert_eq!(icon_kind("omarchy.keyboard-layout"), BarIcon::Keyboard);
        // Power is stateful: Status::icon picks the battery bucket from
        // the live reading; the static table only needs a sane member.
        assert_eq!(icon_kind("omarchy.power"), BarIcon::BatteryMedium);
        assert_eq!(icon_kind("omarchy.weather"), BarIcon::Settings);
    }

    #[test]
    fn panel_widgets_return_their_panel_id() {
        assert_eq!(panel("omarchy.bluetooth"), Some("omarchy.bluetooth"));
        assert_eq!(panel("omarchy.power"), Some("omarchy.power"));
        assert_eq!(panel("omarchy.keyboard-layout"), None);
        assert_eq!(panel("omarchy.menu"), None);
    }

    #[test]
    fn power_shows_the_battery_percent_and_nothing_else_does() {
        assert!(sub_label("omarchy.power", Some((87, false))).is_some());
        assert_eq!(sub_label("omarchy.audio", Some((87, false))), None);
        assert_eq!(sub_label("omarchy.power", None), None);
    }

    #[test]
    fn selection_drops_tailscale() {
        // Tailscale has neither a glyph nor a panel here: it rendered as a
        // fallback gear (same glyph as the Settings round button) and did
        // nothing on tap. The owner asked for it to be removed.
        let all = vec![
            "omarchy.tailscale".to_string(),
            "omarchy.agents".to_string(),
            "omarchy.power".to_string(),
        ];
        let ids = visible_ids(&all, &|_| false, MAX_ICONS);
        assert_eq!(ids, vec!["omarchy.agents", "omarchy.power"]);
    }
}
