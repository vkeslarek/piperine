//! What the firmware takes of the chip's memory, against the limits of its description.
//!
//! Flash and static RAM come from the symbols of the firmware's library, the stack from the deepest mark seen at a call,
//! and the heap from `FirmwareHeap`, where the library declares it; each is a record of `limits`, written at the start
//! and whenever it rises, so the last one of a memory is its row of the table. A memory the description gives no limit
//! writes no record: there is nothing to hold its bytes against.
//!
//! The bytes are those of the host's build: no number here measures the chip, and none estimates it. The state of a
//! record says what the number is and ends in the build of the library, `(debug)` or `(release)`, told by its debug
//! assertions. `piperine-mcu size` reads the numbers of a build for the real chip.
//!
//! What the host's symbols miss or add: constants the compiler gives no symbol are not counted, pointers are the host's,
//! and the heap counts what the simulator's own drivers allocate on the firmware's thread.

use std::sync::OnceLock;

use object::{Object, ObjectSection, ObjectSymbol};
use piperine_abi::layout::TextLeaf;
use piperine_embedded::description::ChipDescription;

use crate::firmware_heap::FirmwareHeap;

/// The bytes of the texts `resource` and `state` of a record of `limits`.
pub const LIMIT_TEXT_BYTES: usize = 24;

/// The crates whose symbols are not the firmware's: the language's own, the simulator's and its dependencies.
const NOT_THE_FIRMWARE: [&str; 21] = [
    "std",
    "core",
    "alloc",
    "compiler_builtins",
    "panic_unwind",
    "panic_abort",
    "unwind",
    "std_detect",
    "gimli",
    "addr2line",
    "miniz_oxide",
    "adler2",
    "memchr",
    "hashbrown",
    "object",
    "rustc_demangle",
    "libc",
    "libloading",
    "piperine_abi",
    "piperine_mcu",
    "critical_section",
];

/// A memory of the chip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MemoryResource {
    /// Code and constant data.
    Flash,
    /// The writable data of the firmware's `static` values.
    StaticRam,
    /// The deepest stack of the run.
    Stack,
    /// The most memory allocated at once.
    Heap,
}

impl MemoryResource {
    /// Every memory.
    pub const ALL: [MemoryResource; 4] = [MemoryResource::Flash, MemoryResource::StaticRam, MemoryResource::Stack, MemoryResource::Heap];

    /// The word of the record.
    pub fn name(self) -> &'static str {
        match self {
            MemoryResource::Flash => "flash",
            MemoryResource::StaticRam => "static ram",
            MemoryResource::Stack => "stack",
            MemoryResource::Heap => "heap",
        }
    }

    /// The chip's limit for it, when the description gives one.
    pub fn limit(self, description: &ChipDescription) -> Option<u32> {
        match self {
            MemoryResource::Flash => description.limits.flash_bytes,
            MemoryResource::StaticRam | MemoryResource::Heap => description.limits.ram_bytes,
            MemoryResource::Stack => description.limits.stack_bytes,
        }
    }
}

/// One record of the stream `limits`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LimitRecord {
    /// The memory.
    pub resource: MemoryResource,
    /// The bytes on this host; 0 when `state` says they are not known.
    pub host_bytes: u64,
    /// The chip's limit.
    pub limit_bytes: u64,
    /// `host bytes`, `not measured` or `no symbols`, then the build.
    pub state: &'static str,
}

impl LimitRecord {
    /// The record of `host` bytes of `resource`; `None` when the chip of `description` gives that memory no limit.
    pub fn of(resource: MemoryResource, host: u64, description: &ChipDescription) -> Option<LimitRecord> {
        LimitRecord::in_state(resource, host, RecordState::HostBytes, description)
    }

    /// The record of a `resource` that has no number, in the state `state`.
    fn unknown(resource: MemoryResource, state: RecordState, description: &ChipDescription) -> Option<LimitRecord> {
        LimitRecord::in_state(resource, 0, state, description)
    }

    /// The record of `host` bytes of a limited `resource`, in the state `state`.
    fn in_state(resource: MemoryResource, host: u64, state: RecordState, description: &ChipDescription) -> Option<LimitRecord> {
        let limit_bytes = u64::from(resource.limit(description)?);
        Some(LimitRecord { resource, host_bytes: host, limit_bytes, state: state.word() })
    }

    /// What to say when the host's bytes are over the chip's limit.
    pub fn excess(&self) -> Option<String> {
        LimitRecord::excess_of(self.resource, [self.host_bytes, self.limit_bytes])
    }

    /// `excess` of a record read back from its `bytes`, with its memory; `None` too when they are no record.
    pub fn excess_in(bytes: &[u8]) -> Option<(MemoryResource, String)> {
        let (counts, texts) = bytes.split_at_checked(2 * size_of::<u64>())?;
        let mut read = counts.chunks_exact(size_of::<u64>()).filter_map(|count| count.try_into().ok()).map(u64::from_le_bytes);
        let counts = [read.next()?, read.next()?];
        let name = TextLeaf::of(texts.get(..LIMIT_TEXT_BYTES)?).text().ok()?;
        let resource = MemoryResource::ALL.into_iter().find(|resource| resource.name() == name)?;
        LimitRecord::excess_of(resource, counts).map(|message| (resource, message))
    }

