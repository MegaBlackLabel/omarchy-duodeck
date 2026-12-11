
// SPDX-License-Identifier: GPL-3.0-or-later

pub mod pointer;
pub use pointer::VirtualPointer;

use std::io::Write;
use std::os::fd::AsFd;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use anyhow::{anyhow, Result};
use duodeck_core::state::Output;
use wayland_client::{
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_registry, wl_seat},
    Connection, Dispatch, QueueHandle,
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};
use xkbcommon::xkb;

pub enum Command {
    Emit(Vec<Output>),
    Shutdown,
}

pub struct VirtualKeyboard {
    tx: Sender<Command>,
    handle: Option<JoinHandle<()>>,
}

impl VirtualKeyboard {
    /// Connects to `$WAYLAND_DISPLAY` on a new thread, binds `wl_seat` and
    /// `zwp_virtual_keyboard_manager_v1`, creates the virtual keyboard and uploads
    /// the base keymap. Returns `Err` if the connection or required globals are
    /// missing.
    pub fn spawn() -> Result<Self> {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<()>>();

        let handle = thread::Builder::new()
            .name("duodeck-vk".into())
            .spawn(move || {
                if let Err(e) = run(cmd_rx, &ready_tx) {
                    log::warn!("duodeck-vk thread failed: {e:#}");
                    let _ = ready_tx.send(Err(e));
                }
            })?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                tx: cmd_tx,
                handle: Some(handle),
            }),
            Ok(Err(e)) => {
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                let _ = handle.join();
                Err(anyhow!("duodeck-vk thread exited before becoming ready"))
            }
        }
    }

    /// Queues outputs for emission. This does not block.
    pub fn emit(&self, outputs: Vec<Output>) {
        let _ = self.tx.send(Command::Emit(outputs));
    }
}

impl Drop for VirtualKeyboard {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Shutdown);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

struct State;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        _event: wl_registry::Event,
        _data: &GlobalListContents,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        _state: &mut Self,
        _proxy: &wl_seat::WlSeat,
        _event: wl_seat::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

wayland_client::delegate_noop!(State: ignore ZwpVirtualKeyboardManagerV1);
wayland_client::delegate_noop!(State: ignore ZwpVirtualKeyboardV1);

fn run(rx: Receiver<Command>, ready: &Sender<Result<()>>) -> Result<()> {
    let start = Instant::now();

    let conn = Connection::connect_to_env()?;
    let (globals, mut event_queue) = registry_queue_init::<State>(&conn)?;
    let mut state = State;
    event_queue.roundtrip(&mut state)?;

    let qh = event_queue.handle();
    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=9, ())?;
    let manager: ZwpVirtualKeyboardManagerV1 = globals.bind(&qh, 1..=1, ())?;
    let vk = manager.create_virtual_keyboard(&seat, &qh, ());

    let base_keymap = build_base_keymap()?;
    upload_keymap(&conn, &vk, &base_keymap)?;

    ready
        .send(Ok(()))
        .map_err(|_| anyhow!("duodeck-vk spawn receiver disappeared"))?;

    loop {
        let command = match rx.recv() {
            Ok(command) => command,
            Err(_) => break,
        };

        match command {
            Command::Shutdown => break,
            Command::Emit(outputs) => {
                for output in outputs {
                    match output {
                        Output::Key { code, pressed } => {
                            // Space on the base keymap stayed latched in the
                            // compositor's key state: fcitx repeated it forever
                            // (the candidate list scrolled by itself).
                            log::debug!("vk wire key {code} {}", if pressed { 1 } else { 0 });
                            vk.key(now_ms(start), code, if pressed { 1 } else { 0 });
                            let _ = conn.flush();
                            if !pressed && code == 57 {
                                // Hyprland 0.57 orphans a key's repeat timer
                                // across the fcitx IME grab (issues #15968,
                                // #16275): Space stayed repeating and the
                                // candidates scrolled. A later key press stops
                                // the runaway; a bare Shift does nothing to the
                                // IME; KEY_UNKNOWN (240) is the least likely to
                                // be interpreted (F24 and Shift closed the table).
                                std::thread::sleep(std::time::Duration::from_millis(25));
                                vk.key(now_ms(start), 240, 0);
                                let _ = conn.flush();
                            }
                        }
                        Output::Modifiers { depressed, locked } => {
                            vk.modifiers(depressed, 0, locked, 0);
                        }
                        Output::Text(text) => {
                            for ch in text.chars() {
                                if let Err(e) = emit_text_char(&conn, &vk, start, ch)
                                {
                                    log::warn!("failed to emit text character {ch:?}: {e:#}");
                                }
                            }
                        }
                        Output::SwitchedLayer(_) | Output::ImeToggle | Output::Hide => {}
                    }
                }
            }
        }

        if let Err(e) = conn.flush() {
            log::warn!("failed to flush Wayland connection: {e}");
        }
        if let Err(e) = event_queue.dispatch_pending(&mut state) {
            log::warn!("failed to dispatch pending Wayland events: {e}");
        }
    }

    Ok(())
}

