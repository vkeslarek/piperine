//! The named `u32` constants of the specification (ABI §1.2) and the groups of them (`status`, `leaf`, `aspect`, the
//! linkage, the tables and the flags), with the named values that stand where an index or an element is expected.

// ─── Constants ──────────────────────────────────────────────────────────────

/// The `plus`/`minus` of a term that names the reference node.
pub const GROUND: u32 = u32::MAX;
/// The ABI major; it is the exported symbol's suffix.
pub const MAJOR: u32 = 1;
/// The ABI minor this crate implements.
pub const MINOR: u32 = 0;
/// The one exported symbol of a library.
pub const SYMBOL: &str = "piperine_abi_1";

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
    /// UTF-8 text: one byte per element, `count` the capacity, zero-padded; a reader stops at the first zero (ABI §1.6).
    pub const TEXT: u32 = 12;
    /// A text by its place: an unsigned 32-bit index into the texts the producer kept for the field (ABI §1.7). The solvers and the
    /// owner deliver it unchanged and read none of it.
    pub const TEXT_INDEX: u32 = 13;
}

/// The status a call returns (ABI Annex A, concept 13).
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

/// `WHOLE_ARRAY`: the `element` of a read that holds every element of an array as an array view (ABI §7.1).
pub const WHOLE_ARRAY: u64 = u64::MAX;
/// `SESSION_DEFAULT`: the index that stands for the session's own tolerance or bound (ABI §6).
pub const SESSION_DEFAULT: u32 = u32::MAX - 1;
/// `NO_LEAST_DELAY`: the `minimum_delay` of a commit site that promises nothing (ABI §7.5).
pub const NO_LEAST_DELAY: u32 = u32::MAX - 2;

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
    /// The analysis in course is a DC sweep: a DC analysis of more than its one operating point (§11.1.1).
    pub const ANALYSIS_DC_SWEEP: u32 = 14;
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
    /// Keeps the accepted history of the value and adds its convolution with the device's kernel (ABI §6.1.1).
    pub const CONVOLUTION: u32 = 4;
    /// Adds the value the term's function wrote at the last accepted solution, kept by the solver from there on (ABI §6.1.2).
    pub const LAST_ACCEPTED: u32 = 5;
}

/// `delay_interpolation::*` (ABI §6.1): how a `DELAY` term reads its history between two accepted points.
pub mod delay_interpolation {
    /// The line through the two neighbouring points.
    pub const LINEAR: u32 = 1;
    /// The quadratic through the two neighbouring points and the point before them.
    pub const QUADRATIC: u32 = 2;
    /// The quadratic, or the line where the quadratic value leaves the range of the three points.
    pub const MIXED: u32 = 3;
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
    /// The lag at which the solver asks for the kernel of a `CONVOLUTION` term.
    pub const TERM_KERNEL_LAG: u32 = 25;
    /// The second integral of the kernel of a `CONVOLUTION` term at the lag.
    pub const TERM_KERNEL_VALUE: u32 = 26;
    /// The integral of the kernel of a `CONVOLUTION` term: its gain for a constant value.
    pub const TERM_STEADY_GAIN: u32 = 27;
    /// The frequency response of the kernel of a `CONVOLUTION` term: the real part, then the imaginary.
    pub const TERM_RESPONSE: u32 = 28;
    /// What a term that names no pin, and whose operator keeps a history, gives at the solution read.
    pub const TERM_OUTPUT: u32 = 29;
}

/// `function_flag::*` (ABI §7).
pub mod function_flag {
    /// The function writes a limit and the terms that depend on it in one call.
    pub const OWNS_LIMIT_CORRECTION: u32 = 1;
}

/// `reaction_flag::*` (ABI §7).
pub mod reaction_flag {
    /// The reaction's effect cannot be undone: the solver runs it once, at the accepted analog time.
    pub const IRREVERSIBLE: u32 = 1;
}

/// `commit_site_flag::*` (ABI §7).
pub mod commit_site_flag {
    /// Each commit through the site removes every pending commit of the site.
    pub const REPLACES_PENDING: u32 = 1;
}
