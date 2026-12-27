//! How the analyses reach convergence: the escalation of an operating point (plain Newton, gmin stepping, source
//! stepping) and the timestep controller of a transient.
//!
//! Both are fixed: the escalation is the provided methods of [`HomotopyDriver`], which a driver gets by saying how it
//! solves, and the controller is [`PiController`]. Their numeric schedules are in [`configuration`](crate::configuration).

use ndarray::Array1;
use crate::configuration::{GminSchedule, Schedules, SourceSchedule, StepperGains, TraceFlags};
use crate::error::{AnalogError, Result};

/// The two bounds a transient stepper clamps `dt` into: what it reads of the
/// analysis options.
#[derive(Debug, Clone, Copy)]
pub struct StepLimits {
    /// Lower bound on the proposed transient timestep.
    pub min_time_step: f64,
    /// Upper bound on the proposed transient timestep.
    pub max_time_step: f64,
}

/// Proportional-Integral timestep controller — the default TR-BDF2 stepper.
/// Replaces the reactive LTE stepper: instead of shrinking `dt` sharply when
/// an element's local error spikes, it smooths `dt` from the **global** truncation
/// LTE and the previous error, so `dt` does not thrash on stiff transients.
///
/// The law is the standard adaptive form
/// `dt_{n+1} = dt_n · (target/lte)^p`, where the exponent `p` combines a
/// proportional gain `kp` with an integral correction on the error history:
/// `p = kp + ki·(lte − lte_prev)/lte`. `target = 1` (the truncation estimate is
/// already normalized by tolerance). The result is clamped to a safe per-step
/// range and `[dt_min, dt_max]`. A rejection resets the error memory so the
/// retry is not biased. All gains live in [`StepperGains`].
#[derive(Default)]
pub struct PiController {
    /// Gains and per-step factors used to choose the next timestep.
    pub gains: StepperGains,
    prev_error: Option<f64>,
}

impl PiController {
    /// The next timestep after an accepted step. `lte` is the normalized global error from `TrBdf2::state_lte`
    /// (~1.0 = at tolerance); `dt_actual` is the step this one used.
    pub fn propose_time_step(
        &mut self,
        lte: f64,
        dt_actual: f64,
        limits: &StepLimits,
    ) -> f64 {
        // No error signal (non-reactive step, or history too short): grow dt
        // toward dt_max without biasing the PI memory.
        if !lte.is_finite() || lte <= 0.0 {
            self.prev_error = None;
            return (dt_actual * self.gains.grow_factor).clamp(limits.min_time_step, limits.max_time_step);
        }
        // Exponent: proportional gain + integral correction on error history.
        //
        // Both the relative-change bound and the `max(0.0)` floor are load
        // bearing, and for the same reason: the law `factor = lte^(-p)` is
        // only monotone in the error while `p >= 0`. `de` is normalized by the
        // *current* `lte`, so a step whose error IMPROVES sharply (lte falling
        // 20x is routine right after a switching edge) yields `de ≈ -19` and
        // `p = 0.7 + 0.4·(-19) = -6.9`. With the usual `lte < 1` of a
        // well-resolved step, `lte^(6.9)` is astronomically small and clamps to
        // the 0.2 shrink floor — the controller cuts `dt` hardest exactly when
        // accuracy is best. Paired with the 1.5 growth cap that asymmetry is a
        // ratchet: `dt` walks down to `dt_min` over a few hundred steps with
        // zero rejections (the accept gate is happy — the error is tiny), and
        // the run stops terminating in any useful time.
        //
        // Bounding `de` to +/-1 keeps the integral term a correction rather
        // than a sign flip, and flooring `p` at 0 makes "better error" never
        // mean "smaller step". With the default gains `p` lands in [0.3, 1.1].
        let p = match self.prev_error {
            Some(prev) => {
                let de = ((lte - prev) / lte.max(1e-30)).clamp(-1.0, 1.0);
                (self.gains.proportional_gain + self.gains.integral_gain * de).max(0.0)
            }
            None => self.gains.proportional_gain, // first accepted step: proportional only
        };
        self.prev_error = Some(lte);
        // (target/lte)^p: error above tolerance (lte > 1) shrinks dt.
        let (lo, hi) = self.gains.factor_clamp;
        let factor = lte.powf(-p).clamp(lo, hi);
        (dt_actual * factor).clamp(limits.min_time_step, limits.max_time_step)
    }

