use convert_crlf::{Config, FileOutcome, FileResult, FileScanner, LineConverter, Reporter};
use std::fs;
use std::io::Cursor;
use std::process::Command;

#[test]
fn test_library_converter_stream() {
    let input = b"first\nsecond\r\nthird\n";
    let mut output = Vec::new();
    let stats = LineConverter::convert(Cursor::new(input), &mut output).unwrap();

    assert_eq!(output, b"first\r\nsecond\r\nthird\r\n");
    assert_eq!(stats.lines_converted, 2);
    assert!(stats.changed);
}

#[test]
fn test_library_converter_file_in_place() {
    let temp_dir = tempfile::tempdir().unwrap();
    let file_path = temp_dir.path().join("lib_test.txt");
    fs::write(&file_path, b"hello\nworld\n").unwrap();

    let stats = LineConverter::convert_file(&file_path).unwrap();
    assert_eq!(stats.lines_converted, 2);
    assert!(stats.changed);

    let content = fs::read(&file_path).unwrap();
    assert_eq!(content, b"hello\r\nworld\r\n");

    // Second run should report no changes
    let stats2 = LineConverter::convert_file(&file_path).unwrap();
    assert_eq!(stats2.lines_converted, 0);
    assert!(!stats2.changed);
}

#[test]
fn test_library_file_scanner() {
    let temp_dir = tempfile::tempdir().unwrap();
    let cs_file = temp_dir.path().join("code.cs");
    let txt_file = temp_dir.path().join("doc.TXT");
    let md_file = temp_dir.path().join("notes.md");
    fs::write(&cs_file, b"test").unwrap();
    fs::write(&txt_file, b"test").unwrap();
    fs::write(&md_file, b"test").unwrap();

    let scanner = FileScanner::default();
    let found = scanner.scan(temp_dir.path(), false).unwrap();

    assert_eq!(found, vec![cs_file.clone(), txt_file.clone()]);

    let custom_scanner = FileScanner::from_config(Config {
        extensions: vec![".md".to_string()],
    });
    let found_custom = custom_scanner.scan(temp_dir.path(), false).unwrap();
    assert_eq!(found_custom, vec![md_file]);
}

#[test]
fn test_library_reporter() {
    let res = FileResult::new(
        "sample.cs",
        FileOutcome::Converted {
            lines_converted: 5,
        },
    );
    let (msg, is_err) = Reporter::format_message(&res);
    assert_eq!(msg, "sample.cs : 5行を変換しました。");
    assert!(!is_err);
}

#[test]
fn test_single_file_lf_to_crlf() {
    let temp_dir = tempfile::tempdir().unwrap();
    let file_path = temp_dir.path().join("test.txt");
    fs::write(&file_path, b"hello\nworld\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_convert_crlf"))
        .arg(&file_path)
        .current_dir(temp_dir.path())
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("2行を変換しました。"));

    let content = fs::read(&file_path).unwrap();
    assert_eq!(content, b"hello\r\nworld\r\n");
}

#[test]
fn test_already_crlf_no_change() {
    let temp_dir = tempfile::tempdir().unwrap();
    let file_path = temp_dir.path().join("test.cs");
    fs::write(&file_path, b"hello\r\nworld\r\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_convert_crlf"))
        .arg(&file_path)
        .current_dir(temp_dir.path())
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("変更なし。"));

    let content = fs::read(&file_path).unwrap();
    assert_eq!(content, b"hello\r\nworld\r\n");
}

#[test]
fn test_directory_scan_non_recursive() {
    let temp_dir = tempfile::tempdir().unwrap();
    let root_file = temp_dir.path().join("root.txt");
    fs::write(&root_file, b"line1\nline2\n").unwrap();

    let sub_dir = temp_dir.path().join("subdir");
    fs::create_dir(&sub_dir).unwrap();
    let sub_file = sub_dir.join("sub.txt");
    fs::write(&sub_file, b"sub1\nsub2\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_convert_crlf"))
        .arg(temp_dir.path())
        .current_dir(temp_dir.path())
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("root.txt"));
    assert!(!stdout.contains("sub.txt"));

    assert_eq!(fs::read(&root_file).unwrap(), b"line1\r\nline2\r\n");
    assert_eq!(fs::read(&sub_file).unwrap(), b"sub1\nsub2\n");
}

#[test]
fn test_directory_scan_recursive() {
    let temp_dir = tempfile::tempdir().unwrap();
    let root_file = temp_dir.path().join("root.txt");
    fs::write(&root_file, b"line1\nline2\n").unwrap();

    let sub_dir = temp_dir.path().join("subdir");
    fs::create_dir(&sub_dir).unwrap();
    let sub_file = sub_dir.join("sub.txt");
    fs::write(&sub_file, b"sub1\nsub2\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_convert_crlf"))
        .arg(temp_dir.path())
        .arg("-r")
        .current_dir(temp_dir.path())
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("root.txt"));
    assert!(stdout.contains("sub.txt"));

    assert_eq!(fs::read(&root_file).unwrap(), b"line1\r\nline2\r\n");
    assert_eq!(fs::read(&sub_file).unwrap(), b"sub1\r\nsub2\r\n");
}

#[test]
fn test_output_file_option() {
    let temp_dir = tempfile::tempdir().unwrap();
    let file_path = temp_dir.path().join("sample.txt");
    fs::write(&file_path, b"test\n").unwrap();

    let log_file = temp_dir.path().join("output.log");

    let output = Command::new(env!("CARGO_BIN_EXE_convert_crlf"))
        .arg(&file_path)
        .arg("--output")
        .arg(&log_file)
        .current_dir(temp_dir.path())
        .output()
        .unwrap();

    assert!(output.status.success());
    let log_content = fs::read_to_string(&log_file).unwrap();
    assert!(log_content.contains("1行を変換しました。"));
}

#[test]
fn test_extension_filtering() {
    let temp_dir = tempfile::tempdir().unwrap();
    let txt_file = temp_dir.path().join("target.txt");
    let rs_file = temp_dir.path().join("ignore.rs");
    fs::write(&txt_file, b"a\nb\n").unwrap();
    fs::write(&rs_file, b"a\nb\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_convert_crlf"))
        .arg(temp_dir.path())
        .current_dir(temp_dir.path())
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("target.txt"));
    assert!(!stdout.contains("ignore.rs"));

    assert_eq!(fs::read(&txt_file).unwrap(), b"a\r\nb\r\n");
    assert_eq!(fs::read(&rs_file).unwrap(), b"a\nb\n");
}

#[test]
fn test_no_args_shows_usage() {
    let output = Command::new(env!("CARGO_BIN_EXE_convert_crlf"))
        .output()
        .unwrap();

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Usage:") || stderr.contains("Usage"));
}
