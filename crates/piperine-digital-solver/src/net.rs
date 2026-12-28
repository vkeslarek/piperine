//! What the engine knows of a net: its identity and its description, taken
//! from the pins bound to it. The owner assigns the ids.

use crate::shared_bytes::SharedBytes;
use crate::array::{ArrayInitialValue, ElementRuns};

/// A net of the design, numbered by the owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DigitalNetId(pub u32);

impl DigitalNetId {
    /// The first id that names a param inside a param net and not a net.
    pub const PARAMS: u32 = 1 << 31;

    /// Whether this id names a param inside a param net.
    pub fn is_param_field(self) -> bool {
        self.0 >= Self::PARAMS
    }
}

/// A discrete net holds bytes; an event net holds nothing and fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigitalNetKind {
    /// A net that holds a discrete value.
    Discrete,
    /// A net that signals firings without holding a value.
    Event,
}

/// One net, as the owner hands it to bind.
#[derive(Clone, Debug, PartialEq)]
pub struct DigitalNetSpec {
    /// The net name used in observations and diagnostics.
    pub name: String,
    /// Bytes held; 0 for an event net.
    pub size: u32,
    /// The alignment required by the net's value layout, in bytes.
    pub align: u32,
    /// Whether the net holds a value or signals events.
    pub kind: DigitalNetKind,
    /// P7: no `PREVIOUS`, no `CHANGED`, never keeps a microstep alive.
    pub quiet: bool,
    /// P7: delivers every commit as a record; implies `quiet`.
    pub record: bool,
    /// P7: a function cycle may pass through this net.
    pub relax: bool,
    /// The analog side reads this net (R4's boundary).
    pub analog_reads: bool,
    /// An operating-point variable of the host reads this net. Without `analog_reads` nothing of the solve does: a change of it is no
    /// time point and no jump.
    pub observed: bool,
    /// A `CROSS` watch writes this event net: what it reaches has the `crossing` horizon (ABI §7.1, Annex D).
    pub crossing: bool,
    /// A host write during a run is refused (P5).
    pub structural: bool,
    /// A param's pin: what it holds when an analysis starts is its value, not a change, so `CHANGED`
    /// is false and `PREVIOUS` is the value until the first `set` during the run (§5.3.1).
    pub param: bool,
    /// A commit site's least delay is read from this net (ABI §7.5): bind sets it, and a value the net starts with is
    /// held from the start, not committed.
    pub bounds_delay: bool,
    /// The first commit at (0, 0); empty for none. An array net holds one element's bytes (every element starts
    /// there) or every element's bytes.
    pub initial_value: Vec<u8>,
    /// The elements of an array net that start at bytes of their own, before `initial_value`: those of a pin on some of its
    /// elements alone (ABI §4.2).
    pub element_runs: ElementRuns,
    /// 0: one carrier. `>= 1`: an array net of this many elements of `size` bytes (ABI §4.2, §5.1).
    pub count: u64,
    /// An array net the analog side reads: the runs of its elements `(first, length)` the analog copy holds, in the order of the
    /// copy's slots. The engine hands the analog side those bytes only (`Store::analog_value`); an array net no analog function reads
    /// has none, and its elements are never copied (sparse storage, §5.1.8).
    pub analog_windows: Vec<(u64, u64)>,
    /// The param net of an instance (`param_block`): the params of the instance one after another, with the bytes it
    /// starts with, which nets that start alike share; `initial_value` is then empty. It keeps no previous bytes, for no
    /// function or reaction reads the change of a param that is in it.
    pub block: Option<SharedBytes>,
}

impl DigitalNetSpec {
    /// A discrete net of `size` bytes aligned to `align`.
    pub fn discrete(name: &str, size: u32, align: u32) -> DigitalNetSpec {
        DigitalNetSpec {
            name: name.to_string(),
            size,
            align,
            kind: DigitalNetKind::Discrete,
            quiet: false,
            record: false,
            relax: false,
            analog_reads: false,
            observed: false,
            crossing: false,
            structural: false,
            param: false,
            bounds_delay: false,
            initial_value: Vec::new(),
            element_runs: ElementRuns::default(),
            count: 0,
            analog_windows: Vec::new(),
            block: None,
        }
    }

    /// The bytes the net starts with: a param net's, or `initial_value`.
    pub fn initial(&self) -> &[u8] {
        self.block.as_deref().unwrap_or(&self.initial_value)
    }

    /// Whether a variable of the host is all that reads this net on the analog side.
    pub fn is_only_observed(&self) -> bool {
        self.observed && !self.analog_reads
    }

    /// An array net of `count` elements of `size` bytes each, aligned to `align`.
    pub fn array(name: &str, size: u32, align: u32, count: u64) -> DigitalNetSpec {
        DigitalNetSpec { count, ..DigitalNetSpec::discrete(name, size, align) }
    }

    /// An event net.
    pub fn event(name: &str) -> DigitalNetSpec {
        DigitalNetSpec { kind: DigitalNetKind::Event, ..DigitalNetSpec::discrete(name, 0, 1) }
    }

    /// The bytes elements `first..first + length` of the array net start at, one after the other.
    pub fn initial_elements(&self, first: u64, length: u64) -> Vec<u8> {
        let shared = ArrayInitialValue::of(&self.initial_value, self.size);
        (first..first + length).flat_map(|element| self.element_runs.initial(element, self.size).unwrap_or_else(|| shared.element(element, self.size)).iter().copied()).collect()
    }

    /// Whether the net keeps no change detection (`QUIET`, and `RECORD` implies it).
    pub fn is_quiet(&self) -> bool {
        self.quiet || self.record
    }
}