    /// The smaller step to retry a rejected one of `failed_dt` with.
    pub fn reject_time_step(
        &mut self,
        failed_dt: f64,
        limits: &StepLimits,
    ) -> f64 {
        // Aggressive backtracking: a failed step (Newton non-convergence or
        // LTE-reject) means the local dynamics are too fast for this dt, so
        // cut hard and let the PI regrow on the accepts that follow. The ÷8
        // default reaches a workable dt in one retry instead of the timid ÷2
        // cascade.
        self.prev_error = None;
        (failed_dt / self.gains.reject_divisor).max(limits.min_time_step)
    }

    /// The previous error, or nothing before the first accepted step: what a run re-entered from a captured step
    /// [`resume`](Self::resume)s with.
    pub fn memory(&self) -> Option<f64> {
        self.prev_error
    }

    /// Restores what [`memory`](Self::memory) captured.
    pub fn resume(&mut self, memory: Option<f64>) {
        self.prev_error = memory;
    }
}

/// The solve of an operating point: a driver gives the plain-Newton solve and the two SPICE homotopy scales, and
/// gets the escalation over them. The DC solver implements this.
pub trait HomotopyDriver {
    /// Solve plain Newton from the current warm start, with whatever homotopy
    /// scales are set. `Ok` is the converged solution.
    fn newton(&mut self) -> Result<Array1<f64>>;

    /// Set the extra node-to-ground conductance (gmin stepping). `0.0` disables.
    fn set_gmin_extra(&mut self, g: f64);

    /// Set the forced-source scale (source stepping). `1.0` is full strength.
    fn set_source_scale(&mut self, s: f64);

    /// The smallest meaningful extra conductance — the real device gmin,
    /// floored — below which gmin stepping has effectively reached zero.
    fn gmin_floor(&self) -> f64;

    /// Snapshot every element's non-accept-gated state before an attempt: plain Newton or a homotopy strategy can dirty device-internal
    /// state (the limiter) before failing; the next attempt must start from the
    /// pre-failure checkpoint, not the dirty rejected-attempt state. Default
    /// no-op — a driver whose devices have no `SUPPORTS_ROLLBACK` pays nothing.
    fn checkpoint_devices(&mut self) {}

    /// Restore elements to the snapshot from the last
    /// [`checkpoint_devices`](Self::checkpoint_devices) before retrying with
    /// the next homotopy parameter. Default no-op.
    fn restore_devices(&mut self) {}

    /// SPICE gmin stepping: converge an easy, diagonally-dominant version of the circuit (large node-to-ground
    /// conductance), then ramp that conductance to 0, warm-starting each step. The standard homotopy for stiff
    /// coupled-junction operating points that plain Newton oscillates on.
    fn gmin_stepping(&mut self, schedule: &GminSchedule, trace: &TraceFlags) -> Result<Array1<f64>> {
        // Ramp until the extra conductance is negligible next to the real gmin.
        let floor = self.gmin_floor() * schedule.floor_margin;
        // Start very easy (100 mS to ground) and drop a decade per step, with
        // adaptive back-off: a step that won't converge raises the conductance
        // again (smaller decrements) instead of giving up. Bounded so a truly
        // non-convergent circuit still terminates.
        let mut g = schedule.start_conductance;
        let mut factor = schedule.decade_factor;
        let mut converged_any = false;
        for _ in 0..schedule.max_steps {
            self.set_gmin_extra(g);
            let result = self.newton();
            if trace.gmin {
                trace.sink.write(format!("GMIN step g={g:.3e} -> {}", if result.is_ok() { "ok" } else { "fail" }));
            }
            match result {
                Ok(_) => {
                    converged_any = true;
                    if g <= floor {
                        break;
                    }
                    factor = (factor * schedule.relax_growth).min(schedule.relax_cap); // relax faster once it's easy
                    g *= factor;
                }
                Err(err) => {
                    if !converged_any {
                        // Couldn't even converge the easiest problem — give up.
                        self.set_gmin_extra(0.0);
                        return Err(err);
                    }
                    factor = (factor * schedule.backoff_growth).min(schedule.backoff_cap); // back off: raise g, shrink step
                    g /= factor;
                }
            }
        }
        // Final solve with the extra conductance removed — the true operating
        // point, warm-started from the last stepped solution.
        self.set_gmin_extra(0.0);
        if trace.gmin {
            trace.sink.write("GMIN final solve at gmin_extra=0".to_string());
        }
        self.newton()
    }

