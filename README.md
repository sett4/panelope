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

Linux x86_64 向けの AppImage と Flatpak バンドルを生成できます。出力先は `target/packages/` です。開発ビルドの依存関係に加え、`libarchive-dev`、`libvulkan-dev`、`libwayland-dev`、`libfontconfig1-dev` と `curl` を用意してください。PDFium は未取得ならスクリプトが取得します。

### AppImage

```sh
./scripts/build-appimage.sh
```

初回は linuxdeploy を `target/tools/` に取得します。手元の linuxdeploy を利用する場合は `LINUXDEPLOY=/path/to/linuxdeploy` を指定できます。古いディストリビューションとの互換性のため、リリース用 AppImage は Ubuntu 24.04 上でビルドします。実行にはホストの FUSE、Vulkan 対応ドライバーなどが必要です。

```sh
chmod +x Panelope-0.1.0-x86_64.AppImage
./Panelope-0.1.0-x86_64.AppImage
```

### Flatpak

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user flathub org.freedesktop.Sdk//26.08 org.freedesktop.Platform//26.08
./scripts/build-flatpak.sh
flatpak install --user target/packages/Panelope-0.1.0-x86_64.flatpak
flatpak run io.github.sett4.panelope
```

漫画の保存先を本棚として走査できるように、ホストのファイルへの読み取り専用アクセスを許可します。アプリ設定・読書記録は Flatpak のアプリ専用データ領域に保存されます。GitHub Releases の `.flatpak` バンドルは新しいバージョンを再インストールして更新します。

### GitHub Releases

`Cargo.toml` のバージョンと一致する `v` 付きタグを `main` のコミットに付けて GitHub に push すると、GitHub Actions が AppImage と Flatpak を生成し、SHA-256 チェックサムとともに GitHub Releases に添付します。

```sh
git switch main
git tag v0.1.0
git push origin v0.1.0
```

Debian パッケージは従来どおり `./scripts/build-deb.sh` でローカル生成できます。

## 技術資料

- [Requirements](docs/design/requirements.md)
- [UI デザインガイド](docs/design/ui-design.md)
- [先行技術検証](poc/gpui-reader/README.md)

本実装は Rust、GPUI、GPUI Kit、PDFium、libarchive を使います。GPUI Linux 0.3.0 の X11 ドロップ修正を `vendor/gpui_platform_linux` に同梱しています。
