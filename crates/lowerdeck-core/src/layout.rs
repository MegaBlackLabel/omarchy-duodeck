
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::keys::{Modifier, Named};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Layer {
    Abc,
    Num,
    Sym,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum KeyAction {
    Char(char),
    Named(Named),
    Modifier(Modifier),
    SwitchLayer(Layer),
    ImeToggle,
    Hide,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyDef {
    pub label: String,
    pub shifted: Option<String>,
    pub action: KeyAction,
    pub shifted_char: Option<char>,
    pub width: f32,
    pub repeat: bool,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedKey {
    pub row: usize,
    pub index: usize,
    pub def: KeyDef,
    pub rect: Rect,
}

const SHORT: f32 = 0.95;
const SEVEN_SIXTHS: f32 = 7.0 / 6.0;

fn base_key(label: &str, action: KeyAction, width: f32, repeat: bool) -> KeyDef {
    KeyDef {
        label: label.to_string(),
        shifted: None,
        action,
        shifted_char: None,
        width,
        repeat,
    }
}

fn letter_key(c: char, width: f32) -> KeyDef {
    let upper = c.to_ascii_uppercase();
    KeyDef {
        label: c.to_string(),
        shifted: Some(upper.to_string()),
        action: KeyAction::Char(c),
        shifted_char: Some(upper),
        width,
        repeat: false,
    }
}

fn char_key(c: char, width: f32) -> KeyDef {
    base_key(&c.to_string(), KeyAction::Char(c), width, false)
}

fn named_key(label: &str, n: Named, width: f32, repeat: bool) -> KeyDef {
    base_key(label, KeyAction::Named(n), width, repeat)
}

fn mod_key(label: &str, m: Modifier, width: f32) -> KeyDef {
    base_key(label, KeyAction::Modifier(m), width, false)
}

pub fn rows(layer: Layer) -> Vec<Vec<KeyDef>> {
    let mut result = match layer {
        Layer::Abc => {
            let row0: Vec<KeyDef> = "qwertyuiop"
                .chars()
                .map(|c| letter_key(c, 1.0))
                .collect();

            let mut row1 = Vec::new();
            for c in "asdfghjkl".chars() {
                row1.push(letter_key(c, SHORT));
            }
            row1.push(named_key("⌫", Named::Backspace, 1.45, true));

            let mut row2 = vec![mod_key("⇧", Modifier::Shift, 1.5)];
            for c in "zxcvbnm".chars() {
                row2.push(letter_key(c, 1.0));
            }
            row2.push(named_key("⏎", Named::Enter, 1.5, false));

            vec![row0, row1, row2]
        }
        Layer::Num => {
            let row0: Vec<KeyDef> = "1234567890"
                .chars()
                .map(|c| char_key(c, 1.0))
                .collect();

            let mut row1 = Vec::new();
            for c in "-/:;()$&@".chars() {
                row1.push(char_key(c, SHORT));
            }
            row1.push(named_key("⌫", Named::Backspace, 1.45, true));

            let mut row2 = vec![base_key(
                "#+=",
                KeyAction::SwitchLayer(Layer::Sym),
                1.5,
                false,
            )];
            for c in ['.', ',', '?', '!', '\'', '"'] {
                row2.push(char_key(c, SEVEN_SIXTHS));
            }
            row2.push(named_key("⏎", Named::Enter, 1.5, false));

            vec![row0, row1, row2]
        }
        Layer::Sym => {
            let row0: Vec<KeyDef> = "[]{}#%^*+="
                .chars()
                .map(|c| char_key(c, 1.0))
                .collect();

            let mut row1 = Vec::new();
            for c in ['_', '\\', '|', '~', '<', '>', '`', '¥', '£'] {
                row1.push(char_key(c, SHORT));
            }
            row1.push(named_key("⌫", Named::Backspace, 1.45, true));

            let mut row2 = vec![base_key(
                "123",
                KeyAction::SwitchLayer(Layer::Num),
                1.5,
                false,
            )];
            for c in ['.', ',', '?', '!', '\'', '•'] {
                row2.push(char_key(c, SEVEN_SIXTHS));
            }
            row2.push(named_key("⏎", Named::Enter, 1.5, false));

            vec![row0, row1, row2]
        }
    };

    result.push(bottom_row(layer));
    result
}

fn bottom_row(layer: Layer) -> Vec<KeyDef> {
    let mut row = Vec::new();

    match layer {
        Layer::Abc => row.push(base_key(
            "123",
            KeyAction::SwitchLayer(Layer::Num),
            1.1,
            false,
        )),
        Layer::Num | Layer::Sym => row.push(base_key(
            "ABC",
            KeyAction::SwitchLayer(Layer::Abc),
            1.1,
            false,
        )),
    }

    row.push(base_key("あ", KeyAction::ImeToggle, 0.85, false));
    row.push(mod_key("Ctrl", Modifier::Ctrl, 0.95));
    row.push(mod_key("Alt", Modifier::Alt, 0.95));
    row.push(named_key("", Named::Space, 2.05, false));
    row.push(char_key('.', 0.7));
    row.push(named_key("←", Named::Left, 0.85, true));
    row.push(named_key("↑", Named::Up, 0.85, true));
    row.push(named_key("↓", Named::Down, 0.85, true));
    row.push(named_key("→", Named::Right, 0.85, true));

    row
}

pub fn place(layer: Layer, width: f32, top: f32, row_height: f32) -> Vec<PlacedKey> {
    let unit = width / 10.0;
    let mut placed = Vec::new();

    for (row_idx, row) in rows(layer).iter().enumerate() {
        let mut x = 0.0;
        for (index, def) in row.iter().enumerate() {
            let w = def.width * unit;
            placed.push(PlacedKey {
                row: row_idx,
                index,
                def: def.clone(),
                rect: Rect {
                    x,
                    y: top + row_idx as f32 * row_height,
                    w,
                    h: row_height,
                },
            });
            x += w;
        }
    }

    placed
}

pub fn hit_test(keys: &[PlacedKey], x: f32, y: f32) -> Option<usize> {
    keys.iter().position(|key| key.rect.contains(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_layer_has_four_rows() {
        for layer in [Layer::Abc, Layer::Num, Layer::Sym] {
            assert_eq!(rows(layer).len(), 4);
        }
    }

    #[test]
    fn abc_row0_has_ten_keys() {
        let abc_rows = rows(Layer::Abc);
        assert_eq!(abc_rows[0].len(), 10);
    }

    #[test]
    fn row_width_sums_are_in_range() {
        for layer in [Layer::Abc, Layer::Num, Layer::Sym] {
            let layer_rows = rows(layer);
            for (row_idx, row) in layer_rows.iter().enumerate() {
                let sum: f32 = row.iter().map(|key| key.width).sum();
                assert!(
                    sum >= 9.5 && sum <= 10.6,
                    "layer {:?} row {} has width sum {}",
                    layer,
                    row_idx,
                    sum
                );
            }
        }
    }

    #[test]
    fn hit_test_centers_return_the_same_key() {
        let width = 1000.0;
        let top = 20.0;
        let row_height = 100.0;

        for layer in [Layer::Abc, Layer::Num, Layer::Sym] {
            let placed = place(layer, width, top, row_height);
            for (idx, key) in placed.iter().enumerate() {
                let cx = key.rect.x + key.rect.w / 2.0;
                let cy = key.rect.y + key.rect.h / 2.0;
                assert_eq!(
                    hit_test(&placed, cx, cy),
                    Some(idx),
                    "layer {:?}, key {} ({:?}) did not hit itself",
                    layer,
                    idx,
                    key.def.label
                );
            }
        }
    }

    #[test]
    fn backspace_and_arrows_repeat() {
        let mut saw_backspace = false;

        for layer in [Layer::Abc, Layer::Num, Layer::Sym] {
            for row in rows(layer) {
                for key in row {
                    if key.action == KeyAction::Named(Named::Backspace) {
                        saw_backspace = true;
                        assert!(key.repeat);
                    }

                    if matches!(
                        key.action,
                        KeyAction::Named(
                            Named::Left | Named::Up | Named::Down | Named::Right
                        )
                    ) {
                        assert!(key.repeat);
                    }
                }
            }
        }

        assert!(saw_backspace);
    }

    #[test]
    fn rect_contains_is_half_open_on_right_and_bottom() {
        let rect = Rect {
            x: 10.0,
            y: 20.0,
            w: 30.0,
            h: 40.0,
        };

        assert!(rect.contains(10.0, 20.0));
        assert!(rect.contains(39.9, 59.9));
        assert!(!rect.contains(40.0, 30.0));
        assert!(!rect.contains(20.0, 60.0));
        assert!(!rect.contains(9.9, 20.0));
        assert!(!rect.contains(10.0, 19.9));
    }

    #[test]
    fn place_uses_tenth_of_width_as_unit() {
        let placed = place(Layer::Abc, 100.0, 10.0, 20.0);
        let first = &placed[0];

        assert_eq!(first.rect.x, 0.0);
        assert_eq!(first.rect.y, 10.0);
        assert_eq!(first.rect.w, 10.0);
        assert_eq!(first.rect.h, 20.0);
        assert_eq!(first.def.label, "q");
    }

    #[test]
    fn letter_keys_have_shifted_uppercase() {
        let abc_rows = rows(Layer::Abc);
        assert_eq!(abc_rows[0][0].label, "q");
        assert_eq!(abc_rows[0][0].shifted, Some("Q".to_string()));
        assert_eq!(abc_rows[0][0].shifted_char, Some('Q'));

        assert_eq!(abc_rows[2][1].label, "z");
        assert_eq!(abc_rows[2][1].shifted, Some("Z".to_string()));
        assert_eq!(abc_rows[2][1].shifted_char, Some('Z'));
    }

    #[test]
    fn non_letter_char_keys_have_no_shifted_values() {
        for layer in [Layer::Abc, Layer::Num, Layer::Sym] {
            for row in rows(layer) {
                for key in row {
                    if let KeyAction::Char(c) = key.action {
                        if !c.is_ascii_alphabetic() {
                            assert_eq!(key.shifted, None);
                            assert_eq!(key.shifted_char, None);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn bottom_row_has_expected_layer_buttons() {
        let abc = rows(Layer::Abc);
        assert_eq!(abc[3][0].label, "123");
        assert_eq!(
            abc[3][0].action,
            KeyAction::SwitchLayer(Layer::Num)
        );

        let num = rows(Layer::Num);
        assert_eq!(num[3][0].label, "ABC");
        assert_eq!(
            num[3][0].action,
            KeyAction::SwitchLayer(Layer::Abc)
        );

        let sym = rows(Layer::Sym);
        assert_eq!(sym[3][0].label, "ABC");
        assert_eq!(
            sym[3][0].action,
            KeyAction::SwitchLayer(Layer::Abc)
        );
    }
}
