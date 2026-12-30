//! The folder the compiler's own linker finds the libraries of `std` in: one entry for each name `std` asks for, a
//! link to the library this machine runs with. Nothing of the C library is copied.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::error::TranspileError;

/// The stand-ins of one target, made from the libraries a process has loaded.
#[derive(Clone, Debug)]
pub struct StandIns {
    folder: PathBuf,
    loaded: Vec<PathBuf>,
}

impl StandIns {
    /// The names `std` asks the linker for on Linux with the GNU C library, each with the file that holds it.
    const LIBRARIES: [(&'static str, &'static str); 7] = [
        ("gcc_s", "libgcc_s.so.1"),
        ("util", "libutil.so.1"),
        ("rt", "librt.so.1"),
        ("pthread", "libpthread.so.0"),
        ("m", "libm.so.6"),
        ("dl", "libdl.so.2"),
        ("c", "libc.so.6"),
    ];

    /// The names a C library may have merged into itself and ship no file for: only their entry may be an empty archive.
    const MERGED: [&'static str; 4] = ["util", "rt", "pthread", "dl"];

    /// What `/proc/self/maps` adds to the path of a library replaced since it was loaded.
    const REPLACED: &'static str = " (deleted)";

    /// An archive with no member.
    const EMPTY_ARCHIVE: &'static str = "!<arch>\n";

    /// The stand-ins in `folder` of the libraries at `loaded`.
    pub fn new(folder: PathBuf, loaded: Vec<PathBuf>) -> StandIns {
        StandIns { folder, loaded }
    }

    /// The stand-ins in `folder` of the libraries this process has loaded (`/proc/self/maps`); one an upgrade of the
    /// system replaced meanwhile is looked for where it was.
    pub fn of_this_process(folder: PathBuf) -> Result<StandIns, TranspileError> {
        let maps = std::fs::read_to_string("/proc/self/maps")
            .map_err(|error| TranspileError::Cache { directory: folder.clone(), cause: format!("/proc/self/maps: {error}") })?;
        let loaded = maps.lines().filter_map(|line| line.find('/').map(|at| PathBuf::from(line[at..].trim_end_matches(StandIns::REPLACED)))).collect();
        Ok(StandIns::new(folder, loaded))
    }

    /// Makes what is not there: a folder that does not exist appears whole or not at all, and in one that does, each
    /// entry whose library is gone is made again.
    pub fn make(&self) -> Result<(), TranspileError> {
        if !self.folder.is_dir() {
            self.make_whole()?;
        }
        for (name, file) in StandIns::LIBRARIES {
            if !StandIns::sound(&self.folder, name) {
                self.place(&self.folder, name, file)?;
            }
        }
        Ok(())
    }

    /// Makes every entry beside the folder and moves them into place in one rename; another process that placed the
    /// folder first is left as it is.
    fn make_whole(&self) -> Result<(), TranspileError> {
        let staging = self.folder.with_extension(StandIns::temporary());
        std::fs::create_dir_all(&staging).map_err(|error| self.failed(&error))?;
        let made = StandIns::LIBRARIES.iter().try_for_each(|(name, file)| self.place(&staging, name, file));
        let moved = made.and_then(|()| std::fs::rename(&staging, &self.folder).map_err(|error| self.failed(&error)));
        match moved {
            Err(error) if !self.folder.is_dir() => {
                let _ = std::fs::remove_dir_all(&staging);
                Err(error)
            }
            _ => {
                let _ = std::fs::remove_dir_all(&staging);
                Ok(())
            }
        }
    }

    /// Whether the entry of `name` in `folder` leads to a file.
    fn sound(folder: &Path, name: &str) -> bool {
        folder.join(format!("lib{name}.so")).is_file() || folder.join(format!("lib{name}.a")).is_file()
    }

    /// Places the entry of `name` in `folder`: a link to its library, else an empty archive for one of
    /// [`StandIns::MERGED`]; any other that is missing is refused by name. It is written under another name and renamed over what was there.
    fn place(&self, folder: &Path, name: &str, file: &str) -> Result<(), TranspileError> {
        let (link, archive) = (folder.join(format!("lib{name}.so")), folder.join(format!("lib{name}.a")));
        let made = folder.join(StandIns::temporary());
        let (entry, other) = match self.library(name, file) {
            Some(library) => {
                StandIns::link(&library, &made).map_err(|error| self.failed(&error))?;
                (link, archive)
            }
            None if !StandIns::MERGED.contains(&name) => {
                return Err(TranspileError::NoLinker {
                    looked_for: format!("`{file}`, which this process neither has loaded nor finds beside its C library"),
                    hint: "",
                });
            }
            None => {
                std::fs::write(&made, StandIns::EMPTY_ARCHIVE).map_err(|error| self.failed(&error))?;
                (archive, link)
            }
        };
        std::fs::rename(&made, entry).map_err(|error| self.failed(&error))?;
        match std::fs::remove_file(other) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(self.failed(&error)),
            _ => Ok(()),
        }
    }

    /// The library of `name`: the one loaded, else `file` beside the loaded C library.
    fn library(&self, name: &str, file: &str) -> Option<PathBuf> {
        let loaded = |name: &str| self.loaded.iter().find(|path| StandIns::holds(path, name) && path.is_file());
        loaded(name).cloned().or_else(|| loaded("c")?.parent().map(|beside| beside.join(file)).filter(|path| path.is_file()))
    }

    /// Whether the file at `path` is the library of `name`: `lib<name>.so…`, or the older `lib<name>-<version>.so`.
    fn holds(path: &Path, name: &str) -> bool {
        let Some(rest) = path.file_name().and_then(|file| file.to_str()).and_then(|file| file.strip_prefix("lib")) else {
            return false;
        };
        let Some(rest) = rest.strip_prefix(name) else { return false };
        rest.starts_with(".so") || rest.strip_prefix('-').is_some_and(|version| version.starts_with(|first: char| first.is_ascii_digit()))
    }

    /// A name no other process or thread uses.
    fn temporary() -> String {
        static MADE: AtomicU32 = AtomicU32::new(0);
        format!("partial-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed))
    }

    /// A link at `at` to `library`.
    #[cfg(unix)]
    fn link(library: &Path, at: &Path) -> std::io::Result<()> {
        std::os::unix::fs::symlink(library, at)
    }

    /// No stand-in is made on a system without these links: its own linker is refused there.
    #[cfg(not(unix))]
    fn link(_library: &Path, _at: &Path) -> std::io::Result<()> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    /// The error of a folder that cannot be written.
    fn failed(&self, error: &std::io::Error) -> TranspileError {
        TranspileError::Cache { directory: self.folder.clone(), cause: error.to_string() }
    }
}
