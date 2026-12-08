// SPDX-License-Identifier: GPL-3.0-or-later

//! The Omarchy Pocket legend drawn over the deck while L1/R1 is held.

use gpui::prelude::*;
use gpui::{div, px, rgba, Div, FontWeight, SharedString};

use duodeck_core::legend::{self, Layer};

use crate::keyboard::Keyboard;

fn text(k: &Keyboard, body: &str, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .text_color(rgba(color))
        .font_family(SharedString::from(k.config.font_family.clone()))
        .font_weight(FontWeight(k.config.font_weight as f32))
        .child(SharedString::from(body.to_string()))
}

fn pill(k: &Keyboard, body: &str, w: f32, h: f32, lit: bool) -> Div {
    let fill = if lit { k.theme.key_toggled } else { k.theme.key_fill };
    let border = if lit { k.theme.accent } else { k.theme.key_border };
    div()
        .w(px(w))
        .h(px(h))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(k.config.corner_radius))
        .border_1()
        .border_color(rgba(border.to_u32_rgba()))
        .bg(rgba(fill.to_u32_rgba()))
        .child(text(
            k,
            body,
            k.config.small_font_size,
            k.theme.text.to_u32_rgba(),
        ))
}

fn face(k: &Keyboard, letter: &str, label: &str, d: f32) -> Div {
    let mut column = div()
        .w(px(d * 1.6))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.));
    column = column.child(
        div()
            .w(px(d))
            .h(px(d))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(d / 2.0))
            .border_1()
            .border_color(rgba(k.theme.key_border.to_u32_rgba()))
            .bg(rgba(k.theme.key_fill.to_u32_rgba()))
            .child(text(
                k,
                letter,
                k.config.small_font_size,
                k.theme.text_dim.to_u32_rgba(),
            )),
    );
    if !label.is_empty() {
        column = column.child(text(
            k,
            label,
            k.config.small_font_size,
            k.theme.text.to_u32_rgba(),
        ));
    }
    column
}

fn place(child: Div, x: f32, y: f32) -> Div {
    div().absolute().left(px(x)).top(px(y)).child(child)
}

pub fn render(k: &Keyboard, layer: Layer) -> Div {
    let w = k.width;
    let h = k.height;
    let l = legend::of(layer);
    let window = matches!(layer, Layer::Window);
    let move_layer = matches!(layer, Layer::Move);
    let workspace = matches!(layer, Layer::Workspace);

    let mut root = div()
        .absolute()
        .left(px(0.))
        .top(px(0.))
        .w(px(w))
        .h(px(h))
        .bg(rgba(k.theme.panel_bg.to_u32_rgba()));

    // Title in the middle.
    root = root.child(
        div()
            .absolute()
            .left(px(0.))
            .top(px(h * 0.36))
            .w(px(w))
            .flex()
            .justify_center()
            .child(text(
                k,
                l.title,
                k.config.font_size * 1.5,
                k.theme.text.to_u32_rgba(),
            )),
    );

    // Shoulders along the top: L1 L2 ... R2 R1.
    let pw = w * 0.10;
    let ph = h * 0.055;
    root = root.child(
        div()
            .absolute()
            .left(px(w * 0.05))
            .top(px(h * 0.03))
            .child(pill(k, "L1", pw, ph, window || workspace)),
    );
    root = root.child(
        div()
            .absolute()
            .left(px(w * 0.17))
            .top(px(h * 0.03))
            .child(pill(k, "L2", pw, ph, false)),
    );
    root = root.child(
        div()
            .absolute()
            .left(px(w * 0.73))
            .top(px(h * 0.03))
            .child(pill(k, "R2", pw, ph, false)),
    );
    root = root.child(
        div()
            .absolute()
            .left(px(w * 0.85))
            .top(px(h * 0.03))
            .child(pill(k, "R1", pw, ph, move_layer || workspace)),
    );

    // Trigger labels under the shoulders.
    if !l.l2.is_empty() {
        root = root.child(place(
            text(
                k,
                l.l2,
                k.config.small_font_size,
                k.theme.text_dim.to_u32_rgba(),
            ),
            w * 0.05,
            h * 0.10,
        ));
    }
    if !l.r2.is_empty() {
        root = root.child(place(
            text(
                k,
                l.r2,
                k.config.small_font_size,
                k.theme.text_dim.to_u32_rgba(),
            ),
            w * 0.73,
            h * 0.10,
        ));
    }

    // D-pad cross on the left, with its layer verb below.
    let cx = w * 0.26;
    let cy = h * 0.44;
    let aw = w * 0.05;
    let ah = h * 0.07;
    let arms = [
        ("\u{2191}", cx - aw / 2.0, cy - ah * 1.5),
        ("\u{2193}", cx - aw / 2.0, cy + ah * 0.5),
        ("\u{2190}", cx - aw * 1.5, cy - ah / 2.0),
        ("\u{2192}", cx + aw * 0.5, cy - ah / 2.0),
    ];
    for (glyph, x, y) in arms {
        root = root.child(place(
            div()
                .w(px(aw))
                .h(px(ah))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(k.config.corner_radius))
                .bg(rgba(k.theme.key_fill.to_u32_rgba()))
                .child(text(
                    k,
                    glyph,
                    k.config.font_size,
                    k.theme.text.to_u32_rgba(),
                )),
            x,
            y,
        ));
    }
    root = root.child(place(
        text(
            k,
            l.dpad,
            k.config.small_font_size,
            k.theme.text.to_u32_rgba(),
        ),
        cx - w * 0.06,
        cy + ah * 1.9,
    ));

    // Face buttons in Nintendo order: X top, Y left, A right, B bottom.
    let d = w * 0.10;
    let fx = w * 0.69;
    let fy = h * 0.40;
    let faces = [
        (l.faces[0], fx, fy - h * 0.14),
        (l.faces[1], fx - w * 0.10, fy),
        (l.faces[2], fx + w * 0.10, fy),
        (l.faces[3], fx, fy + h * 0.14),
    ];
    for ((letter, label), x, y) in faces {
        root = root.child(place(face(k, letter, label, d), x, y));
    }

    // START / SELECT rows under the faces.
    if !l.start.is_empty() {
        root = root.child(div().absolute().left(px(w * 0.62)).top(px(h * 0.80)).child(
            pill(k, &format!("START   {}", l.start), w * 0.32, h * 0.06, false),
        ));
    }
    if !l.select.is_empty() {
        root = root.child(div().absolute().left(px(w * 0.62)).top(px(h * 0.88)).child(
            pill(k, &format!("SELECT  {}", l.select), w * 0.32, h * 0.06, false),
        ));
    }

    root
}
