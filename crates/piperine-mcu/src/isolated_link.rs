//! The link to a firmware in a process of its own, both ends: `IsolatedLink` is the device's, `ServedFirmware` the one of
//! `piperine-mcu runner <library>`, which loads the library and runs the firmware's thread.
//!
//! The messages (`crate::link_messages`) go over a pair of sockets, of which the child has one as its standard input: its
//! standard output and error are those of the simulator, as a thread's are. The runner is the program `PIPERINE_MCU_RUNNER`
//! names, else one beside the running program, else one on `PATH` (`RunnerProgram`).
//!
//! The child keeps the watchdog, since it alone knows where the firmware is: it says it hung, and it is killed. At the end of
//! a run it is told to stop, and killed when it is still there a watchdog later. It is signalled by its own process id only and
//! always waited for, so no process of the firmware outlives its instance; a child whose simulator is gone finds its link
//! closed and ends. A child that ends by itself is a fault with its exit status.
//!
//! The library is the file this code was mapped from, which only Linux says with no unsafe call. On another system the param
//! `isolated` is refused by name.

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use piperine_abi::device::Fault;

use crate::device::CoreSettings;
use crate::reaction::{FirmwareLauncher, McuFault};

#[cfg(target_os = "linux")]
use {
    crate::link::{FirmwareLink, LinkFault, LockstepLink, Resume, Yield},
    crate::link_messages::{LinkMessage, MessageError},
    crate::tick::Tick,
    std::os::fd::{AsFd, OwnedFd},
    std::os::unix::net::UnixStream,
    std::path::Path,
    std::process::{Child, Command, ExitStatus, Stdio},
    std::time::Instant,
};

/// The program that runs an isolated firmware.
pub struct RunnerProgram;

impl RunnerProgram {
    /// The variable that names it.
    pub const VARIABLE: &'static str = "PIPERINE_MCU_RUNNER";
    /// Its name, beside the running program or on `PATH`.
    pub const NAME: &'static str = "piperine-mcu";
    /// The command that builds it and puts it on `PATH`.
    pub const GET: &'static str = "cargo install --git https://github.com/vkeslarek/piperine piperine-mcu --features runner";

    /// The program of this process: the error names the three places it was looked for.
    pub fn find() -> Result<PathBuf, String> {
        let beside = std::env::current_exe().ok().and_then(|program| program.parent().map(PathBuf::from));
        RunnerProgram::find_among(std::env::var_os(RunnerProgram::VARIABLE), beside, std::env::var_os("PATH"))
    }

    /// The program `named`, whatever it is; else the one in `beside`; else the first one in the directories of `path`.
    fn find_among(named: Option<OsString>, beside: Option<PathBuf>, path: Option<OsString>) -> Result<PathBuf, String> {
        if let Some(named) = named.filter(|named| !named.is_empty()).map(PathBuf::from) {
            return if named.is_file() { Ok(named) } else { Err(format!("{} names {}, which is no file", RunnerProgram::VARIABLE, named.display())) };
        }
        let file = format!("{}{}", RunnerProgram::NAME, std::env::consts::EXE_SUFFIX);
        let on_path = path.iter().flat_map(std::env::split_paths);
        let found = beside.iter().cloned().chain(on_path).map(|directory| directory.join(&file)).find(|program| program.is_file());
        found.ok_or_else(|| {
            let beside = beside.map_or("the running program".to_string(), |directory| format!("the running program, in {}", directory.display()));
            format!("a firmware in a process of its own needs the program `{}`: {} does not name it, it is not beside {beside}, and it is not on PATH. No release archive holds it; get it with `{}`", RunnerProgram::NAME, RunnerProgram::VARIABLE, RunnerProgram::GET)
        })
    }
}

/// The device's end of the link; off Linux it holds nothing and is never made.
pub struct IsolatedLink {
    /// The firmware's process.
    #[cfg(target_os = "linux")]
    child: Child,
    /// The device's socket.
    #[cfg(target_os = "linux")]
    stream: UnixStream,
    /// The longest real time between a resume and the yield that answers it.
    #[cfg(target_os = "linux")]
    watchdog: Duration,
    /// The firmware time of the last resume.
    #[cfg(target_os = "linux")]
    at: Tick,
    /// Whether the process was waited for.
    #[cfg(target_os = "linux")]
    ended: bool,
}

