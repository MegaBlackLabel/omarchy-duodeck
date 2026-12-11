
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::Deserialize;
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "kebab-case")]
pub struct Config {
    pub output: String,
    pub height: f32,
    pub candidate_bar_height: f32,
    pub font_family: String,
    /// Font for the candidate bar; must cover CJK, because gpui renders
    /// fallback-font glyphs at a fixed size (JetBrains Mono has no kana).
    pub candidate_font_family: String,
    pub font_size: f32,
    pub small_font_size: f32,
    pub font_weight: u16,
    pub gap: f32,
    pub corner_radius: f32,
    pub repeat_delay_ms: u64,
    pub repeat_interval_ms: u64,
    pub repeat_max: u32,
    pub kimpanel: bool,
    pub pad_sensitivity: f32,
    pub pad_acceleration: f32,
    pub scroll_speed: f32,
    pub natural_scroll: bool,
    pub tap_ms: u64,
    pub tap_slop: f32,
    pub tap_drag: bool,
    pub tap_drag_ms: u64,
    pub tap_drag_hold_ms: u64,
    pub long_press_drag_ms: u64,
    pub pad_menu_hold_ms: u64,
    pub swipe_step: f32,
    pub keep_cursor_visible: bool,
    pub full_font_scale: f32,
    pub main_output: String,
    pub terminal: String,
    /// Prefix used to launch `Terminal=true` desktop entries.
    pub terminal_command: String,
    pub menu_command: String,
    /// Gear button on the deck: Omarchy's Setup menu (aliases: settings).
    pub settings_command: String,
    /// Prefix that reaches the running Omarchy shell (Quickshell) over IPC;
    /// `{shell}` in the commands below expands to it. `omarchy-shell` itself
    /// needs `socat`, which Omarchy on the Duo doesn't ship, so call `qs ipc`.
    pub omarchy_shell: String,
    pub bot_command: String,
    pub mic_command: String,
    /// Shown when the battery icon is tapped. Defaults to Omarchy's power panel; `omarchy-notification-battery` is a fallback if the panel is unavailable.
    pub battery_command: String,
    /// Opens a status panel; `{panel}` is e.g. `omarchy.network`.
    pub panel_command: String,
    pub status_interval_s: u64,
    pub ghost_ms: u64,
    pub ghost_distance: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            output: "DP-1".to_string(),
            height: 0.0,
            candidate_bar_height: 40.0,
            font_family: "JetBrainsMono Nerd Font".to_string(),
            candidate_font_family: "Maple Mono NF CN".to_string(),
            font_size: 20.0,
            small_font_size: 14.0,
            font_weight: 600,
            gap: 5.0,
            corner_radius: 6.0,
            repeat_delay_ms: 400,
            repeat_interval_ms: 66,
            repeat_max: 40,
            kimpanel: true,
            pad_sensitivity: 1.0,
            pad_acceleration: 1.0,
            scroll_speed: 1.0,
            natural_scroll: true,
            tap_ms: 200,
            tap_slop: 8.0,
            tap_drag: true,
            tap_drag_ms: 200,
            tap_drag_hold_ms: 180,
            long_press_drag_ms: 800,
            pad_menu_hold_ms: 350,
            swipe_step: 30.0,
            keep_cursor_visible: true,
            full_font_scale: 1.4,
            main_output: "DSI-1".to_string(),
            terminal: "omarchy-launch-terminal 2>/dev/null || alacritty".to_string(),
            terminal_command: "alacritty -e".to_string(),
            menu_command: "{shell} shell toggle omarchy.menu '{\"menu\":\"root\"}'".to_string(),
            settings_command: "{shell} shell toggle omarchy.menu '{\"menu\":\"setup\"}'"
                .to_string(),
            omarchy_shell: "qs ipc -n -p \"${OMARCHY_PATH:-/usr/share/omarchy}/shell\" call --"
                .to_string(),
            bot_command: "omarchy-agent --pick".to_string(),
            mic_command: "omarchy-dictation toggle".to_string(),
            battery_command: "{shell} shell toggle omarchy.power '{}'".to_string(),
            panel_command: "{shell} shell toggle {panel} '{}'".to_string(),
            status_interval_s: 5,
            ghost_ms: 30,
            ghost_distance: 30.0,
        }
    }
}

pub fn config_path() -> PathBuf {
    if let Some(xdg_config_home) = env::var_os("XDG_CONFIG_HOME") {
        if !xdg_config_home.as_os_str().is_empty() {
            let mut path = PathBuf::from(xdg_config_home);
            path.push("omarchy-duodeck");
            path.push("config.toml");
            return path;
        }
    }

    let mut path = env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    path.push(".config");
    path.push("omarchy-duodeck");
    path.push("config.toml");
    path
}

pub fn parse(text: &str) -> Result<Config, String> {
    toml::from_str(text).map_err(|error| error.to_string())
}

pub fn load() -> Config {
    let path = config_path();

    match fs::read_to_string(&path) {
        Ok(text) => match parse(&text) {
            Ok(config) => config,
            Err(error) => {
                eprintln!(
                    "duodeck: failed to parse config {}: {}",
                    path.display(),
                    error
                );
                Config::default()
            }
        },
        Err(_) => Config::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_has_expected_values() {
        let config = Config::default();

        assert_eq!(config.output, "DP-1");
        assert_eq!(config.height, 0.0);
        assert_eq!(config.candidate_bar_height, 40.0);
        assert_eq!(config.font_family, "JetBrainsMono Nerd Font");
        assert_eq!(config.font_size, 20.0);
        assert_eq!(config.small_font_size, 14.0);
        assert_eq!(config.font_weight, 600);
        assert_eq!(config.gap, 5.0);
        assert_eq!(config.corner_radius, 6.0);
        assert_eq!(config.repeat_delay_ms, 400);
        assert_eq!(config.repeat_interval_ms, 66);
        assert_eq!(config.repeat_max, 40);
        assert!(config.kimpanel);
    }

    #[test]
    fn empty_string_gives_default() {
        assert_eq!(parse("").unwrap(), Config::default());
    }

    #[test]
    fn partial_override_of_output_and_height_works() {
        let text = r#"
            output = "HDMI-A-1"
            height = 420.0
        "#;

        let config = parse(text).unwrap();
        let mut expected = Config::default();
        expected.output = "HDMI-A-1".to_string();
        expected.height = 420.0;

        assert_eq!(config, expected);
    }

    #[test]
    fn kebab_case_fields_are_accepted() {
        let text = r#"
            candidate-bar-height = 55.0
            repeat-max = 10
            kimpanel = false
            tap-drag-hold-ms = 150
        "#;

        let config = parse(text).unwrap();
        assert_eq!(config.candidate_bar_height, 55.0);
        assert_eq!(config.repeat_max, 10);
        assert!(!config.kimpanel);
        assert_eq!(config.tap_drag_hold_ms, 150);
    }

    #[test]
    fn invalid_toml_is_an_error() {
        assert!(parse("height = \"not a number\"").is_err());
        assert!(parse("not = [valid").is_err());
    }
}
