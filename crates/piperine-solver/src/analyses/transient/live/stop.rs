//! The move of a live transient's stop time (`transient/stop.rs`).

use piperine_analog_solver::error::Seconds;
use crate::analyses::transient::live::{LiveTransient, RunParts};
use crate::analyses::transient::TransientAnalysisOptions;
use crate::circuit::result::Result;
use piperine_analog_solver::error::{AnalogError, RunCode, SolverDomain};
use piperine_digital_solver::tick::DigitalTick;
use crate::analyses::transient::stop::*;

impl LiveTransient {
    /// Moves the stop of a run that got to its stop to the later time `stop`; nothing runs here. `max_step` is its largest
    /// step from there; for `None` it is the one the host wrote before, else `stop / 100`. A run that has not got to its
    /// stop, one the model finished and one that failed are refused, and so is a stop not after the last instant. A stop moved
    /// before anything ran after the last one can move again, to any later time.
    pub fn extend(&mut self, stop: f64, max_step: Option<f64>) -> Result<()> {
        self.refuse_failed()?;
        let Some(parts) = &mut self.parts else {
            return Err(LiveTransient::refused("the run has not got to its stop: it has not begun"));
        };
        if parts.protocol.is_finished() {
            return Err(LiveTransient::refused("the model finished the run: it has no later stop"));
        }
        let resolution = parts.digital.plan().resolution;
        let (now, now_tick) = parts.protocol.instant();
        let reached = resolution.tick_of(parts.solver.options.stop_time).is_ok_and(|tick| now_tick >= tick.0) || self.left_stop == Some(now_tick);
        if parts.protocol.is_inside_an_instant() || !reached {
            return Err(LiveTransient::refused(format!("the run is at t = {} and has not got to its stop, {}", piperine_analog_solver::error::Seconds(now), piperine_analog_solver::error::Seconds(parts.solver.options.stop_time))));
        }
        let Ok(DigitalTick(tick)) = resolution.tick_of(stop) else {
            return Err(AnalogError::run(RunCode::E0502, SolverDomain::Transient, format!("the stop time {stop} is outside the range of the tick count", stop = Seconds(stop))));
        };
        if tick <= now_tick {
            let [stop, now] = Seconds::apart(stop, now);
            return Err(LiveTransient::refused(format!("the stop {stop} is not after the last instant of the run, t = {now}")));
        }
        let written = max_step.or(self.written_step);
        let largest = StopTick::largest_step(written.unwrap_or(stop / 100.0), written.is_some(), resolution)?;
        self.written_step = written;
        self.left_stop = Some(now_tick);
        parts.move_stop(TransientAnalysisOptions::grid_time(stop, resolution.seconds_per_tick), tick, largest);
        Ok(())
    }
}

impl RunParts {
    /// The run ends at `stop`, the time of `tick`, with steps of at most `largest`: told to every part that holds the stop.
    fn move_stop(&mut self, stop: f64, tick: i64, largest: f64) {
        let options = &mut self.solver.options;
        options.stop_time = stop;
        options.max_time_step = largest;
        if options.min_time_step == TransientAnalysisOptions::SMALLEST_STEP {
            options.min_time_step = largest.min(TransientAnalysisOptions::SMALLEST_STEP);
        }
        self.solver.tfinal = stop;
        // the loop counts from the epoch, which the next step moves on when the run passed 2^52 ticks since
        let from_epoch = self.protocol.from_epoch(stop, tick);
        self.device.time_loop.move_stop(from_epoch, stop);
        // the budget of steps is of each stretch (§16.4 rule 1)
        self.device.begin_stretch();
        self.protocol.begin_stretch();
    }
}
