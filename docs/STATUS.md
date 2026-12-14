# STATUS (2026-12-05 JST)

## できていること / What works (built and unit-tested on the dev box)
| Part | State |
|---|---|
| `duodeck-core` | Layout (Omarchy Pocket-style ABC / 123 / #+=, 10-key rows + bottom row 123・あ・Ctrl・Alt・Space・.・←↑↓→), keyboard state (one-shot / locked Shift, latching Ctrl/Alt, chord label), key repeat (0.4 s, 66 ms, max 40), Omarchy theme (`colors.toml` + `shell.toml` alphas, abdxdev-style fills), config. **171 unit tests pass** (3 parse `hyprctl monitors -j`; menu-hold / optical-offset / bar-cell geometry pins included). |
| `duodeck-vk` | `zwp_virtual_keyboard_v1` on its own Wayland connection/thread; US keymap via xkbcommon; non-US chars (¥ £ •) via a temporary one-key keymap (wvkbd style). Compiles; `examples/type_hello`. |
| `duodeck-kimpanel` | `org.kde.impanel` DBus panel: receives `SetLookupTable` + preedit/visibility signals from fcitx5, sends `SelectCandidate` / page up/down. 4 unit tests pass. |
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
- Real-app drag-and-drop by hand: **verified 2026-12-11** — Thunar file→folder drops from both the pad view and the keys-view small pad, with real fingers (long-press drag). Browser D&D still untested.
- Real finger touch and multi-finger behaviour: exercised by hand on 2026-12-11 (two-finger menu hold, long-press drag, two-finger scroll); injected-event tests remain the norm for edge timing.
- Visual check of fonts / label sizes / colors on the panel: grim screenshots used since (DP-1/DSI-1) — see the 2026-12-11 entries.
- Virtual keyboard non-US symbols ¥/£/•: **verified 2026-12-11** in Alacritty, including rapid successive taps (combined-keymap design below).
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

## 変換候補のスライド選択と候補専用バー / Candidate slide & candidates-only bar (2026-12-07 JST)

- **選択は指を離したとき**: 候補バーに触れるとそのセルが押下表示になり（`duodeck_core::candidates::Slide`）、指を横に滑らせるとハイライトが追随、離した位置の候補を `SelectCandidate` で確定する。着地だけでは何も選ばない。ページ矢印も離したときに `LookupTablePageUp/Down`。2本目の指はバーを奪えない。離した位置がバー外なら何も選ばない。compact（height>0）と full deck の両方で同じ経路。
- **変換中は候補だけ**: full deck の keys ビュー右上にあったトラックパッド・チップ（`ToPad`）は composing 中は描かない。候補バーは strip 全幅（804px 相当）を使い、バーアイコンも出さない。ページ矢印は右端36px。
- **文字がはみ出さない**: `fit_text` は ASCII 0.62em / CJK 1.0em で幅を見積もり、収まるまで縮小し、最小 9px でも入らなければ `…` で切る（以前はかなを 0.62em で数えて 14 字が 70px セルに重なっていた）。候補フォントは新設定 `candidate-font-family`（既定 `Maple Mono NF CN`、空なら `font-family`）。gpui はフォールバック・フォントのグリフを固定サイズで描くため、かなは主フォント側で持たせる。
- 候補はセルを root 直下の絶対配置で描く（`candidate_strip` は `Vec<Div>` を返す）。入れ子のバーだと text_size の絞り込みが届かなかった。
- 検証（実機, uinput 仮想タッチ `duodeck-vtouch` を実行時マップ）:
  - ユーザーの実例（愛 / ああ / あ）を kimpanel に注入 → 3等分のセルに大きく表示、最初のセルが accent、ToPad チップ無し。
  - 8×長いカナ（10字）→ 各セル内に縮小、はみ出し無し。8×40字 ASCII → `…` 切り。
  - 候補0→候補2へスライド → D-Bus で `SelectCandidate(2)` が1回だけ（着地では出ない）。4→4 のスライドで `SelectCandidate(4)`。
  - `cargo test -p duodeck-core`: **144 tests pass**（Slide 5件、fit_text 4件、CJK/ASCII 幅 1件を含む）。
- デプロイ sha256 `9d3f1c1321e3a84f5c8f7df4ba99db98077c4b34ae160e3ad8a2f0b10a3af0b6`（バックアップ `~/.local/bin/duodeck.bak-pre-cands`）。サービス active。
- 補足: duodeck を再起動すると、既に生きている fcitx5 の入力コンテキストは古い kimpanel 接続のまま候補を送らないことがある（新しい入力コンテキスト＝新しいターミナルで直る）。検証は新規ターミナルで行った。fcitx5 を再起動すれば全コンテキストが再接続する。

## 変換中の左右フリック / Horizontal flick while converting (2026-12-07 JST)

- 変換中（kimpanel が候補/プリエディットを持つ間）だけ、パッド面の**1本指・高速の横スワイプ**をフリックとして扱う。右フリック = Space（次の候補へ）、左フリック = Shift+Space（前の候補へ）。パッドビューの大きなトラックパッドと、キービューの下パッドの両方。
- 検出（`duodeck-core::trackpad`）: 移動 ≥28px、横移動が縦の1.5倍以上、触れてから ≤300ms。検出した時点でそのジェスチャのポインタ移動は止め、離したときに `PointerOut::Flick(Left|Right)` を1回だけ出す。タップ/タップドラッグ/2本指スクロール/3本指ホイールには影響しない。
- 変換していないときはフリック無効で、速い横スワイプでも通常どおりポインタが動く。有効判定はジェスチャの各イベント時点の `composing()` で行う（候補状態が変わっても古いフラグが残らない）。
- フリックは仮想ポインタには流さない（`duodeck-vk` は無視）。`Keyboard::handle_pad_outputs` がフリックだけ取り出し、変換中なら IME に Space / Shift+Space を送る。compact（height>0）も同じ経路。
- 検証（実機, uinput 仮想タッチ）:
  - 変換中に右フリック: カーソル 200→231（最初の1イベント分だけ）、ログ `flick Right -> IME candidate shift`、`あい` が `愛` に変換されるのを確認。
  - 左フリック: `flick Left`（キービューの小パッド）。
  - 非変換中の同じスワイプ: カーソル 231→0 まで移動し、フリックは出ない。
  - `cargo test -p duodeck-core`: **150 tests pass**（flick 6件追加）。
- デプロイ sha256 `387d72d5133d92673d9646e8c0d862c5ae8a353813afdb8884695a1cec2d31a5`。サービス active。
- 注意: この fcitx5 + kimpanel 構成では、予測候補が出ている状態の Space が予測を確定して変換表を閉じることがある（IME 側の挙動）。左右フリックはその Space を送っているだけ。

## 候補の間引きとページ矢印 / Candidate cleanup & page arrows (2026-12-07 JST)

- `[ひらがな]` `[全]` `[アルファベット]` のような入力モード/注釈だけの候補は表示しない。実候補に付く注釈（`亞 [亜の旧字体]`）は落として候補本体（`亞`）だけ出す。判定は `duodeck-kimpanel::clean_candidate`。
- 間引いた分だけ表示 index と IME の index がずれるので、`CandidateState.orig`（表示 index → fcitx lookup-table index）を持ち、タップ/スライド確定時に元 index で `SelectCandidate` を送る。カーソルの highlight も元 index で比較。
- `ShowLookupTable(false)` で候補・orig をクリア（隠した表が残って古い候補が出続けるのを防ぐ）。
- ページ矢印は両端: `‹` は左端、`›` は右端。幅 56px（`candidates::PAGE_ARROW_W`）、文字は `font-size × 1.3`。候補はその内側に割り付く。
- 検証（実機, fcitx5 と duodeck を再起動した素の状態から）:
  - `a` 入力 → 予測「愛 ああ [ひらがな] ああ愛」→ **スペース1回**で変換表「愛 あ 亜 有 在 ア 吾 阿 + ›」が出る（`亞 [亜の旧字体]` は `亞` 表示）。
  - `›` をタップ → 2ページ目で左端に `‹` が出る（端に配置、文字も大きい）。
  - `cargo test -p duodeck-core`: 150 / `cargo test -p duodeck-kimpanel`: 4 件 pass。
- デプロイ sha256 `73318be342507767ddc7ba0c9f5587bc2615277804f8f6149a356add12070b30`。

## スペースの暴走 / Space key runaway (2026-12-07 JST)

- 症状: 変換中にスペースを1回押しただけで候補が延々と進む。`busctl monitor` で `org.kde.impanel2.SetLookupTable` が **40/秒**（Hyprland の repeat_rate）流れ続けることを確認。IME を止めても（`fcitx5-remote -c`）アプリにスペースが連打され続けた。
- 原因: Hyprland 0.57 の既知バグ。fcitx5 の IME grab（`zwp_input_method_v2`）越しにキーリリースが落ち、キーリピートのタイマーが孤児化する（hyprwm/Hyprland #15968, #16275, #16299）。仮想キーボードのスペースで再現し、**別のキーを押すと止まる**。実機キーボードのスペースでは起きない。
- 回避策（`duodeck-vk`）: スペースの release の 25ms 後に、使われないキー **F24**（evdev 194）を press/release して孤児化したリピートを止める。副作用なし（IME/アプリは無視）。`SetLookupTable` の流量が 140回/5s → 0〜2回/5s に戻るのを実機で確認。
- なお、スペース1回で変換表が出るかは IME の状態依存: 予測候補が出ている最中のスペースは、fcitx5+Mozc が予測を確定して表を閉じることがある（IME 側）。`fcitx5-remote` の直後など、プリエディットが変換済みの状態では確定として振る舞うことがある。
- 検証: `cargo test -p duodeck-core` 150 / `-p duodeck-kimpanel` 4 pass。デプロイ sha256 `0284cc3441bfcab2bfdc41cb581dba1a8a559d023df230505d6071c6b457a956`。

## スペース修正の追加調査 / Space follow-up (2026-12-07 JST)

- スペースのリピート暴走は、**解放イベントだけ**（KEY_UNKNOWN 240 の release、押下なし）を 25ms 後に送る方式に落ち着いた。押下を伴わないので IME には何も届かない。実測で `SetLookupTable` は 1回/5s 程度（暴走時 140回/5s）。
- kimpanel が死ぬと fcitx は自前の候補ウィンドウを出し、候補が重なって見える。`Kimpanel::spawn` のスレッドを再起動ループにし、`RequestName` の reply 1/4 以外は 700ms 後に再試行、成功ごとに `PanelCreated` を再送するようにした。duodeck 再起動で fcitx 側ログに `Kimpanel new owner: :1.xxx` が再び出るのを確認。
- `ShowLookupTable(false)` で候補を消さないように変更（予測表の hide が変換表の直後に来て、出たばかりの候補を消していた）。空の SetLookupTable が来たら消える。
- **スペース1回で変換候補が出るかは IME 次第**。fcitx5+Mozc の予測候補表示中は、スペースが「予測の確定」として働き、変換表を開かずに確定することがある（アプリ側からは制御不可。Tab は予測内の移動になるだけ）。予測（サジェスト）を切ればスペース＝変換に固定できるが、入力中の「愛 ああ あ」履歴も出なくなる。
- 検証: core 150 / kimpanel 4 tests。デプロイ sha256 `752ba7b33c764fca1216c30232b66f569ca125f013194feaffc881f244b54e00`。

## スペース後の帯ヒント / Post-space strip hint (2026-12-07 JST)

- 変換表が出ている最中にスペースを押して表が閉じたとき、帯が即座にバーアイコンへ戻らないようにした。代わりに 2.5 秒間 `もう一度スペースで変換` を表示する（`Keyboard::post_space_hint`）。その間は右のトラックパッド・チップも隠し、帯へのタップは無視。
- 判定は Space（コード57）の press を出した時点で `composing()` だったか。別のキーを押すと即座にヒントを解除。タイマーで 2.5 秒後にアイコンへ戻る。
- IME の挙動自体は変えない（予測オン設定のまま。スペース1回目の意味は fcitx5+Mozc が決める）。
- 実機: `a` → 予測 → スペースで `もう一度スペースで変換` が帯に出る → 3秒後にアイコンへ復帰、を DP-1 のスクショで確認した。
- デプロイ sha256 `cf5fecb90c2f15ce979dad09ab66f1f913fe20e9f943da173fc67e07a833871d`。

## メニューのフォーカス・レース / Confirmed dispatch (2026-12-07 JST)

- `run_on_main` は以前「DSI-1 へ focus → 0.15 秒 sleep → コマンド」。デッキのタッチで focus が DP-1 に移る直後だとメニューが DP-1 に乗ることがあった。
- 修正: focus ディスパッチ後、`hyprctl monitors -j` の `focused` が DSI-1 になるまで 10ms 刻みでポーリング（最大300ms、`duodeck_core::hypr::focused_monitor` で JSON 解析）してからコマンドを実行。時間切れは警告ログを出して実行。
- 検証（実機）: `hyprctl dispatch "hl.dsp.focus({ monitor = "DP-1" })"` の直後にデッキのメニューボタンをタップ → `omarchy-menu` レイヤは `xywh 0 0 1200 675`（DSI-1）にだけ出現、DP-1 側には無し。`did not take focus` の警告は 0 件。メニューをもう一度タップして閉じた。
- テスト: core 153（hypr 3件追加）。デプロイ sha256 `f14b9b36e726e26c95d23b75442e520fa01dd7392b3d55a0a0ef418c3c4a16f6`。

- 2026-12-08 01:19 JST: メニュー/パネルのフォーカス確認待ち版（`f14b9b36e726e26c95d23b75442e520fa01dd7392b3d55a0a0ef418c3c4a16f6`）を zx01 でクロスビルド（インクリメンタル 3m46s）してデプロイ。`hl.dsp.focus({monitor="DP-1"})` 直後のメニュータップでも `omarchy-menu` は DSI-1 のみ。core 153 / kimpanel 4 tests pass。`origin/main` `f4eb8be`。

## ミラーアイコンのタップ隙間 / Bar icon hit gaps (2026-12-08 JST)

- 実機ログで、デッキ上部のミラーアイコン列へのタップ9回のうち3回が無反応。座標は x=708–711 で、ネットワークとモニターのアイコンの間の **3.92 logical px の隙間**（`icon_gap = 0.0049 * w`）に落ちていた。`deck_hit` は描画用の `bar_icons` 矩形で完全一致判定するため、隙間は `StripEmpty` になっていた。
- 修正: 描画はそのまま、ヒット専用の `bar_hits` を追加。各アイコンの左右に `icon_gap / 2` を足し、隣どうしが隙間の中央で接するようにした（最初と最後は端でクランプ）。
- 実機検証（仮想タッチ、デッキ 800x600）: x=708 → `omarchy.network`、x=710 → `omarchy.monitor`、x=687（ネットワーク中心）→ `omarchy.network`。以前は 708–711 が全部無反応。
- パネルの表示先は従来どおり `run_on_main` の `main_output`（上画面）。**下画面には出さない**（`deck_input.rs` にコメントで明記）。
- デプロイ sha256 `88546a1df30aedb1b6aef6953b6dbc4d73514c32fae58ac4d508590e005626f7`。core 154 tests pass。

## デッキの仮想カーソルクリック / Virtual pointer clicks (2026-12-08 JST)

- 症状: デッキのパッドでカーソルを上画面のオーディオパネルのスライダーに合わせてタップしても、音量が変わらずパネルも閉じない。
- 原因: タッチ開始時に Hyprland がシートのフォーカスをデッキ面へ移し、直後に duodeck が送る `zwlr_virtual_pointer` のボタンが**カーソル下のパネルではなくデッキ**へ届いていた。デバッグログで `vp: button code=272 pressed=true/false` の送出は確認済み。同じ座標への uinput マウスクリックでは音量が変わるため、パネルの当たり判定は正常。
- 修正: ボタン押下の直前にゼロ移動の `motion` + `frame` を送り、カーソル位置で再ヒットテストさせてフォーカスを引き直す（`crates/duodeck-vk/src/pointer.rs`）。
- 検証: パネルを開き、カーソルをスライダー (874,203) に置いてデッキのパッドをタップ → 音量 68% → 34%、パネルは開いたまま。デプロイ sha256 `10748ac9f1ccc8b582a181f40af491e8df42081131f9f8a3b2fddb4654eae886`。
- 併せて上画面のタッチ回転（`himax-touchscreen` transform = 1）を Hyprland 側で修正済み（omarchy-duolinux `1483a1d`）。

## やってはいけないこと / Do not (2026-12-08 JST)

実機で踏んだ地雷。戻さないこと。

- **パネル・メニューをデッキ画面 (DP-1) に出さない。** すべて `run_on_main` で `main_output`（上画面）に出す。下画面に出すと duodeck の layer と重なり、オーナーからも「下画面にパネルを出すのは絶対にしない」と明示されている（`deck_input.rs` の `run_on_main` のコメント）。
- **ミラーアイコンの当たり判定に描画用の Rect をそのまま使わない。** `icon_gap`（800px で 3.92 logical px）が死に領域になり、指のタップが `StripEmpty` で捨てられる。描画は `bar_icons` のまま、判定は `bar_hits`（左右に gap/2 ずつ広げて隣と接する）を使う。
- **`zwlr_virtual_pointer` のボタンをモーションなしで送らない。** デッキのタッチがシートのフォーカスをデッキ面へ移すため、そのままのボタンはカーソル下のパネルではなくデッキへ届く（パネルは閉じもせず反応もしない）。押下の直前にゼロ移動の `motion` + `frame` を送って再ヒットテストさせてからボタンを送る（`duodeck-vk/src/pointer.rs`）。
- **上画面 (DSI-1) のタッチ座標が表示と一致していると仮定しない。** Hyprland 0.57.2 はタッチを出力 transform なしでモニタに写すため、`himax-touchscreen` に `transform = 1`（libinput 行列 `(x, y) → (1 - y, x)`）が必要。無いとスライダーを押してもカード外と判定され、パネルが閉じるだけになる（omarchy-duolinux `1483a1d`）。

## ゲームパッドの L1/R1 legend (2026-12-08 JST)

- `duopad`（別プロジェクトの daemon）が L1/R1/L1+R1 の層を `/run/user/1000/duopad.layer` に書く。duodeck は 100ms ごとにそれを読み（当初 50ms、2026-12-11 に変更）、変化したときだけ `legend` 状態を更新する。
- 保持中は Deck 全面に Omarchy Pocket 風の legend を描く（`crates/duodeck/src/legend_view.rs`、モデルは `duodeck-core/src/legend.rs`）。L1=Window（Focus/Full/Split/Menu/Close/Shrink/Grow/Scroll/Keys）、R1=Move（Swap/Max/Flip/New/Reopen/Wallpaper/Bar）、両方=Workspace。
- 検証: `echo window > /run/user/1000/duopad.layer` で Deck に legend が出るのを grim（DP-1）で確認。`plain` で元の Deck に戻る。
- 見た目は Pocket の legend に合わせた: 十字は土台＋シェブロン＋中央クロスヘア、左スティックの円、タイトル上の層アイコン、フェイスは円内アイコン＋右上に ABXY バッジ、START/SELECT はスタジアム型にアイコン付き。
- 十字は土台の腕の中央にシェブロン、中心にクロスヘアを置き直し、フェイスは右へ移動、ABXY の丸は塗りつぶして下の円の線が見えないようにした。デプロイ sha256 `c08ee2ae42df8cf25b283b78dfe3a832938b1be1c395320bd86fa1aba77dcd14`。Workspace の上下アイコンは十字の腕に収まるコンパクトな四角＋矢印に。。Workspace は上下を square-arrow-up/down-exit、タイトル上は columns-3 に。Keys ビューのトラックパッドに「A Enter · B Backspace · X Tab / Y Space · START Esc」を追加。。十字中央は Lucide cross の＋、左右は ❮❯ を太字・大きめに。。L2/R2 の −/+ アイコンはラベルと分けて大きくした。。Shrink/Grow は L2/R2 と中央揃え、Focus は十字と中央揃え、Window アイコンは Lucide の app-window（角丸四角＋タイトルバー線）、十字はさらに上へ。。十字はフェイス群と同じくらいの大きさにして左へ、ショルダーは大きく四角寄りの角丸に。Shrink/Grow は L2/R2 の下、フェイス群はさらに右へ。。core 158 tests pass。

## 長押しドラッグ、メニューホールド、アイドルCPU、光学補正 (2026-12-11 JST)

- **長押しドラッグ**: パッドを `long-press-drag-ms`（既定 800）止めてから滑らせると、ボタン押下のままドラッグになる（ドラッグ&ドロップ用）。誤って触っただけでは発火しないよう遅めに設定。実機で Thunar のファイルのドラッグ&ドロップを確認。
- **✕ボタンのハイブリッド化**: Omarchy パネル（`omarchy-keyboard-panel` / `-dismiss`）が開いていれば Escape で閉じ、なければ `window.close()` でウィンドウを閉じる（`hypr::panel_open` が `hyprctl layers` で判定）。Esc だけではアプリは閉じず、`window.close()` はレイヤーシェルパネルを閉じられないため分岐させる。
- **2本指ホールドでコンテキストメニュー**: 2本指を `pad-menu-hold-ms`（既定 350）止めると指を離さずに右クリックが発火してメニューが開き、そのまま滑らせて項目に合わせ、指を離すと左クリックで選択する（`trackpad` の menu_drag 状態、移動なしのリリースは誤爆防止で無効、3本目はキャンセル、早い移動は従来どおりスクロール）。背景: Hyprland 0.57.2 ではポップアップ表示後に新しいタッチダウン（パッドの指置き含む）が始まると xdg_popup の grab が即キャンセルされるため、通常の移動・タップでは項目を選べない。代替はメニュー項目のトップ画面直接タップ。このジェスチャは「開いた後に新しいタッチダウンが起きない」ので届く。ホールド判定は 16ms の `tick()` でも行う（`has_pending_tap_drag` にメニューホールド待ちを含めてタスクを生かす。旧実装では2本指でタスクが終了し判定が走らなかった）。
- **アイドルCPUの見直し**（15秒スレッド別計測で約6.5%→約2.2%、RSS 約156MB は不変でリークなし）:
  - legend ポーリングは `legend::LayerTracker` でタスク側比較し、変化時のみ UI を起こす（従来は 50ms ごとに無条件 `update()`。ポーリング自体も 50ms→100ms）。
  - ステータス取得は2段階（`status::is_full_poll`、4回に1回だけ nmcli/bluetoothctl/wpctl 等のサブプロセス群を実行。バッテリー sysfs とバー行は毎回）。
  - SIGUSR1/2 は signalfd 化（`signals.rs`）。メインスレッドでブロックして signalfd スレッドがチャンネルへ転送、アイドル時は起きない。失敗時は従来のハンドラ+ポーリングにフォールバック。実機で hide/show 動作を確認（非表示時は `0 10675 800 600`）。
  - `ThemeWatcher::poll` は mtime+len の stat ゲートを通ったときだけファイルを読む。
- **グリフの光学中心補正**: grim スクショのインク実測で、歯車（右 +3.4px）・キーボード（+4.1px）・バーアイコン（agents/network/monitor/power は +3〜4px）はいずれも前進幅の中心より右に描かれていた。core に補正値を持たせた（`RoundButton::optical_dx_em`、`IconView::dx_em`、単位は em）、描画時に相対オフセットで左へ寄せる。補正後の残ズレは ±0.6 logical px 以内。
- **バーアイコンのセル**: 当初は slot 幅×ストリップ高の縦長方形で、小文字行（% 表示）の有無でグリフの高さが揃っていなかった。セルをストリップ高の正方形にし、小文字行は常に確保してグリフを同列に揃えた。6個時は横に少し重なるため、ゾーン開始を `0.6768w` → `0.62w` に広げて中心間隔を約50px（800px幅時）にした。ヒット矩形は従来どおりスロット全面（隙間の死に領域なし）。
- デプロイ sha256 `37ca131ffbbeae11b6c97dff659e704d302e2a38c78277ef62c2d0c0980585a4`。`cargo test -p duodeck-core`: 171 tests pass。legend は 100ms ポーリングでも `echo window > duopad.layer` で表示・`plain` で復帰を grim で再確認。
- 後片付け: テスト用に作った `~/Downloads/{alpha,bravo,charlie,delta}.txt` と残骸 `~/.local/bin/duodeck.gz.part` を実機から削除。

## 記号キーの競合修正 / Symbol keymap race (2026-12-11 JST)

- 症状: ¥£• を続けて速く打つと全部 ¥ になる（単体では正しい）。対策としてキーマップ切替の前後に sleep を入れた版は逆に何も出なくなった。
- 原因: 記号ごとに one-key キーマップへ差し替えて押していたが、Hyprland の仮想キーボードのキーマップ適用は非同期で、切り替えと押下が競合する（同一バッチ内の切替+押下は同期的に効くが、分離するし待つほど壊れる）。
- 修正 (`duodeck-vk`): 起動時に US キーマップ文字列へ ¥£• を固定キーコード 242/243/244（xkb `<I250>`–`<I252>`、数値キーシム `0xa5`/`0xa3`/`0x1002022`）として一度だけ登録し、記号は押下だけで出す。切替自体を無くした。文字列の検証は libxkbcommon で実施（`xkb::Keymap::new_from_string` のダンプで各コードのキーシムを確認。ホストの `xkbcomp` バイナリは名前解決の癖が違うため使わないこと）。
- 検証: 実機で通常文字＋¥£• 連打がすべて正しく出ることを確認。

## GPUI-Kit 移行 + vendor patch (2026-12-13 JST)

- gpui-pre 0.3.16 + gpui-kit 0.13.0 を採用済み。Modes切替は Kit TabBar (underline)、丸ボタンとバーウィジェットは Lucide アイコン (AllAssets)、ファクトリーリセット確認は duodeck 内のパネルから実行する (commits 8d29b6c / 0379933 / 0acbd14 / 647d71b、QML側トリガーは duolinux b2c8ee3)。
- vendor patch 再適用手順 (gpui-pre バージョンアップ時): 1) 新しい crates.io の gpui-pre-linux を `vendor/gpui-pre-linux` に複製して [patch.crates-io] を向ける。2) `patches/0001`〜`0004` を順に適用し、コンフリクトしたら手で移植する。3) `cargo test -p duodeck-core` + cross build + 実機スモーク (起動/タッチ/表示・非表示/パネル上の再restack)。
- 既知の描画癖 (gpui-pre 0.3.16): 新規サブツリーの最初のテキスト要素が描画されないことがある。各要素を同色で二重に描いて回避している (`render_reset_alert` 参照)。Kit Alert の TextView は deck の配置文脈でレイアウトが崩れるため不採用。Lucide SVG アイコンも同種のサブツリーでは描けないことがあり、警告▲は文字グリフで代替した。
- リセット確認の Confirm 実行 (duo-factory-reset) は実機で未検証 (ロックパターンを実際に消す破壊的操作のため、タップ検証はオーナー確認待ち)。表示とフラグ経路は検証済み。
- 残り画面の棚卸し (2026-12-13、scout監査): 候補バー/legend/キーキャップ/compact pad_view は全て手書き据置きで確定。Kit候補 (List/Kbd/Tag/Badge/Button) は固定高 (20〜44px) とテーマ依存の見た目で、deckの固定ジオメトリ (ストリップ50px、キー行82px) と手動hit-testに合わない。Buttonは高さ20/24/32px＋ホバー/フォーカス状態が合成マウスと競合するため不採用。Tabsの「固定高Kit chromeを大きいスロットに置き、タップは手動hit-test」は唯一の実績パターン。
- レビュー指摘の修正 (2026-12-13): vendor移植で落ちていた restack drawガードと layer表示/非表示フックを復元し `patches/0005` として記録。リセットパネルはウィンドウ中央＋コンテンツ高で計算するよう変更 (Keys画面でも警告がはみ出さない)。Pad画面のモードタブがトラックパッド右端を食っていたのを是正。変換中のTabsは非表示。フラグ検知時の表示呼び出しと指状態クリア、compactモードでのフラグ消費を修正。Settingsボタンはタッチ後にパネルを閉じる。実機での hide/show・restack・タブ/アラートのタップ確認は残っている。
- 訂正 (2026-12-13): Pad画面のモードタブはオーナー希望により元のフルサイズ (ストリップ高50px、Closeに右揃え) に戻した。トラックパッド右端との重なりは仕様として受容する。
- Kit Button 採用 (2026-12-13): アラートのCancel/Resetは Large、丸ボタンとモードボタンはアイコン専用Customサイズ (直径は従来の丸と同じ) + 円形、ストリップのEsc/Tab/^C等とワークスペース番号は Medium をセルいっぱいに表示。内部マージンは gpui-kit のサイズトークンに従い、色は deck テーマを上書きで合わせた。Menu/Tileセル・タイル・キーキャップは従来どおり手書き。

