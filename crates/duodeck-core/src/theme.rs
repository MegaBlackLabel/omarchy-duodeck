
// SPDX-License-Identifier: GPL-3.0-or-later

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub fn parse_hex(s: &str) -> Option<Rgba> {
        let s = s.trim();
        let hex = if let Some(rest) = s.strip_prefix('#') {
            rest
        } else if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
            rest
        } else {
            s
        };

        let bytes = hex.as_bytes();
        match bytes.len() {
            6 => Some(Rgba {
                r: parse_hex_pair(bytes, 0)?,
                g: parse_hex_pair(bytes, 2)?,
                b: parse_hex_pair(bytes, 4)?,
                a: 255,
            }),
            8 => Some(Rgba {
                r: parse_hex_pair(bytes, 0)?,
                g: parse_hex_pair(bytes, 2)?,
                b: parse_hex_pair(bytes, 4)?,
                a: parse_hex_pair(bytes, 6)?,
            }),
            _ => None,
        }
    }

    pub fn with_alpha(self, a: f32) -> Rgba {
        let alpha = if a.is_nan() {
            0.0
        } else {
            a.clamp(0.0, 1.0)
        };

        Rgba {
            a: (alpha * 255.0).round() as u8,
            ..self
        }
    }

    pub fn to_u32_rgba(self) -> u32 {
        ((self.r as u32) << 24)
            | ((self.g as u32) << 16)
            | ((self.b as u32) << 8)
            | (self.a as u32)
    }
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn parse_hex_pair(bytes: &[u8], index: usize) -> Option<u8> {
    let high = hex_nibble(*bytes.get(index)?)?;
    let low = hex_nibble(*bytes.get(index + 1)?)?;
    Some((high << 4) | low)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub background: Rgba,
    pub foreground: Rgba,
    pub accent: Rgba,
    pub muted: Rgba,
    pub selection: Rgba,
    pub urgent: Rgba,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            background: Rgba::parse_hex("#101315").expect("valid default background"),
            foreground: Rgba::parse_hex("#cacccc").expect("valid default foreground"),
            accent: Rgba::parse_hex("#cacccc").expect("valid default accent"),
            muted: Rgba::parse_hex("#707880").expect("valid default muted"),
            selection: Rgba::parse_hex("#292e42").expect("valid default selection"),
            urgent: Rgba::parse_hex("#a55555").expect("valid default urgent"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alphas {
    pub normal_fill: f32,
    pub pressed_fill: f32,
    pub selected_fill: f32,
    pub normal_border: f32,
}

impl Default for Alphas {
    fn default() -> Self {
        Self {
            normal_fill: 0.04,
            pressed_fill: 0.22,
            selected_fill: 0.18,
            normal_border: 0.22,
        }
    }
}

pub fn parse_colors_toml(text: &str) -> Palette {
    let mut palette = Palette::default();
    let value: toml::Value = match toml::from_str(text) {
        Ok(value) => value,
        Err(_) => return palette,
    };

    let table = match value.as_table() {
        Some(table) => table,
        None => return palette,
    };

    let color = |key: &str| -> Option<Rgba> {
        table
            .get(key)
            .and_then(|value| value.as_str())
            .and_then(Rgba::parse_hex)
    };

    if let Some(color) = color("background") {
        palette.background = color;
    }
    if let Some(color) = color("foreground") {
        palette.foreground = color;
    }
    if let Some(color) = color("accent") {
        palette.accent = color;
    }
    if let Some(color) = color("muted") {
        palette.muted = color;
    }
    if let Some(color) = color("selection") {
        palette.selection = color;
    }
    if let Some(color) = color("red") {
        palette.urgent = color;
    }

    palette
}

pub fn parse_shell_toml_alphas(text: &str) -> Alphas {
    let mut alphas = Alphas::default();
    let value: toml::Value = match toml::from_str(text) {
        Ok(value) => value,
        Err(_) => return alphas,
    };

    let style = match value
        .as_table()
        .and_then(|table| table.get("style"))
        .and_then(|value| value.as_table())
    {
        Some(style) => style,
        None => return alphas,
    };

    if let Some(value) = style
        .get("normal-fill-alpha")
        .and_then(|value| value.as_float()).map(|v| v as f32)
    {
        alphas.normal_fill = clamp_unit(value, alphas.normal_fill);
    }
    if let Some(value) = style
        .get("pressed-fill-alpha")
        .and_then(|value| value.as_float()).map(|v| v as f32)
    {
        alphas.pressed_fill = clamp_unit(value, alphas.pressed_fill);
    }
    if let Some(value) = style
        .get("selected-fill-alpha")
        .and_then(|value| value.as_float()).map(|v| v as f32)
    {
        alphas.selected_fill = clamp_unit(value, alphas.selected_fill);
    }
    if let Some(value) = style
        .get("normal-border-alpha")
        .and_then(|value| value.as_float()).map(|v| v as f32)
    {
        alphas.normal_border = clamp_unit(value, alphas.normal_border);
    }

    alphas
}

fn clamp_unit(value: f32, fallback: f32) -> f32 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub panel_bg: Rgba,
    pub key_fill: Rgba,
    pub key_fill_pressed: Rgba,
    pub key_border: Rgba,
    pub key_toggled: Rgba,
    pub key_toggled_border: Rgba,
    pub text: Rgba,
    pub text_dim: Rgba,
    pub accent: Rgba,
    pub candidate_highlight: Rgba,
}

impl Theme {
    pub fn from_palette(palette: &Palette, alphas: &Alphas) -> Theme {
        Theme {
            panel_bg: palette.background.with_alpha(1.0),
            key_fill: palette.foreground.with_alpha(alphas.normal_fill),
            key_fill_pressed: palette.foreground.with_alpha(alphas.pressed_fill),
            key_border: palette.foreground.with_alpha(alphas.normal_border),
            key_toggled: palette.accent.with_alpha(alphas.pressed_fill),
            key_toggled_border: palette.accent.with_alpha(alphas.pressed_fill),
            text: palette.foreground,
            text_dim: palette.muted,
            accent: palette.accent,
            candidate_highlight: palette.accent.with_alpha(alphas.selected_fill),
        }
    }
}

pub fn theme_dir() -> PathBuf {
    if let Some(xdg_state_home) = env::var_os("XDG_STATE_HOME") {
        if !xdg_state_home.as_os_str().is_empty() {
            let mut path = PathBuf::from(xdg_state_home);
            path.push("omarchy");
            path.push("current");
            path.push("theme");
            return path;
        }
    }

    let mut path = env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    path.push(".local");
    path.push("state");
    path.push("omarchy");
    path.push("current");
    path.push("theme");
    path
}

pub fn load_theme_from(directory: &Path) -> Theme {
    let colors_text = fs::read_to_string(directory.join("colors.toml")).unwrap_or_default();
    let shell_text = fs::read_to_string(directory.join("shell.toml")).unwrap_or_default();

    theme_from_text(&colors_text, &shell_text)
}

fn theme_from_text(colors_text: &str, shell_text: &str) -> Theme {
    let palette = parse_colors_toml(colors_text);
    let alphas = parse_shell_toml_alphas(shell_text);

    Theme::from_palette(&palette, &alphas)
}

/// Reloads the theme only when `colors.toml` or `shell.toml` changed.
/// The first `poll` after construction is quiet: the app loaded the theme
/// itself, so a poll has nothing new to report.
#[derive(Clone, Copy, PartialEq)]
struct Stamp {
    modified: std::time::SystemTime,
    len: u64,
}

fn stamp_of(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    Some(Stamp {
        modified: meta.modified().ok()?,
        len: meta.len(),
    })
}

pub struct ThemeWatcher {
    directory: PathBuf,
    colors: String,
    shell: String,
    stamps: (Option<Stamp>, Option<Stamp>),
}

impl ThemeWatcher {
    pub fn new(directory: PathBuf) -> Self {
        let (colors, shell) = Self::read(&directory);
        let stamps = Self::stamps(&directory);
        Self {
            directory,
            colors,
            shell,
            stamps,
        }
    }

    fn stamps(directory: &Path) -> (Option<Stamp>, Option<Stamp>) {
        (
            stamp_of(&directory.join("colors.toml")),
            stamp_of(&directory.join("shell.toml")),
        )
    }

    pub fn poll(&mut self) -> Option<Theme> {
        // Stat first: unchanged files skip the reads entirely.
        let stamps = Self::stamps(&self.directory);
        if stamps == self.stamps {
            return None;
        }
        self.stamps = stamps;

        let (colors, shell) = Self::read(&self.directory);
        if colors == self.colors && shell == self.shell {
            return None;
        }

        self.colors = colors;
        self.shell = shell;
        Some(theme_from_text(&self.colors, &self.shell))
    }

    fn read(directory: &Path) -> (String, String) {
        (
            fs::read_to_string(directory.join("colors.toml")).unwrap_or_default(),
            fs::read_to_string(directory.join("shell.toml")).unwrap_or_default(),
        )
    }
}

pub fn load_theme() -> Theme {
    load_theme_from(&theme_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watcher_polls_quiet_until_a_file_changes() {
        let dir = std::env::temp_dir().join(format!("duodeck-theme-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("colors.toml"), "aaaa").unwrap();
        std::fs::write(dir.join("shell.toml"), "bbbb").unwrap();
        let mut w = ThemeWatcher::new(dir.clone());
        // Nothing changed since construction: quiet.
        assert!(w.poll().is_none());
        // Same-length edit still counts (mtime gate).
        std::fs::write(dir.join("colors.toml"), "cccc").unwrap();
        assert!(w.poll().is_some());
        // Settled again.
        assert!(w.poll().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_supported_hex_formats() {
        assert_eq!(
            Rgba::parse_hex("#ff0000"),
            Some(Rgba {
                r: 255,
                g: 0,
                b: 0,
                a: 255
            })
        );
        assert_eq!(
            Rgba::parse_hex("00ff00"),
            Some(Rgba {
                r: 0,
                g: 255,
                b: 0,
                a: 255
            })
        );
        assert_eq!(
            Rgba::parse_hex("0x0000ff"),
            Some(Rgba {
                r: 0,
                g: 0,
                b: 255,
                a: 255
            })
        );
        assert_eq!(
            Rgba::parse_hex("#11223344"),
            Some(Rgba {
                r: 0x11,
                g: 0x22,
                b: 0x33,
                a: 0x44
            })
        );
    }

    #[test]
    fn rejects_invalid_hex_formats() {
        assert_eq!(Rgba::parse_hex(""), None);
        assert_eq!(Rgba::parse_hex("#fff"), None);
        assert_eq!(Rgba::parse_hex("#gg0000"), None);
        assert_eq!(Rgba::parse_hex("0x12345"), None);
        assert_eq!(Rgba::parse_hex("not-a-color"), None);
    }

    #[test]
    fn alpha_math_rounds_and_clamps() {
        let color = Rgba {
            r: 1,
            g: 2,
            b: 3,
            a: 4,
        };

        assert_eq!(color.with_alpha(0.0).a, 0);
        assert_eq!(color.with_alpha(0.5).a, 128);
        assert_eq!(color.with_alpha(1.0).a, 255);
        assert_eq!(color.with_alpha(2.0).a, 255);
        assert_eq!(color.with_alpha(-1.0).a, 0);
        assert_eq!(color.with_alpha(0.5).r, 1);
        assert_eq!(color.with_alpha(0.5).g, 2);
        assert_eq!(color.with_alpha(0.5).b, 3);
    }

    #[test]
    fn converts_to_u32_rgba() {
        let color = Rgba {
            r: 0x01,
            g: 0x02,
            b: 0x03,
            a: 0x04,
        };
        assert_eq!(color.to_u32_rgba(), 0x01020304);
    }

    #[test]
    fn tokyo_night_sample_parses() {
        let text = r##"
            background = "#1a1b26"
            foreground = "#a9b1d6"
            accent = "#7aa2f7"
            muted = "#414868"
        "##;

        let palette = parse_colors_toml(text);
        assert_eq!(
            palette.background,
            Rgba::parse_hex("#1a1b26").unwrap()
        );
        assert_eq!(
            palette.foreground,
            Rgba::parse_hex("#a9b1d6").unwrap()
        );
        assert_eq!(palette.accent, Rgba::parse_hex("#7aa2f7").unwrap());
        assert_eq!(palette.muted, Rgba::parse_hex("#414868").unwrap());
        assert_eq!(palette.selection, Palette::default().selection);
        assert_eq!(palette.urgent, Palette::default().urgent);
    }

    #[test]
    fn invalid_colors_toml_returns_defaults() {
        assert_eq!(
            parse_colors_toml("not = [valid"),
            Palette::default()
        );
    }

    #[test]
    fn shell_alphas_are_partial_and_clamped() {
        let text = r##"
            [style]
            normal-fill-alpha = 0.5
            pressed-fill-alpha = 2.0
            selected-fill-alpha = -1.0
            normal-border-alpha = 0.25
        "##;

        let alphas = parse_shell_toml_alphas(text);
        assert_eq!(alphas.normal_fill, 0.5);
        assert_eq!(alphas.pressed_fill, 1.0);
        assert_eq!(alphas.selected_fill, 0.0);
        assert_eq!(alphas.normal_border, 0.25);
    }

    #[test]
    fn shell_alphas_missing_style_returns_defaults() {
        assert_eq!(
            parse_shell_toml_alphas("[other]\nnormal-fill-alpha = 0.5\n"),
            Alphas::default()
        );
        assert_eq!(
            parse_shell_toml_alphas("not = [valid"),
            Alphas::default()
        );
    }

    fn temp_theme_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "duodeck-theme-{}-{}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn watcher_stays_quiet_until_the_files_change() {
        let dir = temp_theme_dir("quiet");
        fs::write(dir.join("colors.toml"), "accent = \"#ff0000\"\n").unwrap();
        let mut watcher = ThemeWatcher::new(dir.clone());

        assert_eq!(watcher.poll(), None);
        assert_eq!(watcher.poll(), None);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn watcher_reloads_after_a_colors_change() {
        let dir = temp_theme_dir("colors");
        fs::write(dir.join("colors.toml"), "accent = \"#ff0000\"\n").unwrap();
        let mut watcher = ThemeWatcher::new(dir.clone());
        assert_eq!(watcher.poll(), None);

        fs::write(dir.join("colors.toml"), "accent = \"#00ff00\"\n").unwrap();
        let theme = watcher.poll().expect("theme change");
        assert_eq!(theme.accent, Rgba::parse_hex("#00ff00").unwrap());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn watcher_reloads_after_a_shell_alpha_change() {
        let dir = temp_theme_dir("shell");
        fs::write(dir.join("colors.toml"), "foreground = \"#ffffff\"\n").unwrap();
        let mut watcher = ThemeWatcher::new(dir.clone());
        assert_eq!(watcher.poll(), None);

        fs::write(
            dir.join("shell.toml"),
            "[style]\nnormal-fill-alpha = 0.5\n",
        )
        .unwrap();
        let theme = watcher.poll().expect("theme change");
        assert_eq!(theme.key_fill.a, 128);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn watcher_reports_each_change_once() {
        let dir = temp_theme_dir("once");
        let mut watcher = ThemeWatcher::new(dir.clone());

        fs::write(dir.join("colors.toml"), "accent = \"#123456\"\n").unwrap();
        assert!(watcher.poll().is_some());
        assert_eq!(watcher.poll(), None);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn watcher_notices_theme_files_appearing() {
        let dir = temp_theme_dir("appear");
        let mut watcher = ThemeWatcher::new(dir.clone());
        assert_eq!(watcher.poll(), None);

        fs::write(dir.join("colors.toml"), "accent = \"#abcdef\"\n").unwrap();
        let theme = watcher.poll().expect("theme change");
        assert_eq!(theme.accent, Rgba::parse_hex("#abcdef").unwrap());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_theme_from_reads_the_given_directory() {
        let dir = temp_theme_dir("load");
        fs::write(dir.join("colors.toml"), "accent = \"#112233\"\n").unwrap();
        fs::write(
            dir.join("shell.toml"),
            "[style]\npressed-fill-alpha = 0.75\n",
        )
        .unwrap();

        let theme = load_theme_from(&dir);
        assert_eq!(theme.accent, Rgba::parse_hex("#112233").unwrap());
        assert_eq!(theme.key_fill_pressed.a, 191);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn theme_is_built_from_palette_and_alphas() {
        let palette = Palette::default();
        let alphas = Alphas::default();
        let theme = Theme::from_palette(&palette, &alphas);

        assert_eq!(theme.panel_bg, palette.background.with_alpha(1.0));
        assert_eq!(theme.key_fill, palette.foreground.with_alpha(alphas.normal_fill));
        assert_eq!(
            theme.key_fill_pressed,
            palette.foreground.with_alpha(alphas.pressed_fill)
        );
        assert_eq!(
            theme.key_border,
            palette.foreground.with_alpha(alphas.normal_border)
        );
        assert_eq!(
            theme.key_toggled,
            palette.accent.with_alpha(alphas.pressed_fill)
        );
        assert_eq!(
            theme.key_toggled_border,
            palette.accent.with_alpha(alphas.pressed_fill)
        );
        assert_eq!(theme.text, palette.foreground);
        assert_eq!(theme.text_dim, palette.muted);
        assert_eq!(theme.accent, palette.accent);
        assert_eq!(
            theme.candidate_highlight,
            palette.accent.with_alpha(alphas.selected_fill)
        );
    }
}
