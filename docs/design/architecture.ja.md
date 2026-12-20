# Panelope の技術基盤とアーキテクチャ

[English](architecture.md) | 日本語

> 初期比較に基づくGTK4前提の設計案。後続の[GPUI技術検証](README.ja.md#技術検証)により、現在はGPUI + GPUI Kitが本実装の有力候補となった。UI基盤に依存しないドメイン設計は引き続き参照できる。

## 推奨構成

Ubuntu を主な利用環境とし、数百ページの漫画を快適に読むローカルデスクトップアプリを作るなら **Rust + GTK4** を第一候補とする。

| 領域 | 採用候補 |
| --- | --- |
| 言語・ビルド | Rust stable、Cargo |
| デスクトップ UI | GTK4 (gtk4-rs)、必要に応じて libadwaita |
| 画像描画 | GTK Widget の snapshot、GDK Texture |
| 画像読み込み | image crate、JPEG・PNG・WebP を有効化 |
| ZIP・CBZ | zip crate、エントリ単位の読み込み |
| PDF | PDFium + pdfium-render（GPUI PoCで検証済み） |
| RAR・7z | libarchive（[独立した技術検証](../../poc/gpui-reader/validation/archives/README.ja.md)済み） |
| 非同期処理 | 固定数のワーカーと容量制限つきチャネル |
| 設定 | serde による JSON、XDG_CONFIG_HOME |
| 履歴 | JSON、XDG_DATA_HOME |
| セッション | JSON、XDG_STATE_HOME |
| サムネイル | 必要になった時点でディスクキャッシュ、XDG_CACHE_HOME |
| 配布 | 開発中は Cargo、GitHub Releases では AppImage と Flatpak バンドルを配布 |

現時点では設定・読書記録・セッションを JSON で保存する。高度な検索や複数プロセスからの同時更新が必要になった段階で SQLite を検討する。

根拠となる公式資料は [gtk4-rs の GTK4 ガイド](https://gtk-rs.org/gtk4-rs/git/book/)、[GTK の描画 API](https://docs.gtk.org/gtk4/method.Snapshot.append_texture.html)、[zip::ZipArchive](https://docs.rs/zip/latest/zip/read/struct.ZipArchive.html)、[image::Limits](https://docs.rs/image/latest/image/struct.Limits.html)、[rusqlite](https://docs.rs/rusqlite/latest/rusqlite/)、[XDG Base Directory Specification](https://specifications.freedesktop.org/basedir/latest/)。

## 他の技術との比較

機能の実現可能性や配布、実装コストを考慮した設計上の判断。性能測定による順位ではない。

| 技術 | 利点 | 留意点 |
| --- | --- | --- |
| Rust + GTK4 | Ubuntu との親和性、画像バッファの所有権と並列処理を一言語で管理 | GTK 固有の UI と Rust の習得コスト |
| Python + PySide6 | Qt Graphics View のズーム・回転・配置機能により試作が早い | Python と Qt の所有権境界や配布の確認が必要 |
| Rust + Tauri + TypeScript | Web UI の開発経験を使える。Rust で読み込みを管理可能 | WebView と Rust の画像受け渡し、両側のキャッシュやメモリ管理 |
| C++ + Qt6 | 豊富な描画 API、ネイティブな GUI ツールキット | C++ の開発とメモリ管理の負担 |

GTK はメインスレッドで UI を扱う。GdkTexture は不変の画像オブジェクトであり、別スレッドで生成した画像データを画面に表示する構成に向く。Qt は QGraphicsView が表示変形を提供する。Tauri は Rust と WebView のプロセスモデルを持つ。このアプリでは画像データの処理と画面表示を同じ言語で管理できる点を重視した。

出典は [GTK threading](https://docs.gtk.org/gtk4/section-threading.html)、[GdkTexture](https://docs.gtk.org/gdk4/class.Texture.html)、[Qt Graphics View](https://doc.qt.io/qt-6/graphicsview.html)、[Tauri Architecture](https://v2.tauri.app/concept/architecture/)。

Rust の GUI としては Slint も候補に挙がった。今回の比較では GTK4 を第一候補に絞り、Slint の適性は未検証である。

Python が最も得意で、まず個人用の実用版が欲しい場合は PySide6 も有力な選択肢になる。Rust の学習意欲や長期的な保守を優先するなら GTK4 を選ぶ。

## プロセスとモジュール

一つのデスクトップアプリとして、最初は一つの Cargo パッケージに収める。UI 側にセッションと描画状態、ワーカー側に I/O とデコードの責務を置く。コアは GTK に依存させない。

```mermaid
flowchart TD
    Widget["GTK4 UI"] -->|"Action"| Controller["ReaderController"]
    Controller --> Domain["Book / Page / FramePlanner"]
    Controller --> Catalog["BookCatalog"]
    Catalog --> Source
    Controller -->|"LoadRequest"| Worker["読み込みワーカー"]
    Worker --> Source["DirectorySource / ZipSource / PdfSource"]
    Worker --> Decoder["ImageDecoder"]
    Worker -->|"LoadResult"| Controller
    Controller --> Cache["ImageCache"]
    Controller --> Store["ReadingStore"]
    Cache --> Widget
    Domain --> Widget
```

```text
src/
  main.rs       # GTK 起動、依存関係の構築
  app.rs        # アクション、セッション管理
  catalog.rs    # ブック一覧、前後移動
  domain/
    book.rs     # BookId、PageId、Book
    frame.rs    # 見開き計算と位置
    settings.rs # 読み順・表示設定
  source/
    mod.rs      # 入力共通の境界
    directory.rs
    zip.rs
    pdf.rs        # PDF ページソース
  loader.rs     # 読み込み要求、優先度、キャンセル
  image.rs      # メタデータ・デコード
  cache.rs      # 使用量、解放順位
  store.rs      # 設定・履歴
  ui/
    window.rs
    reader.rs
    bookshelf.rs
```

この構成は提案段階であり、コードは未作成。フォルダーと ZIP の対応が成立するまで抽象化を増やさず、必要になったらドメインを別 crate に抽出可能な依存方向にする。

| モジュール | 責務 |
| --- | --- |
| ReaderController | 開く、閉じる、ページ移動、表示設定変更、処理中状態、失敗通知 |
| BookCatalog | 現在の親ディレクトリにあるブック一覧と前後移動 |
| BookSource | ページの列挙、指定解像度のページ画像の生成、コンテナ資源の解放 |
| FramePlanner | 整列済みページと表示設定から表示フレームを生成 |
| PageLoader | デコード要求、優先度、キャンセル、読み込み失敗 |
| ImageDecoder | 画像形式ごとの情報取得、画像デコード |
| ImageCache | バイト単位の容量管理、表示中データの保護、破棄 |
| Renderer | サイズ計算、配置、拡大、移動、描画 |
| ReadingStore | ブックごとの状態、履歴、アプリ設定を保存・復元 |

FramePlanner とページ順の計算は UI やアーカイブライブラリから独立した関数で実装する。初期段階はクラス階層やジョブプラグインを増やさず、フォルダーと ZIP の二つの入力が同じ処理を通るようにする。

## 中核の型

```rust
struct Book {
    id: BookId,
    pages: Vec<Page>,
}

struct Page {
    id: PageId,
    dimensions: Option<Dimensions>,
}

struct PagePosition {
    page_id: PageId,
    part: PagePart,
}

enum PagePart {
    Whole,
    FirstHalf,
    SecondHalf,
}

enum ReadingDirection {
    LeftToRight,
    RightToLeft,
}

enum DisplayMode {
    Single,
    Spread,
}

struct Frame {
    elements: Vec<PagePosition>,
}

enum ReaderState {
    Empty,
    Opening { request_id: RequestId },
    Ready(ReadingSession),
    Failed { error: ReaderError },
}
```

Book は自然順に並んだページのメタデータを持つ。Frame は必ず Book のページを参照し、左右配置は ReadingDirection から決定する。ReadingSession が現在位置とブック設定の唯一の所有者になる。ReaderState を enum にすることで、ロード中に閲覧位置を要求するような矛盾した状態を表しにくくする。

## データモデル

中核の Rust 型に対応する言語非依存のデータ仕様。

```text
BookId
  path: canonical absolute filesystem path

PageId
  ImageEntry { entryPath, occurrence }
  PdfPage { pageIndex }

Page
  id: PageId
  byteSize: optional integer
  dimensions: optional (width, height)
  modifiedAt: optional timestamp

Book
  id: BookId
  pages: ordered list of Page

BookSettings
  readingDirection: RTL | LTR
  displayMode: Single | Spread
  coverAlone: boolean
  landscapeAlone: boolean
  splitLandscape: boolean
  sortOrder: NaturalAscending | NaturalDescending

PagePosition
  pageId: PageId
  part: Whole | FirstHalf | SecondHalf

Frame
  elements: ordered list of (PageId, part)
  visualOrder: derived from readingDirection

ReadingSession
  sessionId: integer
  book: Book
  currentPosition: PagePosition
  settings: BookSettings
```

PageId はブック内の論理識別子。ファイル形式を追加しても、読み込み側は PageId でエントリを取得できるようにする。ZIP 内に同名エントリがある場合は出現番号で区別する。入れ子アーカイブを追加する際はエントリの連鎖に拡張する。PDF の識別子は文書内の0始まりページ番号を使用する。

Linux のファイルシステムでは大文字・小文字を区別する場合がある。パスの正規化で全てを小文字に変換しない。アーカイブ内の論理パスにはホストディレクトリのパス規則を適用しない。

## 入力とデコード

BookSource の境界はページ一覧取得と、ページ ID と目標解像度を指定した描画。フォルダーと ZIP では画像を読み込んでデコードし、PDF ではページをラスタライズする。CBZ は漫画用の ZIP アーカイブなので、ZIP と共通の実装で開く。ZIP のランダムアクセスには ZipArchive の by_index を利用できる。同じ名前を持つエントリは実際のライブラリでの列挙・読み出し特性を検証する。ZIP の全展開を前提にしない。

RAR・7z が必要になった場合は同じ境界へ追加する。ソリッド圧縮の場合は順次展開が必要なことがあるので、一定範囲の事前展開や一時キャッシュを評価する。[libarchive](https://libarchive.org/)。

画像デコードは専用ワーカーで実行し、幅・高さ、展開バイト数、デコード中メモリを制限する。image crate の Limits も利用する。GTK ライブラリの直接画像読み込み API は配布物等の信頼できる画像を想定しているため、漫画画像は別のデコーダで処理する。デコード済み RGBA バッファは形式と stride を指定して GdkMemoryTexture に渡せる。[GdkMemoryTexture](https://docs.gtk.org/gdk4/ctor.MemoryTexture.new.html)、[GdkTexture](https://docs.gtk.org/gdk4/class.Texture.html)。

## 入力形式共通のインターフェース

```text
openBook(path) -> BookSource | OpenError
BookSource.listPages(recursive) -> list<Page>
BookSource.renderPage(PageId, targetSize, cancelToken) -> decoded image
BookSource.close()
ImageDecoder.readMetadata(stream) -> dimensions and image format
ImageDecoder.decode(stream, targetSize, cancelToken) -> decoded image
```

画像を直接指定された場合は親フォルダーを開き、その画像を開始ページとして選ぶ。ZIP は中央ディレクトリ等からエントリを列挙し、必要なページだけ展開する。ZIP 内のサブディレクトリは初期段階から収集する。

自然順ソートはパス要素を数字と文字列に分けて比較する。同値になった場合は元の完全なエントリ名と出現番号で順序を確定させる。大文字・小文字、先頭ゼロ、桁数が異なる場合の期待順はテストで定義する。

アーカイブ内のファイルを出力先のパスとして直接使わない。可能な限りストリームで読み込み、エントリ個数、展開バイト数、画像寸法、同時読み込み数に上限を設ける。将来一時展開が必要になった場合は管理する一時ディレクトリに限定する。

## PDF 対応

PDF は内部ページ順に列挙し、ページ単位でラスタライズする。画像だけの PDF も、文字やベクターを含む PDF も同じ描画処理を使う。初期表示では画面サイズに合う解像度に変換し、拡大時に必要に応じて高解像度で再描画する。単ページ・見開き・ページ移動・履歴・キャッシュは既存の処理を共通利用する。

第一候補は PDFium と Rust バインディングの `pdfium-render`。Linux 向けネイティブライブラリの配布方法を確認し、PDF 描画は専用ワーカーで直列化する。全ページの事前画像化は避ける。[PDF ページ描画 API](https://docs.rs/pdfium-render/latest/pdfium_render/prelude/struct.PdfPage.html)、[pdfium-render のスレッド安全性](https://docs.rs/pdfium-render/latest/pdfium_render/)。

[PDFの技術検証](../../poc/gpui-reader/validation/pdf/README.ja.md) では PDFium 8179 と pdfium-render 0.9.8 を使用し、専用スレッドで文書と描画を管理した。PDFのキャッシュをページ番号と描画解像度で識別し、拡大時に高解像度へ更新する構成を確認した。

初期対応の範囲はページ表示、拡大、見開き、位置保存。PDF の編集、OCR、文字検索などは必要性を確認して検討する。PDF の利用頻度が高い場合は P0 に繰り上げる。

## 見開きの計算

初期実装では整列済みページから安定したフレーム列を計算する。前後移動で組み合わせが変化する問題を避けるため、同じ設定・ページ情報なら同じフレーム列を使う。

1. 単ページなら一枚ずつフレームにする。分割を有効にした横長画像は二つのフレームにする。
2. 見開きの場合、表紙単独を有効にしていれば最初のページを単独にする。
3. 横長単独を有効にしている場合は、横長画像を単独にする。
4. 残りの縦長画像は連続する二枚を組み合わせる。ただし次の画像が単独条件に該当する場合は一枚だけにする。
5. 最後に一枚余れば単独で表示する。

例は元のページ順が 1・2・3・4・5・6、4 が横長、表紙単独が有効な場合。

| フレーム | 元のページ | RTL の物理配置（左、右） | LTR の物理配置（左、右） |
| --- | --- | --- | --- |
| 1 | 1 | 単独 | 単独 |
| 2 | 2、3 | 3、2 | 2、3 |
| 3 | 4 | 単独 | 単独 |
| 4 | 5、6 | 6、5 | 5、6 |

初期の横長判定は EXIF 回転後の幅が高さを超えるかで行う。画像寸法はメタデータ取得によって確定できる。寸法が不明なページは一時的に単独扱いとし、読み込み確定後にフレームを再計算して現在の PageId を維持する。ブック全体の軽量なメタデータ読み込みで初期順序を確定させる手法も候補となる。

表示モードを切り替えた際も、元の現在ページが含まれるフレームを選び直す。後から見開きの偶奇調整を追加できる。

## 拡大と描画

viewportWidth と viewportHeight を表示領域、imageWidth と imageHeight を表示対象の画像サイズとする。全体フィットの倍率は min(viewportWidth / imageWidth, viewportHeight / imageHeight)。原寸は1、幅フィットは横方向の比、高さフィットは縦方向の比を使う。見開きでは画像を同じ表示高さなどにそろえた上で二枚の合計幅を基準に計算する。

ユーザーズームはこの基準倍率に対する係数とし、画面のパン位置と分けて状態を管理する。再描画のたびに画像を再デコードしない。必要な場合だけ高解像度版を読み込む。マウスカーソルを中心としたズームは将来の追加候補とする。

## 並行処理・メモリ管理

- GTK のメインスレッドがセッションを更新し、ワーカーは読み込み要求のデータのみを受け取る。
- ワーカーに投げる要求と結果にはセッション ID、表示要求 ID、ページ ID を付ける。ブック切り替え時には古いセッションの処理をキャンセルする。結果を描画する直前にセッション ID と表示要求 ID を照合し、別の要求から届いた結果を描画しない。
- 表示中のページを最優先にし、次のフレーム、前のフレーム、サムネイルの順で処理する。ワーカー数とキュー長、読み込み中の予算を制限する。
- デコード画像とテクスチャをキャッシュし、表示中のフレームを保護した上で遠いページを解放する。キャッシュの生存期間と一時バッファの量を区別して計測する。
- 4000×6000 の RGBA8 画像は一枚約91.6 MiB、見開き二枚では約183 MiB。256 MiB のキャッシュを起点に、必要な解像度でのデコードや縮小、先読み数を調整する。これは画素数からの計算値であり、実メモリ消費の測定結果ではない。
- CPU デコードやローカルファイル読み込みが中心なので、固定数のスレッドで始める。広範な非同期ランタイムの導入は必要性が生じた時点で判断する。

キャッシュは画像サイズ（幅×高さ×画素あたりのバイト数）と必要に応じて UI/GPU 側の推定コストで管理する。単位はバイトとし、現在表示中の画像はキャッシュの解放対象から外す。表示中に上限を超える大きな一枚がある場合は、先読みを停止し、表示に必要な解像度への縮小を優先する。

初期値の候補は 256 MiB、先読みは前1・次2フレーム、デコード同時数2。実アプリで調整するための開始値である。キャッシュキーには BookId、PageId、ブック更新情報、対象解像度を含める。

## 履歴と設定

Ubuntu では XDG ディレクトリを利用する方針とする。

| 場所 | 内容 |
| --- | --- |
| XDG_CONFIG_HOME/panelope/settings.json | アプリ全体の設定・既定表示設定 |
| XDG_DATA_HOME/panelope/library.json | 履歴、ブックごとの再開位置・読書進捗・設定、ブックマーク |
| XDG_STATE_HOME/panelope/session.json | 前回の本棚のルート・開いたブック・ウィンドウ状態 |
| XDG_CACHE_HOME 配下 | 再作成できるサムネイル等 |

各ファイルは変更があったときに JSON として一時ファイルへ書き出し、同一ディレクトリ内で置換する。設定、読書記録、セッションをそれぞれ独立して保存する。

履歴にはブックのパス、PageId、分割位置、閲覧時刻、ブック設定、読了状態を保存する。通常のブックオープンでは先頭から読み始め、明示的な再開操作では保存した位置を使う。ブックの中身が変更されて保存されたページが見つからない場合は以前の位置を上限内に収める。それも利用できない場合は先頭から開く。ブックが存在しなくなった場合は履歴に残し、選択時にエラーを提示する。
