# Timestamp Randomizer

指定されたディレクトリ配下のファイルおよびサブディレクトリのタイムスタンプを、現在時刻の前後5分間でランダムにずらした時刻へ一括変更するCLIツール。

## Language

**Target Root (対象ルート)**:
タイムスタンプ変更の走査起点となるディレクトリ（引数指定されたパス、または省略時のカレントディレクトリ）。対象ルート自身のタイムスタンプは変更されない。
_Avoid_: Base directory, root folder, working directory

**Target Entry (対象エントリ)**:
対象ルート配下に存在する、タイムスタンプ変更の対象となる通常のファイルおよびサブディレクトリ。シンボリックリンクやジャンクションは含まない。
_Avoid_: Node, item, element

**Skipped Entry (スキップエントリ)**:
シンボリックリンクであるため、あるいは権限不足やI/Oエラーによりタイムスタンプの取得・変更に失敗したため、変更を行わずに処理を飛ばしたエントリ。
_Avoid_: Failed file, ignored item, error node

**Base Time (基準時刻)**:
ツール実行開始時に1度だけ取得され、すべての対象エントリの新しいタイムスタンプを算出する際の基準となる時刻。
_Avoid_: Current time, execution time, start time

**Time Offset (時刻オフセット)**:
基準時刻に加算される、`-300` 秒から `+300` 秒（±5分）の範囲で対象エントリごとに一様分布からランダムに選ばれる秒数。
_Avoid_: Random delta, time shift, variance

**Jittered Timestamp (ランダム化タイムスタンプ)**:
基準時刻に時刻オフセットを加算して得られた時刻。対象エントリの更新日時（mtime）とアクセス日時（atime）の両方に同一の値として設定される。
_Avoid_: Modified time, new time, fake timestamp

**Run Summary (実行サマリ)**:
対象ルート配下の走査完了時に出力される集計結果。タイムスタンプ変更に成功した対象エントリ数（`updated`）と、スキップエントリ数（`skipped`）で構成される。
_Avoid_: Result stats, execution log, report

