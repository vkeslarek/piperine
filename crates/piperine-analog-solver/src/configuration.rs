//! The solver's config home: every tunable schedule/gain/trace knob as typed,
//! defaulted, documented fields. This module is **data** — no logic beyond
//! construction. `GminSchedule`/`SourceSchedule` parameterize the homotopy
//! strategies (owned by [`ConvergencePlan`](crate::convergence::ConvergencePlan)),
//! `StepperGains` parameterizes the transient step controller, and `TraceFlags`
//! carries the diagnostic toggles that used to be read from `PIPERINE_TRACE_*`
//! env vars inline. Every default equals the literal it replaced (parity).

use std::io::Write;
use std::sync::{Arc, Mutex};

/// Gmin-stepping homotopy schedule (SPICE gmin stepping). The defaults are the
/// literals that used to live inline in `GminStepping::converge`.
#[derive(Debug, Clone, Copy)]
pub struct GminSchedule {
    /// Starting extra conductance to ground (100 mS — the "easy" problem).
    pub start_conductance: f64,
    /// Initial multiplicative step (one decade per converged solve).
    pub decade_factor: f64,
    /// Growth applied to the step factor after each converged solve.
    pub relax_growth: f64,
    /// Cap on the relaxed step factor.
    pub relax_cap: f64,
    /// Growth applied to the step factor when a solve fails (back-off: raise
    /// g, shrink the step).
    pub backoff_growth: f64,
    /// Cap on the backed-off step factor.
    pub backoff_cap: f64,
    /// Bound on stepping iterations so a truly non-convergent circuit still
    /// terminates.
    pub max_steps: usize,
    /// Stop ramping once the extra conductance is below `gmin_floor ×` this
    /// margin (negligible next to the real device gmin).
    pub floor_margin: f64,
}

impl Default for GminSchedule {
    fn default() -> Self {
        Self {
            start_conductance: 0.1,
            decade_factor: 0.1,
            relax_growth: 1.3,
            relax_cap: 0.5,
            backoff_growth: 3.0,
            backoff_cap: 0.7,
            max_steps: 200,
            floor_margin: 10.0,
        }
    }
}

/// Source-stepping homotopy schedule (SPICE source stepping). The defaults are
/// the literals that used to live inline in `SourceStepping::converge`.
#[derive(Debug, Clone, Copy)]
pub struct SourceSchedule {
    /// Shunt conductance conditioning the exponential turn-on knee (the
    /// BJT/MOS threshold), held through the ramp then itself ramped out.
    pub knee_gmin: f64,
    /// First source-scale increment.
    pub start_step: f64,
    /// Growth applied to the step after each converged solve.
    pub step_growth: f64,
    /// Cap on the grown step.
    pub step_cap: f64,
    /// Factor a failed step shrinks by (back-off toward the last converged
    /// scale).
    pub backoff_factor: f64,
    /// Below this step the back-off is exhausted and the strategy gives up.
    pub min_step: f64,
    /// Bound on ramping iterations.
    pub max_steps: usize,
    /// The nested knee ramp-out stops once the shunt is below `gmin_floor ×`
    /// this margin.
    pub floor_margin: f64,
    /// Multiplicative decay of the nested knee ramp-out (one decade per
    /// converged solve).
    pub knee_decay: f64,
}

impl Default for SourceSchedule {
    fn default() -> Self {
        Self {
            knee_gmin: 1e-6,
            start_step: 0.1,
            step_growth: 1.5,
            step_cap: 0.25,
            backoff_factor: 0.5,
            min_step: 1e-6,
            max_steps: 300,
            floor_margin: 10.0,
            knee_decay: 0.1,
        }
    }
}

/// The two homotopy schedules as one family — the config a [`ConvergencePlan`]
/// owns and hands to each [`HomotopyStrategy`] it drives.
///
/// [`ConvergencePlan`]: crate::convergence::ConvergencePlan
/// [`HomotopyStrategy`]: crate::convergence::HomotopyStrategy
#[derive(Debug, Clone, Copy, Default)]
pub struct Schedules {
    /// Schedule for the extra conductance in gmin stepping.
    pub gmin: GminSchedule,
    /// Schedule for the source-scale ramp and its conditioning conductance.
    pub source: SourceSchedule,
}

/// The factors of the transient step controller ([`ErrorController`](crate::convergence::ErrorController)).
#[derive(Debug, Clone, Copy)]
pub struct StepperGains {
    /// The share of the step the error allows that is proposed. The error falls with its cube, so a half aims at an eighth of
    /// the tolerance: the tolerance bounds one step, and the errors of the steps of a time constant add up.
    pub safety_factor: f64,
    /// The power of the step the truncation error grows with: 3 for TR-BDF2.
    pub error_order: f64,
    /// dt growth when there is no usable error signal (non-reactive step or
    /// short history).
    pub grow_factor: f64,
    /// Divisor applied to a rejected step (aggressive backtracking).
    pub reject_divisor: f64,
    /// The least and the greatest factor one accepted step changes the next by.
    pub factor_clamp: (f64, f64),
}

