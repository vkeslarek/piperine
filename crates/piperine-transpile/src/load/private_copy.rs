//! The copy of an external library that belongs to one instance of a `"cosim"` module (Part III §8.5.18). What such a library
//! keeps outside its instances, the `static` values of a firmware, is state of the system it stands for, and two systems share
//! none. A loader gives a file its values once, however often it is opened, so an instance is given a file of its own, in a
//! directory of its own under the system's temporary one (`TMPDIR` on Unix). The mapping lives until the process ends
//! (ABI §2.1); the directory is removed with the circuit the instance is in, whether or not its run failed, and a process that
//! is killed leaves it to what clears the temporary directory. On Unix the space of a removed file that is mapped is given back
//! when the process ends: a temporary directory in memory pays for each copy in memory.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use piperine_abi::raw::RawLibrary;

use super::Loaded;

/// How many copies this process made: each stays mapped until it ends.
static MADE: AtomicU64 = AtomicU64::new(0);

/// The library of one instance: a file of its own, opened and checked.
#[derive(Debug)]
pub struct PrivateCopy {
    /// The directory of the file, removed on drop.
    directory: PathBuf,
    /// The file.
    path: PathBuf,
}

impl PrivateCopy {
    /// Copies the library `source` and opens the copy; the cause when one of the two fails.
    pub fn open(source: &Path) -> Result<(PrivateCopy, &'static RawLibrary), String> {
        let number = MADE.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!("piperine-cosim-{}-{number}", std::process::id()));
        let refused = |cause: String| {
            format!(
                "the copy for this instance {cause}. Each instance of a `cosim` module opens a copy of its library in each run, and this process keeps the {number} it opened \
                 before mapped until it ends: a sweep of very many runs takes several processes"
            )
        };
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&directory).map_err(|error| refused(format!("has no directory `{}`: {error}", directory.display())))?;
        // From here on the directory goes with `copy`, on a failure too.
        let copy = PrivateCopy { path: directory.join(source.file_name().unwrap_or_default()), directory };
        std::fs::copy(source, &copy.path).map_err(|error| refused(format!("cannot be written to `{}`: {error}", copy.path.display())))?;
        let (export, _) = Loaded::export(&copy.path).map_err(refused)?;
        let library = Loaded::checked(export()).map_err(refused)?;
        Ok((copy, library))
    }

    /// The file.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for PrivateCopy {
    /// Removes the directory. A system that keeps a mapped file from being removed leaves it to what clears the temporary one.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_that_does_not_open_names_the_cause_and_leaves_no_file() {
        // A file that is no library stands for any refusal of the loader, one for want of mappings included.
        let directory = tempfile::tempdir().expect("a directory");
        let source = directory.path().join("firmware.so");
        std::fs::write(&source, b"no library").expect("the file is written");
        let cause = PrivateCopy::open(&source).expect_err("it is no library");
        assert!(cause.contains("the copy for this instance cannot be opened: "), "{cause}");
        assert!(cause.contains("mapped until it ends: a sweep of very many runs takes several processes"), "{cause}");
        let start = cause.find("this process keeps the ").expect("the count of copies") + "this process keeps the ".len();
        let number = cause[start..].split(' ').next().expect("a number");
        let left = std::env::temp_dir().join(format!("piperine-cosim-{}-{number}", std::process::id()));
        assert!(!left.exists(), "{} is left", left.display());
    }
}