    /// SPICE source stepping: ramp the forced-source scale 0 → 1, warm-starting each step. At scale 0 every source is
    /// off and the circuit converges trivially; raising it tracks the solution continuously to the true operating
    /// point. A small knee shunt conditions the exponential turn-on where source stepping alone stalls, then is itself
    /// ramped out so the final answer is exact.
    fn source_stepping(&mut self, schedule: &SourceSchedule, trace: &TraceFlags) -> Result<Array1<f64>> {
        // A real shunt conductance (1 µS) conditions the exponential turn-on
        // knee (the BJT/MOS threshold), held through the source ramp then itself
        // ramped to 0 (a nested gmin step) so the final answer is exact.
        let knee_gmin = schedule.knee_gmin;
        let mut scale = 0.0_f64;
        let mut step = schedule.start_step;
        let mut last_ok = 0.0_f64;
        self.set_source_scale(0.0);
        self.set_gmin_extra(knee_gmin);
        // Solve the fully-off circuit first (trivial).
        let mut sol = self.newton();
        for _ in 0..schedule.max_steps {
            if sol.is_ok() {
                last_ok = scale;
                if scale >= 1.0 {
                    break;
                }
                step = (step * schedule.step_growth).min(schedule.step_cap);
                scale = (last_ok + step).min(1.0);
            } else {
                // Back off toward the last converged scale.
                step *= schedule.backoff_factor;
                if step < schedule.min_step {
                    self.set_source_scale(1.0);
                    self.set_gmin_extra(0.0);
                    return sol; // give up with the failure
                }
                scale = last_ok + step;
            }
            self.set_source_scale(scale);
            if trace.source {
                trace.sink.write(format!("SRC step scale={scale:.4} step={step:.4}"));
            }
            sol = self.newton();
        }
        // Full source strength reached with the knee shunt still in. Ramp the
        // shunt out (a nested gmin step, warm-started) so the final answer is
        // exact.
        self.set_source_scale(1.0);
        let mut g = knee_gmin;
        while g > self.gmin_floor() * schedule.floor_margin {
            g *= schedule.knee_decay;
            self.set_gmin_extra(g);
            if self.newton().is_err() {
                break;
            }
        }
        self.set_gmin_extra(0.0);
        self.newton()
    }

    /// The operating point: plain Newton, then gmin stepping, then source stepping (which finds the solution branch gmin
    /// stepping can miss), else the last failure. Each attempt is bracketed by a device-state checkpoint: a failed one
    /// restores device-internal state (limiter) before the next retries from the last accepted point. A cancel is not a
    /// failure to converge: nothing is tried after it.
    fn operating_point(&mut self, trace: &TraceFlags) -> Result<Convergence> {
        let schedules = Schedules::default();
        self.checkpoint_devices();
        let plain = self.newton();
        let plain = match plain {
            Ok(solution) => return Ok(Convergence { solution, homotopy: None }),
            Err(error) => error,
        };
        self.restore_devices();
        if matches!(plain, AnalogError::Cancelled { .. }) {
            return Err(plain);
        }
        self.checkpoint_devices();
        let stepped = match self.gmin_stepping(&schedules.gmin, trace) {
            Ok(solution) => return Ok(Convergence { solution, homotopy: Some("gmin-stepping") }),
            Err(error) => error,
        };
        self.restore_devices();
        if matches!(stepped, AnalogError::Cancelled { .. }) {
            return Err(stepped);
        }
        self.checkpoint_devices();
        let solution = self.source_stepping(&schedules.source, trace).inspect_err(|_| self.restore_devices())?;
        Ok(Convergence { solution, homotopy: Some("source-stepping") })
    }
}

