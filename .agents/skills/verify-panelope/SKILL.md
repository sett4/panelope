---
name: verify-panelope
description: Panelope の Linux デスクトップ版でPDFを開く、エラーから復帰する、ページ送り・表示品質・メモリを検証するときに使用する。
---

# Panelope PDF verification

## Launch

PDF 検証には generate.py の生成物を使う。共有フォルダの実蔵書は検証対象外。

リポジトリ直下で実行。Wayland セッション、Xwayland、xwininfo、libXtst、Python 3 と Pillow (xcb)、PyGObject、PangoCairo、pycairo、Noto Serif CJK JP、DejaVu Sans、qpdf、Poppler が必要。PDFium は scripts/setup-pdfium.sh で準備する。専用の画面と一時 HOME を毎回作る。ホスト側の他のアプリに入力しない。

```sh
cargo build --release --locked
work=$(mktemp -d /tmp/panelope-proof.XXXXXXXX)
echo "$work"
docs/validation/pdf/generate.py "$work/cache" "$work/books"
docs/validation/pdf/drive.py "$work/books" "$work/proof"
```

キャッシュに 1.jpg〜3.jpg がなければ公式の日本語版「飛行薬」を取得する。SHA-256 不一致なら停止し、配布元と利用条件を確認する。オフラインでは第1話の印刷用「イラストとテキスト」原稿3枚を同名で配置する。出典と加工内容は docs/validation/pdf/README.txt を参照。既存の生成先・証跡先は上書きできない。再実行には新しい出力先を使う。

## Doctor

drive.py はエラー画面の撮影後とページ送り後にプロセスの実行ファイルと専用画面のウィンドウを照合する。実行中は run.log 記載の PID と DISPLAY で次を確認する。

```sh
readlink "/proc/$pid/exe"
DISPLAY="$display" xwininfo -root -tree
```

target/release/panelope と Panelope ウィンドウが必要。起動失敗時は run.log と JSONL の book_open_failed を確認。PDFium 欠落による正常本の失敗も検証失敗とする。

## Drive

[検証一覧](features/README.md)を参照。自動走行は破損後の復帰のみ。ほかは専用の手動画面で行う。別の端末から終了する場合は保存した PID だけを使う。

```sh
home=$(mktemp -d)
env HOME="$home" XDG_CONFIG_HOME="$home/config" XDG_DATA_HOME="$home/data" XDG_STATE_HOME="$home/state" XDG_CACHE_HOME="$home/cache" PANELOPE_TRACE=1 PANELOPE_LOG_DIR="$work/manual" PANELOPE_LOG_COMPRESS=false target/release/panelope "$work/books/mixed.pdf" &
pid=$!
```

## Evidence

proof/run.log の操作時刻、doctor.txt、JSONL の失敗と frame.first 1→2、error.png・opened.png・next.png を照合する。画像でエラー文、正常な単ページ、横長の2ページ目とカウンターを順に確認して合格とする。手動検証では操作前後の画面とキー、対象ファイル、結果を work 配下に保存し、再起動時は履歴と読書位置も確認する。未実施の経路は明記する。

## Cleanup

自動走行は失敗時も自身の子プロセスと一時 HOME を片付ける。手動はウィンドウを閉じ、同じシェルで `wait "$pid"` 後に専用 HOME のみ削除する。証跡と生成物は残し、必要なら一時領域からリポジトリ外に退避する。

## Helpers

generate.py は生成と構造検査、drive.py は実アプリ操作を担当する。呼び出しは Launch 参照。
