// SPDX-License-Identifier: GPL-3.0-or-later

//! Small parsers for `hyprctl` output.

/// Name of the focused monitor in `hyprctl monitors -j` (a JSON array).
pub fn focused_monitor(json: &str) -> Option<String> {
    let monitors: serde_json::Value = serde_json::from_str(json).ok()?;
    monitors
        .as_array()?
        .iter()
        .find(|m| m.get("focused").and_then(|f| f.as_bool()) == Some(true))
        .and_then(|m| m.get("name"))
        .and_then(|n| n.as_str())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITORS: &str = r#"[
      {"id": 0, "name": "DSI-1", "focused": false, "x": 0, "y": 0},
      {"id": 1, "name": "DP-1", "focused": true, "x": 0, "y": 675}
    ]"#;

    #[test]
    fn picks_the_focused_monitor_name() {
        assert_eq!(focused_monitor(MONITORS).as_deref(), Some("DP-1"));
    }

    #[test]
    fn no_focused_monitor_is_none() {
        let json = r#"[{"id": 0, "name": "DSI-1", "focused": false}]"#;
        assert_eq!(focused_monitor(json), None);
        assert_eq!(focused_monitor("[]"), None);
        assert_eq!(focused_monitor("not json"), None);
    }

    #[test]
    fn the_first_of_several_focused_wins() {
        let json = r#"[
          {"name": "DSI-1", "focused": true},
          {"name": "DP-1", "focused": true}
        ]"#;
        assert_eq!(focused_monitor(json).as_deref(), Some("DSI-1"));
    }
}
