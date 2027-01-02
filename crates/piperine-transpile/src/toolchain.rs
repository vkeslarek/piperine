//! The pinned compiler Piperine downloads on first use when neither `PIPERINE_RUSTC` nor `rustc`
//! on `PATH` gives a usable one: `rustc` and `rust-std` of one release for the host target (and
//! `rust-mingw` on Windows, the import libraries and start objects a link needs), fetched from the Rust distribution server
//! or a mirror, checked against the SHA-256 written here and unpacked by Piperine itself; no
//! downloaded script is ever run.

mod fetch;
mod lock;
mod unpack;

use std::path::{Path, PathBuf};

use crate::error::TranspileError;
use crate::settings::Mirror;

use fetch::Fetcher;
use lock::ProvisionLock;
use unpack::Unpacker;

/// One archive of a toolchain: its file name on the distribution server and its SHA-256.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Component {
    /// The archive file name on the distribution server.
    pub file: String,
    /// The pinned SHA-256 of the archive.
    pub sha256: String,
}

/// A release of the compiler for one target, as the archives that make it up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toolchain {
    release: String,
    target: String,
    components: Vec<Component>,
}

impl Toolchain {
    /// The Rust release provisioned for supported hosts.
    pub const RELEASE: &'static str = "1.98.0";

    /// The SHA-256 of every archive of [`Toolchain::RELEASE`], from the release's channel
    /// manifest (`channel-rust-1.98.0.toml`): target, component, hash.
    const PINNED: &'static [(&'static str, &'static str, &'static str)] = &[
        ("x86_64-unknown-linux-gnu", "rustc", "18ed6559de1b8ea6b77474ea86992b9a507d3a3d134d9ee017d30cf3f406e3ee"),
        ("x86_64-unknown-linux-gnu", "rust-std", "8aa6405356392ce50160d1b286e86091c5e14adae3061115699c84ed4394d546"),
        ("aarch64-unknown-linux-gnu", "rustc", "b6fdb37bc08e320bd92381e13d7311837f04a98423b8a5b678a5eb5e87c978ca"),
        ("aarch64-unknown-linux-gnu", "rust-std", "a2eece726a579de1f554a2c3bcc62410226b0be55736f57c2b5430c1bc71b98f"),
        ("aarch64-apple-darwin", "rustc", "7b39cbbb11995584741b5821511b8706ab8ecab3bc7e12b11fb1ab50cab9d079"),
        ("aarch64-apple-darwin", "rust-std", "49dc82ff5b6fb033baa6e85635ed9cf07a27e5297a22314808ab4cf65a81335a"),
        ("x86_64-apple-darwin", "rustc", "a0cf817df78615a10f4d0d29dbaafd657027e1a3665be728d0f19e341c8671bb"),
        ("x86_64-apple-darwin", "rust-std", "57a2c40ea919c06c4cd9ff4fc8b26e309c00c112538ea522227251e8ccc1f931"),
        // The LLVM flavour of MinGW: none of it is GCC's, so whoever packs it hands out no GPL object code.
        ("x86_64-pc-windows-gnullvm", "rustc", "83512f35f96d874acee08d7f3a7f36063cbc4c17e19b6cf1b10391e88fad4492"),
        ("x86_64-pc-windows-gnullvm", "rust-std", "b3af25904ddbd12d60f88ebda1c335e74eaaa207b83de3236d9eeaafcf1fd53c"),
        ("x86_64-pc-windows-gnullvm", "rust-mingw", "25f854e887f1d227fd179efbfe6d7077013b913577a1b4edc28c6c1fbdb4e82a"),
    ];

    /// The toolchain of `release` for `target`, made of `components`.
    pub fn new(release: &str, target: &str, components: Vec<Component>) -> Toolchain {
        Toolchain { release: release.to_string(), target: target.to_string(), components }
    }

    /// The pinned toolchain of the target this program runs on; `None` on a host no archive
    /// is pinned for.
    pub fn host() -> Option<Toolchain> {
        Toolchain::pinned(Toolchain::host_target()?)
    }

    /// The pinned toolchain of `target`, `None` when nothing is pinned for it.
    pub fn pinned(target: &str) -> Option<Toolchain> {
        let components: Vec<Component> = Toolchain::PINNED
            .iter()
            .filter(|(pinned_target, _, _)| *pinned_target == target)
            .map(|(_, name, sha256)| Component {
                file: format!("{name}-{}-{target}.tar.gz", Toolchain::RELEASE),
                sha256: sha256.to_string(),
            })
            .collect();
        (!components.is_empty()).then(|| Toolchain::new(Toolchain::RELEASE, target, components))
    }

    /// The target whose toolchain this host downloads; `None` on a host none is pinned for.
    fn host_target() -> Option<&'static str> {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("linux", "x86_64") => Some("x86_64-unknown-linux-gnu"),
            ("linux", "aarch64") => Some("aarch64-unknown-linux-gnu"),
            ("macos", "aarch64") => Some("aarch64-apple-darwin"),
            ("macos", "x86_64") => Some("x86_64-apple-darwin"),
            ("windows", "x86_64") => Some("x86_64-pc-windows-gnullvm"),
            _ => None,
        }
    }

    /// The compiler release, e.g. `1.98.0`.
    pub fn release(&self) -> &str {
        &self.release
    }

    /// The target triple the toolchain compiles for.
    pub fn target(&self) -> &str {
        &self.target
    }

    /// The archives and hashes that make up the toolchain.
    pub fn components(&self) -> &[Component] {
        &self.components
    }

    /// The directory under `root` this toolchain is unpacked into.
    pub fn home(&self, root: &Path) -> PathBuf {
        root.join(format!("{}-{}", self.release, self.target))
    }

    /// The compiler of this toolchain once unpacked under `root`.
    pub fn rustc(&self, root: &Path) -> PathBuf {
        let program = if self.target.contains("windows") { "rustc.exe" } else { "rustc" };
        self.home(root).join("bin").join(program)
    }

    /// The compiler under `root`, downloading and unpacking the toolchain first when it is not
    /// there. One process provisions at a time (a lock file beside the toolchain); every
    /// archive is checked against its SHA-256 before it is unpacked; the toolchain appears
    /// complete or not at all (one rename), and what a failed or interrupted attempt left is
    /// removed. `passed_over` says why a compiler that is there is not used, told with the download.
    pub fn provision(&self, root: &Path, mirror: &Mirror, passed_over: Option<&str>) -> Result<PathBuf, TranspileError> {
        let home = self.home(root);
        if home.is_dir() {
            return Ok(self.rustc(root));
        }
        let failure = |cause: String| TranspileError::Toolchain { directory: root.to_path_buf(), cause };
        std::fs::create_dir_all(root).map_err(|e| failure(e.to_string()))?;
        let name = format!("{}-{}", self.release, self.target);
        let _lock = ProvisionLock::acquire(&root.join(format!("{name}.lock")))?;
        if home.is_dir() {
            return Ok(self.rustc(root));
        }
        let staging = root.join(format!("{name}.partial"));
        let downloads = root.join(format!("{name}.download"));
        let attempt = self.assemble(&staging, &downloads, mirror, passed_over);
        let _ = std::fs::remove_dir_all(&downloads);
        match attempt.and_then(|()| std::fs::rename(&staging, &home).map_err(|e| failure(e.to_string()))) {
            Ok(()) => Ok(self.rustc(root)),
            Err(error) => {
                let _ = std::fs::remove_dir_all(&staging);
                Err(error)
            }
        }
    }

    /// Downloads every component into `downloads` and unpacks it into `staging`, both emptied
    /// first, so the caller can move a complete `staging` into place.
    fn assemble(&self, staging: &Path, downloads: &Path, mirror: &Mirror, passed_over: Option<&str>) -> Result<(), TranspileError> {
        for leftover in [staging, downloads] {
            if leftover.exists() {
                std::fs::remove_dir_all(leftover)
                    .map_err(|e| TranspileError::Toolchain { directory: leftover.to_path_buf(), cause: e.to_string() })?;
            }
        }
        for dir in [staging, downloads] {
            std::fs::create_dir_all(dir).map_err(|e| TranspileError::Toolchain { directory: dir.to_path_buf(), cause: e.to_string() })?;
        }
        eprintln!(
            "piperine: Piperine needs `rustc` and none is usable{}; downloading Rust {} for {} once into {}",
            passed_over.map_or_else(String::new, |why| format!(" ({why})")),
            self.release,
            self.target,
            staging.parent().unwrap_or(staging).display()
        );
        let fetcher = Fetcher::new();
        for component in &self.components {
            let archive = downloads.join(&component.file);
            fetcher.fetch(&mirror.url_of(&component.file), &archive, &component.sha256)?;
            Unpacker::new(&archive).unpack_into(staging)?;
            let _ = std::fs::remove_file(&archive);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Toolchain;

    #[test]
    fn every_supported_host_has_a_compiler_and_its_standard_library() {
        for target in
            ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu", "aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-pc-windows-gnullvm"]
        {
            let toolchain = Toolchain::pinned(target).expect(target);
            let files: Vec<&str> = toolchain.components().iter().map(|c| c.file.as_str()).collect();
            assert!(files.contains(&format!("rustc-1.98.0-{target}.tar.gz").as_str()), "{files:?}");
            assert!(files.contains(&format!("rust-std-1.98.0-{target}.tar.gz").as_str()), "{files:?}");
            assert!(toolchain.components().iter().all(|c| c.sha256.len() == 64), "{target}");
        }
        let windows = Toolchain::pinned("x86_64-pc-windows-gnullvm").unwrap();
        assert!(windows.components().iter().any(|c| c.file.starts_with("rust-mingw-")), "the import libraries");
        assert!(windows.rustc(std::path::Path::new("/c")).ends_with("bin/rustc.exe"));
        assert!(Toolchain::pinned("riscv64gc-unknown-linux-gnu").is_none());
    }
}
