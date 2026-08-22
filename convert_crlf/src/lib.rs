pub mod converter;

pub use converter::{ConversionStats, LineConverter};

use serde::Deserialize;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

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
