# NeeView 調査資料

[English](README.md) | 日本語

Ubuntu 向け漫画リーダー Panelope の開発に向け、NeeView の操作体験、機能、データモデル、読み込み処理を調査した記録。

## 調査対象

| 項目 | 内容 |
| --- | --- |
| リポジトリ | [neelabo/NeeView](https://github.com/neelabo/NeeView) |
| 対象版 | v46.3 |
| コミット | [686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa](https://github.com/neelabo/NeeView/commit/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa) |
| コミット日 | 2026-08-09 |
| 調査日 | 2026-12-20（日本時間） |
| 調査方法 | 公開リポジトリのソース、プロジェクト定義、同梱ユーザーガイド、テストの静的調査 |
| 対象範囲 | 漫画閲覧、アーカイブ、ページ構成、描画、非同期処理、設定と履歴 |

Windows 実機での操作、ビルド、パフォーマンス測定は実施していない。実装詳細は上記コミットのソースに基づく。

## 資料一覧

| 資料 | 用途 |
| --- | --- |
| [01-features.md](01-features.ja.md) | 現行機能の参照と採用範囲の検討 |
| [02-architecture.md](02-architecture.ja.md) | 内部設計、クラス、処理の追跡 |

新規アプリの要件、技術選定、実装計画は [設計資料](../design/README.ja.md) を参照。

## ライセンス

調査対象の [LICENSE.md](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/LICENSE.md) は MIT License。ソースや重要な部分を再利用して配布する場合は原文の著作権表示と許諾表示を同梱する。依存ライブラリには個別の条件があるため、採用時に各ライセンスを確認する。
