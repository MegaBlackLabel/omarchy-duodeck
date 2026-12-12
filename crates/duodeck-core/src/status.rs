// SPDX-License-Identifier: GPL-3.0-or-later

//! Pure parsing + icon mapping for a handheld's status icons.
//!
//! No I/O, no process spawning: callers gather the raw text and hand it in.
use crate::bar::BarIcon;


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wifi {
    Unknown,
    Off,
    Disconnected,
    /// Connected holds the SSID.
    Connected(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bluetooth {
    pub powered: bool,
    pub connected: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume {
    pub percent: u32,
    pub muted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspaceLayout {
    /// Hyprland calls it dwindle; Omarchy's UI calls it tiling.
    Tiling,
    Floating,
    Scrolling,
}

impl WorkspaceLayout {
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "dwindle" | "tiling" => Some(WorkspaceLayout::Tiling),
            "floating" => Some(WorkspaceLayout::Floating),
            "scrolling" => Some(WorkspaceLayout::Scrolling),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            WorkspaceLayout::Tiling => "tiling",
            WorkspaceLayout::Floating => "floating",
            WorkspaceLayout::Scrolling => "scrolling",
        }
    }

    /// Same cycle as `omarchy-hyprland-workspace-layout-toggle next`.
    pub fn next(self) -> Self {
        match self {
            WorkspaceLayout::Tiling => WorkspaceLayout::Floating,
            WorkspaceLayout::Floating => WorkspaceLayout::Scrolling,
            WorkspaceLayout::Scrolling => WorkspaceLayout::Tiling,
        }
    }

    /// Nerd Font stand-ins for the Lucide icons the owner picked:
    /// layout-grid (md-view_grid), app-window (md-application_outline),
    /// columns-2 (fa-columns). Lucide itself is not in Nerd Fonts.
    pub fn icon(self) -> &'static str {
        match self {
            WorkspaceLayout::Tiling => "\u{f0570}",
            WorkspaceLayout::Floating => "\u{f0614}",
            WorkspaceLayout::Scrolling => "\u{f0db}",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ImeMode {
    #[default]
    English,
    Japanese,
}

impl ImeMode {
    /// `fcitx5-remote` with no arguments prints 0 (closed), 1 (inactive) or
    /// 2 (active). Only active means the Japanese IME is converting.
    pub fn parse_fcitx5_state(text: &str) -> Self {
        match text.trim() {
            "2" => ImeMode::Japanese,
            _ => ImeMode::English,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ImeMode::Japanese => "\u{3042}",
            ImeMode::English => "en",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            ImeMode::Japanese => ImeMode::English,
            ImeMode::English => ImeMode::Japanese,
        }
    }
}

/// The status watcher runs a full poll (nmcli, bluetoothctl, wpctl, ...)
/// only on every Nth cycle; battery and bar icons refresh every cycle from
/// sysfs and a file read. Each full poll spawns ~8 processes (~300 ms CPU),
/// so the cheap cycles keep idle cost near zero without stale icons.
pub const FULL_POLL_EVERY: u64 = 4;

pub fn is_full_poll(cycle: u64) -> bool {
    cycle % FULL_POLL_EVERY == 0
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Status {
    /// Bar widget ids mirrored into the pad strip, rightmost six.
    pub bar: Vec<String>,
    pub battery: Option<Battery>,
    pub wifi: Option<Wifi>,
    pub bluetooth: Option<Bluetooth>,
    pub volume: Option<Volume>,
    pub layout: Option<WorkspaceLayout>,
    pub ime: ImeMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Dim,
    Accent,
    Warn,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IconView {
    pub kind: BarIcon,
    pub sub: Option<String>,
    pub tone: Tone,
}

/// capacity: contents of /sys/class/power_supply/<bat>/capacity (e.g. "21\n");
/// status: contents of .../status ("Charging", "Discharging", "Full",
/// "Not charging", "Unknown").
///
/// Returns None when capacity does not parse as an integer. Percent is clamped
/// to 100. charging = status.trim() equals "Charging" (case-insensitive).
pub fn parse_battery(capacity: &str, status: &str) -> Option<Battery> {
    let raw: i64 = capacity.trim().parse().ok()?;
    let percent = raw.clamp(0, 100) as u8;
    let charging = status.trim().eq_ignore_ascii_case("Charging");
    Some(Battery { percent, charging })
}

/// Splits a `nmcli -t` line into (type, state, rest), honouring `\:` and `\\`
/// escapes. Returns None when the line has fewer than two unescaped colons.
fn split_nmcli_line(line: &str) -> Option<(String, String, String)> {
    let mut cols = [0usize; 2];
    let mut found = 0usize;
    let mut escaped = false;

    for (i, c) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            ':' => {
                if found < 2 {
                    cols[found] = i;
                    found += 1;
                }
                if found == 2 {
                    break;
                }
            }
            _ => {}
        }
    }

    if found < 2 {
        return None;
    }

    let ty = line[..cols[0]].to_string();
    let state = line[cols[0] + 1..cols[1]].to_string();
    let rest = line[cols[1] + 1..].to_string();
    Some((ty, state, rest))
}

/// Unescapes the two sequences nmcli emits: `\:` -> `:` and `\\` -> `\`.
fn unescape_nmcli(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// radio: output of `nmcli radio wifi` ("enabled"/"disabled");
/// dev: output of `nmcli -t -f TYPE,STATE,CONNECTION dev`, lines like
/// "wifi:connected:MBL-WIFI", "wifi:disconnected:", "wifi-p2p:disconnected:",
/// "loopback:connected (externally):lo", "ethernet:unmanaged:".
///
/// radio.trim() == "disabled" -> Wifi::Off. Otherwise the first line whose
/// first field is exactly "wifi" decides: state "connected" ->
/// Connected(ssid) (empty ssid -> Disconnected), anything else ->
/// Disconnected. No wifi line -> Wifi::Unknown.
pub fn parse_wifi(radio: &str, dev: &str) -> Wifi {
    if radio.trim() == "disabled" {
        return Wifi::Off;
    }

    for line in dev.lines() {
        let (ty, state, rest) = match split_nmcli_line(line) {
            Some(v) => v,
            None => continue,
        };
        if ty != "wifi" {
            continue;
        }
        if state.trim() == "connected" {
            let ssid = unescape_nmcli(rest.trim_end());
            if ssid.is_empty() {
                return Wifi::Disconnected;
            }
            return Wifi::Connected(ssid);
        }
        return Wifi::Disconnected;
    }

    Wifi::Unknown
}

/// show: output of `bluetoothctl show` (contains a line like "\tPowered: yes");
/// devices: output of `bluetoothctl devices Connected` (one line per connected
/// device, each starting with "Device ").
///
/// powered = a trimmed line starting with "Powered:" whose value is "yes".
/// connected = number of lines starting with "Device ".
/// Returns None if show has no "Powered:" line (no controller).
pub fn parse_bluetooth(show: &str, devices: &str) -> Option<Bluetooth> {
    let mut saw_powered = false;
    let mut powered = false;

    for line in show.lines() {
        let trimmed = line.trim();
        if let Some(value) = trimmed.strip_prefix("Powered:") {
            saw_powered = true;
            powered = value.trim() == "yes";
        }
    }

    if !saw_powered {
        return None;
    }

    let connected = devices
        .lines()
        .filter(|l| l.starts_with("Device "))
        .count() as u32;

    Some(Bluetooth { powered, connected })
}

/// text: output of `wpctl get-volume @DEFAULT_AUDIO_SINK@`, e.g. "Volume: 0.50"
/// or "Volume: 0.35 [MUTED]". percent = round(value * 100) as u32 (values above
/// 1.0 allowed, e.g. 1.20 -> 120). None if no "Volume:" number is found; other
/// lines (e.g. warnings) before it are ignored.
pub fn parse_volume(text: &str) -> Option<Volume> {
    for line in text.lines() {
        let trimmed = line.trim_start();
        let rest = match trimmed.strip_prefix("Volume:") {
            Some(r) => r,
            None => continue,
        };

        let muted = rest.contains("[MUTED]");

        let number: String = rest
            .chars()
            .skip_while(|c| !(c.is_ascii_digit() || *c == '.' || *c == '-'))
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();

        let value: f64 = number.parse().ok()?;
        if !value.is_finite() || value < 0.0 {
            return None;
        }
        let percent = (value * 100.0).round() as u32;
        return Some(Volume { percent, muted });
    }

    None
}


impl Status {
    /// Icon for a mirrored Omarchy bar widget. Battery, network, Bluetooth
    /// and audio pick a kind from the live reading; every other widget uses
    /// the static table in `crate::bar`.
    pub fn icon(&self, id: &str) -> IconView {
        fn view(kind: BarIcon, sub: Option<String>, tone: Tone) -> IconView {
            IconView { kind, sub, tone }
        }

        match id {
            "omarchy.monitor" => view(BarIcon::Monitor, None, Tone::Normal),

            "omarchy.power" => match self.battery {
                None => view(BarIcon::BatteryLow, None, Tone::Dim),
                Some(b) => {
                    let tone = if b.charging {
                        Tone::Accent
                    } else if b.percent <= 15 {
                        Tone::Warn
                    } else {
                        Tone::Normal
                    };
                    view(
                        BarIcon::battery(b.percent, b.charging),
                        Some(format!("{}%", b.percent)),
                        tone,
                    )
                }
            },

            "omarchy.network" => match &self.wifi {
                Some(Wifi::Connected(_)) => view(BarIcon::Wifi, None, Tone::Normal),
                Some(Wifi::Disconnected) => view(BarIcon::WifiOff, None, Tone::Dim),
                Some(Wifi::Off) => view(BarIcon::WifiOff, None, Tone::Dim),
                Some(Wifi::Unknown) | None => view(BarIcon::Wifi, None, Tone::Dim),
            },

            "omarchy.bluetooth" => match self.bluetooth {
                None => view(BarIcon::BluetoothOff, None, Tone::Dim),
                Some(bt) => {
                    if !bt.powered {
                        view(BarIcon::BluetoothOff, None, Tone::Dim)
                    } else if bt.connected == 0 {
                        view(BarIcon::Bluetooth, None, Tone::Normal)
                    } else {
                        view(BarIcon::Bluetooth, Some(bt.connected.to_string()), Tone::Accent)
                    }
                }
            },

            "omarchy.audio" => match self.volume {
                None => view(BarIcon::VolumeX, None, Tone::Dim),
                Some(v) if v.muted => {
                    view(BarIcon::VolumeX, Some("mute".to_string()), Tone::Dim)
                }
                Some(v) if v.percent == 0 => {
                    view(BarIcon::VolumeX, Some("0%".to_string()), Tone::Dim)
                }
                Some(v) if v.percent < 34 => {
                    view(BarIcon::Volume1, Some(format!("{}%", v.percent)), Tone::Normal)
                }
                Some(v) => view(BarIcon::Volume2, Some(format!("{}%", v.percent)), Tone::Normal),
            },

            other => view(
                crate::bar::icon_kind(other),
                crate::bar::sub_label(other, self.battery.map(|b| (b.percent, b.charging))),
                Tone::Normal,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    
    #[test]
    fn status_picks_icon_kinds_from_live_state() {
        let st = Status::default();
        assert_eq!(st.icon("omarchy.monitor").kind, BarIcon::Monitor);
        assert_eq!(st.icon("omarchy.agents").kind, BarIcon::Bot);
        assert_eq!(st.icon("omarchy.network").kind, BarIcon::Wifi);
        assert_eq!(st.icon("omarchy.network").tone, Tone::Dim);

        let wifi_off = Status {
            wifi: Some(Wifi::Disconnected),
            ..Default::default()
        };
        assert_eq!(wifi_off.icon("omarchy.network").kind, BarIcon::WifiOff);

        let batt = Status {
            battery: Some(Battery {
                percent: 39,
                charging: true,
            }),
            ..Default::default()
        };
        let b = batt.icon("omarchy.power");
        assert_eq!(b.kind, BarIcon::BatteryCharging);
        assert_eq!(b.tone, Tone::Accent);
        assert_eq!(b.sub.as_deref(), Some("39%"));

        let low = Status {
            battery: Some(Battery {
                percent: 10,
                charging: false,
            }),
            ..Default::default()
        };
        assert_eq!(low.icon("omarchy.power").kind, BarIcon::BatteryWarning);
        assert_eq!(low.icon("omarchy.power").tone, Tone::Warn);

        let mid = Status {
            battery: Some(Battery {
                percent: 39,
                charging: false,
            }),
            ..Default::default()
        };
        assert_eq!(mid.icon("omarchy.power").kind, BarIcon::BatteryLow);

        let full = Status {
            battery: Some(Battery {
                percent: 90,
                charging: false,
            }),
            ..Default::default()
        };
        assert_eq!(full.icon("omarchy.power").kind, BarIcon::BatteryFull);

        let bt_on = Status {
            bluetooth: Some(Bluetooth {
                powered: true,
                connected: 0,
            }),
            ..Default::default()
        };
        assert_eq!(bt_on.icon("omarchy.bluetooth").kind, BarIcon::Bluetooth);
        assert_eq!(st.icon("omarchy.bluetooth").kind, BarIcon::BluetoothOff);

        let vol = Status {
            volume: Some(Volume {
                percent: 65,
                muted: false,
            }),
            ..Default::default()
        };
        assert_eq!(vol.icon("omarchy.audio").kind, BarIcon::Volume2);
        let vol_low = Status {
            volume: Some(Volume {
                percent: 20,
                muted: false,
            }),
            ..Default::default()
        };
        assert_eq!(vol_low.icon("omarchy.audio").kind, BarIcon::Volume1);
        let vol_muted = Status {
            volume: Some(Volume {
                percent: 65,
                muted: true,
            }),
            ..Default::default()
        };
        assert_eq!(vol_muted.icon("omarchy.audio").kind, BarIcon::VolumeX);
    }

    #[test]
    fn full_poll_every_fourth_cycle() {
        assert!(is_full_poll(0));
        assert!(!is_full_poll(1));
        assert!(!is_full_poll(2));
        assert!(!is_full_poll(3));
        assert!(is_full_poll(4));
        assert!(!is_full_poll(5));
        assert!(is_full_poll(8));
    }

#[test]
    fn battery_parsing() {
        let b = parse_battery("21\n", "Charging\n").unwrap();
        assert_eq!(
            b,
            Battery {
                percent: 21,
                charging: true
            }
        );

        let b = parse_battery("100", "Full").unwrap();
        assert_eq!(
            b,
            Battery {
                percent: 100,
                charging: false
            }
        );

        assert!(parse_battery("abc", "x").is_none());

        let b = parse_battery("150", "Discharging").unwrap();
        assert_eq!(
            b,
            Battery {
                percent: 100,
                charging: false
            }
        );
    }

    #[test]
    fn wifi_parsing() {
        assert_eq!(
            parse_wifi(
                "enabled\n",
                "wifi:connected:MBL-WIFI\nloopback:connected (externally):lo\n"
            ),
            Wifi::Connected("MBL-WIFI".to_string())
        );

        assert_eq!(
            parse_wifi("enabled\n", r"wifi:connected:My\:Net"),
            Wifi::Connected("My:Net".to_string())
        );

        assert_eq!(
            parse_wifi("enabled\n", "wifi-p2p:disconnected:\n"),
            Wifi::Unknown
        );

        assert_eq!(
            parse_wifi("enabled\n", "wifi:disconnected:\n"),
            Wifi::Disconnected
        );

        assert_eq!(parse_wifi("disabled\n", "wifi:connected:Net\n"), Wifi::Off);

        // Empty SSID on a connected line counts as disconnected.
        assert_eq!(
            parse_wifi("enabled\n", "wifi:connected:\n"),
            Wifi::Disconnected
        );
    }

    #[test]
    fn bluetooth_parsing() {
        let show = "Controller 00:03:7F:73:19:51 (public)\n\tPowered: yes\n";
        let devices = "Device AA:BB:CC:DD:EE:FF Headset\n";
        let bt = parse_bluetooth(show, devices).unwrap();
        assert_eq!(
            bt,
            Bluetooth {
                powered: true,
                connected: 1
            }
        );

        let show = "Controller 00:03:7F:73:19:51 (public)\n\tPowered: no\n";
        let bt = parse_bluetooth(show, "").unwrap();
        assert_eq!(
            bt,
            Bluetooth {
                powered: false,
                connected: 0
            }
        );

        assert!(parse_bluetooth("", "").is_none());
    }

    #[test]
    fn volume_parsing() {
        let v = parse_volume("Volume: 0.50\n").unwrap();
        assert_eq!(
            v,
            Volume {
                percent: 50,
                muted: false
            }
        );

        let v = parse_volume("W 19:52 warn\nVolume: 0.35 [MUTED]\n").unwrap();
        assert_eq!(
            v,
            Volume {
                percent: 35,
                muted: true
            }
        );

        let v = parse_volume("Volume: 1.20").unwrap();
        assert_eq!(
            v,
            Volume {
                percent: 120,
                muted: false
            }
        );

        assert!(parse_volume("garbage").is_none());
    }

    #[test]
    fn battery_icons() {
        let status = Status {
            battery: Some(Battery {
                percent: 21,
                charging: true,
            }),
            ..Default::default()
        };
        let icon = status.icon("omarchy.power");
        assert_eq!(icon.kind, BarIcon::BatteryCharging);
        assert_eq!(icon.sub, Some("21%".to_string()));
        assert_eq!(icon.tone, Tone::Accent);

        let status = Status {
            battery: Some(Battery {
                percent: 12,
                charging: false,
            }),
            ..Default::default()
        };
        let icon = status.icon("omarchy.power");
        assert_eq!(icon.kind, BarIcon::BatteryWarning);
        assert_eq!(icon.sub, Some("12%".to_string()));
        assert_eq!(icon.tone, Tone::Warn);

        let status = Status {
            battery: Some(Battery {
                percent: 100,
                charging: false,
            }),
            ..Default::default()
        };
        let icon = status.icon("omarchy.power");
        assert_eq!(icon.kind, BarIcon::BatteryFull);
        assert_eq!(icon.sub, Some("100%".to_string()));
        assert_eq!(icon.tone, Tone::Normal);

        // Unknown battery.
        let icon = Status::default().icon("omarchy.power");
        assert_eq!(icon.kind, BarIcon::BatteryLow);
        assert_eq!(icon.sub, None);
        assert_eq!(icon.tone, Tone::Dim);
    }

    #[test]
    fn volume_icon() {
        let status = Status {
            volume: Some(Volume {
                percent: 50,
                muted: false,
            }),
            ..Default::default()
        };
        let icon = status.icon("omarchy.audio");
        assert_eq!(icon.kind, BarIcon::Volume2);
        assert_eq!(icon.sub, Some("50%".to_string()));
        assert_eq!(icon.tone, Tone::Normal);
    }

    #[test]
    fn bluetooth_icon() {
        let status = Status {
            bluetooth: Some(Bluetooth {
                powered: true,
                connected: 2,
            }),
            ..Default::default()
        };
        let icon = status.icon("omarchy.bluetooth");
        assert_eq!(icon.kind, BarIcon::Bluetooth);
        assert_eq!(icon.sub, Some("2".to_string()));
        assert_eq!(icon.tone, Tone::Accent);
    }

    #[test]
    fn workspace_layout_parses_labels_and_cycles() {
        assert_eq!(WorkspaceLayout::parse("dwindle"), Some(WorkspaceLayout::Tiling));
        assert_eq!(WorkspaceLayout::parse("tiling\n"), Some(WorkspaceLayout::Tiling));
        assert_eq!(
            WorkspaceLayout::parse("floating"),
            Some(WorkspaceLayout::Floating)
        );
        assert_eq!(
            WorkspaceLayout::parse("scrolling"),
            Some(WorkspaceLayout::Scrolling)
        );
        assert_eq!(WorkspaceLayout::parse("nope"), None);

        assert_eq!(WorkspaceLayout::Tiling.label(), "tiling");
        assert_eq!(WorkspaceLayout::Floating.label(), "floating");
        assert_eq!(WorkspaceLayout::Scrolling.label(), "scrolling");

        assert_eq!(WorkspaceLayout::Tiling.next(), WorkspaceLayout::Floating);
        assert_eq!(WorkspaceLayout::Floating.next(), WorkspaceLayout::Scrolling);
        assert_eq!(WorkspaceLayout::Scrolling.next(), WorkspaceLayout::Tiling);

        assert_eq!(Status::default().layout, None);
    }

    #[test]
    fn ime_mode_follows_fcitx5_state() {
        assert_eq!(
            ImeMode::parse_fcitx5_state("2\n"),
            ImeMode::Japanese
        );
        assert_eq!(ImeMode::parse_fcitx5_state("1"), ImeMode::English);
        assert_eq!(ImeMode::parse_fcitx5_state("0"), ImeMode::English);
        assert_eq!(ImeMode::parse_fcitx5_state("junk"), ImeMode::English);

        assert_eq!(ImeMode::Japanese.label(), "\u{3042}"); // あ
        assert_eq!(ImeMode::English.label(), "en");
        assert_eq!(ImeMode::English.toggle(), ImeMode::Japanese);
        assert_eq!(ImeMode::Japanese.toggle(), ImeMode::English);
        assert_eq!(Status::default().ime, ImeMode::English);
    }

    #[test]
    fn workspace_layout_icons() {
        assert_eq!(WorkspaceLayout::Tiling.icon(), "\u{f0570}");
        assert_eq!(WorkspaceLayout::Floating.icon(), "\u{f0614}");
        assert_eq!(WorkspaceLayout::Scrolling.icon(), "\u{f0db}");
    }

    #[test]
    fn unknown_widgets_fall_back_to_the_settings_icon() {
        let icon = Status::default().icon("omarchy.weather");
        assert_eq!(icon.kind, BarIcon::Settings);
        assert_eq!(icon.sub, None);
        assert_eq!(icon.tone, Tone::Normal);

        let agents = Status::default().icon("omarchy.agents");
        assert_eq!(agents.kind, BarIcon::Bot);
    }
}
