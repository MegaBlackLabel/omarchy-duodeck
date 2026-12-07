// SPDX-License-Identifier: GPL-3.0-or-later

//! Disk side of the pad view's app picker: installed desktop entries, the two
//! built-in tiles, and the pinned list under the config directory.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use duodeck_core::apps::{self, AppEntry};
use duodeck_core::config::Config;

/// Desktop files that are helpers or wrappers rather than apps worth a tile.
/// They ship without `NoDisplay` on this image, so the picker filters them by
/// id; each is still launchable through its own tool.
const SKIP_IDS: &[&str] = &[
    "gcr-prompter",
    "gcr-viewer",
    "org.freedesktop.xwayland",
    "org.gnupg.pinentry-qt",
    "org.quickshell",
    "org.fcitx.fcitx5",
    "org.fcitx.fcitx5-qt5-gui-wrapper",
    "org.fcitx.fcitx5-qt6-gui-wrapper",
    "fcitx5-wayland-launcher",
];

/// `builtin:terminal` and `builtin:agent` keep the two tiles that were fixed
/// before the picker existed, and both stay pinnable/launchable like an app.
pub fn builtins(config: &Config) -> Vec<AppEntry> {
    vec![
        AppEntry {
            id: "builtin:terminal".to_string(),
            name: "Terminal".to_string(),
            exec: config.terminal.clone(),
            icon: "terminal".to_string(),
            terminal: false,
        },
        AppEntry {
            id: "builtin:agent".to_string(),
            name: "Agent".to_string(),
            exec: config.bot_command.clone(),
            icon: "agent".to_string(),
            terminal: false,
        },
    ]
}

pub fn desktop_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/applications"));
    }
    if let Some(data_home) = std::env::var_os("XDG_DATA_HOME") {
        if !data_home.is_empty() {
            dirs.push(PathBuf::from(data_home).join("applications"));
        }
    }
    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .unwrap_or_else(|_| "/usr/local/share:/usr/share".to_string());
    for dir in data_dirs.split(':') {
        if dir.is_empty() {
            continue;
        }
        dirs.push(PathBuf::from(dir).join("applications"));
    }
    dirs
}

/// Built-ins first, then installed entries sorted by name, one per name.
pub fn load_apps(config: &Config) -> Vec<AppEntry> {
    let entries = builtins(config);
    let mut seen: HashSet<String> = entries.iter().map(|e| e.name.to_lowercase()).collect();
    let mut rest: Vec<AppEntry> = Vec::new();

    for dir in desktop_dirs() {
        let Ok(read) = fs::read_dir(&dir) else {
            continue;
        };
        for file in read.flatten() {
            let path = file.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if SKIP_IDS.iter().any(|skip| skip.eq_ignore_ascii_case(id)) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let Some(entry) = apps::parse_desktop(id, &text) else {
                continue;
            };
            if !seen.insert(entry.name.to_lowercase()) {
                continue;
            }
            rest.push(entry);
        }
    }

    // Built-ins keep their order at the front; the rest sorts by name.
    rest.sort_by_key(|entry| entry.name.to_lowercase());
    let mut apps = entries;
    apps.extend(rest);
    apps
}

pub fn pinned_path() -> PathBuf {
    let mut path = duodeck_core::config::config_path();
    path.set_file_name("pinned.toml");
    path
}

/// The pinned ids; the two built-in tiles until the owner changes the list.
pub fn load_pinned() -> Vec<String> {
    match fs::read_to_string(pinned_path()) {
        // An existing file is authoritative, including an empty list the
        // owner unpinned down to.
        Ok(text) => apps::parse_pinned(&text),
        Err(_) => default_pinned(),
    }
}

pub fn default_pinned() -> Vec<String> {
    vec!["builtin:terminal".to_string(), "builtin:agent".to_string()]
}

pub fn save_pinned(ids: &[String]) {
    let path = pinned_path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Err(error) = fs::write(&path, apps::render_pinned(ids)) {
        log::warn!("duodeck: cannot save {}: {error}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_keep_their_ids_and_glyphs() {
        let config = Config::default();
        let builtins = builtins(&config);
        assert_eq!(builtins[0].id, "builtin:terminal");
        assert_eq!(apps::glyph(&builtins[0]), apps::TERMINAL_GLYPH);
        assert_eq!(builtins[1].id, "builtin:agent");
        assert_eq!(apps::glyph(&builtins[1]), apps::AGENT_GLYPH);
    }

    #[test]
    fn skip_list_covers_the_helpers_on_this_image() {
        for id in SKIP_IDS {
            assert!(!id.is_empty());
        }
        assert!(SKIP_IDS.contains(&"gcr-prompter"));
    }
}
