use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

static TMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn read_to_string_with_retry(
    file_path: &Path,
    attempts: usize,
    delay: Duration,
) -> std::io::Result<String> {
    let max_attempts = attempts.max(1);
    let mut last_err = None;

    for attempt in 0..max_attempts {
        match fs::read_to_string(file_path) {
            Ok(content) => return Ok(content),
            Err(err) => {
                let non_retryable = matches!(
                    err.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidData
                );
                if non_retryable || attempt + 1 >= max_attempts {
                    return Err(err);
                }
                last_err = Some(err);
                std::thread::sleep(delay);
            }
        }
    }

    Err(last_err.unwrap_or_else(|| std::io::Error::other("read retry exhausted")))
}

pub fn backup_corrupt_file(file_path: &Path) -> Result<PathBuf> {
    let file_name = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");

    let mut backup_path = file_path.with_file_name(format!("{}.corrupt", file_name));
    if backup_path.exists() {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        backup_path = file_path.with_file_name(format!("{}.{}.corrupt", file_name, ts));
        let mut suffix = 1u32;
        while backup_path.exists() {
            backup_path =
                file_path.with_file_name(format!("{}.{}.{}.corrupt", file_name, ts, suffix));
            suffix += 1;
        }
    }

    fs::rename(file_path, &backup_path).with_context(|| {
        format!(
            "Failed to back up corrupted file {} to {}",
            file_path.display(),
            backup_path.display()
        )
    })?;

    Ok(backup_path)
}

pub(crate) fn temp_sibling_path(file_path: &Path) -> PathBuf {
    let seq = TMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file.tmp");
    file_path.with_file_name(format!(".{}.{}.{}.tmp", file_name, std::process::id(), seq))
}

pub fn write_atomic(file_path: &Path, data: &[u8]) -> Result<()> {
    if let Some(parent) = file_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create directory at {}", parent.display()))?;
    }

    let tmp_path = temp_sibling_path(file_path);

    if let Err(err) = fs::write(&tmp_path, data) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err)
            .with_context(|| format!("Failed to write temporary file at {}", tmp_path.display()));
    }

    if let Err(err) = replace_file(&tmp_path, file_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err).with_context(|| {
            format!(
                "Failed to atomically persist file at {}",
                file_path.display()
            )
        });
    }

    Ok(())
}

#[cfg(windows)]
pub(crate) fn replace_file(tmp_path: &Path, dst_path: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    let wide_src: Vec<u16> = tmp_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let wide_dst: Vec<u16> = dst_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: wide_src and wide_dst are valid null-terminated UTF-16 buffers alive for this call.
    let ok = unsafe {
        MoveFileExW(
            wide_src.as_ptr(),
            wide_dst.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
pub(crate) fn replace_file(tmp_path: &Path, dst_path: &Path) -> std::io::Result<()> {
    fs::rename(tmp_path, dst_path)
}

#[cfg(test)]
pub struct TestDir(std::path::PathBuf);

#[cfg(test)]
impl TestDir {
    pub fn new(prefix: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("scoreko-{}-{}-{}", prefix, std::process::id(), seq));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create test temp dir");
        Self(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

#[cfg(test)]
impl std::ops::Deref for TestDir {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[cfg(test)]
impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomically_creates_and_replaces_file() {
        let dir = TestDir::new("atomic-fs");
        let target = dir.path().join("state.json");

        write_atomic(&target, b"{\"v\":1}").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "{\"v\":1}");

        write_atomic(&target, b"{\"v\":2}").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "{\"v\":2}");
    }

    #[test]
    fn backs_up_corrupt_file_without_clobbering_previous_backups() {
        let dir = TestDir::new("corrupt-backup");
        let target = dir.path().join("players.json");

        fs::write(&target, b"{truncated").unwrap();
        let first_backup = backup_corrupt_file(&target).unwrap();
        assert_eq!(first_backup, dir.path().join("players.json.corrupt"));
        assert!(!target.exists());
        assert_eq!(fs::read_to_string(&first_backup).unwrap(), "{truncated");

        fs::write(&target, b"{broken-again").unwrap();
        let second_backup = backup_corrupt_file(&target).unwrap();
        assert_ne!(second_backup, first_backup);
        assert!(second_backup
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap()
            .ends_with(".corrupt"));
        assert_eq!(fs::read_to_string(&first_backup).unwrap(), "{truncated");
        assert_eq!(fs::read_to_string(&second_backup).unwrap(), "{broken-again");
    }
}
