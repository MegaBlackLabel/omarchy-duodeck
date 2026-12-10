// SPDX-License-Identifier: GPL-3.0-or-later

//! The Omarchy Pocket legend drawn over the deck while L1/R1 is held.

use gpui::prelude::*;
use gpui::{div, px, rgba, Div, FontWeight, SharedString};

use duodeck_core::legend::{self, Layer};

use crate::keyboard::Keyboard;

/// Composite a translucent fill over the panel background into an opaque
/// color. Alpha-blended fills do not paint inside the legend subtree on
/// this GPUI build, so shapes are pre-blended to alpha 255 here.
fn over(fg: duodeck_core::theme::Rgba, bg: duodeck_core::theme::Rgba) -> duodeck_core::theme::Rgba {
    let a = fg.a as f32 / 255.0;
    let mix = |f: u8, b: u8| (f as f32 * a + b as f32 * (1.0 - a)).round() as u8;
    duodeck_core::theme::Rgba {
        r: mix(fg.r, bg.r),
        g: mix(fg.g, bg.g),
        b: mix(fg.b, bg.b),
        a: 255,
    }
}

fn text(k: &Keyboard, body: &str, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .text_color(rgba(color))
        .font_family(SharedString::from(k.config.font_family.clone()))
        .font_weight(FontWeight(k.config.font_weight as f32))
        .child(SharedString::from(body.to_string()))
}

fn centered(k: &Keyboard, body: &str, width: f32, x: f32, y: f32, color: u32) -> Div {
    div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(width))
        .h(px(k.config.small_font_size * 1.4))
        .flex()
        .justify_center()
        .child(text(k, body, k.config.small_font_size, color))
}

fn bold_text(k: &Keyboard, body: &str, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .text_color(rgba(color))
        .font_family(SharedString::from(k.config.font_family.clone()))
        .font_weight(FontWeight(700.))
        .child(SharedString::from(body.to_string()))
}

fn square_arrow(k: &Keyboard, size: f32, up: bool, color: u32) -> Div {
    // Lucide's square-arrow-up/down-exit, kept inside the D-pad arm: a square
    // with the arrow inside it.
    let sq = size * 0.78;
    div()
        .w(px(size))
        .h(px(size))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .w(px(sq))
                .h(px(sq))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(1.5))
                .border_1()
                .border_color(rgba(color))
                .child(bold_text(
                    k,
                    if up { "\u{2191}" } else { "\u{2193}" },
                    sq * 0.62,
                    color,
                )),
        )
}

fn pill(k: &Keyboard, body: &str, w: f32, h: f32, lit: bool, x: f32, y: f32) -> Div {
    let fill = if lit { k.theme.key_toggled } else { over(k.theme.key_fill_pressed, k.theme.panel_bg) };
    let border = if lit { k.theme.accent } else { k.theme.key_border };
    div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(w))
        .h(px(h))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(h / 2.0))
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

/// A circle with its glyph and the printed button letter as a badge on the
/// top-right corner, exactly as the Pocket draws the faces.
fn shoulder(k: &Keyboard, label: &str, icon: Option<&str>, w: f32, h: f32, lit: bool, x: f32, y: f32) -> Div {
    let fill = if lit { k.theme.key_toggled } else { over(k.theme.key_fill_pressed, k.theme.panel_bg) };
    let border = if lit { k.theme.accent } else { k.theme.key_border };
    let mut button = div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(w))
        .h(px(h))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .rounded(px(6.))
        .border_1()
        .border_color(rgba(border.to_u32_rgba()))
        .bg(rgba(fill.to_u32_rgba()))
        .child(text(
            k,
            label,
            k.config.small_font_size,
            k.theme.text.to_u32_rgba(),
        ));
    if let Some(icon) = icon {
        button = button.child(text(
            k,
            icon,
            k.config.font_size * 0.95,
            k.theme.text.to_u32_rgba(),
        ));
    }
    button
}

fn face(k: &Keyboard, letter: &str, glyph: &str, label: &str, d: f32, x: f32, y: f32) -> Div {
    let badge = d * 0.34;
    let mut column = div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(d + badge * 0.5))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.));

    let circle = div()
        .relative()
        .w(px(d))
        .h(px(d))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(d / 2.0))
        .border_1()
        .border_color(rgba(k.theme.key_border.to_u32_rgba()))
        .bg(rgba(over(k.theme.key_fill_pressed, k.theme.panel_bg).to_u32_rgba()))
        .child(text(
            k,
            glyph,
            k.config.font_size * 1.1,
            k.theme.text.to_u32_rgba(),
        ))
        .child(
            div()
                .absolute()
                .right(px(-badge * 0.5))
                .top(px(-badge * 0.5))
                .w(px(badge))
                .h(px(badge))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(badge / 2.0))
                .bg(rgba(k.theme.panel_bg.to_u32_rgba()))
                .child(text(
                    k,
                    letter,
                    k.config.small_font_size * 0.8,
                    k.theme.text_dim.to_u32_rgba(),
                )),
        );

    column = column.child(circle);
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

