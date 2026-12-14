// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::{BufRead, BufReader, Read};
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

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

/// Keeps `cursor:hide_on_touch` off and `cursor:no_warps` on at runtime:
/// sets them now and again after every Hyprland config reload
/// (`configreloaded>>` on socket2). Hyprland marks every touch as the last
/// input and hides the cursor until the next pointer motion, so driving the
/// pointer from the touch screen flickers it. Focusing DSI-1 after a deck
/// touch would also warp the pointer to the monitor centre unless no_warps
/// is on. A reload (Omarchy rewrites toggle files under ~/.local/state that
/// the config sources) silently restores the defaults. Nothing is written
/// to disk here; the user config also sets no_warps.
pub fn spawn_cursor_keeper() {
    let apply = || {
        spawn_cmd(
            "hyprctl",
            &["eval", "hl.config({ cursor = { hide_on_touch = false, no_warps = true } })"],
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
        .name("duodeck-cursor".into())
        .spawn(move || loop {
            if let Ok(stream) = UnixStream::connect(&sock_path) {
                for line in BufReader::new(stream).lines() {
                    match line {
                        Ok(l) if l.starts_with("configreloaded") => {
                            log::info!("duodeck: config reloaded; hide_on_touch off, no_warps on again");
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
        .name("duodeck-reap".into())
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
fn focused_monitor_name() -> Option<String> {
    let out = Command::new("hyprctl")
        .args(["monitors", "-j"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    duodeck_core::hypr::focused_monitor(&String::from_utf8_lossy(&out.stdout))
}

/// What `run_sh` must do about monitor focus before launching.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FocusAction {
    /// Target monitor already focused (e.g. duo-pin-dsi1 refocused
    /// after the deck touch): launch immediately, no dispatch/poll.
    LaunchNow,
    /// Focus elsewhere (or unknown): dispatch focus, then confirm.
    FocusFirst,
}

fn focus_action(current: Option<&str>, target: &str) -> FocusAction {
    if current == Some(target) {
        FocusAction::LaunchNow
    } else {
        FocusAction::FocusFirst
    }
}

/// Focuses `focus_monitor` (unless already focused) and waits until
/// Hyprland reports it, then runs the shell line. The old fixed
/// 150 ms sleep could lose the race against the deck's own touch
/// moving focus to DP-1, which opened menus there.
pub fn run_sh(tag: &str, script: &str, focus_monitor: Option<&str>) {
    log::info!("duodeck: {tag}: {script}");
    let tag = tag.to_string();
    let script = script.to_string();
    let monitor = focus_monitor.map(str::to_string);

    let _ = thread::Builder::new()
        .name("duodeck-run".into())
        .spawn(move || {
            if let Some(m) = monitor.as_deref() {
                if focus_action(focused_monitor_name().as_deref(), m) == FocusAction::FocusFirst
                {
                    // Fire-and-forget dispatch (don't wait for hyprctl
                    // to exit); the poll below confirms the focus.
                    spawn_cmd(
                        "hyprctl",
                        &["dispatch", &format!("hl.dsp.focus({{ monitor = \"{m}\" }})")],
                    );
                    let deadline = Instant::now() + Duration::from_millis(300);
                    loop {
                        if focused_monitor_name().as_deref() == Some(m) {
                            break;
                        }
                        if Instant::now() >= deadline {
                            log::warn!(
                                "duodeck: {tag}: {m} did not take focus within 300ms; running anyway"
                            );
                            break;
                        }
                        thread::sleep(Duration::from_millis(10));
                    }
                }
            }

            let mut cmd = Command::new("sh");
            cmd.arg("-c")
                .arg(&script)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped());
            let mut child = match cmd.spawn() {
                Ok(child) => child,
                Err(e) => {
                    log::warn!("duodeck: {tag}: spawn failed: {e}");
                    return;
                }
            };
            let mut err = String::new();
            if let Some(mut e) = child.stderr.take() {
                let _ = e.read_to_string(&mut err);
            }
            let err = err.trim();
            match child.wait() {
                Ok(st) if st.success() => {}
                Ok(st) => log::warn!("duodeck: {tag}: exit {st}: {err}"),
                Err(e) => log::warn!("duodeck: {tag}: wait failed: {e}"),
            }
        });
}

/// Namespaces of overlay surfaces that, if mapped after duodeck on the
/// same output, would steal touch input. The Omarchy panel's dismiss twin
/// is the one that shows up on the deck's screen.
const COVERING_NAMESPACES: &[&str] = &[
    "omarchy-keyboard-panel-dismiss",
    "omarchy-keyboard-panel",
];

/// Overlay namespaces on `monitor`, in the order `hyprctl layers` lists them
/// (first = bottom, last = top).
pub fn parse_overlay_namespaces(text: &str, monitor: &str) -> Vec<String> {
    let mut mon = String::new();
    let mut in_overlay = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("Monitor ") {
            mon = rest.split_whitespace().next().unwrap_or("").trim_end_matches(':').to_string();
            in_overlay = false;
            continue;
        }
        let trimmed = line.trim();
        if trimmed.starts_with("Layer level") {
            in_overlay = trimmed.contains("(overlay)");
            continue;
        }
        if in_overlay && mon == monitor {
            if let Some(idx) = trimmed.find("namespace:") {
                let ns = trimmed[idx + "namespace:".len()..]
                    .split(',')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if !ns.is_empty() {
                    out.push(ns);
                }
            }
        }
    }
    out
}

/// True when a covering overlay (dismiss or the panel itself) is stacked
/// above `duodeck` on `monitor`.
pub fn covering_layer_above_duodeck(text: &str, monitor: &str) -> bool {
    let names = parse_overlay_namespaces(text, monitor);
    let Some(ld) = names.iter().position(|n| n == "duodeck") else {
        return false;
    };
    names.iter().skip(ld + 1).any(|n| COVERING_NAMESPACES.contains(&n.as_str()))
}

/// Overlay namespaces that are always-present chrome, never a
/// dismissable panel.
const PERSISTENT_OVERLAY_NAMESPACES: &[&str] = &[
    "omarchy-background",
    "omarchy-bar",
    "omarchy-dock",
    "omarchy-notifications",
    "duodeck",
];

/// True when any dismissable overlay (menu, keybindings, bar popup,
/// calendar, ...) is mapped on a monitor. Notifications are excluded:
/// QS maps that surface even when empty, and the Close button handles
/// cards separately via synchronous IPC.
pub fn overlay_has_panel(names: &[String]) -> bool {
    names
        .iter()
        .any(|n| !PERSISTENT_OVERLAY_NAMESPACES.contains(&n.as_str()))
}

pub fn panel_open(monitor: &str) -> bool {
    let text = Command::new("hyprctl")
        .arg("layers")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    overlay_has_panel(&parse_overlay_namespaces(&text, monitor))
}

/// Synchronously dismiss the newest notification card, if any. Returns
/// true when a card was dismissed. Detection cannot use layer presence:
/// QS maps the notifications surface on every monitor even when empty,
/// so the shell's own "ok"/"none" reply is the only signal.
pub fn try_dismiss_notification() -> bool {
    let out = Command::new("omarchy-shell")
        .args(["notifications", "dismissOne"])
        .output();
    match out {
        Ok(o) => duodeck_core::deck::dismiss_succeeded(&String::from_utf8_lossy(&o.stdout)),
        Err(e) => {
            log::warn!("duodeck: dismissOne failed to spawn: {e}");
            false
        }
    }
}

/// Watches socket2 `openlayer` / `closelayer` and signals `on_need` when a
/// covering overlay is above duodeck on `output`. Nothing is written to disk.
pub fn spawn_layer_restack_watcher(output: String, on_need: impl Fn() + Send + 'static) {
    let (Ok(xdg), Ok(sig)) = (
        std::env::var("XDG_RUNTIME_DIR"),
        std::env::var("HYPRLAND_INSTANCE_SIGNATURE"),
    ) else {
        log::warn!("Hyprland env missing; layer restack watcher disabled");
        return;
    };
    let sock_path = format!("{}/hypr/{}/.socket2.sock", xdg, sig);
    let _ = thread::Builder::new()
        .name("duodeck-restack".into())
        .spawn(move || {
            let mut last_restack = std::time::Instant::now()
                .checked_sub(Duration::from_secs(10))
                .unwrap_or_else(std::time::Instant::now);
            loop {
            if let Ok(stream) = UnixStream::connect(&sock_path) {
                for line in BufReader::new(stream).lines() {
                    match line {
                        Ok(l) if l.starts_with("openlayer>>") || l.starts_with("closelayer>>") => {
                            let ns = l.split(">>").nth(1).unwrap_or("");
                            let interesting = ns == "omarchy-keyboard-panel-dismiss"
                                || ns == "omarchy-keyboard-panel"
                                || ns == "duodeck";
                            if !interesting {
                                continue;
                            }
                            // Ignore our own remake chatter and debounce so two
                            // openlayer events cannot remake mid-configure.
                            if last_restack.elapsed() < Duration::from_millis(600) {
                                continue;
                            }
                            let text = Command::new("hyprctl")
                                .arg("layers")
                                .output()
                                .ok()
                                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                                .unwrap_or_default();
                            if covering_layer_above_duodeck(&text, &output) {
                                log::info!(
                                    "duodeck: covering overlay above us on {output}; restacking"
                                );
                                last_restack = std::time::Instant::now();
                                on_need();
                            }
                        }
                        Ok(l)
                            if l.starts_with("monitorremoved>>")
                                || l.starts_with("monitorremovedv2>>") =>
                        {
                            if l.contains(&output) {
                                log::warn!(
                                    "duodeck: {output} removed; exiting so systemd can restart when it returns"
                                );
                                std::process::exit(1);
                            }
                        }
                        Ok(l)
                            if l.starts_with("monitoradded>>")
                                || l.starts_with("monitoraddedv2>>") =>
                        {
                            if l.contains(&output) {
                                // If we survived a blink without exiting, a
                                // missing layer is recovered by exiting.
                                thread::sleep(Duration::from_millis(400));
                                let text = Command::new("hyprctl")
                                    .arg("layers")
                                    .output()
                                    .ok()
                                    .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                                    .unwrap_or_default();
                                if !parse_overlay_namespaces(&text, &output)
                                    .iter()
                                    .any(|n| n == "duodeck")
                                {
                                    log::warn!(
                                        "duodeck: {output} is back but our layer is missing; exiting to respawn"
                                    );
                                    std::process::exit(1);
                                }
                            }
                        }
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
            }
            thread::sleep(Duration::from_secs(2));
            }
        });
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

    const LAYERS: &str = r#"
Monitor DSI-1:
	Layer level 3 (overlay):
		Layer abc: xywh: 0 0 1200 675, a: 1, namespace: omarchy-keyboard-panel, pid: 1
Monitor DP-1:
	Layer level 2 (top):
		Layer bar: xywh: 0 675 800 26, a: 1, namespace: omarchy-bar, pid: 1
	Layer level 3 (overlay):
		Layer n: xywh: 301 675 499 600, a: 1, namespace: omarchy-notifications, pid: 1
		Layer ld: xywh: 0 675 800 600, a: 1, namespace: duodeck, pid: 2
		Layer d: xywh: 0 675 800 600, a: 1, namespace: omarchy-keyboard-panel-dismiss, pid: 1
"#;

    #[test]
    fn overlay_order_and_covering() {
        assert_eq!(
            parse_overlay_namespaces(LAYERS, "DP-1"),
            vec![
                "omarchy-notifications",
                "duodeck",
                "omarchy-keyboard-panel-dismiss"
            ]
        );
        assert!(covering_layer_above_duodeck(LAYERS, "DP-1"));
        assert!(!covering_layer_above_duodeck(LAYERS, "DSI-1"));
        let already_top = LAYERS.replace(
            "namespace: duodeck, pid: 2\n\t\tLayer d: xywh: 0 675 800 600, a: 1, namespace: omarchy-keyboard-panel-dismiss, pid: 1",
            "namespace: omarchy-keyboard-panel-dismiss, pid: 1\n\t\tLayer ld: xywh: 0 675 800 600, a: 1, namespace: duodeck, pid: 2",
        );
        // The above replace is fragile because of escaped newlines in the replace string.
        // Use a dedicated already-on-top sample instead.
        let _ = already_top;
        let top = r#"
Monitor DP-1:
	Layer level 3 (overlay):
		Layer d: xywh: 0 675 800 600, a: 1, namespace: omarchy-keyboard-panel-dismiss, pid: 1
		Layer ld: xywh: 0 675 800 600, a: 1, namespace: duodeck, pid: 2
"#;
        assert!(!covering_layer_above_duodeck(top, "DP-1"));
        assert_eq!(
            parse_overlay_namespaces(top, "DP-1"),
            vec!["omarchy-keyboard-panel-dismiss", "duodeck"]
        );
    }

    #[test]
    fn focus_action_skips_dispatch_when_already_focused() {
        // Already on the target monitor (e.g. duo-pin-dsi1 already
        // refocused after the deck touch): no dispatch, no polling.
        assert_eq!(focus_action(Some("DSI-1"), "DSI-1"), FocusAction::LaunchNow);
        // Deck touch moved focus to DP-1 (or state unknown): dispatch
        // and confirm before launching.
        assert_eq!(focus_action(Some("DP-1"), "DSI-1"), FocusAction::FocusFirst);
        assert_eq!(focus_action(None, "DSI-1"), FocusAction::FocusFirst);
    }

    #[test]
    fn overlay_has_panel_detects_dismissables() {
        // Notifications alone do NOT count: QS maps that surface even
        // when empty, and Close dismisses cards via IPC first.
        let notif_only = parse_overlay_namespaces(
            "Monitor DP-1:\n\tLayer level 3 (overlay):\n\t\tLayer n: xywh: 0 0 1 1, a: 1, namespace: omarchy-notifications, pid: 1\n",
            "DP-1",
        );
        assert!(!overlay_has_panel(&notif_only));
        // Keyboard panel on DSI-1 counts.
        assert!(overlay_has_panel(&parse_overlay_namespaces(LAYERS, "DSI-1")));
        // Persistent chrome alone does not.
        let chrome = parse_overlay_namespaces(
            "Monitor DP-1:\n\tLayer level 3 (overlay):\n\t\tLayer b: xywh: 0 0 1 1, a: 1, namespace: omarchy-bar, pid: 1\n\t\tLayer d: xywh: 0 0 1 1, a: 1, namespace: duodeck, pid: 2\n",
            "DP-1",
        );
        assert!(!overlay_has_panel(&chrome));
        assert!(!overlay_has_panel(&[]));
    }
}
