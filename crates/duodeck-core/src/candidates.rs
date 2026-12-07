
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::layout::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarKind {
    Preedit,
    Candidate(usize),
    PrevPage,
    NextPage,
}

pub struct BarItem {
    pub kind: BarKind,
    pub rect: Rect,
}

pub fn layout_bar(
    width: f32,
    height: f32,
    preedit_visible: bool,
    n_candidates: usize,
    has_prev: bool,
    has_next: bool,
) -> Vec<BarItem> {
    let width = width.max(0.0);
    let height = height.max(0.0);
    let mut items = Vec::new();

    // Page arrows sit at the outer edges: ‹ on the left, › on the right.
    let mut x = 0.0;
    if has_prev {
        items.push(BarItem {
            kind: BarKind::PrevPage,
            rect: Rect {
                x,
                y: 0.0,
                w: PAGE_ARROW_W,
                h: height,
            },
        });
        x += PAGE_ARROW_W;
    }

    let preedit_width = if preedit_visible { width * 0.25 } else { 0.0 };
    if preedit_visible {
        items.push(BarItem {
            kind: BarKind::Preedit,
            rect: Rect {
                x,
                y: 0.0,
                w: preedit_width,
                h: height,
            },
        });
    }
    let candidates_start = x + preedit_width;

    let right_edge = width - if has_next { PAGE_ARROW_W } else { 0.0 };
    let visible_candidates = n_candidates.min(8);
    if visible_candidates > 0 {
        let available = (right_edge - candidates_start).max(0.0);
        let candidate_width = available / visible_candidates as f32;
        for index in 0..visible_candidates {
            items.push(BarItem {
                kind: BarKind::Candidate(index),
                rect: Rect {
                    x: candidates_start + index as f32 * candidate_width,
                    y: 0.0,
                    w: candidate_width,
                    h: height,
                },
            });
        }
    }

    if has_next {
        items.push(BarItem {
            kind: BarKind::NextPage,
            rect: Rect {
                x: right_edge,
                y: 0.0,
                w: PAGE_ARROW_W,
                h: height,
            },
        });
    }

    items
}

/// Finger tracking for the candidate bar: a touch highlights the cell under
/// it, motion moves the highlight, and only the lift selects. That makes a
/// slide across the bar safe (no candidate is committed by merely landing on
/// it) while a plain tap still selects the cell it lands on.
#[derive(Clone, Debug, Default)]
pub struct Slide {
    finger: Option<i64>,
    kind: Option<BarKind>,
}

impl Slide {
    /// Starts tracking; false when another finger already owns the bar.
    pub fn down(&mut self, finger: i64, kind: Option<BarKind>) -> bool {
        if self.finger.is_some() {
            return false;
        }
        self.finger = Some(finger);
        self.kind = kind;
        true
    }

    pub fn motion(&mut self, finger: i64, kind: Option<BarKind>) {
        if self.finger == Some(finger) {
            self.kind = kind;
        }
    }

    /// The cell the finger lifts on, if this finger owns the bar.
    pub fn up(&mut self, finger: i64) -> Option<BarKind> {
        if self.finger != Some(finger) {
            return None;
        }
        self.finger = None;
        self.kind.take()
    }

    pub fn cancel(&mut self) {
        self.finger = None;
        self.kind = None;
    }

    pub fn active_for(&self, finger: i64) -> bool {
        self.finger == Some(finger)
    }

    /// The cell to draw as pressed while the finger is down.
    pub fn hover(&self) -> Option<BarKind> {
        if self.finger.is_some() {
            self.kind
        } else {
            None
        }
    }
}

/// Width of the ‹ › page chips at the bar's outer edges.
pub const PAGE_ARROW_W: f32 = 56.0;

/// Smallest candidate font: below this the bar reads worse than a cut-off
/// label, so `fit_text` truncates instead.
pub const MIN_TEXT_PX: f32 = 9.0;

/// Shrinks `text` to fit `width` at most `base` px (JetBrains Mono advances
/// ~0.62 em), then truncates with `…` when even the minimum size overflows.
/// Long Mozc entries like "にほんご [ひらがな]" otherwise bleed into their
/// neighbours and make the cell a finger lands on ambiguous.
/// Monospace advance in em: ASCII in the deck's fonts is ~0.62 em, CJK is a
/// full em. Taking kana as 0.62 em was what let long candidates run into their
/// neighbours.
fn advance(c: char) -> f32 {
    if c.is_ascii() {
        0.62
    } else {
        1.0
    }
}

