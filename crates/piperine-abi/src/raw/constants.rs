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


// ─── The constants of the specification (ABI Parts I to III) ────────────────
//
// Beside the present groups until the raw layout flips: the groups the specification names that the present
// contract has no equal of, and the three named values of its own spelling.

/// `WHOLE_ARRAY`: the `element` of a read that holds every element of an array as an array view (ABI §7.1).
pub const WHOLE_ARRAY: u64 = u64::MAX;
/// `SESSION_DEFAULT`: the index that stands for the session's own tolerance or bound (ABI §6).
pub const SESSION_DEFAULT: u32 = u32::MAX - 1;

/// `discrete_pin_flag::*` (ABI §4.2).
pub mod discrete_pin_flag {
    /// The store keeps no previous value and no change for the net.
    pub const UNTRACKED: u32 = 1;
    /// Every commit to the net is delivered to the host as a record.
    pub const RECORD_STREAM: u32 = 2;
    /// A dependency loop among digital functions may pass through the net.
    pub const RELAXED_LOOP_ALLOWED: u32 = 4;
    /// The net refuses a host write during a run.
    pub const STRUCTURAL: u32 = 8;
    /// The pin is a where condition.
    pub const WHERE_CONDITION: u32 = 16;
}

/// `linkage_kind::*` (ABI §5).
pub mod linkage_kind {
    /// A net of the instance's own.
    pub const PRIVATE: u32 = 1;
    /// The net of the netlist's connection number `port_position`.
    pub const PORT: u32 = 2;
    /// A net the host writes under the pin's name.
    pub const PARAMETER: u32 = 3;
    /// The run's temperature.
    pub const TEMPERATURE: u32 = 4;
    /// Whether the run set its temperature.
    pub const TEMPERATURE_GIVEN: u32 = 5;
    /// The time resolution, in seconds.
    pub const RESOLUTION: u32 = 6;
    /// The analysis in course is a DC analysis.
    pub const ANALYSIS_DC: u32 = 7;
    /// The analysis in course is a transient.
    pub const ANALYSIS_TRANSIENT: u32 = 8;
    /// The analysis in course is an AC analysis.
    pub const ANALYSIS_AC: u32 = 9;
    /// The analysis in course is a noise analysis.
    pub const ANALYSIS_NOISE: u32 = 10;
    /// Fires once when an analysis starts from initial values.
    pub const START: u32 = 11;
    /// Fires in the settle phase of a time point.
    pub const SETTLE: u32 = 12;
    /// The session parameter whose name is the pin's name.
    pub const SESSION_PARAMETER: u32 = 13;
}

/// `linkage_flag::*` (ABI §5.4).
pub mod linkage_flag {
    /// The pin is absent, and reads as zero bytes, when nothing provides its net.
    pub const OPTIONAL: u32 = 1;
}

/// `term_operator::*` (ABI §6.1).
pub mod term_operator {
    /// Adds the value.
    pub const DIRECT: u32 = 1;
    /// Differentiates the value in time.
    pub const TIME_DERIVATIVE: u32 = 2;
    /// Uses the value as it was a delay earlier.
    pub const DELAY: u32 = 3;
}

/// `small_signal_source_kind::*` (ABI §6.3).
pub mod small_signal_source_kind {
    /// A spectral density.
    pub const NOISE: u32 = 1;
    /// The real and imaginary part of a phasor.
    pub const STIMULUS: u32 = 2;
}

/// `aspect::*` (ABI §7.1).
pub mod aspect {
    /// The iterate of a continuous pin.
    pub const CONTINUOUS_PIN_VALUE: u32 = 1;
    /// The bytes of a discrete pin.
    pub const DISCRETE_PIN_VALUE: u32 = 2;
    /// The bytes of a discrete pin before its latest change.
    pub const DISCRETE_PIN_PREVIOUS: u32 = 3;
    /// Whether a discrete pin changed in this microstep.
    pub const DISCRETE_PIN_CHANGED: u32 = 4;
    /// Whether an event pin fired in this microstep.
    pub const EVENT_PIN_FIRED: u32 = 5;
    /// The value of a term.
    pub const TERM_VALUE: u32 = 6;
    /// The delay of a `DELAY` term.
    pub const TERM_DELAY: u32 = 7;
    /// The value held for the present iteration of a limit.
    pub const LIMIT_VALUE: u32 = 8;
    /// The value a limit held before this iteration.
    pub const LIMIT_PREVIOUS: u32 = 9;
    /// How old the value a limit holds is.
    pub const LIMIT_AGE: u32 = 10;
    /// The value a limit's device proposes.
    pub const LIMIT_PROPOSED: u32 = 11;
    /// The value of a small-signal source, which reads as zero.
    pub const SMALL_SIGNAL_SOURCE_VALUE: u32 = 12;
    /// The strength of a small-signal source.
    pub const SMALL_SIGNAL_SOURCE_STRENGTH: u32 = 13;
    /// The value of a crossing.
    pub const CROSSING_VALUE: u32 = 14;
    /// The value of an operating-point variable.
    pub const OPERATING_POINT_VARIABLE_VALUE: u32 = 15;
    /// The record of a trace.
    pub const TRACE_RECORD: u32 = 16;
    /// The time of the solve or instant.
    pub const TIME: u32 = 17;
    /// The frequency of the sweep point.
    pub const FREQUENCY: u32 = 18;
    /// Whether the solve is an equilibrium solve.
    pub const EQUILIBRIUM: u32 = 19;
    /// The continuation conductance.
    pub const MINIMUM_CONDUCTANCE: u32 = 20;
    /// The continuation scale of the independent sources.
    pub const SOURCE_SCALE: u32 = 21;
    /// The last tick not after the instant.
    pub const TICK: u32 = 22;
    /// The last tick through which nothing a reaction reads can change.
    pub const HORIZON: u32 = 23;
    /// A bound on the next transient step.
    pub const STEP_BOUND: u32 = 24;
}

/// `function_flag::*` (ABI §7).
pub mod function_flag {
    /// The function writes a limit and the terms that depend on it in one call.
    pub const OWNS_LIMIT_CORRECTION: u32 = 1;
}

/// `commit_site_flag::*` (ABI §7).
pub mod commit_site_flag {
    /// Each commit through the site removes every pending commit of the site.
    pub const REPLACES_PENDING: u32 = 1;
}