    /// The message of `excess` for the bytes of `resource` on the host and of the limit.
    fn excess_of(resource: MemoryResource, [host, limit]: [u64; 2]) -> Option<String> {
        (host > limit).then(|| format!("{}: {host} bytes on this host over the chip's {limit}", resource.name()))
    }

    /// The record's bytes: `host` and `limit`, then `resource` and `state`.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes: Vec<u8> = [self.host_bytes, self.limit_bytes].iter().flat_map(|count| count.to_le_bytes()).collect();
        bytes.extend(TextLeaf::written(self.resource.name(), LIMIT_TEXT_BYTES));
        bytes.extend(TextLeaf::written(self.state, LIMIT_TEXT_BYTES));
        bytes
    }
}

/// What the number of a record is.
#[derive(Clone, Copy)]
enum RecordState {
    /// The bytes on the host.
    HostBytes,
    /// The library does not declare what measures it.
    NotMeasured,
    /// The library has no symbol table.
    NoSymbols,
}

impl RecordState {
    /// The word of the record, with the build of the library.
    fn word(self) -> &'static str {
        let (debug, release) = match self {
            RecordState::HostBytes => ("host bytes (debug)", "host bytes (release)"),
            RecordState::NotMeasured => ("not measured (debug)", "not measured (release)"),
            RecordState::NoSymbols => ("no symbols (debug)", "no symbols (release)"),
        };
        if cfg!(debug_assertions) { debug } else { release }
    }
}

/// The bytes the firmware's own symbols take in its library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OwnSymbols {
    /// Code, constant data and the initial values of writable data.
    flash: u64,
    /// Writable data.
    ram: u64,
}

impl OwnSymbols {
    /// Where the symbols of the library this code is part of are kept: read once, or given to a copy of the library.
    fn kept() -> &'static OnceLock<Option<OwnSymbols>> {
        static KEPT: OnceLock<Option<OwnSymbols>> = OnceLock::new();
        &KEPT
    }

    /// The symbols of the library this code is part of, read once; `None` when its file cannot be read or has no symbol
    /// table.
    fn of_this_library() -> Option<OwnSymbols> {
        *OwnSymbols::kept().get_or_init(OwnSymbols::read_this_library)
    }

    /// Reads the file this code was mapped from.
    fn read_this_library() -> Option<OwnSymbols> {
        let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
        let inside = OwnSymbols::of_this_library as fn() -> Option<OwnSymbols> as usize;
        let path = maps.lines().find_map(|line| OwnSymbols::mapped_at(line, inside))?;
        OwnSymbols::of_file(&std::fs::read(path).ok()?)
    }

    /// The file of the mapping `line` of `/proc/self/maps`, when `address` is in it.
    fn mapped_at(line: &str, address: usize) -> Option<&str> {
        let (range, _) = line.split_once(' ')?;
        let (start, end) = range.split_once('-')?;
        let holds = (usize::from_str_radix(start, 16).ok()?..usize::from_str_radix(end, 16).ok()?).contains(&address);
        holds.then(|| line.find('/').map(|from| &line[from..]))?
    }

    /// The firmware's symbols in the object `bytes`.
    fn of_file(bytes: &[u8]) -> Option<OwnSymbols> {
        let file = object::File::parse(bytes).ok()?;
        file.symbols().next()?;
        let mut own = OwnSymbols { flash: 0, ram: 0 };
        for symbol in file.symbols().filter(|symbol| symbol.is_definition()) {
            let Ok(name) = symbol.name() else { continue };
            let name = format!("{:#}", rustc_demangle::demangle(name));
            if !OwnSymbols::crate_of(&name).is_some_and(|owner| !NOT_THE_FIRMWARE.contains(&owner)) {
                continue;
            }
            let Some(section) = symbol.section_index().and_then(|index| file.section_by_index(index).ok()) else { continue };
            let Ok(section) = section.name() else { continue };
            let size = symbol.size();
            if section.starts_with(".text") || section.starts_with(".rodata") || section.starts_with(".data.rel.ro") {
                own.flash += size;
            } else if section.starts_with(".data") || section.starts_with(".tdata") {
                own.flash += size;
                own.ram += size;
            } else if section.starts_with(".bss") || section.starts_with(".tbss") {
                own.ram += size;
            }
        }
        Some(own)
    }

    /// The crate of a demangled Rust path: that of the type of an `impl`, or of the trait when the type names none.
    fn crate_of(path: &str) -> Option<&str> {
        let mut rest = path.trim_start_matches(['<', '&', '*', '[', '(']);
        for word in ["mut ", "const ", "dyn "] {
            rest = rest.trim_start_matches(word);
        }
        let end = rest.find(|letter: char| !(letter.is_alphanumeric() || letter == '_')).unwrap_or(rest.len());
        if end > 0 && rest[end..].starts_with("::") {
            return Some(&rest[..end]);
        }
        let (_, of_trait) = path.split_once(" as ")?;
        OwnSymbols::crate_of(of_trait)
    }
}

