//! The copy of a firmware's library that one start of the firmware runs in (Part III §8.5.18).
//!
//! A loader gives a file its `static` values once, however often it is opened, and two chips share none. So each start of a
//! firmware opens a file of its own: the copy is written to a directory of its own under the system's temporary one
//! (`TMPDIR` on Unix), opened, entered by the firmware's thread alone (`crate::copy_bridge`), and closed when that thread is
//! joined, which gives back its memory and its file. The library the circuit's loader opened is never closed (ABI §2.1): the
//! copy is no library of a circuit, and no device of it is made.
//!
//! What closes a copy safely, and what does not come back:
//!
//! - A thread the firmware started may still run the copy's code. Every thread a firmware starts inherits the signal mask of
//!   the firmware's own, in which `FirmwareThreadMark` has written a number; with such a thread left the copy stays open, and
//!   the standard error says so once a run. The mark is read on Linux alone: on another Unix no copy is ever closed. That
//!   path was not run.
//! - `std` takes one of the thread-local keys of the process when `thread::current` is first used in a copy, as threads and
//!   channels do, and never gives it back. `ThreadKeys` refuses a start by name before they run out, where `std` would abort.
//! - Heap memory the firmware leaks, or holds in a `static` value, is lost with each copy.
//!
//! A firmware linked into the running program itself has no library to copy: it runs where it is, and keeps its `static`
//! values. Where the file of a library cannot be found, the firmware runs where it is once, and a second run is refused.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::copy_bridge::CopyEntry;
#[cfg(target_os = "linux")]
use crate::isolated_link::MappedLibrary;

/// Where the code of a firmware is.
pub enum FirmwarePlace {
    /// In the running program: every start shares one set of `static` values.
    Program,
    /// In a library, which each start copies.
    Library(FirmwareLibrary),
    /// In a library whose file is not found; the reason.
    NotFound(String),
}

impl FirmwarePlace {
    /// The place of the firmware that `entry` enters.
    pub fn of(entry: CopyEntry) -> FirmwarePlace {
        let address = entry as *const () as usize;
        let file = match FirmwarePlace::file_of(address) {
            Ok(file) => file,
            Err(reason) => return FirmwarePlace::NotFound(reason),
        };
        let real = |path: &Path| std::fs::canonicalize(path).ok();
        if std::env::current_exe().is_ok_and(|program| real(&program) == real(&file)) {
            return FirmwarePlace::Program;
        }
        match OpenLibrary::of(&file) {
            // The library is open already, so this gives its own mapping again.
            Ok(own) => FirmwarePlace::Library(FirmwareLibrary { entry: address.wrapping_sub(own.export), file }),
            Err(reason) => FirmwarePlace::NotFound(reason),
        }
    }

    /// The file `address` is mapped from.
    #[cfg(target_os = "linux")]
    fn file_of(address: usize) -> Result<PathBuf, String> {
        MappedLibrary::containing(address)
    }

    /// The file `address` is mapped from.
    #[cfg(all(unix, not(target_os = "linux")))]
    fn file_of(address: usize) -> Result<PathBuf, String> {
        use std::os::unix::ffi::OsStrExt;
        let mut found = std::mem::MaybeUninit::<libc::Dl_info>::uninit();
        // SAFETY: `found` is written by the call when it answers other than 0, its name then a C string of the loader.
        let name = unsafe {
            if libc::dladdr(address as *const libc::c_void, found.as_mut_ptr()) == 0 || found.assume_init_ref().dli_fname.is_null() {
                return Err("the system does not say which file the firmware's library is".to_string());
            }
            std::ffi::CStr::from_ptr(found.assume_init_ref().dli_fname)
        };
        let file = PathBuf::from(std::ffi::OsStr::from_bytes(name.to_bytes()));
        if file.is_file() { Ok(file) } else { Err(format!("the firmware's library is no longer there: {}", file.display())) }
    }

