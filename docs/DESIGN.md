# omarchy-lowerdeck 設計書（Phase 1: 調査・設計のみ）

作成: 2026-12-05 (JST) / 対象: Retroid Pocket Duo Lite 下画面 DP-1 (1280x960, scale 1.6 → 論理 800x600)
前提: Arch Linux ARM aarch64, Hyprland 0.57.2 (Omarchy 4.6 Lua), mesa 26.3.1 (Adreno 610), 現行 wvkbd v0.21 (layer-shell overlay 800x300, ns=wvkbd)

## 0. 結論（TL;DR）
- **フレームワーク**: 「gpui-kit」は実在する（`longbridge/gpui-component` が `longbridge/gpui-kit` に改名済、Apache-2.0、v0.12.0）。ただしOSKには **素のgpui（gpui-pre スナップショット or zed git rev固定）＋自前パッチ** を推奨。gpui-kitは後からテーマ/部品用に任意追加。
- **gpuiの可否**: layer-shellは**upstreamに既にある**（`WindowKind::LayerShell(LayerShellOptions)`、`display_id`で出力指定可＝DP-1に出せる）。**ただしLinux/Waylandのタッチ(wl_touch)が未実装**。Hyprlandはwl_touch非対応クライアントにポインタ変換しないので、**このままだと下画面タッチが効かない**。→ zed PR #64079（open, +296行/3ファイル）をパッチとして当てるのが前提。
- **日本語入力**: Omarchy標準が既に **fcitx5 + fcitx5-mozc**（omarchy-base.packages、omarchy-fcitx5.service、SUPER+I切替、Omarchyテーマ連動のfcitx5テーマ）。Duoでは未インストールなだけ（ALARM extraに fcitx5 5.1.25 / fcitx5-mozc 3.35 aarch64あり）。→ **OSKは仮想キーボード(zwp_virtual_keyboard_v1)でキーを送り、fcitx5+Mozcが変換**する方式(b)を推奨。Hyprlandは他クライアントの仮想キーボード入力をIMグラブ(fcitx5)へ流すことをソースで確認済。
- **変換候補**: OSK内（下画面・キーの上）に候補バー＝**主**。fcitx5の **kimpanel (org.kde.impanel) DBus** をOSKが実装して候補/プリエディットを受け、SelectCandidate/ページ送りを返す。上画面キャレット近くはアプリ側のインライン・プリエディット（text-input-v3）で足りる。設定で「kimpanelを名乗らない＝fcitx5標準ポップアップを上画面キャレット付近に出す」モードに切替可能にする。
- **ライセンス**: wvkbd由来コードを移植するなら **GPL-3.0-or-later**。abdxdev=MIT（互換）、Omarchy Pocket=**LICENSEファイルなし（=全権利留保）→コード流用不可、配置・機能の“仕様”を参考にするだけ**。gpui/gpui-kit=Apache-2.0（GPLv3と互換）。

