// SPDX-License-Identifier: GPL-3.0-or-later

use crate::layout::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeckView {
    Keys,
    Pad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StripItem {
    Menu,
    Esc,
    Tab,
    CtrlC,
    CtrlD,
    CtrlL,
    CtrlR,
    Workspace(u8),
    Tile,
    Display,
    Bluetooth,
    Wifi,
    Volume,
    Battery,
}

impl StripItem {
    pub fn label(self) -> &'static str {
        match self {
            StripItem::Menu => "\u{f2d2}",
            StripItem::Esc => "Esc",
            StripItem::Tab => "Tab",
            StripItem::CtrlC => "^C",
            StripItem::CtrlD => "^D",
            StripItem::CtrlL => "^L",
            StripItem::CtrlR => "^R",
            StripItem::Workspace(1) => "1",
            StripItem::Workspace(2) => "2",
            StripItem::Workspace(3) => "3",
            StripItem::Workspace(4) => "4",
            StripItem::Workspace(5) => "5",
            StripItem::Workspace(6) => "6",
            StripItem::Workspace(7) => "7",
            StripItem::Workspace(8) => "8",
            StripItem::Workspace(9) => "9",
            StripItem::Workspace(_) => "?",
            StripItem::Tile => "tile",
            StripItem::Display => "\u{f0379}",
            StripItem::Bluetooth => "\u{f00af}",
            StripItem::Wifi => "\u{f05a9}",
            StripItem::Volume => "\u{f057e}",
            StripItem::Battery => "\u{f0079}",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoundButton {
    Mic,
    Settings,
    Keyboard,
    Close,
    /// Top-right button in the keys view: switches to the pad view.
    ToPad,
}

impl RoundButton {
    pub fn label(self) -> &'static str {
        match self {
            RoundButton::Mic => "\u{f036c}",
            RoundButton::Settings => "\u{f0493}",
            RoundButton::Keyboard => "\u{f030c}",
            RoundButton::Close => "\u{f0156}",
            RoundButton::ToPad => "\u{f07f8}",
        }
    }
}

/// Hint line at the bottom of the trackpad surface.
pub fn deck_hint(view: DeckView) -> &'static str {
    match view {
        DeckView::Keys => "tap: click \u{00b7} two fingers scroll",
        DeckView::Pad => "tap: click 2F: scr 3F: r-click",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tile {
    Terminal,
    Bot,
    Plus,
}

impl Tile {
    pub fn label(self) -> &'static str {
        match self {
            Tile::Terminal => "\u{f018d}",
            Tile::Bot => "\u{f06a9}",
            Tile::Plus => "+",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeckLayout {
    pub view: DeckView,
    pub width: f32,
    pub height: f32,
    pub strip: Rect,
    pub strip_items: Vec<(StripItem, Rect)>,
    pub keys: Option<Rect>,
    pub pad: Rect,
    pub rounds: Vec<(RoundButton, Rect)>,
    pub tiles: Vec<(Tile, Rect)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeckHit {
    Strip(StripItem),
    StripEmpty,
    Keys,
    Pad,
    Round(RoundButton),
    Tile(Tile),
    None,
}

fn centered_square(cx: f32, cy: f32, d: f32) -> Rect {
    Rect {
        x: cx - d / 2.0,
        y: cy - d / 2.0,
        w: d,
        h: d,
    }
}

pub fn deck_layout(width: f32, height: f32, view: DeckView) -> DeckLayout {
    deck_layout_with_tile(width, height, view, None)
}

/// `tile_width` sizes the workspace-layout button to its label; it is clamped
/// so the button can never reach the status icons on the right.
pub fn deck_layout_with_tile(
    width: f32,
    height: f32,
    view: DeckView,
    tile_width: Option<f32>,
) -> DeckLayout {
    let w = width;
    let h = height;
    let strip = Rect {
        x: 0.0,
        y: 0.0104 * h,
        w,
        h: 0.0833 * h,
    };

    let mut strip_items: Vec<(StripItem, Rect)> = Vec::new();

    match view {
        DeckView::Keys => {
            let gap = 0.009 * w;
            let mut x = 0.0098 * w;
            let spec: [(StripItem, f32); 7] = [
                (StripItem::Menu, 0.084 * w),
                (StripItem::Esc, 0.103 * w),
                (StripItem::Tab, 0.084 * w),
                (StripItem::CtrlC, 0.084 * w),
                (StripItem::CtrlD, 0.084 * w),
                (StripItem::CtrlL, 0.084 * w),
                (StripItem::CtrlR, 0.084 * w),
            ];
            for (item, iw) in spec {
                strip_items.push((
                    item,
                    Rect {
                        x,
                        y: strip.y,
                        w: iw,
                        h: strip.h,
                    },
                ));
                x += iw + gap;
            }

            let keys = Rect {
                x: 0.0,
                y: 0.1146 * h,
                w,
                h: (0.6615 - 0.1146) * h,
            };
            let pad = Rect {
                x: 0.1445 * w,
                y: 0.680 * h,
                w: (0.8525 - 0.1445) * w,
                h: (0.979 - 0.680) * h,
            };

            let d = 0.1146 * h;
            let rounds = vec![
                (
                    RoundButton::Mic,
                    centered_square(0.0732 * w, 0.7487 * h, d),
                ),
                (
                    RoundButton::Settings,
                    centered_square(0.0732 * w, 0.9115 * h, d),
                ),
                (
                    RoundButton::Close,
                    centered_square(0.9248 * w, 0.9115 * h, d),
                ),
                (
                    RoundButton::ToPad,
                    centered_square(0.9395 * w, strip.y + strip.h / 2.0, strip.h),
                ),
            ];

            DeckLayout {
                view,
                width: w,
                height: h,
                strip,
                strip_items,
                keys: Some(keys),
                pad,
                rounds,
                tiles: Vec::new(),
            }
        }
        DeckView::Pad => {
            strip_items.push((
                StripItem::Menu,
                Rect {
                    x: 0.0078 * w,
                    y: strip.y,
                    w: 0.0703 * w,
                    h: strip.h,
                },
            ));
            strip_items.push((
                StripItem::Esc,
                Rect {
                    x: 0.0859 * w,
                    y: strip.y,
                    w: 0.086 * w,
                    h: strip.h,
                },
            ));

            for i in 0..5u8 {
                let x = 0.1875 * w + (i as f32) * 0.0635 * w;
                strip_items.push((
                    StripItem::Workspace(i + 1),
                    Rect {
                        x,
                        y: strip.y,
                        w: 0.0586 * w,
                        h: strip.h,
                    },
                ));
            }

            let tile_max = (0.6768 - 0.508 - 0.01) * w;
            strip_items.push((
                StripItem::Tile,
                Rect {
                    x: 0.508 * w,
                    y: strip.y,
                    w: tile_width.unwrap_or(0.0898 * w).clamp(0.0, tile_max),
                    h: strip.h,
                },
            ));

            let icons: [StripItem; 5] = [
                StripItem::Display,
                StripItem::Bluetooth,
                StripItem::Wifi,
                StripItem::Volume,
                StripItem::Battery,
            ];
            for (i, item) in icons.iter().enumerate() {
                let x = 0.6768 * w + (i as f32) * 0.0635 * w;
                strip_items.push((
                    *item,
                    Rect {
                        x,
                        y: strip.y,
                        w: 0.0586 * w,
                        h: strip.h,
                    },
                ));
            }

            let pad = Rect {
                x: 0.1211 * w,
                y: 0.1042 * h,
                w: (0.8789 - 0.1211) * w,
                h: (0.8542 - 0.1042) * h,
            };

            let d = 0.1146 * h;
            let rounds = vec![
                (
                    RoundButton::Mic,
                    centered_square(0.0732 * w, 0.7487 * h, d),
                ),
                (
                    RoundButton::Settings,
                    centered_square(0.0732 * w, 0.9115 * h, d),
                ),
                (
                    RoundButton::Keyboard,
                    centered_square(0.9248 * w, 0.7487 * h, d),
                ),
                (
                    RoundButton::Close,
                    centered_square(0.9248 * w, 0.9115 * h, d),
                ),
            ];

            let tw = 0.0996 * w;
            let th = 0.1146 * h;
            let ty = 0.8698 * h;
            let tiles = vec![
                (
                    Tile::Terminal,
                    Rect {
                        x: 0.3398 * w,
                        y: ty,
                        w: tw,
                        h: th,
                    },
                ),
                (
                    Tile::Bot,
                    Rect {
                        x: 0.4502 * w,
                        y: ty,
                        w: tw,
                        h: th,
                    },
                ),
                (
                    Tile::Plus,
                    Rect {
                        x: 0.5605 * w,
                        y: ty,
                        w: tw,
                        h: th,
                    },
                ),
            ];

            DeckLayout {
                view,
                width: w,
                height: h,
                strip,
                strip_items,
                keys: None,
                pad,
                rounds,
                tiles,
            }
        }
    }
}

pub fn deck_hit(l: &DeckLayout, x: f32, y: f32) -> DeckHit {
    for (btn, r) in &l.rounds {
        if r.contains(x, y) {
            return DeckHit::Round(*btn);
        }
    }
    for (tile, r) in &l.tiles {
        if r.contains(x, y) {
            return DeckHit::Tile(*tile);
        }
    }
    for (item, r) in &l.strip_items {
        if r.contains(x, y) {
            return DeckHit::Strip(*item);
        }
    }
    if l.strip.contains(x, y) {
        return DeckHit::StripEmpty;
    }
    if let Some(keys) = &l.keys {
        if keys.contains(x, y) {
            return DeckHit::Keys;
        }
    }
    if l.pad.contains(x, y) {
        return DeckHit::Pad;
    }
    DeckHit::None
}

pub fn key_row_height(l: &DeckLayout) -> Option<f32> {
    l.keys.map(|k| k.h / 4.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() <= 0.5
    }

    fn round(l: &DeckLayout, b: RoundButton) -> Rect {
        l.rounds.iter().find(|(x, _)| *x == b).unwrap().1
    }

    fn tile(l: &DeckLayout, t: Tile) -> Rect {
        l.tiles.iter().find(|(x, _)| *x == t).unwrap().1
    }

    #[test]
    fn keys_view_geometry() {
        let l = deck_layout(800.0, 600.0, DeckView::Keys);

        assert!(approx(l.strip.y, 6.24), "strip.y = {}", l.strip.y);
        assert!(approx(l.strip.h, 49.98), "strip.h = {}", l.strip.h);

        assert_eq!(l.strip_items.len(), 7);
        assert!(approx(l.strip_items[0].1.x, 7.84));
        assert_eq!(l.strip_items[0].0, StripItem::Menu);

        let keys = l.keys.expect("keys must be Some");
        assert!(approx(keys.y, 68.76), "keys.y = {}", keys.y);
        assert!(approx(keys.h, 328.14), "keys.h = {}", keys.h);
        assert!(approx(key_row_height(&l).unwrap(), 82.0));

        assert!(approx(l.pad.x, 115.6), "pad.x = {}", l.pad.x);
        assert!(approx(l.pad.w, 566.4), "pad.w = {}", l.pad.w);

        let close = round(&l, RoundButton::Close);
        assert!(approx(close.x + close.w / 2.0, 739.84));
        assert!(approx(close.y + close.h / 2.0, 546.9));
        assert!(approx(close.w, 68.76));

        assert!(l.tiles.is_empty());
    }

    #[test]
    fn keys_and_pad_rounds_line_up() {
        let keys = deck_layout(800.0, 600.0, DeckView::Keys);
        let pad = deck_layout(800.0, 600.0, DeckView::Pad);
        for btn in [
            RoundButton::Mic,
            RoundButton::Settings,
            RoundButton::Close,
        ] {
            let k = round(&keys, btn);
            let p = round(&pad, btn);
            assert!(approx(k.x, p.x), "{btn:?} x {} vs {}", k.x, p.x);
            assert!(approx(k.y, p.y), "{btn:?} y {} vs {}", k.y, p.y);
            assert!(approx(k.w, p.w), "{btn:?} width {} vs {}", k.w, p.w);
            assert!(approx(k.h, p.h), "{btn:?} height {} vs {}", k.h, p.h);
        }
    }

    #[test]
    fn pad_view_geometry() {
        let l = deck_layout(800.0, 600.0, DeckView::Pad);

        // 2 (Menu, Esc) + 5 (workspaces) + 1 (Tile) + 5 (icons) = 13
        assert_eq!(l.strip_items.len(), 13);

        let w3 = l
            .strip_items
            .iter()
            .find(|(it, _)| *it == StripItem::Workspace(3))
            .unwrap()
            .1;
        // Per spec: 0.1875*800 + 2*0.0635*800 = 251.6
        assert!(approx(w3.x, 251.6), "Workspace(3).x = {}", w3.x);

        assert!(approx(l.pad.y, 62.5), "pad.y = {}", l.pad.y);
        assert!(approx(l.pad.h, 450.0), "pad.h = {}", l.pad.h);

        assert_eq!(l.tiles.len(), 3);
        assert!(approx(tile(&l, Tile::Bot).x, 360.16));

        assert!(l.keys.is_none());
        assert!(key_row_height(&l).is_none());
    }

    #[test]
    fn deck_hit_behaviour() {
        let kl = deck_layout(800.0, 600.0, DeckView::Keys);

        assert_eq!(deck_hit(&kl, 400.0, 200.0), DeckHit::Keys);
        assert_eq!(deck_hit(&kl, 400.0, 500.0), DeckHit::Pad);

        let mic = round(&kl, RoundButton::Mic);
        assert_eq!(
            deck_hit(&kl, mic.x + mic.w / 2.0, mic.y + mic.h / 2.0),
            DeckHit::Round(RoundButton::Mic)
        );

        assert_eq!(deck_hit(&kl, 30.0, 30.0), DeckHit::Strip(StripItem::Menu));
        assert_eq!(deck_hit(&kl, 790.0, 30.0), DeckHit::StripEmpty);

        let pl = deck_layout(800.0, 600.0, DeckView::Pad);
        assert_eq!(deck_hit(&pl, 400.0, 300.0), DeckHit::Pad);

        let plus = tile(&pl, Tile::Plus);
        assert_eq!(
            deck_hit(&pl, plus.x + plus.w / 2.0, plus.y + plus.h / 2.0),
            DeckHit::Tile(Tile::Plus)
        );

        assert_eq!(deck_hit(&pl, 5.0, 300.0), DeckHit::None);
    }

    #[test]
    fn keys_view_hides_the_keyboard_round_and_puts_a_close_at_top_right() {
        let l = deck_layout(800.0, 600.0, DeckView::Keys);

        assert!(
            l.rounds.iter().all(|(b, _)| *b != RoundButton::Keyboard),
            "keys view must not show the keyboard round"
        );

        let to_pad = round(&l, RoundButton::ToPad);
        assert!(
            to_pad.x + to_pad.w > 760.0,
            "top-right close should hug the right edge, x={}",
            to_pad.x
        );
        assert!(to_pad.y < 60.0, "top-right close should sit in the strip");
    }

    #[test]
    fn pad_view_puts_the_keyboard_button_above_close() {
        let l = deck_layout(800.0, 600.0, DeckView::Pad);
        let kbd = round(&l, RoundButton::Keyboard);
        let close = round(&l, RoundButton::Close);

        assert!(
            kbd.y + kbd.h <= close.y + 0.5,
            "keyboard bottom {} should end before close y {}",
            kbd.y + kbd.h,
            close.y
        );
        assert!(approx(kbd.x, close.x), "both buttons share the right column");
    }

    #[test]
    fn pad_strip_has_five_status_icons_right_aligned() {
        let l = deck_layout(800.0, 600.0, DeckView::Pad);
        let status_items = l
            .strip_items
            .iter()
            .filter(|(it, _)| {
                matches!(
                    it,
                    StripItem::Display
                        | StripItem::Bluetooth
                        | StripItem::Wifi
                        | StripItem::Volume
                        | StripItem::Battery
                )
            })
            .count();
        assert_eq!(status_items, 5, "Display..Battery, no Link/Proxy icon");

        let battery = l
            .strip_items
            .iter()
            .find(|(it, _)| *it == StripItem::Battery)
            .expect("battery icon")
            .1;
        assert!(
            battery.x + battery.w > 775.0,
            "status icons stay right aligned, battery right {}",
            battery.x + battery.w
        );
    }

    #[test]
    fn to_pad_button_uses_the_trackpad_glyph() {
        // Nerd Fonts 3.5.1 `nf-md-trackpad` (U+F07F8), the closest trackpad
        // glyph the Omarchy icon fonts ship (Lucide is not in Nerd Fonts).
        assert_eq!(RoundButton::ToPad.label(), "\u{f07f8}");
    }

    #[test]
    fn tile_button_width_follows_its_label() {
        let tile = |l: &DeckLayout| {
            l.strip_items
                .iter()
                .find(|(it, _)| *it == StripItem::Tile)
                .unwrap()
                .1
        };
        let icon_x = |l: &DeckLayout| {
            l.strip_items
                .iter()
                .find(|(it, _)| *it == StripItem::Display)
                .unwrap()
                .1
                .x
        };

        let narrow = deck_layout_with_tile(800.0, 600.0, DeckView::Pad, Some(60.0));
        let wide = deck_layout_with_tile(800.0, 600.0, DeckView::Pad, Some(120.0));
        assert!(approx(tile(&narrow).w, 60.0));
        assert!(approx(tile(&wide).w, 120.0));
        assert!(approx(icon_x(&narrow), icon_x(&wide)));

        let huge = deck_layout_with_tile(800.0, 600.0, DeckView::Pad, Some(1000.0));
        assert!(
            tile(&huge).x + tile(&huge).w <= icon_x(&huge) - 0.005 * 800.0,
            "tile button must stop before the status icons"
        );
    }

    #[test]
    fn pad_hint_uses_the_short_form() {
        assert_eq!(deck_hint(DeckView::Pad), "tap: click 2F: scr 3F: r-click");
    }

    #[test]
    fn rounds_do_not_overlap_pad() {
        fn overlaps(a: Rect, b: Rect) -> bool {
            a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
        }

        for view in [DeckView::Keys, DeckView::Pad] {
            let l = deck_layout(800.0, 600.0, view);
            for (btn, rect) in &l.rounds {
                assert!(
                    !overlaps(*rect, l.pad),
                    "view {view:?}: {btn:?} covers the pad"
                );
            }
        }
    }
}
