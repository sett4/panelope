# PDFium による PDF 閲覧の技術検証

[English](README.md) | 日本語

GPUI PoCにPDFを追加し、フォルダーとCBZと同じ閲覧操作を利用できるか確認した。

![画像ページとベクター・文字ページの見開き](spread.png)

## 技術構成

- PDFium chromium/8179（160.0.8179.0）、Linux x86_64向けビルド。
- Rustバインディング pdfium-render 0.9.8。
- PDFium専用スレッドがドキュメントを開き、ページ数の取得、描画、解放を直列実行する。
- PDFのページは文書内の順序で列挙する。ページ操作、GPUIの描画、先読みは画像ブックと共通。
- 解像度は画面サイズとズームから512ピクセル単位で計算し、最大辺4096ピクセルに制限する。キャッシュキーにページ番号と解像度を含める。
- 高解像度への変更中には既存画像を残し、描画が終わったら差し替える。全ページの事前画像化は行わない。

Linux向けライブラリは [PDFium 8179 リリース](https://github.com/bblanchon/pdfium-binaries/releases/tag/chromium%2F8179) から取得し、公開SHA-256を照合した。配布元のライセンスファイルも一緒に展開する。Rust側の動的バインディングは [pdfium-render](https://docs.rs/pdfium-render/0.9.8/pdfium_render/) を使用する。

### 初期化の検証

pdfium-render 0.9.8のthread_safe機能を無効にした最初の試作では、PDFiumの初期化が実行されず、最初のページ描画中に異常終了した。GDBのスタックでPDFiumのページ読み込み内の異常を特定し、同版のPdfium::newのコードから初期化が同機能に依存していることを確認した。

同機能を有効にした上で、PDFiumオブジェクトは専用スレッドに閉じ込める構成を維持した。修正後は以下の描画・操作試験を完走した。

## 機能確認

| 項目 | 結果 |
| --- | --- |
| 文字・ベクターを含むPDF | 表示成功 |
| JPEGだけのスキャンPDF | 表示成功 |
| 内部ページ順 | 40ページのPDFで順方向・逆方向、連続操作を確認 |
| 見開き | 2・3ページをRTLで正しい左右配置に表示 |
| ページ回転 | 90度回転指定付きページを横長に表示 |
| 拡大時の再描画 | 同じページを1024×1536から2048×3072へ再描画 |
| ブック切替 | PDFからCBZ、CBZからPDF、PDFから別PDFへ切替成功 |
| 破損PDF | エラー通知、異常終了せず |
| パスワード付きPDF | 未対応通知、異常終了せず |
| PDFiumが存在しない場合 | ライブラリ読み込みエラー通知、異常終了せず |

見開き、回転、画像だけのPDF、拡大時の画面は隔離したXvfb環境で実際に操作してキャプチャした。実機GPUでも拡大・見開き・連続ページ送り・切り替えの診断モードを検証した。[拡大時のキャプチャ](zoom.png)

## 実機GPUでの測定

| 項目 | 条件 |
| --- | --- |
| GPU | AMD Radeon RX 6600 XT (RADV)、GPUIでソフトウェア描画ではないことを確認 |
| ウィンドウ | Ubuntu、Wayland |
| ビルド | Rust 1.100.0、GPUI 0.3.0、release |
| 混在PDF | 40ページ、約174 KiB、ベクター・文字・画像、PDFのページサイズ400×600 pt |
| スキャンPDF | 40ページ、約88.7 MiB、元画像2400×3600 JPEG、ページサイズ400×600 pt |
| 描画解像度 | 通常閲覧1024×1536（横長ページは1536×1024）、拡大2048×3072 |
| 試行 | 各PDFで先読みなし・ありを交互に5回ずつ。同一プロセス、ブック再読み込みごとにアプリのキャッシュをクリア |
| 操作 | 順方向20回、逆方向8回、5ms間隔の連続移動12回。通常はフレーム完了通知から180ms後に次へ移動 |
| キャッシュ | 256 MiB、デコード・ラスタライズは同時に一ページ |
| 測定 | 画像準備完了、GPUIのフレーム完了コールバック、/procとDRMのメモリカウンター |

### 順方向ページ送り

| 指標 | 混在PDF・先読みなし | 混在PDF・先読みあり | スキャンPDF・先読みなし | スキャンPDF・先読みあり |
| --- | ---: | ---: | ---: | ---: |
| 成功フレーム | 100/100 | 100/100 | 100/100 | 100/100 |
| キャッシュヒット | 0/100 | 100/100 | 0/100 | 100/100 |
| 画像準備までの中央値 | 5.6 ms | 0.026 ms | 32.6 ms | 0.026 ms |
| フレーム完了時間の試行中央値の中央値 | 19.2 ms | 15.7 ms | 49.1 ms | 16.2 ms |
| 同指標の各試行中央値の範囲 | 18.6–25.9 ms | 12.7–17.2 ms | 36.5–49.3 ms | 9.4–17.9 ms |
| ピクセルキャッシュ最大サイズ | 138 MiB | 162 MiB | 132 MiB | 150 MiB |

スキャンPDFではPDFiumによるページのラスタライズが、混在PDFの試験より長い処理だった。先読みがヒットするとそのラスタライズ待ちをページ送りから外せた。フレーム完了コールバックまでの測定であり、モニター上の物理的な表示時刻やGPUの描画処理だけを測った値ではない。読み取り、ラスタライズ、GPU転送などの個別時間の内訳は未測定。

すべての試行で連続操作後に正しいページ25を表示し、キャッシュ上限を守った。デコードエラー・タイムアウトは発生していない。

### メモリ

| 指標 | 混在PDF | スキャンPDF |
| --- | ---: | ---: |
| プロセスRSSのピーク（VmHWM） | 305.2 MiB | 365.6 MiB |
| DRM resident VRAMの最大観測値 | 197.3 MiB | 177.2 MiB |

メモリ測定は拡大と別ブックへの切り替えを含む全試行のプロセス全体を対象とする。ピクセルキャッシュの上限とプロセスメモリは別の指標。PDFの描画解像度は元画像を直接展開した過去のCBZ試験と異なるため、形式間の速度・メモリの直接比較は行わない。

## 起動・再現

リポジトリルートから、検証用の [mixed.pdf](mixed.pdf) を開く。PDFiumを取得済みの環境では既存の実行ファイルで開ける。

```bash
./poc/gpui-reader/target/release/panelope-poc poc/gpui-reader/validation/pdf/mixed.pdf
```

新しい環境でライブラリを取得し、ビルドし直す場合は次の手順を使う。

```bash
./poc/gpui-reader/setup-pdfium.sh
mise exec -- cargo build --locked --release --manifest-path poc/gpui-reader/Cargo.toml
```

検証用PDFの生成にはPythonのPillowが必要。画像だけの40ページPDFを生成する場合は、RGB JPEGを含んだ検証用CBZを指定する。

```bash
python3 poc/gpui-reader/make_pdf_fixture.py /tmp/panelope-pdf
python3 poc/gpui-reader/verify.py --output-dir /tmp/panelope-pdf-mixed --fixture /tmp/panelope-pdf/mixed.pdf --trials 10
python3 poc/gpui-reader/make_pdf_fixture.py /tmp/panelope-pdf --scan-cbz /path/to/validation.cbz
python3 poc/gpui-reader/verify.py --output-dir /tmp/panelope-pdf-scan --fixture /tmp/panelope-pdf/scan-book.pdf --trials 10
```

- 混在PDFの[測定データ](mixed-result.json)と[実行ログ](mixed-navigation.log)
- スキャンPDFの[測定データ](scan-result.json)と[実行ログ](scan-navigation.log)
- [検証用PDF生成スクリプト](../../make_pdf_fixture.py)

この検証では合成資料を利用した。実際の蔵書に含まれる複雑なPDF、パスワード入力、長時間閲覧、ネイティブライブラリを含む配布パッケージの検証は今後の範囲。