## 1. 参照元の調査結果
### 1.1 wvkbd (GPL-3.0, v0.21, 4ae7824)
- C/単一プロセス。`zwlr_layer_shell_v1`(下端anchor、exclusive zone)＋`zwp_virtual_keyboard_v1`（xkb keymapをアップロードしてkeycode送出）。
- `Copy`キー: keymapにない文字は一時keymapを作って送る（Unicode直接入力）。
- 長押しプレビューは `xdg_popup`。スワイプは通過キーをハイライトし `-o` でstdoutへ出す（swipe-typing用の外部連携）。
- `zwp_input_method_v2` は `--auto` 時のみ、activate/deactivateで表示/非表示に使うだけ（テキストcommitはしない）→ fcitx5と共存できる理由でもある（IMを名乗らない）。
- レイヤー構造: layout配列（Code/Mod/Copy/Layout/BackLayer/NextLayer/Compose）、landscape用layer、SIGUSR1/2/RTMINで hide/show/toggle。
### 1.2 Omarchy Pocket (pocket-nexus/omarchy-pocket, omapocket.org) — LICENSEなし
- Omarchy系の携帯機シェル。Duo Lite/AYN ThorはAndroid APK、RG DS Plus/uConsoleはネイティブ。下画面=“deck”。
- **キー配置**（shell/src/term/keyboard.tsx）: 1行10キー。abc層: `qwertyuiop` / `asdfghjkl`+Backspace(1.45) / Shift(1.5)+`zxcvbnm`+Enter(1.5) / 下段: 123(1.1)・中/EN(0.85)・Ctrl(0.95)・Alt(0.95)・Space(2.05)・`.`(0.7)・← ↑ ↓ →(各0.85)。123層・#+=層あり。
- **挙動**: 指が乗ったフレームで点灯、2フレーム後に入力（離すのを待たない）。Backspace/矢印は0.4s後リピート、最大40回。Shiftワンショット、2連打でCaps。Ctrl/Altは次の1キーにラッチし`sent ^L`のように表示。キーの上の帯(function row 34pt)にロゴ/Esc/対象アプリ向けキー/閉じる、ピンイン変換中はここにプリエディット＋**5候補**（Rime）。日本語は無い。
- 文脈で「keys / pad(トラックパッド)」を切替。ゲームパッド=SUPERレイヤー（L1/R1）。
### 1.3 abdxdev/omarchy-onscreen-keyboard (MIT, v1.1.0)
- Omarchy Quattro bar（Quickshell）用プラグイン。wtypeで入力。
- 色: キー背景=foreground×normalFillAlpha(0.04)、押下/枠=foreground×pressedFillAlpha(0.22)、トグル/言語キー=accent×0.22、文字=foreground、補助文字=muted。角丸=Style.cornerRadius（Hyprlandのrounding）、枠幅=normalBorderWidth(1)、外枠=accent 2px（Hyprlandアクティブ枠風）、パネル背景=popups.background。フォント=Omarchyのmonospace（JetBrainsMono Nerd Font）、本体/小サイズ2種、Shift記号はキー上部に小さく表示。
- テーマ追従: Omarchy shellの `Commons/Color.qml` は `~/.local/state/omarchy/current/theme/colors.toml`＋`shell.toml` を読む（例 tokyo-night: background #1a1b26, foreground #a9b1d6, accent #7aa2f7, muted #414868, selection #292e42 …）。※Duo上は現在 current/theme が未生成（既定パレット #101315/#cacccc）。

## 2. アーキテクチャ
```
[lowerdeck (Rust, 1プロセス)]
 ├ UIスレッド: gpui  ── LayerShell window (namespace "lowerdeck", Overlay, anchor B|L|R,
 │                      exclusive_zone=高さ, keyboard_interactivity=None, display_id=DP-1)
 ├ 出力スレッド: 別Wayland接続 (wayland-client) ── zwp_virtual_keyboard_v1 (keymap upload, key/modifiers)
 │                                              └ (任意) zwp_input_method_v2 は使わない＝fcitx5に譲る
 ├ DBusスレッド: zbus ── org.kde.impanel / impanel2 を実装 (fcitx5 kimpanel から候補・preedit受信)
 │                     └ org.fcitx.Fcitx5 Controller1 (現在IM・切替: 中/EN→あ/A)
 └ テーマ: colors.toml/shell.toml を inotify 監視
外部: fcitx5 (omarchy-fcitx5.service) + fcitx5-mozc(mozc_server同梱)  ← Hyprland input-method-v2 グラブ
アプリ: text-input-v3 (GTK/Qt/foot/alacritty/ghostty等) でpreeditをキャレット位置にインライン表示
```
- キーの流れ: タッチ→gpui→キー決定→virtual keyboard→Hyprland→(IMグラブ中)fcitx5→Mozc変換→commit→アプリ。英数直接時はfcitx5がそのまま転送。
- 候補の流れ: fcitx5 kimpanel → DBus UpdateLookupTable/UpdatePreeditText → OSK候補バー描画 → タップで SelectCandidate(i)。
- fcitx5未起動/IC無し(XWayland等)でもvirtual keyboardなので英字入力は必ず通る（wvkbdと同等の保険）。

