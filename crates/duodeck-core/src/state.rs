
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::keys::{
    char_to_us, named_code, Modifier, Named, MOD_ALT, MOD_CTRL, MOD_SHIFT,
};
use crate::layout::{KeyAction, Layer};

#[derive(Debug, Clone, PartialEq)]
pub enum Output {
    Key {
        code: u32,
        pressed: bool,
    },
    Modifiers {
        depressed: u32,
        locked: u32,
    },
    Text(String),
    SwitchedLayer(Layer),
    ImeToggle,
    Hide,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ShiftState {
    Off,
    OneShot,
    Locked,
}

#[derive(Debug, Clone)]
pub struct KeyboardState {
    layer: Layer,
    shift: ShiftState,
    ctrl: bool,
    alt: bool,
    last_shift_tap_ms: Option<u64>,
}

impl KeyboardState {
    pub fn new() -> Self {
        Self {
            layer: Layer::Abc,
            shift: ShiftState::Off,
            ctrl: false,
            alt: false,
            last_shift_tap_ms: None,
        }
    }

    pub fn layer(&self) -> Layer {
        self.layer
    }

    pub fn shift(&self) -> ShiftState {
        self.shift
    }

    pub fn ctrl(&self) -> bool {
        self.ctrl
    }

    pub fn alt(&self) -> bool {
        self.alt
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn press(
        &mut self,
        action: &KeyAction,
        shifted_char: Option<char>,
        now_ms: u64,
    ) -> Vec<Output> {
        match *action {
            KeyAction::Modifier(Modifier::Shift) => {
                self.tap_shift(now_ms);
                Vec::new()
            }
            KeyAction::Modifier(Modifier::Ctrl) => {
                self.ctrl = !self.ctrl;
                Vec::new()
            }
            KeyAction::Modifier(Modifier::Alt) => {
                self.alt = !self.alt;
                Vec::new()
            }
            KeyAction::Modifier(Modifier::Super) => Vec::new(),

            KeyAction::SwitchLayer(layer) => {
                self.layer = layer;
                vec![Output::SwitchedLayer(layer)]
            }
            KeyAction::ImeToggle => vec![Output::ImeToggle],
            KeyAction::Hide => vec![Output::Hide],

            KeyAction::Char(c) => {
                let shift_active =
                    matches!(self.shift, ShiftState::OneShot | ShiftState::Locked);
                let effective = if shift_active {
                    shifted_char.unwrap_or(c)
                } else {
                    c
                };

                let mapping = char_to_us(effective);

                let mut mask = 0;
                if self.ctrl {
                    mask |= MOD_CTRL;
                }
                if self.alt {
                    mask |= MOD_ALT;
                }
                if let Some((_, needs_shift)) = mapping {
                    if needs_shift {
                        mask |= MOD_SHIFT;
                    }
                }

                let mut out = Vec::new();

                if let Some((code, _)) = mapping {
                    if mask != 0 {
                        out.push(Output::Modifiers {
                            depressed: mask,
                            locked: 0,
                        });
                    }

                    out.push(Output::Key {
                        code,
                        pressed: true,
                    });
                    out.push(Output::Key {
                        code,
                        pressed: false,
                    });

                    if mask != 0 {
                        out.push(Output::Modifiers {
                            depressed: 0,
                            locked: 0,
                        });
                    }
                } else if !self.ctrl && !self.alt {
                    out.push(Output::Text(effective.to_string()));
                }

                self.finish_char_or_named();
                out
            }

            KeyAction::Named(n) => {
                let mut mask = 0;
                if self.ctrl {
                    mask |= MOD_CTRL;
                }
                if self.alt {
                    mask |= MOD_ALT;
                }
                if matches!(self.shift, ShiftState::OneShot | ShiftState::Locked) {
                    mask |= MOD_SHIFT;
                }

                let code = named_code(n);
                let mut out = Vec::new();

                if mask != 0 {
                    out.push(Output::Modifiers {
                        depressed: mask,
                        locked: 0,
                    });
                }

                out.push(Output::Key {
                    code,
                    pressed: true,
                });
                out.push(Output::Key {
                    code,
                    pressed: false,
                });

                if mask != 0 {
                    out.push(Output::Modifiers {
                        depressed: 0,
                        locked: 0,
                    });
                }

                self.finish_char_or_named();
                out
            }
        }
    }

    pub fn chord_label(&self, action: &KeyAction) -> Option<String> {
        if !self.ctrl && !self.alt {
            return None;
        }

        let base = match *action {
            KeyAction::Char(c) => {
                if self.ctrl && c.is_alphabetic() {
                    let mut s = String::new();
                    for upper in c.to_uppercase() {
                        s.push(upper);
                    }
                    s
                } else {
                    c.to_string()
                }
            }
            KeyAction::Named(n) => named_label(n).to_string(),
            _ => return None,
        };

        let mut out = String::new();
        if self.ctrl {
            out.push('^');
        }
        if self.alt {
            out.push_str("M-");
        }
        out.push_str(&base);
        Some(out)
    }

    fn tap_shift(&mut self, now_ms: u64) {
        match self.shift {
            ShiftState::Locked => {
                self.shift = ShiftState::Off;
            }
            ShiftState::OneShot => {
                if let Some(last) = self.last_shift_tap_ms {
                    if now_ms.saturating_sub(last) <= 400 {
                        self.shift = ShiftState::Locked;
                    } else {
                        self.shift = ShiftState::Off;
                    }
                } else {
                    self.shift = ShiftState::Off;
                }
            }
            ShiftState::Off => {
                self.shift = ShiftState::OneShot;
                self.last_shift_tap_ms = Some(now_ms);
            }
        }
    }

    fn finish_char_or_named(&mut self) {
        if self.shift == ShiftState::OneShot {
            self.shift = ShiftState::Off;
        }
        self.ctrl = false;
        self.alt = false;
    }
}

impl Default for KeyboardState {
    fn default() -> Self {
        Self::new()
    }
}

fn named_label(n: Named) -> &'static str {
    match n {
        Named::Backspace => "Backspace",
        Named::Enter => "Enter",
        Named::Tab => "Tab",
        Named::Escape => "Escape",
        Named::Space => "Space",
        Named::Left => "Left",
        Named::Up => "Up",
        Named::Down => "Down",
        Named::Right => "Right",
        Named::Delete => "Delete",
        Named::Home => "Home",
        Named::End => "End",
        Named::PageUp => "PageUp",
        Named::PageDown => "PageDown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{KEY_1, KEY_A, KEY_B, KEY_BACKSPACE, KEY_L};

    #[test]
    fn one_shot_shift_uppercases_one_letter_then_turns_off() {
        let mut state = KeyboardState::new();

        assert_eq!(state.shift(), ShiftState::Off);
        assert!(state
            .press(&KeyAction::Modifier(Modifier::Shift), None, 0)
            .is_empty());
        assert_eq!(state.shift(), ShiftState::OneShot);

        let out = state.press(&KeyAction::Char('a'), Some('A'), 1);
        assert_eq!(
            out,
            vec![
                Output::Modifiers {
                    depressed: MOD_SHIFT,
                    locked: 0,
                },
                Output::Key {
                    code: KEY_A,
                    pressed: true,
                },
                Output::Key {
                    code: KEY_A,
                    pressed: false,
                },
                Output::Modifiers {
                    depressed: 0,
                    locked: 0,
                },
            ]
        );
        assert_eq!(state.shift(), ShiftState::Off);

        let out = state.press(&KeyAction::Char('b'), Some('B'), 2);
        assert_eq!(
            out,
            vec![
                Output::Key {
                    code: KEY_B,
                    pressed: true,
                },
                Output::Key {
                    code: KEY_B,
                    pressed: false,
                },
            ]
        );
        assert_eq!(state.shift(), ShiftState::Off);
    }

    #[test]
    fn shift_double_tap_within_400ms_locks_and_third_tap_unlocks() {
        let mut state = KeyboardState::new();

        state.press(&KeyAction::Modifier(Modifier::Shift), None, 0);
        assert_eq!(state.shift(), ShiftState::OneShot);

        state.press(&KeyAction::Modifier(Modifier::Shift), None, 300);
        assert_eq!(state.shift(), ShiftState::Locked);

        state.press(&KeyAction::Modifier(Modifier::Shift), None, 600);
        assert_eq!(state.shift(), ShiftState::Off);
    }

    #[test]
    fn shift_double_tap_500ms_apart_does_not_lock() {
        let mut state = KeyboardState::new();

        state.press(&KeyAction::Modifier(Modifier::Shift), None, 0);
        assert_eq!(state.shift(), ShiftState::OneShot);

        state.press(&KeyAction::Modifier(Modifier::Shift), None, 500);
        assert_eq!(state.shift(), ShiftState::Off);
    }

    #[test]
    fn ctrl_latch_chords_l_and_clears() {
        let mut state = KeyboardState::new();

        assert!(state
            .press(&KeyAction::Modifier(Modifier::Ctrl), None, 0)
            .is_empty());
        assert!(state.ctrl());

        let out = state.press(&KeyAction::Char('l'), None, 1);
        assert_eq!(
            out,
            vec![
                Output::Modifiers {
                    depressed: MOD_CTRL,
                    locked: 0,
                },
                Output::Key {
                    code: KEY_L,
                    pressed: true,
                },
                Output::Key {
                    code: KEY_L,
                    pressed: false,
                },
                Output::Modifiers {
                    depressed: 0,
                    locked: 0,
                },
            ]
        );

        assert!(!state.ctrl());
    }

    #[test]
    fn non_us_char_emits_text_when_no_ctrl_or_alt() {
        let mut state = KeyboardState::new();

        let out = state.press(&KeyAction::Char('¥'), None, 0);
        assert_eq!(out, vec![Output::Text("¥".to_string())]);
    }

    #[test]
    fn shifted_punctuation_carries_shift_mask() {
        let mut state = KeyboardState::new();

        let out = state.press(&KeyAction::Char('!'), None, 0);
        assert_eq!(
            out,
            vec![
                Output::Modifiers {
                    depressed: MOD_SHIFT,
                    locked: 0,
                },
                Output::Key {
                    code: KEY_1,
                    pressed: true,
                },
                Output::Key {
                    code: KEY_1,
                    pressed: false,
                },
                Output::Modifiers {
                    depressed: 0,
                    locked: 0,
                },
            ]
        );
    }

    #[test]
    fn named_key_with_ctrl_carries_ctrl_mask() {
        let mut state = KeyboardState::new();

        state.press(&KeyAction::Modifier(Modifier::Ctrl), None, 0);
        assert!(state.ctrl());

        let out = state.press(&KeyAction::Named(Named::Backspace), None, 1);
        assert_eq!(
            out,
            vec![
                Output::Modifiers {
                    depressed: MOD_CTRL,
                    locked: 0,
                },
                Output::Key {
                    code: KEY_BACKSPACE,
                    pressed: true,
                },
                Output::Key {
                    code: KEY_BACKSPACE,
                    pressed: false,
                },
                Output::Modifiers {
                    depressed: 0,
                    locked: 0,
                },
            ]
        );

        assert!(!state.ctrl());
    }

    #[test]
    fn switch_layer_changes_layer() {
        let mut state = KeyboardState::new();

        let out = state.press(&KeyAction::SwitchLayer(Layer::Num), None, 0);
        assert_eq!(out, vec![Output::SwitchedLayer(Layer::Num)]);
        assert_eq!(state.layer(), Layer::Num);
    }

    #[test]
    fn chord_labels_format_before_press() {
        let mut ctrl_state = KeyboardState::new();
        ctrl_state.press(&KeyAction::Modifier(Modifier::Ctrl), None, 0);
        assert_eq!(
            ctrl_state.chord_label(&KeyAction::Char('l')),
            Some("^L".to_string())
        );

        let mut alt_state = KeyboardState::new();
        alt_state.press(&KeyAction::Modifier(Modifier::Alt), None, 0);
        assert_eq!(
            alt_state.chord_label(&KeyAction::Char('x')),
            Some("M-x".to_string())
        );

        let mut ctrl_alt_state = KeyboardState::new();
        ctrl_alt_state.press(&KeyAction::Modifier(Modifier::Ctrl), None, 0);
        ctrl_alt_state.press(&KeyAction::Modifier(Modifier::Alt), None, 0);
        assert_eq!(
            ctrl_alt_state.chord_label(&KeyAction::Named(Named::Left)),
            Some("^M-Left".to_string())
        );
    }

    #[test]
    fn reset_restores_default_state() {
        let mut state = KeyboardState::new();

        state.press(&KeyAction::Modifier(Modifier::Ctrl), None, 0);
        state.press(&KeyAction::Modifier(Modifier::Alt), None, 0);
        state.press(&KeyAction::Modifier(Modifier::Shift), None, 0);
        state.press(&KeyAction::SwitchLayer(Layer::Sym), None, 1);

        state.reset();

        assert_eq!(state.layer(), Layer::Abc);
        assert_eq!(state.shift(), ShiftState::Off);
        assert!(!state.ctrl());
        assert!(!state.alt());
    }
}
