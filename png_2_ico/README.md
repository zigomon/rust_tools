# png_2_ico

ラスター画像を Windows 用 `.ico` アイコンファイルに変換する、Rust 製の高速で使いやすいコマンドラインツールです。

[`png2ico`](https://crates.io/crates/png2ico) と [`clap`](https://crates.io/crates/clap) をベースにしており、設定不要のデフォルト動作を重視しています。画像ファイルのパスを渡すだけで、元の画像と同じディレクトリにマルチサイズ対応の `.ico` ファイルを生成します。

## 特徴

- **多様な入力フォーマット**: PNG、JPEG、WebP、BMP、GIF、TIFF に対応。
- **実用的なデフォルト**: 元の画像と同じディレクトリに、単一の `<stem>.ico` ファイルを `windows` サイズプリセット（`16, 24, 32, 48, 64, 128, 256` px）で出力。
- **柔軟なサイズ指定**: 組み込みプリセット（`windows`、`all`、`favicon`）の選択や、カスタムサイズ（`1..=256` px）の指定が可能。
- **非正方形画像への対応**: アスペクト比の調整方法（`contain`、`cover`、`stretch`）、背景色、各辺の余白（パディング）を指定可能。
- **サイズ別出力モード**: `--per-size` を指定することで、サイズごとに `<stem>_<size>.ico` ファイルを個別出力可能。
- **安全なバッチ処理**: `--force` なしでは既存ファイルを上書きせず、複数ファイルの変換中に一部が失敗しても残りの処理を継続。

## インストール

**Rust Edition 2024** に対応した Rust ツールチェーンが必要です。

```sh
# ソースからビルド
cargo build --release

# または Cargo の bin ディレクトリに直接インストール
cargo install --path .
```

## 使い方

```sh
png_2_ico [OPTIONS] <INPUT>...
```

### 使用例

PNG を同じディレクトリにマルチサイズの Windows アイコン（`logo.ico`）として変換する:

```sh
png_2_ico logo.png
```

出力先パス、サイズ、余白、背景色を指定し、既存ファイルがあれば上書きする:

```sh
png_2_ico logo.png -o dist/app.ico -s 16,32,48 --padding 10 --background white -f
```

ファビコン用アイコンを生成する:

```sh
png_2_ico logo.png -p favicon
```

横長のバナー画像を `cover` モードでフィットさせ、サイズごとに個別の `.ico`（`banner_16.ico`、`banner_32.ico`、`banner_256.ico`）として出力する:

```sh
png_2_ico banner.jpg --fit cover -s 16,32,256 --per-size
```

複数の画像を一括変換する:

```sh
png_2_ico assets/*.png
```

> [!NOTE]
> デフォルトでは、既存の `.ico` ファイルは上書きされません。上書きを許可する場合は `-f` / `--force` を指定してください。

## オプション

| オプション | 説明 | デフォルト |
|---|---|---|
| `<INPUT>...` | 入力画像ファイルパス（1つ以上） | 必須 |
| `-o, --output <PATH>` | 出力 `.ico` ファイルパス（単一入力かつシングルレイアウト時のみ有効） | `<stem>.ico` |
| `-s, --sizes <SIZES>` | アイコンサイズ（px）。カンマ区切りまたは複数回指定（`1..=256`、`--preset` と併用不可） | — |
| `-p, --preset <PRESET>` | サイズプリセット: `windows`、`all`、または `favicon`（`--sizes` と併用不可） | `windows` |
| `--fit <FIT>` | 正方形キャンバスへのフィット方法: `contain`、`cover`、または `stretch` | `contain` |
| `--background <COLOR>` | 背景色（`#RGB`、`#RGBA`、`#RRGGBB`、`#RRGGBBAA`、`transparent`、`white`、`black`） | 透過 |
| `--padding <PERCENT>` | 各辺の余白割合（アイコンサイズに対するパーセント `0..=45`） | `0` |
| `-f, --force` | 既存の出力ファイルを上書きする | `false` |
| `--per-size` | 単一の `.ico` ではなく、サイズごとに `<stem>_<size>.ico` を出力する | `false` |
| `-h, --help` | ヘルプ情報を表示する | — |
| `-V, --version` | バージョン情報を表示する | — |

### サイズプリセット

| プリセット | サイズ (px) |
|---|---|
| `windows` | `16, 24, 32, 48, 64, 128, 256` |
| `all` | `16, 20, 24, 32, 40, 48, 64, 72, 96, 128, 256` |
| `favicon` | `16, 32, 48` |

> [!TIP]
> 互換性を確保するため、`png_2_ico` は `256` px のエントリには PNG エンコーディング、それより小さいサイズには 32-bit BMP/DIB エンコーディングを自動的に使用します。

## 終了コード

| コード | 意味 |
|---|---|
| `0` | すべての入力画像の変換が成功 |
| `1` | 1件以上の変換に失敗（ファイル未存在、デコードエラー、`--force` なしでの既存ファイル衝突など） |
| `2` | CLI 引数またはオプションの組み合わせが不正（複数入力や `--per-size` との `--output` 併用など） |

## ドキュメント

- [GLOSSARY.md](GLOSSARY.md) — プロジェクト用語集
- [docs/DESIGN.md](docs/DESIGN.md) — 詳細設計書
- [docs/adr/0001-default-single-layout-and-windows-preset.md](docs/adr/0001-default-single-layout-and-windows-preset.md) — デフォルトのレイアウトとプリセットに関する ADR
