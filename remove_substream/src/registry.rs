#![cfg_attr(not(windows), allow(dead_code))]

use std::io;
use std::path::Path;

pub const MENU_LABEL: &str = "代替ストリームの削除";

pub const CONTEXT_MENU_KEYS: [&str; 2] = [
    r"Software\Classes\Directory\shell\RemoveSubstream",
    r"Software\Classes\Directory\Background\shell\RemoveSubstream",
];

/// Abstraction over platform-specific registry operations.
pub trait RegistryBackend {
    fn create_key_and_set_values(&self, subkey: &str, values: &[(&str, &str)]) -> io::Result<()>;
    /// Deletes a registry key tree. Returns `Ok(true)` if deleted, `Ok(false)` if it did not exist.
    fn delete_tree(&self, subkey: &str) -> io::Result<bool>;
}

/// Strips Windows extended-length path prefixes (`\\?\` or `\\?\UNC\`) for shell command compatibility.
pub fn normalize_exe_path(path: &Path) -> String {
    let s = path.to_string_lossy();
    if let Some(unc) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", unc)
    } else if let Some(stripped) = s.strip_prefix(r"\\?\") {
        stripped.to_string()
    } else {
        s.into_owned()
    }
}

/// Builds the `cmd.exe /c` command line stored in the context menu `command` key.
pub fn build_menu_command(exe_path: &str) -> String {
    format!(r#"cmd.exe /c ""{}" "%V" & pause""#, exe_path)
}

/// Builds the `Icon` registry value pointing to the embedded icon resource in the executable.
pub fn build_menu_icon(exe_path: &str) -> String {
    format!("{},0", exe_path)
}

/// Registers the Explorer context menu entries under `HKEY_CURRENT_USER\Software\Classes`.
pub fn install_context_menu(exe_path: &Path, backend: &dyn RegistryBackend) -> io::Result<()> {
    let normalized = normalize_exe_path(exe_path);
    let command = build_menu_command(&normalized);
    let icon = build_menu_icon(&normalized);

    for key in CONTEXT_MENU_KEYS {
        backend.create_key_and_set_values(
            key,
            &[("", MENU_LABEL), ("Extended", ""), ("Icon", &icon)],
        )?;
        let cmd_key = format!(r"{}\command", key);
        backend.create_key_and_set_values(&cmd_key, &[("", &command)])?;
    }

    Ok(())
}

/// Removes the Explorer context menu entries under `HKEY_CURRENT_USER\Software\Classes`.
/// Returns `Ok(true)` if at least one key was deleted, or `Ok(false)` if none existed.
pub fn uninstall_context_menu(backend: &dyn RegistryBackend) -> io::Result<bool> {
    let mut removed_any = false;
    for key in CONTEXT_MENU_KEYS {
        if backend.delete_tree(key)? {
            removed_any = true;
        }
    }
    Ok(removed_any)
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

/// Windows Registry backend using Win32 APIs targeting `HKEY_CURRENT_USER`.
#[cfg(windows)]
pub struct WinRegistryBackend;

#[cfg(windows)]
struct HkeyGuard(windows_sys::Win32::System::Registry::HKEY);

#[cfg(windows)]
impl Drop for HkeyGuard {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::System::Registry::RegCloseKey(self.0);
        }
    }
}

#[cfg(windows)]
impl RegistryBackend for WinRegistryBackend {
    fn create_key_and_set_values(&self, subkey: &str, values: &[(&str, &str)]) -> io::Result<()> {
        use std::ptr;
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Registry::{
            HKEY, HKEY_CURRENT_USER, REG_SZ, RegCreateKeyW, RegSetValueExW,
        };

        let wide_subkey = to_wide_null(subkey);
        let mut hkey: HKEY = ptr::null_mut();
        let status = unsafe { RegCreateKeyW(HKEY_CURRENT_USER, wide_subkey.as_ptr(), &mut hkey) };
        if status != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
        let _guard = HkeyGuard(hkey);

        for (name, data) in values {
            let wide_name = if name.is_empty() {
                None
            } else {
                Some(to_wide_null(name))
            };
            let wide_data = to_wide_null(data);
            let byte_len = u32::try_from(wide_data.len() * std::mem::size_of::<u16>())
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Registry value too large"))?;

            let name_ptr = wide_name.as_ref().map_or(ptr::null(), |v| v.as_ptr());
            let set_status = unsafe {
                RegSetValueExW(
                    hkey,
                    name_ptr,
                    0,
                    REG_SZ,
                    wide_data.as_ptr() as *const u8,
                    byte_len,
                )
            };
            if set_status != ERROR_SUCCESS {
                return Err(io::Error::from_raw_os_error(set_status as i32));
            }
        }

        Ok(())
    }

