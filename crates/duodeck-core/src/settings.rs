// SPDX-License-Identifier: GPL-3.0-or-later

//! Pure parsing for the Duo Settings backend helpers.
//!
//! The Settings UI (now in duodeck) talks to the same CLI helpers the
//! old QML panel used: `duo-lock-config` (JSON object), `duo-governor-
//! config` (one word), `duo-pins-config` (JSON array), and
//! `duo-buttons-config` (get/catalog JSON). Formats here mirror those
//! scripts exactly; executing them lives in the app crate.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::apps::AppEntry;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LockCfg {
    pub suspend_after: u32,
    pub pattern_invisible: bool,
    pub idle_lock: u32,
    pub idle_screensaver: u32,
}

impl Default for LockCfg {
    fn default() -> Self {
        Self {
            suspend_after: 300,
            pattern_invisible: false,
            idle_lock: 300,
            idle_screensaver: 150,
        }
    }
}

pub fn parse_lock_cfg(json: &str) -> Option<LockCfg> {
    let v: Value = serde_json::from_str(json).ok()?;
    let o = v.as_object()?;
    let d = LockCfg::default();
    let num = |k: &str, def: u32| {
        o.get(k)
            .and_then(|x| x.as_u64())
            .map(|n| u32::try_from(n).unwrap_or(def))
            .unwrap_or(def)
    };
    let pattern_invisible = match o.get("pattern_invisible") {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64() == Some(1),
        _ => d.pattern_invisible,
    };
    Some(LockCfg {
        suspend_after: num("suspend_after", d.suspend_after),
        pattern_invisible,
        idle_lock: num("idle_lock", d.idle_lock),
        idle_screensaver: num("idle_screensaver", d.idle_screensaver),
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GovernorMode {
    #[default]
    Performance,
    Balanced,
    Powersave,
}

impl GovernorMode {
    pub fn parse(line: &str) -> Self {
        match line.trim() {
            "balanced" => GovernorMode::Balanced,
            "powersave" => GovernorMode::Powersave,
            _ => GovernorMode::Performance,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            GovernorMode::Performance => "performance",
            GovernorMode::Balanced => "balanced",
            GovernorMode::Powersave => "powersave",
        }
    }
}

pub fn parse_pins(json: &str) -> Vec<String> {
    let v: Value = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    match v {
        Value::Array(items) => items
            .iter()
            .filter_map(|i| i.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    pub kind: String,
    pub payload: Value,
}

pub fn parse_catalog(json: &str) -> Vec<Preset> {
    let v: Value = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    let Some(items) = v.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|i| {
            let name = i.get("name")?.as_str()?.to_string();
            let kind = i.get("kind")?.as_str()?.to_string();
            let payload = i.get("payload").cloned().unwrap_or(Value::Null);
            Some(Preset {
                name,
                kind,
                payload,
            })
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct ButtonBinding {
    pub action: Option<(String, Value)>,
    pub overridden: bool,
}

pub fn parse_buttons_get(json: &str) -> BTreeMap<String, BTreeMap<String, ButtonBinding>> {
    let v: Value = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(_) => return BTreeMap::new(),
    };
    let Some(layers) = v.as_object() else {
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for (layer, table) in layers {
        let Some(btns) = table.as_object() else {
            continue;
        };
        let mut rows = BTreeMap::new();
        for (btn, entry) in btns {
            let action = entry.get("action").and_then(|a| {
                let arr = a.as_array()?;
                let kind = arr.first()?.as_str()?.to_string();
                let payload = arr.get(1).cloned().unwrap_or(Value::Null);
                Some((kind, payload))
            });
            let overridden = entry
                .get("override")
                .and_then(|o| o.as_bool())
                .unwrap_or(false);
            rows.insert(
                btn.clone(),
                ButtonBinding {
                    action,
                    overridden,
                },
            );
        }
        out.insert(layer.clone(), rows);
    }
    out
}

/// Mirrors the QML `fmtAction`: tap/hold payloads joined with `+`
/// (hold gets a suffix), cmd payloads joined with spaces, else `—`.
pub fn fmt_action(action: Option<&(String, Value)>) -> String {
    let Some((kind, payload)) = action else {
        return "—".to_string();
    };
    let parts: Vec<&str> = match payload {
        Value::Array(items) => items.iter().filter_map(|i| i.as_str()).collect(),
        _ => Vec::new(),
    };
    match kind.as_str() {
        "tap" => parts.join("+"),
        "hold" => format!("{} (hold)", parts.join("+")),
        "cmd" => parts.join(" "),
        _ => "—".to_string(),
    }
}

/// Settings Shortcuts list order: builtins first, then name ascending
/// (case-insensitive), deduplicated by id keeping the first entry.
pub fn settings_app_rows(entries: Vec<AppEntry>) -> Vec<AppEntry> {
    let mut seen = std::collections::HashSet::new();
    let mut rows: Vec<AppEntry> = Vec::new();
    for e in entries {
        if seen.insert(e.id.clone()) {
            rows.push(e);
        }
    }
    rows.sort_by(|a, b| {
        let ab = usize::from(!a.id.starts_with("builtin:"));
        let bb = usize::from(!b.id.starts_with("builtin:"));
        ab.cmp(&bb)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str) -> AppEntry {
        AppEntry {
            id: id.to_string(),
            name: name.to_string(),
            exec: String::new(),
            icon: String::new(),
            terminal: false,
        }
    }

    #[test]
    fn lock_cfg_parses_full_object() {
        let cfg = parse_lock_cfg(
            r#"{"suspend_after": 60, "pattern_invisible": 1, "idle_lock": 10, "idle_screensaver": 20}"#,
        )
        .unwrap();
        assert_eq!(cfg.suspend_after, 60);
        assert!(cfg.pattern_invisible);
        assert_eq!(cfg.idle_lock, 10);
        assert_eq!(cfg.idle_screensaver, 20);
    }

    #[test]
    fn lock_cfg_missing_keys_fall_back_to_defaults() {
        let cfg = parse_lock_cfg(r#"{"suspend_after": 5}"#).unwrap();
        assert_eq!(cfg.suspend_after, 5);
        assert!(!cfg.pattern_invisible);
        assert_eq!(cfg.idle_lock, 300);
        assert_eq!(cfg.idle_screensaver, 150);
        assert!(parse_lock_cfg("not json").is_none());
    }

    #[test]
    fn governor_mode_parse_and_roundtrip() {
        assert_eq!(GovernorMode::parse("balanced\n"), GovernorMode::Balanced);
        assert_eq!(GovernorMode::parse("powersave"), GovernorMode::Powersave);
        assert_eq!(GovernorMode::parse("performance"), GovernorMode::Performance);
        assert_eq!(GovernorMode::parse("bogus"), GovernorMode::Performance);
        assert_eq!(GovernorMode::Balanced.as_str(), "balanced");
    }

    #[test]
    fn pins_parse_filters_non_strings() {
        assert_eq!(
            parse_pins(r#"["a", 1, "b"]"#),
            vec!["a".to_string(), "b".to_string()]
        );
        assert!(parse_pins("nope").is_empty());
    }

    #[test]
    fn catalog_parses_presets() {
        let cat = parse_catalog(
            r#"[{"name":"Enter","kind":"tap","payload":["ENTER"]},{"name":"None (no action)","kind":"log","payload":"cleared by owner"}]"#,
        );
        assert_eq!(cat.len(), 2);
        assert_eq!(cat[0].name, "Enter");
        assert_eq!(cat[0].kind, "tap");
        assert_eq!(cat[1].payload, Value::String("cleared by owner".to_string()));
    }

    #[test]
    fn buttons_get_parses_layers_and_bindings() {
        let m = parse_buttons_get(
            r#"{"plain":{"B":{"action":["tap",["ENTER"]],"override":true},"A":{"action":null,"override":false}}}"#,
        );
        let plain = &m["plain"];
        assert_eq!(plain["B"].action.as_ref().unwrap().0, "tap");
        assert!(plain["B"].overridden);
        assert_eq!(plain["A"].action, None);
        assert!(!plain["A"].overridden);
    }

    #[test]
    fn fmt_action_mirrors_qml() {
        let tap: (String, Value) = ("tap".into(), serde_json::json!(["SHIFT", "TAB"]));
        assert_eq!(fmt_action(Some(&tap)), "SHIFT+TAB");
        let hold: (String, Value) = ("hold".into(), serde_json::json!(["UP"]));
        assert_eq!(fmt_action(Some(&hold)), "UP (hold)");
        let cmd: (String, Value) = ("cmd".into(), serde_json::json!(["omarchy-theme-bg-next"]));
        assert_eq!(fmt_action(Some(&cmd)), "omarchy-theme-bg-next");
        let log: (String, Value) = ("log".into(), serde_json::json!("cleared by owner"));
        assert_eq!(fmt_action(Some(&log)), "—");
        assert_eq!(fmt_action(None), "—");
    }

    #[test]
    fn app_rows_dedupe_and_sort_builtin_first() {
        let rows = settings_app_rows(vec![
            app("zeta", "Zeta"),
            app("builtin:agent", "Agent"),
            app("alpha", "alpha"),
            app("zeta", "Zeta Again"),
            app("builtin:terminal", "Terminal"),
        ]);
        let ids: Vec<&str> = rows.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["builtin:agent", "builtin:terminal", "alpha", "zeta"]);
    }
}
