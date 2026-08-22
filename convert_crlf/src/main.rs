use clap::Parser;
use convert_crlf::{FileOutcome, FileResult, FileScanner, LineConverter, Reporter};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Parser, Debug)]
#[command(
    name = "convert_crlf",
    about = "Convert standalone LF to CRLF",
    version
)]
pub struct Cli {
    /// Target file or directory path
    #[arg(value_name = "PATH", required = true)]
    pub path: PathBuf,

    /// Recursively search subdirectories when PATH is a directory
    #[arg(short, long)]
    pub recursive: bool,

    /// Output results to specified file
    #[arg(short, long, value_name = "FILE")]
    pub output: Option<PathBuf>,
}

pub fn process_file(path: &Path) -> FileResult {
    match LineConverter::convert_file(path) {
        Ok(stats) => {
            if stats.changed {
                FileResult::new(
                    path,
                    FileOutcome::Converted {
                        lines_converted: stats.lines_converted,
                    },
                )
            } else {
                FileResult::new(path, FileOutcome::Unchanged)
            }
        }
        Err(err) => FileResult::new(path, FileOutcome::Failed(err.to_string())),
    }
}

pub fn run(cli: Cli, scanner: FileScanner, mut reporter: Reporter) -> io::Result<Vec<FileResult>> {
    let files = scanner.scan(&cli.path, cli.recursive)?;
    let mut results = Vec::with_capacity(files.len());

    for file in &files {
        let res = process_file(file);
        reporter.report(&res)?;
        results.push(res);
    }

    Ok(results)
}

fn main() {
    let cli = Cli::parse();
    let scanner = FileScanner::load_or_default(None);
    let reporter = match Reporter::new(cli.output.as_deref()) {
        Ok(rep) => rep,
        Err(err) => {
            eprintln!("Error initializing reporter: {}", err);
            std::process::exit(1);
        }
    };

    if let Err(err) = run(cli, scanner, reporter) {
        eprintln!("Error: {}", err);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_process_file_with_converter() {
        let temp_dir = tempfile::tempdir().unwrap();
        let file_path = temp_dir.path().join("sample.txt");
        fs::write(&file_path, b"foo\nbar\n").unwrap();

        let res = process_file(&file_path);
        assert_eq!(
            res.outcome,
            FileOutcome::Converted {
                lines_converted: 2
            }
        );
        assert_eq!(fs::read(&file_path).unwrap(), b"foo\r\nbar\r\n");

        let res2 = process_file(&file_path);
        assert_eq!(res2.outcome, FileOutcome::Unchanged);
    }
}
