# `png_2_ico` 詳細設計書

本ドキュメントは、`docs/要望.md` に基づき、ラスター画像を Windows 用 `.ico` ファイルへ変換する Rust製 CLI ツール `png_2_ico` の詳細設計を定義する。
用語の定義は [GLOSSARY.md](../GLOSSARY.md)、デフォルト挙動の設計判断は [ADR-0001](./adr/0001-default-single-layout-and-windows-preset.md) を参照。

---

## 1. 機能概要・要件定義

### 1.1 目的
コマンドライン引数で画像ファイルパスを指定し、`png2ico` クレート（v1.0.9）を用いてマルチサイズ対応の `.ico` ファイルへ変換・保存するシンプルな CLI ツールを提供する。高機能さよりも「引数にファイルパスを渡すだけで直感的に使えること」を優先する。

### 1.2 実装スコープ

#### 対応すること（In Scope）
- 1つ以上の **Source Image**（PNG, JPEG, WebP, BMP, GIF, TIFF）を入力引数として受け付ける。
- デフォルト（**Single Layout**）で、入力ファイルと同じディレクトリに `<元のファイル名(stem)>.ico` を生成する。
  - 例: `assets/logo.png` → `assets/logo.ico`
  - 例: `assets/photo.jpg` → `assets/photo.ico`
- 使いやすさ重視で厳選した CLI オプションの提供:
  - `-o, --output <PATH>`: 出力ファイルパス明示指定（単一入力かつ Single Layout 時のみ）
  - `-s, --sizes <SIZES>`: カンマ区切りまたは複数回のサイズ指定（`1..=256`）
  - `-p, --preset <windows|all|favicon>`: **Size Preset** 指定（デフォルト: `windows`）
  - `--fit <contain|cover|stretch>`: **Fit Mode** 指定（デフォルト: `contain`）
  - `--background <COLOR>`: 背景色指定（デフォルト: 透過）
  - `--padding <PERCENT>`: 各辺の余白割合 `0.0..=45.0`（デフォルト: `0.0`）
  - `-f, --force`: 既存出力ファイルの上書き許可（デフォルト: 上書き禁止）
  - `--per-size`: **Per-Size Layout**（`<stem>_<size>.ico`）への切り替え
- 複数入力ファイル指定時、1件が失敗しても残りのファイル処理を継続し、最終的に失敗があれば終了コード `1` を返すバッチ処理挙動。

#### 対応しないこと（Out of Scope）
- ICO 内部エンコーディング切り替え（`--encoding`）: 最も互換性の高い `Encoding::Auto`（256px は PNG、それ以外は 32-bit BMP/DIB）で固定する。
- アップスケール制御（`--no-upscale`）: `allow_upscale: true` 固定。
- `--dry-run`、`-d, --out-dir`、glob 文字列展開やディレクトリ再帰探索（シェルのパス展開に委ねる）。
- `favicon` パッケージ一式生成（`site.webmanifest` 等）、`inspect` サブコマンド、シェル補完生成（`completions`）、ログ詳細度切り替え（`-v`, `-q`）。

### 1.3 想定ユースケース・シーケンス

1. **基本変換（デフォルト）**
   ```text
   $ png_2_ico logo.png
   wrote logo.ico (16, 24, 32, 48, 64, 128, 256 px, 45123 bytes)
   ```
2. **出力先・サイズ・余白・背景を指定した変換**
   ```text
   $ png_2_ico logo.png -o dist/app.ico -s 16,32,48 --padding 10 --background white -f
   wrote dist/app.ico (16, 32, 48 px, 12840 bytes)
   ```
3. **複数ファイルの一括変換（一部エラーあり）**
   ```text
   $ png_2_ico a.png missing.png b.jpg
   wrote a.ico (16, 24, 32, 48, 64, 128, 256 px, 41200 bytes)
   error: missing.png: file not found: missing.png
   wrote b.ico (16, 24, 32, 48, 64, 128, 256 px, 38900 bytes)
   # 終了コード: 1
   ```

