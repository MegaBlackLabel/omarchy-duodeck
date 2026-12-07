// SPDX-License-Identifier: GPL-3.0-or-later

//! Installed applications for the pad view's app picker, plus the pinned list.
//!
//! `*.desktop` parsing is pure (the app feeds file contents in), so the layout
//! and pin rules are unit-tested without touching the disk.

use serde::{Deserialize, Serialize};

pub const MAX_PINNED: usize = 6;

pub const TERMINAL_GLYPH: &str = "\u{f018d}";
pub const MEDIA_GLYPH: &str = "\u{f040a}";
pub const SYSTEM_GLYPH: &str = "\u{f0e6a}";
pub const EDITOR_GLYPH: &str = "\u{f050f}";
pub const KEYBOARD_GLYPH: &str = "\u{f030c}";
pub const MIC_GLYPH: &str = "\u{f036c}";
pub const AGENT_GLYPH: &str = "\u{f06a9}";
pub const FALLBACK_GLYPH: &str = "\u{f0493}";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppEntry {
    /// Stable id: the desktop file stem, or `builtin:<name>`.
    pub id: String,
    pub name: String,
    pub exec: String,
    pub icon: String,
    pub terminal: bool,
}

/// Parses the `[Desktop Entry]` group of a desktop file. Returns None for
/// entries that are hidden, not applications, or carry no command.
pub fn parse_desktop(id: &str, text: &str) -> Option<AppEntry> {
    let mut section = String::new();
    let mut name = None;
    let mut exec = None;
    let mut icon = String::new();
    let mut kind = None;
    let mut terminal = false;
    let mut skip = false;

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_string();
            continue;
        }
        if section != "Desktop Entry" {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "Name" => name = Some(value.to_string()),
            "Exec" => exec = Some(value.to_string()),
            "Icon" => icon = value.to_string(),
            "Type" => kind = Some(value.to_string()),
            "Terminal" => terminal = value.eq_ignore_ascii_case("true"),
            "NoDisplay" | "Hidden" => {
                if value.eq_ignore_ascii_case("true") {
                    skip = true;
                }
            }
            _ => {}
        }
    }

    if skip {
        return None;
    }
    if let Some(kind) = kind {
        if !kind.eq_ignore_ascii_case("Application") {
            return None;
        }
    }

    let exec = clean_exec(exec.as_deref()?);
    if exec.is_empty() {
        return None;
    }
    let name = name.filter(|n| !n.is_empty()).unwrap_or_else(|| id.to_string());

    Some(AppEntry {
        id: id.to_string(),
        name,
        exec,
        icon,
        terminal,
    })
}