    /// The file `address` is mapped from.
    #[cfg(not(unix))]
    fn file_of(_address: usize) -> Result<PathBuf, String> {
        Err(format!("on {} the firmware's library is not looked for", std::env::consts::OS))
    }
}

/// The library a firmware is in, as a file to copy.
#[derive(Clone, Debug)]
pub struct FirmwareLibrary {
    /// Its file.
    file: PathBuf,
    /// The firmware's entry, in bytes from the library's export: the same in every copy.
    entry: usize,
}

/// The copies this library has asked for so far, which number their directories.
static OPENED: AtomicU64 = AtomicU64::new(0);

impl FirmwareLibrary {
    /// Writes a copy and opens it; the cause when it cannot, or when the process may not open one more.
    pub fn copy(&self) -> Result<FirmwareCopy, String> {
        let number = OPENED.fetch_add(1, Ordering::Relaxed);
        ThreadKeys::check(ThreadKeys::SPARE, number)?;
        let directory = CopyDirectory::free(number)?;
        let file = directory.0.join(self.file.file_name().unwrap_or_default());
        std::fs::copy(&self.file, &file).map_err(|error| format!("the copy of its library cannot be written to `{}`: {error}", file.display()))?;
        let library = OpenLibrary::of(&file).map_err(|reason| format!("the copy of its library cannot be opened: {reason}"))?;
        // SAFETY: the copy has the bytes of the library this entry was measured in, so the entry is at the same distance from
        // the export, and has the type `CopyEntry`.
        let entry = unsafe { std::mem::transmute::<usize, CopyEntry>(library.export.wrapping_add(self.entry)) };
        Ok(FirmwareCopy { library: library.library, entry, _directory: directory })
    }
}

/// A library opened, with the address of its export.
struct OpenLibrary {
    /// The library, closed on drop.
    library: libloading::Library,
    /// The address of `piperine_abi_1`.
    export: usize,
}

impl OpenLibrary {
    /// Opens `file`; the loader's reason when it cannot, or when the file exports no library.
    fn of(file: &Path) -> Result<OpenLibrary, String> {
        // SAFETY: a firmware's library runs no code of its own when it is opened or closed; this one, or the file it was
        // copied from, is open in this process already.
        let library = unsafe { libloading::Library::new(file) }.map_err(|error| format!("`{}`: {error}", file.display()))?;
        // SAFETY: only the symbol's address is read.
        let export = unsafe { library.get::<unsafe extern "C" fn()>(b"piperine_abi_1\0") }.map(|symbol| *symbol as *const () as usize);
        match export {
            Ok(export) => Ok(OpenLibrary { library, export }),
            Err(error) => Err(format!("`{}`: {error}", file.display())),
        }
    }
}

/// An open copy.
pub struct FirmwareCopy {
    /// The library.
    library: libloading::Library,
    /// The firmware's entry in it.
    entry: CopyEntry,
    /// The directory of its file: after the library, so that it goes when the file is closed.
    _directory: CopyDirectory,
}

impl FirmwareCopy {
    /// The firmware's entry in this copy.
    pub fn entry(&self) -> CopyEntry {
        self.entry
    }

    /// Leaves the copy open until the process ends, for code of it that may still run; its file is removed.
    pub fn leave_open(self) {
        std::mem::forget(self.library);
    }
}

/// The directory of one copy, private to the user and removed on drop; a process that is killed leaves it to what clears the
/// system's temporary directory.
struct CopyDirectory(PathBuf);

impl CopyDirectory {
    /// Makes the first directory of this process that is not there, from the number `from` on: every firmware library counts
    /// its own copies, and a process that was killed may have left some under the same process number.
    fn free(from: u64) -> Result<CopyDirectory, String> {
        let parent = std::env::temp_dir();
        for number in from.. {
            let path = parent.join(format!("piperine-firmware-{}-{number}", std::process::id()));
            match CopyDirectory::new(path.clone()) {
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                made => return made.map_err(|error| format!("the copy of its library has no directory `{}`: {error}", path.display())),
            }
        }
        Err("every directory for the copy of its library is taken".to_string())
    }

