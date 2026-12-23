//! The system linker `rustc` drives on Linux and macOS. A `cdylib` cannot be linked there with
//! the compiler's bundled `rust-lld` alone (it needs the C library's link-time files, which come
//! with the system C toolchain), so the C toolchain is required and its absence is named with
//! the command that installs it. On Windows the pinned `x86_64-pc-windows-gnu` toolchain carries
//! its own linker and nothing is checked.

use std::process::{Command, Stdio};

use crate::error::TranspileError;
use crate::spawn_gate::SpawnGate;

/// The check that the host can link a `cdylib` before a compiler is used or downloaded.
pub struct Linker;

impl Linker {
    /// `Ok` when this host can link what `rustc` builds; `TranspileError::NoLinker` otherwise.
    pub fn require() -> Result<(), TranspileError> {
        match std::env::consts::OS {
            "windows" => Ok(()),
            "macos" => Linker::succeeds("xcode-select", &["-p"]).then_some(()).ok_or(TranspileError::NoLinker {
                looked_for: "the Xcode Command Line Tools (`xcode-select -p`)".to_string(),
                hint: "xcode-select --install",
            }),
            _ => Linker::succeeds("cc", &["--version"]).then_some(()).ok_or(TranspileError::NoLinker {
                looked_for: "`cc` on PATH".to_string(),
                hint: "sudo apt install build-essential (Debian, Ubuntu) or sudo dnf install gcc (Fedora)",
            }),
        }
    }

    /// Whether `program arguments` runs and exits with success, its output discarded.
    fn succeeds(program: &str, arguments: &[&str]) -> bool {
        let mut command = Command::new(program);
        command.args(arguments).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        SpawnGate::spawn(&mut command).and_then(|mut child| child.wait()).is_ok_and(|status| status.success())
    }
}