/// Drops the `%U`/`%F` field codes (quoted or bare) from an `Exec` line.
pub fn clean_exec(exec: &str) -> String {
    const CODES: &[char] = &[
        'f', 'F', 'u', 'U', 'd', 'D', 'n', 'N', 'i', 'c', 'k', 'v', 'm',
    ];
    exec.split_whitespace()
        .filter(|token| {
            let bare = token.trim_matches('"').trim_matches('\'');
            let mut chars = bare.chars();
            !(chars.next() == Some('%') && chars.next().is_some_and(|c| CODES.contains(&c)))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Command line to run for the entry; terminal apps go through the configured
/// terminal (`alacritty -e` on this image).
pub fn launch(entry: &AppEntry, terminal_command: &str) -> String {
    if entry.terminal {
        format!("{terminal_command} {}", entry.exec)
    } else {
        entry.exec.clone()
    }
}

/// A Nerd Font glyph chosen from the icon name (or the app name); falls back
/// to the app's first letter so an unknown program is still recognisable.
pub fn glyph(entry: &AppEntry) -> String {
    let icon = entry.icon.to_ascii_lowercase();
    let name = entry.name.to_ascii_lowercase();
    let haystack = format!("{icon} {name}");
    let has = |needle: &str| haystack.contains(needle);

    if has("agent") || has("robot") {
        AGENT_GLYPH.to_string()
    } else if has("terminal") || has("alacritty") || has("kitty") || has("foot") || has("wezterm")
        || has("ghostty") || has("console")
    {
        TERMINAL_GLYPH.to_string()
    } else if has("keyboard") || has("fcitx") || has("input-method") || has("squeekboard") {
        KEYBOARD_GLYPH.to_string()
    } else if has("mic") || has("voxtype") || has("audio") {
        MIC_GLYPH.to_string()
    } else if has("mpv") || has("media") || has("video") || has("vlc") || has("player") {
        MEDIA_GLYPH.to_string()
    } else if has("htop") || has("system") || has("performance") || has("monitor") {
        SYSTEM_GLYPH.to_string()
    } else {
        name.chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| FALLBACK_GLYPH.to_string())
    }
}

#[derive(Deserialize, Serialize, Default)]
struct PinnedFile {
    #[serde(default)]
    apps: Vec<String>,
}

pub fn parse_pinned(text: &str) -> Vec<String> {
    toml::from_str::<PinnedFile>(text)
        .map(|file| file.apps)
        .unwrap_or_default()
}

pub fn render_pinned(ids: &[String]) -> String {
    toml::to_string(&PinnedFile {
        apps: ids.to_vec(),
    })
    .unwrap_or_default()
}

/// Pins `id` unless it is already there or the six slots are full.
pub fn push_pinned(ids: &mut Vec<String>, id: &str) -> bool {
    if ids.len() >= MAX_PINNED || ids.iter().any(|existing| existing == id) {
        return false;
    }
    ids.push(id.to_string());
    true
}

/// Removes the pin when present, otherwise pins it. Returns whether the list
/// changed at all (a seventh pin changes nothing).
pub fn toggle_pinned(ids: &mut Vec<String>, id: &str) -> bool {
    if let Some(index) = ids.iter().position(|existing| existing == id) {
        ids.remove(index);
        true
    } else {
        push_pinned(ids, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALACRITTY: &str = "[Desktop Entry]\n\
Type=Application\n\
Name=Alacritty\n\
Exec=alacritty\n\
Icon=Alacritty\n\
Terminal=false\n";

    const HTOP: &str = "[Desktop Entry]\n\
Type=Application\n\
Name=Htop\n\
Exec=htop\n\
Icon=htop\n\
Terminal=true\n";

    #[test]
    fn parses_a_desktop_file() {
        let e = parse_desktop("Alacritty", ALACRITTY).unwrap();
        assert_eq!(e.id, "Alacritty");
        assert_eq!(e.name, "Alacritty");
        assert_eq!(e.exec, "alacritty");
        assert_eq!(e.icon, "Alacritty");
        assert!(!e.terminal);
    }

    #[test]
    fn hides_nodisplay_and_hidden_entries() {
        assert!(parse_desktop(
            "x",
            "[Desktop Entry]\nType=Application\nName=X\nExec=x\nNoDisplay=true\n"
        )
        .is_none());
        assert!(parse_desktop(
            "x",
            "[Desktop Entry]\nType=Application\nName=X\nExec=x\nHidden=true\n"
        )
        .is_none());
        assert!(parse_desktop(
            "x",
            "[Desktop Entry]\nType=Link\nName=X\nURL=https://example.com\n"
        )
        .is_none());
        assert!(parse_desktop("x", "[Desktop Entry]\nType=Application\nName=X\n").is_none());
    }

    #[test]
    fn reads_only_the_desktop_entry_group() {
        let text = "[Desktop Action new]\nName=New window\nExec=alacritty -e\n\n\
[Desktop Entry]\nType=Application\nName=Alacritty\nExec=alacritty\nIcon=Alacritty\n";
        let e = parse_desktop("Alacritty", text).unwrap();
        assert_eq!(e.name, "Alacritty");
        assert_eq!(e.exec, "alacritty");
    }

    #[test]
    fn strips_field_codes_from_exec() {
        assert_eq!(
            clean_exec("mpv --player-operation-mode=pseudo-gui -- %U"),
            "mpv --player-operation-mode=pseudo-gui --"
        );
        assert_eq!(clean_exec("vim %F"), "vim");
        assert_eq!(
            clean_exec("/usr/bin/foo %f %i %c %k \"%U\""),
            "/usr/bin/foo"
        );
    }

    #[test]
    fn terminal_entries_launch_through_the_terminal_command() {
        let e = parse_desktop("htop", HTOP).unwrap();
        assert_eq!(launch(&e, "alacritty -e"), "alacritty -e htop");
        let a = parse_desktop("Alacritty", ALACRITTY).unwrap();
        assert_eq!(launch(&a, "alacritty -e"), "alacritty");
    }

    #[test]
    fn glyphs_follow_the_icon_name_then_the_app_name() {
        assert_eq!(
            glyph(&entry("Alacritty", "alacritty", "Alacritty")),
            TERMINAL_GLYPH
        );
        assert_eq!(glyph(&entry("Htop", "htop", "htop")), SYSTEM_GLYPH);
        assert_eq!(
            glyph(&entry("mpv Media Player", "mpv", "mpv")),
            MEDIA_GLYPH
        );
        // No editor-shaped Nerd Font glyph was close enough; the letter is honest.
        assert_eq!(glyph(&entry("Vim", "vim", "gvim")), "V");
        assert_eq!(
            glyph(&entry("Voxtype Configuration", "voxtype-config", "voxtype")),
            MIC_GLYPH
        );
        assert_eq!(
            glyph(&entry("Squeekboard", "squeekboard", "input-keyboard-symbolic")),
            KEYBOARD_GLYPH
        );
        assert_eq!(glyph(&entry("Zzz", "zzz-unknown", "")), "Z");
    }

    #[test]
    fn pinned_round_trips_through_toml() {
        let ids = vec!["builtin:terminal".to_string(), "Alacritty".to_string()];
        let text = render_pinned(&ids);
        assert_eq!(parse_pinned(&text), ids);
        assert_eq!(parse_pinned(""), Vec::<String>::new());
        assert_eq!(parse_pinned("apps = []"), Vec::<String>::new());
    }

    #[test]
    fn pinning_stops_at_the_limit() {
        let mut ids: Vec<String> = (0..MAX_PINNED).map(|i| format!("a{i}")).collect();
        assert!(!push_pinned(&mut ids, "extra"));
        assert_eq!(ids.len(), MAX_PINNED);
        let mut ids = vec!["a".to_string()];
        assert!(push_pinned(&mut ids, "b"));
        assert_eq!(ids, vec!["a", "b"]);
    }

    #[test]
    fn toggling_removes_a_pin_and_refuses_a_seventh() {
        let mut ids = vec!["a".to_string(), "b".to_string()];
        assert!(toggle_pinned(&mut ids, "a"));
        assert_eq!(ids, vec!["b"]);
        assert!(toggle_pinned(&mut ids, "a"));
        assert_eq!(ids, vec!["b", "a"]);

        let mut full: Vec<String> = (0..MAX_PINNED).map(|i| format!("a{i}")).collect();
        assert!(!toggle_pinned(&mut full, "extra"));
        assert_eq!(full.len(), MAX_PINNED);
    }

    fn entry(name: &str, id: &str, icon: &str) -> AppEntry {
        AppEntry {
            id: id.to_string(),
            name: name.to_string(),
            exec: id.to_string(),
            icon: icon.to_string(),
            terminal: false,
        }
    }
}
