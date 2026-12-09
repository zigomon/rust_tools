#![cfg_attr(not(windows), allow(dead_code))]

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Summary of an ADS removal run.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ProcessSummary {
    pub deleted_files: usize,
    pub error_count: usize,
}

/// Abstraction over platform-specific alternate data stream operations.
pub trait StreamBackend {
    fn list_streams(&self, path: &Path) -> io::Result<Vec<String>>;
    fn delete_stream(&self, path: &Path, stream_name: &str) -> io::Result<()>;
}

/// Returns `true` if `stream_name` represents a named alternate data stream
/// rather than the default unnamed data stream (`::$DATA`).
pub fn is_alternate_data_stream(stream_name: &str) -> bool {
    if stream_name.is_empty() || !stream_name.starts_with(':') {
        return false;
    }
    !stream_name.eq_ignore_ascii_case("::$DATA")
}

/// Builds the full stream path (`<file_path><stream_name>`) for deletion.
pub fn build_stream_path(file_path: &Path, stream_name: &str) -> OsString {
    let mut full = OsString::from(file_path.as_os_str());
    full.push(stream_name);
    full
}

/// Recursively traverses `root`, deletes alternate data streams on regular files,
/// prints each deleted stream as `<relative_path><stream_name>` to `out`, and logs errors to `err`.
pub fn remove_ads_recursive(
    root: &Path,
    backend: &dyn StreamBackend,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> ProcessSummary {
    let mut summary = ProcessSummary::default();
    visit_dir(root, root, backend, out, err, &mut summary);
    summary
}

fn visit_dir(
    root: &Path,
    dir: &Path,
    backend: &dyn StreamBackend,
    out: &mut dyn Write,
    err: &mut dyn Write,
    summary: &mut ProcessSummary,
) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => {
            let _ = writeln!(err, "Failed to read directory {}: {}", dir.display(), e);
            summary.error_count += 1;
            return;
        }
    };

    for entry_res in entries {
        let entry = match entry_res {
            Ok(entry) => entry,
            Err(e) => {
                let _ = writeln!(err, "Failed to read entry in {}: {}", dir.display(), e);
                summary.error_count += 1;
                continue;
            }
        };

        let path: PathBuf = entry.path();
        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(e) => {
                let _ = writeln!(err, "Failed to get file type for {}: {}", path.display(), e);
                summary.error_count += 1;
                continue;
            }
        };

        // Do not follow symlinks or junctions/reparse points.
        if file_type.is_symlink() {
            continue;
        }

        if file_type.is_dir() {
            visit_dir(root, &path, backend, out, err, summary);
        } else if file_type.is_file() {
            process_file(root, &path, backend, out, err, summary);
        }
    }
}

fn process_file(
    root: &Path,
    path: &Path,
    backend: &dyn StreamBackend,
    out: &mut dyn Write,
    err: &mut dyn Write,
    summary: &mut ProcessSummary,
) {
    let streams = match backend.list_streams(path) {
        Ok(s) => s,
        Err(e) => {
            let _ = writeln!(err, "Failed to list streams for {}: {}", path.display(), e);
            summary.error_count += 1;
            return;
        }
    };

    let display_path = path.strip_prefix(root).unwrap_or(path);
    let mut deleted_any = false;
    for stream in streams {
        if !is_alternate_data_stream(&stream) {
            continue;
        }
        match backend.delete_stream(path, &stream) {
            Ok(()) => {
                deleted_any = true;
                if let Err(e) = writeln!(out, "{}{}", display_path.display(), stream) {
                    let _ = writeln!(
                        err,
                        "Failed to write output for {}{}: {}",
                        path.display(),
                        stream,
                        e
                    );
                    summary.error_count += 1;
                }
            }
            Err(e) => {
                let _ = writeln!(
                    err,
                    "Failed to delete stream {}{}: {}",
                    path.display(),
                    stream,
                    e
                );
                summary.error_count += 1;
            }
        }
    }

    if deleted_any {
        summary.deleted_files += 1;
    }
}

/// Converts an `OsStr` to a NUL-terminated UTF-16 buffer for Win32 wide APIs.
#[cfg(windows)]
fn to_wide_null(s: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// Windows NTFS Alternate Data Stream backend using Win32 APIs.
#[cfg(windows)]
pub struct WinStreamBackend;

#[cfg(windows)]
struct FindHandleGuard(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for FindHandleGuard {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Storage::FileSystem::FindClose(self.0);
        }
    }
}

