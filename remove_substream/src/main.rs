mod ads;
mod registry;

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::process;

#[derive(Debug, PartialEq, Eq)]
enum Action {
    Help,
    Install,
    Uninstall,
    RemoveAds(PathBuf),
}

fn print_usage(out: &mut dyn std::io::Write) {
    let _ = writeln!(
        out,
        "Usage:\n  remove_substream <directory>\n  remove_substream --install\n  remove_substream --uninstall\n  remove_substream --help"
    );
}

fn parse_args<I>(mut args: I) -> Result<Action, String>
where
    I: Iterator<Item = OsString>,
{
    let _program = args.next();
    let first = match args.next() {
        Some(arg) => arg,
        None => return Err("Missing argument".to_string()),
    };

    let rest_count = args.count();
    match first.to_str() {
        Some("--help") | Some("-h") => {
            if rest_count > 0 {
                return Err("Unexpected extra arguments for --help".to_string());
            }
            Ok(Action::Help)
        }
        Some("--install") => {
            if rest_count > 0 {
                return Err("Unexpected extra arguments for --install".to_string());
            }
            Ok(Action::Install)
        }
        Some("--uninstall") => {
            if rest_count > 0 {
                return Err("Unexpected extra arguments for --uninstall".to_string());
            }
            Ok(Action::Uninstall)
        }
        _ => {
            if rest_count > 0 {
                return Err("Too many arguments".to_string());
            }
            Ok(Action::RemoveAds(PathBuf::from(first)))
        }
    }
}

fn main() {
    let action = match parse_args(env::args_os()) {
        Ok(a) => a,
        Err(msg) => {
            eprintln!("{}", msg);
            print_usage(&mut std::io::stderr().lock());
            process::exit(1);
        }
    };

    match action {
        Action::Help => {
            print_usage(&mut std::io::stdout().lock());
        }
        Action::Install => run_install(),
        Action::Uninstall => run_uninstall(),
        Action::RemoveAds(target) => {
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
    }
}

#[cfg(windows)]
fn run_install() {
    let exe_path = match env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Failed to get current executable path: {}", e);
            process::exit(1);
        }
    };

    if let Err(e) = registry::install_context_menu(&exe_path, &registry::WinRegistryBackend) {
        eprintln!("Failed to install context menu: {}", e);
        process::exit(1);
    }
    println!(
        "Context menu installed for {}",
        registry::normalize_exe_path(&exe_path)
    );
}

#[cfg(not(windows))]
fn run_install() {
    eprintln!("このツールは Windows 専用です。");
    process::exit(1);
}

#[cfg(windows)]
fn run_uninstall() {
    match registry::uninstall_context_menu(&registry::WinRegistryBackend) {
        Ok(true) => println!("Context menu uninstalled."),
        Ok(false) => println!("Context menu is not registered."),
        Err(e) => {
            eprintln!("Failed to uninstall context menu: {}", e);
            process::exit(1);
        }
    }
}

#[cfg(not(windows))]
fn run_uninstall() {
    eprintln!("このツールは Windows 専用です。");
    process::exit(1);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn to_os_args(items: &[&str]) -> impl Iterator<Item = OsString> {
        items.iter().map(OsString::from).collect::<Vec<_>>().into_iter()
    }

    #[test]
    fn parse_args_recognizes_flags_and_directory() {
        assert_eq!(
            parse_args(to_os_args(&["prog", "--install"])),
            Ok(Action::Install)
        );
        assert_eq!(
            parse_args(to_os_args(&["prog", "--uninstall"])),
            Ok(Action::Uninstall)
        );
        assert_eq!(
            parse_args(to_os_args(&["prog", "--help"])),
            Ok(Action::Help)
        );
        assert_eq!(
            parse_args(to_os_args(&["prog", "-h"])),
            Ok(Action::Help)
        );
        assert_eq!(
            parse_args(to_os_args(&["prog", r"C:\Downloads"])),
            Ok(Action::RemoveAds(PathBuf::from(r"C:\Downloads")))
        );
    }

    #[test]
    fn parse_args_rejects_missing_or_extra_arguments() {
        assert!(parse_args(to_os_args(&["prog"])).is_err());
        assert!(parse_args(to_os_args(&["prog", "--install", "extra"])).is_err());
        assert!(parse_args(to_os_args(&["prog", "--uninstall", "extra"])).is_err());
        assert!(parse_args(to_os_args(&["prog", "--help", "extra"])).is_err());
        assert!(parse_args(to_os_args(&["prog", r"C:\a", r"C:\b"])).is_err());
    }
}