impl Default for StepperGains {
    fn default() -> Self {
        Self {
            safety_factor: 0.5,
            error_order: 3.0,
            grow_factor: 1.5,
            reject_divisor: 8.0,
            factor_clamp: (0.2, 1.5),
        }
    }
}

/// Diagnostic trace toggles. Replaces the inline
/// `PIPERINE_TRACE_{GMIN,SRC,TRAN}` env reads: the env vars seed the flags via
/// [`TraceFlags::from_environment`], and the code paths read the typed fields.
/// Default-off, matching the previous unset-env behavior.
#[derive(Debug, Clone, Default)]
pub struct TraceFlags {
    /// Trace gmin-stepping solves (`PIPERINE_TRACE_GMIN`).
    pub gmin: bool,
    /// Trace source-stepping ramp steps (`PIPERINE_TRACE_SRC`).
    pub source: bool,
    /// Trace transient LTE rejections (`PIPERINE_TRACE_TRAN`).
    pub transient: bool,
    /// Read the clock around assembly and the linear solve and report both totals
    /// (`PIPERINE_TRACE_TIMING`). Off, no clock is read and both totals stay 0.
    pub timing: bool,
    /// Where an enabled trace writes its lines; standard error unless a host chose otherwise.
    pub sink: TraceSink,
}

/// Where the lines of a trace go.
#[derive(Debug, Clone, Default)]
pub enum TraceSink {
    /// Standard error, one line each.
    #[default]
    StandardError,
    /// Memory: a host (or a test) reads the lines back with [`lines`](TraceSink::lines).
    Memory(Arc<Mutex<Vec<String>>>),
}

impl TraceSink {
    /// An empty memory sink.
    pub fn memory() -> Self {
        TraceSink::Memory(Arc::new(Mutex::new(Vec::new())))
    }

    /// Writes one trace line.
    pub fn write(&self, line: String) {
        match self {
            TraceSink::StandardError => {
                // a closed standard error has nowhere to report to
                let _ = writeln!(std::io::stderr(), "{line}");
            }
            TraceSink::Memory(lines) => {
                if let Ok(mut held) = lines.lock() {
                    held.push(line);
                }
            }
        }
    }

    /// The lines a memory sink holds, oldest first; none for standard error.
    pub fn lines(&self) -> Vec<String> {
        match self {
            TraceSink::StandardError => Vec::new(),
            TraceSink::Memory(lines) => lines.lock().map(|held| held.clone()).unwrap_or_default(),
        }
    }
}

impl TraceFlags {
    /// Seed the flags from the `PIPERINE_TRACE_{GMIN,SRC,TRAN,TIMING}` env vars
    /// (present = on), preserving the pre-config toggle mechanism.
    pub fn from_environment() -> Self {
        Self {
            gmin: std::env::var("PIPERINE_TRACE_GMIN").is_ok(),
            source: std::env::var("PIPERINE_TRACE_SRC").is_ok(),
            transient: std::env::var("PIPERINE_TRACE_TRAN").is_ok(),
            timing: std::env::var("PIPERINE_TRACE_TIMING").is_ok(),
            sink: TraceSink::StandardError,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parity by construction: every config default equals the inline literal
    /// it replaces.
    #[test]
    fn defaults_equal_the_literals_they_replace() {
        let gmin = GminSchedule::default();
        assert_eq!(gmin.start_conductance, 0.1);
        assert_eq!(gmin.decade_factor, 0.1);
        assert_eq!(gmin.relax_growth, 1.3);
        assert_eq!(gmin.relax_cap, 0.5);
        assert_eq!(gmin.backoff_growth, 3.0);
        assert_eq!(gmin.backoff_cap, 0.7);
        assert_eq!(gmin.max_steps, 200);
        assert_eq!(gmin.floor_margin, 10.0);

        let source = SourceSchedule::default();
        assert_eq!(source.knee_gmin, 1e-6);
        assert_eq!(source.start_step, 0.1);
        assert_eq!(source.step_growth, 1.5);
        assert_eq!(source.step_cap, 0.25);
        assert_eq!(source.backoff_factor, 0.5);
        assert_eq!(source.min_step, 1e-6);
        assert_eq!(source.max_steps, 300);
        assert_eq!(source.floor_margin, 10.0);
        assert_eq!(source.knee_decay, 0.1);

        let gains = StepperGains::default();
        assert_eq!(gains.safety_factor, 0.5);
        assert_eq!(gains.error_order, 3.0);
        assert_eq!(gains.grow_factor, 1.5);
        assert_eq!(gains.reject_divisor, 8.0);
        assert_eq!(gains.factor_clamp, (0.2, 1.5));

        // Tracing is default-off (the previous unset-env behavior); the env
        // vars only seed the flags through `from_environment`.
        let trace = TraceFlags::default();
        assert!(!trace.gmin);
        assert!(!trace.source);
        assert!(!trace.transient);
    }
}
