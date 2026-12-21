//! Atomic file replacement (write temp file in the same directory, fsync, rename).

use crate::error::{Result, StoreError};
use std::io::Write;
use std::path::{Path, PathBuf};

fn tmp_path(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_default();
    name.push(".tmp");
    path.with_file_name(name)
}

/// Atomically replace `path` with `bytes`.
///
/// The data is written to `<path>.tmp`, flushed to disk and then renamed over
/// the destination, so a crash leaves either the old or the new file, never a
/// partial one. The temp file is removed if anything fails.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir).map_err(|e| StoreError::io(dir, e))?;
    }
    let tmp = tmp_path(path);
    let result = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(StoreError::io(path, e));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_and_leaves_no_temp() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.json");
        write_atomic(&p, b"one").unwrap();
        write_atomic(&p, b"two").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"two");
        let names: Vec<_> = std::fs::read_dir(d.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 1);
    }

    #[test]
    fn failure_leaves_old_file_and_no_temp() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x");
        write_atomic(&p, b"old").unwrap();
        // Destination is a directory: rename fails.
        let dest = d.path().join("dir");
        std::fs::create_dir(&dest).unwrap();
        assert!(write_atomic(&dest, b"new").is_err());
        assert!(!tmp_path(&dest).exists());
        assert_eq!(std::fs::read(&p).unwrap(), b"old");
    }

    #[test]
    fn creates_parent_dirs() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a/b/c.toml");
        write_atomic(&p, b"x").unwrap();
        assert!(p.exists());
    }
}