## 3. フレームワーク選定
| 候補 | 状況 | 判断 |
|---|---|---|
| gpui (zed main 0b8d056 / gpui-pre 0.3.15) | LayerShell・出力指定あり。描画はwgpu (Vulkan|GL)。**Wayland wl_touch未実装**、要素向けの生タッチAPIなし（Tap/LongPress/TouchDragのみ） | **採用**。PR #64079相当＋「生TouchEvent（指ID付き）をアプリへ渡すフック」をパッチ |
| gpui-kit (旧gpui-component, Apache-2.0) | gpui-pre=0.3.15に**完全固定**。75+部品、テーマ機構 | 任意。パッチ済gpuiと版を合わせる手間があるので MVPでは不使用 |
| crates.io gpui 0.2.2 | 古い(blade系)、LayerShell無し | 不採用 |
| フォールバック | iced + iced_layershell（fcitx5-oskが実績）or Slint、最終手段はwvkbdフォークにDBus候補バーを追加 | gpuiスパイク失敗時 |
- GPU: Adreno 610 の turnip (vulkan-freedreno、ALARM extraにあるが未インストール) は **Vulkan 1.0 扱い**（multiview無し。`TU_DEBUG=noconform`で1.3公開）。wgpuがVulkan1.0で動くか要検証、ダメならwgpu GLES(freedreno)へ自動フォールバック。
- サイズ/メモリ: 実測前の見積で release+strip 15–30MB、RSS 60–120MB（Duo RAM 5.4GB, 空き約4GB）。ビルドはDuo上(rust 1.100, 8コア)だと長時間なのでzx01でaarch64クロス or Duo上でswap併用。
- 注意: keyboard_interactivity=None でフォーカスを奪わない（必須）。

## 4. レイアウトと機能（MVP→拡張）
- 論理 800x(約300) 。Omarchy Pocketの10キー配置を採用、キーピッチ80pt(=128px≒8.5mm)、行高約52pt。
- 上段に**候補バー 40pt**（非変換時はOmarchy Pocketのfunction row相当: Esc / Tab / 「あ/A」 / 隠す / 送信したchord表示）。
- 層: abc / 123 / #+= ＋ **かな層(任意)**。下段: 123・あ/A・Ctrl・Alt・Space・.・←↑↓→。
- 挙動: 押下即点灯、入力はdown確定(2フレーム)、Backspace/矢印 0.4s後リピート(最大40)、Shiftワンショット/2連打Caps、Ctrl/Altラッチ＋chord表示、長押しプレビュー（同一サーフェス内で描画、xdg_popup不要）。
- 日本語: ローマ字入力（Mozc）→候補バー。Space=変換/次候補、Enter=確定、候補横スクロール＋ページ送り。
- 後回し: スワイプ入力、トラックパッドモード、ゲームパッドSUPERレイヤー、フリック入力。

## 5. テーマ
- `~/.local/state/omarchy/current/theme/colors.toml` と `shell.toml` を読み、abdxdev式の算出: key=fg@0.04, pressed=fg@0.22, border=fg@0.22, toggled=accent@0.22, text=fg, sub=muted, panel=popups.background, 外枠=accent。shell.tomlの `*-alpha` 上書きも反映。
- フォント: fontconfigの`monospace`(JetBrainsMono Nerd Font) ＋日本語フォールバック（noto-fonts-cjk 等）。**ラベルのサイズとウェイトは設定可能に**（れいなさん要望、既定はやや太め）。

