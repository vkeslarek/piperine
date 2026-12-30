//! The two loud failures of the digital scheduler. `Display` is the message
//! text the owner wraps into its own error type.

use piperine_abi::seconds::Seconds;
use std::fmt;

use piperine_abi::caller::CallError;

use crate::tick::DigitalTick;

/// A failure to bind or execute the digital engine.
#[derive(Debug, Clone, PartialEq)]
pub enum DigitalError {
    /// More delta cycles than the cap at one evaluation time.
    DeltaCycleLimit {
        /// The maximum number of delta cycles.
        limit: usize,
        /// The evaluation time at which the limit was exceeded.
        time: f64,
    },
    /// The DAG-ordered evaluation's back-edge loop did not settle.
    DagNotConverged {
        /// The number of iterations attempted.
        iterations: usize,
        /// The evaluation time at which convergence failed.
        time: f64,
    },
    /// E0502: a time that is not a representable count of ticks.
    TickRange {
        /// The diagnostic code.
        code: &'static str,
        /// The time in seconds that cannot be represented as ticks.
        seconds: f64,
        /// The path of the instance whose commit or `at` asked for the time; empty when none did.
        instance: String,
        /// The statement index, of the commit or of the `at` arming, in the calling reaction.
        statement: u32,
        /// The tick of the instant the statement ran at.
        tick: i64,
        /// Whether the statement is an `at` arming its time; else it is a commit.
        arms: bool,
    },
    /// E0435: a commit made with a NaN delay.
    NanDelay {
        /// The diagnostic code.
        code: &'static str,
        /// The path of the instance making the commit.
        instance: String,
        /// The statement index in the calling reaction.
        statement: u32,
    },
    /// E0501: an instant that did not go quiet; the nets still changing.
    NotQuiet {
        /// The diagnostic code.
        code: &'static str,
        /// The tick of the instant that did not go quiet.
        tick: i64,
        /// The names of nets still changing.
        nets: Vec<String>,
    },
    /// A relaxing cycle that still moved after its bounded passes (spec §8.2.3 step 4; ABI §8.2, §8.3, §9.1): the loop's drives, in name order. The run stops; no level is made up.
    Unsettled {
        /// The diagnostic code.
        code: &'static str,
        /// The tick at which the cycle failed to settle.
        tick: i64,
        /// The names of the loop's drives, in name order.
        drives: Vec<String>,
    },
    /// A device returned `FAULT` (or `RESHAPE` outside the parameter cone), or
    /// the engine caught a commit that breaks its statement's promise.
    Fault {
        /// The device or engine fault code.
        code: u32,
        /// The diagnostic text describing the fault.
        message: String,
        /// The tick at which the fault occurred.
        tick: i64,
        /// The path of the instance associated with the fault.
        instance: String,
    },
    /// A bind rule failed; `rule` is the name of the rule of ABI §9 or §10 it breaks, `what` the pins or
    /// functions that break it.
    Bind {
        /// The name of the failed bind rule.
        rule: &'static str,
        /// The pins or functions that break the rule.
        what: Vec<String>,
    },
    /// A construct the engine does not run yet.
    Unsupported {
        /// The construct the engine cannot run.
        what: &'static str,
    },
    /// P0010: something of the design that a derivative reaches and that can carry none, refused by name.
    NoGradient {
        /// What it is, by its name in the design, and why.
        what: String,
    },
    /// A defect in how a run with gradients is driven, which no design causes.
    BrokenGradients {
        /// What was not given or not kept.
        what: String,
    },
    /// A host write the engine refuses; nothing changed.
    HostWrite {
        /// The name of the destination net.
        net: String,
        /// The reason the write was refused.
        reason: &'static str,
    },
}

impl DigitalError {
    /// The refusal of what a run with gradients cannot carry: `what` names it.
    pub(crate) fn gradients(what: String) -> DigitalError {
        DigitalError::NoGradient { what }
    }

    /// What no design can cause in a run with gradients: `what` says what was not given or not kept.
    pub(crate) fn broken_gradients(what: String) -> DigitalError {
        DigitalError::BrokenGradients { what }
    }

    /// The `Fault` of a device call that failed with `error` at `tick`, in the instance at path `instance`.
    pub(crate) fn device_fault(error: CallError, tick: DigitalTick, instance: &str) -> DigitalError {
        DigitalError::Fault { code: error.code, message: error.message, tick: tick.0, instance: instance.to_string() }
    }
}

impl fmt::Display for DigitalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DigitalError::DeltaCycleLimit { limit, time } => write!(
                f,
                "Delta cycle limit ({limit}) exceeded at t={time}. Possible combinational loop."
            ),
            DigitalError::DagNotConverged { iterations, time } => write!(
                f,
                "DAG digital eval: back-edge loop did not converge in {iterations} iters at t={time}"
            ),
            DigitalError::TickRange { code, seconds, instance, statement, tick, arms } => {
                write!(f, "{code}: {} is outside the range of the tick count", Seconds(*seconds))?;
                if instance.is_empty() {
                    return Ok(());
                }
                let what = if *arms { "`at`" } else { "commit" };
                write!(f, " in the {what} (statement {statement}) of `{instance}` at tick {tick}")
            }
            DigitalError::NanDelay { code, instance, statement } => {
                write!(f, "{code}: NaN delay in statement {statement} of `{instance}`")
            }
            DigitalError::Unsettled { code, tick, drives } => {
                write!(f, "{code}: the loop at tick {tick} did not settle; its drives: {}", drives.join(", "))
            }
            DigitalError::NotQuiet { code, tick, nets } => {
                write!(f, "{code}: the instant at tick {tick} did not go quiet; still changing: {}", nets.join(", "))
            }
            DigitalError::Fault { code, message, tick, instance } => {
                write!(f, "fault {code} in `{instance}` at tick {tick}: {message}")
            }
            DigitalError::Bind { rule, what } => write!(f, "bind rule {rule} broken: {}", what.join("; ")),
            DigitalError::Unsupported { what } => write!(f, "unsupported: {what}"),
            DigitalError::NoGradient { what } => write!(f, "P0010: {what}"),
            DigitalError::BrokenGradients { what } => write!(f, "internal error in the gradients of the digital side: {what}"),
            DigitalError::HostWrite { net, reason } => write!(f, "host write to net `{net}` refused: {reason}"),
        }
    }
}

impl std::error::Error for DigitalError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_is_the_scheduler_message_text() {
        let e = DigitalError::DeltaCycleLimit { limit: 1000, time: 1.5 };
        assert_eq!(e.to_string(), "Delta cycle limit (1000) exceeded at t=1.5. Possible combinational loop.");
        let e = DigitalError::DagNotConverged { iterations: 7, time: 2.0 };
        assert_eq!(e.to_string(), "DAG digital eval: back-edge loop did not converge in 7 iters at t=2");
    }
}