fn build_base_keymap() -> Result<String> {
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let keymap = xkb::Keymap::new_from_names(
        &context,
        "",
        "",
        "us",
        "",
        None,
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
    .ok_or_else(|| anyhow!("failed to compile base XKB keymap"))?;

    let text = keymap.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1);
    Ok(add_symbol_keys(&text))
}

/// Adds the layout's non-US symbols (¥ £ •) to spare evdev keycodes
/// 242/243/244 (xkb <I250>-<I252>) in the generated US keymap text, so
/// they can be typed without per-character keymap switching (which races
/// Hyprland's asynchronous keymap apply: rapid symbols all came out as
/// the first one). Keys are numeric keysyms, matching what
/// `utf32_to_keysym` produced for the old path (yen/sterling/U2022).
fn add_symbol_keys(text: &str) -> String {
    let Some(last) = text.rfind("};") else {
        return text.to_string();
    };
    let Some(prev) = text[..last].rfind("};") else {
        return text.to_string();
    };
    format!(
        "{}    key <I250> {{[ 0xa5 ]}};\n    key <I251> {{[ 0xa3 ]}};\n    key <I252> {{[ 0x1002022 ]}};\n{}",
        &text[..prev],
        &text[prev..]
    )
}

/// Evdev codes carrying ¥ (£ •) in the keymap from `add_symbol_keys`.
fn symbol_keycode(ch: char) -> Option<u32> {
    match ch {
        '¥' => Some(242),
        '£' => Some(243),
        '•' => Some(244),
        _ => None,
    }
}

fn upload_keymap(conn: &Connection, vk: &ZwpVirtualKeyboardV1, keymap: &str) -> Result<()> {
    let mut bytes = keymap.as_bytes().to_vec();
    bytes.push(0);
    let size = bytes.len() as u32;

    let memfd = memfd::MemfdOptions::default().create("duodeck-keymap")?;
    {
        let mut file = memfd.as_file();
        file.write_all(&bytes)?;
        file.flush()?;
    }

    let file = memfd.as_file();
    let fd = file.as_fd();
    vk.keymap(1, fd, size);
    conn.flush()?;

    Ok(())
}

fn emit_text_char(
    conn: &Connection,
    vk: &ZwpVirtualKeyboardV1,
    start: Instant,
    ch: char,
) -> Result<()> {
    let Some(code) = symbol_keycode(ch) else {
        log::warn!("duodeck-vk: no keycode for char {ch:?}, skipping");
        return Ok(());
    };
    vk.key(now_ms(start), code, 1);
    vk.key(now_ms(start), code, 0);
    conn.flush()?;
    Ok(())
}

fn now_ms(start: Instant) -> u32 {
    start.elapsed().as_millis().min(u32::MAX as u128) as u32
}


