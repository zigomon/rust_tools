use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::timestamp::TimestampRandomizer;

/// 対象ルート (`Target Root`) の検証エラー種別
#[derive(Debug, PartialEq, Eq)]
pub enum TargetRootError {
    /// 指定されたパスが存在しない、またはメタデータ取得に失敗した場合
    Inaccessible { path: PathBuf, reason: String },
    /// 指定されたパスがディレクトリではない（ファイルやシンボリックリンクである）場合
    NotADirectory { path: PathBuf },
}

/// 走査およびタイムスタンプ変更の実行サマリ
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RunSummary {
    /// タイムスタンプ変更に成功した対象エントリ数（ファイル＋サブディレクトリ）
    pub updated: usize,
    /// シンボリックリンクまたはエラーによりスキップしたエントリ数
    pub skipped: usize,
}

/// 対象ルート `root` を検証したうえで配下を再帰的に走査し、全対象エントリのタイムスタンプを更新する。
/// `root` 自身のタイムスタンプは変更しない。
/// スキップしたエントリの警告は `warn_writer` へ出力される。
pub fn process_target_root(
    root: &Path,
    base_time: SystemTime,
    warn_writer: &mut dyn Write,
) -> Result<RunSummary, TargetRootError> {
    let metadata = fs::symlink_metadata(root).map_err(|e| TargetRootError::Inaccessible {
        path: root.to_path_buf(),
        reason: e.to_string(),
    })?;

    if !metadata.file_type().is_dir() {
        return Err(TargetRootError::NotADirectory {
            path: root.to_path_buf(),
        });
    }

    let mut summary = RunSummary::default();
    let mut randomizer = TimestampRandomizer::new(base_time);
    walk_directory_contents(root, &mut randomizer, &mut summary, warn_writer);
    Ok(summary)
}

fn record_skip(
    summary: &mut RunSummary,
    warn_writer: &mut dyn Write,
    message: fmt::Arguments<'_>,
) {
    let _ = writeln!(warn_writer, "WARN: {message}");
    summary.skipped += 1;
}

