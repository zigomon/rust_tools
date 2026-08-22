use clap::Parser;
use serde::Deserialize;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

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

#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    #[serde(default = "default_extensions")]
    pub extensions: Vec<String>,
}

fn default_extensions() -> Vec<String> {
    vec![".cs".to_string(), ".txt".to_string()]
}

impl Default for Config {
    fn default() -> Self {
        Self {
            extensions: default_extensions(),
        }
    }
}

pub fn load_config(config_path: Option<&Path>) -> Config {
    let path = config_path.unwrap_or_else(|| Path::new("config.json"));
    if path.exists() {
        match fs::read_to_string(path) {
            Ok(content) => match serde_json::from_str::<Config>(&content) {
                Ok(config) => config,
                Err(err) => {
                    eprintln!(
                        "Warning: Failed to parse {:?}: {}. Using default config.",
                        path, err
                    );
                    Config::default()
                }
            },
            Err(err) => {
                eprintln!(
                    "Warning: Failed to read {:?}: {}. Using default config.",
                    path, err
                );
                Config::default()
            }
        }
    } else {
        Config::default()
    }
}

pub fn is_target_extension(path: &Path, config: &Config) -> bool {
    let file_ext = match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => ext.to_lowercase(),
        None => return false,
    };

    config.extensions.iter().any(|ext| {
        let normalized = ext.trim_start_matches('.').to_lowercase();
        normalized == file_ext
    })
}

pub fn convert_lf_to_crlf(data: &[u8]) -> (Vec<u8>, usize) {
    let mut result = Vec::with_capacity(data.len() + 128);
    let mut converted_count = 0;

    for i in 0..data.len() {
        if data[i] == b'\n' && (i == 0 || data[i - 1] != b'\r') {
            result.push(b'\r');
            converted_count += 1;
        }
        result.push(data[i]);
    }

    (result, converted_count)
}

pub fn process_file(path: &Path) -> io::Result<Option<String>> {
    let content = fs::read(path)?;
    let (converted, count) = convert_lf_to_crlf(&content);

    let display_path = path.display();
    if count > 0 {
        fs::write(path, converted)?;
        Ok(Some(format!(
            "{} : {}行を変換しました。",
            display_path, count
        )))
    } else {
        Ok(Some(format!("{} : 変更なし。", display_path)))
    }
}

pub fn collect_files(target: &Path, recursive: bool, config: &Config) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();

    if target.is_file() {
        if is_target_extension(target, config) {
            files.push(target.to_path_buf());
        }
    } else if target.is_dir() {
        let max_depth = if recursive { usize::MAX } else { 1 };
        for entry in WalkDir::new(target)
            .min_depth(1)
            .max_depth(max_depth)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let path = entry.path();
            if path.is_file() && is_target_extension(path, config) {
                files.push(path.to_path_buf());
            }
        }
    }

    // Sort for deterministic processing order
    files.sort();
    Ok(files)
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

    #[test]
    fn test_convert_single_lf() {
        let data = b"hello\nworld\n";
        let (converted, count) = convert_lf_to_crlf(data);
        assert_eq!(converted, b"hello\r\nworld\r\n");
        assert_eq!(count, 2);
    }

    #[test]
    fn test_convert_mixed_crlf_and_lf() {
        let data = b"line1\r\nline2\nline3\r\n";
        let (converted, count) = convert_lf_to_crlf(data);
        assert_eq!(converted, b"line1\r\nline2\r\nline3\r\n");
        assert_eq!(count, 1);
    }

    #[test]
    fn test_already_crlf() {
        let data = b"line1\r\nline2\r\n";
        let (converted, count) = convert_lf_to_crlf(data);
        assert_eq!(converted, b"line1\r\nline2\r\n");
        assert_eq!(count, 0);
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