## 6. Mozc連携の選択肢比較
| 方式 | 内容 | 利点 | 欠点 |
|---|---|---|---|
| a. OSK自身がIM (input-method-v2) + mozc_server直IPC | 抽象UNIXソケット、protobuf commands.proto、IPC_PROTOCOL_VERSION=3 | 完全自前制御、候補もOSK内 | fcitx5を止める必要(IMは1つ)。Omarchy標準と衝突、中韓入力やSUPER+Iが壊れる。IPCは非公開仕様で追従コスト大。mozc単体パッケージはALARMに無い(fcitx5-mozcに同梱) |
| **b. VKでキー送出 + fcitx5-mozc変換 + kimpanel候補** | 上記アーキテクチャ | Omarchy標準と一致、実装最小、物理キーとも共存 | 候補表示がfcitx5 UIの都合に依存。kimpanel登録中はfcitx5ポップアップが出ない |
| b'. fcitx5 VirtualKeyboard DBus (org.fcitx.Fcitx5.VirtualKeyboard1) | ProcessKeyEvent/SelectCandidate/UpdateCandidateArea | 公式OSK用API | 修飾キー転送の不具合(fcitx5 PR #1292 未マージ、fcitx5-oskはroot権限のhelperで回避)。IC無し時キーが捨てられる |
| c. 既存 | fortime/fcitx5-osk (Rust/iced/MIT, KWin中心) が最も近い | 参考実装 | Hyprland未検証、デザイン要件と別 |
→ **b を推奨**、b'は将来オプション。

## 7. 候補の表示位置
| 案 | 利点 | 欠点 |
|---|---|---|
| **下画面・キーの直上（OSK内）** | 指の届く所で選べる、上画面を隠さない、Omarchy Pocketの帯と同じ位置 | 視線が上下に動く |
| 上画面キャレット付近（fcitx5標準ポップアップ） | 文脈の近くで見える、実装ゼロ | タッチで選べない（上画面タッチは別デバイス）、アプリを隠す |
| 両方 | 見やすさ＋操作性 | kimpanel登録とポップアップは排他。上画面用に別layer-shell窓を自作する必要 |
→ **推奨: 下画面候補バー（主）＋アプリのインラインpreedit（上画面）**。設定で「上画面ポップアップモード」に切替可能。

## 8. ライセンス
- 推奨 **GPL-3.0-or-later**（wvkbdのレイアウト/キー処理を移植する前提）。abdxdev(MIT)は表示著作権表記を残せば取り込み可。Omarchy Pocketはライセンス無し→**コード・画像・文章のコピー禁止**、配置寸法などの事実・アイデアの参照のみ（作者にライセンス確認するのも手）。gpui/gpui-kit Apache-2.0 はGPLv3と互換。zed PR由来パッチはzedのライセンス(Apache-2.0)に従う。

## 9. リスク
1. gpuiにWaylandタッチ無し→パッチ必須・upstream追従コスト（gpuiのAPIは頻繁に変わる）。
2. wgpu on Adreno 610 (Vulkan1.0/GLES) の起動可否・描画遅延。
3. ビルド時間・バイナリサイズ。
4. fcitx5のDuo未インストール、導入要（パッケージ追加＝要許可）。
5. kimpanel利用でfcitx5の挙動（ステータス表示/メニュー）がOmarchyバーと競合する可能性。
6. Hyprland 0.57→更新時のlayer/IM挙動変化。

## 10. 実装計画
- **P0 スパイク(1–2日)**: gpui example(layer_shell)をaarch64でビルド→DP-1表示、PR#64079適用でタッチ確認、Vulkan/GL・RSS・サイズ計測。ダメなら iced_layershell へ切替判断。
- **P1 MVP**: 英字10キー配列＋virtual keyboard出力＋Omarchyテーマ＋リピート/ラッチ。wvkbdと差し替え可能(duo-osk.sh)。
- **P2 日本語**: fcitx5+fcitx5-mozc導入、あ/A切替(Controller1)、kimpanel候補バー。
- **P3 磨き込み**: 長押しプレビュー、chord表示、123/#+=、フォント設定、上画面ポップアップモード。
- **P4 拡張**: トラックパッド/ゲームパッドSUPER、スワイプ、フリック、他2画面機対応、パッケージ化(PKGBUILD)。

