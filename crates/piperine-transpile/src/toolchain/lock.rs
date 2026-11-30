//! The lock file that keeps two processes from provisioning the same toolchain at once: held
//! while it lives, released when dropped (or when the process ends).

use std::fs::{File, OpenOptions};
use std::path::Path;

use crate::error::TranspileError;

/// The exclusive lock on a toolchain's lock file, held until this value is dropped.
pub struct ProvisionLock {
    file: File,
}

impl ProvisionLock {
    /// Waits for the exclusive lock on `path`, creating the file when absent.
    pub fn acquire(path: &Path) -> Result<ProvisionLock, TranspileError> {
        let failure = |cause: String| TranspileError::Toolchain { directory: path.to_path_buf(), cause };
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
            .map_err(|e| failure(e.to_string()))?;
        file.lock().map_err(|e| failure(format!("cannot lock: {e}")))?;
        Ok(ProvisionLock { file })
    }
}

impl Drop for ProvisionLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::ProvisionLock;

    #[test]
    fn a_second_holder_waits_for_the_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.lock");
        let first = ProvisionLock::acquire(&path).unwrap();
        let probe = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        assert!(probe.try_lock().is_err(), "held");
        drop(first);
        assert!(probe.try_lock().is_ok(), "released");
    }
}
