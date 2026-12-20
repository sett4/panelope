# NeeView の内部設計

[English](02-architecture.md) | 日本語

対象コミットは [686a433](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa)。以下の図はソースから把握した主要な責務と処理順を示す。

## 技術構成

| 項目 | 使用技術 |
| --- | --- |
| アプリ | C#、.NET 10、WPF（net10.0-windows）、Windows x64 |
| UI 状態 | XAML、CommunityToolkit.Mvvm、プロパティ変更通知、コマンド |
| 圧縮 | .NET ZIP、SevenZipSharp、Susie |
| 画像 | WPF・WIC、PhotoSauce.MagicScaler、libwebp、SharpVectors |
| PDF・動画 | PDFium、Windows Runtime PDF、VLC、WPF メディア処理 |
| データ | JSON、SQLite（サムネイル等のキャッシュ）、設定オブジェクト |
| 拡張 | Jint の JavaScript エンジン、Susie の別プロセス連携 |
| OS 連携 | Win32 API、NeeView.Interop、Windows のシェル機能 |

根拠は [NeeView.csproj](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/NeeView.csproj) および各モジュール。WPF の座標、画像型、Windows のファイル操作が実装に広く関係する。Ubuntu 版にはドメインモデルと処理の考え方を取り入れ、これらの OS 依存処理を採用するツールキットやライブラリに置き換える。

## ドメインモデル

| クラス | 責務 | 実装時に利用できる考え方 |
| --- | --- | --- |
| BookAddress | ユーザーが指定した場所、開くブック、開始ページへの解決 | ブックの識別子と開始ページを区別 |
| Archive / ArchiveEntry | コンテナとその中のエントリ | ZIP とファイルシステムを同じ読み込みインターフェースで扱う |
| ArchiveEntryNode | 親エントリを持つ階層上のページ候補 | 入れ子アーカイブの論理位置 |
| BookSource | ページ集合、収集元、メモリ管理 | ブックの I/O とデータの所有 |
| Book | 開いているブック、設定、現在ページ、目次 | 閲覧セッション |
| BookPageCollection | ページの整列、検索、位置 | ソート後の配列を独立して管理 |
| Page / PageContent | 元のページとコンテンツ | メタデータと画像読み込み |
| PagePosition / PageRange | ページ内の半分単位の位置と範囲 | 見開きと分割画像の共通ナビゲーション |
| PageFrame / PageFrameElement | 画面に表示するページの集合、切り出し範囲 | 元画像と表示構成を分離 |
| BookMemento | 保存・復元できるブックの状態 | 閲覧位置と表示設定の永続化 |

参照ディレクトリは [Book](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book)、[Archiver](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Archiver)、[Page](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Page)、[PageFrames](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/PageFrames)。

## ブックを開く処理

```mermaid
flowchart TD
    Input["ファイル選択 / ドロップ / コマンド"] --> Hub["BookHub.RequestLoad"]
    Hub --> Engine["BookHubCommandEngine"]
    Engine --> Load["BookHub.LoadMainAsync"]
    Load --> Address["BookAddress.CreateAsync"]
    Load --> Setting["BookMementoTools"]
    Address --> Factory["BookFactory.CreateAsync"]
    Setting --> Factory
    Factory --> Source["BookSourceFactory.CreateAsync"]
    Source --> Entry["ArchiveEntryCollection"]
    Entry --> Manager["ArchiveManager"]
    Manager --> Backends["Folder / ZIP / 7z / PDF / Media"]
    Entry --> Pages["PageContentFactory → Page"]
    Pages --> Sort["BookPageCollection.Initialize"]
    Sort --> Book["BookSource → Book"]
    Book --> Event["BookChanged 通知"]
```

