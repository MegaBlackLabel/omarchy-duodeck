// SPDX-License-Identifier: GPL-3.0-or-later

//! Polls battery, Wi-Fi, Bluetooth and volume for the pad view's status
//! icons. Parsing and glyph choice live in `duodeck_core::status`; this only
//! reads sysfs and runs the CLI tools Omarchy already ships (nmcli,
//! bluetoothctl, wpctl), each under `timeout` so a stuck daemon can't wedge it.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use duodeck_core::bar;
use duodeck_core::status::{
    is_full_poll, parse_battery, parse_bluetooth, parse_volume, parse_wifi, Status,
    WorkspaceLayout,
};

fn run(args: &[&str]) -> Option<String> {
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

fn read_battery() -> Option<duodeck_core::status::Battery> {
    for entry in fs::read_dir("/sys/class/power_supply").ok()?.flatten() {
        let dir = entry.path();
        let kind = fs::read_to_string(dir.join("type")).unwrap_or_default();
        if kind.trim() != "Battery" {
            continue;
        }
        let cap = fs::read_to_string(dir.join("capacity")).ok()?;
        let status = fs::read_to_string(dir.join("status")).unwrap_or_default();
        return parse_battery(&cap, &status);
    }
    None
}

fn shell_json_path() -> Option<PathBuf> {
    let mut base = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => PathBuf::from(std::env::var_os("HOME")?).join(".config"),
    };
    base.push("omarchy");
    base.push("shell.json");
    Some(base)
}

/// Distinct keyboard layouts Hyprland reports; the bar hides its
/// keyboard-layout widget unless there are two or more.
fn keyboard_layouts() -> HashSet<String> {
    let mut layouts = HashSet::new();
    if let Some(json) = run(&["hyprctl", "devices", "-j"]) {
        let mut rest = json.as_str();
        while let Some(start) = rest.find("\"layout\":") {
            rest = &rest[start + 9..];
            let Some(open) = rest.find('"') else { break };
            let after = &rest[open + 1..];
            let Some(close) = after.find('"') else { break };
            let value = &after[..close];
            if !value.is_empty() {
                layouts.insert(value.to_string());
            }
            rest = after;
        }
    }
    layouts
}

fn mv7_connected() -> bool {
    run(&["wpctl", "status"])
        .map(|text| text.to_ascii_lowercase().contains("mv7"))
        .unwrap_or(false)
}

/// The bar's right-section widgets as the deck should mirror them: the tray
/// drawer and the camera are skipped, keyboard-layout/mv7plus only when the
/// bar would show them, and the rightmost six win.
fn read_bar_icons() -> Vec<String> {
    let Some(path) = shell_json_path() else {
        return Vec::new();
    };
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(all) = bar::parse_right(&text) else {
        return Vec::new();
    };
    // Only probe what the bar actually carries: both checks spawn a process.
    let layouts = all
        .iter()
        .any(|id| id == "omarchy.keyboard-layout")
        .then(keyboard_layouts);
    let mv7 = all
        .iter()
        .any(|id| id == "omarchy.mv7plus")
        .then(mv7_connected);
    let hidden = move |id: &str| match id {
        "omarchy.keyboard-layout" => layouts.as_ref().is_some_and(|l| l.len() <= 1),
        "omarchy.mv7plus" => mv7 == Some(false),
        _ => false,
    };
    bar::visible_ids(&all, &hidden, bar::MAX_ICONS)
}

/// One snapshot of everything the icons show.
pub fn gather() -> Status {
    let wifi = match (run(&["nmcli", "radio", "wifi"]), run(&["nmcli", "-t", "-f", "TYPE,STATE,CONNECTION", "dev"])) {
        (Some(radio), Some(dev)) => Some(parse_wifi(&radio, &dev)),
        _ => None,
    };
    let bluetooth = run(&["bluetoothctl", "show"]).and_then(|show| {
        let devices = run(&["bluetoothctl", "devices", "Connected"]).unwrap_or_default();
        parse_bluetooth(&show, &devices)
    });
    let volume = run(&["wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@"])
        .and_then(|t| parse_volume(&t));
    let layout = run(&["omarchy-hyprland-workspace-layout-current"])
        .and_then(|text| WorkspaceLayout::parse(&text));
    let ime = run(&["fcitx5-remote"])
        .map(|state| duodeck_core::status::ImeMode::parse_fcitx5_state(&state))
        .unwrap_or_default();
    Status {
        bar: read_bar_icons(),
        battery: read_battery(),
        wifi,
        bluetooth,
        volume,
        layout,
        ime,
    }
}

/// Calls `on_status` right away and then whenever a poll differs from the last one.
pub fn spawn_status_watcher(interval: Duration, on_status: impl Fn(Status) + Send + 'static) {
    let _ = thread::Builder::new()
        .name("duodeck-status".into())
        .spawn(move || {
            let mut last: Option<Status> = None;
            let mut cycle: u64 = 0;
            loop {
                // Full polls spawn ~8 CLI processes; run them every Nth
                // cycle and refresh only the sysfs/file-backed fields on
                // the cheap cycles in between.
                let now = if is_full_poll(cycle) || last.is_none() {
                    gather()
                } else {
                    let mut st = last.clone().unwrap_or_default();
                    st.battery = read_battery();
                    st.bar = read_bar_icons();
                    st
                };
                cycle += 1;
                if last.as_ref() != Some(&now) {
                    log::debug!("duodeck: status {:?}", now);
                    on_status(now.clone());
                    last = Some(now);
                }
                thread::sleep(interval);
            }
        });
}