/// An operating point and how it was reached: the DC driver copies the homotopy's name into the owner's `SolverStats`.
pub struct Convergence {
    /// Converged values of the analog unknowns.
    pub solution: Array1<f64>,
    /// The homotopy that converged; `None` when plain Newton sufficed.
    pub homotopy: Option<&'static str>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{AnalogError, SolverDomain};

    /// A controller resumed from another's memory proposes what that one proposes next, bit for bit,
    /// after one accept (`prev_error` set) and after several.
    #[test]
    fn the_pi_controller_resumes_its_memory() {
        let limits = StepLimits { min_time_step: 1e-15, max_time_step: 1e-3 };
        let errors = [0.3, 2.5, 0.7, 1.4, 0.05, 0.9];
        let mut fresh_resumed = PiController::default();
        fresh_resumed.resume(PiController::default().memory());
        assert_eq!(fresh_resumed.memory(), None, "no accept yet: nothing to resume");
        let mut original = PiController::default();
        for (i, lte) in errors.iter().enumerate() {
            original.propose_time_step(*lte, 1e-6 * (i as f64 + 1.0), &limits);
            let mut resumed = PiController::default();
            resumed.resume(original.memory());
            let (next_lte, dt) = (errors[(i + 1) % errors.len()] * 1.37, 2.3e-6);
            let (a, b) = (original.propose_time_step(next_lte, dt, &limits), resumed.propose_time_step(next_lte, dt, &limits));
            assert_eq!(a.to_bits(), b.to_bits(), "after {} accepts", i + 1);
        }
        // A controller that had accepted once differs from a fresh one: the memory is not a no-op.
        let mut warm = PiController::default();
        warm.propose_time_step(0.3, 1e-6, &limits);
        let mut cold = PiController::default();
        assert_ne!(warm.propose_time_step(2.0, 1e-6, &limits).to_bits(), cold.propose_time_step(2.0, 1e-6, &limits).to_bits());
    }

    /// fails when the scripted predicate says so.
    struct ScriptedDriver {
        source_scale: f64,
        gmin_extra: f64,
        calls: Vec<(f64, f64)>,
        fail: Box<dyn Fn(f64, usize) -> bool>,
    }

    impl ScriptedDriver {
        fn new(fail: impl Fn(f64, usize) -> bool + 'static) -> Self {
            Self { source_scale: 1.0, gmin_extra: 0.0, calls: Vec::new(), fail: Box::new(fail) }
        }
    }

    impl HomotopyDriver for ScriptedDriver {
        fn newton(&mut self) -> Result<Array1<f64>> {
            let n = self.calls.len();
            self.calls.push((self.source_scale, self.gmin_extra));
            if (self.fail)(self.source_scale, n) {
                Err(AnalogError::simple(SolverDomain::Dc, "scripted non-convergence"))
            } else {
                Ok(Array1::zeros(1))
            }
        }
        fn set_gmin_extra(&mut self, g: f64) {
            self.gmin_extra = g;
        }
        fn set_source_scale(&mut self, s: f64) {
            self.source_scale = s;
        }
        fn gmin_floor(&self) -> f64 {
            1e-12
        }
    }

    /// A flag that is on writes the line it always printed, byte for byte, to the sink the policy
    /// owns; the first gmin step starts at `start_conductance`.
    #[test]
    fn a_trace_line_reaches_the_sink_with_the_bytes_the_flag_printed() {
        let sink = crate::configuration::TraceSink::memory();
        let trace = TraceFlags { gmin: true, sink: sink.clone(), ..TraceFlags::default() };
        let mut driver = ScriptedDriver::new(|_, _| false);
        driver.gmin_stepping(&Schedules::default().gmin, &trace).expect("an all-converging driver succeeds");
        let lines = sink.lines();
        assert_eq!(lines.first().map(String::as_str), Some("GMIN step g=1.000e-1 -> ok"));
        assert_eq!(lines.last().map(String::as_str), Some("GMIN final solve at gmin_extra=0"));
    }

