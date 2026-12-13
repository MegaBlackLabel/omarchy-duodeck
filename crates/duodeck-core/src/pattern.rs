// SPDX-License-Identifier: GPL-3.0-or-later

//! Pure pattern-lock logic, ported from the QML PatternView: 3x3 dot
//! grid geometry, adjacency restriction, midpoint interpolation along
//! a drawn segment, sequence encoding, and the set/change/verify
//! double-draw flow. Rendering and the `duo-pattern-client` process
//! live in the app crate; this module is only the state machine.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PatternMode {
    #[default]
    Verify,
    Set,
    Change,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubmitOutcome {
    /// Fewer dots than the mode minimum; nothing was recorded.
    TooShort,
    /// First draw recorded; draw again to confirm.
    FirstRecorded,
    /// Second draw differed; the first draw was discarded.
    Mismatch,
    ReadySet(String),
    ReadyChange(String),
    ReadyVerify(String),
}

#[derive(Clone, Debug, Default)]
pub struct PatternFlow {
    mode: PatternMode,
    first: Option<String>,
}

impl PatternFlow {
    pub fn new(mode: PatternMode) -> Self {
        Self { mode, first: None }
    }

    pub fn set_mode(&mut self, mode: PatternMode) {
        self.mode = mode;
        self.first = None;
    }

    pub fn mode(&self) -> PatternMode {
        self.mode
    }

    pub fn submit(&mut self, seq: &[usize]) -> SubmitOutcome {
        let min = match self.mode {
            PatternMode::Verify => 4,
            PatternMode::Set | PatternMode::Change => 6,
        };
        if seq.len() < min {
            return SubmitOutcome::TooShort;
        }
        let enc = encode(seq);
        match self.mode {
            PatternMode::Verify => SubmitOutcome::ReadyVerify(enc),
            PatternMode::Set | PatternMode::Change => match &self.first {
                None => {
                    self.first = Some(enc);
                    SubmitOutcome::FirstRecorded
                }
                Some(prev) if *prev == enc => {
                    self.first = None;
                    if self.mode == PatternMode::Set {
                        SubmitOutcome::ReadySet(enc)
                    } else {
                        SubmitOutcome::ReadyChange(enc)
                    }
                }
                _ => {
                    self.first = None;
                    SubmitOutcome::Mismatch
                }
            },
        }
    }
}

/// Center of dot `index` (0..9, row-major) for a grid whose top-left
/// dot sits at (origin_x, origin_y) with the given step.
pub fn dot_center(index: usize, origin_x: f32, origin_y: f32, step: f32) -> (f32, f32) {
    let row = (index / 3) as f32;
    let col = (index % 3) as f32;
    (origin_x + col * step, origin_y + row * step)
}

pub fn is_adjacent_to_last(selected: &[usize], index: usize) -> bool {
    let Some(&last) = selected.last() else {
        return true;
    };
    let dr = ((index / 3) as i32 - (last / 3) as i32).abs();
    let dc = ((index % 3) as i32 - (last % 3) as i32).abs();
    dr <= 1 && dc <= 1
}

/// Nearest dot within `hit_radius` that may be added next (adjacency
/// rule included), mirroring PatternView's `nearestDot`.
pub fn nearest_dot(
    selected: &[usize],
    x: f32,
    y: f32,
    origin_x: f32,
    origin_y: f32,
    step: f32,
    hit_radius: f32,
) -> Option<usize> {
    let mut best: Option<usize> = None;
    let mut best_d2 = hit_radius * hit_radius;
    for i in 0..9 {
        if !is_adjacent_to_last(selected, i) {
            continue;
        }
        let (cx, cy) = dot_center(i, origin_x, origin_y, step);
        let d2 = (x - cx) * (x - cx) + (y - cy) * (y - cy);
        if d2 < best_d2 {
            best_d2 = d2;
            best = Some(i);
        }
    }
    best
}

/// Append the dot hit at (x, y) to the selection, inserting any dots
/// the segment from the last selected dot passes through (ordered by
/// projection), mirroring PatternView's `addPoint`. Returns the new
/// selection (unchanged when nothing is hit).
pub fn add_point(
    selected: &[usize],
    x: f32,
    y: f32,
    origin_x: f32,
    origin_y: f32,
    step: f32,
    hit_radius: f32,
) -> Vec<usize> {
    let Some(i) = nearest_dot(selected, x, y, origin_x, origin_y, step, hit_radius) else {
        return selected.to_vec();
    };
    if selected.contains(&i) {
        return selected.to_vec();
    }
    let mut next: Vec<usize> = selected.to_vec();
    if let Some(&last) = selected.last() {
        let (fx, fy) = dot_center(last, origin_x, origin_y, step);
        let (tx, ty) = dot_center(i, origin_x, origin_y, step);
        let dx = tx - fx;
        let dy = ty - fy;
        let len2 = dx * dx + dy * dy;
        if len2 > 0.0 {
            let mut mids: Vec<(usize, f32)> = Vec::new();
            for k in 0..9 {
                if k == i || selected.contains(&k) {
                    continue;
                }
                let (cx, cy) = dot_center(k, origin_x, origin_y, step);
                let t = ((cx - fx) * dx + (cy - fy) * dy) / len2;
                if t <= 0.0 || t >= 1.0 {
                    continue;
                }
                let px = fx + dx * t;
                let py = fy + dy * t;
                let dist = ((cx - px) * (cx - px) + (cy - py) * (cy - py)).sqrt();
                if dist < step * 0.5 {
                    mids.push((k, t));
                }
            }
            mids.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
            for (k, _) in mids {
                if !next.contains(&k) {
                    next.push(k);
                }
            }
        }
    }
    next.push(i);
    next
}