fn walk_directory_contents(
    dir: &Path,
    randomizer: &mut TimestampRandomizer,
    summary: &mut RunSummary,
    warn_writer: &mut dyn Write,
) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) => {
            record_skip(
                summary,
                warn_writer,
                format_args!("Failed to read directory '{}': {}", dir.display(), err),
            );
            return;
        }
    };

    for entry_result in entries {
        let entry = match entry_result {
            Ok(e) => e,
            Err(err) => {
                record_skip(
                    summary,
                    warn_writer,
                    format_args!(
                        "Failed to read directory entry in '{}': {}",
                        dir.display(),
                        err
                    ),
                );
                continue;
            }
        };

        let path = entry.path();
        // DirEntry::file_type() はシンボリックリンクを辿らない
        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(err) => {
                record_skip(
                    summary,
                    warn_writer,
                    format_args!("Failed to get file type for '{}': {}", path.display(), err),
                );
                continue;
            }
        };

        // 1. シンボリックリンク（およびWindowsのジャンクション等）はスキップ
        if file_type.is_symlink() {
            record_skip(
                summary,
                warn_writer,
                format_args!("Skipped symlink '{}'", path.display()),
            );
            continue;
        }

        // 2. サブディレクトリの場合は先に中身を再帰処理（Post-order）
        if file_type.is_dir() {
            walk_directory_contents(&path, randomizer, summary, warn_writer);
        } else if !file_type.is_file() {
            // 特殊ファイル（名前付きパイプ・ソケット等）はスキップ
            record_skip(
                summary,
                warn_writer,
                format_args!("Skipped non-regular file '{}'", path.display()),
            );
            continue;
        }

        // 3. ファイル自身または（子要素処理完了後の）サブディレクトリ自身のタイムスタンプを更新
        match randomizer.apply(&path) {
            Ok(()) => {
                summary.updated += 1;
            }
            Err(err) => {
                record_skip(
                    summary,
                    warn_writer,
                    format_args!("Failed to update timestamp for '{}': {}", path.display(), err),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use filetime::FileTime;
    use std::time::{Duration, UNIX_EPOCH};
    use tempfile::tempdir;

    #[allow(deprecated)]
    fn set_fixed_timestamp(path: &Path, target_time: SystemTime) {
        let ft = FileTime::from_system_time(target_time);
        filetime::set_file_times(path, ft, ft).unwrap();
    }

    #[test]
    fn process_target_root_updates_all_entries_and_preserves_root() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let base_time = SystemTime::now();
        let past_time = base_time - Duration::from_secs(3_600);

        let file1 = root.join("file1.txt");
        let hidden = root.join(".hidden_file");
        let sub = root.join("sub");
        let file2 = sub.join("file2.txt");
        let deep = sub.join("deep");
        let file3 = deep.join("file3.txt");

        fs::create_dir_all(&deep).unwrap();
        fs::write(&file1, b"1").unwrap();
        fs::write(&hidden, b"h").unwrap();
        fs::write(&file2, b"2").unwrap();
        fs::write(&file3, b"3").unwrap();

        let targets = [&file1, &hidden, &file2, &file3, &deep, &sub];
        for p in &targets {
            set_fixed_timestamp(p, past_time);
        }
        set_fixed_timestamp(root, past_time);

        let mut warnings = Vec::new();
        let summary = process_target_root(root, base_time, &mut warnings).unwrap();

        assert_eq!(
            summary,
            RunSummary {
                updated: 6,
                skipped: 0
            }
        );
        assert!(
            warnings.is_empty(),
            "unexpected warnings: {}",
            String::from_utf8_lossy(&warnings)
        );

        let min_time = base_time - Duration::from_secs(300);
        let max_time = base_time + Duration::from_secs(300);
        for p in &targets {
            let meta = fs::metadata(p).unwrap();
            let mtime = meta.modified().unwrap();
            let atime = meta.accessed().unwrap();
            assert!(
                mtime >= min_time && mtime <= max_time,
                "mtime out of range for {:?}: {:?} not in [{:?}, {:?}]",
                p,
                mtime,
                min_time,
                max_time
            );
            assert!(
                atime >= min_time && atime <= max_time,
                "atime out of range for {:?}: {:?} not in [{:?}, {:?}]",
                p,
                atime,
                min_time,
                max_time
            );
        }

        let root_mtime = fs::metadata(root).unwrap().modified().unwrap();
        assert_eq!(
            root_mtime.duration_since(UNIX_EPOCH).unwrap().as_secs(),
            past_time.duration_since(UNIX_EPOCH).unwrap().as_secs()
        );
    }

    #[test]
    fn process_target_root_handles_empty_directory() {
        let dir = tempdir().unwrap();
        let base_time = UNIX_EPOCH + Duration::from_secs(1_700_000_000);

        let mut warnings = Vec::new();
        let summary = process_target_root(dir.path(), base_time, &mut warnings).unwrap();
        assert_eq!(
            summary,
            RunSummary {
                updated: 0,
                skipped: 0
            }
        );
        assert!(warnings.is_empty());
    }

    #[test]
    fn process_target_root_skips_readonly_file_and_continues() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let base_time = UNIX_EPOCH + Duration::from_secs(1_700_000_000);

        let normal_file = root.join("normal.txt");
        let ro_file = root.join("readonly.txt");
        fs::write(&normal_file, b"ok").unwrap();
        fs::write(&ro_file, b"ro").unwrap();

        let mut perms = fs::metadata(&ro_file).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&ro_file, perms).unwrap();

        let mut warnings = Vec::new();
        let summary = process_target_root(root, base_time, &mut warnings).unwrap();

        // 読み取り専用ファイルの変更に失敗する環境（Windows等）では skipped == 1 となる。
        // いずれの環境でもパニックせず全件処理されることを検証する。
        assert_eq!(summary.updated + summary.skipped, 2);
        assert!(summary.updated >= 1);
        if summary.skipped > 0 {
            let warn_text = String::from_utf8_lossy(&warnings);
            assert!(
                warn_text.contains("WARN: Failed to update timestamp for"),
                "expected timestamp warning, got: {warn_text}"
            );
        }

        // tempdir クリーンアップのため読み取り専用を解除
        let mut perms = fs::metadata(&ro_file).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        fs::set_permissions(&ro_file, perms).unwrap();
    }

    #[test]
    fn process_target_root_rejects_nonexistent_path() {
        let dir = tempdir().unwrap();
        let nonexistent = dir.path().join("does_not_exist");
        let base_time = UNIX_EPOCH + Duration::from_secs(1_700_000_000);

        let mut warnings = Vec::new();
        let result = process_target_root(&nonexistent, base_time, &mut warnings);
        assert!(matches!(result, Err(TargetRootError::Inaccessible { .. })));
        assert!(warnings.is_empty());
    }

    #[test]
    fn process_target_root_rejects_file_path() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("file.txt");
        fs::write(&file_path, b"data").unwrap();
        let base_time = UNIX_EPOCH + Duration::from_secs(1_700_000_000);

        let mut warnings = Vec::new();
        let result = process_target_root(&file_path, base_time, &mut warnings);
        assert_eq!(
            result,
            Err(TargetRootError::NotADirectory { path: file_path })
        );
        assert!(warnings.is_empty());
    }

    #[test]
    fn process_target_root_skips_symlink_and_emits_warning() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let target_dir = tempdir().unwrap();
        let target_file = target_dir.path().join("outside.txt");
        fs::write(&target_file, b"outside").unwrap();

        let normal_file = root.join("normal.txt");
        fs::write(&normal_file, b"ok").unwrap();

        let link_path = root.join("link_entry");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target_file, &link_path).unwrap();
        #[cfg(windows)]
        {
            if let Err(err) = std::os::windows::fs::symlink_file(&target_file, &link_path) {
                // 管理者権限や開発者モードがない環境ではジャンクションで代替する
                if err.raw_os_error() == Some(1314) {
                    let output = std::process::Command::new("cmd")
                        .args(["/C", "mklink", "/J"])
                        .arg(&link_path)
                        .arg(target_dir.path())
                        .output()
                        .unwrap();
                    if !output.status.success() {
                        // サンドボックス等でジャンクション作成も拒否される環境ではスキップする
                        return;
                    }
                } else {
                    panic!("unexpected symlink_file error: {err}");
                }
            }
        }

        let base_time = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let past_time = base_time - Duration::from_secs(3_600);
        set_fixed_timestamp(&target_file, past_time);

        let mut warnings = Vec::new();
        let summary = process_target_root(root, base_time, &mut warnings).unwrap();

        assert_eq!(
            summary,
            RunSummary {
                updated: 1,
                skipped: 1
            }
        );

        let warn_text = String::from_utf8_lossy(&warnings);
        assert!(
            warn_text.contains("WARN: Skipped symlink"),
            "expected symlink warning, got: {warn_text}"
        );
        assert!(
            warn_text.contains("link_entry"),
            "expected link path in warning, got: {warn_text}"
        );

        // リンク先の外部ファイルのタイムスタンプは変更されていないこと
        let outside_mtime = fs::metadata(&target_file).unwrap().modified().unwrap();
        assert_eq!(
            outside_mtime.duration_since(UNIX_EPOCH).unwrap().as_secs(),
            past_time.duration_since(UNIX_EPOCH).unwrap().as_secs()
        );
    }

    #[test]
    fn record_skip_writes_formatted_warning_and_increments_counter() {
        let mut summary = RunSummary::default();
        let mut warnings = Vec::new();

        record_skip(
            &mut summary,
            &mut warnings,
            format_args!("Skipped symlink '{}'", "foo/bar"),
        );

        assert_eq!(summary.skipped, 1);
        assert_eq!(summary.updated, 0);
        assert_eq!(
            String::from_utf8(warnings).unwrap(),
            "WARN: Skipped symlink 'foo/bar'\n"
        );
    }
}
