mod ads;

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;

fn main() {
    let mut args = env::args_os();
    let _program = args.next();

    let target = match args.next() {
        Some(arg) => PathBuf::from(arg),
        None => {
            eprintln!("Usage: remove_substream <directory>");
            process::exit(1);
        }
    };

    let meta = match fs::symlink_metadata(&target) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("Failed to access {}: {}", target.display(), e);
            process::exit(1);
        }
    };

    if meta.file_type().is_symlink() || !meta.is_dir() {
        eprintln!("Target is not a directory: {}", target.display());
        process::exit(1);
    }

    run(&target);
}

#[cfg(windows)]
fn run(target: &std::path::Path) {
    use std::io;
    let backend = ads::WinStreamBackend;
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    let summary = ads::remove_ads_recursive(target, &backend, &mut stdout, &mut stderr);
    if summary.error_count > 0 {
        process::exit(1);
    }
}

#[cfg(not(windows))]
fn run(_target: &std::path::Path) {
    eprintln!("このツールは Windows 専用です。");
    process::exit(1);
}
