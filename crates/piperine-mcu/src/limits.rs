//! What the firmware takes of the chip's memory, as an estimate against the limits of its description.
//!
//! Flash and static RAM come from the symbols of the firmware's library, the stack from the deepest mark seen at a call,
//! and the heap from `FirmwareHeap`, where the library declares it; each is a record of `limits`, written at the start
//! and whenever it rises, so the last one of a resource is its row of the table.

// Read by `LimitMarks::start`: the symbols of the library, and their names.
use object as _;
use piperine_abi::layout::TextLeaf;
use piperine_embedded::description::ChipDescription;
use rustc_demangle as _;

/// The bytes of the texts `resource` and `state` of a record of `limits`.
pub const LIMIT_TEXT_BYTES: usize = 24;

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
    /// The word of the record.
    pub fn name(self) -> &'static str {
        match self {
            MemoryResource::Flash => "flash",
            MemoryResource::StaticRam => "static ram",
            MemoryResource::Stack => "stack",
            MemoryResource::Heap => "heap",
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
    /// `estimate`, `not calibrated`, `not measured` or `no limit`.
    pub state: &'static str,
}

impl LimitRecord {
    /// The record's bytes: `host`, `estimated` and `limit`, then `resource` and `state`.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes: Vec<u8> = [self.host_bytes, self.estimated_bytes, self.limit_bytes].iter().flat_map(|count| count.to_le_bytes()).collect();
        bytes.extend(TextLeaf::written(self.resource.name(), LIMIT_TEXT_BYTES));
        bytes.extend(TextLeaf::written(self.state, LIMIT_TEXT_BYTES));
        bytes
    }
}

/// The marks of one run, kept on the firmware's thread.
pub struct LimitMarks;

impl LimitMarks {
    /// The marks of a run on `description`, with the records of what the library itself takes.
    pub fn start(_description: &'static ChipDescription) -> (LimitMarks, Vec<LimitRecord>) {
        panic!("not built yet (mcu-toolkit T62): the estimate of the limits")
    }

    /// The records of the marks that rose since the last call: the stack is that of the caller.
    pub fn risen(&mut self) -> Vec<LimitRecord> {
        panic!("not built yet (mcu-toolkit T62): the marks of the stack and the heap")
    }
}
