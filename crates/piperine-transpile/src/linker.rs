//! What links the `cdylib`s of a design. On Linux and macOS `rustc` drives the system's `cc`; on Linux with the GNU C
//! library, x86-64 and AArch64, a compiler that carries `rust-lld` links with it and needs no C toolchain: the
//! link-time names `std` asks for are stand-ins that lead to the libraries the machine runs with ([`StandIns`]).
//! `PIPERINE_LINKER` chooses; unset, `cc` when it answers, else the compiler's own. On Windows a compiler for
//! `x86_64-pc-windows-gnullvm`, as the pinned one, links with the `rust-lld` and the libraries in its own folder and
//! needs nothing of the machine; any other (MSVC's) links as it does by itself.

mod stand_ins;

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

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
    /// `PIPERINE_LINKER` is unset and the `cc` there is does not answer: it exits with a failure.
    FailingCc,
    /// `PIPERINE_LINKER=own`.
    Asked,
    /// On Windows, `PIPERINE_LINKER` is unset and the compiler carries its linker.
    Carried,
}

impl OwnLinkerReason {
    /// Why a build under `settings` will be linked by the compiler's own linker, known before it starts; `None` for the
    /// system's, and where no linker is there at all, which the build then says.
    pub fn expected(settings: &Settings) -> Option<OwnLinkerReason> {
        Linker::expect(settings, &LinkerSearch::from_environment()).ok().flatten()
    }

    /// What the line that says a design is being compiled adds for `own`: nothing for the system's linker.
    pub fn note(own: Option<OwnLinkerReason>) -> String {
        own.map_or_else(String::new, |reason| format!(", linked by the compiler's own linker: {reason}"))
    }
}

impl fmt::Display for OwnLinkerReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            OwnLinkerReason::NoCc => "no `cc` on PATH",
            OwnLinkerReason::FailingCc => "the `cc` on PATH fails",
            OwnLinkerReason::Asked => "`PIPERINE_LINKER=own`",
            OwnLinkerReason::Carried => "the compiler carries it",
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
            ("windows", "x86_64", _) => Ok("x86_64-pc-windows-gnullvm"),
            ("windows", _, _) => Err("on Windows only x86-64 has a compiler that carries its linker"),
            _ => Err("this operating system is not Linux"),
        }
    }
}

/// Why a system linker did not answer.
#[derive(Clone, Debug, PartialEq, Eq)]
enum LinkerAnswer {
    /// No program of its name runs.
    Missing,
    /// It ran and failed: how it ended and the last lines it wrote.
    Failed(String),
}

impl LinkerAnswer {
    /// How many of its last lines a failure is told with.
    const LINES: usize = 5;

    /// What the program of `output`, which did not succeed, said.
    fn of(output: &std::process::Output) -> LinkerAnswer {
        let written = [&output.stderr, &output.stdout].into_iter().find(|bytes| !bytes.trim_ascii().is_empty());
        let text = written.map_or_else(Default::default, |bytes| String::from_utf8_lossy(bytes).into_owned());
        let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
        let last = &lines[lines.len().saturating_sub(LinkerAnswer::LINES)..];
        LinkerAnswer::Failed(format!("{}{}", output.status, last.iter().map(|line| format!("\n  {line}")).collect::<String>()))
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
    /// The folder of the stand-ins for the libraries `std` asks for; none on Windows, where the compiler's folder holds
    /// the libraries themselves.
    pub stand_ins: Option<PathBuf>,
    /// Why it is used.
    pub reason: OwnLinkerReason,
}

impl Linker {
    /// `Ok` when this host's system linker answers; `TranspileError::NoLinker` otherwise.
    pub fn require() -> Result<(), TranspileError> {
        Linker::system(&LinkerSearch::from_environment())
    }

    /// Which linker a build will use, known before there is a compiler: `None` is the system's, `Some` the compiler's own
    /// with the reason. An error (`TranspileError::NoLinker`) is a host on which neither can link, or `own` asked where
    /// it cannot.
    pub fn expect(settings: &Settings, search: &LinkerSearch) -> Result<Option<OwnLinkerReason>, TranspileError> {
        let own = search.host.own_target();
        match settings.linker {
            Some(LinkerChoice::Own) => match own {
                Ok(_) => Ok(Some(OwnLinkerReason::Asked)),
                Err(reason) => Err(Linker::refused(reason.to_string())),
            },
            Some(LinkerChoice::Cc) => Linker::system(search).map(|()| None),
            None => match Linker::system(search) {
                Ok(()) => Ok(None),
                Err(TranspileError::LinkerFails { .. }) if own.is_ok() => Ok(Some(OwnLinkerReason::FailingCc)),
                Err(_) if own.is_ok() => Ok(Some(OwnLinkerReason::NoCc)),
                Err(error) => Err(error),
            },
        }
    }

    /// Why the compiler's own linker is used; `None` for the system's.
    pub fn own_reason(&self) -> Option<OwnLinkerReason> {
        match self {
            Linker::Cc => None,
            Linker::Own(own) => Some(own.reason),
        }
    }

