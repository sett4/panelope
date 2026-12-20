# 外部ファイルのドラッグ＆ドロップ検証

[English](README.md) | 日本語

## 目的

Ubuntu向け漫画リーダーが別アプリケーションのファイルパスを受け取り、既存のブックを開く処理でページを表示できるか確認する。

## 結果

隔離したXvfb :103（1800×1000、ソフトウェア Vulkan）で独立したGTK4送信アプリケーションからGPUI 0.3.0のビューアまで、実際のマウスドラッグを行った。送信データは標準の `text/uri-list`（file URI）とした。

| ドロップした項目 | 結果 |
| --- | --- |
| 空白を含むCBZのファイルパス | 先頭ページ表示、ツリー選択反映 |
| 空白を含むPDFのファイルパス | PDFiumによる先頭ページ描画、ツリー選択反映 |
| 画像フォルダー | 画像ブックとして先頭ページ表示、ツリー選択反映 |

[CBZ](drop-1.png) / [PDF](drop-2.png) / [画像フォルダー](drop-3.png) の実画面。ログは [GPUI](x11.log) と [GTK送信側](source.log) に保存した。

![PDFを外部ドロップした結果](drop-2.png)

## 実装方法

GPUIの外部ファイルドロップの値は `ExternalPaths` で、`paths()` から `PathBuf` のスライスを取得できる。Readerを構成するルートdivに `on_drop` を登録し、通常のファイルオープン処理を再利用する。複数ファイルをドロップした場合は先頭の1件を開く方針とした。

```rust
.on_drop(cx.listener(|reader, paths: &gpui::ExternalPaths, window, cx| {
    if let Some(path) = paths.paths().first() {
        reader.open(path.clone(), window, cx);
    }
}))
```

GPUIのLinux実装では、X11のXDND、Waylandの `wl_data_device` がそれぞれURIを受け取って共通の `FileDropEvent` に変換している。検証したバージョンの一次ソースは、Cargoの `gpui-0.3.0/src/window.rs` と `gpui_platform_linux-0.3.0/src/linux/{x11,wayland}/client.rs`。

## 再現方法

UbuntuでGPUI PoCをリリースビルドし、PDFiumを読み込めるようにしておく。画像4ページ入りのCBZ、PDF、画像フォルダーと、それらを含むルートフォルダーを用意する。

実行には GTK4 の Python GI バインディング、Xvfb、XTest、xwininfo、ffmpeg が必要。既存のアプリと分離したXvfbで実行する。

```bash
# 端末1
Xvfb :103 -screen 0 1800x1000x24 -nolisten tcp -ac

# 端末2（リポジトリルート）
export DISPLAY=:103
export PDFIUM_LIB_PATH="$PWD/poc/gpui-reader/vendor/pdfium/lib/libpdfium.so"
/usr/bin/python3 poc/gpui-reader/validation/drag-drop/check_x11.py \
  "$PWD/poc/gpui-reader/target/release/panelope-poc" /tmp/panelope-drop-result \
  /path/to/library "/path/to/library/Volume 2.cbz" \
  "/path/to/library/Volume 10.pdf" /path/to/library/Images
```

スクリプトは送信側GTKウィンドウとビューアを並べ、XTestで実際のドラッグを行う。各ドロップイベントと新しい先頭ページ描画をログで照合し、スクリーンショットを取得する。

## Nautilus（Ubuntu標準のファイルマネージャー）での追加検証

隔離したGNOME headless Waylandセッションと、別のXvfb :108 セッションでNautilus本体を起動した。D-Bus、HOME、XDG設定は独立した一時ディレクトリとし、実ユーザーのデスクトップに入力は送っていない。

| 送信元とウィンドウ基盤 | CBZ | PDF | 画像フォルダー |
| --- | --- | --- | --- |
| Nautilus / GNOME Wayland / GPUI 0.3.0標準 | 成功 | 成功 | 成功 |
| Nautilus / X11 / GPUI 0.3.0標準 | 受信できず | 未実施 | 未実施 |
| Nautilus / X11 / URI-list限定の診断ビルド | 成功 | 成功 | 成功 |

Waylandでは仮想マウスの実際のドラッグに対して、Nautilus自身が `wl_data_device.start_drag` を呼び出し、受信側が `text/uri-list` を選び、`wl_data_device.drop` と外部パス受信、先頭ページ描画が3件とも記録された。受信・送信プロトコルの抜粋を [受信ログ](nautilus-wayland-receiver.log)、[送信ログ](nautilus-wayland-sender.log) に保存した。Waylandの画面キャプチャは独立セッションで許可されなかったため、プロトコルとページ描画のログを証拠とした。

X11では[Nautilusのドラッグ中のスクリーンショット](nautilus-before-actual-drop.png) のように、ファイルを選択し、コピーカーソルでビューアへ移動したが標準依存関係でコールバックが呼ばれなかった（[未修正ログ](nautilus-unpatched.log)）。GTK4の型付きFileListのみを渡す初回試作でも同様だった。

GPUIのX11バックエンドにおける `xdnd_is_atom_supported` はTEXT、STRING、UTF8_STRING、TEXT_PLAINなどを受け入れ、最初に一致した形式を選ぶ。その後のSelectionNotify処理は選択データをURIの行として解析する。診断用の独立したクレートコピーでは受け入れる形式を `text/uri-list` に限定した。Nautilusが提示した2種類のアトムのうちURI-list（246、当該セッションの識別値）が2番目であること、URIが返り、3件ともドロップとページ表示が成功することを[診断ログ](nautilus-patched.log)で確認した。

![X11診断ビルドでNautilusからPDFを開いた画面](nautilus-pdf-patched.png)

[CBZの結果](nautilus-cbz-patched.png) / [画像フォルダーの結果](nautilus-folder-patched.png)

診断に使ったソース変更は [ログ追加込みパッチ](x11-uri-diagnostic.patch) と [URI-list限定パッチ](x11-uri-only.patch) に記録した。配布するPoCの依存関係には適用していない。X11に正式対応する場合は、URI-listを優先して従来の有効な形式を必要に応じてフォールバックさせる修正をGPUI側で検討する。

### 追加検証の再現

同じ構造の検証用の `Library/01 Manga/Images/`、`Volume 2.cbz`、`Volume 10.pdf` を作る。以下のスクリプトは座標を固定しているため、同じNautilus一覧形式と画面サイズで実行する。WaylandではGNOME Shell headlessとMutter RemoteDesktop APIが必要。X11ではXvfb、Nautilus、XTest、ffmpegが必要。

```bash
export PDFIUM_LIB_PATH="$PWD/poc/gpui-reader/vendor/pdfium/lib/libpdfium.so"
bash poc/gpui-reader/validation/drag-drop/run_nautilus_wayland.sh \
  "$PWD/poc/gpui-reader/target/release/panelope-poc" /path/to/Library /tmp/nautilus-wayland
bash poc/gpui-reader/validation/drag-drop/run_nautilus_x11.sh \
  "$PWD/poc/gpui-reader/target/release/panelope-poc" /path/to/Library /tmp/nautilus-x11
```

X11の後者は標準依存関係では失敗を再現する。診断パッチを適用した `gpui_platform_linux` の別コピーをCargoの `[patch.crates-io]` で指定してビルドした実行ファイルを与えると、成功を再現できる。

## 現時点の制約

Ubuntu GNOME Waylandでの外部ドロップは確認できた。X11では実際のNautilusとの相互運用に修正が必要である。複数項目、ネットワーク上のURI、ドラッグのキャンセル、エラーファイルの一通りの検証は保留。
