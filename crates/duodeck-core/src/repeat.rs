
// SPDX-License-Identifier: GPL-3.0-or-later

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Repeater {
    delay_ms: u64,
    interval_ms: u64,
    max: u32,
    start_ms: u64,
    sent: u32,
    active: bool,
}

impl Repeater {
    pub fn new(delay_ms: u64, interval_ms: u64, max: u32) -> Self {
        Self {
            delay_ms,
            interval_ms,
            max,
            start_ms: 0,
            sent: 0,
            active: false,
        }
    }

    pub fn start(&mut self, now_ms: u64) {
        self.start_ms = now_ms;
        self.sent = 0;
        self.active = true;
    }

    pub fn stop(&mut self) {
        self.active = false;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn poll(&mut self, now_ms: u64) -> u32 {
        if !self.active {
            return 0;
        }

        if self.max == 0 {
            self.active = false;
            return 0;
        }

        if now_ms < self.start_ms {
            return 0;
        }

        let elapsed = now_ms - self.start_ms;
        if elapsed < self.delay_ms {
            return 0;
        }

        let due_total = if self.interval_ms == 0 {
            self.max
        } else {
            let after_delay = elapsed - self.delay_ms;
            let additional = after_delay / self.interval_ms;
            let total = 1u64.saturating_add(additional);
            total.min(self.max as u64) as u32
        };

        let due_now = due_total.saturating_sub(self.sent);
        if due_now > 0 {
            self.sent = self.sent.saturating_add(due_now);
            if self.sent >= self.max {
                self.active = false;
            }
        }

        due_now
    }

    pub fn next_due_ms(&self) -> Option<u64> {
        if !self.active || self.max == 0 || self.sent >= self.max {
            return None;
        }

        let interval_offset = (self.sent as u64).saturating_mul(self.interval_ms);
        Some(
            self.start_ms
                .saturating_add(self.delay_ms)
                .saturating_add(interval_offset),
        )
    }
}

impl Default for Repeater {
    fn default() -> Self {
        Self::new(400, 66, 40)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_values_are_omarchy_keyboard_defaults() {
        let repeater = Repeater::default();
        assert_eq!(repeater.delay_ms, 400);
        assert_eq!(repeater.interval_ms, 66);
        assert_eq!(repeater.max, 40);
        assert!(!repeater.is_active());
    }

    #[test]
    fn timing_starts_at_delay_then_uses_interval() {
        let mut repeater = Repeater::new(100, 50, 10);
        repeater.start(1_000);

        assert!(repeater.is_active());
        assert_eq!(repeater.next_due_ms(), Some(1_100));
        assert_eq!(repeater.poll(1_099), 0);
        assert_eq!(repeater.poll(1_100), 1);
        assert_eq!(repeater.poll(1_100), 0);
        assert_eq!(repeater.next_due_ms(), Some(1_150));
        assert_eq!(repeater.poll(1_200), 2);
        assert_eq!(repeater.next_due_ms(), Some(1_250));
    }

    #[test]
    fn max_cap_is_never_exceeded_and_stops_repeater() {
        let mut repeater = Repeater::new(0, 10, 3);
        repeater.start(0);

        assert_eq!(repeater.poll(100), 3);
        assert!(!repeater.is_active());
        assert_eq!(repeater.poll(200), 0);
        assert_eq!(repeater.next_due_ms(), None);
    }

    #[test]
    fn stop_prevents_further_events() {
        let mut repeater = Repeater::new(10, 10, 5);
        repeater.start(0);
        repeater.stop();

        assert!(!repeater.is_active());
        assert_eq!(repeater.poll(1_000), 0);
        assert_eq!(repeater.next_due_ms(), None);
    }

    #[test]
    fn zero_interval_delivers_all_remaining_after_delay() {
        let mut repeater = Repeater::new(10, 0, 4);
        repeater.start(0);

        assert_eq!(repeater.poll(5), 0);
        assert_eq!(repeater.poll(10), 4);
        assert!(!repeater.is_active());
        assert_eq!(repeater.next_due_ms(), None);
    }

    #[test]
    fn zero_max_does_not_repeat() {
        let mut repeater = Repeater::new(0, 10, 0);
        repeater.start(0);

        assert_eq!(repeater.poll(100), 0);
        assert!(!repeater.is_active());
        assert_eq!(repeater.next_due_ms(), None);
    }
}