/// The marks of one run, kept on the firmware's thread.
pub struct LimitMarks {
    /// The chip.
    description: &'static ChipDescription,
    /// An address of the stack where the run started.
    base: usize,
    /// The deepest stack seen, in bytes under `base`.
    stack: u64,
    /// The highest peak of the heap seen.
    heap: u64,
}

impl LimitMarks {
    /// Reads the symbols of the library, which `start` then has at once: a large library takes longer than a watchdog.
    pub fn measure_library() {
        OwnSymbols::of_this_library();
    }

    /// The flash and the static RAM of the library, read as by `measure_library`, for a copy of it; `None` with no symbols.
    pub fn of_library() -> Option<[u64; 2]> {
        OwnSymbols::of_this_library().map(|own| [own.flash, own.ram])
    }

    /// Takes the numbers `of_library` gave in the library this code is a copy of: a copy has the same symbols.
    pub fn take_library(numbers: Option<[u64; 2]>) {
        OwnSymbols::kept().get_or_init(|| numbers.map(|[flash, ram]| OwnSymbols { flash, ram }));
    }

    /// The marks of a run on `description`, with the records of what the library itself takes. To be called on the
    /// firmware's thread, at its start.
    pub fn start(description: &'static ChipDescription) -> (LimitMarks, Vec<LimitRecord>) {
        FirmwareHeap::count_this_thread();
        let mut records: Vec<LimitRecord> = match OwnSymbols::of_this_library() {
            Some(own) => [
                LimitRecord::of(MemoryResource::Flash, own.flash, description),
                LimitRecord::of(MemoryResource::StaticRam, own.ram, description),
            ]
            .into_iter()
            .flatten()
            .collect(),
            None => [MemoryResource::Flash, MemoryResource::StaticRam]
                .into_iter()
                .filter_map(|resource| LimitRecord::unknown(resource, RecordState::NoSymbols, description))
                .collect(),
        };
        if FirmwareHeap::peak().is_none() {
            records.extend(LimitRecord::unknown(MemoryResource::Heap, RecordState::NotMeasured, description));
        }
        (LimitMarks { description, base: LimitMarks::stack_address(), stack: 0, heap: 0 }, records)
    }

    /// The records of the marks that rose since the last call: the stack is that of the caller.
    pub fn risen(&mut self) -> Vec<LimitRecord> {
        let mut records = Vec::new();
        // Read before the records are allocated.
        let heap = FirmwareHeap::peak();
        let depth = self.base.saturating_sub(LimitMarks::stack_address()) as u64;
        if depth > self.stack {
            self.stack = depth;
            records.extend(LimitRecord::of(MemoryResource::Stack, depth, self.description));
        }
        if let Some(peak) = heap.filter(|peak| *peak > self.heap) {
            self.heap = peak;
            records.extend(LimitRecord::of(MemoryResource::Heap, peak, self.description));
        }
        records
    }

    /// An address in the frame of this call.
    #[inline(never)]
    fn stack_address() -> usize {
        let here = 0_u8;
        std::ptr::from_ref(std::hint::black_box(&here)) as usize
    }
}

#[cfg(test)]
mod tests {
    use piperine_embedded::description::ChipDescription;

    use super::{LimitRecord, MemoryResource, OwnSymbols};

    #[test]
    fn a_record_is_the_hosts_bytes_against_a_limit_the_chip_gives() {
        assert_eq!(LimitRecord::of(MemoryResource::Heap, 1_500, &ChipDescription::GENERIC), None, "no limit, no record");
        let mut chip = ChipDescription::GENERIC;
        chip.limits.ram_bytes = Some(1_000);
        let record = LimitRecord::of(MemoryResource::Heap, 1_500, &chip).expect("the chip limits its RAM");
        assert_eq!((record.host_bytes, record.limit_bytes), (1_500, 1_000));
        assert!(record.state.starts_with("host bytes ("), "{}", record.state);
        let excess = record.excess().expect("1500 bytes are over 1000");
        assert!(excess.contains("1500 bytes on this host over the chip's 1000"), "{excess}");
        assert_eq!(LimitRecord::excess_in(&record.bytes()), Some((MemoryResource::Heap, excess)), "read back from its bytes");
        let at_the_limit = LimitRecord::of(MemoryResource::Heap, 1_000, &chip).expect("a record");
        assert_eq!(LimitRecord::excess_in(&at_the_limit.bytes()), None, "at the limit");
        // The crate a symbol is counted for.
        assert_eq!(OwnSymbols::crate_of("supply::control::Loop::step"), Some("supply"));
        assert_eq!(OwnSymbols::crate_of("<supply::Port as core::fmt::Write>::write_str"), Some("supply"));
        assert_eq!(OwnSymbols::crate_of("<&supply::Port as core::fmt::Debug>::fmt"), Some("supply"));
        assert_eq!(OwnSymbols::crate_of("<u8 as core::fmt::Display>::fmt"), Some("core"));
        assert_eq!(OwnSymbols::crate_of("memcpy"), None);
    }
}