## 11. れいなさんへの確認事項
1. gpuiにタッチパッチを当てた自前フォークを持つ方針でOK？（だめならiced等）
2. 日本語はfcitx5＋Mozc（Omarchy標準）でOK？ Duoへfcitx5/fcitx5-mozc/vulkan-freedreno導入の許可。
3. 候補は「下画面バー主＋上画面インライン」でOK？
4. ライセンスGPL-3.0-or-laterでOK？
5. 入力方式はローマ字のみでOK？ フリック/かな配列は要る？
6. ビルド環境: zx01でクロスビルドしていい？（zx01の変更は都度確認）

## 12. フルスクリーン配置（Omarchy Pocket 準拠） / Full-screen arrangement

**参照のみ・コード/アセット不使用。** Omarchy Pocket はライセンス未設定なので、公開ドキュメント（omapocket.org の docs・Duo Lite ページ、`docs/omarchy-pocket.md`、`docs/interaction.md`）と、そのサイトのスクリーンショット（Duo Lite 下画面 1280×960 のキーボード表示、RG DS Plus 下画面 1024×768 のパッド表示、どちらも 4:3）から、配置と挙動だけを読み取って作り直した。比率は 4:3 画面の幅 W・高さ H に対する割合。

### 調べて分かったこと
- 下画面は常に全面を使う。**上端のファンクション行**（高さ ≈ 0.083H）＋**本体**の2段。キーボード表示とパッド表示の2つのレイアウトを、**右下寄りの丸いキーボードボタン**（ゲームパッドなら SELECT）で切り替える。行そのものにレイアウト切替キーはない。
- **キーボード表示**：
  - ファンクション行：左から Omarchy ロゴ（メニュー）、Esc、それからフォーカス先が一押しで欲しいキー（ターミナルなら Tab ^C ^D ^L ^R）。
  - キー4段（y ≈ 0.115H〜0.66H、1段 ≈ 0.137H）：qwertyuiop / asdfghjkl+⌫ / ⇧ zxcvbnm ⏎ / 123 EN Ctrl Alt Space . ← ↑ ↓ →。
  - キーの下にトラックパッド（x ≈ 0.145〜0.853W、y ≈ 0.68〜0.98H）。下端に薄いヒント行。
  - 左右の余白に丸ボタン4つ（直径 ≈ 0.135H）。左はマイク／Hold（✥）、右はキーボード／Close（✕）。
- **パッド表示**：
  - キーが畳まれる。ファンクション行は ロゴ、Esc、ワークスペース 1〜5（現在のものをハイライト）、tile/scroll のレイアウトバッジ、右端にバーのパネル（display、link、bluetooth、wifi、volume、battery）。
  - トラックパッドは x ≈ 0.12〜0.88W、y ≈ 0.10〜0.85H まで広がる。
  - 丸ボタンは同じ並び（直径 ≈ 0.115H）で、トラックパッドが伸びても位置は変わらない。
  - 下中央にピン留めアプリのタイル（terminal、bot、+）。
- **挙動**：
  - キーは指が触れたフレームで光り、触れた位置のキーを打つ。離すのは待たない。⌫と矢印は 0.4 秒後にリピート、1回の押下で最大40回。Shift はワンショット、2回で固定。
  - パッドは相対移動＋加速（速さに応じて 1.1〜3.2 倍）。タップでクリック、2本指でスクロール（内容が指に付いてくる）。Hold を押してドラッグ。Close はフォーカス中のウィンドウを閉じる。
  - 変換候補はキーの上端に沿って出る。

