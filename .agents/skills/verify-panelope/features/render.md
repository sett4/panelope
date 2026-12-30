# 表示と拡大

## Sub-features

見開き、回転、ルビ、透過、解像度の切り替え。

## How to get to it (user POV)

本棚から mixed.pdf を選び、下部の倍率ボタンを使う。

## Driving it with keyboard

Space で全4ページを進め、2枚目の両端と4枚目の正立を確認。V で表示モードを切り替える。japanese.pdf の縦横のルビ、graphics.pdf の円の重なりと斜線、images-96 と images-300 の同じ箇所を + で拡大し、1 で全体表示に戻す。各倍率で pdftoppm の描画と比較する。

## Gotchas

ルビは独立した文字列。画像版ではフォント処理を検証できない。低解像度の原稿は拡大で粗くなる。