## GPUI Settings 画面への移行完了 (2026-12-13 JST)

- 設定画面 (歯車ボタン) は duodeck 内 GPUI で描画する自前実装に移行完了。6タブ: Lock / Pattern / Power / Factory Reset / Shortcuts / Buttons。歯車は内部で設定を開閉する。旧 QML プラグイン `duo.settings` は 2026-12-13 に実機 (`~/.config/omarchy/plugins/`、`shell.json`、デスクトップエントリ) と omarchy-duolinux overlay の両方から撤去済み (実機バックアップは `~/retired-qml-20261213/`、QS の再読み込み/再ログインで完全反映)。
- Lock/Power は既存 helper (`duo-lock-config` / `duo-governor-config`) を background_executor 経由で実行。Factory Reset は既存アラート表示から `duo-factory-reset --settings --yes`。
- Shortcuts: `duo-pins-config` のピン一覧 (最大6) をトグル。ピン済みは Pin、未ピン状態は PinOff アイコンで表示。行ドラッグでスクロール。
- Buttons: `duo-buttons-config` のレイヤー (`plain`/`window`/`move`/`workspace`) ごとにバインディングを表示。上書き済みはアクセント色。Edit でプリセット選択行を開き、プリセットは循環ボタンで切り替え、Apply で適用、Reset で既定に戻す。`duodeck-core::settings` (parse/render/preset catalog、TDD)。
- Pattern: `duo-pattern-client` を子プロセスとして常駐させ JSON 行プロトコルで通信 (`status`/`verify`/`set`/`change`)。3x3ドットはタッチドラッグで描画し、`duodeck-core::pattern` の adjacency/補間/二重描画フロー (`PatternFlow`) で処理する。`pattern_invisible` は Lock タブのトグルがそのまま効く。線分描画は未実装 (ドットのみ)。ロック中の残り秒数はポーリングでカウントダウン表示。
- 座標系の注意: GPUI の viewport は物理ピクセル (1280x960) で返るため、タッチ注入での確認は物理座標で行うこと (論理 800x600 で割ると半分ずれる)。
- 検証 (2026-12-13, 実機): core 190 tests pass。aarch64 cross build 成功 (sha256 `8a8c30ac…`)、全タブを uinput 仮想タッチ (`vt-b1` を DP-1 に live map) で開いて grim 確認。Pattern は短い描画で `Use 4+ dots` の拒否経路まで確認 (実パターンの verify/change 成功経路は未検証: 実パターンを推測で送るとロックアウトに数えるため)。
- 残り: (1) Pattern の成功経路はオーナーの実機タップ確認待ち、(2) コミットはオーナー承認後。

