//! The system linker `rustc` drives on Linux and macOS. A `cdylib` cannot be linked there with
//! the compiler's bundled `rust-lld` alone (it needs the C library's link-time files, which come
//! with the system C toolchain), so the C toolchain is required and its absence is named with
//! the command that installs it. On Windows the pinned `x86_64-pc-windows-gnu` toolchain carries
//! its own linker and nothing is checked.

mod stand_ins;

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::TranspileError;
use crate::settings::Settings;
use crate::spawn_gate::SpawnGate;

pub use stand_ins::StandIns;

/// The linker a user names with `PIPERINE_LINKER`: used or refused, never passed over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkerChoice {
    /// The system's `cc`.
    Cc,
    /// The `rust-lld` the compiler carries.
    Own,
}

impl LinkerChoice {
    /// The environment variable of the choice.
    pub const SETTING: &'static str = "PIPERINE_LINKER";

    /// The choice `text` names; any other value is `TranspileError::Setting`.
    pub fn parse(text: &str) -> Result<LinkerChoice, TranspileError> {
        match text {
            "cc" => Ok(LinkerChoice::Cc),
            "own" => Ok(LinkerChoice::Own),
            _ => Err(TranspileError::Setting { name: LinkerChoice::SETTING, value: text.to_string(), valid: "`cc` or `own`" }),
        }
    }
}

/// Why a design is linked by the compiler's own linker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnLinkerReason {
    /// `PIPERINE_LINKER` is unset and no `cc` answers.
    NoCc,
    /// `PIPERINE_LINKER=own`.
    Asked,
}

impl fmt::Display for OwnLinkerReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            OwnLinkerReason::NoCc => "no `cc` on PATH",
            OwnLinkerReason::Asked => "`PIPERINE_LINKER=own`",
        })
    }
}

/// The system a design is linked for, as far as linking depends on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkerHost {
    /// `std::env::consts::OS`.
    pub operating_system: &'static str,
    /// `std::env::consts::ARCH`.
    pub architecture: &'static str,
    /// Whether the C library is GNU's.
    pub gnu: bool,
}

impl LinkerHost {
    /// The system this program runs on.
    pub fn current() -> LinkerHost {
        LinkerHost { operating_system: std::env::consts::OS, architecture: std::env::consts::ARCH, gnu: cfg!(target_env = "gnu") }
    }

    /// The target whose designs the compiler's own linker can link, or why it cannot.
    pub fn own_target(&self) -> Result<&'static str, &'static str> {
        match (self.operating_system, self.architecture, self.gnu) {
            ("linux", "x86_64", true) => Ok("x86_64-unknown-linux-gnu"),
            ("linux", "aarch64", true) => Ok("aarch64-unknown-linux-gnu"),
            ("linux", _, false) => Err("the C library of this system is not GNU's"),
            ("linux", _, true) => Err("this architecture is neither x86-64 nor AArch64"),
            ("macos", _, _) => Err("on macOS the link needs Apple's SDK (`xcode-select --install`)"),
            ("windows", _, _) => Err("on Windows the pinned compiler's own choice of linker stands"),
            _ => Err("this operating system is not Linux"),
        }
    }
}

/// Where [`Linker::locate`] looks for the system's linker, and for which system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkerSearch {
    /// The `cc` to probe.
    pub cc: PathBuf,
    /// The `xcode-select` to probe, on macOS.
    pub xcode_select: PathBuf,
    /// The system linked for.
    pub host: LinkerHost,
}

impl LinkerSearch {
    /// The search this process uses: `cc` and `xcode-select` on `PATH`, for this system.
    pub fn from_environment() -> LinkerSearch {
        LinkerSearch { cc: PathBuf::from("cc"), xcode_select: PathBuf::from("xcode-select"), host: LinkerHost::current() }
    }
}

/// What links the `cdylib`s of a build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Linker {
    /// What `rustc` drives by itself: the system's `cc`, on Windows the pinned toolchain's own.
    Cc,
    /// The `rust-lld` the compiler carries.
    Own(OwnLinker),
}

