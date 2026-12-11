// SPDX-License-Identifier: GPL-3.0-or-later

//! The Omarchy Pocket-style legend shown on the deck while a gamepad
//! shoulder (L1 / R1) is held, mirrored from `duopad`'s layer file.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Window,
    Move,
    Workspace,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Legend {
    pub layer: Layer,
    pub title: &'static str,
    pub dpad: &'static str,
    /// Face buttons in Nintendo order: X (top), Y (left), A (right), B (bottom).
    pub faces: [(&'static str, &'static str); 4],
    pub l2: &'static str,
    pub r2: &'static str,
    pub start: &'static str,
    pub select: &'static str,
}

/// Change tracker for the polled layer file. `offer` reports whether the
/// polled value differs from the last one, so the app can skip waking the
/// UI thread (and repainting) on unchanged polls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayerTracker {
    current: Option<Layer>,
}

impl LayerTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn offer(&mut self, next: Option<Layer>) -> bool {
        let changed = next != self.current;
        self.current = next;
        changed
    }

    pub fn current(&self) -> Option<Layer> {
        self.current
    }
}

/// Parses the state `duopad` writes (`plain` has no legend).
pub fn parse(text: &str) -> Option<Layer> {
    match text.trim() {
        "window" => Some(Layer::Window),
        "move" => Some(Layer::Move),
        "workspace" => Some(Layer::Workspace),
        _ => None,
    }
}

pub fn of(layer: Layer) -> Legend {
    match layer {
        Layer::Window => Legend {
            layer,
            title: "Window",
            dpad: "Focus",
            faces: [
                ("X", "Full"),
                ("Y", "Split"),
                ("A", "Menu"),
                ("B", "Close"),
            ],
            l2: "Shrink",
            r2: "Grow",
            start: "Scroll",
            select: "Keys",
        },
        Layer::Move => Legend {
            layer,
            title: "Move",
            dpad: "Swap",
            faces: [
                ("X", "Max"),
                ("Y", "Flip"),
                ("A", "New"),
                ("B", "Reopen"),
            ],
            l2: "Pan",
            r2: "Pan",
            start: "Wallpaper",
            select: "Bar",
        },
        Layer::Workspace => Legend {
            layer,
            title: "Workspace",
            dpad: "Switch / Carry",
            faces: [("X", ""), ("Y", ""), ("A", ""), ("B", "")],
            l2: "",
            r2: "",
            start: "",
            select: "",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn tracker_reports_only_changes() {
        let mut t = LayerTracker::new();
        // Unchanged polls (including the initial None) do not fire.
        assert!(!t.offer(None));
        assert!(!t.offer(None));
        // A new layer fires once, then settles.
        assert!(t.offer(Some(Layer::Window)));
        assert_eq!(t.current(), Some(Layer::Window));
        assert!(!t.offer(Some(Layer::Window)));
        // Switching layers fires again.
        assert!(t.offer(Some(Layer::Move)));
        assert_eq!(t.current(), Some(Layer::Move));
        // Releasing the shoulder (back to None) fires once.
        assert!(t.offer(None));
        assert_eq!(t.current(), None);
        assert!(!t.offer(None));
    }

    #[test]
    fn parses_the_layers_and_ignores_plain() {
        assert_eq!(parse("window"), Some(Layer::Window));
        assert_eq!(parse("move\n"), Some(Layer::Move));
        assert_eq!(parse("workspace"), Some(Layer::Workspace));
        assert_eq!(parse("plain"), None);
        assert_eq!(parse(""), None);
    }

    #[test]
    fn window_layer_labels() {
        let l = of(Layer::Window);
        assert_eq!(l.title, "Window");
        assert_eq!(l.dpad, "Focus");
        assert_eq!(l.faces[0], ("X", "Full"));
        assert_eq!(l.faces[1], ("Y", "Split"));
        assert_eq!(l.faces[2], ("A", "Menu"));
        assert_eq!(l.faces[3], ("B", "Close"));
        assert_eq!((l.l2, l.r2), ("Shrink", "Grow"));
        assert_eq!((l.start, l.select), ("Scroll", "Keys"));
    }

    #[test]
    fn move_layer_labels() {
        let l = of(Layer::Move);
        assert_eq!(l.title, "Move");
        assert_eq!(l.dpad, "Swap");
        assert_eq!(l.faces[0].1, "Max");
        assert_eq!(l.faces[3].1, "Reopen");
        assert_eq!((l.start, l.select), ("Wallpaper", "Bar"));
    }

    #[test]
    fn workspace_layer_is_the_dpad_only() {
        let l = of(Layer::Workspace);
        assert_eq!(l.title, "Workspace");
        assert_eq!(l.dpad, "Switch / Carry");
        assert!(l.faces.iter().all(|(_, label)| label.is_empty()));
        assert_eq!((l.l2, l.r2, l.start, l.select), ("", "", "", ""));
    }
}