impl IsolatedLink {
    /// Refuses `isolated` by name where the system cannot do it.
    pub fn check_system() -> Result<(), Fault> {
        if cfg!(target_os = "linux") {
            return Ok(());
        }
        Err(Fault::new(McuFault::FIRMWARE, format!("`isolated` runs the firmware in a process of its own on Linux alone, and this is {}", std::env::consts::OS)))
    }

    /// Refuses, by name.
    #[cfg(not(target_os = "linux"))]
    pub fn launcher(_address: usize, _settings: CoreSettings, _resolution: f64, _watchdog: Duration) -> Result<FirmwareLauncher, Fault> {
        IsolatedLink::check_system()?;
        Err(Fault::new(McuFault::FIRMWARE, "`isolated` has no link on this system"))
    }
}

#[cfg(target_os = "linux")]
impl IsolatedLink {
    /// What the child has beyond the watchdog to load the library and to say that the firmware hung.
    const SLACK: Duration = Duration::from_secs(10);
    /// Between two questions of whether the child has ended.
    const PAUSE: Duration = Duration::from_millis(1);

    /// What starts, in a process of its own each time, the firmware of the library `address` is mapped from, with the core's
    /// `settings` and `resolution` seconds a tick.
    pub fn launcher(address: usize, settings: CoreSettings, resolution: f64, watchdog: Duration) -> Result<FirmwareLauncher, Fault> {
        let refused = |reason: String| Fault::new(McuFault::FIRMWARE, reason);
        let library = MappedLibrary::containing(address).map_err(refused)?;
        let program = RunnerProgram::find().map_err(refused)?;
        let start = move || match IsolatedLink::spawn(&program, &library, settings, resolution, watchdog) {
            Ok(link) => Ok(Box::new(link) as Box<dyn LockstepLink>),
            Err(reason) => Err(Fault::new(McuFault::FIRMWARE, format!("the firmware's process, `{} runner {}`, cannot start: {reason}", program.display(), library.display()))),
        };
        // A new process has the `static` values of the library as a chip has them after a reset.
        Ok(FirmwareLauncher { start: Box::new(start), cleared: true })
    }

    /// Starts `program` on `library` and tells it how to start the firmware, which runs nothing before its first resume.
    fn spawn(program: &Path, library: &Path, settings: CoreSettings, resolution: f64, watchdog: Duration) -> Result<IsolatedLink, String> {
        let (stream, input) = UnixStream::pair().map_err(|error| error.to_string())?;
        stream.set_read_timeout(Some(watchdog.saturating_add(IsolatedLink::SLACK))).map_err(|error| error.to_string())?;
        let mut command = Command::new(program);
        command.arg("runner").arg(library).env(ServedFirmware::VARIABLE, ServedFirmware::STANDARD_INPUT).stdin(Stdio::from(OwnedFd::from(input)));
        let child = command.spawn().map_err(|error| error.to_string())?;
        // The command holds the child's socket: with it gone, the child's end alone keeps the link open.
        drop(command);
        let mut link = IsolatedLink { child, stream, watchdog, at: Tick(0), ended: false };
        LinkMessage::Start { settings, resolution }.send(&mut link.stream).map_err(|error| error.to_string())?;
        Ok(link)
    }

    /// The fault of an answer that is no yield: the process is ended before it is told.
    fn fault_of(&mut self, answer: Result<LinkMessage, MessageError>) -> LinkFault {
        let at = self.at;
        let killed = |at: Tick, interrupt: Option<String>| LinkFault::Killed { watchdog: self.watchdog, at, interrupt };
        let fault = match answer {
            Ok(LinkMessage::Panicked { message, at }) => LinkFault::Panicked { message, at },
            Ok(LinkMessage::Hung { at, interrupt }) => killed(at, interrupt),
            Err(MessageError::Late) => killed(at, None),
            Err(MessageError::Closed(_)) => {
                let status = match self.end_within(IsolatedLink::SLACK) {
                    Some(status) => status.to_string(),
                    None => "it closed its link, ran on and was killed".to_string(),
                };
                return LinkFault::Died { status, at };
            }
            Err(error) => LinkFault::Broken { reason: error.to_string(), at },
            Ok(_) => LinkFault::Broken { reason: "the firmware's process answered a resume with no yield".to_string(), at },
        };
        self.end_within(Duration::ZERO);
        fault
    }

