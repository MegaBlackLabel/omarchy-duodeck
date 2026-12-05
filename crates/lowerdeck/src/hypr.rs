// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::{BufRead, BufReader, Read};
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

/// Spawns a thread that reports the active workspace id of `monitor` (e.g. "DSI-1") through `on_change`.
///
/// Implementation: reads `XDG_RUNTIME_DIR` and `HYPRLAND_INSTANCE_SIGNATURE`; if either is missing,
/// logs a warning and returns. Otherwise calls `query(monitor)` once and reports, then connects to
/// `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket2.sock` and reads event lines. For
/// events that may change which workspace is active on a monitor, re-runs `query(monitor)` and calls
/// `on_change` when the id changes. On socket error, logs a warning, sleeps ~2 s, and reconnects.
pub fn spawn_workspace_watcher(monitor: String, on_change: impl Fn(Option<i64>) + Send + 'static) {
    thread::spawn(move || {
        let xdg = match std::env::var("XDG_RUNTIME_DIR") {
            Ok(v) => v,
            Err(_) => {
                log::warn!("XDG_RUNTIME_DIR not set; workspace watcher disabled");
                return;
            }
        };
        let sig = match std::env::var("HYPRLAND_INSTANCE_SIGNATURE") {
            Ok(v) => v,
            Err(_) => {
                log::warn!("HYPRLAND_INSTANCE_SIGNATURE not set; workspace watcher disabled");
                return;
            }
        };
        let sock_path = format!("{}/hypr/{}/.socket2.sock", xdg, sig);

        let mut last: Option<i64> = query(&monitor);
        on_change(last);

        loop {
            match UnixStream::connect(&sock_path) {
                Ok(stream) => {
                    let reader = BufReader::new(stream);
                    for line in reader.lines() {
                        match line {
                            Ok(l) => {
                                let interesting = l.starts_with("workspace>>")
                                    || l.starts_with("workspacev2>>")
                                    || l.starts_with("focusedmon>>")
                                    || l.starts_with("focusedmonv2>>")
                                    || l.starts_with("moveworkspace")
                                    || l.starts_with("createworkspace")
                                    || l.starts_with("destroyworkspace");
                                if interesting {
                                    let cur = query(&monitor);
                                    if cur != last {
                                        last = cur;
                                        on_change(cur);
                                    }
                                }
                            }
                            Err(e) => {
                                log::warn!("hypr socket read error: {}", e);
                                break;
                            }
                        }
                    }
                }
                Err(e) => {
                    log::warn!("failed to connect to {}: {}", sock_path, e);
                }
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
}

/// Runs `hyprctl monitors` and returns the active workspace id for the block whose monitor name
/// matches `monitor`.
pub fn query(monitor: &str) -> Option<i64> {
    let out = Command::new("hyprctl").arg("monitors").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    parse_monitors(&text, monitor)
}

/// Pure parser for the plain-text output of `hyprctl monitors`.
pub fn parse_monitors(text: &str, monitor: &str) -> Option<i64> {
    let mut in_target = false;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("Monitor ") {
            if in_target {
                // Block ended without an active workspace line.
                return None;
            }
            if let Some(idx) = rest.find(" (ID ") {
                let name = &rest[..idx];
                if name == monitor {
                    in_target = true;
                }
            }
        } else if in_target {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("active workspace: ") {
                let id_str = rest.split_whitespace().next().unwrap_or("");
                if let Ok(id) = id_str.parse::<i64>() {
                    return Some(id);
                }
            }
        }
    }
    None
}

/// Keeps `cursor:hide_on_touch` off at runtime: sets it now and again after
/// every Hyprland config reload (`configreloaded>>` on socket2). Hyprland
/// marks every touch as the last input and hides the cursor until the next
/// pointer motion, so driving the pointer from the touch screen flickers it;
/// a reload (Omarchy rewrites toggle files under ~/.local/state that the
/// config sources) silently restores the default. Nothing is written to disk.
pub fn spawn_cursor_keeper() {
    let apply = || {
        spawn_cmd(
            "hyprctl",
            &["eval", "hl.config({ cursor = { hide_on_touch = false } })"],
        )
    };
    let (Ok(xdg), Ok(sig)) = (
        std::env::var("XDG_RUNTIME_DIR"),
        std::env::var("HYPRLAND_INSTANCE_SIGNATURE"),
    ) else {
        log::warn!("Hyprland env missing; cursor keeper disabled");
        return;
    };
    apply();
    let sock_path = format!("{}/hypr/{}/.socket2.sock", xdg, sig);
    let _ = thread::Builder::new()
        .name("lowerdeck-cursor".into())
        .spawn(move || loop {
            if let Ok(stream) = UnixStream::connect(&sock_path) {
                for line in BufReader::new(stream).lines() {
                    match line {
                        Ok(l) if l.starts_with("configreloaded") => {
                            log::info!("lowerdeck: config reloaded; hide_on_touch off again");
                            apply();
                        }
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
            }
            thread::sleep(Duration::from_secs(2));
        });
}

/// Waits for a child on a short-lived thread so it doesn't stay a zombie.
fn reap(mut child: std::process::Child) {
    let _ = thread::Builder::new()
        .name("lowerdeck-reap".into())
        .spawn(move || {
            let _ = child.wait();
        });
}

/// Runs `hyprctl dispatch <arg>` without waiting. Logs a warning on spawn error.
pub fn dispatch(arg: &str) {
    match Command::new("hyprctl").arg("dispatch").arg(arg).spawn() {
        Ok(child) => reap(child),
        Err(e) => log::warn!("failed to spawn hyprctl dispatch: {}", e),
    }
}

/// Shows workspace `id` on `monitor`: focuses the monitor first (as Omarchy's
/// `o.workspaces.focus` does), otherwise Hyprland creates the workspace on
/// whichever monitor has focus — usually the deck's own after a touch.
pub fn focus_workspace(monitor: &str, id: u32) {
    let batch = format!(
        "dispatch hl.dsp.focus({{ monitor = \"{monitor}\" }}) ; dispatch hl.dsp.focus({{ workspace = \"{id}\" }})"
    );
    spawn_cmd("hyprctl", &["--batch", &batch]);
}

/// Runs a shell command line (`sh -c`) without waiting, optionally focusing
/// `focus_monitor` first so windows and panels open there rather than on the
/// deck's own screen. stdout is discarded; stderr and a non-zero exit status
/// are logged under `tag`.
pub fn run_sh(tag: &str, script: &str, focus_monitor: Option<&str>) {
    let mut cmd = Command::new("sh");
    match focus_monitor {
        Some(m) => {
            cmd.arg("-c")
                .arg(
                    "hyprctl dispatch \"hl.dsp.focus({ monitor = \\\"$0\\\" })\" >/dev/null 2>&1; exec sh -c \"$1\"",
                )
                .arg(m)
                .arg(script);
        }
        None => {
            cmd.arg("-c").arg(script);
        }
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    match cmd.spawn() {
        Ok(mut child) => {
            log::info!("lowerdeck: {tag}: {script}");
            let tag = tag.to_string();
            let _ = thread::Builder::new()
                .name("lowerdeck-run".into())
                .spawn(move || {
                    let mut err = String::new();
                    if let Some(mut e) = child.stderr.take() {
                        let _ = e.read_to_string(&mut err);
                    }
                    let status = child.wait();
                    let err = err.trim();
                    match status {
                        Ok(st) if st.success() => {}
                        Ok(st) => log::warn!("lowerdeck: {tag}: exit {st}: {err}"),
                        Err(e) => log::warn!("lowerdeck: {tag}: wait failed: {e}"),
                    }
                });
        }
        Err(e) => log::warn!("lowerdeck: {tag}: spawn failed: {e}"),
    }
}

/// Runs `<cmd> <args...>` without waiting. Logs a warning on spawn error.
pub fn spawn_cmd(cmd: &str, args: &[&str]) {
    match Command::new(cmd).args(args).spawn() {
        Ok(child) => reap(child),
        Err(e) => log::warn!("failed to spawn {}: {}", cmd, e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Monitor DSI-1 (ID 0):\n\t1080x1920@60.00000 at 0x0\n\tactive workspace: 3 (3)\n\tspecial workspace: 0 ()\nMonitor DP-1 (ID 1):\n\t1280x960@60.00000 at 0x675\n\tactive workspace: 11 (11)\n";

    #[test]
    fn parses_workspaces() {
        assert_eq!(parse_monitors(SAMPLE, "DSI-1"), Some(3));
        assert_eq!(parse_monitors(SAMPLE, "DP-1"), Some(11));
        assert_eq!(parse_monitors(SAMPLE, "HDMI-A-1"), None);
    }
}
