# remove_substream

Windows の NTFS ファイルシステム上で、指定ディレクトリ配下のファイルに付与された代替データストリーム（ADS: Alternate Data Streams）を再帰的に列挙・削除する Rust 製 CLI ツールです。

> [!IMPORTANT]
> 本ツールは **Windows 専用** です。非 Windows 環境で実行した場合はエラーメッセージを出力して終了します。

## 主な仕様

- **再帰走査**: 第1引数で指定したディレクトリおよびそのサブフォルダを再帰的に走査します。
- **主ストリームの保護**: ファイル本体である無名の主データストリーム（`::$DATA`）は除外し、それ以外の名前付きデータストリーム（例: `:Zone.Identifier:$DATA`）のみを削除します。
- **対象境界**:
  - 通常ファイルのみを対象とします（ディレクトリ自体に付与された ADS は対象外です）。
  - シンボリックリンクおよびジャンクションは辿らずにスキップします。
- **出力**: 削除した代替データストリームごとに、指定ディレクトリからの相対パスとストリーム名を連結した形式（`<相対パス><ストリーム名>`）で標準出力（`stdout`）へ1行ずつ出力します。
- **エラー処理**: 一部のファイルでアクセス拒否やロック等によるエラーが発生した場合は、標準エラー出力（`stderr`）にメッセージを出して残りの処理を継続し、終了コード `1` で終了します。

## 動作要件

- **OS**: Windows（NTFS ボリューム）
- **ビルド環境**: Rust（`edition = "2024"`）
- **依存クレート**: `windows-sys`（Windows ターゲットのみ）

## ビルド

Windows 環境で以下のコマンドを実行してビルドします。

```powershell
cargo build --release
```

生成されたバイナリは `target\release\remove_substream.exe` に出力されます。

## 使い方

```powershell
remove_substream.exe <directory>
remove_substream.exe --install
remove_substream.exe --uninstall
remove_substream.exe --help
```

### コンテキストメニューの登録・削除

Windows エクスプローラーのフォルダおよびフォルダ背景で `Shift + 右クリック` したときに表示される「代替ストリームの削除」メニューを登録・解除できます（`HKEY_CURRENT_USER\Software\Classes` へ登録するため管理者権限は不要です）。

```powershell
# 現在の remove_substream.exe のパスでコンテキストメニューを登録
.\target\release\remove_substream.exe --install

# コンテキストメニューを解除（未登録でも正常終了）
.\target\release\remove_substream.exe --uninstall
```

> [!NOTE]
> リポジトリルートの `add_substream_menu.reg` / `remove_substream_menu.reg` からも同じレジストリ登録・解除を行えます。

### 実行例

```powershell
.\target\release\remove_substream.exe C:\Users\example\Downloads
```

削除が行われた場合、指定ディレクトリからの相対パスと削除した代替データストリーム名が1行ずつ標準出力に表示されます。

```text
archive.zip:Zone.Identifier:$DATA
docs\manual.pdf:Zone.Identifier:$DATA
```

> [!WARNING]
> 代替データストリームの削除は元に戻せません。また、読み取り専用属性が付与されているファイルや他プロセスが使用中のファイルでは削除に失敗する場合があります。

### 終了コード

| コード | 意味 |
|---|---|
| `0` | 正常終了（エラーなし） |
| `1` | 引数不正、対象ディレクトリが存在しない／ディレクトリではない、非 Windows 環境での実行、または処理中に1件以上のエラーが発生 |

## テスト・静的解析

プラットフォーム非依存の走査・判定ロジックはモックバックエンドを用いたユニットテストで検証できます。

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

> [!NOTE]
> Win32 API（`FindFirstStreamW` / `FindNextStreamW` / `DeleteFileW`）を用いた実機動作の確認は Windows 環境で行う必要があります。

## ドキュメント

- [設計書 (SPEC-01)](docs/SPEC-01.md)
- [実装・検証結果 (RESULT-01)](docs/RESULT-01.md)