    /// Waits for the process, and kills it when it has not ended by itself after `patience`; its status when it had.
    fn end_within(&mut self, patience: Duration) -> Option<ExitStatus> {
        self.ended = true;
        let started = Instant::now();
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => return Some(status),
                Ok(None) if started.elapsed() < patience => std::thread::sleep(IsolatedLink::PAUSE),
                Ok(None) | Err(_) => break,
            }
        }
        // The child was not waited for yet, so its process id is still its own. One that ends meanwhile is waited for the same.
        let _ = self.child.kill();
        let _ = self.child.wait();
        None
    }
}

#[cfg(target_os = "linux")]
impl LockstepLink for IsolatedLink {
    /// Sends the resume and waits for the yield.
    fn resume(&mut self, resume: Resume) -> Result<Yield, LinkFault> {
        if self.ended {
            return Err(LinkFault::Ended);
        }
        self.at = resume.now;
        let answer = LinkMessage::Resume(resume).send(&mut self.stream).and_then(|()| LinkMessage::receive(&mut self.stream));
        match answer {
            Ok(LinkMessage::Yield(answer)) => Ok(answer),
            other => Err(self.fault_of(other)),
        }
    }
}

#[cfg(target_os = "linux")]
impl Drop for IsolatedLink {
    /// Tells the firmware to stop, and kills a process still there a watchdog later.
    fn drop(&mut self) {
        if !self.ended {
            // A process that is gone closed the link: it is waited for all the same.
            let _ = LinkMessage::Stop.send(&mut self.stream);
            self.end_within(self.watchdog);
        }
    }
}

/// The library a piece of code was mapped from.
#[cfg(target_os = "linux")]
pub(crate) struct MappedLibrary;

#[cfg(target_os = "linux")]
impl MappedLibrary {
    /// The file mapped at `address` in this process.
    pub(crate) fn containing(address: usize) -> Result<PathBuf, String> {
        let maps = std::fs::read_to_string("/proc/self/maps").map_err(|error| format!("the firmware's library is not known: /proc/self/maps: {error}"))?;
        let file = MappedLibrary::file_at(&maps, address).ok_or_else(|| format!("the firmware's library is not known: no file is mapped at {address:#x}"))?;
        if file.is_file() { Ok(file) } else { Err(format!("the firmware's library is no longer there: {}", file.display())) }
    }

    /// The file of the line of `maps` whose range holds `address`: `<from>-<to> <access> <offset> <device> <inode> <file>`.
    fn file_at(maps: &str, address: usize) -> Option<PathBuf> {
        maps.lines().find_map(|line| {
            let (range, rest) = line.split_once(' ')?;
            let (from, to) = range.split_once('-')?;
            let holds = (usize::from_str_radix(from, 16).ok()?..usize::from_str_radix(to, 16).ok()?).contains(&address);
            holds.then(|| rest.find('/').map(|start| PathBuf::from(&rest[start..])))?
        })
    }
}

/// The firmware's end of the link, in the process of `piperine-mcu runner`.
pub struct ServedFirmware;

impl ServedFirmware {
    /// The variable that says this process serves a link, set by `IsolatedLink` for its child.
    pub const VARIABLE: &'static str = "PIPERINE_MCU_LINK";
    /// Its one value: the link is the standard input.
    pub const STANDARD_INPUT: &'static str = "standard-input";

    /// Whether this process serves a link: `create` then runs the firmware instead of making a device.
    pub fn is_asked() -> bool {
        std::env::var_os(ServedFirmware::VARIABLE).is_some_and(|value| value == ServedFirmware::STANDARD_INPUT)
    }
}

#[cfg(target_os = "linux")]
impl ServedFirmware {
    /// Answers the link until it stops, then ends the process. `start` makes the firmware's thread from the core's settings and
    /// the seconds of a tick.
    pub fn serve(start: impl FnOnce(CoreSettings, f64) -> Result<FirmwareLink, String>) -> ! {
        let link = std::io::stdin().as_fd().try_clone_to_owned().map(UnixStream::from).map_err(|error| error.to_string());
        match link.and_then(|mut stream| ServedFirmware::answer(&mut stream, start)) {
            Ok(()) => std::process::exit(0),
            Err(reason) => {
                eprintln!("piperine-mcu: the firmware's process ends: {reason}");
                std::process::exit(1)
            }
        }
    }