    /// The arguments that make `rustc` link a `cdylib` with this linker; none for the one it drives by itself.
    pub fn arguments(&self) -> Vec<OsString> {
        let Linker::Own(own) = self else { return Vec::new() };
        let mut program = OsString::from("linker=");
        program.push(&own.program);
        let mut words: Vec<OsString> = vec!["-C".into(), "linker-flavor=ld.lld".into(), "-C".into(), program];
        match &own.stand_ins {
            Some(stand_ins) => {
                let mut libraries = OsString::from("native=");
                libraries.push(stand_ins);
                words.extend(["-L".into(), libraries]);
            }
            // The start objects and libraries of the compiler's folder, and the unwinder within the library, which is
            // then loaded with no DLL of the compiler's on `PATH`.
            None => words.extend(["-C".into(), "link-self-contained=yes".into(), "-C".into(), "target-feature=+crt-static".into()]),
        }
        words
    }

    /// `flags` as a cache key holds them: with the linker's name when it is not the system's, so a library linked one way
    /// is never taken for the other. The system's linker adds nothing: every library cached before there was a choice
    /// was linked by it.
    pub fn key_flags(&self, flags: &[&str]) -> String {
        let flags = flags.join(" ");
        match self {
            Linker::Cc => flags,
            Linker::Own(_) => format!("{flags} linker=own"),
        }
    }

    /// The linker of a build by the compiler whose sysroot is `sysroot`, asked for only when its own is wanted.
    pub fn locate(
        settings: &Settings,
        search: &LinkerSearch,
        sysroot: impl FnOnce() -> Result<PathBuf, TranspileError>,
    ) -> Result<Linker, TranspileError> {
        Linker::settle(Linker::expect(settings, search)?, settings, search, sysroot)
    }

    /// [`Linker::locate`] once [`Linker::expect`] said what to expect.
    pub(crate) fn settle(
        expected: Option<OwnLinkerReason>,
        settings: &Settings,
        search: &LinkerSearch,
        sysroot: impl FnOnce() -> Result<PathBuf, TranspileError>,
    ) -> Result<Linker, TranspileError> {
        let windows = search.host.operating_system == "windows";
        // On Windows which linker stands is the compiler's to say, so it is looked in even when nothing was asked.
        let carried = (windows && settings.linker.is_none()).then_some(OwnLinkerReason::Carried);
        let Some(reason) = expected.or(carried) else { return Ok(Linker::Cc) };
        let target = search.host.own_target().map_err(|cause| Linker::refused(cause.to_string()));
        let target = match (target, reason) {
            (Err(_), OwnLinkerReason::Carried) => return Ok(Linker::Cc),
            (target, _) => target?,
        };
        let name = if windows { "rust-lld.exe" } else { "rust-lld" };
        let program = sysroot()?.join("lib/rustlib").join(target).join("bin").join(name);
        if !program.is_file() {
            return match reason {
                OwnLinkerReason::Carried => Ok(Linker::Cc),
                reason => Err(Linker::not_carried(reason, &program)),
            };
        }
        let stand_ins = (!windows).then(|| settings.cache.join("linker").join(target));
        Ok(Linker::Own(OwnLinker { program, stand_ins, reason }))
    }

    /// The refusal of a compiler with no `rust-lld` at `program`.
    fn not_carried(reason: OwnLinkerReason, program: &Path) -> TranspileError {
        match reason {
            OwnLinkerReason::Asked => Linker::refused(format!("the compiler carries no `rust-lld` (looked at {})", program.display())),
            OwnLinkerReason::NoCc | OwnLinkerReason::FailingCc | OwnLinkerReason::Carried => TranspileError::NoLinker {
                looked_for: format!("`cc` on PATH, and `rust-lld` at {}; {}", program.display(), Linker::OTHER_WAY),
                hint: Linker::INSTALL,
            },
        }
    }

    /// The refusal of `own`, for `cause`: no command installs what would help, so the error has no hint.
    fn refused(cause: String) -> TranspileError {
        TranspileError::NoLinker { looked_for: format!("`PIPERINE_LINKER=own`: the compiler's own linker cannot be used: {cause}"), hint: "" }
    }

    /// The second way out where the compiler's own linker can link.
    const OTHER_WAY: &'static str = "a compiler that carries its linker, as the one Piperine fetches does, would do instead";

    /// The commands that install a C toolchain on Linux.
    pub(crate) const INSTALL: &'static str = "sudo apt install build-essential (Debian, Ubuntu) or sudo dnf install gcc (Fedora)";

    /// `Ok` when the system's linker answers; Windows has nothing to ask.
    fn system(search: &LinkerSearch) -> Result<(), TranspileError> {
        match search.host.operating_system {
            "windows" => Ok(()),
            "macos" => Linker::succeeds(&search.xcode_select, &["-p"]).ok().ok_or(TranspileError::NoLinker {
                looked_for: "the Xcode Command Line Tools (`xcode-select -p`)".to_string(),
                hint: "xcode-select --install",
            }),
            _ => Linker::succeeds(&search.cc, &["--version"]).map_err(|silence| {
                let other_way = search.host.own_target().map(|_| format!("; {}", Linker::OTHER_WAY)).unwrap_or_default();
                match silence {
                    LinkerAnswer::Missing => TranspileError::NoLinker { looked_for: format!("`cc` on PATH{other_way}"), hint: Linker::INSTALL },
                    LinkerAnswer::Failed(said) => TranspileError::LinkerFails { said, other_way, hint: Linker::INSTALL },
                }
            }),
        }
    }

    /// `Ok` when `program arguments` runs and exits with success, else why it did not.
    fn succeeds(program: &Path, arguments: &[&str]) -> Result<(), LinkerAnswer> {
        let output = SpawnGate::output(Command::new(program).args(arguments)).map_err(|_| LinkerAnswer::Missing)?;
        if output.status.success() { Ok(()) } else { Err(LinkerAnswer::of(&output)) }
    }
}
