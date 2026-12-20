# Panelope GPUI PoC

[English](README.md) | 日本語

Rust + GPUI で Ubuntu 向け漫画リーダーの基本操作を実現できるか確認するための独立した試作。

![CBZ の見開き表示](screenshots/spread-rtl.png)

## 起動方法

```bash
mise install
cd poc/gpui-reader
mise exec -- cargo run --locked -- /path/to/book.cbz
```

引数には本棚のルートフォルダー、画像ファイル、画像フォルダー、ZIP・CBZ、PDFを指定できる。フォルダーに直属の画像があればブックとしても開く。引数を省略した場合はホームディレクトリを本棚に表示する。

この PoC は GPUI 0.3.0、GPUI Kit 1.0.0 と Rust 1.100.0 を使用する。Rust のバージョンはリポジトリルートの [mise.toml](../../mise.toml) で管理する。mise をシェルで有効化済みなら `cargo run` を直接使用できる。

Ubuntu で X11 バックエンドを含めてビルドするには、xcb、xkbcommon、xkbcommon-x11、FreeType の開発ライブラリが必要になる。この環境では libxkbcommon-x11 のランタイムライブラリが既に存在したため、一時ディレクトリにリンク用のシンボリックリンクを用意してビルドした。標準の開発用パッケージ `libxkbcommon-x11-dev` があれば、その回避策は不要になる。

PDF閲覧にはPDFiumのネイティブライブラリが必要。初回はリポジトリルートから `./poc/gpui-reader/setup-pdfium.sh` を実行する。既存の検証環境には導入済み。

## 新しい UI のプロトタイプ

[UI デザインガイドに基づく操作可能な試作](validation/ui-prototype/README.ja.md) を `PANELOPE_UI_PROTOTYPE=1` で起動できる。

## 操作

| 操作 | 内容 |
| --- | --- |
| Shelf | 本棚を表示・非表示 |
| Pages | ページサムネイルの表示切替・クリックでページ移動 |
| 外部ファイルのドロップ | CBZ・PDF・画像フォルダーを開く |
| Root… / Up | 本棚のルート選択 / 親フォルダーへ移動 |
| 本棚のフォルダー / CBZ・PDF | 展開・折りたたみ / ブックを開く |
| 本棚の Open | 選択した画像フォルダーまたはファイルを開く |
| Open file / Open folder | 入力元を選択 |
| Previous / Next | 前後のフレームへ移動 |
| Single / Spread | 単ページ、見開きの切り替え |
| RTL / LTR | 読み方向を変更 |
| − / ＋ / 100% | 拡大縮小、画面フィット |
| 左右キー、Space、PageUp / PageDown | ページ移動 |
| Home / End | 先頭、末尾 |
| Ctrl＋ホイール | ズーム |
| ドラッグ | 拡大時の画像移動 |
| F11 / Esc | 全画面切り替え、解除 |

## 実装範囲

- JPEG、PNG、WebP、フォルダー、ZIP・CBZ のページ取り込みと自然順ソート。
- GPUI Kit の Tree による本棚、非同期のディレクトリ探索、閲覧中ブックの表示。
- 2列の仮想グリッドによるページサムネイル。可視範囲だけを生成し、64枚のキャッシュで管理する。
- GPUI ExternalPaths による外部ファイルのドラッグ＆ドロップ。
- PDFiumによるPDFのページ順表示。画像・文字・ベクターとページ回転に対応し、拡大に応じて再描画する。
- 単ページと見開き。見開きでは表紙を単独で表示し、以降を二枚ずつ組み合わせる。
- ワーカーで画像をデコードし、GPUI の RenderImage へ変換する。
- ブックと描画要求を識別し、古いブックや不要な先読みの結果を破棄する。同時に一ページだけデコードする。
- 周辺フレームを先読みし、デコード済みページのキャッシュを256 MiBに制限する。
- テクスチャの最大辺を4096ピクセルに抑え、キャッシュから外れたテクスチャを解放する。
- 一枚の入力を64 MiBに制限する。画像デコーダにも寸法と割り当て上限を指定する。

この段階ではパスワード付きPDF、RAR・7z、横長画像の見開き判定、履歴の永続化をビューアに実装していない。RAR・7z は独立した Rust + libarchive の技術検証済み。

## 検証結果

| 項目 | 確認結果 |
| --- | --- |
| Rust 1.100.0 / GPUI 0.3.0 | ビルド成功 |
| Wayland / X11 | ウィンドウ起動、CBZ のページ読み込みを確認 |
| フォルダー / CBZ | 同じテスト画像群を同じ自然順で表示 |
| 見開き | 二枚が表示され、RTLとLTRの切り替えで物理配置が反転 |
| ズーム | 100%から125%への表示拡大を画面で確認 |
| 大きな画像 | 4000×6000 JPEG をデコードし、縮小して表示 |
| 長いブック | 200ページの CBZ を開き、先頭から末尾へ移動し、先頭へ戻れることを確認 |

見開き、ズーム、高解像度、長いブックの操作確認は隔離した Xvfb とソフトウェア Vulkan 環境で実施した。追加検証では実機の Radeon RX 6600 XT で先読みあり・なしの比較とメモリ取得を実施した。ドラッグ操作も別途確認した。メモリの長時間測定とファイル選択ダイアログの詳細確認は今後の検証対象。全画面とスケールは追加の技術検証を参照。

結果と再現方法は [先読み・画像キャッシュの検証](validation/README.ja.md) 、[PDFの技術検証](validation/pdf/README.ja.md)、[フォルダーツリー・本棚の技術検証](validation/bookshelf/README.ja.md) を参照。

追加の技術検証は [サムネイル](validation/thumbnails/README.ja.md)、[ドラッグ＆ドロップ](validation/drag-drop/README.ja.md)、[全画面・HiDPI](validation/display/README.ja.md)、[RAR・7z](validation/archives/README.ja.md) に記録した。

設計資料は [docs/design/README.md](../../docs/design/README.ja.md)。
