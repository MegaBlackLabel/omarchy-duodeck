// SPDX-License-Identifier: GPL-3.0-or-later

/// Whether the deck is mapped on DP-1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Shown,
    Hidden,
}

/// Requested by a signal (SIGUSR1 / SIGUSR2, like wvkbd).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisibilitySignal {
    Show,
    Hide,
}

pub const SIGUSR1: i32 = 10;
pub const SIGUSR2: i32 = 12;

pub fn signal_visibility(signal: i32) -> Option<VisibilitySignal> {
    match signal {
        SIGUSR1 => Some(VisibilitySignal::Show),
        SIGUSR2 => Some(VisibilitySignal::Hide),
        _ => None,
    }
}

impl Visibility {
    pub fn is_shown(self) -> bool {
        self == Visibility::Shown
    }

    pub fn show(self) -> Self {
        Visibility::Shown
    }

    pub fn hide(self) -> Self {
        Visibility::Hidden
    }

    pub fn toggle(self) -> Self {
        match self {
            Visibility::Shown => Visibility::Hidden,
            Visibility::Hidden => Visibility::Shown,
        }
    }

    pub fn apply(self, signal: VisibilitySignal) -> Self {
        match signal {
            VisibilitySignal::Show => self.show(),
            VisibilitySignal::Hide => self.hide(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hide_is_idempotent_and_show_restores() {
        let mut visibility = Visibility::Shown;
        assert!(visibility.is_shown());
        assert_eq!(visibility, Visibility::Shown);

        visibility = visibility.hide();
        assert_eq!(visibility, Visibility::Hidden);
        assert!(!visibility.is_shown());

        visibility = visibility.hide();
        assert_eq!(visibility, Visibility::Hidden);

        visibility = visibility.show();
        assert_eq!(visibility, Visibility::Shown);

        visibility = visibility.show();
        assert_eq!(visibility, Visibility::Shown);
    }

    #[test]
    fn toggle_flips_both_ways() {
        let visibility = Visibility::Shown;
        assert_eq!(visibility.toggle(), Visibility::Hidden);
        assert_eq!(Visibility::Hidden.toggle(), Visibility::Shown);
    }

    #[test]
    fn usr1_shows_and_usr2_hides() {
        assert_eq!(signal_visibility(SIGUSR1), Some(VisibilitySignal::Show));
        assert_eq!(signal_visibility(SIGUSR2), Some(VisibilitySignal::Hide));
    }

    #[test]
    fn other_signals_are_ignored() {
        assert_eq!(signal_visibility(0), None);
        assert_eq!(signal_visibility(1), None);
        assert_eq!(signal_visibility(15), None);
    }

    #[test]
    fn applying_a_signal_moves_the_state() {
        assert_eq!(
            Visibility::Shown.apply(VisibilitySignal::Hide),
            Visibility::Hidden
        );
        assert_eq!(
            Visibility::Hidden.apply(VisibilitySignal::Show),
            Visibility::Shown
        );
        assert_eq!(
            Visibility::Hidden.apply(VisibilitySignal::Hide),
            Visibility::Hidden
        );
    }
}
