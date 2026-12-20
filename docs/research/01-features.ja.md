# NeeView の機能リファレンス

[English](01-features.md) | 日本語

対象は v46.3。操作仕様は[公式ユーザーガイド](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/docs/ja-jp/userguide.md) と[README](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/README.md) を基準にし、詳しい挙動はソースを確認した。

## 基本的な閲覧体験

ユーザーは画像、フォルダー、圧縮ファイルをドロップするか本棚で選ぶ。フォルダーと圧縮ファイルはブックとして扱われ、ブック内の画像がページになる。キーボード、マウス、ページスライダーから同じブックを操作できる。

| 領域 | 現行機能 |
| --- | --- |
| ブックの選択 | ファイル・フォルダーのドロップ、本棚、アドレスバー、履歴、ブックマーク |
| ページ移動 | 次・前、1ページ単位の移動、先頭・末尾、指定ページ、ランダム、フォルダー単位の移動 |
| ブック移動 | 前・次のブック、親・子のブック、閲覧履歴の前後、再読込 |
| 読み順 | 右開き、左開き |
| 表示 | 単ページ、見開き、先頭・末尾の単独表示、横長ページの単独表示、横長画像の左右分割 |
| 最終ページ | 停止、次のブック、ループ、シームレスループ、確認ダイアログ |
| 並び替え | 名前、種類、更新日時、サイズの昇順・降順、ランダム、プレイリスト登録順 |

根拠は [BookPageMoveControl](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/BookOperation/BookPageMoveControl.cs)、[BookPageSort](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/BookPageSort.cs)、[PageEndAction](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/BookHub/PageEndAction.cs)。

## ファイル形式

| 種類 | 対応内容 |
| --- | --- |
| 静止画 | JPEG、PNG、BMP、GIF、TIFF、WebP、ICO、SVG、WIC の利用可能な形式 |
| 漫画アーカイブ | ZIP・CBZ、RAR・CBR、7z・CB7、LZH など |
| PDF | ページごとの表示 |
| 動画・アニメーション | 動画ブック、GIF・APNG・アニメーション WebP、VLC による動画再生 |
| 入れ子 | サブフォルダー、アーカイブ内のディレクトリ、入れ子アーカイブの収集 |
| プレイリスト | 複数ブックのページを登録した .nvpls ファイル |
| 拡張 | Susie プラグイン |

画像形式の実際の対応範囲は OS のコーデック、設定、プラグインに依存する。ユーザーガイドはパスワード付き圧縮ファイルを非対応としている。ファイル種別の生成処理は [PageContentFactory](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Page/PageContentFactory.cs) にある。

## 画像表示と操作

| 機能 | 内容 |
| --- | --- |
| フィット | 原寸、全体を収める、画面を覆う、サイズ基準、高さ基準、幅基準 |
| 拡大・移動 | 画像を拡大縮小し、ドラッグで位置を調整 |
| 回転 | 回転操作と自動回転設定 |
| ルーペ | 長押しによる一時拡大。ホイールで倍率を変更 |
| 表示領域 | 全画面、独立したメインビューウィンドウ |
| 画像補正 | 色・レベル補正、リサイズフィルター、トリミングなど |
| 自動操作 | スライドショー、スクロール操作 |
| 入力 | キー割り当て、マウスジェスチャー、タッチジェスチャー |

フィット種別は [PageStretchMode](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/PageStretchMode.cs)。変換処理の実装は [PageFrames](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/PageFrames) に集まる。

## UI の構成

| UI | 役割 |
| --- | --- |
| メインビュー | 現在のページを表示 |
| 本棚 | フォルダー・アーカイブを選び、別のブックを開く |
| ページリスト | 現在のブックのページを選択 |
| スライダー・フィルムストリップ | 進捗の把握とサムネイルによるジャンプ |
| アドレスバー | 場所の表示、履歴移動、再読み込み、ブック設定切り替え |
| 履歴 | 開いたブックを呼び出す。本棚にも閲覧済みを示す |
| ブックマーク | ブックを登録して呼び出す。本棚にも登録状態を示す |
| プレイリスト | 好きなページを登録し、新しいブックとして読む |
| ナビゲーター | 画像全体と現在の表示範囲を確認 |
| 情報表示 | 現在ページの情報 |
| エフェクト | 画像の表示補正を操作 |

サイドパネルはドッキングや独立ウィンドウ化に対応する。テーマ、メニュー、コマンド設定も変更できる。

## 設定と拡張

ブック単位の状態としてページ名、表示モード、読み順、横長画像の取り扱い、再帰、ソート、自動回転、基底スケール、エフェクトプロファイルが記録される。[BookMemento](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/BookMemento.cs)

多くの機能をコマンド単位で提供する。コマンドのショートカット、ジェスチャー、パラメーター、コンテキストメニューを変更できる。スクリプトからもコマンドを拡張できる。[Command](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Command)

ファイル操作、画像書き出し、印刷、バックアップ・インポートもある。対応するコマンドや関連モジュールは [Command/Commands](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Command/Commands) と [SaveData](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/SaveData) を参照。
