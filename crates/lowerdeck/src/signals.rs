// SPDX-License-Identifier: GPL-3.0-or-later

//! SIGUSR1 / SIGUSR2 show-hide, the same convention as wvkbd.
//!
//! The handler only stores the signal number; a GPUI task polls it, so the
//! Wayland surface is never touched from a signal handler.

use std::sync::atomic::{AtomicI32, Ordering};

use lowerdeck_core::visibility::{signal_visibility, VisibilitySignal, SIGUSR1, SIGUSR2};

static PENDING: AtomicI32 = AtomicI32::new(0);

extern "C" fn on_usr1(_: i32) {
    PENDING.store(SIGUSR1, Ordering::Relaxed);
}

extern "C" fn on_usr2(_: i32) {
    PENDING.store(SIGUSR2, Ordering::Relaxed);
}

extern "C" {
    fn signal(signum: i32, handler: extern "C" fn(i32)) -> usize;
}

pub fn install() {
    unsafe {
        signal(SIGUSR1, on_usr1);
        signal(SIGUSR2, on_usr2);
    }
}

pub fn take_pending() -> Option<VisibilitySignal> {
    let signal = PENDING.swap(0, Ordering::Relaxed);
    if signal == 0 {
        None
    } else {
        signal_visibility(signal)
    }
}
