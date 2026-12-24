//! What the firmware takes of the chip's memory, as an estimate against the limits of its description.
//!
//! Flash and static RAM come from the symbols of the firmware's library, the stack from the deepest mark seen at a call,
//! and the heap from `FirmwareHeap`, where the library declares it; each is a record of `limits`, written at the start
//! and whenever it rises, so the last one of a resource is its row of the table.
//!
//! No number here measures the chip. `CALIBRATIONS` would hold the factor of each architecture with the firmwares it was
//! fitted on and its spread; none has been fitted, so every record says `not calibrated` and gives the host's own bytes.
//! The state of a record ends in the build of the library, `(debug)` or `(release)`, told by its debug assertions.
//!
//! What the host's symbols miss or add: constants the compiler gives no symbol are not counted, pointers are the host's,
//! and the heap counts what the simulator's own drivers allocate on the firmware's thread.

use std::sync::OnceLock;

use object::{Object, ObjectSection, ObjectSymbol};
use piperine_abi::layout::TextLeaf;
use piperine_embedded::description::{Architecture, ChipDescription};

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

/// The factors of one architecture, each in thousandths of a chip byte per host byte.
pub struct Calibration {
    /// The architecture.
    pub architecture: Architecture,
    /// Of code and constant data.
    pub flash_permille: u32,
    /// Of static data, stack and heap.
    pub ram_permille: u32,
    /// The firmwares the factors were fitted on.
    pub fitted_on: &'static [&'static str],
    /// The largest difference observed between an estimate and the real build, in percent.
    pub spread_percent: u32,
}

/// The factors fitted. None: no real build has been compared with its library.
pub const CALIBRATIONS: &[Calibration] = &[];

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

/// One record of the stream `limits`. A number that is not known is 0, and `state` says why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LimitRecord {
    /// The memory.
    pub resource: MemoryResource,
    /// The bytes on this host.
    pub host_bytes: u64,
    /// The estimate on the chip.
    pub estimated_bytes: u64,
    /// The chip's limit.
    pub limit_bytes: u64,
    /// `estimate`, `not calibrated`, `not measured`, `no symbols` or `no limit`, then the build.
    pub state: &'static str,
}

impl LimitRecord {
    /// The record of `host` bytes of `resource` on the chip of `description`.
    pub fn of(resource: MemoryResource, host: u64, description: &ChipDescription) -> LimitRecord {
        let limit = resource.limit(description);
        let factor = CALIBRATIONS.iter().find(|calibration| calibration.architecture == description.architecture).map(|calibration| {
            match resource {
                MemoryResource::Flash => calibration.flash_permille,
                _ => calibration.ram_permille,
            }
        });
        let (estimated, state) = match factor {
            None => (0, RecordState::NotCalibrated),
            Some(permille) => {
                let state = if limit.is_some() { RecordState::Estimate } else { RecordState::NoLimit };
                (host.saturating_mul(u64::from(permille)) / 1_000, state)
            }
        };
        LimitRecord { resource, host_bytes: host, estimated_bytes: estimated, limit_bytes: limit.map_or(0, u64::from), state: state.word() }
    }

    /// The record of a `resource` that has no number, in the state `state`.
    fn unknown(resource: MemoryResource, state: RecordState, description: &ChipDescription) -> LimitRecord {
        let limit = resource.limit(description).map_or(0, u64::from);
        LimitRecord { resource, host_bytes: 0, estimated_bytes: 0, limit_bytes: limit, state: state.word() }
    }

    /// What to say when the number is over the chip's limit: the estimate, or the host's bytes where no factor is known.
    pub fn excess(&self) -> Option<String> {
        LimitRecord::excess_of(self.resource, [self.host_bytes, self.estimated_bytes, self.limit_bytes])
    }

    /// `excess` of a record read back from its `bytes`, with its memory; `None` too when they are no record.
    pub fn excess_in(bytes: &[u8]) -> Option<(MemoryResource, String)> {
        let (counts, texts) = bytes.split_at_checked(3 * size_of::<u64>())?;
        let mut read = counts.chunks_exact(size_of::<u64>()).filter_map(|count| count.try_into().ok()).map(u64::from_le_bytes);
        let counts = [read.next()?, read.next()?, read.next()?];
        let name = TextLeaf::of(texts.get(..LIMIT_TEXT_BYTES)?).text().ok()?;
        let resource = MemoryResource::ALL.into_iter().find(|resource| resource.name() == name)?;
        LimitRecord::excess_of(resource, counts).map(|message| (resource, message))
    }

