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
    Close,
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

/// Bottom-centre tiles: one per pinned app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tile {
    App(usize),
}

impl Tile {
    pub fn label(self) -> &'static str {
        match self {
            Tile::App(_) => "",
        }
    }
}


#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeckOptions {
    /// Width of the workspace-layout button; it follows its label.
    pub tile_width: Option<f32>,
    /// Bar widgets mirrored into the strip's right end.
    pub bar_icons: usize,
    /// Pinned apps shown as tiles.
    pub pinned: usize,
}

impl Default for DeckOptions {
    fn default() -> Self {
        Self {
            tile_width: None,
            bar_icons: 0,
            pinned: 0,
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
    /// Keys/Pad mode tabs `(keys tab, pad tab)`: at the strip's right end
    /// in the keys view, above the Close round in the pad view.
    pub mode_tabs: (Rect, Rect),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeckHit {
    Strip(StripItem),
    StripEmpty,
    Bar(usize),
    Keys,
    Pad,
    Round(RoundButton),
    ModeTab(DeckView),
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
            ];

            // Mode tabs hug the strip's right end: two strip-height
            // squares, pad tab where the old ToPad round sat.
            let tab_gap = 0.006 * w;
            let pad_tab = centered_square(0.9395 * w, strip.y + strip.h / 2.0, strip.h);
            let keys_tab = Rect {
                x: pad_tab.x - tab_gap - strip.h,
                y: strip.y,
                w: strip.h,
                h: strip.h,
            };
            let mode_tabs = (keys_tab, pad_tab);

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
                mode_tabs,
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
                    RoundButton::Close,
                    centered_square(0.9248 * w, 0.9115 * h, d),
                ),
            ];

            // Mode tabs sit in the right column where the keyboard round
            // used to be. They must clear the pad's right edge, so they
            // shrink below strip height when the margin is tight.
            let tab_gap = 0.006 * w;
            let avail = 0.9894 * w - (pad.x + pad.w);
            let side = strip.h.min(((avail - tab_gap) / 2.0).max(28.0));
            let pad_tab = Rect {
                x: 0.9894 * w - side,
                y: 0.7487 * h - side / 2.0,
                w: side,
                h: side,
            };
            let keys_tab = Rect {
                x: pad_tab.x - tab_gap - side,
                y: pad_tab.y,
                w: side,
                h: side,
            };
            let mode_tabs = (keys_tab, pad_tab);

            // Bottom-centre row: pinned apps, centred as a group.
            let pinned = options.pinned.min(MAX_PINNED);
            let tw = 0.0996 * w;
            let th = 0.1146 * h;
            let ty = 0.8698 * h;
            let tg = 0.0108 * w;
            let count = pinned;
            let total = count as f32 * tw + count.saturating_sub(1) as f32 * tg;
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
                mode_tabs,
            }
        }
    }
}