## 設定画面 polish (Kit Form/List/Dropdown 化) (2026-12-13 JST)

- レールタブの高さを ×1.6 (48→76.8px) にして押しやすくした。コンテンツ側ボタン文字はタイトルサイズ (`font_px×1.15`、上限36) に統一し、レールは従来の80%サイズを維持。
- Lock: gpui-kit Form + NumberInput (3数値項目) + Switch 化。`InputState` のデフォルト内部ステップ (`Fixed(1)`) が `Step` イベントを抑制するため `set_step(None)` でイベント駆動に変更 (レビューで特定)。
- Power: ボタン幅をコンテンツ幅の60%、高さ64px。
- Shortcuts: gpui-kit List + delegate 化。ピン見た目は QML 時代のデザインを復元 (ピンON=アクセント塗り+白ピン、OFF=濃色+枠+減光ピン)。List は選択無効 (`set_selectable(false)`)。
- Buttons: 行ごとに Form + DropdownButton 化。適用中のプリセット名がボタンラベルに表示され、メニューから選択即適用。上書き時のみ「Reset to default」をメニュー末尾に表示。スクロールはクリップビューポート固定+内側オフセット方式。
- Factory Reset: 警告文を Alert (error) 化し、押せなかったボタン (テキストに隠れて不可視だった) を表示位置とサイズを直して実装。
- 検証 (2026-12-13, 実機): core 190 tests pass、app テストは `cargo check --tests` (aarch64) で型検証のみ (ホストnativeリンクは cross 環境変数の影響で不可)。release build sha256 `318e70a9…` をデプロイし、uinput 注入で操作検証: NumberInput ステッパー (300→360→300 で復元)、Switch (On/Off 復元)、Power 60%幅の内外タップ判定、ピン切替 (追加→解除で復元)、ドロップダウン選択 (A: Enter→Next wallpaper) と Reset to default (Enter に復元)、Buttons スクロール (クリップ固定)、リセット確認パネル表示 (実行せず再起動で閉じた)。レビュー指摘のスクロールクリップ移動と List 選択ハイライトも修正済み。