fn layer_icon(k: &Keyboard, layer: Layer, size: f32) -> Div {
    match layer {
        Layer::Window => div()
            .relative()
            .w(px(size))
            .h(px(size))
            .rounded(px(3.))
            .border_1()
            .border_color(rgba(k.theme.accent.to_u32_rgba()))
            .bg(rgba(over(k.theme.key_fill_pressed, k.theme.panel_bg).to_u32_rgba()))
            .child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .top(px(size * 0.32))
                    .h(px(1.5))
                    .bg(rgba(k.theme.accent.to_u32_rgba())),
            ),
        Layer::Move => text(
            k,
            "\u{2725}",
            size * 1.3,
            k.theme.accent.to_u32_rgba(),
        ),
        Layer::Workspace => div()
            .relative()
            .w(px(size))
            .h(px(size))
            .rounded(px(3.))
            .border_1()
            .border_color(rgba(k.theme.accent.to_u32_rgba()))
            .bg(rgba(over(k.theme.key_fill_pressed, k.theme.panel_bg).to_u32_rgba()))
            .child(
                div()
                    .absolute()
                    .left(px(size / 3.0))
                    .top(px(0.))
                    .bottom(px(0.))
                    .w(px(1.5))
                    .bg(rgba(k.theme.accent.to_u32_rgba())),
            )
            .child(
                div()
                    .absolute()
                    .left(px(size * 2.0 / 3.0))
                    .top(px(0.))
                    .bottom(px(0.))
                    .w(px(1.5))
                    .bg(rgba(k.theme.accent.to_u32_rgba())),
            ),
    }
}

fn glyph_for(label: &str) -> &'static str {
    match label {
        "Full" => "\u{26F6}",
        "Split" => "\u{25A4}",
        "Menu" => "\u{2630}",
        "Close" => "\u{2715}",
        "Max" => "\u{25A1}",
        "Flip" => "\u{21CB}",
        "New" => "+",
        "Reopen" => "\u{21BA}",
        "Scroll" => "\u{2261}",
        "Keys" => "\u{2328}",
        "Wallpaper" => "\u{25A3}",
        "Bar" => "\u{25AC}",
        _ => "",
    }
}