    /// Makes the directory `path`, which must not be there.
    fn new(path: PathBuf) -> std::io::Result<CopyDirectory> {
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&path).map(|()| CopyDirectory(path))
    }
}

impl Drop for CopyDirectory {
    /// Removes it. A system that keeps an open file from being removed leaves it to what clears the temporary directory.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The thread-local keys of the process, of which a system has a fixed number (1024 with glibc).
struct ThreadKeys;

impl ThreadKeys {
    /// The keys left to the rest of the process: a start with fewer free is refused.
    const SPARE: usize = 24;

    /// Refuses the start after `started` others when fewer than `spare` keys are free. They are taken and given back.
    #[cfg(unix)]
    fn check(spare: usize, started: u64) -> Result<(), String> {
        let mut taken = Vec::with_capacity(spare);
        for _ in 0..spare {
            let mut key = 0;
            // SAFETY: `key` is a place to write one, and no destructor is given.
            if unsafe { libc::pthread_key_create(&mut key, None) } != 0 {
                break;
            }
            taken.push(key);
        }
        let free = taken.len();
        for key in taken {
            // SAFETY: the key was made above and no other code has it.
            unsafe { libc::pthread_key_delete(key) };
        }
        if free == spare {
            return Ok(());
        }
        Err(format!(
            "this process has too few thread-local keys left, after {started} starts of this library; set `isolated: true`, or split the runs over several \
             processes (a firmware that uses threads, channels or `std::thread::current` takes a key for good at each start)"
        ))
    }

    /// No such keys are counted here.
    #[cfg(not(unix))]
    fn check(_spare: usize, _started: u64) -> Result<(), String> {
        Ok(())
    }
}

/// The mark of a firmware's thread and of every thread it starts: a set of blocked real-time signals, which a thread takes from
/// the one that starts it. No firmware is sent such a signal.
#[derive(Debug)]
pub struct FirmwareThreadMark {
    /// The number of the firmware's own thread.
    thread: String,
    /// The real-time signals it blocks, from bit 0.
    blocked: u64,
}

#[cfg(target_os = "linux")]
impl FirmwareThreadMark {
    /// The first signal of the mark: the system's library has the two real-time signals before it.
    const FIRST_SIGNAL: i32 = 34;
    /// The last one.
    const LAST_SIGNAL: i32 = 64;
    /// The bits of a thread's number: the system gives none past them.
    const NUMBER_BITS: u32 = 22;
    /// How often a thread that blocks more than the mark is looked at: a loaded machine may leave a thread that long before it
    /// takes the mask it is given. A thread of the host that blocks every signal for good costs each end this whole wait.
    const LOOKS: u32 = 1000;
    /// From one look to the next.
    const PAUSE: std::time::Duration = std::time::Duration::from_millis(1);

    /// Marks this thread with its number, which no other thread that lives has; `None` when the system does not show the mark.
    pub fn set() -> Option<FirmwareThreadMark> {
        let link = std::fs::read_link("/proc/thread-self").ok()?;
        let thread = link.file_name()?.to_str()?.to_string();
        let number = FirmwareThreadMark::code_of(thread.parse().ok()?)?;
        let mut signals = std::mem::MaybeUninit::<libc::sigset_t>::uninit();
        // SAFETY: the set is made empty before it is added to, and each signal is one of the system's.
        unsafe {
            libc::sigemptyset(signals.as_mut_ptr());
            for signal in FirmwareThreadMark::FIRST_SIGNAL..=FirmwareThreadMark::LAST_SIGNAL {
                if number >> (signal - FirmwareThreadMark::FIRST_SIGNAL) & 1 == 1 {
                    libc::sigaddset(signals.as_mut_ptr(), signal);
                }
            }
            libc::pthread_sigmask(libc::SIG_BLOCK, signals.as_ptr(), std::ptr::null_mut());
        }
        let blocked = FirmwareThreadMark::blocked_by(Path::new("/proc/thread-self"))?;
        (blocked & number == number).then_some(FirmwareThreadMark { thread, blocked })
    }

