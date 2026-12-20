# Panelope

Ubuntu 向けの漫画リーダーです。画像フォルダー、漫画アーカイブ、PDF を開き、単ページ・見開きや読み方向を切り替えて閲覧できます。

## 開発ビルド

Rust のバージョンは `mise.toml` で管理します。Ubuntu の開発用依存関係を導入してからビルドします。

```sh
sudo apt install libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libfreetype-dev libvulkan1
./scripts/setup-pdfium.sh
cargo build --release --locked
./target/release/panelope /path/to/book.cbz
```

実行ファイルはリポジトリルートの `target/release/panelope` に生成されます。ファイルを指定しない場合は前回の本棚のルートを復元し、そこからブックを選択できます。一般設定の「本棚を復元」をオフにすると、ホームディレクトリから開始します。画像を指定すると、同じフォルダー内の画像を自然順で開きます。

## 操作

| 操作 | キー |
| --- | --- |
| 前・次ページ | 左右矢印（読み方向に従う） |
| 次ページ・前ページ | Space / Page Down・Page Up |
| 先頭・末尾 | Home / End |
| 単ページ・見開き | V |
| 自動送り（15 秒） | A |
| 全画面・解除 | F11 / Esc |
| 拡大・縮小 | Ctrl+ホイール / + / − |
| フィット倍率に戻す | 1 |

設定・読書記録・セッション状態は JSON で保存します。

| 内容 | 保存先（既定値） |
| --- | --- |
| アプリ設定 | `$XDG_CONFIG_HOME/panelope/settings.json`（`~/.config/panelope/settings.json`） |
| 履歴、ブックマーク、読書進捗、ブックごとの設定 | `$XDG_DATA_HOME/panelope/library.json`（`~/.local/share/panelope/library.json`） |
| 前回の本棚のルート、ブック、ウィンドウ状態 | `$XDG_STATE_HOME/panelope/session.json`（`~/.local/state/panelope/session.json`） |

履歴の「続き」で保存されたページを再開できます。

## パッケージ

Linux amd64 では、PDFium を用意した状態で以下のコマンドで Debian パッケージを作成できます。

```sh
./scripts/build-deb.sh
```

出力先は `target/packages/` です。

## 技術資料

- [Requirements](docs/design/requirements.md)
- [UI デザインガイド](docs/design/ui-design.md)
- [先行技術検証](poc/gpui-reader/README.md)

本実装は Rust、GPUI、GPUI Kit、PDFium、libarchive を使います。GPUI Linux 0.3.0 の X11 ドロップ修正を `vendor/gpui_platform_linux` に同梱しています。
