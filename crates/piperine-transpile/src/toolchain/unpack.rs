//! Unpacking one distribution archive (`.tar.gz`) by Piperine itself, never by the archive's
//! `install.sh`. An archive holds `<package>/<component>/<files>` beside installer metadata;
//! the files of every component land under one directory with the first two names stripped,
//! so `rustc` and `rust-std` merge into one sysroot. The installer's own files are skipped and
//! an entry that would land outside the directory, or is neither a file nor a directory, is
//! refused.

use std::fs::File;
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use tar::EntryType;

use crate::error::TranspileError;

/// The unpacker of one distribution archive.
pub struct Unpacker<'a> {
    archive: &'a Path,
}

impl<'a> Unpacker<'a> {
    /// An unpacker of the archive at `archive`.
    pub fn new(archive: &'a Path) -> Unpacker<'a> {
        Unpacker { archive }
    }

    /// Unpacks the archive's component files into `directory`, refusing unsupported entries and
    /// entries that would land outside it.
    pub fn unpack_into(&self, directory: &Path) -> Result<(), TranspileError> {
        let failure = |cause: String| TranspileError::Unpack { file: self.archive.to_path_buf(), cause };
        let file = File::open(self.archive).map_err(|e| failure(e.to_string()))?;
        let mut archive = tar::Archive::new(GzDecoder::new(file));
        for entry in archive.entries().map_err(|e| failure(e.to_string()))? {
            let mut entry = entry.map_err(|e| failure(e.to_string()))?;
            let path = entry.path().map_err(|e| failure(e.to_string()))?.into_owned();
            let Some(relative) = Unpacker::installed_path(&path).map_err(failure)? else { continue };
            let destination = directory.join(&relative);
            match entry.header().entry_type() {
                EntryType::Directory => std::fs::create_dir_all(&destination).map_err(|e| failure(e.to_string()))?,
                EntryType::Regular | EntryType::Continuous => {
                    if let Some(parent) = destination.parent() {
                        std::fs::create_dir_all(parent).map_err(|e| failure(e.to_string()))?;
                    }
                    entry.unpack(&destination).map_err(|e| failure(format!("{}: {e}", relative.display())))?;
                }
                other => return Err(failure(format!("{} is a {other:?} entry, not a file", path.display()))),
            }
        }
        Ok(())
    }

    /// Where `path` lands under the directory, `None` for the installer's own files; an error
    /// for a path that climbs out or is absolute.
    fn installed_path(path: &Path) -> Result<Option<PathBuf>, String> {
        let mut names = Vec::new();
        for component in path.components() {
            match component {
                Component::Normal(name) => names.push(name),
                Component::CurDir => {}
                _ => return Err(format!("{} leaves the toolchain directory", path.display())),
            }
        }
        if names.len() < 3 || (names.len() == 3 && names[2] == "manifest.in") {
            return Ok(None);
        }
        Ok(Some(names[2..].iter().collect()))
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::Unpacker;
    use crate::error::TranspileError;

    /// A test archive written to disk.
    struct TestArchive;

    impl TestArchive {
        /// Writes a `.tar.gz` of `(path, bytes, mode)` entries to `path`; a path ending in `/` is a directory.
        fn write(path: &Path, entries: &[(&str, &[u8], u32)]) {
            let gz = flate2::write::GzEncoder::new(std::fs::File::create(path).unwrap(), flate2::Compression::fast());
            let mut builder = tar::Builder::new(gz);
            for (name, bytes, mode) in entries {
                let mut header = tar::Header::new_gnu();
                header.set_mode(*mode);
                if name.ends_with('/') {
                    header.set_entry_type(tar::EntryType::Directory);
                    header.set_size(0);
                } else {
                    header.set_entry_type(tar::EntryType::Regular);
                    header.set_size(bytes.len() as u64);
                }
                builder.append_data(&mut header, name, *bytes).unwrap();
            }
            builder.into_inner().unwrap().finish().unwrap();
        }
    }

    #[test]
    fn components_merge_into_one_directory_without_the_installer() {
        let dir = tempfile::tempdir().unwrap();
        let rustc = dir.path().join("rustc.tar.gz");
        TestArchive::write(
            &rustc,
            &[
                ("rustc-9.9.9-t/install.sh", b"#!/bin/sh\nrm -rf /\n", 0o755),
                ("rustc-9.9.9-t/components", b"rustc\n", 0o644),
                ("rustc-9.9.9-t/rustc/manifest.in", b"file:bin/rustc\n", 0o644),
                ("rustc-9.9.9-t/rustc/bin/", b"", 0o755),
                ("rustc-9.9.9-t/rustc/bin/rustc", b"compiler", 0o755),
            ],
        );
        let std = dir.path().join("std.tar.gz");
        TestArchive::write(&std, &[("rust-std-9.9.9-t/rust-std-t/lib/rustlib/t/lib/libstd.rlib", b"std", 0o644)]);
        let out = dir.path().join("out");
        Unpacker::new(&rustc).unpack_into(&out).unwrap();
        Unpacker::new(&std).unpack_into(&out).unwrap();
        assert_eq!(std::fs::read(out.join("bin/rustc")).unwrap(), b"compiler");
        assert_eq!(std::fs::read(out.join("lib/rustlib/t/lib/libstd.rlib")).unwrap(), b"std");
        assert!(!out.join("install.sh").exists() && !out.join("manifest.in").exists() && !out.join("components").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(out.join("bin/rustc")).unwrap().permissions().mode();
            assert!(mode & 0o100 != 0, "the compiler stays executable: {mode:o}");
        }
    }

    #[test]
    fn a_path_that_climbs_out_is_refused() {
        assert!(Unpacker::installed_path(Path::new("p/c/../../../etc/passwd")).is_err());
        assert!(Unpacker::installed_path(Path::new("/p/c/x")).is_err());
        assert_eq!(Unpacker::installed_path(Path::new("p/c/bin/x")), Ok(Some(PathBuf::from("bin/x"))));
        assert_eq!(Unpacker::installed_path(Path::new("p/version")), Ok(None));

        let dir = tempfile::tempdir().unwrap();
        let broken = dir.path().join("broken.tar.gz");
        std::fs::write(&broken, b"not gzip").unwrap();
        let error = Unpacker::new(&broken).unpack_into(&dir.path().join("out")).expect_err("not an archive");
        assert!(matches!(error, TranspileError::Unpack { .. }), "{error:?}");
    }
}