### lowerdeck での実装
- `height = 0`（デフォルト）でフルスクリーン：4辺アンカー、exclusive zone −1、出力サイズいっぱい（DP-1 では 800×600）。`height > 0` を指定すると従来の下端パネル（コンパクト）になり、上バーの Pad/Keys ボタンで切り替える。
- ジオメトリは `lowerdeck-core::deck`（純関数＋テスト）で、上記の比率をそのまま使う。
- 文字サイズはフルスクリーンで `full-font-scale`（1.4）倍：キー 22px、2文字以上のラベル 17px。太さは設定値（600）。
- 配色は abdxdev 系の既存テーマ（key_fill / key_toggled / accent）。
- ファンクション行の配線：
  - ロゴは `menu-command`（`omarchy-menu`）。
  - Esc、Tab、^C ^D ^L ^R は仮想キーボード。
  - 1〜5 は `hyprctl dispatch 'hl.dsp.focus({ workspace = "N" })'`。メインモニタ（`main-output` = DSI-1）がワークスペース 1〜10 を持つので、番号Nはそのまま ID N。ハイライトは socket2 のイベントを受けて `hyprctl monitors` で更新する。
  - tile は `omarchy-hyprland-workspace-layout-toggle`。
- 丸ボタン：Hold は左ボタンを押しっぱなしにするトグル。Close は `hl.dsp.window.close()`。キーボードは表示切替。
- タイル：terminal は `terminal`（`xdg-terminal-exec`）。
- **変換中**（Mozc の preedit や候補があるとき）は、ファンクション行を候補バーに一時的に置き換える。
- トラックパッドは両方の表示で有効。Omarchy パネルの dismiss 層が DP-1 の Overlay で後から載るとタッチを奪うので、lowerdeck は `openlayer` を見て layer-shell を作り直し、自分を最前面に戻す。
- **スタブ**（配置だけ）：マイク、bot、+、display/link/bluetooth/wifi/volume/battery のパネル。押すとログを出すだけ。
- 3本指スワイプはホイール単位のスクロール（Pocket は 2本指スクロールとピンチ。lowerdeck は 2本指＝なめらかなスクロール、3本指＝段階的なスクロール）。
- **Pocket との違い**：
  - L/M/R の画面ボタンはフルスクリーンでは置かない（Pocket にもない）。右クリックは2本指タップ、中クリックは3本指タップ、ドラッグは Hold かタップ＆ドラッグ（2回目の接触ではすぐ押さない。slop 内で `tap-drag-hold-ms`（既定 180）静止してから左ボタンを押し、その前に slop を超えて動いたらただのポインタ移動、すぐ離したらダブルクリック）。コンパクト表示には L/M/R ボタンがある。
  - ファンクション行の中身はフォーカス先に関係なく固定（ターミナル用のセット）。
  - ピンチ、長押しプレビュー、フォーカスに応じたレイアウトの自動切替は未実装。

## 出典
- wvkbd https://github.com/jjsullivan5196/wvkbd
- Omarchy Pocket https://github.com/pocket-nexus/omarchy-pocket , https://omapocket.org/docs/ , docs/retroid-pocket-duo-lite.md
- abdxdev https://github.com/abdxdev/omarchy-onscreen-keyboard
- gpui-kit https://github.com/longbridge/gpui-kit ; gpui layer_shell: zed crates/gpui/src/platform/layer_shell.rs
- zed Waylandタッチ PR https://github.com/zed-industries/zed/pull/64079 ; issue #13698
- Hyprland 仮想KB→IMグラブ: src/managers/input/InputManager.cpp (onKeyboardKey / shouldIgnoreVirtualKeyboard)
- fcitx5 virtualkeyboard/kimpanel: https://github.com/fcitx/fcitx5/tree/master/src/ui ; PR #1292
- fcitx5-osk https://github.com/fortime/fcitx5-osk
- Mozc IPC: https://github.com/google/mozc/blob/master/src/ipc/
- turnip A610: https://docs.mesa3d.org/drivers/freedreno.html , mesa commit 4267087
- 既存Omarchy OSK: https://github.com/ekollof/omarchy-osk
