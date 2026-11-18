mod timestamp;
mod walker;

use std::env;
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::SystemTime;

use walker::TargetRootError;

/// `args`（プログラム名を除いた引数イテレータ）から対象ルートのパスを解析する。
/// 引数が2つ以上指定された場合は `None` を返す。
pub fn parse_target_root_arg<I>(args: I) -> Option<PathBuf>
where
    I: IntoIterator<Item = OsString>,
{
    let mut iter = args.into_iter();
    match (iter.next(), iter.next()) {
        (None, None) => Some(PathBuf::from(".")),
        (Some(first), None) => Some(PathBuf::from(first)),
        (Some(_), Some(_)) => None,
        (None, Some(_)) => unreachable!(),
    }
}

fn main() -> ExitCode {
    let Some(root) = parse_target_root_arg(env::args_os().skip(1)) else {
        eprintln!("ERROR: Too many arguments. Usage: timestamp [FOLDER_PATH]");
        return ExitCode::from(1);
    };

    let base_time = SystemTime::now();
    let mut stderr = io::stderr();
    let summary = match walker::process_target_root(&root, base_time, &mut stderr) {
        Ok(summary) => summary,
        Err(TargetRootError::Inaccessible { path, reason }) => {
            eprintln!(
                "ERROR: Cannot access target root '{}': {}",
                path.display(),
                reason
            );
            return ExitCode::from(1);
        }
        Err(TargetRootError::NotADirectory { path }) => {
            eprintln!(
                "ERROR: Target root '{}' is not a directory.",
                path.display()
            );
            return ExitCode::from(1);
        }
    };

    println!(
        "Completed: updated {} entries, skipped {} entries.",
        summary.updated, summary.skipped
    );

    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_target_root_arg_defaults_to_current_dir() {
        let result = parse_target_root_arg(Vec::<OsString>::new());
        assert_eq!(result, Some(PathBuf::from(".")));
    }

    #[test]
    fn parse_target_root_arg_accepts_single_path() {
        let result = parse_target_root_arg(vec![OsString::from("some/dir")]);
        assert_eq!(result, Some(PathBuf::from("some/dir")));
    }

    #[test]
    fn parse_target_root_arg_rejects_too_many_arguments() {
        let result = parse_target_root_arg(vec![OsString::from("a"), OsString::from("b")]);
        assert_eq!(result, None);
    }
}
