//! The named `u32` constants of the contract and the groups of them (`kind`, `role`, `part`, ...).

// ─── Constants ──────────────────────────────────────────────────────────────

/// `Function.elements`/`Reaction.elements`: a read of every element of an array pin, as an [`ArrayView`].
pub const WHOLE: u64 = u64::MAX;
/// The `plus`/`minus` of a term that names the reference node.
pub const GROUND: u32 = u32::MAX;
/// A tolerance or bound index meaning "the session default".
pub const DEFAULT: u32 = u32::MAX - 1;
/// The ABI major; it is the exported symbol's suffix.
pub const MAJOR: u32 = 1;
/// The ABI minor this crate implements.
pub const MINOR: u32 = 0;
/// The one exported symbol of a library.
pub const SYMBOL: &str = "piperine_abi_1";

/// `Pin.kind`.
pub mod kind {
    /// A continuous unknown with an equation row.
    pub const CONTINUOUS: u32 = 1;
    /// A discrete net holding layout-defined bytes.
    pub const DISCRETE: u32 = 2;
    /// An event net that fires when written and holds no value.
    pub const EVENT: u32 = 3;
}

/// `Pin.role`.
pub mod role {
    /// A pin bound by position in the netlist.
    pub const PORT: u32 = 1;
    /// A parameter pin bound by name in the netlist.
    pub const PARAM: u32 = 2;
    /// A pin bound to a design-wide session net.
    pub const GLOBAL: u32 = 3;
    /// A private net allocated by the solver.
    pub const PRIVATE: u32 = 4;
}

/// `Pin.global`, for role `GLOBAL`.
pub mod global {
    /// The session temperature.
    pub const TEMPERATURE: u32 = 1;
    /// The session's time resolution.
    pub const RESOLUTION: u32 = 2;
    /// Whether the current analysis is DC.
    pub const DC: u32 = 3;
    /// Whether the current analysis is transient.
    pub const TRAN: u32 = 4;
    /// Whether the current analysis is AC.
    pub const AC: u32 = 5;
    /// Whether the current analysis is noise.
    pub const NOISE: u32 = 6;
    /// The event fired at the start of an analysis sequence.
    pub const START: u32 = 7;
    /// The event fired after the solution settles.
    pub const SETTLE: u32 = 8;
    /// The host's session parameter called `Pin.name`.
    pub const NAMED: u32 = 9;
    /// Whether the run set its temperature, a `BIT`: `1` when it did, `0` when the `TEMPERATURE` pin holds the
    /// session's default. Appended in place (`MINOR` 0).
    pub const TEMPERATURE_GIVEN: u32 = 10;
}

/// `Pin.flags` bits.
pub mod pin_flag {
    /// A pin whose host writes during a run are refused because they change structure.
    pub const STRUCTURAL: u32 = 1 << 0;
    /// A pin that may be left unbound.
    pub const OPTIONAL: u32 = 1 << 1;
    /// The pin supplies an initial value.
    pub const HAS_INIT: u32 = 1 << 2;
    /// The pin names a Boolean check for host writes.
    pub const HAS_CHECK: u32 = 1 << 3;
    /// A state pin without change tracking or function reads.
    pub const QUIET: u32 = 1 << 4;
    /// A quiet pin whose commits are delivered to the host as records.
    pub const RECORD: u32 = 1 << 5;
    /// A pin through which a discrete function dependency cycle may pass.
    pub const RELAX: u32 = 1 << 6;
}

/// `Field.leaf`.
pub mod leaf {
    /// A Boolean leaf.
    pub const BOOL: u32 = 1;
    /// An unsigned 8-bit integer leaf.
    pub const U8: u32 = 2;
    /// An unsigned 16-bit integer leaf.
    pub const U16: u32 = 3;
    /// An unsigned 32-bit integer leaf.
    pub const U32: u32 = 4;
    /// An unsigned 64-bit integer leaf.
    pub const U64: u32 = 5;
    /// A signed 8-bit integer leaf.
    pub const I8: u32 = 6;
    /// A signed 16-bit integer leaf.
    pub const I16: u32 = 7;
    /// A signed 32-bit integer leaf.
    pub const I32: u32 = 8;
    /// A signed 64-bit integer leaf.
    pub const I64: u32 = 9;
    /// A 32-bit floating-point leaf.
    pub const F32: u32 = 10;
    /// A 64-bit floating-point leaf.
    pub const F64: u32 = 11;
}