```mermaid
sequenceDiagram
    actor User
    participant CLI as main / cli (clap)
    participant App as converter::run
    participant Crate as png2ico::convert_file
    participant FS as FileSystem

    User->>CLI: png_2_ico <inputs...> [options]
    CLI->>CLI: 引数パース・排他/範囲バリデーション
    alt CLIバリデーション失敗
        CLI-->>User: stderr にエラー表示 / ExitCode(2)
    end
    CLI->>App: Config を渡して実行
    loop 各 input パス
        App->>Crate: convert_file(input, &options, &plan)
        Crate->>FS: 画像読み込み (load_image)
        Crate->>Crate: リサイズ & ICOエンコード
        Crate->>FS: アトミック書き込み (tmp -> rename)
        alt 成功
            Crate-->>App: Ok(Vec<Written>)
            App-->>User: stdout に "wrote <path> (...)"
        else 失敗
            Crate-->>App: Err(png2ico::Error)
            App-->>User: stderr に "error: <input>: <reason>"
        end
    end
    App-->>User: 全件成功なら ExitCode(0)、1件でも失敗なら ExitCode(1)
```

---

## 2. アーキテクチャ・設計方針

### 2.1 既存リポジトリ調査結果
- `Cargo.toml`: `edition = "2024"`、`png2ico = "1.0.9"` のみ依存。
- `src/main.rs`: `Hello, world!` のみの初期状態。DB スキーマ、共通ログ基盤、既存ドメインコードは存在しない。
- したがって、標準ライブラリ + `clap`（`derive`）+ `png2ico` によるシンプルかつテスト容易な構成を新規設計する。

### 2.2 モジュール構成と責務

ロジックの単体テスト容易性を確保するため、CLI 引数定義・バリデーションと変換実行ロジックを分離する。

| モジュール / ファイル | 責務 |
|---|---|
| `src/main.rs` | エントリポイント。`Cli::parse()` の呼び出し、`cli.validate()` の実行、`converter::run(&config)` の呼び出し、および `ExitCode` の返却のみを行う。 |
| `src/cli.rs` | `clap::Parser` を用いた CLI 引数構造体 `Cli`、Enum（`PresetArg`, `FitArg`）、カスタムパーサー（`parse_size`, `parse_padding`）、クロスフィールドバリデーション（`validate()`）、および `ConversionConfig` への変換を担当。 |
| `src/converter.rs` | `ConversionConfig` から `png2ico::Options` と `png2ico::Plan` を構築し、各入力パスに対して `png2ico::convert_file` を呼び出す。出力フォーマット整形（`format_written`）および標準出力/標準エラー出力への書き込み（テスト用に `Write` トレイト抽象化可能）を担当。 |

---

## 3. 詳細仕様

### 3.1 CLI インターフェース・型定義 (`src/cli.rs`)

```rust
use clap::{Parser, ValueEnum};
use png2ico::{Color, Fit, SIZES_ALL, SIZES_FAVICON, SIZES_WINDOWS};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "png_2_ico",
    version,
    about = "Convert image files (PNG, JPEG, WebP, BMP, GIF, TIFF) into .ico files.",
    arg_required_else_help = true
)]
pub struct Cli {
    /// Input image file path(s)
    #[arg(required = true, value_name = "INPUT")]
    pub inputs: Vec<PathBuf>,

    /// Output file path (only valid with a single input and without --per-size)
    #[arg(short = 'o', long = "output", value_name = "PATH")]
    pub output: Option<PathBuf>,

    /// Icon sizes in pixels, comma-separated or repeated (1..=256)
    #[arg(
        short = 's',
        long = "sizes",
        value_delimiter = ',',
        num_args = 1..,
        value_parser = parse_size,
        conflicts_with = "preset"
    )]
    pub sizes: Vec<u32>,

    /// Size preset (conflicts with --sizes)
    #[arg(short = 'p', long = "preset", value_enum, default_value_t = PresetArg::Windows)]
    pub preset: PresetArg,

    /// How to fit non-square images into a square canvas
    #[arg(long = "fit", value_enum, default_value_t = FitArg::Contain)]
    pub fit: FitArg,

    /// Background color (#RGB, #RGBA, #RRGGBB, #RRGGBBAA, transparent, white, black)
    #[arg(long = "background", value_name = "COLOR")]
    pub background: Option<Color>,

    /// Margin per side in percent of icon size (0..=45)
    #[arg(long = "padding", default_value_t = 0.0, value_parser = parse_padding)]
    pub padding: f32,

    /// Overwrite existing output files
    #[arg(short = 'f', long = "force")]
    pub force: bool,

    /// Write one <stem>_<size>.ico file per size instead of a single .ico
    #[arg(long = "per-size")]
    pub per_size: bool,
}
```

