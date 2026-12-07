# STATUS (2026-12-05 JST)

## できていること / What works (built and unit-tested on the dev box)
| Part | State |
|---|---|
| `duodeck-core` | Layout (Omarchy Pocket-style ABC / 123 / #+=, 10-key rows + bottom row 123・あ・Ctrl・Alt・Space・.・←↑↓→), keyboard state (one-shot / locked Shift, latching Ctrl/Alt, chord label), key repeat (0.4 s, 66 ms, max 40), Omarchy theme (`colors.toml` + `shell.toml` alphas, abdxdev-style fills), config. **49 unit tests pass.** |
| `duodeck-vk` | `zwp_virtual_keyboard_v1` on its own Wayland connection/thread; US keymap via xkbcommon; non-US chars (¥ £ •) via a temporary one-key keymap (wvkbd style). Compiles; `examples/type_hello`. |
| `duodeck-kimpanel` | `org.kde.impanel` DBus panel: receives `SetLookupTable` + preedit/visibility signals from fcitx5, sends `SelectCandidate` / page up/down. 2 unit tests pass. |
| `duodeck` (app) | GPUI layer-shell window (namespace `duodeck`, Overlay, bottom-anchored, exclusive zone, no keyboard focus) on the output named in config (default `DP-1`, matched by Wayland output-name uuid; falls back to the lowest display). Keys fire on touch-down via the raw touch hook; pointer fallback (synthetic clicks from touch are ignored). Candidate bar (preedit + up to 8 candidates + page chips) shown when fcitx5 sends a lookup table; otherwise a status line (layer / modifiers / last chord). あ key runs `fcitx5-remote -t`. 4 unit tests pass. |
| gpui patch | `vendor/gpui-pre-linux` 0.3.15 + `patches/0001-…`: wl_touch (zed PR #64079, hand-merged imports) + `gpui_linux::raw_touch` hook; `patches/0002-…`: layer surfaces anchored to both opposite edges request size 0 on that axis so the compositor stretches them. |
| Builds | x86_64 native tests and **aarch64** cross build on the zx01 Ubuntu host (`gcc-aarch64-linux-gnu` + Ubuntu arm64 multiarch dev libs); see README `## Build`. aarch64 release binary is stripped, 26 MB, needs only `libxkbcommon.so.0` + glibc ≥ 2.39 (Duo has 2.43). |

## 実機テスト結果 / On-device results (Duo Lite, 2026-12-05 15:20 JST)
- GPU: wgpu picked **Turnip Adreno 610 (Vulkan)** with `vulkan-freedreno` 26.3.1; no `TU_DEBUG`/GL fallback needed.
- Layer: `namespace duodeck`, DP-1, `xywh 0 975 800 300` (after `patches/0002-…`; before it, GPUI's display bounds under scale 1.6 gave 640 px wide).
- Touch (injected ft5x06 events on DP-1) → virtual keyboard → fcitx5 → alacritty: `q p` / Shift+`a` → `A` / `z m` / `x` + Backspace (0x7f) / Enter all correct.
- fcitx5 5.1.25 + Mozc: あ key toggles Mozc; `nihongo` + Space → fcitx5 sends `SetLookupTable` to duodeck's kimpanel; tapping a candidate sends `SelectCandidate`; Enter commits **日本語**.

## トラックパッドモード / Trackpad mode (2026-12-05 16:00 JST)
Behaviour modelled on Omarchy Pocket's pad as described in its docs (no code used): relative, accelerated pointer; tap = click; two fingers scroll with the content following the fingers.
- Toggle: the `Pad` / `Keys` button at the right end of the top bar (both modes), or the keyboard button at the bottom right of the pad.
- Output: `zwlr_virtual_pointer_v1` on its own Wayland connection (`duodeck-vk::pointer`).
- Gestures (`duodeck-core::trackpad`): one-finger move after an 8 px slop with gain `sensitivity × (1.1 … 3.2)` by finger speed; tap ≤ 200 ms = left click; two-finger tap = right click; three-finger tap = middle; two-finger drag = finger-source scroll + axis_stop at the lift; tap then a second touch within `tap-drag-ms` (200) starts a *pending* tap-drag — no button on touch-down. If the second touch stays within slop for `tap-drag-hold-ms` (180) it presses and drags; if it moves past slop first, that is a plain pointer move; a quick lift is a second click (double-click).
- Buttons: Left / Middle / Right (held while the finger is on them, so hold Left + drag with another finger works) and ⌨ back to keys.
- Config keys: `pad-sensitivity` (1.0), `pad-acceleration` (1.0), `scroll-speed` (1.0), `natural-scroll` (true), `tap-ms` (200), `tap-slop` (8), `tap-drag` (true), `tap-drag-ms` (200), `tap-drag-hold-ms` (180).
- On the Duo (injected ft5x06 events, alacritty with SGR mouse reporting on DSI-1): pointer moves (`hyprctl cursorpos`, e.g. 100 px slow → 106 px, 300 px fast → 630 px), tap → button 0 press/release, two-finger tap → button 2, two-finger drag up/down → 8 wheel-down / wheel-up reports, double tap → two clicks, tap-drag → press at col 11 / release at col 33, Left/Middle/Right buttons → 0/1/2.
- **Cursor flicker with real fingers:** Hyprland 0.57 sets "last input was touch" on every touch down/move/up and clears it on every pointer motion (virtual pointer included); with `cursor:hide_on_touch = true` (the default) the cursor is hidden and shown alternately while a finger drives the pad. Fix: `cursor:hide_on_touch = false` (see the report); nothing on the client side can stop the compositor from seeing the touches.

## フルスクリーン / Full-screen deck (2026-12-05 16:40 JST)
- Default since `height = 0`: the layer covers the whole bottom output, `xywh 0 675 800 600` on DP-1 (all four anchors, exclusive zone −1). `height = <px>` restores the compact bottom panel.
- Arrangement follows Omarchy Pocket's lower screen (see DESIGN.md §12): function row (≈0.083H) / 4 key rows / trackpad between four round buttons (Mic, Move=Hold, Keyboard, Close); the Keyboard round button swaps to the pad view (function row with workspaces 1–5, tile and panel icons; big trackpad; terminal / bot / + tiles).
- On the Duo (injected touches): keys `q p ⇧a` → `qpA`; function-row Esc → `^[`, ^C → `^C`; trackpad in the keys view moves the pointer (600→1018 px) and taps click; Keyboard round → pad view and back; pad-view drag moves the pointer (350→93 px); Mic → "not implemented" log; workspace buttons switch DSI-1 (`hyprctl --batch` focusing DSI-1 first, otherwise Hyprland creates the workspace on DP-1).
- Stubs: Mic, Bot, +, and the Display / Link / Bluetooth / Wifi / Volume / Battery panels (log only).

## Pad 追加 / Three-finger swipe & cursor flicker (2026-12-05 16:25 JST)
- Two-finger tap = right click (BTN_RIGHT), three-finger tap = middle, unchanged.
- **Three-finger swipe** = wheel scrolling in steps: the fingers' mean travel past the 8 px slop, one step per `swipe-step` (30 px), along the dominant axis, natural direction like the two-finger scroll; sent as `axis_source(wheel)` + `axis_discrete` (value 15 a step). Two-finger scroll stays smooth (finger source + axis_stop). 3 new unit tests.
- On the Duo (alacritty SGR mouse reports): swipe up 200 px → 5× wheel-down (65), down → 6× 64, left → 6× 67, right → 6× 66; two-finger tap → button 2; tap → button 0.
- **Flicker root cause:** `cursor:hide_on_touch` had silently returned to `true` (`set: false`) without a Hyprland restart — a config reload. Omarchy rewrote `~/.local/state/omarchy/toggles/hypr/bar-glassy.lua` (sourced by the config) at 16:09:29 together with `~/.config/omarchy/shell.json`, and with `misc:disable_autoreload = false` that reload restores every runtime-only value. The scroll path itself sends only axis events (no warp, no cursor shape or surface change); with hide_on_touch on, a two-finger scroll keeps the cursor hidden because touches mark "last input = touch" and axis events don't clear it, while one-finger moves alternate hide/show.
- Mitigation (runtime only, `keep-cursor-visible = true` by default): duodeck sets `hl.config({ cursor = { hide_on_touch = false } })` via `hyprctl eval` at start and again on every `configreloaded` event from socket2 (verified with `hyprctl reload`). The persistent fix is a line in the user's Hyprland config (not applied).

## ステータスアイコン、タイル、堅牢性 / Status icons, tiles, robustness (2026-12-05 20:45 JST)

### ステータスアイコン / Status icons

Pad view top row, refreshed every 5 s by a poller thread; config `status-interval-s`.

- Battery: sysfs `/sys/class/power_supply` (type Battery) capacity + status; glyph by 10% bucket, charging variant; % under icon; tap runs `battery-command` = `omarchy-notification-battery` (Omarchy's battery panel `omarchy.power` needs `upower`, not installed on the Duo, so the panel never opens).
- Wi-Fi: `nmcli radio wifi` + `nmcli -t -f TYPE,STATE,CONNECTION dev` (Duo uses NetworkManager; iwd is inactive); connected/disconnected/off glyphs; tap opens `omarchy.network`.
- Bluetooth: `bluetoothctl show` + `bluetoothctl devices Connected`; off/on/connected(count); tap opens `omarchy.bluetooth`.
- Volume: `wpctl get-volume @DEFAULT_AUDIO_SINK@`; glyph by level, muted; % under icon; tap opens `omarchy.audio`.
- Display icon opens `omarchy.monitor`; Link icon is a stub (Pocket's proxy panel has no Omarchy equivalent).
- Panels open with `qs ipc -n -p $OMARCHY_PATH/shell call -- shell toggle <panel> '{}'` (config `omarchy-shell`, `panel-command` with `{shell}`/`{panel}` placeholders) on the main monitor (DSI-1 is focused first). Panels show on DSI-1 with a full-screen dismiss layer on DP-1.
- Omarchy's own `omarchy-shell` wrapper is broken on the Duo because `socat` is not installed ("omarchy-shell is not responding"), hence calling `qs ipc` directly.
- `impala`, `bluetui`, `wiremix` are not installed; not needed.
- Logo: shortcut-row Menu button shows the official Omarchy mark, glyph U+E900 of the installed `omarchy` icon font (same as Omarchy's bar); opens the Omarchy menu via `menu-command`. See NOTICE.

### タイルとボタン / Tiles and buttons

- Terminal tile: `terminal` = `omarchy-launch-terminal 2>/dev/null || alacritty` (`omarchy-launch-terminal` fails on the Duo: `xdg-terminal-exec` is not installed, so fallback is alacritty), launched on DSI-1.
- `+` tile: `apps-command` = `{shell} omarchy.dock apps` (Omarchy app launcher dock-apps layer on DSI-1; walker is not used in this Omarchy version).
- Bot tile: `bot-command` = `omarchy-agent --pick`; currently fails with "omarchy-shell is not responding" because `socat` is missing; set to empty to make it a logged no-op.
- Mic button: `mic-command` = `omarchy-dictation toggle`; no dictation backend configured/installed (`voxtype`/`hyprwhspr` etc. absent), so it logs "No dictation backend configured"; works once a backend is installed and selected in Omarchy.

### 堅牢性 / Robustness

- Ghost-touch filter in the trackpad gesture engine: a finger that lands while another is down is ignored until it has lasted `ghost-ms` (30) and is `ghost-distance` (30 px) from the nearest confirmed finger; unit-tested (4 new tests, 84 core tests total).
- Missed first tap after restart: could not be reproduced with synthetic touches (taps 0.6–5 s after start all registered). First six touch events after startup are now logged at info level with elapsed ms to diagnose recurrence. Earlier failures most likely `/tmp/pad.py` and test timing, not the app.
- `cursor:hide_on_touch=false` is now persistent in `~/.config/hypr/input.lua` (done by user); runtime keeper stays as fallback.

### ユーザーへの依頼 / Needs from the user

Not done; no packages installed.

| Need | Fixes | Status |
| --- | --- | --- |
| `socat` | `omarchy-shell` and Bot tile | Not installed |
| `xdg-terminal-exec` | `omarchy-launch-terminal` | Not installed |
| Dictation backend | Mic button | Not configured/installed |
| `upower` | Battery panel | Not installed |

## パッケージと自動起動 / Packages and autostart (2026-12-05 21:50 JST)

- Installed from official extra (2026-12-05): socat 1.8.1.3-2, xdg-terminal-exec 0.14.4-1, upower 1.91.5-1; enabled `upower.service` (system).
- dictation was NOT installed: omarchy-dictation wants voxtype / hex / superwhisper via `omarchy-pkg-add *-bin` and then downloads a speech model (`voxtype setup --download` / `hex model install`). Those packages are not in official repos; leave Mic as `omarchy-dictation toggle` until a backend is chosen without a large model download.
- Autostart applied 2026-12-05 21:44 JST: backup `~/.config/hypr/autostart.lua.bak-wvkbd`; launch line is `o.launch_on_start("/home/alarm/.local/bin/duo-duodeck.sh")`. Unit name `duodeck` (not `duodeck-test`). `duo-osk.sh` and wvkbd stay installed as rollback.
- Rollback (one line): `cp ~/.config/hypr/autostart.lua.bak-wvkbd ~/.config/hypr/autostart.lua && systemctl --user stop duodeck.service; ~/.local/bin/duo-osk.sh`
- Reboot verification (2026-12-05 21:47 JST, up 138s): `duodeck` active on DP-1 at `0 675 800 600`; `duo-wvkbd` and `duodeck-test` inactive; both monitors up (DSI-1 ws 1, DP-1 ws 11); `cursor:hide_on_touch` is false; quiet fan still on (`pwm1_enable=1`, `pwm1=60`, `fan1=6835`).
- Injected drag-and-drop (pad view): tap + hold (still for `tap-drag-hold-ms`) + move emits BTN_LEFT after the hold, then motion, then release; a quick re-touch and move is pointer motion only (no button); a double tap is two clicks; Move (left-hold) + one-finger drag keeps BTN_LEFT down while moving. Real-app (file manager / browser) and keys-view trackpad D&D still need a hand check.
- Battery icon now opens the `omarchy.power` panel (same `omarchy-keyboard-panel` layer as network). After `upower.service` was enabled, `UPower.displayDevice.isPresent` became true and `omarchy-shell shell toggle omarchy.power` shows the panel on DSI-1. Cause of the earlier empty toggle: the panel widget is hidden unless a battery is present (`visible: batteryPresent`), and upower was not yet running (or the shell had not seen the device) when first tested.

## パネルがすぐ閉じる件 / Tap-drag hold-to-engage (2026-12-06 00:30 JST Asia/Tokyo)
- Opening an Omarchy bar panel (network, bluetooth, audio, power, …) and then using the duodeck pad to move the pointer would close the panel immediately.
- Cause: after a tap that opened the panel, a second touch within `tap-drag-ms` immediately sent BTN_LEFT down at the cursor, which was still over the bar icon, so the icon toggled and the panel closed.
- Fix in `duodeck-core::trackpad`: no press on the second touch-down. Drag engages only if the second touch stays within `tap-slop` for `tap-drag-hold-ms` (default 180, config `tap-drag-hold-ms`). Move past slop before the hold: plain pointer move, no button. Quick lift without moving: second click. `tap-drag-ms` default shortened to 200. The app runs a 16 ms `tick()` while a tap-drag is pending so the press can fire without movement.
- Dismiss/focus still checked: `omarchy-keyboard-panel-dismiss` is a transparent Overlay on DP-1 (`MouseArea onPressed: root.close()`, keyboard focus None). duodeck is `KeyboardInteractivity::None`, so it does not steal keyboard focus. Hyprland 0.57 `hl.layer_rule.order` is exclusive-zone reservation, not z-index. After the tap-drag fix, a second pad touch should no longer click the bar icon; if a Wayland hit on the dismiss surface still closes the panel, that is a separate stacking issue (do not treat `order` as a z-order fix).
- duodeck-core unit tests: 87 passing, including the new hold / immediate-move / tick-before-hold cases.
- Deployed 2026-12-06 00:40 JST Asia/Tokyo (sha256 `4845d77f782cdce546052c274d266522ff78a769c0619f96096b3f09e7651665`; previous binary kept as `~/.local/bin/duodeck.bak-pre-tapdrag`). Injected ft5x06 checks: a pad tap with the cursor on a DSI-1 bar icon (1100,20) opened `omarchy-keyboard-panel`; a quick re-touch and move kept the panel open (dismiss layer was present on DP-1 but did not close it) and moved the pointer (1100,20 → 1184,20); a double tap is two left clicks at the same cell; tap + hold (~200 ms) + move still drags (press and release at different cells). duodeck left running.

## パネルがすぐ閉じる件 / Dismiss layer stacking (2026-12-06 01:07 JST Asia/Tokyo)
- 開発者の実機では、パネルを開いたあと下画面で動かそうとすると閉じていた。以前の evdev 注入は dismiss が載る前に 2 回目のタッチを送っていたので、コンポジタ経路の再現になっていなかった。
- 再現（uinput 仮想タッチ `duodeck-vtouch` を `hl.device({ name = "duodeck-vtouch", output = "DP-1" })` で DP-1 にだけ割り当て。hypr 設定はディスクに書いていない）: DSI-1 のバーアイコンを Himax 経由でタップすると、DSI-1 overlay に `omarchy-keyboard-panel`、DP-1 overlay は下から `omarchy-notifications` / `duodeck` / `omarchy-keyboard-panel-dismiss`（全面、最前面）。その状態で DP-1 を触るとパネルが閉じ、ポインタは動かない。仮説どおり。
- Hyprland 0.57 の `hl.layer_rule` に入力無視や z-index はない（`order` は exclusive zone の予約順）。永続 hypr / Omarchy QML は未変更。
- 修正: socket2 の `openlayer` で dismiss（または DP-1 上の panel）が duodeck より上なら、同じ `wl_surface` の layer-shell ロールを作り直して最前面に出す（gpui patch `0003`）。最初の作り直しは configure 前にバッファが付いたままコミットして Hyprland の protocol error（`layerSurface was not configured, but a buffer was attached`）で落ちた。対策: 旧ロール破棄前に `attach(None)`、破棄中の `Closed` は無視し、新しいロールの最初の commit はバッファなし。タップドラッグ hold-to-engage はそのまま。
- 検証 2026-12-06 01:07 JST Asia/Tokyo（sha256 `869f29fa026a4528f8ea87d4a50efd0300c43d89ce96adadee78e7dc5e4dbe49`、以前のバイナリは `~/.local/bin/duodeck.bak-pre-restack` = `4845d77f…`）: パネルを開くと DP-1 overlay は下から `omarchy-notifications` / `omarchy-keyboard-panel-dismiss` / `duodeck`。パッド座標（phys 640,780）を uinput でドラッグしてもパネルは開いたまま、カーソルは 600,337 → 903,337。キー入力テストは Alacritty に `qp`。仮想デバイスは削除済み。live の `hl.device` マッピングはディスク未書き込み（デバイス不在のまま compositor メモリに残る可能性あり）。duodeck は動作中のまま。
- Quickshell 側で DP-1 に dismiss twin を出さない user override は不要になった（duodeck 側で対処済み）。代替としては残るが未適用。


## メニューが下画面に出る / Deck 消失 (2026-12-06 01:55 JST Asia/Tokyo)
- 原因 A: Omarchy の `OverlayWindow` はフォーカス中の出力に乗る。下画面タッチや duodeck のメニューボタンで focus が DP-1 に移ると、`omarchy-menu` が DP-1 に開く。DP-1 には bar / dock / notifications / background もある（Deck が消えているとバーからも開ける）。`run_sh` は DSI-1 に focus していたが、適用前にマップするレースがあった。
- 原因 B: Wayland の `Protocol error` のあと calloop の flush が Protocol を致命扱いにせず、`Restart=no` のプロセスが生きたまま 60% CPU でログを埋め（約 894MB）、layer が消える。Hypr 再起動（connection reset）でも落ちうる。
- 修正（検証 2026-12-06 01:55 JST Asia/Tokyo、sha256 `50f756366038eed4880db2509c568d84fda2add728cfc3a411370d90f86ffe92`、以前のバイナリは `~/.local/bin/duodeck.bak-pre-heal`）:
  - dispatch/flush 失敗で exit 1。restack は configure 待ち中は再実行しない。`run_sh` は focus のあと 150ms 待つ（この経路ではメニューは DSI-1 に出た）。
  - 永続ユニット `~/.config/systemd/user/duodeck.service`（`Restart=always` / `RestartSec=1`）。kill -9 のあと layer が復帰。
  - watchdog timer（5 秒、起動直後と restack 中の欠落は無視。最初の短い判定は restack 中に誤って restart していた）。
  - フォーカス固定は Lua の `monitor.focused` だけでは戻らなかった。`duo-pin-dsi1.service` が socket2 の `focusedmon>>DP-1` を見て DSI-1 に戻す（有効化済み）。focus 後にメニューは DSI-1。同一瞬間の summon はまだ DP-1 に載ることがある。
  - DPMS off/on（両画面）でも duodeck layer は同じ pid のまま残った。
- ロールバック: `~/.config/hypr/hyprland.lua.bak-menudp1` を戻し `duo-dsi1-menus.lua` を削除。`systemctl --user disable --now duo-pin-dsi1.service duodeck-watchdog.timer`。`~/.local/bin/duo-duodeck.sh.bak-menudp1` と `duodeck.bak-pre-heal` を戻す。

## カーソルが中央に戻る (2026-12-06 02:04 JST Asia/Tokyo)
- 原因: `duo-pin-dsi1` が DP-1 タッチで移った focus を DSI-1 に戻すとき、Hyprland 0.57.2 の `hl.dsp.focus({ monitor = ... })` がポインタをモニタ中央へワープしていた（実測: 400,200 → DP-1 中央 400,975 → DSI-1 中央 600,350）。Omarchy 既定は `cursor:warp_on_change_workspace = 1`、`warp_on_monitor_change = -1`（前者に追従）。`warp_on_monitor_change = 0` はこの focus 経路では無効。`cursor:no_warps = true` なら focusmonitor でもワープしない。
- 修正: ユーザー Hypr の `duo-dsi1-menus.lua` で `hl.config({ cursor = { no_warps = true } })`。duodeck の cursor keeper も reload 時に同じ設定を掛け直す。メニューは DSI-1 のまま。
- 検証 2026-12-06 02:04 JST Asia/Tokyo（uinput `duodeck-vtouch` を DP-1 に live map）: パッドで 250,180 → 563,180、再タッチ後 595,180（中央へ戻らず）。そのあとメニューは DSI-1。restack は同じ pid で dismiss の上。仮想デバイスは削除済み。バックアップ `~/.config/hypr/{hyprland.lua,duo-dsi1-menus.lua}.bak-nowarp` と `~/.local/bin/duodeck.bak-nowarp`。バイナリ sha256 `01cb348776f2b3005f806b1bdcd10f77d26ad107967ac50aaaf2c1f40946b28f`。
## テーマのホットリロード / Theme hot reload (2026-12-06 JST)
- `duodeck-core::theme::ThemeWatcher` が `~/.local/state/omarchy/current/theme/{colors.toml,shell.toml}` を1秒ごとに読み、内容が変わったときだけ `Theme` を返す（mtime ではなく内容比較なので、同一秒内の書き換えも拾う）。
- アプリ側は `Keyboard::new` で watcher を回すタスクを1本持つだけ。変化時は `theme` を差し替えて `cx.notify()`、レイアウト再計算なし。
- 起動直後の最初の poll は何も返さない（起動時に読んだテーマを二重適用しない）。
- `load_theme_from(dir)` を追加し、`load_theme()` は `theme_dir()` 経由で同じコードを通る。
- テスト6本追加（未変更で無反応 / colors 変更 / shell alpha 変更 / 1変更1通知 / ファイル出現 / 明示ディレクトリ読み込み）。core は 93 tests pass。
- デプロイ 2026-12-06 23:12 JST（sha256 `3a741ebb9c3469c3f1e98ee340da1cc8b31f450fbdaf783eb73b673e69980bf3`、前バイナリは `~/.local/bin/duodeck.bak-pre-theme` = `01cb3487…`）。Duo 上で native ビルド（rustup 1.100.0, `cargo build --release` 19m48s）。
- 実機検証 2026-12-06 23:12–23:14 JST: `colors.toml` の `accent` 変更→復元で2回、`omarchy-theme-set tokyo-night`→`catppuccin` で2回、同じ pid 70389 のまま `duodeck: theme reloaded` を計4回記録（`~/duodeck.log`）。レイヤーは1枚、`NRestarts=0`、ERROR/WARN なし（既知の portal.Settings WARN を除く）。テーマファイルは `accent = "#89b4fa"` に復元済み。

## パネルを開くと Deck が落ちる / Restack protocol error (2026-12-06 23:40 JST)
- 症状: 右上の Wi-Fi / Display などのパネルを開くと duodeck が exit 1 で落ち、`Restart=always` で復活していた（NRestarts 3）。
- 原因: `openlayer` で layer ロールを作り直したあと、Configure が届く前に GPUI が次のフレームを present し、新しいロールへバッファを attach して commit → `layerSurface was not configured, but a buffer was attached`。旧来の「unmap してから作り直す」だけではこの描画競合を防げない。
- 修正（`vendor/gpui-pre-linux`）: restack 中は `frame_loop = Unconfigured` にし、`draw` も `restack_pending` の間は描画しない（`redraw_requested` を立てて Configure 後に描く）。
- 検証 2026-12-06 23:40 JST: network / monitor / bluetooth / audio / power を開閉して restack 5回、pid 117781 のまま NRestarts 0、ERROR なし。

## Hide / Show (2026-12-06 23:46 JST)
- Hide キーと SIGUSR1（表示）/ SIGUSR2（非表示）。シグナルハンドラは atomic に信号番号を置くだけで、100ms ポーリングのタスクが surface を触る。
- 実装: layer surface を anchor TOP|LEFT・margin top 10000・exclusive zone -1 で画面外にコミット。show で元の anchor / margin / exclusive zone を復元。surface・renderer・状態は生かしたまま。
- `hyprctl layers` 実測: hidden `0 10675 800 600` → shown `0 675 800 600`、同一 pid、NRestarts 0。
- 入力メソッド連動の自動表示は未実装（シグナルと Hide キーのみ）。

## Deck UI (2026-12-06 23:46 JST)
- 起動時は Pad モード（`Mode::default = Pad`）。
- Pad のヒントは `tap: click 2F: scr 3F: r-click`（deck / compact 共通、`deck_hint`）。
- Pad 押下時の枠グローを削除（`gesture.active()` による accent 枠をやめた）。
- Pad モード: ⌨ を ✕ の左隣・同じ行に配置。
- Keys モード: ⌨ を出さず、右上にトラックパッドのアイコン（`RoundButton::ToPad`、Nerd Fonts の `nf-md-trackpad` U+F07F8。Lucide の touchpad は Nerd Fonts に未収録なので近似）。押すと Pad モードへ。
- 検証: uinput 仮想タッチ（`duodeck-vtouch` を DP-1 に実行時マップ）で touch#1 が `mode Pad`、⌨ タップ後 `mode Keys`、右上のトラックパッドアイコン後 `mode Pad`。core 102 tests + app 7 tests pass。バイナリ sha256 `27fe8437a5f87f9a707b8c2a4134c88450f73d0221860c44fb971b14aae7f4b8`。

## Deck UI 2 (2026-12-07 00:50 JST)
- Pad モード: ⌨ を ✕ の上に戻した（右下の同じ列）。Mic / 設定 / ✕ は Keys と Pad で同じ座標に揃えた。
- 戻る（Move / Hold）ボタンを歯車の設定ボタンへ変更。押すと `omarchy.menu` の `setup`（設定）サブメニューを DSI-1 に開く（`settings_command` で差し替え可）。Hold ドラッグは削除、タップ＆ドラッグは残る。
- Pad の Tile ボタンは現在のワークスペースレイアウト（tiling / floating / scrolling）を表示し、押すと `omarchy-hyprland-workspace-layout-toggle` で循環。押下時にローカルで次のモードへ進め、5秒ポーリングで実状態に追従。デッキのタッチでフォーカスが DP-1 に移るため、toggle の前に DSI-1 へフォーカスする（`run_on_main`）。
- Proxy（`StripItem::Link`）を削除。ステータスアイコンは右寄せのまま。
- キー文字を拡大: 既定 `font-size 20` / `small-font-size 14`（旧 16/12）。フルスクリーンは `full-font-scale 1.4` で 28 / 19.6 px。
- キーボードモードと Pad モードの丸ボタン（Mic / Move / Close）を同じ直径 `0.1146h` に統一。
- Pad 帯のワークスペース 1–5 は非選択時も塗り＋枠付き（ボタン形状）にした。
- Tile ボタンはアイコン表示（Lucide 相当: tiling=`md-view_grid` U+F0570、floating=`md-application_outline` U+F0614、scrolling=`fa-columns` U+F0DB）。Lucide は Nerd Fonts に無いため近似。幅はアイコン1文字分（`deck_layout_with_tile` で最小幅）。
- 「あ」キーは fcitx5 の状態に連動: `fcitx5-remote` が 2（active / mozc）なら `あ`、それ以外は `en`。押下時にラベルを即時反転し（5秒ポーリングを待たない）、5秒ポーリングで実状態に補正。
- 検証: core 108 tests pass。uinput で Tile 押下 → `omarchy-hyprland-workspace-layout-current` が dwindle→floating（DSI-1 のワークスペース）、「あ」押下 → `fcitx5-remote` が 1→2（keyboard-us→mozc）。デプロイ 2026-12-07 02:08 JST、sha256 `eee15171c3a28539454b1718ce00a449a0415698f4d18df0e6ea29b9c6e4954a`、NRestarts 0。目視確認用に grim を導入し、DP-1/DSI-1 のスクショで Pad（1–5 のボタン、レイアウトアイコン、Mic/歯車/⌨/✕ の位置）と Keys（同座標、20/14px、「あ」→タップ→「en」即時反映）を確認。
- Omarchy のテキストサイズは 16px（`~/.config/omarchy/shell.toml` の `[font] base-size = 16`、GTK factor 1.3636）。omarchy-duolite の `overlay/alarm/` に同梱。

## パネルで Deck が blink する件 / no dismiss twin on DP-1 (2026-12-07 00:30 JST)
- 原因: Omarchy の `Ui/KeyboardPanel.qml` はパネルを開くたび、パネル以外の全出力に透明な `omarchy-keyboard-panel-dismiss` をマップする。DP-1 ではそれが duodeck の上に載るため、duodeck が layer ロールを作り直して最前面に戻す → unmap/remap で一瞬消える。
- 修正: dismiss twin を DP-1 に出さない（`modelData.name !== "DP-1"`）。パネルは DSI-1 に開くので、DP-1 には dismiss 不要。
- 適用スクリプト: omarchy-duolite `scripts/omarchy/keyboard-panel-no-deck-dismiss.sh`（冪等、バックアップは `/var/backups/omarchy-duolite/`）。適用後 `omarchy-restart-shell`。
- 検証 2026-12-07 00:30 JST: パネル開閉で dismiss レイヤー 0、restack 0、pid 不変。

## リネーム / Renamed to duodeck (2026-12-07 JST)
- リポジトリ: `omarchy-lowerdeck` → `omarchy-duodeck`（GitHub も改名、旧 URL はリダイレクト）。
- クレート: `duodeck-core` / `duodeck-vk` / `duodeck-kimpanel` / `duodeck`、バイナリ `duodeck`。
- live: `~/.local/bin/duodeck`、`~/.config/systemd/user/duodeck.service` / `duodeck-watchdog.*`、`~/.local/bin/duo-duodeck.sh`、ログ `~/duodeck.log`、config `~/.config/omarchy-duodeck/`。
- layer namespace / app_id: `duodeck` / `omarchy-duodeck`。
- 旧版は `.bak-rename` で保持（`lowerdeck` binary, units, autostart, log）。Hypr autostart は `duo-duodeck.sh` を指す。
- 移行検証: 新 pid で layer `namespace: duodeck`、パネル開閉で dismiss 0 / restack 0、NRestarts 0。
- 2026-12-07 08:04 JST: zx01 の Ubuntu 開発機でクロスビルド（初回 11m39s、`7887bbb7819b15757582546bbe146ca7c2dce57d05b757af4d9ff1121ebdbb07`）したバイナリを Duo にデプロイ。起動後の autostart で稼働し、パネル開閉 restack 0 を確認。

## 未検証 / Still untested
- Real-app drag-and-drop by hand (file manager or browser), from both the pad view and the keys-view trackpad. Injected pad-view tap-drag and Move+drag already work; see the packages/autostart section.
- Real finger touch and multi-finger behaviour (tests used injected events on the same evdev device).
- Visual check of fonts / label sizes / colors on the panel (no screenshot tool on the Duo).
- Virtual keyboard keymap switching for ¥/£/• in real apps.
- 新しい Deck UI（Pad 起動・ヒント文言・グロー無し・⌨/✕ 配置）の目視確認。uinput でモード遷移は検証済み。

## 既知の課題 / Known gaps
- Repeat task ticks every 16 ms while a repeat key is held (fine, but could be timer-exact).
- Long-press preview popup, swipe, gamepad mode: not started. Trackpad: no fling/kinetic scroll of our own (clients get axis_stop for theirs), no ghost-contact filter for a second finger, no auto switch by focus.
- No kana layout; romaji only (Mozc converts).
- With kimpanel active, fcitx5's own candidate popup (top screen) is suppressed by design; set `kimpanel = false` in config to get the popup instead.

## Duo でのテスト手順 / Testing on the Duo
1. Install (needs permission): `sudo pacman -S fcitx5 fcitx5-mozc fcitx5-gtk fcitx5-qt vulkan-freedreno`
   then `systemctl --user restart omarchy-fcitx5.service` (already enabled by Omarchy) and add Mozc in `fcitx5-configtool` (or `~/.config/fcitx5/profile`).
2. Build on the Ubuntu dev host (zx01, see README `## Build`) and copy:
   `scp target/aarch64-unknown-linux-gnu/release/duodeck alarm@100.73.141.10:~/.local/bin/duodeck`
3. Stop wvkbd (optional, to run instead of it): `systemctl --user stop duo-wvkbd.service`
4. Run on the bottom screen:
   ```sh
   XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-1 \
   DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus \
   RUST_LOG=info ~/.local/bin/duodeck 2>&1 | tee ~/duodeck.log
   ```
   (if the GPU fails: prefix `WGPU_BACKEND=gl` or `TU_DEBUG=noconform`).
5. Config (optional) `~/.config/omarchy-duodeck/config.toml`:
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
3. Hide/show (signals + input-method activate), long-press preview.
4. Japanese end-to-end with fcitx5 + Mozc; tune the candidate bar.
5. PKGBUILD / fold into omarchy-duolite image.

## バーのトレイミラーとアプリピッカー / Bar mirror & app picker (2026-12-07 JST)

### 右上アイコン = 上バーの固定アイコン / Mirrored bar icons
- Pad ビューの右上は、固定の Display/Bluetooth/Wifi/Volume/Battery ではなく **上バー `bar.layout.right` のウィジェット** を出す。`status_watch` が `~/.config/omarchy/shell.json` を読み（`bar::parse_right`）、`omarchy.tray`（ドロワーのシェブロン）と `omarchy.camera`（カメラ使用中だけ出る）を除外、`omarchy.keyboard-layout` は `hyprctl devices -j` のレイアウトが2つ以上のときだけ、`omarchy.mv7plus` は `wpctl status` に MV7 があるときだけ表示し、**右端6個**を残す（`bar::visible_ids`）。
- グリフは `bar::glyph`（agents, Bluetooth, MV7+/mic, audio, network, monitor, power、未知は設定ギア）。バッテリーは残量グリフ＋% のサブ行、network/Bluetooth/audio は従来のサブ行を維持。
- タップはバーと同じパネルを `panel-command`（`{panel}` 展開）で開く。power だけ `battery-command`。
- 今日の Duo の並び（tray / camera 非表示 / keyboard-layout 非表示 / agents / bluetooth / mv7plus 非表示 / audio / network / monitor / power）では **agents, bluetooth, audio, network, monitor, power** の6個。0.6768–0.9894 の幅を6分割して各38px、タップ可能。
- 6個を超える設定では右端優先で切る（power を残す）。

### `+` = アプリピッカー / App picker
- `+` タイルは `omarchy.dock apps` の代わりに **デッキ内ピッカー** を開く。トラックパッド面を2列グリッド（1ページ6行＝12個、超えるとページ矢印）で置き換える。
- 一覧はインストール済み `*.desktop`（`$XDG_DATA_HOME`, `$XDG_DATA_DIRS`, `~/.local/share/applications`）。NoDisplay/Hidden を除外し、ヘルパー（`app_store::SKIP_IDS`: gcr-prompter, Xwayland, pinentry, Quickshell, fcitx5 本体/ラッパー）を落とし、同名は1つ、名前順。先頭は `builtin:terminal` と `builtin:agent`（従来の2タイル）。
- 各行はアイコン名から決めたグリフ（Alacritty/Htop/mpv/Fcitx/Voxtype など、未知は頭文字）＋名前（幅に合わせて `…`）＋右端のピン。行タップで DSI-1 に起動、`Terminal=true` は `terminal-command`（既定 `alacritty -e`）経由。
- 下中央は **ピン留めリスト**: 最大6個＋`+`（ピッカー閉）/`✓`（開）。ピッカー表示中は各タイル右上に `×` バッジが出て、押すとピン解除。
- 保存先 `~/.config/omarchy-duodeck/pinned.toml`（`apps = [...]`）、既定は `builtin:terminal`, `builtin:agent`。7個目は拒否してログのみ。
- 設定キー `apps-command` は削除（ピッカーが置き換え）。

### 検証 / Verification (2026-12-07 09:43 JST Asia/Tokyo)
- `cargo test -p duodeck-core`: **130 tests pass**（bar 9 / apps 9 / deck の新レイアウト群を含む）。aarch64 cross build（zx01, release）: `duodeck` 26 MB。
- 実機 sha256 `181f3896846d1398d9b27bb9667c670c84b21264999c5e4469d8dd8bf9a47d94`（バックアップ `~/.local/bin/duodeck.bak-pre-picker`）。サービス active。
- uinput 仮想タッチ `duodeck-vtouch` を `hyprctl eval 'hl.device({ name = "duodeck-vtouch", output = "DP-1" })'` で実行時マップ（ディスク未書き込み）して操作:
  - Pad 起動時: 右上6アイコン、下中央 Terminal / Agent / ＋。
  - ＋ タップ → ピッカー（2列・6行、ピンは Terminal/Agent が accent）→ Fcitx 5 Configuration のピンをタップ → 下中央が3タイル＋✓、Fcitx のピンが accent。
  - `×` タップ → 2タイルに戻る。`✓` タップ → トラックパッド＋ヒントに戻る。
  - ミラーした audio アイコンをタップ → DSI-1 に `オーディオ` パネル、DP-1 の dismiss をタップで閉じてデッキ復帰。
- 目視スクショ（DP-1/DSI-1, grim）で確認。ピッカーの名前は幅で `…` 切り、行からはみ出さない。