/// The compiler's own linker, found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnLinker {
    /// The `rust-lld` of the compiler's sysroot.
    pub program: PathBuf,
    /// The folder of the stand-ins for the libraries `std` asks for.
    pub stand_ins: PathBuf,
    /// Why it is used.
    pub reason: OwnLinkerReason,
}

impl Linker {
    /// Which linker a build will use, known before there is a compiler: `None` is the system's, `Some` the compiler's own
    /// with the reason. An error is a host on which neither can link (`TranspileError::NoLinker`), or `own` asked where
    /// it cannot (`TranspileError::OwnLinker`).
    pub fn expect(settings: &Settings, search: &LinkerSearch) -> Result<Option<OwnLinkerReason>, TranspileError> {
        let own = search.host.own_target();
        match settings.linker {
            Some(LinkerChoice::Own) => match own {
                Ok(_) => Ok(Some(OwnLinkerReason::Asked)),
                Err(reason) => Err(TranspileError::OwnLinker { reason: reason.to_string() }),
            },
            Some(LinkerChoice::Cc) => Linker::system(search).map(|()| None),
            None => match Linker::system(search) {
                Ok(()) => Ok(None),
                Err(_) if own.is_ok() => Ok(Some(OwnLinkerReason::NoCc)),
                Err(error) => Err(error),
            },
        }
    }

    /// The linker of a build by the compiler whose sysroot is `sysroot`, asked for only when its own is wanted.
    pub fn locate(
        settings: &Settings,
        search: &LinkerSearch,
        sysroot: impl FnOnce() -> Result<PathBuf, TranspileError>,
    ) -> Result<Linker, TranspileError> {
        let Some(reason) = Linker::expect(settings, search)? else { return Ok(Linker::Cc) };
        let target = search.host.own_target().map_err(|cause| TranspileError::OwnLinker { reason: cause.to_string() })?;
        let program = sysroot()?.join("lib/rustlib").join(target).join("bin/rust-lld");
        if !program.is_file() {
            return Err(Linker::not_carried(reason, &program));
        }
        Ok(Linker::Own(OwnLinker { program, stand_ins: settings.cache.join("linker").join(target), reason }))
    }

    /// The refusal of a compiler with no `rust-lld` at `program`.
    fn not_carried(reason: OwnLinkerReason, program: &Path) -> TranspileError {
        match reason {
            OwnLinkerReason::Asked => {
                TranspileError::OwnLinker { reason: format!("the compiler carries no `rust-lld` (looked at {})", program.display()) }
            }
            OwnLinkerReason::NoCc => TranspileError::NoLinker {
                looked_for: format!("`cc` on PATH, and `rust-lld` at {}", program.display()),
                hint: Linker::INSTALL,
                own_possible: true,
            },
        }
    }

    /// The commands that install a C toolchain on Linux.
    const INSTALL: &'static str = "sudo apt install build-essential (Debian, Ubuntu) or sudo dnf install gcc (Fedora)";

    /// `Ok` when the system's linker answers; Windows has nothing to ask.
    fn system(search: &LinkerSearch) -> Result<(), TranspileError> {
        match search.host.operating_system {
            "windows" => Ok(()),
            "macos" => Linker::succeeds(&search.xcode_select, &["-p"]).then_some(()).ok_or(TranspileError::NoLinker {
                looked_for: "the Xcode Command Line Tools (`xcode-select -p`)".to_string(),
                hint: "xcode-select --install",
                own_possible: false,
            }),
            _ => Linker::succeeds(&search.cc, &["--version"]).then_some(()).ok_or(TranspileError::NoLinker {
                looked_for: "`cc` on PATH".to_string(),
                hint: Linker::INSTALL,
                own_possible: search.host.own_target().is_ok(),
            }),
        }
    }

    /// `Ok` when this host can link what `rustc` builds; `TranspileError::NoLinker` otherwise.
    pub fn require() -> Result<(), TranspileError> {
        Linker::system(&LinkerSearch::from_environment())
    }

    /// Whether `program arguments` runs and exits with success, its output discarded.
    fn succeeds(program: &Path, arguments: &[&str]) -> bool {
        let mut command = Command::new(program);
        command.args(arguments).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        SpawnGate::spawn(&mut command).and_then(|mut child| child.wait()).is_ok_and(|status| status.success())
    }
}
