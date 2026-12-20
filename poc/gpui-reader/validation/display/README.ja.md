# 全画面・HiDPIの技術検証

[English](README.md) | 日本語

GPUI 0.3.0のウィンドウ操作と描画倍率の変更が、PDF表示を維持したままUbuntuで動作するか確認した。GPUIの `Window::toggle_fullscreen()`、`Window::viewport_size()`、`Window::scale_factor()` と既存のPDF解像度更新処理で検証できた。リーダー本体への追加変更は不要だった。

## X11

2560×1800 pxの隔離Xvfbとllvmpipe、全画面要求に応答する最小EWMHウィンドウマネージャーを使用した。既存のmixed.pdfを開き、XTestでF11とEscを送信して、実ウィンドウの物理寸法・PDF表示・リサイズを観測した。サムネイルとドラッグ＆ドロップを追加した統合版でも再検証した。

| 設定倍率 | 初期ウィンドウ | F11 全画面 | Esc 復帰 | 縮小 |
| --- | --- | --- | --- | --- |
| 100% | 1120×820 | 2560×1800 | 1120×820 | 900×640 |
| 200% | 2240×1640 | 2560×1800 | 2240×1640 | 1800×1280 |

各操作後も先頭ページを維持し、サイドバーを含む表示領域に収まった。PDFのレンダー辺長は100%時に1024→2560→1024 px、200%時は初期2048 pxから縮小後1536 pxへ変わった。辺長は512 px刻みの解像度バケットであり、全画面と初期ウィンドウが同じバケットに収まる場合もある。

![200%の全画面](scale2-fullscreen.png)

[100%初期](scale1-initial.png) · [100%全画面](scale1-fullscreen.png) · [100%復帰](scale1-restored.png) · [100%縮小](scale1-resize.png)

[200%初期](scale2-initial.png) · [200%復帰](scale2-restored.png) · [200%縮小](scale2-resize.png)

保存画像は実ウィンドウのキャプチャを最大1280×900に縮小したもの。物理寸法は [x11-result.log](x11-result.log)、PDF描画要求とフレームは [scale1.log](scale1.log) と [scale2.log](scale2.log) に記録した。

## Wayland

実機上のGNOME Shell（Mutter）を専用Waylandソケット・専用D-Busセッション・一時設定ディレクトリを指定してheadless起動した。仮想モニターは2560×1800 px、描画デバイスはAMD Radeon RX 6600 XT。既存のPoCバイナリで、独立したリモート入力セッションからF11とEscを送信した。倍率変更はMutterのDisplayConfig APIで実行した。

| 設定倍率 | preferred_scale | 全画面の論理寸法 | Esc復帰の論理寸法 | 通常表示時のPDF辺長 |
| --- | --- | --- | --- | --- |
| 100% | 120 | 2560×1800 | 1080×780 | 1024 px |
| 125% | 150 | 2048×1440 | 1080×780 | 1536 px |
| 200% | 240 | 1280×900 | 1080×780 | 2048 px |

3倍率とも、クライアントからの `xdg_toplevel.set_fullscreen` と `unset_fullscreen` に対してコンポジターが各寸法を設定したことをWaylandプロトコルで確認した。倍率変更後はPDFの解像度要求とフレーム完了ログも確認できた。倍率は120分率で通知される。

証拠は [wayland-result.log](wayland-result.log) と [wayland-events.log](wayland-events.log) を参照。GNOMEのスクリーンショットDBus APIはアクセスを拒否したため、Waylandの目視キャプチャは未取得。Wayland側はプロトコル・描画ログによる検証、X11側は描画された画面を含む検証を行った。

## 再現手順

既存のリリースバイナリとPDFテストデータを使用する。X11スクリプトはPython3、python-xlib、Pillow、XTest対応のXvfbを必要とする。テスト専用の未使用ディスプレイ番号を使う。

```bash
Xvfb :107 -screen 0 2560x1800x24 -nolisten tcp -ac &
xvfb_pid=$!
trap 'kill "$xvfb_pid" 2>/dev/null || true' EXIT
sleep 1
python3 poc/gpui-reader/validation/display/check_x11.py \
  --display :107 \
  --binary poc/gpui-reader/target/release/panelope-poc \
  --pdf poc/gpui-reader/validation/pdf/mixed.pdf \
  --out /tmp/panelope-display-x11
```

Waylandの検証はGNOME Shellのheadlessモード、GNOME MutterのRemoteDesktop・DisplayConfig D-Bus API、Python3のPyGObject、およびdbus-run-sessionを必要とする。専用環境を起動するスクリプトを使う。既存のデスクトップへの入力は発生しない。

```bash
poc/gpui-reader/validation/display/check_wayland.sh \
  poc/gpui-reader/target/release/panelope-poc \
  poc/gpui-reader/validation/pdf/mixed.pdf \
  /tmp/panelope-display-wayland
```

## 判断

GPUIの既存APIで、通常表示・全画面表示の往復と倍率に応じたPDF再描画を実現できる。X11とGNOME Waylandの両方で確認できたため、技術基盤採用を妨げる結果はなかった。

実モニター間を移動する際の倍率変更、複数モニター、全画面時に操作パネルを隠す挙動、画像の比率が異なる場合のレイアウト、他のWaylandコンポジターは本実装の検証対象。今回のWaylandテストは仮想モニターの倍率変更と実コンポジターの動作に限る。
