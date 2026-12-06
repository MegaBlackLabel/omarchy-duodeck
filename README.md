# omarchy-duodeck

Retroid Pocket Duo / Duo Lite の下画面（2画面端末の下側）で動く、Omarchy (Hyprland) 用の画面キーボードです。
An on-screen keyboard for Omarchy (Hyprland) that lives on the lower screen of dual-screen handhelds such as the Retroid Pocket Duo / Duo Lite.

> Status: early development (MVP). See [docs/STATUS.md](docs/STATUS.md).

## 謝辞 / Acknowledgements

このプロジェクトは多くの方の仕事の上に成り立っています。最大限の敬意と感謝を。
This project stands on the shoulders of others. Our deepest respect and thanks to:

- **[wvkbd](https://github.com/jjsullivan5196/wvkbd)** — John Sullivan (jjsullivan5196) and all contributors (GPL-3.0).
  duodeck の土台です。layer-shell + virtual-keyboard による Wayland 画面キーボードの設計を受け継いでいます。
  The base of duodeck: we follow its layer-shell + virtual-keyboard architecture.
- **[omarchy-onscreen-keyboard](https://github.com/abdxdev/omarchy-onscreen-keyboard)** — abdxdev (MIT).
  配色とデザイン（Omarchy テーマに追従するキーの塗り・枠・アクセント）の元です。
  The source of our colors and visual design (theme-following key fills, borders and accents).
- **[Omarchy Pocket](https://github.com/pocket-nexus/omarchy-pocket)** — pocket-nexus.
  キー配置と挙動（10キー幅の行、123 / #+= 層、ワンショット Shift、Ctrl/Alt ラッチ、リピート）の**着想のみ**を参考にしています。コードや素材は一切使用していません。
  Layout and behavior **inspiration only** (ten-key rows, 123 / #+= layers, one-shot Shift, latching Ctrl/Alt, key repeat). No code or assets are used.
- **[Omarchy](https://github.com/basecamp/omarchy)** — DHH and the Omarchy contributors (MIT). The desktop this keyboard is made for.
- **[fcitx5](https://github.com/fcitx/fcitx5)** and **[Mozc](https://github.com/google/mozc)** — 日本語入力（変換と候補）はこの2つが担います。Japanese conversion and candidates come from them.
- **[GPUI](https://github.com/zed-industries/zed)** — Zed Industries (Apache-2.0). The UI framework. A patched copy of `gpui-pre-linux` is vendored under `vendor/` (see `patches/`).

## 仕組み / How it works

```
touch (DP-1) ─▶ duodeck (GPUI layer-shell window, no keyboard focus)
                   │ zwp_virtual_keyboard_v1
                   ▼
               Hyprland ─▶ fcitx5 + Mozc (input-method-v2) ─▶ app (text-input-v3)
                   ▲
   candidates ◀────┘ fcitx5 kimpanel (DBus org.kde.impanel) ─▶ candidate bar above the keys
```

- 下画面に layer-shell の窓を出し、フォーカスは奪いません。キーは仮想キーボードとして送ります。
- 日本語は Omarchy 標準の fcitx5 + Mozc が変換し、候補はキーボード上部の候補バーに出します。
- 色は Omarchy の現在のテーマ（`~/.local/state/omarchy/current/theme/colors.toml`）に追従します。

詳細は [docs/DESIGN.md](docs/DESIGN.md)（日本語）。

## Build

Built on the Ubuntu dev host (zx01), cross-compiled for the Duo.

```sh
# zx01: build-essential, pkg-config, gcc-aarch64-linux-gnu,
# arm64 multiarch wayland/xkbcommon/fontconfig/freetype/X11/drm/gbm/egl/gl/vulkan dev libs,
# rustup 1.100 (rust-toolchain.toml) with the aarch64-unknown-linux-gnu target.
cargo test -p duodeck-core          # pure logic, native
unset RUSTUP_TOOLCHAIN              # if an older toolchain is exported
export PKG_CONFIG_ALLOW_CROSS=1
export PKG_CONFIG_LIBDIR=/usr/lib/aarch64-linux-gnu/pkgconfig:/usr/share/pkgconfig
cargo build --release --target aarch64-unknown-linux-gnu -p duodeck
# -> target/aarch64-unknown-linux-gnu/release/duodeck
```

## Credits

The Omarchy logo on the shortcut row is the official glyph from Omarchy's own icon font (MIT, © David Heinemeier Hansson, DHH / 37signals); see [NOTICE](NOTICE).

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
Vendored `vendor/gpui-pre-linux` remains under Apache-2.0 (its own LICENSE-APACHE).
