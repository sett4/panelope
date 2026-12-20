# Panelope の設計資料

[English](README.md) | 日本語

Panelope（パネロペ）は Ubuntu 向けの軽快な漫画リーダー。名前は漫画のコマ（Panel）と人名 Penelope を組み合わせた造語。要件、設計、実装計画をまとめる。

## 資料一覧

| 資料 | 用途 |
| --- | --- |
| [requirements.md](requirements.ja.md) | 機能要件、優先順位、操作仕様 |
| [ui-design.md](ui-design.ja.md) | UI デザイン方針とレイアウトの検討 |
| [architecture.md](architecture.ja.md) | 技術選定、モジュール構成、ドメインモデル、並行処理、永続化 |
| [i18n.ja.md](i18n.ja.md) | 多言語化、ロケール、翻訳リソース、検証方針 |
| [ログとメトリクス](observability.ja.md) | 現行の診断機能、構造化ログ、性能計測、検証方針 |
| [implementation-plan.md](implementation-plan.ja.md) | 技術検証、実装順序、受け入れ条件、テスト計画 |

## 技術検証

[初期リリースの受け入れ検証](../validation/initial-release/README.ja.md)と[調査資料](../research/README.ja.md)も参照できる。

[GPUI 漫画リーダー PoC](../../poc/gpui-reader/README.ja.md) で、Ubuntu 上の基本操作を検証した。[先読み・画像キャッシュの追加検証](../../poc/gpui-reader/validation/README.ja.md) では実機 GPU でページ送りとメモリ使用量を確認した。[PDFの技術検証](../../poc/gpui-reader/validation/pdf/README.ja.md) ではPDFiumによる閲覧、拡大時の再描画、スキャンPDFの先読みを確認した。[フォルダーツリー・本棚の技術検証](../../poc/gpui-reader/validation/bookshelf/README.ja.md) では GPUI Kit の Tree による遅延探索、ブックの選択、2,500項目の表示・スクロールを確認した。さらに以下を実アプリまたは独立試作で検証した。

| 検証項目 | 資料 |
| --- | --- |
| ページサムネイルの仮想グリッド・キャッシュ | [サムネイル](../../poc/gpui-reader/validation/thumbnails/README.ja.md) |
| 外部ファイルの取り込み | [ドラッグ＆ドロップ](../../poc/gpui-reader/validation/drag-drop/README.ja.md) |
| 全画面・HiDPI・サイズ変更 | [全画面・HiDPI](../../poc/gpui-reader/validation/display/README.ja.md) |
| CBR・CB7 のページ単位読み込み | [RAR・7z](../../poc/gpui-reader/validation/archives/README.ja.md) |

これらの検証を経て、Rust + GPUI + GPUI Kit を本実装に採用した。

## 設計で重視すること

- ディレクトリと CBZ・ZIP を同じ操作で閲覧できるブックとして扱う。
- 元のページ（画像）と、画面に組み立てるフレーム（単ページ、見開き、画像の半分）を分離する。
- 読み順、ファイルのソート順、表示上の左右配置を別々の設定として扱う。
- 現在の表示を優先して読み込み、周辺ページを先読みする。ページ移動やブック変更で読み込みの優先順位を再評価し、不要になった結果を破棄する。
- ブックごとの閲覧位置をページの識別子で保存する。

現行実装の構造は [アーキテクチャ](architecture.ja.md) にまとめている。読み始め、ページ移動、見開き、前回位置の再開という繰り返し行う操作の品質を重視する。
