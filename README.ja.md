# Panelope

[English](README.md) | 日本語

**Fast, fluid comic reading on Linux.**

軽快で快適な読書体験を追求した、Linux 向けのネイティブ漫画リーダーです。Rust と GPUI を採用し、GPU アクセラレーション描画とページの先読みによって、スムーズなページ送りと応答性の高い GUI を実現します。

[ダウンロード（GitHub Releases）](https://github.com/sett4/panelope/releases/latest)

![Panelope の本棚と見開き表示（サンプル画像）](docs/validation/initial-release/spread.png)

## 主な特徴

- **軽快なページ送り** — 非同期の画像処理とページの先読み、容量を制限した画像キャッシュ。
- **Linux ネイティブの GUI** — GPU アクセラレーション描画、Wayland・X11、HiDPI 対応。
- **漫画に最適化された表示** — 単ページ・見開き、右開き・左開き、表紙の単独表示、横長ページの分割、見開きの組み合わせ補正。
- **読書に集中できる画面** — 折りたためるサイドパネル、全画面表示、ライト・ダークテーマ。
- **シームレスな読書体験** — 本棚、巻をまたいだページ送り、サムネイル、履歴、ブックマーク、読書進捗、続きからの再開。
- **幅広いファイル形式** — 画像フォルダー、JPEG・PNG・WebP、ZIP・CBZ、RAR・CBR、7z・CB7、PDF。

## インストール

[GitHub Releases](https://github.com/sett4/panelope/releases/latest) から Linux x86_64 向けの AppImage または Flatpak バンドルをダウンロードできます。Ubuntu を主な動作対象としています。

### Windows x64（実験版）

[GitHub Releases](https://github.com/sett4/panelope/releases/latest) の `Panelope-<version>-windows-x64.zip` を書き込み可能なフォルダーにすべて展開し、DLL 2 個と同じ場所にある `panelope.exe` を起動します。前回の確認から3日以上経過すると、起動時に更新を確認します。**設定 → 一般 → アプリの更新**で更新をダウンロードし、**Panelope を再起動**を選ぶと、終了後に Windows PowerShell が実行ファイルと同梱ファイルを差し替えます。

### AppImage

ダウンロード先で、ファイル名のバージョンに合わせて `version` を指定し、実行権限を付けて起動します。

```sh
version=0.3.0
chmod +x "Panelope-$version-x86_64.AppImage"
"./Panelope-$version-x86_64.AppImage"
```

実行にはホストの FUSE、Vulkan 対応ドライバーなどが必要です。

前回の更新確認から3日以上経過していれば、起動時に更新を確認します。**設定 → 一般 → アプリの更新**から手動での確認、ダウンロード・インストール、再起動ができます。AppImage は書き込み可能なディレクトリに配置してください。本棚や読書履歴は引き継がれます。更新情報に対応した AppImage 管理ツールからも公開の .zsync ファイルを利用できます。

### Flatpak

ダウンロード先で、バンドルのファイル名に合わせて `version` を指定します。

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
version=0.3.0
flatpak install --user "./Panelope-$version-x86_64.flatpak"
flatpak run io.github.sett4.panelope
```

漫画の保存先を本棚として走査できるように、ホストのファイルへの読み取り専用アクセスを許可します。アプリ設定・読書記録は Flatpak のアプリ専用データ領域に保存されます。新しいバージョンのバンドルを再インストールすることで更新できます。

## 使い方

ファイルやフォルダーを開くか、ウィンドウにドラッグ＆ドロップすると読書を開始できます。画像を指定すると、同じフォルダー内の画像を自然順で開きます。

ファイルを指定せずに起動すると、前回の本棚のルートを復元します。一般設定の「本棚を復元」をオフにすると、ホームディレクトリから開始します。最後に読んだページから再開するには、同じ画面で「前回ブックを復元」をオンにします。

本棚のツリーとファイル一覧には読書状況を示すマークが表示されます。本棚のファイルを右クリックして「ファイルを含むフォルダーを開く」を選ぶと、ファイルマネージャーで保存場所を確認できます。

### 表示言語

既定では OS の言語設定に従い、日本語または英語で表示します。対応していない言語の場合は英語になります。設定の「一般」から表示言語を変更でき、再起動は不要です。

### キーボード操作

| 操作 | キー |
| --- | --- |
| 前・次ページ | 左右矢印（読み方向に従う） |
| 次ページ | Space または Page Down |
| 前ページ | Page Up |
| 見開きの組み合わせを1ページ補正 | Shift + ページ送りキー・送りボタン・ホイール |
| 先頭・末尾 | Home / End |
| 単ページ・見開き | V |
| 自動送り（間隔変更可） | A |
| 全画面の切り替え | F11 |
| 自動送りメニューを閉じる、または全画面を解除 | Esc |
| 拡大・縮小 | Ctrl+ホイール / + / − |
| フィット倍率に戻す | 1 |

再生ボタンの隣の矢印から自動送りの間隔を変更できます。既定値は15秒で、選択した間隔はアプリ設定に保存されます。

### 設定と読書記録

設定・読書記録・セッション状態は JSON で保存します。

| 内容 | 保存先（既定値） |
| --- | --- |
| アプリ設定 | `$XDG_CONFIG_HOME/panelope/settings.json`（`~/.config/panelope/settings.json`） |
| 履歴、ブックマーク、読書進捗、ブックごとの設定 | `$XDG_DATA_HOME/panelope/library.json`（`~/.local/share/panelope/library.json`） |
| 前回の本棚のルート、ブック、ウィンドウ状態 | `$XDG_STATE_HOME/panelope/session.json`（`~/.local/state/panelope/session.json`） |

履歴の「続き」で保存されたページを再開できます。

## 開発ビルド

Rust のバージョンは `mise.toml` で管理します。Ubuntu の開発用依存関係を導入してからビルドします。

```sh
sudo apt install curl libarchive-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libfreetype-dev libvulkan-dev libwayland-dev libfontconfig1-dev
mise run dev
```

Linux x86_64 では、`mise run dev` が初回に PDFium を `vendor/pdfium/` に取得します。`PDFIUM_LIB_PATH` を指定した場合はそのライブラリを使います。`mise run dev -- /path/to/book.pdf` で本を開けます。

リリースビルドは次の手順で実行します。

```sh
./scripts/setup-pdfium.sh
cargo build --release --locked
./target/release/panelope /path/to/book.cbz
```

実行ファイルはリポジトリルートの `target/release/panelope` に生成されます。

## パッケージの作成

Linux x86_64 向けの AppImage と Flatpak バンドルを生成できます。出力先は `target/packages/` です。開発ビルドの依存関係に加え、リリース用のビルド環境では `flatpak` と `desktop-file-utils` をインストールします。PDFium は未取得ならスクリプトが取得します。

### AppImage

```sh
./scripts/build-appimage.sh
```

初回は linuxdeploy を `target/tools/` に取得します。手元の linuxdeploy を利用する場合は `LINUXDEPLOY=/path/to/linuxdeploy` を指定できます。古いディストリビューションとの互換性のため、リリース用 AppImage は Ubuntu 24.04 上でビルドします。

### Flatpak

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user flathub org.freedesktop.Sdk//26.08 org.freedesktop.Platform//26.08
./scripts/build-flatpak.sh
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)
flatpak install --user "target/packages/Panelope-$version-x86_64.flatpak"
flatpak run io.github.sett4.panelope
```

### Debian

Debian パッケージは従来どおり `./scripts/build-deb.sh` でローカル生成できます。

### Windows x64 向け ZIP（実験版）

Linux x86_64 からクロスビルドします。`mise.toml` 指定の Rust、uv、Clang/LLVM 22 と LLD、CMake、Ninja、64 ビット版 Wine、Xvfb、xauth、Python 3、curl、jq、tar、xz、zip、unzip を用意してください。LLVM のパスは環境に合わせて変更してください。

```sh
rustup target add x86_64-pc-windows-msvc
uv tool install cargo-xwin==0.25.0
export PATH="$HOME/.local/bin:/usr/lib/llvm-22/bin:$PATH"
xvfb-run -a ./scripts/build-windows.sh
```

スクリプトは Wine 上で Windows SDK の `fxc.exe` を使って GPUI のシェーダーを 16 個生成し、`GPUI_SHADERS_DIR` を設定して `cargo xwin build --locked --release --target x86_64-pc-windows-msvc` を実行します。[PDFium 8179](https://github.com/bblanchon/pdfium-binaries/releases/tag/chromium%2F8179) と、zlib・bzip2・liblzma・Zstandard を静的リンクした [libarchive 3.8.12](https://github.com/libarchive/libarchive/releases/tag/v3.8.12) を同梱します。ライセンス表記は `licenses/` にあります。

Windows で `target/packages/Panelope-<version>-windows-x64.zip` をすべて展開し、`panelope.exe` を起動します。`archive.dll` と `pdfium.dll` は実行ファイルと同じ場所に置いてください。`PDFIUM_LIB_PATH` で PDFium の DLL を明示的に指定できます。設定は `%APPDATA%\Panelope\settings.json`、読書記録・セッション・ログは `%LOCALAPPDATA%\Panelope` に保存します。

テストする場合はビルドのコマンド末尾に `--with-tests` を付けます。ZIP とは別に生成される `target/packages/panelope-tests.exe` を展開先にコピーし、そこで PowerShell から `.\panelope-tests.exe --include-ignored` を実行してください。文字描画と画面操作は Windows 上で別途確認します。

### GitHub Releases

README の更新やリリースの公開については、[リリース手順（英語）](docs/release.md)を参照してください。

## 技術資料

- [設計資料一覧](docs/design/README.ja.md)
- [Requirements](docs/design/requirements.ja.md)
- [多言語化設計](docs/design/i18n.ja.md)
- [UI デザインガイド](docs/design/ui-design.ja.md)
- [先行技術検証](poc/gpui-reader/README.ja.md)
- [調査資料](docs/research/README.ja.md)
- [初期リリースの検証](docs/validation/initial-release/README.ja.md)

本実装は Rust、GPUI、GPUI Kit、PDFium、libarchive を使います。GPUI Linux 0.3.0 の X11 ドロップ修正を `vendor/gpui_platform_linux` に同梱しています。

## ライセンス

[Apache License 2.0](LICENSE)