    /// The mark of the thread `number`: the number, and over it the count of its zeros. Of two numbers, the one with more ones
    /// has fewer zeros, so no mark has all the signals of another. The last signal is in every mark.
    fn code_of(number: u64) -> Option<u64> {
        let zeros = u64::from(FirmwareThreadMark::NUMBER_BITS.checked_sub(number.count_ones())?);
        let last = 1 << (FirmwareThreadMark::LAST_SIGNAL - FirmwareThreadMark::FIRST_SIGNAL);
        (number >> FirmwareThreadMark::NUMBER_BITS == 0).then_some(number | zeros << FirmwareThreadMark::NUMBER_BITS | last)
    }

    /// Whether a thread of this process, other than the firmware's own, has the mark. `true` too when the system does not say.
    ///
    /// The system's library starts a thread with every signal blocked, and gives it the mask of the thread that started it a
    /// moment later: a thread that blocks more than the mark is looked at again, and counts when it goes on so.
    pub fn is_left(&self) -> bool {
        for _ in 0..FirmwareThreadMark::LOOKS {
            let Ok(threads) = std::fs::read_dir("/proc/self/task") else { return true };
            // The firmware's own thread is listed for a moment after it is joined; one that ended while it was read has none.
            let others = threads.filter_map(Result::ok).filter(|thread| thread.file_name() != self.thread.as_str());
            let blocked: Vec<u64> = others.filter_map(|thread| FirmwareThreadMark::blocked_by(&thread.path())).collect();
            if blocked.contains(&self.blocked) {
                return true;
            }
            if !blocked.iter().any(|blocked| blocked & self.blocked == self.blocked) {
                return false;
            }
            std::thread::sleep(FirmwareThreadMark::PAUSE);
        }
        true
    }

    /// The real-time signals the thread at `path` blocks, from bit 0.
    fn blocked_by(path: &Path) -> Option<u64> {
        let status = std::fs::read_to_string(path.join("status")).ok()?;
        let mask = status.lines().find_map(|line| line.strip_prefix("SigBlk:"))?;
        Some(u64::from_str_radix(mask.trim(), 16).ok()? >> (FirmwareThreadMark::FIRST_SIGNAL - 1))
    }
}

#[cfg(not(target_os = "linux"))]
impl FirmwareThreadMark {
    /// No mark: this system does not say which threads block what.
    pub fn set() -> Option<FirmwareThreadMark> {
        None
    }