    /// The message of `excess` for the bytes of `resource` on the host, estimated and of the limit.
    fn excess_of(resource: MemoryResource, [host, estimated, limit]: [u64; 3]) -> Option<String> {
        let (bytes, kind) = if estimated > 0 { (estimated, "estimated") } else { (host, "on this host, not calibrated") };
        (limit > 0 && bytes > limit).then(|| format!("{}: {bytes} bytes ({kind}) over the chip's {limit}", resource.name()))
    }

    /// The record's bytes: `host`, `estimated` and `limit`, then `resource` and `state`.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes: Vec<u8> = [self.host_bytes, self.estimated_bytes, self.limit_bytes].iter().flat_map(|count| count.to_le_bytes()).collect();
        bytes.extend(TextLeaf::written(self.resource.name(), LIMIT_TEXT_BYTES));
        bytes.extend(TextLeaf::written(self.state, LIMIT_TEXT_BYTES));
        bytes
    }
}

/// How far a number can be trusted.
#[derive(Clone, Copy)]
enum RecordState {
    /// A factor gave an estimate.
    Estimate,
    /// No factor is known for the architecture.
    NotCalibrated,
    /// The library does not declare what measures it.
    NotMeasured,
    /// The library has no symbol table.
    NoSymbols,
    /// The description gives no limit.
    NoLimit,
}

impl RecordState {
    /// The word of the record, with the build of the library.
    fn word(self) -> &'static str {
        let (debug, release) = match self {
            RecordState::Estimate => ("estimate (debug)", "estimate (release)"),
            RecordState::NotCalibrated => ("not calibrated (debug)", "not calibrated (release)"),
            RecordState::NotMeasured => ("not measured (debug)", "not measured (release)"),
            RecordState::NoSymbols => ("no symbols (debug)", "no symbols (release)"),
            RecordState::NoLimit => ("no limit (debug)", "no limit (release)"),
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
            Some(own) => vec![
                LimitRecord::of(MemoryResource::Flash, own.flash, description),
                LimitRecord::of(MemoryResource::StaticRam, own.ram, description),
            ],
            None => [MemoryResource::Flash, MemoryResource::StaticRam]
                .map(|resource| LimitRecord::unknown(resource, RecordState::NoSymbols, description))
                .to_vec(),
        };
        if FirmwareHeap::peak().is_none() {
            records.push(LimitRecord::unknown(MemoryResource::Heap, RecordState::NotMeasured, description));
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
            records.push(LimitRecord::of(MemoryResource::Stack, depth, self.description));
        }
        if let Some(peak) = heap.filter(|peak| *peak > self.heap) {
            self.heap = peak;
            records.push(LimitRecord::of(MemoryResource::Heap, peak, self.description));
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
    use piperine_embedded::description::{Architecture, ChipDescription};

    use super::{LimitRecord, MemoryResource, OwnSymbols};

    #[test]
    fn an_architecture_without_a_factor_is_not_calibrated() {
        let architectures =
            [Architecture::Xtensa, Architecture::RiscV32, Architecture::ThumbV6, Architecture::ThumbV7, Architecture::Avr, Architecture::Host];
        for architecture in architectures {
            let mut chip = ChipDescription::GENERIC;
            chip.architecture = architecture;
            chip.limits.ram_bytes = Some(1_000);
            let record = LimitRecord::of(MemoryResource::Heap, 1_500, &chip);
            assert_eq!((record.host_bytes, record.estimated_bytes, record.limit_bytes), (1_500, 0, 1_000), "{architecture:?}");
            assert!(record.state.starts_with("not calibrated ("), "{architecture:?}: {}", record.state);
            let excess = record.excess().expect("1500 bytes are over 1000");
            assert!(excess.contains("1500 bytes (on this host, not calibrated) over the chip's 1000"), "{excess}");
            assert_eq!(LimitRecord::excess_in(&record.bytes()), Some((MemoryResource::Heap, excess)), "read back from its bytes");
            assert_eq!(LimitRecord::excess_in(&LimitRecord::of(MemoryResource::Heap, 1_000, &chip).bytes()), None, "at the limit");
        }
        // The crate a symbol is counted for.
        assert_eq!(OwnSymbols::crate_of("supply::control::Loop::step"), Some("supply"));
        assert_eq!(OwnSymbols::crate_of("<supply::Port as core::fmt::Write>::write_str"), Some("supply"));
        assert_eq!(OwnSymbols::crate_of("<&supply::Port as core::fmt::Debug>::fmt"), Some("supply"));
        assert_eq!(OwnSymbols::crate_of("<u8 as core::fmt::Display>::fmt"), Some("core"));
        assert_eq!(OwnSymbols::crate_of("memcpy"), None);
    }
}
