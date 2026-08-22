use serde::Deserialize;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Configuration defining target file extensions for processing.
#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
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

/// Deep module responsible for target file discovery and extension filtering.
#[derive(Debug, Clone, Default)]
pub struct FileScanner {
    config: Config,
}

impl FileScanner {
    /// Loads configuration from `config_path` (defaulting to `config.json`),
    /// falling back to the default configuration if the file does not exist or is invalid.
    pub fn load_or_default(config_path: Option<&Path>) -> Self {
        let path = config_path.unwrap_or_else(|| Path::new("config.json"));
        let config = if path.exists() {
            match fs::read_to_string(path) {
                Ok(content) => match serde_json::from_str::<Config>(&content) {
                    Ok(cfg) => cfg,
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
        };

        Self { config }
    }

    /// Creates a new `FileScanner` with the given configuration.
    pub fn from_config(config: Config) -> Self {
        Self { config }
    }

    /// Checks if a file path matches any configured extension (case-insensitively, with or without leading dot).
    fn is_target_extension(&self, path: &Path) -> bool {
        let file_ext = match path.extension().and_then(|e| e.to_str()) {
            Some(ext) => ext.to_lowercase(),
            None => return false,
        };

        self.config.extensions.iter().any(|ext| {
            let normalized = ext.trim_start_matches('.').to_lowercase();
            normalized == file_ext
        })
    }

    /// Scans the target path (file or directory) and returns matching files sorted in deterministic order.
    pub fn scan(&self, target: &Path, recursive: bool) -> io::Result<Vec<PathBuf>> {
        let mut files = Vec::new();

        if target.is_file() {
            if self.is_target_extension(target) {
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
                if path.is_file() && self.is_target_extension(path) {
                    files.push(path.to_path_buf());
                }
            }
        }

        // Sort for deterministic processing order
        files.sort();
        Ok(files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    #[test]
    fn test_scanner_extension_normalization() {
        let config = Config {
            extensions: vec![".CS".to_string(), "txt".to_string()],
        };
        let scanner = FileScanner::from_config(config);

        assert!(scanner.is_target_extension(Path::new("file.cs")));
        assert!(scanner.is_target_extension(Path::new("file.CS")));
        assert!(scanner.is_target_extension(Path::new("file.txt")));
        assert!(scanner.is_target_extension(Path::new("file.TXT")));
        assert!(!scanner.is_target_extension(Path::new("file.rs")));
        assert!(!scanner.is_target_extension(Path::new("file")));
    }

    #[test]
    fn test_scanner_single_file() {
        let temp_dir = tempfile::tempdir().unwrap();
        let valid_file = temp_dir.path().join("main.cs");
        let invalid_file = temp_dir.path().join("main.rs");
        File::create(&valid_file).unwrap();
        File::create(&invalid_file).unwrap();

        let scanner = FileScanner::default();

        let result1 = scanner.scan(&valid_file, false).unwrap();
        assert_eq!(result1, vec![valid_file]);

        let result2 = scanner.scan(&invalid_file, false).unwrap();
        assert!(result2.is_empty());
    }

    #[test]
    fn test_scanner_directory_traversal() {
        let temp_dir = tempfile::tempdir().unwrap();
        let root_txt = temp_dir.path().join("a.txt");
        let root_rs = temp_dir.path().join("b.rs");
        let sub_dir = temp_dir.path().join("sub");
        fs::create_dir(&sub_dir).unwrap();
        let sub_txt = sub_dir.join("c.txt");

        File::create(&root_txt).unwrap();
        File::create(&root_rs).unwrap();
        File::create(&sub_txt).unwrap();

        let scanner = FileScanner::default();

        // Non-recursive: only a.txt
        let non_rec = scanner.scan(temp_dir.path(), false).unwrap();
        assert_eq!(non_rec, vec![root_txt.clone()]);

        // Recursive: a.txt and c.txt
        let rec = scanner.scan(temp_dir.path(), true).unwrap();
        assert_eq!(rec, vec![root_txt, sub_txt]);
    }

    #[test]
    fn test_scanner_load_or_default_fallback() {
        let scanner = FileScanner::load_or_default(Some(Path::new("non_existent_config.json")));
        assert_eq!(scanner.config.extensions, vec![".cs", ".txt"]);
    }
}