## 設定画面 polish 第2弾 (2026-12-13 JST)

- Close ボタン高さを ×1.5 (56→84px)。Lock の NumberInput は高さ79px + `Size::Size(px(42))` カスタムサイズで数字文字も拡大し、ラベル (タイトルサイズ) と釣り合わせた (49px では数字が横クリップするため42pxが実機での最適値)。
- Power ボタンを左右中央に配置し、間隔を24pxに拡大。
- Factory Reset: 説明文を Alert の TextView (markdown) 経由でタイトルサイズに拡大 (Alert の `title()` は文字列専用のため本文は TextView で渡す)。ボタンは左右中央配置。確認画面は gpui-kit `# AlertDialog` の採用を検討したが、`Root` 統合が必要で layer-shell の描画リスクが利益を上回るため不採用。代わりにカスタム確認パネルの本文・タイトル・ボタン文字をタイトルサイズにし、パネル幅上限を 560→900px に広げて文字のはみ出しを解消。
- Buttons: DropdownButton 高さを ×1.8 (101px)、幅640px、行ラベルをタイトルサイズに。リスト表示高さを拡大し scroll 行高を追随。
- Shortcuts: リストの上下に20pxマージン。
- 検証: cross build 成功 (sha256 `e86f74d0…`)、全タブを grim で確認 (Lock 数字のクリップ無し、Power 中央寄せ、確認パネルの文字収まり、Cancel ボタン中心タップで閉じること含む)。レビューで発見した確認パネルの描画/ヒット矩形ズレ (旧 0.8 倍で計算していたタップ判定が警告文上で Confirm になる危険な不整合) と Close ボタンとレイヤーボタンの重なりを修正済み。操作検証は前ラウンドの経路を再利用 (ステッパー/ドロップダウン等は前ラウンドで確認済み)。