#[cfg(windows)]
impl StreamBackend for WinStreamBackend {
    fn list_streams(&self, path: &Path) -> io::Result<Vec<String>> {
        use windows_sys::Win32::Foundation::{
            ERROR_HANDLE_EOF, GetLastError, INVALID_HANDLE_VALUE,
        };
        use windows_sys::Win32::Storage::FileSystem::{
            FindFirstStreamW, FindNextStreamW, FindStreamInfoStandard, WIN32_FIND_STREAM_DATA,
        };

        let wide_path = to_wide_null(path.as_os_str());
        let mut find_data: WIN32_FIND_STREAM_DATA = unsafe { std::mem::zeroed() };

        let handle = unsafe {
            FindFirstStreamW(
                wide_path.as_ptr(),
                FindStreamInfoStandard,
                &mut find_data as *mut WIN32_FIND_STREAM_DATA as *mut core::ffi::c_void,
                0,
            )
        };

        if handle == INVALID_HANDLE_VALUE {
            let err_code = unsafe { GetLastError() };
            if err_code == ERROR_HANDLE_EOF {
                return Ok(Vec::new());
            }
            return Err(io::Error::from_raw_os_error(err_code as i32));
        }

        let _guard = FindHandleGuard(handle);
        let mut streams = Vec::new();

        loop {
            let name_len = find_data
                .cStreamName
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(find_data.cStreamName.len());
            let name = String::from_utf16_lossy(&find_data.cStreamName[..name_len]);
            streams.push(name);

            let ok = unsafe {
                FindNextStreamW(
                    handle,
                    &mut find_data as *mut WIN32_FIND_STREAM_DATA as *mut core::ffi::c_void,
                )
            };
            if ok == 0 {
                let err_code = unsafe { GetLastError() };
                if err_code == ERROR_HANDLE_EOF {
                    break;
                }
                return Err(io::Error::from_raw_os_error(err_code as i32));
            }
        }

        Ok(streams)
    }

