
// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::Duration;

use lowerdeck_kimpanel::{Kimpanel, PanelEvent};

fn main() {
    let _panel = Kimpanel::spawn(|event| match event {
        PanelEvent::Updated(state) => {
            println!("{state:#?}");
        }
        PanelEvent::Error(err) => {
            eprintln!("kimpanel error: {err}");
        }
    });

    loop {
        std::thread::sleep(Duration::from_secs(60));
    }
}