/// Encode a dot sequence as `duo-pattern-client` expects: 1-based
/// indices joined with `-` (e.g. `1-5-9`).
pub fn encode(seq: &[usize]) -> String {
    seq.iter()
        .map(|i| (i + 1).to_string())
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dot_centers_are_row_major() {
        assert_eq!(dot_center(0, 10.0, 20.0, 100.0), (10.0, 20.0));
        assert_eq!(dot_center(4, 10.0, 20.0, 100.0), (110.0, 120.0));
        assert_eq!(dot_center(8, 10.0, 20.0, 100.0), (210.0, 220.0));
    }

    #[test]
    fn adjacency_allows_empty_and_neighbors_only() {
        assert!(is_adjacent_to_last(&[], 5));
        assert!(is_adjacent_to_last(&[4], 0));
        assert!(is_adjacent_to_last(&[4], 8));
        assert!(!is_adjacent_to_last(&[0], 8));
        assert!(!is_adjacent_to_last(&[0], 5));
    }

    #[test]
    fn nearest_dot_respects_radius_and_adjacency() {
        // Origin (0,0), step 100: dot 4 sits at (100,100).
        assert_eq!(nearest_dot(&[], 95.0, 105.0, 0.0, 0.0, 100.0, 36.0), Some(4));
        assert_eq!(nearest_dot(&[], 40.0, 40.0, 0.0, 0.0, 100.0, 36.0), None);
        // From dot 0, dot 8 is not adjacent even at its exact center.
        assert_eq!(nearest_dot(&[0], 200.0, 200.0, 0.0, 0.0, 100.0, 36.0), None);
    }

    #[test]
    fn add_point_follows_adjacent_dots_and_ignores_jumps() {
        // From dot 0, dot 8 is not adjacent: a far jump adds nothing
        // (mirrors QML nearestDot adjacency filtering).
        assert_eq!(add_point(&[0], 200.0, 200.0, 0.0, 0.0, 100.0, 36.0), vec![0]);
        // Walking dot to dot works.
        let sel = add_point(&[0], 100.0, 100.0, 0.0, 0.0, 100.0, 36.0);
        assert_eq!(sel, vec![0, 4]);
        let sel = add_point(&sel, 200.0, 200.0, 0.0, 0.0, 100.0, 36.0);
        assert_eq!(sel, vec![0, 4, 8]);
        // A miss leaves the selection unchanged.
        assert_eq!(add_point(&[0], 40.0, 40.0, 0.0, 0.0, 100.0, 36.0), vec![0]);
    }

    #[test]
    fn encode_is_one_based_dash_joined() {
        assert_eq!(encode(&[0, 4, 8]), "1-5-9");
        assert_eq!(encode(&[]), "");
    }

    #[test]
    fn flow_verify_needs_four_dots() {
        let mut f = PatternFlow::new(PatternMode::Verify);
        assert_eq!(f.submit(&[0, 1, 2]), SubmitOutcome::TooShort);
        assert_eq!(
            f.submit(&[0, 1, 2, 3]),
            SubmitOutcome::ReadyVerify("1-2-3-4".to_string())
        );
    }

    #[test]
    fn flow_set_needs_six_dots_and_a_matching_second_draw() {
        let mut f = PatternFlow::new(PatternMode::Set);
        assert_eq!(f.submit(&[0, 1, 2, 3, 4]), SubmitOutcome::TooShort);
        assert_eq!(f.submit(&[0, 1, 2, 3, 4, 5]), SubmitOutcome::FirstRecorded);
        assert_eq!(f.submit(&[0, 1, 2, 3, 4, 6]), SubmitOutcome::Mismatch);
        // After a mismatch the next draw is a fresh first draw.
        assert_eq!(f.submit(&[0, 1, 2, 3, 4, 5]), SubmitOutcome::FirstRecorded);
        assert_eq!(
            f.submit(&[0, 1, 2, 3, 4, 5]),
            SubmitOutcome::ReadySet("1-2-3-4-5-6".to_string())
        );
    }

    #[test]
    fn flow_change_ready_and_mode_switch_resets() {
        let mut f = PatternFlow::new(PatternMode::Set);
        assert_eq!(f.submit(&[0, 1, 2, 3, 4, 5]), SubmitOutcome::FirstRecorded);
        f.set_mode(PatternMode::Change);
        assert_eq!(f.submit(&[1, 2, 3, 4, 5, 6]), SubmitOutcome::FirstRecorded);
        assert_eq!(
            f.submit(&[1, 2, 3, 4, 5, 6]),
            SubmitOutcome::ReadyChange("2-3-4-5-6-7".to_string())
        );
    }

    #[test]
    fn flow_mode_reports_current_mode() {
        let mut f = PatternFlow::default();
        assert_eq!(f.mode(), PatternMode::Verify);
        f.set_mode(PatternMode::Change);
        assert_eq!(f.mode(), PatternMode::Change);
    }
}