pub fn deck_hit(l: &DeckLayout, x: f32, y: f32) -> DeckHit {
    if l.mode_tabs.0.contains(x, y) {
        return DeckHit::ModeTab(DeckView::Keys);
    }
    if l.mode_tabs.1.contains(x, y) {
        return DeckHit::ModeTab(DeckView::Pad);
    }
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

/// Rects for the factory-reset confirmation alert drawn over the pad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResetAlertRects {
    pub panel: Rect,
    pub cancel: Rect,
    pub confirm: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetHit {
    Cancel,
    Confirm,
}

/// Text-block height (panel top to just above the button row) for the
/// factory-reset alert at the given body font size: title zone (58),
/// 3 description lines, 14 gap, 4 warning lines, at a 1.35 line step.
pub fn reset_alert_text_h(body_size: f32) -> f32 {
    58.0 + body_size * 1.35 * 7.0 + 14.0
}

pub fn reset_alert_rects(window: Rect, text_h: f32) -> ResetAlertRects {
    let pw = (window.w * 0.8).min(560.0);
    let gap = (0.012 * window.w).max(8.0);
    let bh = (window.h * 0.09).max(52.0);
    let ph = (text_h + gap * 2.0 + bh).min(window.h * 0.92);
    let panel = Rect {
        x: window.x + (window.w - pw) / 2.0,
        y: window.y + (window.h - ph) / 2.0,
        w: pw,
        h: ph,
    };
    let bw = (pw - gap * 3.0) / 2.0;
    let by = panel.y + panel.h - gap - bh;
    ResetAlertRects {
        panel,
        cancel: Rect {
            x: panel.x + gap,
            y: by,
            w: bw,
            h: bh,
        },
        confirm: Rect {
            x: panel.x + gap * 2.0 + bw,
            y: by,
            w: bw,
            h: bh,
        },
    }
}

pub fn reset_alert_hit(r: &ResetAlertRects, x: f32, y: f32) -> Option<ResetHit> {
    if r.confirm.contains(x, y) {
        Some(ResetHit::Confirm)
    } else if r.cancel.contains(x, y) {
        Some(ResetHit::Cancel)
    } else {
        None
    }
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

    fn opts(pinned: usize, bar_icons: usize) -> DeckOptions {
        DeckOptions {
            pinned,
            bar_icons,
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

        // No pins: no tiles.
        assert!(l.tiles.is_empty());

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

        assert!(pl.tiles.is_empty());

        assert_eq!(deck_hit(&pl, 5.0, 300.0), DeckHit::None);
    }

    #[test]
    fn six_bar_icons_fit_between_the_tile_button_and_the_edge() {
        let l = deck_layout_opts(800.0, 600.0, DeckView::Pad, &opts(0, 6));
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
        let l = deck_layout_opts(800.0, 600.0, DeckView::Pad, &opts(0, 6));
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
        let l = deck_layout_opts(800.0, 600.0, DeckView::Pad, &opts(0, 6));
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
        let l = deck_layout_opts(800.0, 600.0, DeckView::Pad, &opts(3, 0));
        assert_eq!(l.tiles.len(), 3);
        assert_eq!(l.tiles[0].0, Tile::App(0));
        assert_eq!(l.tiles[2].0, Tile::App(2));

        let first = l.tiles.first().unwrap().1;
        let last = l.tiles.last().unwrap().1;
        assert!(approx(first.x + (last.x + last.w - first.x) / 2.0, 400.0));

        let first_tile = l.tiles.first().unwrap().1;
        assert_eq!(
            deck_hit(&l, first_tile.x + first_tile.w / 2.0, first_tile.y + first_tile.h / 2.0),
            DeckHit::Tile(Tile::App(0))
        );
    }


    #[test]
    fn keys_view_mode_tabs_sit_at_the_strip_right() {
        let l = deck_layout(800.0, 600.0, DeckView::Keys);
        assert!(
            l.rounds.iter().all(|(b, _)| matches!(
                b,
                RoundButton::Mic | RoundButton::Settings | RoundButton::Close
            )),
            "keys view rounds are Mic/Settings/Close only (mode switch is the tabs)"
        );
        let (keys_tab, pad_tab) = l.mode_tabs;
        assert!(
            pad_tab.x + pad_tab.w > 760.0,
            "tabs should hug the right edge, x={}",
            pad_tab.x
        );
        assert!(pad_tab.y < 60.0, "tabs should sit in the strip");
        assert!(approx(keys_tab.w, pad_tab.w));
        assert!(approx(keys_tab.h, pad_tab.h));
        assert!(
            keys_tab.x + keys_tab.w <= pad_tab.x + 0.5,
            "keys tab sits left of pad tab"
        );
    }

    #[test]
    fn pad_view_mode_tabs_sit_above_close() {
        let l = deck_layout(800.0, 600.0, DeckView::Pad);
        let (keys_tab, pad_tab) = l.mode_tabs;
        let close = round(&l, RoundButton::Close);

        assert!(
            pad_tab.y + pad_tab.h <= close.y + 0.5,
            "tabs bottom {} should end before close y {}",
            pad_tab.y + pad_tab.h,
            close.y
        );
        assert!(
            keys_tab.x >= l.pad.x + l.pad.w - 0.5,
            "keys tab {} must clear the pad (right edge {})",
            keys_tab.x,
            l.pad.x + l.pad.w
        );
        assert!(
            pad_tab.x + pad_tab.w <= 0.9894 * 800.0 + 0.5,
            "tabs must hug the right edge inside the window"
        );
    }

    #[test]
    fn mode_tabs_hit_in_both_views() {
        for view in [DeckView::Keys, DeckView::Pad] {
            let l = deck_layout(800.0, 600.0, view);
            let (keys_tab, pad_tab) = l.mode_tabs;
            assert_eq!(
                deck_hit(&l, keys_tab.x + keys_tab.w / 2.0, keys_tab.y + keys_tab.h / 2.0),
                DeckHit::ModeTab(DeckView::Keys),
                "{view:?} keys tab center",
            );
            assert_eq!(
                deck_hit(&l, pad_tab.x + pad_tab.w / 2.0, pad_tab.y + pad_tab.h / 2.0),
                DeckHit::ModeTab(DeckView::Pad),
                "{view:?} pad tab center",
            );
        }
    }

    #[test]
    fn reset_alert_rects_size_to_content_in_the_window() {
        let win = Rect {
            x: 0.0,
            y: 0.0,
            w: 800.0,
            h: 600.0,
        };
        let text_h = reset_alert_text_h(22.4);
        let r = reset_alert_rects(win, text_h);

        assert!(approx(r.panel.x + r.panel.w / 2.0, win.x + win.w / 2.0));
        assert!(approx(r.panel.y + r.panel.h / 2.0, win.y + win.h / 2.0));
        assert!(r.panel.x >= win.x && r.panel.y >= win.y);
        assert!(r.panel.x + r.panel.w <= win.x + win.w + 0.5);
        assert!(r.panel.y + r.panel.h <= win.y + win.h + 0.5);
        assert!(r.panel.h >= text_h + r.cancel.h);
        assert!(r.cancel.y >= r.panel.y + text_h - 0.5);

        for b in [r.cancel, r.confirm] {
            assert!(b.x >= r.panel.x && b.y >= r.panel.y);
            assert!(b.x + b.w <= r.panel.x + r.panel.w + 0.5);
            assert!(b.y + b.h <= r.panel.y + r.panel.h + 0.5);
        }
        assert!(r.cancel.x + r.cancel.w <= r.confirm.x + 0.5);
        assert!(approx(r.cancel.w, r.confirm.w));
        assert!(approx(r.cancel.h, r.confirm.h));

        assert_eq!(
            reset_alert_hit(&r, r.cancel.x + r.cancel.w / 2.0, r.cancel.y + r.cancel.h / 2.0),
            Some(ResetHit::Cancel)
        );
        assert_eq!(
            reset_alert_hit(&r, r.confirm.x + r.confirm.w / 2.0, r.confirm.y + r.confirm.h / 2.0),
            Some(ResetHit::Confirm)
        );
        assert_eq!(reset_alert_hit(&r, win.x + 4.0, win.y + 4.0), None);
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
                ..opts(0, 6)
            },
        );
        let wide = deck_layout_opts(
            800.0,
            600.0,
            DeckView::Pad,
            &DeckOptions {
                tile_width: Some(80.0),
                ..opts(0, 6)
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
                ..opts(0, 6)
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
