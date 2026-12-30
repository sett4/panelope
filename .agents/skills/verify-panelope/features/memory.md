# 連続閲覧と本の切り替え

## Sub-features

末尾移動、長時間のページ送り、切り替え後のメモリ。

## How to get to it (user POV)

本棚から long-202.pdf を開く。

## Driving it with keyboard

End で202、Home で1に戻り、単ページで Space を押して順に通し番号を確認。末尾で本棚の mixed.pdf に切り替える。各回の開始・末尾・切り替え後に同じシェルで次を実行する。

```sh
date >> "$work/rss.log"
grep VmRSS "/proc/$pid/status" >> "$work/rss.log"
```

複数回の同じ地点でRSSと描画ログを比較する。番号抜け、停止、切替後も続く増加を報告する。

## Gotchas

原稿は3枚の反復。生成したテストデータを使い、測定条件と経過時間を記録する。
