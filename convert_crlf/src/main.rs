use clap::Parser;
use convert_crlf::{collect_files, load_config, Config, LineConverter};
use std::fs;
use std::io::{self, Write};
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

pub fn process_file(path: &Path) -> io::Result<Option<String>> {
    let stats = LineConverter::convert_file(path)?;
    let display_path = path.display();
    if stats.changed {
        Ok(Some(format!(
            "{} : {}行を変換しました。",
            display_path, stats.lines_converted
        )))
    } else {
        Ok(Some(format!("{} : 変更なし。", display_path)))
    }
}

pub fn run(cli: Cli, config: Config) -> io::Result<Vec<String>> {
    let files = collect_files(&cli.path, cli.recursive, &config)?;
    let mut outputs = Vec::new();

    for file in &files {
        match process_file(file) {
            Ok(Some(msg)) => {
                println!("{}", msg);
                outputs.push(msg);
            }
            Ok(None) => {}
            Err(err) => {
                let msg = format!("{} : エラー - {}", file.display(), err);
                eprintln!("{}", msg);
                outputs.push(msg);
            }
        }
    }

    if let Some(out_path) = cli.output {
        let mut out_file = fs::File::create(out_path)?;
        for line in &outputs {
            writeln!(out_file, "{}", line)?;
        }
    }

    Ok(outputs)
}

fn main() {
    let cli = Cli::parse();
    let config = load_config(None);

    if let Err(err) = run(cli, config) {
        eprintln!("Error: {}", err);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use convert_crlf::is_target_extension;

    #[test]
    fn test_process_file_with_converter() {
        let temp_dir = tempfile::tempdir().unwrap();
        let file_path = temp_dir.path().join("sample.txt");
        fs::write(&file_path, b"foo\nbar\n").unwrap();

        let res = process_file(&file_path).unwrap();
        assert!(res.unwrap().contains("2行を変換しました。"));
        assert_eq!(fs::read(&file_path).unwrap(), b"foo\r\nbar\r\n");

        let res2 = process_file(&file_path).unwrap();
        assert!(res2.unwrap().contains("変更なし。"));
    }

    #[test]
    fn test_is_target_extension() {
        let config = Config {
            extensions: vec![".cs".to_string(), "txt".to_string()],
        };
        assert!(is_target_extension(Path::new("test.cs"), &config));
        assert!(is_target_extension(Path::new("TEST.CS"), &config));
        assert!(is_target_extension(Path::new("doc.txt"), &config));
        assert!(is_target_extension(Path::new("DOC.TXT"), &config));
        assert!(!is_target_extension(Path::new("test.rs"), &config));
        assert!(!is_target_extension(Path::new("no_ext"), &config));
    }
}