    /// Answers each resume of `stream`, until a stop, the end of the link or the end of the firmware. The thread is stopped
    /// and joined as this returns.
    fn answer(stream: &mut UnixStream, start: impl FnOnce(CoreSettings, f64) -> Result<FirmwareLink, String>) -> Result<(), String> {
        let LinkMessage::Start { settings, resolution } = LinkMessage::receive(stream).map_err(|error| error.to_string())? else {
            return Err("its first message does not say how to start".to_string());
        };
        let mut link = start(settings, resolution)?;
        loop {
            let resume = match LinkMessage::receive(stream) {
                Ok(LinkMessage::Resume(resume)) => resume,
                Ok(LinkMessage::Stop) | Err(MessageError::Closed(_)) => return Ok(()),
                Ok(_) => return Err("a message that is neither a resume nor a stop".to_string()),
                Err(error) => return Err(error.to_string()),
            };
            let (message, ended) = match link.resume(resume) {
                Ok(answer) => (LinkMessage::Yield(answer), false),
                Err(LinkFault::Panicked { message, at }) => (LinkMessage::Panicked { message, at }, true),
                Err(LinkFault::Hang { at, interrupt, .. }) => (LinkMessage::Hung { at, interrupt }, true),
                Err(fault) => return Err(fault.to_string()),
            };
            message.send(stream).map_err(|error| error.to_string())?;
            if ended {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RunnerProgram;
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    /// Directories of a test, removed when it ends.
    struct Places {
        /// The directory that holds them.
        root: PathBuf,
    }

    impl Places {
        /// Two empty directories, `beside` and `path`, in one of this test's own.
        fn made(name: &str) -> Places {
            let root = std::env::temp_dir().join(format!("piperine-mcu-{name}-{}", std::process::id()));
            for directory in ["beside", "path"] {
                std::fs::create_dir_all(root.join(directory)).expect("a directory of the test");
            }
            Places { root }
        }

        /// Writes a file called like the runner in `directory`, and gives it.
        fn runner_in(&self, directory: &str) -> PathBuf {
            let file = self.root.join(directory).join(format!("{}{}", RunnerProgram::NAME, std::env::consts::EXE_SUFFIX));
            std::fs::write(&file, "").expect("a file of the test");
            file
        }

        /// What is found when the variable names `named`.
        fn found(&self, named: Option<&Path>) -> Result<PathBuf, String> {
            let path: OsString = std::env::join_paths([self.root.join("nowhere"), self.root.join("path")]).expect("two directories");
            RunnerProgram::find_among(named.map(|named| named.as_os_str().to_owned()), Some(self.root.join("beside")), Some(path))
        }
    }

    impl Drop for Places {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn the_runner_is_named_or_beside_or_on_the_path_in_that_order() {
        let places = Places::made("runner-places");
        let missing = places.found(None).expect_err("there is none");
        assert!(missing.contains("PIPERINE_MCU_RUNNER does not name it") && missing.contains("not beside the running program, in ") && missing.contains("not on PATH"), "{missing}");
        assert!(missing.contains("cargo install --git https://github.com/vkeslarek/piperine piperine-mcu --features runner"), "{missing}");
        let on_path = places.runner_in("path");
        assert_eq!(places.found(None), Ok(on_path));
        let beside = places.runner_in("beside");
        assert_eq!(places.found(None), Ok(beside));
        let named = places.root.join("another");
        let refused = places.found(Some(&named)).expect_err("a name of nothing is not passed over");
        assert!(refused.contains("PIPERINE_MCU_RUNNER names") && refused.ends_with("which is no file"), "{refused}");
        std::fs::write(&named, "").expect("a file of the test");
        assert_eq!(places.found(Some(&named)), Ok(named.clone()));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_library_is_the_file_mapped_at_an_address() {
        let maps = "7f10000-7f12000 r--p 00000000 08:01 42                         /var/lib/a file.so\n\
                    7f12000-7f13000 rw-p 00000000 00:00 0 \n\
                    7f13000-7f14000 r-xp 00003000 08:01 43                         /var/lib/b.so\n";
        let file = |address: usize| super::MappedLibrary::file_at(maps, address);
        assert_eq!(file(0x7f11fff), Some(PathBuf::from("/var/lib/a file.so")));
        assert_eq!(file(0x7f12000), None, "memory of no file");
        assert_eq!(file(0x7f13000), Some(PathBuf::from("/var/lib/b.so")));
        assert_eq!(file(0x7f14000), None, "past the last");
    }
}
