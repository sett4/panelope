# PDF を開く

## Sub-features

破損・暗号化された本のエラー、同じウィンドウでの復帰。

## How to get to it (user POV)

起動引数、本棚、ツールバーのファイル選択、ファイルのドロップをそれぞれ試す。

## Driving it with XTest

drive.py は broken.pdf で起動し、本棚の mixed.pdf をクリックして Space を押す。エラーから1/4、2/4へ進むこと。手動でも各入口から broken.pdf と locked.pdf を開き、エラー後に正常本を開く。暗号化対応時は誤入力後に test-password を試す。

## Gotchas

専用画面1200×900、英語の既定レイアウト、本棚に2冊の条件で2行目をクリックする。画面倍率や起動遅延で選択できなければ画面を保存して失敗を報告する。