    /// Whether a thread other than the firmware's own may run: not known here.
    pub fn is_left(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{CopyDirectory, FirmwareLibrary, FirmwarePlace, ThreadKeys};
    use crate::copy_bridge::RawStart;

    /// An entry of this program.
    unsafe extern "C" fn entry(_start: *const RawStart) {}

    #[test]
    fn a_firmware_of_the_running_program_has_no_library() {
        assert!(matches!(FirmwarePlace::of(entry), FirmwarePlace::Program), "the test program holds this entry");
    }

    #[test]
    fn a_copy_that_does_not_open_names_the_cause_and_leaves_no_directory() {
        let directory = std::env::temp_dir().join(format!("piperine-not-a-library-{}", std::process::id()));
        let kept = CopyDirectory::new(directory.clone()).expect("a directory");
        let file = directory.join("firmware.so");
        std::fs::write(&file, b"no library").expect("the file is written");
        let refused = FirmwareLibrary { file, entry: 0 }.copy().err().expect("the bytes are no library");
        assert!(refused.contains("the copy of its library cannot be opened") && refused.contains("firmware.so"), "{refused}");
        let copy = refused.split('`').nth(1).expect("the path of the copy");
        assert!(copy.contains("piperine-firmware-") && !std::path::Path::new(copy).parent().is_some_and(std::path::Path::exists), "removed: {copy}");
        drop(kept);
        assert!(!directory.exists(), "a directory goes with its value");
    }

    #[test]
    fn two_libraries_with_the_same_count_have_two_directories() {
        let [first, second] = [1 << 40; 2].map(|number| CopyDirectory::free(number).expect("a directory"));
        assert_ne!(first.0, second.0);
        assert!(first.0.is_dir() && second.0.is_dir());
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_thread_started_by_a_marked_one_has_its_mark_whatever_its_name() {
        std::thread::spawn(|| {
            let mark = super::FirmwareThreadMark::set().expect("the system shows the mark");
            assert!(!mark.is_left(), "no other thread has the mark");
            let (stop, stopped) = std::sync::mpsc::channel::<()>();
            let other = std::thread::Builder::new().name("renamed".to_string()).spawn(move || stopped.recv()).expect("a thread");
            assert!(mark.is_left(), "the thread it started has it");
            drop(stop);
            assert!(other.join().expect("it ends").is_err(), "the channel closed");
            // Its entry stays for a moment after the join.
            let gone = (0..1000).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(1));
                !mark.is_left()
            });
            assert!(gone, "the mark went with the thread");
        })
        .join()
        .expect("the marked thread ends");
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_thread_slow_to_take_its_mask_is_waited_for() {
        // What a thread of another chip looks like on a loaded machine: every signal blocked for 0.3 s, then none
        let (blocked, seen) = std::sync::mpsc::channel::<()>();
        let slow = std::thread::spawn(move || {
            let mut every = std::mem::MaybeUninit::<libc::sigset_t>::uninit();
            // SAFETY: the set is filled before it is read.
            unsafe {
                libc::sigfillset(every.as_mut_ptr());
                libc::pthread_sigmask(libc::SIG_BLOCK, every.as_ptr(), std::ptr::null_mut());
            }
            blocked.send(()).expect("the test waits");
            std::thread::sleep(std::time::Duration::from_millis(300));
            // SAFETY: as above.
            unsafe { libc::pthread_sigmask(libc::SIG_UNBLOCK, every.as_ptr(), std::ptr::null_mut()) };
            std::thread::sleep(std::time::Duration::from_millis(300));
        });
        seen.recv().expect("the thread blocks its signals");
        let left = std::thread::spawn(|| super::FirmwareThreadMark::set().expect("the system shows the mark").is_left());
        assert!(!left.join().expect("the marked thread ends"), "no thread of the firmware's is left");
        slow.join().expect("it ends");
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn no_mark_has_all_the_signals_of_another() {
        // Two chips run at once, and the one's thread must not pass for a thread of the other's firmware
        let marks: Vec<u64> = (1..300).chain((1 << 22) - 300..1 << 22).map(|number| super::FirmwareThreadMark::code_of(number).expect("a mark")).collect();
        for (place, first) in marks.iter().enumerate() {
            let covers = marks.iter().enumerate().any(|(other, second)| other != place && second & first == *first);
            assert!(!covers && first >> 31 == 0, "{first:#x}");
        }
        assert_eq!(super::FirmwareThreadMark::code_of(1 << 22), None, "no thread has such a number");
    }

    #[test]
    #[cfg(unix)]
    fn a_process_with_too_few_keys_is_refused_by_name() {
        assert_eq!(ThreadKeys::check(ThreadKeys::SPARE, 7), Ok(()), "a test program has keys left");
        // No process has so many, so the check meets the system's own limit and gives back all it took.
        let refused = ThreadKeys::check(1 << 20, 7).expect_err("no system has a million keys");
        assert!(refused.contains("too few thread-local keys left, after 7 starts") && refused.contains("isolated: true"), "{refused}");
        assert_eq!(ThreadKeys::check(ThreadKeys::SPARE, 7), Ok(()), "the keys are given back");
    }
}