    fn delete_stream(&self, path: &Path, stream_name: &str) -> io::Result<()> {
        use windows_sys::Win32::Storage::FileSystem::DeleteFileW;

        let stream_path = build_stream_path(path, stream_name);
        let wide_path = to_wide_null(&stream_path);
        let ok = unsafe { DeleteFileW(wide_path.as_ptr()) };
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct MockBackend {
        streams: HashMap<PathBuf, io::Result<Vec<String>>>,
        delete_errors: HashMap<(PathBuf, String), io::ErrorKind>,
        deleted: Mutex<Vec<(PathBuf, String)>>,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                streams: HashMap::new(),
                delete_errors: HashMap::new(),
                deleted: Mutex::new(Vec::new()),
            }
        }
    }

    impl StreamBackend for MockBackend {
        fn list_streams(&self, path: &Path) -> io::Result<Vec<String>> {
            match self.streams.get(path) {
                Some(Ok(v)) => Ok(v.clone()),
                Some(Err(e)) => Err(io::Error::new(e.kind(), e.to_string())),
                None => Ok(vec!["::$DATA".to_string()]),
            }
        }

        fn delete_stream(&self, path: &Path, stream_name: &str) -> io::Result<()> {
            if let Some(kind) = self.delete_errors.get(&(path.to_path_buf(), stream_name.to_string())) {
                return Err(io::Error::new(*kind, "mock delete error"));
            }
            self.deleted
                .lock()
                .unwrap()
                .push((path.to_path_buf(), stream_name.to_string()));
            Ok(())
        }
    }

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(prefix: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "remove_substream_test_{}_{}_{}",
                prefix,
                std::process::id(),
                nanos
            ));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn test_is_alternate_data_stream() {
        assert!(!is_alternate_data_stream(""));
        assert!(!is_alternate_data_stream("::$DATA"));
        assert!(!is_alternate_data_stream("::$data"));
        assert!(!is_alternate_data_stream("Zone.Identifier:$DATA"));
        assert!(is_alternate_data_stream(":Zone.Identifier:$DATA"));
        assert!(is_alternate_data_stream(":secret:$DATA"));
    }

    #[test]
    fn test_build_stream_path() {
        let p = Path::new("folder/example.txt");
        let built = build_stream_path(p, ":Zone.Identifier:$DATA");
        assert_eq!(built, OsString::from("folder/example.txt:Zone.Identifier:$DATA"));
    }

    #[test]
    fn test_multiple_ads_on_single_file_outputs_each_stream() {
        let tmp = TempDir::new("multi_ads");
        let file = tmp.path.join("a.txt");
        fs::write(&file, b"hello").unwrap();

        let mut backend = MockBackend::new();
        backend.streams.insert(
            file.clone(),
            Ok(vec![
                "::$DATA".to_string(),
                ":Zone.Identifier:$DATA".to_string(),
                ":custom:$DATA".to_string(),
            ]),
        );

        let mut out = Vec::new();
        let mut err = Vec::new();
        let summary = remove_ads_recursive(&tmp.path, &backend, &mut out, &mut err);

        assert_eq!(summary, ProcessSummary { deleted_files: 1, error_count: 0 });
        assert!(err.is_empty());
        let out_str = String::from_utf8(out).unwrap();
        let lines: Vec<&str> = out_str.lines().collect();
        assert_eq!(
            lines,
            vec!["a.txt:Zone.Identifier:$DATA", "a.txt:custom:$DATA"]
        );

        let deleted = backend.deleted.lock().unwrap();
        assert_eq!(deleted.len(), 2);
    }

    #[test]
    fn test_default_stream_only_is_not_deleted_or_printed() {
        let tmp = TempDir::new("default_only");
        let file = tmp.path.join("clean.txt");
        fs::write(&file, b"hello").unwrap();

        let mut backend = MockBackend::new();
        backend
            .streams
            .insert(file.clone(), Ok(vec!["::$DATA".to_string()]));

        let mut out = Vec::new();
        let mut err = Vec::new();
        let summary = remove_ads_recursive(&tmp.path, &backend, &mut out, &mut err);

        assert_eq!(summary, ProcessSummary { deleted_files: 0, error_count: 0 });
        assert!(out.is_empty());
        assert!(err.is_empty());
        assert!(backend.deleted.lock().unwrap().is_empty());
    }

    #[test]
    fn test_recursive_subfolder_traversal() {
        let tmp = TempDir::new("recursive");
        let sub = tmp.path.join("sub").join("nested");
        fs::create_dir_all(&sub).unwrap();
        let file1 = tmp.path.join("root.txt");
        let file2 = sub.join("deep.txt");
        fs::write(&file1, b"1").unwrap();
        fs::write(&file2, b"2").unwrap();

        let mut backend = MockBackend::new();
        backend.streams.insert(
            file1.clone(),
            Ok(vec!["::$DATA".to_string(), ":Zone.Identifier:$DATA".to_string()]),
        );
        backend.streams.insert(
            file2.clone(),
            Ok(vec!["::$DATA".to_string(), ":Zone.Identifier:$DATA".to_string()]),
        );

        let mut out = Vec::new();
        let mut err = Vec::new();
        let summary = remove_ads_recursive(&tmp.path, &backend, &mut out, &mut err);

        assert_eq!(summary, ProcessSummary { deleted_files: 2, error_count: 0 });
        assert!(err.is_empty());
        let out_str = String::from_utf8(out).unwrap();
        let mut lines: Vec<&str> = out_str.lines().collect();
        lines.sort();
        let expected_deep = format!(
            "{}:Zone.Identifier:$DATA",
            Path::new("sub").join("nested").join("deep.txt").display()
        );
        let mut expected = vec![
            "root.txt:Zone.Identifier:$DATA".to_string(),
            expected_deep,
        ];
        expected.sort();
        assert_eq!(lines, expected);
    }

    #[cfg(unix)]
    #[test]
    fn test_symlinks_are_skipped() {
        use std::os::unix::fs::symlink;

        let tmp = TempDir::new("symlink");
        let outside = TempDir::new("outside");
        let outside_file = outside.path.join("secret.txt");
        fs::write(&outside_file, b"secret").unwrap();

        let link_dir = tmp.path.join("link_dir");
        symlink(&outside.path, &link_dir).unwrap();

        let link_file = tmp.path.join("link_file.txt");
        symlink(&outside_file, &link_file).unwrap();

        let mut backend = MockBackend::new();
        backend.streams.insert(
            outside_file.clone(),
            Ok(vec!["::$DATA".to_string(), ":Zone.Identifier:$DATA".to_string()]),
        );
        backend.streams.insert(
            link_file.clone(),
            Ok(vec!["::$DATA".to_string(), ":Zone.Identifier:$DATA".to_string()]),
        );

        let mut out = Vec::new();
        let mut err = Vec::new();
        let summary = remove_ads_recursive(&tmp.path, &backend, &mut out, &mut err);

        assert_eq!(summary, ProcessSummary { deleted_files: 0, error_count: 0 });
        assert!(out.is_empty());
        assert!(err.is_empty());
        assert!(backend.deleted.lock().unwrap().is_empty());
    }

    #[test]
    fn test_error_on_one_file_continues_processing() {
        let tmp = TempDir::new("error_continue");
        let bad_list = tmp.path.join("bad_list.txt");
        let bad_del = tmp.path.join("bad_del.txt");
        let good = tmp.path.join("good.txt");
        fs::write(&bad_list, b"1").unwrap();
        fs::write(&bad_del, b"2").unwrap();
        fs::write(&good, b"3").unwrap();

        let mut backend = MockBackend::new();
        backend.streams.insert(
            bad_list.clone(),
            Err(io::Error::new(io::ErrorKind::PermissionDenied, "denied")),
        );
        backend.streams.insert(
            bad_del.clone(),
            Ok(vec!["::$DATA".to_string(), ":locked:$DATA".to_string()]),
        );
        backend.delete_errors.insert(
            (bad_del.clone(), ":locked:$DATA".to_string()),
            io::ErrorKind::PermissionDenied,
        );
        backend.streams.insert(
            good.clone(),
            Ok(vec!["::$DATA".to_string(), ":Zone.Identifier:$DATA".to_string()]),
        );

        let mut out = Vec::new();
        let mut err = Vec::new();
        let summary = remove_ads_recursive(&tmp.path, &backend, &mut out, &mut err);

        assert_eq!(summary, ProcessSummary { deleted_files: 1, error_count: 2 });
        let out_str = String::from_utf8(out).unwrap();
        assert_eq!(
            out_str.lines().collect::<Vec<_>>(),
            vec!["good.txt:Zone.Identifier:$DATA"]
        );
        let err_str = String::from_utf8(err).unwrap();
        assert!(err_str.contains(&tmp.path.to_string_lossy().to_string()));
        assert!(err_str.contains("bad_list.txt"));
        assert!(err_str.contains("bad_del.txt"));
    }
}