    /// cktop.c ramp semantics: the schedule starts fully off (scale 0),
    /// raises the scale monotonically to full strength, holds the knee shunt
    /// through the ramp, then ramps the shunt out — the last solve is the
    /// exact problem (scale 1, no extra conductance).
    #[test]
    fn source_stepping_ramp_schedule() {
        let mut driver = ScriptedDriver::new(|_, _| false);
        driver.source_stepping(&Schedules::default().source, &TraceFlags::default()).expect("all-converging driver must succeed");

        let calls = &driver.calls;
        assert_eq!(calls[0], (0.0, 1e-6), "ramp starts fully off, knee shunt in");
        // Phase 1: the source ramp, under the constant knee shunt.
        let ramp: Vec<f64> = calls.iter().take_while(|(_, g)| *g == 1e-6).map(|(s, _)| *s).collect();
        assert!(ramp.windows(2).all(|w| w[0] <= w[1]), "ramp is monotone: {ramp:?}");
        assert_eq!(*ramp.last().unwrap(), 1.0, "ramp reaches full strength");
        // Phase 2: the knee shunt itself is ramped out at full source strength.
        let tail = &calls[ramp.len()..];
        assert!(
            tail.iter().all(|&(s, g)| s == 1.0 && g < 1e-6),
            "knee ramp-out runs at full source strength: {tail:?}"
        );
        assert_eq!(*calls.last().unwrap(), (1.0, 0.0), "final solve is the exact problem");
    }

    /// Back-off: a step that fails is retried closer to the last converged
    /// scale (warm start preserved), and the ramp still reaches 1.0 once the
    /// hard region is passable.
    #[test]
    fn source_stepping_backs_off_after_failure() {
        // A transient hard region: scales above 0.55 fail for the first 6
        // newton calls, then converge.
        let mut driver = ScriptedDriver::new(|scale, n| scale > 0.55 && n < 6);
        driver.source_stepping(&Schedules::default().source, &TraceFlags::default()).expect("transient hard region must be passable");

        let calls = &driver.calls;
        let first_fail = calls
            .iter()
            .position(|&(s, _)| s > 0.55)
            .expect("the schedule must have attempted the hard region");
        assert!(
            calls[first_fail + 1].0 < calls[first_fail].0,
            "a failed step must back off toward the last converged scale: {calls:?}"
        );
        assert_eq!(*calls.last().unwrap(), (1.0, 0.0), "still reaches the exact problem");
    }

    /// A permanently impassable region exhausts the back-off (step < 1e-6)
    /// and gives up with the failure, leaving the driver restored to the
    /// exact problem (scale 1, no shunt).
    #[test]
    fn source_stepping_gives_up_when_backoff_exhausts() {
        let mut driver = ScriptedDriver::new(|scale, _| scale > 0.5);
        let result = driver.source_stepping(&Schedules::default().source, &TraceFlags::default());
        assert!(result.is_err(), "impassable ramp must report non-convergence");
        assert_eq!(driver.source_scale, 1.0, "source scale restored");
        assert_eq!(driver.gmin_extra, 0.0, "shunt removed");
    }

    /// Warm-start reuse: every solve in the plan runs on the *same* driver
    /// state — successful scales form one non-decreasing chain (no restart
    /// from scratch after a converged step).
    #[test]
    fn source_stepping_warm_start_chain() {
        let mut driver = ScriptedDriver::new(|scale, n| scale > 0.55 && n < 6);
        driver.source_stepping(&Schedules::default().source, &TraceFlags::default()).unwrap();
        let ramp_ok: Vec<f64> = driver
            .calls
            .iter()
            .enumerate()
            .filter(|&(n, &(s, _))| !(s > 0.55 && n < 6))
            .take_while(|&(_, &(_, g))| g > 0.0)
            .map(|(_, &(s, _))| s)
            .collect();
        assert!(
            ramp_ok.windows(2).all(|w| w[0] <= w[1]),
            "converged scales must form one warm-started chain: {ramp_ok:?}"
        );
    }
}
