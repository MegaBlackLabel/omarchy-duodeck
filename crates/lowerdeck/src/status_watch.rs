// SPDX-License-Identifier: GPL-3.0-or-later

//! Polls battery, Wi-Fi, Bluetooth and volume for the pad view's status
//! icons. Parsing and glyph choice live in `lowerdeck_core::status`; this only
//! reads sysfs and runs the CLI tools Omarchy already ships (nmcli,
//! bluetoothctl, wpctl), each under `timeout` so a stuck daemon can't wedge it.

use std::fs;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use lowerdeck_core::status::{
    parse_battery, parse_bluetooth, parse_volume, parse_wifi, Status, WorkspaceLayout,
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

fn read_battery() -> Option<lowerdeck_core::status::Battery> {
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
        .map(|state| lowerdeck_core::status::ImeMode::parse_fcitx5_state(&state))
        .unwrap_or_default();
    Status {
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
        .name("lowerdeck-status".into())
        .spawn(move || {
            let mut last: Option<Status> = None;
            loop {
                let now = gather();
                if last.as_ref() != Some(&now) {
                    log::debug!("lowerdeck: status {:?}", now);
                    on_status(now.clone());
                    last = Some(now);
                }
                thread::sleep(interval);
            }
        });
}
