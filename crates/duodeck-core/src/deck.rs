// SPDX-License-Identifier: GPL-3.0-or-later

use crate::apps::MAX_PINNED;
use crate::bar::MAX_ICONS;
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

    /// Optical horizontal correction in ems (fractions of the rendered
    /// glyph size). The gear and keyboard Nerd Font glyphs draw their ink
    /// right of the advance-box center, so they shift slightly left.
    pub fn optical_dx_em(self) -> f32 {
        match self {
            RoundButton::Settings => -0.10,
            RoundButton::Keyboard => -0.12,
            _ => 0.0,
        }
    }
}

/// What the deck's Close button concluded after checking notifications
/// and panels. `DismissedNotification` means a card was already dismissed
/// by the synchronous IPC attempt that precedes the decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseOutcome {
    DismissedNotification,
    EscapePanel,
    CloseWindow,
}

/// Decide the Close button's outcome. A successful notification dismissal
/// wins; otherwise an open panel is dismissed with Escape; with nothing
/// up the focused window closes.
pub fn close_outcome(notification_dismissed: bool, panel_open: bool) -> CloseOutcome {
    if notification_dismissed {
        CloseOutcome::DismissedNotification
    } else if panel_open {
        CloseOutcome::EscapePanel
    } else {
        CloseOutcome::CloseWindow
    }
}

/// Parse the synchronous `notifications dismissOne` reply: the shell
/// answers "ok" when a card was dismissed, "none" when none were up.
/// (Layer presence cannot be used: QS maps the notifications surface
/// on every monitor even when empty.)
pub fn dismiss_succeeded(reply: &str) -> bool {
    reply.trim() == "ok"
}

/// Hint line at the bottom of the trackpad surface.
pub fn deck_hint(view: DeckView) -> &'static str {
    match view {
        DeckView::Keys => "tap: click \u{00b7} two fingers scroll",
        DeckView::Pad => "tap: click 2F: scr 3F: r-click",
    }
}

/// Bottom-centre tiles: one per pinned app, then the picker opener (or the
/// check that closes the picker).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tile {
    App(usize),
    Plus,
    Check,
}

impl Tile {
    pub fn label(self) -> &'static str {
        match self {
            Tile::App(_) => "",
            Tile::Plus => "+",
            Tile::Check => "\u{2713}",
        }
    }
}

/// How many app rows fit per picker page (two columns wide).
pub const APP_ROWS_PER_PAGE: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeckOptions {
    /// Width of the workspace-layout button; it follows its label.
    pub tile_width: Option<f32>,
    /// Bar widgets mirrored into the strip's right end.
    pub bar_icons: usize,
    /// Pinned apps shown as tiles.
    pub pinned: usize,
    /// The app picker replaces the trackpad surface.
    pub picker: bool,
    /// Apps on the current picker page (drives how many rows exist).
    pub app_rows: usize,
    /// More than one page of apps.
    pub pager: bool,
}