1. BookHub がロード要求を受け取り、コマンド実行を通じて非同期に処理する。
2. 既存ブックの状態を記憶し、旧ブックを解放する。
3. BookAddress がブックの場所と開始エントリを決める。BookMementoTools が保存された状態などからブック設定を作成する。
4. BookSourceFactory がアーカイブのエントリを収集し、PageContentFactory でページごとのコンテンツを生成する。
5. BookPageCollection をソート・検索条件で初期化し、BookSource を構築する。
6. BookFactory が Book と初期位置を作成する。BookHub が新しいブックを登録して BookChanged を通知する。
7. エントリが存在しない場合やオープンに失敗した場合も変更通知を発行する。ロード中表示を最後に終了する。

この段階で全ページをデコードする必要はない。現在ページと必要な周辺ページを後続の読み込み処理に渡す。

参照 [BookHub.cs#L446](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/BookHub/BookHub.cs#L446)、[BookSourceFactory.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/BookSourceFactory.cs)、[BookFactory.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/BookFactory.cs)。

## アーカイブとソート

ArchiveManager が拡張子やヒントに基づいてバックエンドを選択し、ArchiveEntryCollection が範囲を指定してエントリを集める。

収集範囲は CurrentDirectory（指定ディレクトリ）、IncludeSubDirectories（現在のアーカイブ内の子ディレクトリまで）、IncludeSubArchives（子アーカイブも含める）の三種類。フォルダーと圧縮ファイルで再帰設定が異なり得る。

BookPageCollectMode により画像だけ、画像とブック、その他のファイルも含める、というフィルタリングが行われる。各ページは対応する PageContent 型を持つ。

BookPageSort はファイル名、種別、時刻、サイズ、ランダム、登録順でページを並べる。PageComparer は名前を分割し NaturalSort.Compare で比較する。数字を含むファイル名を自然順で扱えるため、1.jpg、2.jpg、10.jpg の順になる。ランダムには保存可能なシードが用いられる。

参照 [ArchiveEntryCollection.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Archiver/ArchiveEntryCollection.cs)、[ArchiveManager.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Archiver/ArchiveManager.cs)、[PageComparer.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/PageComparer.cs)。

## ページ位置と見開き

NeeView の PagePosition はページのインデックスと半分の位置を一つの整数で表す。通常の非負インデックスでは value = index × 2 + part（part は 0 または 1）。PageRange はこの位置の範囲を表す。

| 元の画像 | PagePosition の範囲 |
| --- | --- |
| ページ0全体 | 0 から 1 |
| ページ1の最初の半分 | 2 |
| ページ1の残り半分 | 3 |
| ページ2と3の見開き | 4 から 7 |

分割時には読み順によって各半分の物理的な左右が変わる。通常の単ページは二つの part を一度に消費するため、単ページ・見開き・分割ページを同じ位置表現で移動できる。

PageFrameFactory.CreatePageFrame は移動方向と開始位置から表示要素を構築する。

- 単ページモードで横長分割を有効にした場合、横長画像を半分ずつ表示する。
- 見開きモードで横長単独を有効にした場合、開始画像が横長ならそれだけを表示する。
- 次の候補ページが存在しない、横長、または表紙・末尾の単独条件に該当する場合は一枚のフレームにする。
- 静的な見開き設定ではページ番号の偶奇と表紙設定から二枚目の要否を判定する。
- 必要に応じてダミーページを入れる。二枚を組み合わせる場合は表示サイズを計算し、読み順に従って配置する。

PageFrameBox と周辺の Container クラスは画面内のフレーム配置、スクロール、表示範囲を管理する。移動の操作窓口は BookPageMoveControl、端に到達したときの処理は BookPageTerminator。

参照 [PagePosition.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/PagePosition.cs)、[PageRange.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/PageRange.cs)、[PageFrameFactory.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/PageFrames/PageFrameFactory.cs)。

## 読み込み、描画、メモリ

```mermaid
flowchart LR
    Frame["表示対象 PageRange"] --> Loader["BookPageLoader"]
    Loader --> Jobs["JobClient / JobEngine"]
    Jobs --> Content["Page.LoadContentAsync"]
    Content --> Map["ViewSourceMap"]
    Map --> VS["ViewSource / PictureSource"]
    VS --> VC["ViewContent"]
    VC --> Display["PageFrameContainer / MainView"]
    Content --> Pool["BookMemoryService / MemoryPool"]
    VS --> Pool
    Pool -. "空き容量に応じた先読み" .-> Loader
```

BookPageLoader は新しい読み込み要求で不要な要求をキャンセルする。現在の範囲を優先し、移動方向の次ページ、逆方向の前ページ、その後に残りの先読みを進める。先読み時はメモリを確認し、データ読み込み後にフレームを再構築して ViewSource も用意する。PageContentState で表示中と先読み中を管理する。

BookMemoryService は画像データの所有者ごとに MemoryPool を管理し、ページ位置からの距離やメモリロック状態を考慮して解放する。ページやサムネイルの読み込みは独立した処理になっている。表示中の画像と先読みの画像に異なる優先度を与える構成である。

PerformanceConfig の初期値はキャッシュ 200 MB、ワーカー4、先読み5ページ、最大画像処理サイズ4096×4096、ソリッドアーカイブの事前展開メモリ1000 MB。これらは設定値であり実際のメモリ消費やページ切り替え時間の測定結果ではない。

参照 [BookPageLoader.cs#L159](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/BookPageLoader/BookPageLoader.cs#L159)、[BookMemoryService.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/BookMemoryService.cs)、[PerformanceConfig.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Config/PerformanceConfig.cs)、[JobEngine](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/JobEngine)。

## 入力、設定と永続化

コマンド定義は Command/Commands にあり、CommandTable や RoutedCommand 系の仕組みで入力と結びつく。キー、マウスジェスチャー、タッチ、スクリプトに同じ機能を割り当てられる。

Config/ 配下には用途別の設定型がある。BookMemento はブックのパスと現在ページ名に加え、ページ表示モード、読み順、分割・見開きフラグ、ソートなどを含む。保存ページ名をブックのエントリと照合できるので、ソートを変えても同じ画像を再特定できる設計である。

SaveDataProfile は UserSetting.json、History.json、Bookmark.json などのファイル名を定義する。SaveData は読み書き、失敗時の復旧処理、設定に応じた履歴やブックマーク保存を担う。サムネイルには ThumbnailCacheDatabase がある。

参照 [CommandTable.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Command/CommandTable.cs)、[BookMemento.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/BookMemento.cs)、[SaveData.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/SaveData/SaveData.cs)、[ThumbnailCacheDatabase.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Database/ThumbnailCacheDatabase.cs)。

## ソースを読み直すときの入り口

| 知りたいこと | 調査対象のパス |
| --- | --- |
| アプリ初期化 | NeeView/App.xaml.cs |
| メインビュー | NeeView/MainView/MainView.xaml、MainViewViewModel.cs |
| ブックロード | NeeView/BookHub/BookHub.cs、Book/BookFactory.cs |
| アーカイブ | NeeView/Archiver/Archive.cs、ZipArchive.cs、SevenZipArchive.cs |
| 入れ子と抽出 | NeeView/Archiver/ArchiveEntryCollection.cs、ArchiveEntryExtractorService.cs |
| 画像読み込み | NeeView/Page/BitmapPageContentLoader.cs、PictureSource/BitmapPictureSource.cs |
| 見開き構成 | NeeView/PageFrames/PageFrameFactory.cs |
| 描画変換 | NeeView/PageFrames/ContentTransformControl.cs、ContentSizeCalcurator.cs（ファイル名原文） |
| 表示管理 | NeeView/PageFrames/PageFrameBox.cs、PageFrameContainerCollection.cs |
| 履歴・ブックマーク | NeeView/BookHistory/、Bookamrk/（ディレクトリ名原文） |
| 本棚 | NeeView/SidePanels/Bookshelf/ |
| テスト | NeeView.UnitTest/PagePositions.cs、NatualComparer.cs（ファイル名原文）、SingleJobEngineTest.cs、FileTreeTest.cs |

テストは位置の演算、自然順比較、ジョブ処理、ファイルツリー等の参考になる。今回の調査ではテストの実行を行っていない。