## 設定画面 polish 第3弾 (2026-12-13 JST)

- コンテンツ領域の開始位置を Close ボタンの下 (インセット116px) に統一し、全タブの項目が Close と重ならないようにした。
- Lock: 「Hide pattern lines」のスイッチを自前実装に置換 (Kit Switch は最大44×24pxで高さ不足のため)。トラック176×96px・サム88pxで Input 行の高さに合わせた。NumberInput は高さ96px + `Size::Size(px(38))` で数字の上下クリップを解消 (42pxではまだ欠け、38pxで収まる)。
- Power / Factory Reset ボタンの高さを Close と同じ84pxに統一。
- Buttons: レイヤーボタン列とリストの間にボタン1個分 (64px) のマージンを入れ、ステータステキストはそのマージン帯に配置。DropdownButton のキャレットは Kit 側が Medium 固定サイズのため、通常ボタン + `DropdownMenu` トレイト + 自前シェブロン (40px) に置換し、行サイズ (101px) に合わせた (ボタン全体のタップでメニューが開く)。
- Shortcuts: リスト上下マージンは前ラウンドで実装済みのため変更なし (コンテンツインセットにより全体が下がる)。
- 検証: cross build 成功 (sha256 `c4d907d7…`)、全タブを grim で確認。カスタムスイッチの ON/OFF (復元済み)、ドロップダウン開閉を確認。core 190 tests pass。レビュー指摘で Pattern の「Change again」がコンテンツ下端から4pxはみ出す問題を発見し、パターンブロック全体を上に寄せて修正済み。

