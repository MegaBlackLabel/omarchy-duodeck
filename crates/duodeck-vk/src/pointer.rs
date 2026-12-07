// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use anyhow::{anyhow, Result};
use log::{debug, warn};

use wayland_client::{
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_pointer, wl_registry, wl_seat},
    Connection, Dispatch, Proxy, QueueHandle,
};
use wayland_protocols_wlr::virtual_pointer::v1::client::{
    zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1,
    zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1,
};

#[allow(unused_imports)]
use duodeck_core::trackpad::{Button, PointerOut};

enum Command {
    Emit(Vec<PointerOut>),
    Shutdown,
}

pub struct VirtualPointer {
    tx: Sender<Command>,
    handle: Option<JoinHandle<()>>,
}

impl VirtualPointer {
    pub fn spawn() -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<()>>();

        let handle = thread::Builder::new()
            .name("duodeck-vp".into())
            .spawn(move || {
                if let Err(e) = run(rx, &ready_tx) {
                    warn!("virtual pointer thread exited with error: {e:#}");
                    let _ = ready_tx.send(Err(anyhow!("{e:#}")));
                }
            })?;

        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                tx,
                handle: Some(handle),
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err(anyhow!("virtual pointer thread exited before ready")),
        }
    }

    pub fn emit(&self, outs: Vec<PointerOut>) {
        let _ = self.tx.send(Command::Emit(outs));
    }
}

impl Drop for VirtualPointer {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Shutdown);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

struct PState;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for PState {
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

impl Dispatch<wl_seat::WlSeat, ()> for PState {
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

wayland_client::delegate_noop!(PState: ignore ZwlrVirtualPointerManagerV1);
wayland_client::delegate_noop!(PState: ignore ZwlrVirtualPointerV1);

fn run(rx: Receiver<Command>, ready: &Sender<Result<()>>) -> Result<()> {
    let conn = Connection::connect_to_env()?;
    let (globals, mut event_queue) = registry_queue_init::<PState>(&conn)?;
    let mut state = PState;
    event_queue.roundtrip(&mut state)?;

    let qh = event_queue.handle();
    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=9, ())?;
    let manager: ZwlrVirtualPointerManagerV1 = globals.bind(&qh, 1..=2, ())?;
    let vp = manager.create_virtual_pointer(Some(&seat), &qh, ());

    ready
        .send(Ok(()))
        .map_err(|_| anyhow!("virtual pointer spawner dropped before ready"))?;

    let start = Instant::now();

    loop {
        let cmd = match rx.recv() {
            Ok(c) => c,
            Err(_) => break,
        };

        match cmd {
            Command::Emit(outs) => {
                let time = start.elapsed().as_millis() as u32;
                for out in outs {
                    match out {
                        PointerOut::Motion { dx, dy } => {
                            debug!("vp: motion dx={dx} dy={dy}");
                            vp.motion(time, dx, dy);
                            vp.frame();
                        }
                        PointerOut::Button { button, pressed } => {
                            if pressed {
                                // The deck touch that triggers this click refocuses
                                // the seat to the deck surface first. A zero-delta
                                // motion re-runs the hit test at the cursor, so the
                                // click goes to the panel/menu actually under it.
                                vp.motion(time, 0.0, 0.0);
                                vp.frame();
                            }
                            let st = if pressed {
                                wl_pointer::ButtonState::Pressed
                            } else {
                                wl_pointer::ButtonState::Released
                            };
                            debug!(
                                "vp: button code={} pressed={pressed}",
                                button.code()
                            );
                            vp.button(time, button.code(), st);
                            vp.frame();
                        }
                        PointerOut::Scroll { dx, dy } => {
                            debug!("vp: scroll dx={dx} dy={dy}");
                            vp.axis_source(wl_pointer::AxisSource::Finger);
                            if dy != 0.0 {
                                vp.axis(time, wl_pointer::Axis::VerticalScroll, dy);
                            }
                            if dx != 0.0 {
                                vp.axis(time, wl_pointer::Axis::HorizontalScroll, dx);
                            }
                            vp.frame();
                        }
                        PointerOut::ScrollDiscrete { dx, dy } => {
                            debug!("vp: scroll discrete dx={dx} dy={dy}");
                            vp.axis_source(wl_pointer::AxisSource::Wheel);
                            for (axis, steps) in [
                                (wl_pointer::Axis::VerticalScroll, dy),
                                (wl_pointer::Axis::HorizontalScroll, dx),
                            ] {
                                if steps != 0 {
                                    let value = 15.0 * steps as f64;
                                    if vp.version() >= 2 {
                                        vp.axis_discrete(time, axis, value, steps);
                                    } else {
                                        vp.axis(time, axis, value);
                                    }
                                }
                            }
                            vp.frame();
                        }
                        // The app consumes flicks before emitting to the
                        // pointer; they never reach this queue in practice.
                        PointerOut::Flick(_) => {}
                        PointerOut::ScrollStop => {
                            debug!("vp: scroll stop");
                            vp.axis_source(wl_pointer::AxisSource::Finger);
                            vp.axis_stop(time, wl_pointer::Axis::VerticalScroll);
                            vp.axis_stop(time, wl_pointer::Axis::HorizontalScroll);
                            vp.frame();
                        }
                    }
                }
                conn.flush()?;
            }
            Command::Shutdown => {
                vp.destroy();
                let _ = conn.flush();
                break;
            }
        }
    }

    Ok(())
}
