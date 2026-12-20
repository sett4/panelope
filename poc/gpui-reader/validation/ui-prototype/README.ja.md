# GPUI UI プロトタイプ

[English](README.md) | 日本語

[UI デザインガイド](../../../../docs/design/ui-design.ja.md) のワイヤーフレームを操作できるようにした試作。GPUI 0.3.0 と GPUI Kit 1.0.0、既存 PoC のファイルツリー、ページ描画、サムネイル処理を利用する。

## 起動

リポジトリのルートから実行する。

```bash
PANELOPE_UI_PROTOTYPE=1 mise exec -- cargo run --release --locked \
  --manifest-path poc/gpui-reader/Cargo.toml -- \
  'poc/gpui-reader/validation/ui-prototype/demo/Sample 01.cbz'
```

`demo/` には操作確認用のオリジナルの図形ページを収録した CBZ が2冊ある。引数を手元の漫画ファイルに変更してもよい。従来の技術検証用 UI は環境変数を指定せずに起動できる。

## 操作

- 左端のアイコンから本棚、ページ、履歴、ブックマークを切り替える。同じアイコンをもう一度クリックするとパネルが閉じる。
- パネルの右端をドラッグするとパネル幅が変わる。
- 上部のアイコンからファイル・フォルダー選択、ブックマーク、単ページ・見開き、読み方向、全画面を操作する。アイコンにツールチップを表示する。
- 下部の矢印、スライダー、キーボードでページ移動する。スライダーの向きは読み方向に追従する。
- 下部の拡大縮小ボタンとフィットを操作する。F11 で全画面へ切り替え、Esc で戻る。全画面では上下端にポインターを移すと操作バーが表示され、ページはバーを除いた領域にフィットする。

履歴、ブックマーク、パネル幅は試作の起動中に保持する。テーマはダークテーマのみ。初期の最小ウィンドウ寸法は 560 × 380 論理 px とした。永続化、ライトテーマ、最終的な寸法・配色は本実装の検討対象とする。

## 実画面の検証

隔離した X11 環境で実際に GPUI を起動し、XTest によるマウス・キーボード操作で画面をキャプチャした。実機の Ubuntu デスクトップ上でもプロトタイプが AMD Radeon RX 6600 XT で初回ページを描画したことをログで確認した。

| 操作 | 実画面 |
| --- | --- |
| 本棚と見開き | [spread.png](spread.png) |
| パネルの折りたたみ | [collapsed.png](collapsed.png) |
| パネルの幅変更と再表示 | [resized.png](resized.png)、[restored.png](restored.png) |
| ページサムネイル | [pages.png](pages.png) |
| 履歴 | [history.png](history.png) |
| 次のブックとブックマーク | [second-book.png](second-book.png)、[bookmarks.png](bookmarks.png) |
| スライダーによるページジャンプ | [seek.png](seek.png) |
| 全画面と操作バー | [fullscreen.png](fullscreen.png)、[fullscreen-controls.png](fullscreen-controls.png) |

ページのフィット計算には GPUI が割り当てた描画領域の矩形を使用する。X11 では通常表示と全画面で操作バーを表示した状態のページ下端を確認し、全画面ではバーの高さを除いた領域に合わせて見開きの幅も縮小することを確認した。

検証ログは [x11.log](x11.log)。再現には Xvfb、Python 3、python-xlib、Pillow、および llvmpipe の Vulkan ICD が必要。専用の未使用ディスプレイ番号を使用する。

```bash
Xvfb :108 -screen 0 1440x1000x24 -nolisten tcp -ac &
xvfb_pid=$!
trap 'kill "$xvfb_pid" 2>/dev/null || true' EXIT
sleep 1
python3 poc/gpui-reader/validation/ui-prototype/check_x11.py \
  --display :108 \
  --binary poc/gpui-reader/target/release/panelope-poc \
  --book 'poc/gpui-reader/validation/ui-prototype/demo/Sample 01.cbz' \
  --out /tmp/panelope-ui-prototype-x11
```