## 設定画面 polish 第4弾 (2026-12-13 JST)

- 全タブの項目開始位置を Close ボタンの下 (インセット116px) に統一。
- Lock: スイッチを自前実装 (0.6倍の106×58px、サム50px)。Kit Switch は最大44×24pxのため置換。NumberInput は高さ96px + `Size::Size(px(38))` で数字の上下クリップを解消。
- Power / Factory Reset ボタンの高さを Close と同じ84pxに統一。
- Shortcuts: ピン72px・行高96px・グリフ/アプリ名を1.5倍に拡大。
- Buttons: レイヤーボタン列とリストの間にボタン1個分のマージン。ドロップダウンは Kit `DropdownButton` に戻し、メニュー背景色を gpui-kit テーマ同期 (`popover`/`popover_foreground` を Omarchy パレットから設定、起動時+テーマリロード時) でパネル色に合わせた。検証中に自前ドロップダウンも試作したが、この GPUI ビルドの fresh subtree 描画癖 (項目文字が描画されない) のため不採用。
- 既知の制限: メニュー項目の文字サイズは Kit 固定 (`text_sm`) で拡大不可。メニューの初期スクロール位置が最下部に寄る癖がある (Kit popover の遅延測定起因とみられる)。項目はドラッグでスクロール可能。
- 検証: cross build 成功 (sha256 `3b783bd8…`)、全タブを grim で確認。カスタムスイッチの ON/OFF (復元済み)、メニュー開閉を確認。core 190 tests pass。レビュー指摘で Buttons 行のスクロールずれ (culled 行のオフセット未補正) を修正。ドロップダウンのメニュー初期スクロールが最下部に寄る癖は Kit popover の測定起因で未解消 (項目はドラッグでスクロール可能)。