#### Enum 定義と `png2ico` 型へのマッピング

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PresetArg {
    /// 16, 24, 32, 48, 64, 128, 256
    Windows,
    /// 16, 20, 24, 32, 40, 48, 64, 72, 96, 128, 256
    All,
    /// 16, 32, 48
    Favicon,
}

impl PresetArg {
    pub fn sizes(self) -> &'static [u32] {
        match self {
            Self::Windows => SIZES_WINDOWS,
            Self::All => SIZES_ALL,
            Self::Favicon => SIZES_FAVICON,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FitArg {
    Contain,
    Cover,
    Stretch,
}

impl From<FitArg> for Fit {
    fn from(arg: FitArg) -> Self {
        match arg {
            FitArg::Contain => Fit::Contain,
            FitArg::Cover => Fit::Cover,
            FitArg::Stretch => Fit::Stretch,
        }
    }
}
```

#### 値パーサー仕様

1. `parse_size(s: &str) -> Result<u32, String>`:
   - `s.trim().parse::<u32>()` で整数パース。失敗時は `"invalid size: must be an integer between 1 and 256"` を返す。
   - 範囲チェック: `if !(1..=256).contains(&v)` の場合、`format!("invalid size {v}: must be between 1 and 256")` を返す。
2. `parse_padding(s: &str) -> Result<f32, String>`:
   - `s.trim().parse::<f32>()` で浮動小数点パース。失敗時は `"invalid padding: must be a number between 0 and 45"` を返す。
   - 有限・範囲チェック: `if !v.is_finite() || !(0.0..=45.0).contains(&v)` の場合、`format!("invalid padding {v}: must be between 0 and 45")` を返す。
3. `--background`:
   - `png2ico::Color` が `FromStr` を実装しているため、`clap` が自動的に `Color::from_str` を呼び出してパースする。

#### クロスフィールドバリデーション (`Cli::validate`)

`Cli::parse()` 後、以下の条件をチェックする:
- `if self.output.is_some() && self.inputs.len() > 1` → `Err("--output cannot be used with multiple input files")`
- `if self.output.is_some() && self.per_size` → `Err("--output cannot be used with --per-size")`

### 3.2 `png2ico::Options` / `png2ico::Plan` への変換 (`src/converter.rs`)

```rust
pub fn build_options(cli: &Cli) -> png2ico::Options {
    let sizes = if cli.sizes.is_empty() {
        cli.preset.sizes().to_vec()
    } else {
        cli.sizes.clone()
    };

    png2ico::Options {
        sizes,
        fit: cli.fit.into(),
        padding: cli.padding,
        background: cli.background,
        encoding: png2ico::Encoding::Auto,
        allow_upscale: true,
    }
}

pub fn build_plan(cli: &Cli) -> png2ico::Plan {
    let layout = if cli.per_size {
        png2ico::Layout::PerSize
    } else {
        png2ico::Layout::Single
    };

    png2ico::Plan {
        layout,
        out_dir: None,
        output: cli.output.clone(),
        force: cli.force,
        dry_run: false,
    }
}
```

### 3.3 データベース変更
本ツールはローカルファイルを扱うステートレスな CLI であり、データベースおよび永続化スキーマは使用しない（該当なし）。

### 3.4 ビジネスロジックのフロー・擬似コード

```text
function run(cli: Cli, stdout: &mut impl Write, stderr: &mut impl Write) -> ExitCode:
    if let Err(msg) = cli.validate():
        writeln!(stderr, "error: {msg}")
        return ExitCode::from(2)

    options = build_options(&cli)
    plan = build_plan(&cli)
    has_failure = false

    for input in &cli.inputs:
        match png2ico::convert_file(input, &options, &plan):
            Ok(written_list) =>
                for w in written_list:
                    sizes_str = w.sizes.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(", ")
                    writeln!(stdout, "wrote {} ({sizes_str} px, {} bytes)", w.path.display(), w.bytes)
            Err(err) =>
                has_failure = true
                writeln!(stderr, "error: {}: {err}", input.display())

    if has_failure { ExitCode::FAILURE } else { ExitCode::SUCCESS }
```

---

## 4. 影響範囲 & ファイル変更リスト

### 新規作成ファイル
- `src/cli.rs` — CLI 引数定義、オプションパーサー、バリデーションロジックおよび単体テスト。
- `src/converter.rs` — `Options` / `Plan` 構築、`convert_file` 呼び出し、出力フォーマットおよび単体テスト。

### 変更予定の既存ファイル
- `Cargo.toml` — `[dependencies]` に `clap = { version = "4", features = ["derive"] }` を追加。単体/結合テストで一時ディレクトリを使う場合は `[dev-dependencies]` に `tempfile = "3"` を追加。
- `src/main.rs` — `Hello, world!` を置き換え、`mod cli; mod converter;` を宣言して `Cli::parse()` と `converter::run(...)` を呼び出す。

---

## 5. 例外・エラーハンドリング

### 5.1 エラー分類と終了コード

| カテゴリ | 発生条件 | 出力先・メッセージ形式 | 終了コード |
|---|---|---|---|
| CLI構文・値エラー | 必須引数なし、`--sizes` と `--preset` 同時指定、`--sizes 0` / `257`、`--padding -1` / `50` / `NaN`、不正な `--background` 色 | `clap` 標準エラー出力 | `2` |
| CLI組み合わせエラー | `-o` と複数入力の併用、`-o` と `--per-size` の併用 | `stderr`: `error: <理由>` | `2` |
| 入力ファイル未存在 | 指定パスが存在しない、またはディレクトリである | `stderr`: `error: <input>: file not found: <path>` | `1` |
| 画像デコード失敗 | 非対応フォーマット、破損画像、空ファイル | `stderr`: `error: <input>: image error: ...` | `1` |
| 既存ファイル衝突 | 出力先 `.ico` が既に存在し、`--force` が未指定 | `stderr`: `error: <input>: output already exists (use --force to overwrite): <out_path>` | `1` |
| ファイルI/Oエラー | 親ディレクトリ作成不可、書き込み権限なし等 | `stderr`: `error: <input>: <path>: <io error>` | `1` |

### 5.2 エッジケースの挙動
- **重複サイズ指定（例: `-s 32,16,32`）**: `png2ico::convert_file` 内部の `normalize_sizes` により自動的にソート・重複排除（`[16, 32]`）される。
- **出力先親ディレクトリが存在しない場合（例: `-o new_dir/app.ico`）**: `png2ico::write_atomic` が `fs::create_dir_all` を実行するため自動作成される。
- **複数入力で一部のみ失敗**: 失敗した入力は `stderr` に出力しつつ、残りの入力ファイルはすべて変換を続行する。全件完了後、1件でも失敗があれば終了コード `1` を返す。
- **拡張子なしまたは `.png` 以外のファイル（例: `icon`, `photo.jpeg`）**: `png2ico::load_image` はファイル内容からフォーマットを判別するため正常に読み込まれ、出力は `<stem>.ico`（例: `icon.ico`, `photo.ico`）として保存される。

---

## 6. テスト計画 & 検証基準

### 6.1 単体テスト（Unit Test）
`cargo test` で以下を網羅する:
1. **CLI パース・バリデーション (`src/cli.rs`)**:
   - 正常系: 最小引数 `["logo.png"]` で `PresetArg::Windows`, `FitArg::Contain`, `padding == 0.0`, `force == false`, `per_size == false` になること。
   - 正常系: `-s 16,32,256`, `-p all`, `--fit cover`, `--background "#ff0000"`, `--padding 12.5`, `-f`, `--per-size` が正しくパースされること。
   - 境界値: `parse_size("1")`, `parse_size("256")` が `Ok`、`parse_size("0")`, `parse_size("257")` が `Err`。
   - 境界値: `parse_padding("0")`, `parse_padding("45")` が `Ok`、`parse_padding("-0.1")`, `parse_padding("45.1")`, `parse_padding("NaN")`, `parse_padding("inf")` が `Err`。
   - 異常系: `-s 16 -p windows`（排他違反）がパースエラーになること。
   - 異常系: `a.png b.png -o out.ico` および `a.png --per-size -o out.ico` で `Cli::validate()` が `Err` を返すこと。
2. **オプション・プラン変換 (`src/converter.rs`)**:
   - `build_options`: `--sizes` 未指定時は `preset.sizes()` が使われ、`--sizes` 指定時はその値が使われること。`encoding == Encoding::Auto`、`allow_upscale == true` であること。
   - `build_plan`: デフォルトが `Layout::Single`、`--per-size` 時は `Layout::PerSize` になること。
3. **変換実行・エラー処理 (`src/converter.rs` + `tempfile`)**:
   - 正常系: 一時ディレクトリに最小 PNG を生成し、`run()` で同ディレクトリに `<stem>.ico` が作成され、`png2ico::read_directory` で7サイズ（`windows` プリセット）格納されていること。
   - 正常系: `--per-size` 指定時に `<stem>_16.ico` 等がサイズ数分生成されること。
   - 正常系: JPEG や非正方形画像（例: 100x50）＋ `--fit cover --background white --padding 10` で正常に変換できること。
   - 異常系: 既存 `.ico` がある状態で `--force` なしなら `ExitCode::FAILURE`、`--force` ありなら上書き成功すること。
   - 異常系: 複数入力 `[valid1.png, missing.png, valid2.png]` で `valid1.ico` と `valid2.ico` の両方が生成されつつ、戻り値が `ExitCode::FAILURE` となり `stderr` に `missing.png` のエラーが出力されること。

### 6.2 結合・手動動作確認手順
実装完了後、以下を手動実行して確認する:
1. `cargo build --release` が警告なしで通ること。
2. `cargo test` が全件パスすること。
3. 実際の PNG / JPEG ファイルに対して以下を実行:
   - `./target/release/png_2_ico sample.png` → 同ディレクトリに `sample.ico` が生成される。
   - 再度同コマンド実行 → 上書きされずエラーメッセージが出て終了コード `1` になる。
   - `./target/release/png_2_ico sample.png -f` → 上書き成功する。
   - `./target/release/png_2_ico --help` → オプション一覧が分かりやすく表示される。

---

## 7. 実装ステップ（タスク一覧）

- [x] `Cargo.toml` に `clap`（`derive` feature）と `[dev-dependencies]` の `tempfile` を追加する
- [x] `src/cli.rs` を作成し、`Cli`, `PresetArg`, `FitArg`, `parse_size`, `parse_padding`, `Cli::validate` と単体テストを実装する
- [x] `src/converter.rs` を作成し、`build_options`, `build_plan`, `run` と結合寄り単体テスト（`tempfile` + `png2ico::read_directory` 検証）を実装する
- [x] `src/main.rs` を更新し、`cli` と `converter` を接続する
- [x] `cargo test` および `cargo clippy` を実行し、全テスト通過・警告ゼロを確認する
- [x] 実際の画像ファイルで手動動作確認を行う