impl Default for DeckOptions {
    fn default() -> Self {
        Self {
            tile_width: None,
            bar_icons: 0,
            pinned: 0,
            picker: false,
            app_rows: 0,
            pager: false,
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
    /// Mirrored bar widgets, `(index into the bar list, rect)`. Drawing only.
    pub bar_icons: Vec<(usize, Rect)>,
    /// Hit areas for the mirrored widgets: the gaps between them are filled so
    /// a fingertip landing between two icons still hits the nearer one.
    pub bar_hits: Vec<(usize, Rect)>,
    pub keys: Option<Rect>,
    pub pad: Rect,
    pub rounds: Vec<(RoundButton, Rect)>,
    pub tiles: Vec<(Tile, Rect)>,
    /// Unpin badges over the pinned tiles, `(pinned index, rect)`.
    pub unpins: Vec<(usize, Rect)>,
    /// Picker rows, `(index on the page, rect)`.
    pub app_rows: Vec<(usize, Rect)>,
    /// Pin buttons inside the picker rows.
    pub app_pins: Vec<(usize, Rect)>,
    /// Previous/next page buttons below the picker grid.
    pub pager: Option<(Rect, Rect)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeckHit {
    Strip(StripItem),
    StripEmpty,
    Bar(usize),
    Keys,
    Pad,
    Round(RoundButton),
    Tile(Tile),
    Unpin(usize),
    App(usize),
    AppPin(usize),
    PagePrev,
    PageNext,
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
    deck_layout_opts(width, height, view, &DeckOptions::default())
}

pub fn deck_layout_opts(
    width: f32,
    height: f32,
    view: DeckView,
    options: &DeckOptions,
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
    let mut bar_icons: Vec<(usize, Rect)> = Vec::new();
    let mut bar_hits: Vec<(usize, Rect)> = Vec::new();
    let mut tiles: Vec<(Tile, Rect)> = Vec::new();
    let mut unpins: Vec<(usize, Rect)> = Vec::new();
    let mut app_rows: Vec<(usize, Rect)> = Vec::new();
    let mut app_pins: Vec<(usize, Rect)> = Vec::new();
    let mut pager: Option<(Rect, Rect)> = None;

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
                bar_icons,
                bar_hits,
                keys: Some(keys),
                pad,
                rounds,
                tiles,
                unpins,
                app_rows,
                app_pins,
                pager,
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

            let tile_max = (0.62 - 0.508 - 0.01) * w;
            strip_items.push((
                StripItem::Tile,
                Rect {
                    x: 0.508 * w,
                    y: strip.y,
                    w: options.tile_width.unwrap_or(0.0898 * w).clamp(0.0, tile_max),
                    h: strip.h,
                },
            ));

            // Mirrored bar widgets, right-aligned so a sixth icon only makes
            // every slot narrower.
            let icons = options.bar_icons.min(MAX_ICONS);
            if icons > 0 {
                let start = 0.62 * w;
                let end = 0.9894 * w;
                let icon_gap = 0.0049 * w;
                let icon_w = (end - start - (icons as f32 - 1.0) * icon_gap) / icons as f32;
                for i in 0..icons {
                    let x = start + i as f32 * (icon_w + icon_gap);
                    // Square cells at full strip height, centered in the
                    // slot (hits below keep the full slot so taps never
                    // miss). With six icons the squares overlap their
                    // neighbours slightly; same-fill cells merge into one
                    // bar, and the glyph+sub column fits inside.
                    let side = strip.h;
                    bar_icons.push((
                        i,
                        Rect {
                            x: x + (icon_w - side) / 2.0,
                            y: strip.y + (strip.h - side) / 2.0,
                            w: side,
                            h: side,
                        },
                    ));
                    // Fill half of each neighbouring gap: adjacent hit areas
                    // meet at the gap's midpoint, so no tap lands on nothing.
                    let left = if i == 0 { x } else { x - icon_gap / 2.0 };
                    let right = if i + 1 == icons {
                        x + icon_w
                    } else {
                        x + icon_w + icon_gap / 2.0
                    };
                    bar_hits.push((
                        i,
                        Rect {
                            x: left,
                            y: strip.y,
                            w: right - left,
                            h: strip.h,
                        },
                    ));
                }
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

            // Bottom-centre row: pinned apps, then + (picker closed) or ✓
            // (picker open); centred as a group.
            let pinned = options.pinned.min(MAX_PINNED);
            let tw = 0.0996 * w;
            let th = 0.1146 * h;
            let ty = 0.8698 * h;
            let tg = 0.0108 * w;
            let count = pinned + 1;
            let total = count as f32 * tw + (count as f32 - 1.0) * tg;
            let x0 = (w - total) / 2.0;
            for i in 0..pinned {
                tiles.push((
                    Tile::App(i),
                    Rect {
                        x: x0 + i as f32 * (tw + tg),
                        y: ty,
                        w: tw,
                        h: th,
                    },
                ));
            }
            let action = if options.picker { Tile::Check } else { Tile::Plus };
            tiles.push((
                action,
                Rect {
                    x: x0 + pinned as f32 * (tw + tg),
                    y: ty,
                    w: tw,
                    h: th,
                },
            ));

            if options.picker {
                let badge = 0.026 * w;
                for (index, (_, rect)) in tiles.iter().enumerate().take(pinned) {
                    unpins.push((
                        index,
                        Rect {
                            x: rect.x + rect.w - badge,
                            y: rect.y,
                            w: badge,
                            h: badge,
                        },
                    ));
                }
            }

            if options.picker && options.app_rows > 0 {
                let rows = options.app_rows.min(APP_ROWS_PER_PAGE);
                let margin = 0.012 * w;
                let gx = pad.x + margin;
                let gw = pad.w - 2.0 * margin;
                let pager_h = if options.pager { 0.075 * h } else { 0.0 };
                let gy = pad.y + 0.014 * h;
                let gh = pad.h - 0.014 * h - pager_h - 0.012 * h;
                let col_gap = 0.012 * w;
                let col_w = (gw - col_gap) / 2.0;
                let row_gap = 0.008 * h;
                let row_h =
                    ((gh - (rows as f32 - 1.0) * row_gap) / rows as f32).min(0.105 * h);
                let used = rows as f32 * row_h + (rows as f32 - 1.0) * row_gap;
                let y0 = gy + (gh - used) / 2.0;
                for row in 0..rows {
                    for col in 0..2 {
                        let index = row * 2 + col;
                        let x = gx + col as f32 * (col_w + col_gap);
                        let rect = Rect {
                            x,
                            y: y0 + row as f32 * (row_h + row_gap),
                            w: col_w,
                            h: row_h,
                        };
                        app_rows.push((index, rect));
                        app_pins.push((
                            index,
                            Rect {
                                x: rect.x + rect.w - 0.05 * w,
                                y: rect.y,
                                w: 0.05 * w,
                                h: rect.h,
                            },
                        ));
                    }
                }
                if options.pager {
                    let ph = 0.05 * h;
                    let pw = 0.12 * w;
                    let py = y0 + used + 0.008 * h;
                    pager = Some((
                        Rect {
                            x: w / 2.0 - pw - 0.01 * w,
                            y: py,
                            w: pw,
                            h: ph,
                        },
                        Rect {
                            x: w / 2.0 + 0.01 * w,
                            y: py,
                            w: pw,
                            h: ph,
                        },
                    ));
                }
            }

            DeckLayout {
                view,
                width: w,
                height: h,
                strip,
                strip_items,
                bar_icons,
                bar_hits,
                keys: None,
                pad,
                rounds,
                tiles,
                unpins,
                app_rows,
                app_pins,
                pager,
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
    for (index, r) in &l.bar_hits {
        if r.contains(x, y) {
            return DeckHit::Bar(*index);
        }
    }
    for (index, r) in &l.unpins {
        if r.contains(x, y) {
            return DeckHit::Unpin(*index);
        }
    }
    for (tile, r) in &l.tiles {
        if r.contains(x, y) {
            return DeckHit::Tile(*tile);
        }
    }
    for (index, r) in &l.app_pins {
        if r.contains(x, y) {
            return DeckHit::AppPin(*index);
        }
    }
    for (index, r) in &l.app_rows {
        if r.contains(x, y) {
            return DeckHit::App(*index);
        }
    }
    if let Some((prev, next)) = &l.pager {
        if prev.contains(x, y) {
            return DeckHit::PagePrev;
        }
        if next.contains(x, y) {
            return DeckHit::PageNext;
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

    fn opts(pinned: usize, picker: bool, bar_icons: usize, app_rows: usize) -> DeckOptions {
        DeckOptions {
            pinned,
            picker,
            bar_icons,
            app_rows,
            ..DeckOptions::default()
        }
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
        assert!(l.bar_icons.is_empty());
        assert!(l.app_rows.is_empty());
    }

    #[test]
    fn round_button_optical_offsets() {
        // Measured on device: gear/keyboard ink sits ~0.10-0.12em right of
        // center inside these Nerd Font glyphs; the rest are centered.
        let near = |a: f32, b: f32| (a - b).abs() < 0.005;
        assert!(near(RoundButton::Settings.optical_dx_em(), -0.10));
        assert!(near(RoundButton::Keyboard.optical_dx_em(), -0.12));
        assert!(near(RoundButton::Mic.optical_dx_em(), 0.0));
        assert!(near(RoundButton::Close.optical_dx_em(), 0.0));
        assert!(near(RoundButton::ToPad.optical_dx_em(), 0.0));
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

        // Menu, Esc, 5 workspaces, Tile; no bar icons by default.
        assert_eq!(l.strip_items.len(), 8);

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

        // No pins: just the picker opener, centred on its own.
        assert_eq!(l.tiles.len(), 1);
        let plus = tile(&l, Tile::Plus);
        assert!(approx(plus.x + plus.w / 2.0, 400.0));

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
    fn six_bar_icons_fit_between_the_tile_button_and_the_edge() {
        let l = deck_layout_opts(800.0, 600.0, DeckView::Pad, &opts(0, false, 6, 0));
        assert_eq!(l.bar_icons.len(), 6);

        let tile = l
            .strip_items
            .iter()
            .find(|(it, _)| *it == StripItem::Tile)
            .unwrap()
            .1;
        let first = l.bar_icons.first().unwrap().1;
        let last = l.bar_icons.last().unwrap().1;
        assert!(
            first.x >= tile.x + tile.w - 0.5,
            "first icon {} must clear the tile button {}",
            first.x,
            tile.x + tile.w
        );
        assert!(last.x + last.w <= 800.0, "cells stay on the deck");
        for (_, rect) in &l.bar_icons {
            assert!(rect.w >= 30.0, "six slots stay tappable: {}", rect.w);
            assert!(approx(rect.h, rect.w), "bar cells are square");
        }
        for pair in l.bar_icons.windows(2) {
            // Cells are full-height squares and may overlap their
            // neighbours horizontally; centers must still increase.
            assert!(pair[0].1.x + pair[0].1.w / 2.0 < pair[1].1.x + pair[1].1.w / 2.0);
        }

        let hit = l.bar_icons[3].1;
        assert_eq!(
            deck_hit(&l, hit.x + hit.w / 2.0, hit.y + hit.h / 2.0),
            DeckHit::Bar(3)
        );
    }

    #[test]
    fn bar_icon_cells_are_square() {
        let l = deck_layout_opts(800.0, 600.0, DeckView::Pad, &opts(0, false, 6, 0));
        assert_eq!(l.bar_icons.len(), 6);
        for (_, r) in &l.bar_icons {
            assert!(approx(r.w, r.h), "bar cell {}x{} not square", r.w, r.h);
            assert!(r.y + r.h <= 0.0104 * 600.0 + 0.0833 * 600.0 + 0.01);
        }
        // Six across: neighboring squares at most touch, never overlap
        // by more than a hair.
        for pair in l.bar_icons.windows(2) {
            let pitch = (pair[1].1.x + pair[1].1.w / 2.0)
                - (pair[0].1.x + pair[0].1.w / 2.0);
            assert!(pitch >= pair[0].1.w - 1.0, "pitch {} vs cell {}", pitch, pair[0].1.w);
        }
    }

    #[test]
    fn bar_icon_hits_fill_the_gap_between_icons() {
        let l = deck_layout_opts(800.0, 600.0, DeckView::Pad, &opts(0, false, 6, 0));
        let mut checked = 0;
        for pair in l.bar_icons.windows(2) {
            let (left_index, left_rect) = pair[0];
            let (right_index, right_rect) = pair[1];
            // Cells overlap horizontally now (full-height squares), so
            // measure the boundary between slot centers instead of the
            // visual gap.
            let gap = (right_rect.x + right_rect.w / 2.0)
                - (left_rect.x + left_rect.w / 2.0);
            checked += 1;
            let y = left_rect.y + left_rect.h / 2.0;
            let mid = left_rect.x + left_rect.w / 2.0 + gap / 2.0;
            assert!(
                matches!(deck_hit(&l, mid - 1.0, y), DeckHit::Bar(i) if i == left_index),
                "left of the {gap}px gap must hit icon {left_index}"
            );
            assert!(
                matches!(deck_hit(&l, mid + 1.0, y), DeckHit::Bar(i) if i == right_index),
                "right of the {gap}px gap must hit icon {right_index}"
            );
            assert!(
                matches!(deck_hit(&l, mid, y), DeckHit::Bar(i) if i == left_index || i == right_index),
                "a tap in the middle of the gap must hit one of its icons"
            );
            // The dead spot that used to swallow taps between two icons.
            assert_ne!(deck_hit(&l, mid, y), DeckHit::StripEmpty);
        }
        assert!(checked >= 5, "six icons have five gaps");
    }

    #[test]
    fn pinned_tiles_are_centred_and_ordered() {
        let l = deck_layout_opts(800.0, 600.0, DeckView::Pad, &opts(3, false, 0, 0));
        assert_eq!(l.tiles.len(), 4);
        assert_eq!(l.tiles[0].0, Tile::App(0));
        assert_eq!(l.tiles[2].0, Tile::App(2));
        assert_eq!(l.tiles[3].0, Tile::Plus);

        let first = l.tiles.first().unwrap().1;
        let last = l.tiles.last().unwrap().1;
        assert!(approx(first.x + (last.x + last.w - first.x) / 2.0, 400.0));

        let plus = l.tiles.last().unwrap().1;
        assert_eq!(
            deck_hit(&l, plus.x + plus.w / 2.0, plus.y + plus.h / 2.0),
            DeckHit::Tile(Tile::Plus)
        );
    }

    #[test]
    fn picker_swaps_the_opener_for_a_check_and_adds_unpin_badges() {
        let l = deck_layout_opts(800.0, 600.0, DeckView::Pad, &opts(2, true, 0, 6));
        assert_eq!(l.tiles.last().unwrap().0, Tile::Check);
        assert_eq!(l.unpins.len(), 2);

        for (index, badge) in &l.unpins {
            let t = tile(&l, Tile::App(*index));
            assert!(badge.x >= t.x && badge.x + badge.w <= t.x + t.w + 0.5);
            assert!(
                deck_hit(&l, badge.x + 2.0, badge.y + 2.0) == DeckHit::Unpin(*index),
                "the badge must win over its tile"
            );
        }
    }

    #[test]
    fn picker_rows_sit_inside_the_pad_in_two_columns() {
        let l = deck_layout_opts(800.0, 600.0, DeckView::Pad, &opts(1, true, 0, 6));
        assert_eq!(l.app_rows.len(), 12);
        for (index, rect) in &l.app_rows {
            assert!(l.pad.contains(rect.x, rect.y));
            assert!(rect.x + rect.w <= l.pad.x + l.pad.w + 0.5);
            assert!(rect.y + rect.h <= l.pad.y + l.pad.h + 0.5);
            // Left column on even indexes, right column on odd.
            assert_eq!(*index % 2 == 0, rect.x < 400.0);
        }
        // Rows must not collide with the pinned tile row.
        let lowest = l.app_rows.iter().map(|(_, r)| r.y + r.h).fold(0.0, f32::max);
        let highest_tile = l.tiles.iter().map(|(_, r)| r.y).fold(f32::MAX, f32::min);
        assert!(lowest <= highest_tile);

        let (index, pin) = l.app_pins[5];
        assert_eq!(index, 5);
        assert_eq!(
            deck_hit(&l, pin.x + pin.w / 2.0, pin.y + pin.h / 2.0),
            DeckHit::AppPin(5)
        );
        let (index, row) = l.app_rows[4];
        assert_eq!(index, 4);
        assert_eq!(
            deck_hit(&l, row.x + row.w / 3.0, row.y + row.h / 2.0),
            DeckHit::App(4)
        );
    }

    #[test]
    fn a_second_page_adds_prev_and_next() {
        let l = deck_layout_opts(
            800.0,
            600.0,
            DeckView::Pad,
            &DeckOptions {
                pager: true,
                ..opts(0, true, 0, 6)
            },
        );
        let (prev, next) = l.pager.expect("pager buttons");
        assert!(prev.x + prev.w <= next.x);
        assert!(prev.y >= l.app_rows.last().unwrap().1.y);
        assert!(prev.y + prev.h <= l.pad.y + l.pad.h + 0.5);
        assert_eq!(
            deck_hit(&l, next.x + next.w / 2.0, next.y + next.h / 2.0),
            DeckHit::PageNext
        );
        assert_eq!(
            deck_hit(&l, prev.x + prev.w / 2.0, prev.y + prev.h / 2.0),
            DeckHit::PagePrev
        );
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
        let icon_x = |l: &DeckLayout| l.bar_icons.first().unwrap().1.x;

        let narrow = deck_layout_opts(
            800.0,
            600.0,
            DeckView::Pad,
            &DeckOptions {
                tile_width: Some(60.0),
                ..opts(0, false, 6, 0)
            },
        );
        let wide = deck_layout_opts(
            800.0,
            600.0,
            DeckView::Pad,
            &DeckOptions {
                tile_width: Some(80.0),
                ..opts(0, false, 6, 0)
            },
        );
        assert!(approx(tile(&narrow).w, 60.0));
        assert!(approx(tile(&wide).w, 80.0));
        assert!(approx(icon_x(&narrow), icon_x(&wide)));

        let huge = deck_layout_opts(
            800.0,
            600.0,
            DeckView::Pad,
            &DeckOptions {
                tile_width: Some(1000.0),
                ..opts(0, false, 6, 0)
            },
        );
        assert!(
            tile(&huge).x + tile(&huge).w <= icon_x(&huge) - 0.5,
            "tile button must stop before the bar icons"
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

#[cfg(test)]
mod close_outcome_tests {
    use super::*;

    #[test]
    fn notification_dismissal_wins_over_panel() {
        assert_eq!(close_outcome(true, true), CloseOutcome::DismissedNotification);
        assert_eq!(
            close_outcome(true, false),
            CloseOutcome::DismissedNotification
        );
    }

    #[test]
    fn panel_escape_when_no_notification_dismissed() {
        assert_eq!(close_outcome(false, true), CloseOutcome::EscapePanel);
    }

    #[test]
    fn window_close_when_nothing_is_up() {
        assert_eq!(close_outcome(false, false), CloseOutcome::CloseWindow);
    }

    #[test]
    fn dismiss_reply_parses_ok_only() {
        assert!(dismiss_succeeded("ok\n"));
        assert!(!dismiss_succeeded("none"));
        assert!(!dismiss_succeeded(""));
    }
}