## Buttons アラート方式への変更 (2026-12-13 JST)

- Buttons 行を「現在の割り当てテキスト + Edit ボタン」に変更し、ドロップダウン (DropdownButton / Select) を廃止。Select は検証の結果、ドロップダウン項目がこの GPUI ビルドの描画癖で一切描画されなかったため不採用 (トリガー表示自体は問題なかった)。
- Edit を押すと割り当て用アラートが開き、プリセット一覧 (上書き時は末尾に Reset to default) から選択して OK で反映、CANCEL で破棄する。gpui-kit `# AlertDialog` は `Root`/`WindowState` 前提で単体描画すると panic するため不採用とし、同じ見た目と操作の自前モーダルを実装 (reset 確認画面と同方式: deck ルート直下に常時マウントしてオフスクリーンで隠すことで項目文字の描画落ちを回避、テキストは複製描画)。
- アラート幾何 (パネル/リスト/Cancel/OK 矩形) は core の `buttons_alert_rects` に純粋関数として追加し単体テスト付き。
- 検証: cross build 成功 (sha256 `3b367f6e…`)、実機でアラート表示・選択ハイライト・OK 反映 (Enter→Escape→Back→Reset で復元)・CANCEL 破棄を確認 (全て元の設定に戻し済み)。core 191 tests pass。描画は deck ルート直下の単一サブツリーとして出す (設定画面の子要素として出すと項目文字が描画されなかった)。