    fn delete_tree(&self, subkey: &str) -> io::Result<bool> {
        use windows_sys::Win32::Foundation::{
            ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS,
        };
        use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};

        let wide_subkey = to_wide_null(subkey);
        let status = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide_subkey.as_ptr()) };
        match status {
            ERROR_SUCCESS => Ok(true),
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(false),
            _ => Err(io::Error::from_raw_os_error(status as i32)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct MockRegistryBackend {
        keys: RefCell<BTreeMap<String, BTreeMap<String, String>>>,
        fail_on_subkey: Option<String>,
    }

    impl RegistryBackend for MockRegistryBackend {
        fn create_key_and_set_values(
            &self,
            subkey: &str,
            values: &[(&str, &str)],
        ) -> io::Result<()> {
            if self.fail_on_subkey.as_deref() == Some(subkey) {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, "mock error"));
            }
            let mut keys = self.keys.borrow_mut();
            let entry = keys.entry(subkey.to_string()).or_default();
            for (k, v) in values {
                entry.insert((*k).to_string(), (*v).to_string());
            }
            Ok(())
        }

        fn delete_tree(&self, subkey: &str) -> io::Result<bool> {
            if self.fail_on_subkey.as_deref() == Some(subkey) {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, "mock error"));
            }
            let mut keys = self.keys.borrow_mut();
            let prefix = format!(r"{}\", subkey);
            let to_remove: Vec<String> = keys
                .keys()
                .filter(|k| *k == subkey || k.starts_with(&prefix))
                .cloned()
                .collect();
            if to_remove.is_empty() {
                return Ok(false);
            }
            for k in to_remove {
                keys.remove(&k);
            }
            Ok(true)
        }
    }

    #[test]
    fn normalize_exe_path_strips_extended_prefixes() {
        assert_eq!(
            normalize_exe_path(Path::new(r"C:\tools\remove_substream.exe")),
            r"C:\tools\remove_substream.exe"
        );
        assert_eq!(
            normalize_exe_path(Path::new(r"\\?\C:\tools\remove_substream.exe")),
            r"C:\tools\remove_substream.exe"
        );
        assert_eq!(
            normalize_exe_path(Path::new(r"\\?\UNC\server\share\remove_substream.exe")),
            r"\\server\share\remove_substream.exe"
        );
    }

    #[test]
    fn build_menu_command_quotes_exe_and_target() {
        let cmd = build_menu_command(r"C:\Program Files\remove_substream.exe");
        assert_eq!(
            cmd,
            r#"cmd.exe /c ""C:\Program Files\remove_substream.exe" "%V" & pause""#
        );
    }

    #[test]
    fn install_context_menu_registers_both_directory_and_background_keys() {
        let backend = MockRegistryBackend::default();
        let exe = Path::new(r"\\?\C:\tools\remove_substream.exe");

        install_context_menu(exe, &backend).unwrap();

        let keys = backend.keys.borrow();
        let expected_cmd = r#"cmd.exe /c ""C:\tools\remove_substream.exe" "%V" & pause""#;
        let expected_icon = r"C:\tools\remove_substream.exe,0";

        for base in CONTEXT_MENU_KEYS {
            let main_vals = keys.get(base).expect("main key should exist");
            assert_eq!(main_vals.get("").map(String::as_str), Some(MENU_LABEL));
            assert_eq!(main_vals.get("Extended").map(String::as_str), Some(""));
            assert_eq!(
                main_vals.get("Icon").map(String::as_str),
                Some(expected_icon)
            );

            let cmd_key = format!(r"{}\command", base);
            let cmd_vals = keys.get(&cmd_key).expect("command key should exist");
            assert_eq!(cmd_vals.get("").map(String::as_str), Some(expected_cmd));
        }
    }

    #[test]
    fn uninstall_context_menu_is_idempotent_and_removes_subtrees() {
        let backend = MockRegistryBackend::default();
        let exe = Path::new(r"C:\tools\remove_substream.exe");

        // Deleting before install returns Ok(false).
        assert!(!uninstall_context_menu(&backend).unwrap());

        install_context_menu(exe, &backend).unwrap();
        assert!(!backend.keys.borrow().is_empty());

        // Deleting after install removes everything and returns Ok(true).
        assert!(uninstall_context_menu(&backend).unwrap());
        assert!(backend.keys.borrow().is_empty());

        // Second uninstall is idempotent.
        assert!(!uninstall_context_menu(&backend).unwrap());
    }

    #[test]
    fn install_and_uninstall_propagate_errors() {
        let backend = MockRegistryBackend {
            fail_on_subkey: Some(CONTEXT_MENU_KEYS[0].to_string()),
            ..Default::default()
        };
        assert!(install_context_menu(Path::new(r"C:\a.exe"), &backend).is_err());
        assert!(uninstall_context_menu(&backend).is_err());
    }
}
