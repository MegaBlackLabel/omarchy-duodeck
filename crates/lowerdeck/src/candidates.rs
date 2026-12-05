
// SPDX-License-Identifier: GPL-3.0-or-later

use lowerdeck_core::layout::Rect;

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

    let preedit_width = if preedit_visible { width * 0.25 } else { 0.0 };

    if preedit_visible {
        items.push(BarItem {
            kind: BarKind::Preedit,
            rect: Rect {
                x: 0.0,
                y: 0.0,
                w: preedit_width,
                h: height,
            },
        });
    }

    let page_count = (has_prev as usize) + (has_next as usize);
    let page_width = 36.0 * page_count as f32;
    let page_start = (width - page_width).max(preedit_width);

    let visible_candidates = n_candidates.min(8);
    if visible_candidates > 0 {
        let available = (page_start - preedit_width).max(0.0);
        let candidate_width = available / visible_candidates as f32;

        for index in 0..visible_candidates {
            items.push(BarItem {
                kind: BarKind::Candidate(index),
                rect: Rect {
                    x: preedit_width + index as f32 * candidate_width,
                    y: 0.0,
                    w: candidate_width,
                    h: height,
                },
            });
        }
    }

    if has_prev {
        items.push(BarItem {
            kind: BarKind::PrevPage,
            rect: Rect {
                x: page_start,
                y: 0.0,
                w: 36.0,
                h: height,
            },
        });
    }

    if has_next {
        let x = page_start + if has_prev { 36.0 } else { 0.0 };
        items.push(BarItem {
            kind: BarKind::NextPage,
            rect: Rect {
                x,
                y: 0.0,
                w: 36.0,
                h: height,
            },
        });
    }

    items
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
        assert_eq!(items[0].kind, BarKind::Preedit);
        approx(items[0].rect.w, 100.0);

        assert_eq!(items[1].kind, BarKind::Candidate(0));
        approx(items[1].rect.x, 100.0);
        approx(items[1].rect.w, 57.0);

        assert_eq!(items[4].kind, BarKind::Candidate(3));
        approx(items[4].rect.x, 271.0);
        approx(items[4].rect.w, 57.0);

        assert_eq!(items[5].kind, BarKind::PrevPage);
        approx(items[5].rect.x, 328.0);

        assert_eq!(items[6].kind, BarKind::NextPage);
        approx(items[6].rect.x, 364.0);
    }

    #[test]
    fn only_first_eight_candidates_are_shown() {
        let items = layout_bar(800.0, 20.0, false, 12, false, false);

        assert_eq!(items.len(), 8);
        assert_eq!(items[0].kind, BarKind::Candidate(0));
        assert_eq!(items[7].kind, BarKind::Candidate(7));
    }

    #[test]
    fn hit_test_finds_bar_items() {
        let items = layout_bar(300.0, 40.0, true, 2, true, true);

        assert_eq!(hit(&items, 10.0, 20.0), Some(BarKind::Preedit));
        assert_eq!(hit(&items, 80.0, 20.0), Some(BarKind::Candidate(0)));
        assert_eq!(hit(&items, 200.0, 20.0), Some(BarKind::Candidate(1)));
        assert_eq!(hit(&items, 230.0, 20.0), Some(BarKind::PrevPage));
        assert_eq!(hit(&items, 270.0, 20.0), Some(BarKind::NextPage));
        assert_eq!(hit(&items, 10.0, 50.0), None);
    }
}