/// `Term.op`.
pub mod op {
    /// Add the term value directly to the equation row.
    pub const FLOW: u32 = 1;
    /// Add the time derivative of the term value to the equation row.
    pub const DDT: u32 = 2;
    /// Add the delayed term value to the equation row.
    pub const DELAY: u32 = 3;
}

/// `Input.kind` (held inputs).
pub mod input {
    /// A Newton-iteration limited value.
    pub const LIMIT: u32 = 1;
    /// A noise source input with a power spectral density.
    pub const NOISE: u32 = 2;
    /// An AC stimulus input with a complex phasor.
    pub const STIM: u32 = 3;
}

/// `Watch.kind`.
pub mod watch {
    /// A named value exposed to the host at an accepted solution.
    pub const VAR: u32 = 1;
    /// A crossing value that fires an event when it rises through zero.
    pub const CROSS: u32 = 2;
    /// A value limiting the next transient step.
    pub const CAP: u32 = 3;
    /// A record read at each evaluation of its function.
    pub const TRACE: u32 = 4;
}

/// `Cell.kind`.
pub mod cell {
    /// A cell addressing a pin.
    pub const PIN: u32 = 1;
    /// A cell addressing an analog term.
    pub const TERM: u32 = 2;
    /// A cell addressing a held input.
    pub const INPUT: u32 = 3;
    /// A cell addressing a watch.
    pub const WATCH: u32 = 4;
    /// A cell addressing a solver-supplied ambient input.
    pub const AMBIENT: u32 = 5;
}

/// `Cell.part` (abi.md §4.1).
pub mod part {
    /// The current value of the addressed cell.
    pub const VALUE: u32 = 1;
    /// A discrete pin's value before its most recent change.
    pub const PREVIOUS: u32 = 2;
    /// Whether a pin changed or an event fired in the current microstep.
    pub const CHANGED: u32 = 3;
    /// The delay time written for a delay term.
    pub const TIME: u32 = 4;
    /// The last held value of a limit input.
    pub const LAST: u32 = 5;
    /// Whether a limit's last value is absent, accepted, or from the previous iteration.
    pub const AGE: u32 = 6;
    /// The proposed, unlimited value written for a limit input.
    pub const PROPOSED: u32 = 7;
    /// The limited value written for a limit input.
    pub const LIMITED: u32 = 8;
    /// The power spectral density written for a noise input.
    pub const PSD: u32 = 9;
    /// The real component written for an AC stimulus.
    pub const RE: u32 = 10;
    /// The imaginary component written for an AC stimulus.
    pub const IM: u32 = 11;
}

/// `Cell.index` of an `AMBIENT` cell (abi.md §4.2).
pub mod ambient {
    /// The time of the solve or instant, or zero where time does not exist.
    pub const TIME: u32 = 1;
    /// The sweep frequency, or zero outside a frequency sweep.
    pub const FREQ: u32 = 2;
    /// Whether this is an equilibrium solve or one of its instants.
    pub const STATIC: u32 = 3;
    /// The conductance continuation value.
    pub const GMIN: u32 = 4;
    /// The source-scaling continuation value.
    pub const SOURCE_SCALE: u32 = 5;
    /// The last tick not after the instant.
    pub const TICK: u32 = 6;
    /// The last tick through which the reaction's inputs cannot change.
    pub const HORIZON: u32 = 7;
}

/// `Function.flags` bits.
pub mod fn_flag {
    /// The function supplies its own correction for the limits it writes with terms.
    pub const OWNS_CORRECTION: u32 = 1 << 0;
}

/// `Reaction.flags` bits.
pub mod reaction_flag {
    /// The reaction cannot be rolled back and requires an analog landing before it runs.
    pub const IRREVERSIBLE: u32 = 1 << 0;
}

/// `Statement.flags` bits.
pub mod statement_flag {
    /// Every commit from the statement is delayed by at least `min_after`.
    pub const LATER: u32 = 1 << 0;
    /// A commit removes all pending commits of the same statement and byte range.
    pub const REPLACE: u32 = 1 << 1;
}

/// The status a call returns (abi.md §1, concept 13).
pub mod status {
    /// The call succeeded.
    pub const OK: u32 = 1;
    /// The call failed with a device-supplied diagnostic.
    pub const FAULT: u32 = 2;
    /// The current shape does not fit the parameter values.
    pub const RESHAPE: u32 = 3;
    /// The reaction requests that the analysis end at its instant.
    pub const FINISH: u32 = 4;
}

