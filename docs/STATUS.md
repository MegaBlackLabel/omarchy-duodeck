# STATUS (2026-12-05 JST)

## できていること / What works (built and unit-tested on the dev box)
| Part | State |
|---|---|
| `lowerdeck-core` | Layout (Omarchy Pocket-style ABC / 123 / #+=, 10-key rows + bottom row 123・あ・Ctrl・Alt・Space・.・←↑↓→), keyboard state (one-shot / locked Shift, latching Ctrl/Alt, chord label), key repeat (0.4 s, 66 ms, max 40), Omarchy theme (`colors.toml` + `shell.toml` alphas, abdxdev-style fills), config. **49 unit tests pass.** |
| `lowerdeck-vk` | `zwp_virtual_keyboard_v1` on its own Wayland connection/thread; US keymap via xkbcommon; non-US chars (¥ £ •) via a temporary one-key keymap (wvkbd style). Compiles; `examples/type_hello`. |
| `lowerdeck-kimpanel` | `org.kde.impanel` DBus panel: receives `SetLookupTable` + preedit/visibility signals from fcitx5, sends `SelectCandidate` / page up/down. 2 unit tests pass. |
| `lowerdeck` (app) | GPUI layer-shell window (namespace `lowerdeck`, Overlay, bottom-anchored, exclusive zone, no keyboard focus) on the output named in config (default `DP-1`, matched by Wayland output-name uuid; falls back to the lowest display). Keys fire on touch-down via the raw touch hook; pointer fallback (synthetic clicks from touch are ignored). Candidate bar (preedit + up to 8 candidates + page chips) shown when fcitx5 sends a lookup table; otherwise a status line (layer / modifiers / last chord). あ key runs `fcitx5-remote -t`. 4 unit tests pass. |
| gpui patch | `vendor/gpui-pre-linux` 0.3.15 + `patches/0001-…`: wl_touch (zed PR #64079, hand-merged imports) + `gpui_linux::raw_touch` hook; `patches/0002-…`: layer surfaces anchored to both opposite edges request size 0 on that axis so the compositor stretches them. |
| Builds | x86_64 and **aarch64** (cross: `gcc-aarch64-linux-gnu` + Debian arm64 multiarch dev libs). aarch64 release binary is stripped, 26 MB, needs only `libxkbcommon.so.0` + glibc ≥ 2.39 (Duo has 2.43). |

## 実機テスト結果 / On-device results (Duo Lite, 2026-12-05 15:20 JST)
- GPU: wgpu picked **Turnip Adreno 610 (Vulkan)** with `vulkan-freedreno` 26.3.1; no `TU_DEBUG`/GL fallback needed.
- Layer: `namespace lowerdeck`, DP-1, `xywh 0 975 800 300` (after `patches/0002-…`; before it, GPUI's display bounds under scale 1.6 gave 640 px wide).
- Touch (injected ft5x06 events on DP-1) → virtual keyboard → fcitx5 → alacritty: `q p` / Shift+`a` → `A` / `z m` / `x` + Backspace (0x7f) / Enter all correct.
- fcitx5 5.1.25 + Mozc: あ key toggles Mozc; `nihongo` + Space → fcitx5 sends `SetLookupTable` to lowerdeck's kimpanel; tapping a candidate sends `SelectCandidate`; Enter commits **日本語**.

## 未検証 / Still untested
- Real finger touch and multi-finger behaviour (tests used injected events on the same evdev device).
- Visual check of fonts / label sizes / colors on the panel (no screenshot tool on the Duo).
- Virtual keyboard keymap switching for ¥/£/• in real apps.

## 既知の課題 / Known gaps
- Hide key / SIGUSR show-hide / auto show via input-method not implemented (Hide is a stub).
- Theme hot-reload (inotify) not implemented; restart to pick up a theme change.
- Repeat task ticks every 16 ms while a repeat key is held (fine, but could be timer-exact).
- Long-press preview popup, swipe, trackpad/gamepad modes: not started.
- No kana layout; romaji only (Mozc converts).
- With kimpanel active, fcitx5's own candidate popup (top screen) is suppressed by design; set `kimpanel = false` in config to get the popup instead.

## Duo でのテスト手順 / Testing on the Duo
1. Install (needs permission): `sudo pacman -S fcitx5 fcitx5-mozc fcitx5-gtk fcitx5-qt vulkan-freedreno`
   then `systemctl --user restart omarchy-fcitx5.service` (already enabled by Omarchy) and add Mozc in `fcitx5-configtool` (or `~/.config/fcitx5/profile`).
2. Copy the binary: `scp lowerdeck-aarch64 alarm@10.55.0.1:~/.local/bin/lowerdeck`
3. Stop wvkbd (optional, to run instead of it): `systemctl --user stop duo-wvkbd.service`
4. Run on the bottom screen:
   ```sh
   XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 \
   DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus \
   RUST_LOG=info ~/.local/bin/lowerdeck 2>&1 | tee ~/lowerdeck.log
   ```
   (if the GPU fails: prefix `WGPU_BACKEND=gl` or `TU_DEBUG=noconform`).
5. Config (optional) `~/.config/omarchy-lowerdeck/config.toml`:
   ```toml
   output = "DP-1"
   height = 300
   font-size = 16
   font-weight = 600
   kimpanel = true
   ```

## 次のステップ / Next steps
1. On-device bring-up (GPU backend, touch, output) and fix what breaks.
2. Replace wvkbd in `duo-osk.sh` once it works.
3. Hide/show (signals + input-method activate), theme hot reload, long-press preview.
4. Japanese end-to-end with fcitx5 + Mozc; tune the candidate bar.
5. PKGBUILD / fold into omarchy-duolite image.
