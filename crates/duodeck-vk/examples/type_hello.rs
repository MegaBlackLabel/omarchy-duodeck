
// SPDX-License-Identifier: GPL-3.0-or-later

use std::thread;
use std::time::Duration;

use duodeck_core::keys::char_to_us;
use duodeck_core::state::Output;
use duodeck_vk::VirtualKeyboard;

fn main() -> anyhow::Result<()> {
    let vk = VirtualKeyboard::spawn()?;
    thread::sleep(Duration::from_secs(2));

    for ch in "hello".chars() {
        if let Some((code, _shift)) = char_to_us(ch) {
            vk.emit(vec![
                Output::Key {
                    code,
                    pressed: true,
                },
                Output::Key {
                    code,
                    pressed: false,
                },
            ]);
            thread::sleep(Duration::from_millis(50));
        }
    }

    vk.emit(vec![Output::Text("¥".to_string())]);
    thread::sleep(Duration::from_millis(500));

    Ok(())
}
