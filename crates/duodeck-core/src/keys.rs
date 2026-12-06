
// SPDX-License-Identifier: GPL-3.0-or-later

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Named {
    Backspace,
    Enter,
    Tab,
    Escape,
    Space,
    Left,
    Up,
    Down,
    Right,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Modifier {
    Shift,
    Ctrl,
    Alt,
    Super,
}

pub const KEY_ESC: u32 = 1;
pub const KEY_1: u32 = 2;
pub const KEY_2: u32 = 3;
pub const KEY_3: u32 = 4;
pub const KEY_4: u32 = 5;
pub const KEY_5: u32 = 6;
pub const KEY_6: u32 = 7;
pub const KEY_7: u32 = 8;
pub const KEY_8: u32 = 9;
pub const KEY_9: u32 = 10;
pub const KEY_0: u32 = 11;
pub const KEY_MINUS: u32 = 12;
pub const KEY_EQUAL: u32 = 13;
pub const KEY_BACKSPACE: u32 = 14;
pub const KEY_TAB: u32 = 15;
pub const KEY_Q: u32 = 16;
pub const KEY_W: u32 = 17;
pub const KEY_E: u32 = 18;
pub const KEY_R: u32 = 19;
pub const KEY_T: u32 = 20;
pub const KEY_Y: u32 = 21;
pub const KEY_U: u32 = 22;
pub const KEY_I: u32 = 23;
pub const KEY_O: u32 = 24;
pub const KEY_P: u32 = 25;
pub const KEY_LEFTBRACE: u32 = 26;
pub const KEY_RIGHTBRACE: u32 = 27;
pub const KEY_ENTER: u32 = 28;
pub const KEY_LEFTCTRL: u32 = 29;
pub const KEY_A: u32 = 30;
pub const KEY_S: u32 = 31;
pub const KEY_D: u32 = 32;
pub const KEY_F: u32 = 33;
pub const KEY_G: u32 = 34;
pub const KEY_H: u32 = 35;
pub const KEY_J: u32 = 36;
pub const KEY_K: u32 = 37;
pub const KEY_L: u32 = 38;
pub const KEY_SEMICOLON: u32 = 39;
pub const KEY_APOSTROPHE: u32 = 40;
pub const KEY_GRAVE: u32 = 41;
pub const KEY_LEFTSHIFT: u32 = 42;
pub const KEY_BACKSLASH: u32 = 43;
pub const KEY_Z: u32 = 44;
pub const KEY_X: u32 = 45;
pub const KEY_C: u32 = 46;
pub const KEY_V: u32 = 47;
pub const KEY_B: u32 = 48;
pub const KEY_N: u32 = 49;
pub const KEY_M: u32 = 50;
pub const KEY_COMMA: u32 = 51;
pub const KEY_DOT: u32 = 52;
pub const KEY_SLASH: u32 = 53;
pub const KEY_LEFTALT: u32 = 56;
pub const KEY_SPACE: u32 = 57;
pub const KEY_HOME: u32 = 102;
pub const KEY_UP: u32 = 103;
pub const KEY_PAGEUP: u32 = 104;
pub const KEY_LEFT: u32 = 105;
pub const KEY_RIGHT: u32 = 106;
pub const KEY_END: u32 = 107;
pub const KEY_DOWN: u32 = 108;
pub const KEY_PAGEDOWN: u32 = 109;
pub const KEY_DELETE: u32 = 111;
pub const KEY_LEFTMETA: u32 = 125;

pub const MOD_SHIFT: u32 = 1;
pub const MOD_CAPS: u32 = 2;
pub const MOD_CTRL: u32 = 4;
pub const MOD_ALT: u32 = 8;
pub const MOD_SUPER: u32 = 64;

pub fn named_code(n: Named) -> u32 {
    match n {
        Named::Backspace => KEY_BACKSPACE,
        Named::Enter => KEY_ENTER,
        Named::Tab => KEY_TAB,
        Named::Escape => KEY_ESC,
        Named::Space => KEY_SPACE,
        Named::Left => KEY_LEFT,
        Named::Up => KEY_UP,
        Named::Down => KEY_DOWN,
        Named::Right => KEY_RIGHT,
        Named::Delete => KEY_DELETE,
        Named::Home => KEY_HOME,
        Named::End => KEY_END,
        Named::PageUp => KEY_PAGEUP,
        Named::PageDown => KEY_PAGEDOWN,
    }
}

pub fn modifier_code(m: Modifier) -> u32 {
    match m {
        Modifier::Shift => KEY_LEFTSHIFT,
        Modifier::Ctrl => KEY_LEFTCTRL,
        Modifier::Alt => KEY_LEFTALT,
        Modifier::Super => KEY_LEFTMETA,
    }
}

pub fn char_to_us(c: char) -> Option<(u32, bool)> {
    match c {
        'a' => Some((KEY_A, false)),
        'b' => Some((KEY_B, false)),
        'c' => Some((KEY_C, false)),
        'd' => Some((KEY_D, false)),
        'e' => Some((KEY_E, false)),
        'f' => Some((KEY_F, false)),
        'g' => Some((KEY_G, false)),
        'h' => Some((KEY_H, false)),
        'i' => Some((KEY_I, false)),
        'j' => Some((KEY_J, false)),
        'k' => Some((KEY_K, false)),
        'l' => Some((KEY_L, false)),
        'm' => Some((KEY_M, false)),
        'n' => Some((KEY_N, false)),
        'o' => Some((KEY_O, false)),
        'p' => Some((KEY_P, false)),
        'q' => Some((KEY_Q, false)),
        'r' => Some((KEY_R, false)),
        's' => Some((KEY_S, false)),
        't' => Some((KEY_T, false)),
        'u' => Some((KEY_U, false)),
        'v' => Some((KEY_V, false)),
        'w' => Some((KEY_W, false)),
        'x' => Some((KEY_X, false)),
        'y' => Some((KEY_Y, false)),
        'z' => Some((KEY_Z, false)),

        'A' => Some((KEY_A, true)),
        'B' => Some((KEY_B, true)),
        'C' => Some((KEY_C, true)),
        'D' => Some((KEY_D, true)),
        'E' => Some((KEY_E, true)),
        'F' => Some((KEY_F, true)),
        'G' => Some((KEY_G, true)),
        'H' => Some((KEY_H, true)),
        'I' => Some((KEY_I, true)),
        'J' => Some((KEY_J, true)),
        'K' => Some((KEY_K, true)),
        'L' => Some((KEY_L, true)),
        'M' => Some((KEY_M, true)),
        'N' => Some((KEY_N, true)),
        'O' => Some((KEY_O, true)),
        'P' => Some((KEY_P, true)),
        'Q' => Some((KEY_Q, true)),
        'R' => Some((KEY_R, true)),
        'S' => Some((KEY_S, true)),
        'T' => Some((KEY_T, true)),
        'U' => Some((KEY_U, true)),
        'V' => Some((KEY_V, true)),
        'W' => Some((KEY_W, true)),
        'X' => Some((KEY_X, true)),
        'Y' => Some((KEY_Y, true)),
        'Z' => Some((KEY_Z, true)),

        '1' => Some((KEY_1, false)),
        '2' => Some((KEY_2, false)),
        '3' => Some((KEY_3, false)),
        '4' => Some((KEY_4, false)),
        '5' => Some((KEY_5, false)),
        '6' => Some((KEY_6, false)),
        '7' => Some((KEY_7, false)),
        '8' => Some((KEY_8, false)),
        '9' => Some((KEY_9, false)),
        '0' => Some((KEY_0, false)),

        '!' => Some((KEY_1, true)),
        '@' => Some((KEY_2, true)),
        '#' => Some((KEY_3, true)),
        '$' => Some((KEY_4, true)),
        '%' => Some((KEY_5, true)),
        '^' => Some((KEY_6, true)),
        '&' => Some((KEY_7, true)),
        '*' => Some((KEY_8, true)),
        '(' => Some((KEY_9, true)),
        ')' => Some((KEY_0, true)),

        ' ' => Some((KEY_SPACE, false)),
        '`' => Some((KEY_GRAVE, false)),
        '~' => Some((KEY_GRAVE, true)),
        '-' => Some((KEY_MINUS, false)),
        '_' => Some((KEY_MINUS, true)),
        '=' => Some((KEY_EQUAL, false)),
        '+' => Some((KEY_EQUAL, true)),
        '[' => Some((KEY_LEFTBRACE, false)),
        '{' => Some((KEY_LEFTBRACE, true)),
        ']' => Some((KEY_RIGHTBRACE, false)),
        '}' => Some((KEY_RIGHTBRACE, true)),
        '\\' => Some((KEY_BACKSLASH, false)),
        '|' => Some((KEY_BACKSLASH, true)),
        ';' => Some((KEY_SEMICOLON, false)),
        ':' => Some((KEY_SEMICOLON, true)),
        '\'' => Some((KEY_APOSTROPHE, false)),
        '"' => Some((KEY_APOSTROPHE, true)),
        ',' => Some((KEY_COMMA, false)),
        '<' => Some((KEY_COMMA, true)),
        '.' => Some((KEY_DOT, false)),
        '>' => Some((KEY_DOT, true)),
        '/' => Some((KEY_SLASH, false)),
        '?' => Some((KEY_SLASH, true)),

        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_codes_are_correct() {
        assert_eq!(named_code(Named::Backspace), KEY_BACKSPACE);
        assert_eq!(named_code(Named::Enter), KEY_ENTER);
        assert_eq!(named_code(Named::Tab), KEY_TAB);
        assert_eq!(named_code(Named::Escape), KEY_ESC);
        assert_eq!(named_code(Named::Space), KEY_SPACE);
        assert_eq!(named_code(Named::Left), KEY_LEFT);
        assert_eq!(named_code(Named::Up), KEY_UP);
        assert_eq!(named_code(Named::Down), KEY_DOWN);
        assert_eq!(named_code(Named::Right), KEY_RIGHT);
        assert_eq!(named_code(Named::Delete), KEY_DELETE);
        assert_eq!(named_code(Named::Home), KEY_HOME);
        assert_eq!(named_code(Named::End), KEY_END);
        assert_eq!(named_code(Named::PageUp), KEY_PAGEUP);
        assert_eq!(named_code(Named::PageDown), KEY_PAGEDOWN);
    }

    #[test]
    fn modifier_codes_are_correct() {
        assert_eq!(modifier_code(Modifier::Shift), KEY_LEFTSHIFT);
        assert_eq!(modifier_code(Modifier::Ctrl), KEY_LEFTCTRL);
        assert_eq!(modifier_code(Modifier::Alt), KEY_LEFTALT);
        assert_eq!(modifier_code(Modifier::Super), KEY_LEFTMETA);
    }

    #[test]
    fn standard_constants_are_correct() {
        assert_eq!(KEY_ESC, 1);
        assert_eq!(KEY_0, 11);
        assert_eq!(KEY_BACKSPACE, 14);
        assert_eq!(KEY_ENTER, 28);
        assert_eq!(KEY_LEFTCTRL, 29);
        assert_eq!(KEY_LEFTSHIFT, 42);
        assert_eq!(KEY_SPACE, 57);
        assert_eq!(KEY_PAGEDOWN, 109);
        assert_eq!(KEY_DELETE, 111);
        assert_eq!(KEY_LEFTMETA, 125);
    }

    #[test]
    fn char_to_us_maps_letters() {
        assert_eq!(char_to_us('a'), Some((KEY_A, false)));
        assert_eq!(char_to_us('z'), Some((KEY_Z, false)));
        assert_eq!(char_to_us('A'), Some((KEY_A, true)));
        assert_eq!(char_to_us('Z'), Some((KEY_Z, true)));
        assert_eq!(char_to_us('q'), Some((KEY_Q, false)));
        assert_eq!(char_to_us('Q'), Some((KEY_Q, true)));
    }

    #[test]
    fn char_to_us_maps_digits() {
        assert_eq!(char_to_us('1'), Some((KEY_1, false)));
        assert_eq!(char_to_us('9'), Some((KEY_9, false)));
        assert_eq!(char_to_us('0'), Some((KEY_0, false)));
        assert_eq!(char_to_us(' '), Some((KEY_SPACE, false)));
    }

    #[test]
    fn char_to_us_maps_unshifted_punctuation() {
        assert_eq!(char_to_us('`'), Some((KEY_GRAVE, false)));
        assert_eq!(char_to_us('-'), Some((KEY_MINUS, false)));
        assert_eq!(char_to_us('='), Some((KEY_EQUAL, false)));
        assert_eq!(char_to_us('['), Some((KEY_LEFTBRACE, false)));
        assert_eq!(char_to_us(']'), Some((KEY_RIGHTBRACE, false)));
        assert_eq!(char_to_us('\\'), Some((KEY_BACKSLASH, false)));
        assert_eq!(char_to_us(';'), Some((KEY_SEMICOLON, false)));
        assert_eq!(char_to_us('\''), Some((KEY_APOSTROPHE, false)));
        assert_eq!(char_to_us(','), Some((KEY_COMMA, false)));
        assert_eq!(char_to_us('.'), Some((KEY_DOT, false)));
        assert_eq!(char_to_us('/'), Some((KEY_SLASH, false)));
    }

    #[test]
    fn char_to_us_maps_shifted_punctuation() {
        assert_eq!(char_to_us('!'), Some((KEY_1, true)));
        assert_eq!(char_to_us('@'), Some((KEY_2, true)));
        assert_eq!(char_to_us('#'), Some((KEY_3, true)));
        assert_eq!(char_to_us('$'), Some((KEY_4, true)));
        assert_eq!(char_to_us('%'), Some((KEY_5, true)));
        assert_eq!(char_to_us('^'), Some((KEY_6, true)));
        assert_eq!(char_to_us('&'), Some((KEY_7, true)));
        assert_eq!(char_to_us('*'), Some((KEY_8, true)));
        assert_eq!(char_to_us('('), Some((KEY_9, true)));
        assert_eq!(char_to_us(')'), Some((KEY_0, true)));
        assert_eq!(char_to_us('~'), Some((KEY_GRAVE, true)));
        assert_eq!(char_to_us('_'), Some((KEY_MINUS, true)));
        assert_eq!(char_to_us('+'), Some((KEY_EQUAL, true)));
        assert_eq!(char_to_us('{'), Some((KEY_LEFTBRACE, true)));
        assert_eq!(char_to_us('}'), Some((KEY_RIGHTBRACE, true)));
        assert_eq!(char_to_us('|'), Some((KEY_BACKSLASH, true)));
        assert_eq!(char_to_us(':'), Some((KEY_SEMICOLON, true)));
        assert_eq!(char_to_us('"'), Some((KEY_APOSTROPHE, true)));
        assert_eq!(char_to_us('<'), Some((KEY_COMMA, true)));
        assert_eq!(char_to_us('>'), Some((KEY_DOT, true)));
        assert_eq!(char_to_us('?'), Some((KEY_SLASH, true)));
    }

    #[test]
    fn char_to_us_rejects_non_us_layout_chars() {
        assert_eq!(char_to_us('¥'), None);
        assert_eq!(char_to_us('£'), None);
        assert_eq!(char_to_us('•'), None);
        assert_eq!(char_to_us('あ'), None);
        assert_eq!(char_to_us('\n'), None);
    }

    #[test]
    fn modifier_masks_are_correct() {
        assert_eq!(MOD_SHIFT, 1);
        assert_eq!(MOD_CAPS, 2);
        assert_eq!(MOD_CTRL, 4);
        assert_eq!(MOD_ALT, 8);
        assert_eq!(MOD_SUPER, 64);
    }
}