fn em_width(text: &str) -> f32 {
    text.chars().map(advance).sum::<f32>().max(0.62)
}

pub fn fit_text(base: f32, width: f32, text: &str) -> (f32, String) {
    let available = (width - 10.0).max(1.0);
    let ems = em_width(text);
    let base = base.max(MIN_TEXT_PX);
    let size = (available / ems).max(MIN_TEXT_PX).min(base);

    if ems <= available / size {
        return (size, text.to_string());
    }
    let budget = available / size;
    let mut out = String::new();
    let mut used = 0.0;
    for c in text.chars() {
        let a = advance(c);
        if used + a + 1.0 > budget {
            break;
        }
        used += a;
        out.push(c);
    }
    out.push('\u{2026}');
    (size, out)
}

pub fn hit(items: &[BarItem], x: f32, y: f32) -> Option<BarKind> {
    items
        .iter()
        .find(|item| item.rect.contains(x, y))
        .map(|item| item.kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) {
        assert!((a - b).abs() < 0.01, "{a} != {b}");
    }

    #[test]
    fn no_preedit_splits_candidates_evenly() {
        let items = layout_bar(300.0, 40.0, false, 3, false, false);

        assert_eq!(items.len(), 3);
        assert_eq!(items[0].kind, BarKind::Candidate(0));
        assert_eq!(items[1].kind, BarKind::Candidate(1));
        assert_eq!(items[2].kind, BarKind::Candidate(2));

        approx(items[0].rect.x, 0.0);
        approx(items[0].rect.w, 100.0);
        approx(items[1].rect.x, 100.0);
        approx(items[2].rect.x, 200.0);
        approx(items[2].rect.w, 100.0);
    }

    #[test]
    fn preedit_and_pages_reserve_space() {
        let items = layout_bar(400.0, 40.0, true, 4, true, true);

        assert_eq!(items.len(), 7);
        assert_eq!(items[0].kind, BarKind::PrevPage);
        approx(items[0].rect.x, 0.0);
        approx(items[0].rect.w, PAGE_ARROW_W);

        assert_eq!(items[1].kind, BarKind::Preedit);
        approx(items[1].rect.x, PAGE_ARROW_W);
        approx(items[1].rect.w, 100.0);

        assert_eq!(items[2].kind, BarKind::Candidate(0));
        approx(items[2].rect.x, PAGE_ARROW_W + 100.0);
        approx(items[2].rect.w, (400.0 - PAGE_ARROW_W * 2.0 - 100.0) / 4.0);

        assert_eq!(items[5].kind, BarKind::Candidate(3));
        assert_eq!(items[6].kind, BarKind::NextPage);
        approx(items[6].rect.x, 400.0 - PAGE_ARROW_W);
        approx(items[6].rect.w, PAGE_ARROW_W);
        assert!(items[5].rect.x + items[5].rect.w <= items[6].rect.x + 0.01);
    }

    #[test]
    fn only_first_eight_candidates_are_shown() {
        let items = layout_bar(800.0, 20.0, false, 12, false, false);

        assert_eq!(items.len(), 8);
        assert_eq!(items[0].kind, BarKind::Candidate(0));
        assert_eq!(items[7].kind, BarKind::Candidate(7));
    }

    #[test]
    fn a_tap_selects_on_lift_and_never_on_landing() {
        let mut slide = Slide::default();
        assert!(slide.down(7, Some(BarKind::Candidate(2))));
        assert_eq!(slide.hover(), Some(BarKind::Candidate(2)));
        assert_eq!(slide.up(7), Some(BarKind::Candidate(2)));
        assert_eq!(slide.hover(), None);
        assert_eq!(slide.up(7), None, "a second lift selects nothing");
    }

    #[test]
    fn sliding_moves_the_highlight_and_selects_the_last_cell() {
        let mut slide = Slide::default();
        assert!(slide.down(3, Some(BarKind::Candidate(0))));
        slide.motion(3, Some(BarKind::Candidate(1)));
        slide.motion(3, Some(BarKind::Candidate(4)));
        assert_eq!(slide.hover(), Some(BarKind::Candidate(4)));
        assert_eq!(slide.up(3), Some(BarKind::Candidate(4)));
    }

    #[test]
    fn another_finger_cannot_take_over_and_motion_outside_is_ignored() {
        let mut slide = Slide::default();
        assert!(slide.down(1, Some(BarKind::Candidate(0))));
        assert!(!slide.down(2, Some(BarKind::Candidate(5))));
        slide.motion(2, Some(BarKind::Candidate(5)));
        assert_eq!(slide.hover(), Some(BarKind::Candidate(0)));
        assert_eq!(slide.up(2), None);
        assert_eq!(slide.up(1), Some(BarKind::Candidate(0)));
    }

    #[test]
    fn sliding_off_the_bar_clears_the_highlight_and_selects_nothing() {
        let mut slide = Slide::default();
        assert!(slide.down(4, Some(BarKind::Candidate(1))));
        slide.motion(4, None);
        assert_eq!(slide.hover(), None);
        assert_eq!(slide.up(4), None);
    }

    #[test]
    fn page_arrows_commit_on_lift_like_candidates() {
        let mut slide = Slide::default();
        assert!(slide.down(9, Some(BarKind::NextPage)));
        assert_eq!(slide.up(9), Some(BarKind::NextPage));
        slide.cancel();
        assert_eq!(slide.hover(), None);
    }

    #[test]
    fn short_text_keeps_the_base_size() {
        let (size, text) = fit_text(28.0, 200.0, "日本語");
        assert_eq!(size, 28.0);
        assert_eq!(text, "日本語");
    }

    #[test]
    fn long_text_shrinks_before_it_is_cut() {
        // Four kana need a full em each: 60px available -> 15px per glyph.
        let (size, text) = fit_text(28.0, 70.0, "にほんご");
        assert!(size < 28.0, "size {size} must shrink");
        assert!(size > MIN_TEXT_PX, "size {size} should stay readable");
        assert_eq!(text, "にほんご");
        assert!(size * 4.0 <= 70.0, "size {size}");
    }

    #[test]
    fn kana_costs_a_full_em_while_ascii_costs_062() {
        let (kana, _) = fit_text(28.0, 100.0, "あいうえお");
        let (ascii, _) = fit_text(28.0, 100.0, "ABCDE");
        assert!(kana < ascii, "kana {kana} ascii {ascii}");
        // 5 kana in 90px -> 18px; 5 ASCII (3.1 em) stays at the base size.
        assert!((kana - 18.0).abs() < 0.01, "kana {kana}");
        assert_eq!(ascii, 28.0);
    }

    #[test]
    fn very_long_text_truncates_at_the_minimum_size() {
        let long = "アルファベット全角カナ [全] アルファベット";
        let (size, text) = fit_text(28.0, 70.0, long);
        assert_eq!(size, MIN_TEXT_PX);
        assert!(text.ends_with('\u{2026}'), "{text}");
        let painted = text.chars().take_while(|c| *c != '\u{2026}').count() as f32 * MIN_TEXT_PX;
        assert!(painted + MIN_TEXT_PX <= 60.0 + 1.0, "painted {painted}");
    }

    #[test]
    fn empty_text_is_left_alone() {
        let (size, text) = fit_text(20.0, 50.0, "");
        assert_eq!(size, 20.0);
        assert_eq!(text, "");
    }

    #[test]
    fn hit_test_finds_bar_items() {
        let items = layout_bar(300.0, 40.0, true, 2, true, true);

        assert_eq!(hit(&items, 10.0, 20.0), Some(BarKind::PrevPage));
        assert_eq!(hit(&items, 60.0, 20.0), Some(BarKind::Preedit));
        assert_eq!(hit(&items, 160.0, 20.0), Some(BarKind::Candidate(0)));
        assert_eq!(hit(&items, 215.0, 20.0), Some(BarKind::Candidate(1)));
        assert_eq!(hit(&items, 285.0, 20.0), Some(BarKind::NextPage));
        assert_eq!(hit(&items, 10.0, 50.0), None);
    }
}