pub fn render(k: &Keyboard, layer: Layer) -> Div {
    let w = k.width;
    let h = k.height;
    let l = legend::of(layer);
    let window = matches!(layer, Layer::Window);
    let move_layer = matches!(layer, Layer::Move);
    let workspace = matches!(layer, Layer::Workspace);

    // The background is an explicit first child: as a style on the root
    // it can paint over the child fills on some GPUI builds, leaving
    // text floating on the panel color.
    let mut root = div()
        .absolute()
        .left(px(0.))
        .top(px(0.))
        .w(px(w))
        .h(px(h))
        .child(
            div()
                .absolute()
                .left(px(0.))
                .top(px(0.))
                .w(px(w))
                .h(px(h))
                .bg(rgba(k.theme.panel_bg.to_u32_rgba())),
        );

    // The layer's icon over its title, in the middle.
    root = root.child(
        div()
            .absolute()
            .left(px(0.))
            .top(px(h * 0.30))
            .w(px(w))
            .flex()
            .justify_center()
            .child(layer_icon(k, layer, w * 0.045)),
    );
    root = root.child(
        div()
            .absolute()
            .left(px(0.))
            .top(px(h * 0.38))
            .w(px(w))
            .h(px(k.config.font_size * 1.8))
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
    let pw = w * 0.13;
    let ph = h * 0.062;
    root = root.child(shoulder(k, "L1", None, pw, ph, window || workspace, w * 0.03, h * 0.03));
    root = root.child(shoulder(k, "L2", Some("\u{2212}"), pw, ph, false, w * 0.17, h * 0.03));
    root = root.child(shoulder(k, "R2", Some("+"), pw, ph, false, w * 0.70, h * 0.03));
    root = root.child(shoulder(k, "R1", None, pw, ph, move_layer || workspace, w * 0.84, h * 0.03));

    if !l.l2.is_empty() {
        root = root.child(centered(
            k,
            l.l2,
            pw,
            w * 0.17,
            h * 0.105,
            k.theme.text_dim.to_u32_rgba(),
        ));
    }
    if !l.r2.is_empty() {
        root = root.child(centered(
            k,
            l.r2,
            pw,
            w * 0.70,
            h * 0.105,
            k.theme.text_dim.to_u32_rgba(),
        ));
    }

    // The D-pad as one plus-shaped block with a chevron centred in each arm
    // and the crosshair in the middle.
    let cx = w * 0.21;
    let cy = h * 0.40;
    let t = w * 0.075;
    let reach = h * 0.34;
    let fill = rgba(over(k.theme.key_fill_pressed, k.theme.panel_bg).to_u32_rgba());
    root = root.child(
        div()
            .absolute()
            .left(px(cx - t / 2.0))
            .top(px(cy - reach / 2.0))
            .w(px(t))
            .h(px(reach))
            .rounded(px(t * 0.28))
            .bg(fill),
    );
    root = root.child(
        div()
            .absolute()
            .left(px(cx - reach / 2.0))
            .top(px(cy - t / 2.0))
            .w(px(reach))
            .h(px(t))
            .rounded(px(t * 0.28))
            .bg(fill),
    );
    let arrows: [(usize, f32, f32, bool, &str); 4] = [
        (0, cx - t / 2.0, cy - reach / 2.0, true, "\u{2227}"),
        (1, cx - t / 2.0, cy + reach / 2.0 - t, false, "\u{2228}"),
        (2, cx - reach / 2.0, cy - t / 2.0, false, "\u{276E}"),
        (3, cx + reach / 2.0 - t, cy - t / 2.0, false, "\u{276F}"),
    ];
    for (index, x, y, up, glyph) in arrows {
        let content = if workspace && index < 2 {
            square_arrow(k, t * 0.82, up, k.theme.text_dim.to_u32_rgba())
        } else {
            bold_text(
                k,
                glyph,
                k.config.font_size * 1.15,
                k.theme.text_dim.to_u32_rgba(),
            )
        };
        root = root.child(
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(t))
                .h(px(t))
                .flex()
                .items_center()
                .justify_center()
                .child(content),
        );
    }
    let cross = t * 0.62;
    let stroke = 3.0;
    let ink = rgba(k.theme.text.to_u32_rgba());
    root = root.child(
        div()
            .absolute()
            .left(px(cx - cross / 2.0))
            .top(px(cy - cross / 2.0))
            .w(px(cross))
            .h(px(cross))
            .relative()
            .child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .top(px(cross / 2.0 - stroke / 2.0))
                    .h(px(stroke))
                    .bg(ink),
            )
            .child(
                div()
                    .absolute()
                    .top(px(0.))
                    .bottom(px(0.))
                    .left(px(cross / 2.0 - stroke / 2.0))
                    .w(px(stroke))
                    .bg(ink),
            ),
    );
    root = root.child(centered(
        k,
        l.dpad,
        reach,
        cx - reach / 2.0,
        cy + reach / 2.0 + h * 0.05,
        k.theme.text.to_u32_rgba(),
    ));

    // The left stick below it, dimmed as the Pocket draws it.
    let stick = w * 0.13;
    root = root.child(
        div()
            .absolute()
            .left(px(cx - stick / 2.0))
            .top(px(cy + reach / 2.0 + h * 0.10))
            .w(px(stick))
            .h(px(stick))
            .rounded(px(stick / 2.0))
            .bg(rgba(k.theme.key_fill.to_u32_rgba())),
    );

    // Faces in Nintendo order: X top, Y left, A right, B bottom.
    let d = w * 0.10;
    let fx = w * 0.78;
    let fy = h * 0.43;
    let faces = [
        (l.faces[0], fx, fy - h * 0.15),
        (l.faces[1], fx - w * 0.10, fy),
        (l.faces[2], fx + w * 0.10, fy),
        (l.faces[3], fx, fy + h * 0.15),
    ];
    for ((letter, label), x, y) in faces {
        root = root.child(face(k, letter, glyph_for(label), label, d, x - d / 2.0, y - d / 2.0));
    }

    // START / SELECT as stadium pills with their icons.
    if !l.start.is_empty() {
        root = root.child(pill(
            k,
            &format!("START   {}   {}", glyph_for(l.start), l.start),
            w * 0.30,
            h * 0.06,
            false,
            w * 0.63,
            h * 0.79,
        ));
    }
    if !l.select.is_empty() {
        root = root.child(pill(
            k,
            &format!("SELECT  {}  {}", glyph_for(l.select), l.select),
            w * 0.30,
            h * 0.06,
            false,
            w * 0.63,
            h * 0.87,
        ));
    }

    root
}
