use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Detailed outcome of processing a single file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileOutcome {
    /// File was successfully converted with the specified count of converted standalone LFs.
    Converted { lines_converted: usize },
    /// File had no standalone LF characters (no changes needed).
    Unchanged,
    /// An error occurred during file reading or writing.
    Failed(String),
}

/// Structured result capturing a target file's path and its conversion outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileResult {
    pub path: PathBuf,
    pub outcome: FileOutcome,
}

impl FileResult {
    pub fn new<P: Into<PathBuf>>(path: P, outcome: FileOutcome) -> Self {
        Self {
            path: path.into(),
            outcome,
        }
    }
}

/// Deep module responsible for formatting conversion results and dispatching to console and log files.
pub struct Reporter {
    file_writer: Option<fs::File>,
}

impl Reporter {
    /// Creates a new `Reporter`, optionally opening a log file at `output_path` for simultaneous output.
    pub fn new(output_path: Option<&Path>) -> io::Result<Self> {
        let file_writer = match output_path {
            Some(p) => Some(fs::File::create(p)?),
            None => None,
        };
        Ok(Self { file_writer })
    }

    /// Formats a `FileResult` into a human-readable Japanese message string and indicates if it represents an error.
    pub fn format_message(result: &FileResult) -> (String, bool) {
        let display_path = result.path.display();
        match &result.outcome {
            FileOutcome::Converted { lines_converted } => (
                format!("{} : {}行を変換しました。", display_path, lines_converted),
                false,
            ),
            FileOutcome::Unchanged => (format!("{} : 変更なし。", display_path), false),
            FileOutcome::Failed(err) => (format!("{} : エラー - {}", display_path, err), true),
        }
    }

    /// Reports a single `FileResult` to console (stdout/stderr) and log file (if configured).
    pub fn report(&mut self, result: &FileResult) -> io::Result<()> {
        let (msg, is_error) = Self::format_message(result);

        if is_error {
            eprintln!("{}", msg);
        } else {
            println!("{}", msg);
        }

        if let Some(file) = &mut self.file_writer {
            writeln!(file, "{}", msg)?;
        }

        Ok(())
    }

    /// Reports multiple `FileResult` items sequentially.
    pub fn report_all(&mut self, results: &[FileResult]) -> io::Result<()> {
        for res in results {
            self.report(res)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_message_converted() {
        let result = FileResult::new(
            "src/test.cs",
            FileOutcome::Converted {
                lines_converted: 12,
            },
        );
        let (msg, is_error) = Reporter::format_message(&result);
        assert_eq!(msg, "src/test.cs : 12行を変換しました。");
        assert!(!is_error);
    }

    #[test]
    fn test_format_message_unchanged() {
        let result = FileResult::new("src/test.cs", FileOutcome::Unchanged);
        let (msg, is_error) = Reporter::format_message(&result);
        assert_eq!(msg, "src/test.cs : 変更なし。");
        assert!(!is_error);
    }

    #[test]
    fn test_format_message_failed() {
        let result = FileResult::new("src/test.cs", FileOutcome::Failed("Permission denied".into()));
        let (msg, is_error) = Reporter::format_message(&result);
        assert_eq!(msg, "src/test.cs : エラー - Permission denied");
        assert!(is_error);
    }

    #[test]
    fn test_reporter_file_output() {
        let temp_dir = tempfile::tempdir().unwrap();
        let log_file = temp_dir.path().join("report.log");

        let mut reporter = Reporter::new(Some(&log_file)).unwrap();
        let res1 = FileResult::new(
            "a.txt",
            FileOutcome::Converted {
                lines_converted: 3,
            },
        );
        let res2 = FileResult::new("b.txt", FileOutcome::Unchanged);
        reporter.report(&res1).unwrap();
        reporter.report(&res2).unwrap();

        drop(reporter); // Close file

        let content = fs::read_to_string(&log_file).unwrap();
        assert!(content.contains("a.txt : 3行を変換しました。"));
        assert!(content.contains("b.txt : 変更なし。"));
    }
}
