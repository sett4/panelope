# RAR・7z の技術検証

[English](README.md) | 日本語

## 目的と結論

Ubuntu 上の Rust プロセスで CBR（RAR）と CB7（7z）を読み、既存の漫画リーダーが必要とするページ単位のバイト列を取得できるか検証した。libarchive 3.8.9 のネイティブ API を候補として、既存の GPUI ビューアから独立した Rust の試作品を作った。

RAR5 の無圧縮画像ブック、7z のソリッド圧縮・非ソリッド圧縮画像ブックから任意のページを取得できた。RAR4 の通常圧縮、RAR5 のソリッド圧縮も libarchive 公式配布の回帰テスト用素材で読み込めた。

実機環境の 7z 26.02 は今回の圧縮 RAR5 を列挙できるが、展開時に `Unsupported Method` で失敗した（[7z の検証ログ](7z-rar.log)）。したがって、この環境では外部 7z コマンドに RAR の読み込みを任せず、libarchive を使う方が適している。libarchive は RAR4、RAR5、7z の形式を読み込み可能としているが、RAR には形式上の制約がある。

## 検証方法

- Rust 1.100.0、libarchive 3.8.9、7z 26.02、AMD Ryzen 5 5600X。
- 合成 PNG（256×256、約192 KiB/ページ）200枚と画像以外のファイル1個を使用。
- 独立した乱数画像群と、画像間の差が小さくソリッド圧縮が効く画像群を別々に作成。
- libarchive の読み込み API を Rust の FFI で呼ぶ。ファイルの一覧を取得して画像のみを抽出し、今回の `pN.png` 形式を数値順に整列する。
- ページ1、200、2、100、99、200 の順で毎回アーカイブを開き直し、該当データのみメモリに取得する。元の PNG と全バイトの一致を照合する。
- 1ページの取得は64 MiBまで。アーカイブ内容をディスクに展開しない。
- 一覧取得からページ検索・読み込み完了までの時間を `Instant` で測定し、元データとの照合は測定区間外に置いた。ページキャッシュは使用していない。

## 結果

| 形式 | 画像200ページの数値順 | 任意ジャンプ・バイト一致 | 圧縮データ |
| --- | --- | --- | --- |
| RAR5 / CBR（無圧縮） | 成功 | 成功 | 合成 PNG |
| 7z / CB7（LZMA2、ソリッド） | 成功 | 成功 | 1ブロック |
| 7z / CB7（LZMA2、非ソリッド） | 成功 | 成功 | 201ブロック |
| RAR4（通常圧縮） | 対象外 | 公式素材3ファイルの展開成功 | 非画像ファイル |
| RAR5（ソリッド） | 対象外 | 公式素材7ファイルの展開成功 | 非画像ファイル |

存在しないページの指定をエラーとし、破損して画像を1枚も列挙できない RAR もアプリ側で拒否した。libarchive が壊れた RAR を空のアーカイブとして返す場合があったため、ライブラリの戻り値だけで開く処理の成功を判断できない。

独立画像群の 7z アーカイブはソリッド、非ソリッドともに約39.4 MB。相互に似た画像群ではソリッドが約0.60 MB、非ソリッドが約39.4 MBになり、圧縮の性質が明確に異なることを確認した。

以下は相互に似た画像群の1実行での測定値。画像デコード・GPU描画やコールドキャッシュの計測は含まない。非常に小さい測定素材であり、実際の漫画の性能としては解釈しない。

| 形式 | 一覧 | 1ページ目 | 200ページ目 | 99ページ目 |
| --- | ---: | ---: | ---: | ---: |
| RAR5 無圧縮 | 3.0 ms | 0.3 ms | 2.5 ms | 1.1 ms |
| 7z ソリッド | 0.4 ms | 0.5 ms | 4.4 ms | 4.6 ms |
| 7z 非ソリッド | 0.2 ms | 0.2 ms | 0.2 ms | 0.2 ms |

ソリッド圧縮では複数ファイルで圧縮辞書を共有するため、個別ファイルの取得に先行データの処理が必要になる場合がある。今回も読み込み位置により時間が異なった。読み込み順はアーカイブ内部の順番に依存し、漫画の数値順200ページ目が圧縮ストリームの末尾とは限らない。

全試験プロセスの最大 RSS は約10 MiBだった。4 MiB の圧縮辞書と小さいページでの測定なので、大きな辞書を持つアーカイブの必要メモリを保証する数字ではない。

詳細は [独立画像ログ](result.log) と [相互に似た画像のログ](correlated.log) を参照。

## 本実装への提案

- 既存の `Book` の入力元に RAR・7z 用のアーカイブ読み込みアダプターを追加する。
- ページの表示順と、アーカイブ内のエントリー識別子・物理順序を別々に管理する。既存の自然順比較を共有する。
- libarchive のハンドルをブック専用のバックグラウンドワーカーが所有する。先読みは重複解凍を避けるため、必要なページの処理順序と物理順序を考慮する。
- ソリッド圧縮の逆方向移動や離れたページへのジャンプには、先頭からの再読み込みが必要になる可能性がある。ページキャッシュと処理要求のキャンセルを組み合わせる。
- 安全な Rust バインディングを採用するか、小さい RAII ラッパーを用意する。今回の FFI は技術検証専用であり、UTF-8 以外のファイル名、重複エントリー、ネイティブライブラリの配布方法とエラー分類は本実装で対応する。

複数ボリューム、暗号化、RAR5の新しい圧縮方式、破損データの部分復旧、実際のソリッド圧縮 CBR の任意ジャンプ、数 GB の実資料でのメモリと応答性は未検証。早い段階で実資料を収集して確認する。

## 再現方法

リポジトリルートで実行する。必要なのは Python 3、Rust、7z、libarchive のランタイムライブラリ。試作品では既存の Ubuntu の `libarchive.so.13` を直接リンクした。移植性が必要な本実装では開発パッケージまたは適切なビルド設定を利用する。

```bash
workdir=$(mktemp -d)
src=poc/gpui-reader/validation/archives
python3 "$src/make_fixture.py" "$workdir/fixture"
python3 "$src/make_fixture.py" "$workdir/correlated" --correlated
mise exec -- rustc --edition 2024 -O -l 'dylib:+verbatim=libarchive.so.13' "$src/probe.rs" -o "$workdir/probe"
# 公式の圧縮RAR素材を取得する任意ステップ（ネット接続が必要）
python3 "$src/fetch_upstream.py" "$workdir/upstream"
/usr/bin/time -v "$workdir/probe" "$workdir/fixture" "$workdir/upstream/test_read_format_rar_compress_normal.rar" "$workdir/upstream/test_read_format_rar5_solid.rar"
/usr/bin/time -v "$workdir/probe" "$workdir/correlated"
```

公式素材なしでも、`probe` に `"$workdir/fixture"` のみを渡して合成画像の検証を再実行できる。

## 参考資料

- [libarchive 公式リポジトリ](https://github.com/libarchive/libarchive)
- [libarchive 公式 API 使用例](https://github.com/libarchive/libarchive/wiki/Examples)
- [RARLAB RAR5 のコンテナ仕様](https://www.rarlab.com/technote.htm)
- [libarchive v3.8.9 RAR4 通常圧縮テスト素材](https://github.com/libarchive/libarchive/blob/v3.8.9/libarchive/test/test_read_format_rar_compress_normal.rar.uu)
- [libarchive v3.8.9 RAR5 ソリッド圧縮テスト素材](https://github.com/libarchive/libarchive/blob/v3.8.9/libarchive/test/test_read_format_rar5_solid.rar.uu)
