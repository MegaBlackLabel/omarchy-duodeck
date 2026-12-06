#![cfg(any(target_os = "linux", target_os = "freebsd"))]
mod linux;

pub use linux::{current_platform, linux_platform};

/// omarchy-lowerdeck patch: raw, per-finger wl_touch events.
///
/// GPUI core only exposes recognized gestures (tap/long-press/drag) to
/// elements. An on-screen keyboard needs every finger's down/motion/up
/// immediately, so the Wayland client calls this hook (on the main thread)
/// for each wl_touch event before handing it to the window.
pub mod raw_touch {
    use std::cell::RefCell;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum RawTouchPhase {
        Down,
        Motion,
        Up,
        /// The compositor cancelled every active touch (id is -1).
        Cancel,
    }

    /// Surface-local logical coordinates.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct RawTouch {
        pub id: i64,
        pub phase: RawTouchPhase,
        pub x: f32,
        pub y: f32,
    }

    thread_local! {
        static HOOK: RefCell<Option<Box<dyn Fn(RawTouch)>>> = RefCell::new(None);
    }

    /// Install the hook (replaces any previous one). Call on the main thread.
    pub fn set_raw_touch_hook(f: impl Fn(RawTouch) + 'static) {
        HOOK.with(|h| *h.borrow_mut() = Some(Box::new(f)));
    }

    pub(crate) fn emit(t: RawTouch) {
        HOOK.with(|h| {
            if let Some(f) = h.borrow().as_ref() {
                f(t);
            }
        });
    }
}

/// omarchy-lowerdeck patch: map the layer surface on or off the output.
///
/// Hiding keeps the surface, its renderer and the app state alive; the
/// compositor just stops showing and hit-testing it (it is placed far below
/// the output). Showing restores the original anchor and margins.
pub mod layer_visibility {
    use std::cell::RefCell;

    thread_local! {
        static HOOK: RefCell<Option<Box<dyn Fn(bool)>>> = RefCell::new(None);
    }

    /// Install the hook (replaces any previous one). Call on the main thread.
    pub fn set_hook(f: impl Fn(bool) + 'static) {
        HOOK.with(|h| *h.borrow_mut() = Some(Box::new(f)));
    }

    /// Show (`true`) or hide (`false`) the registered layer surface.
    /// Must run on the Wayland/main thread.
    pub fn request(visible: bool) {
        HOOK.with(|h| {
            if let Some(f) = h.borrow().as_ref() {
                f(visible);
            }
        });
    }
}

/// omarchy-lowerdeck patch: remake a layer-shell role so the surface
/// is mapped last (top) among overlay peers on its output.
pub mod layer_restack {
    use std::cell::RefCell;

    thread_local! {
        static HOOK: RefCell<Option<Box<dyn Fn()>>> = RefCell::new(None);
    }

    /// Install the hook (replaces any previous one). Call on the main thread.
    pub fn set_hook(f: impl Fn() + 'static) {
        HOOK.with(|h| *h.borrow_mut() = Some(Box::new(f)));
    }

    /// Remake the registered layer surface. Must run on the Wayland/main thread.
    pub fn request() {
        HOOK.with(|h| {
            if let Some(f) = h.borrow().as_ref() {
                f();
            }
        });
    }
}
