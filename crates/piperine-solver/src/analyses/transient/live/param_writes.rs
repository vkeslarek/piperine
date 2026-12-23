//! The params a host sets in one write of a live run (§23.1 rule 6): every `where` they reach is judged once, over the final
//! values, and a refusal writes none of them.

use piperine_digital_solver::engine::EngineShadow;
use piperine_digital_solver::net::DigitalNetId;

use super::{ActAt, GivenAction, HostWork, LiveAction, LiveTransient, NetId};
use crate::circuit::instance::{ParamWrite, WriteRefusal};

/// The net and the bytes of each param of a write.
pub(super) type WriteTargets = Vec<(DigitalNetId, Vec<u8>)>;

impl LiveTransient {
    /// Whether `writes` can be made now as one, changing nothing: each value fits its param, every `where` passes over the
    /// final values, those written at this instant before and not committed yet among them, and no instance needs another shape.
    pub fn check_together(&self, writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        let targets = self.write_targets(writes)?;
        let due = self.due_params.iter().filter(|(net, _)| !targets.iter().any(|(written, _)| written == net));
        let judged: Vec<(DigitalNetId, u32, &[u8])> = due.chain(&targets).map(|(net, bytes)| (*net, 0, bytes.as_slice())).collect();
        match self.engine().shadow_together(&judged).map_err(|error| WriteRefusal::Failed(LiveTransient::refused(error.to_string())))? {
            EngineShadow::Accept => Ok(()),
            EngineShadow::Refused { check } => Err(WriteRefusal::Where { check }),
            EngineShadow::Reshape { instance } => Err(WriteRefusal::Reshape { instance }),
        }
    }

    /// Makes `writes` as one at `at`, as [`LiveTransient::act`] makes one. For now every `where` is judged first. For a later
    /// time the caller judged them already ([`LiveTransient::check_together`] with the other writes due by then): what a
    /// `where` reads is what stands at that time, not now.
    pub fn set_together(&mut self, writes: &[ParamWrite], at: ActAt) -> Result<(), WriteRefusal> {
        self.refuse_failed().map_err(WriteRefusal::Failed)?;
        if self.parts.is_none() {
            return self.set_before(writes, at);
        }
        if at == ActAt::Now {
            self.check_together(writes)?;
        }
        let works = self.inside_works(writes)?;
        let Some(parts) = self.parts.take() else {
            return Err(WriteRefusal::Failed(LiveTransient::refused("the run holds no state to write to")));
        };
        if parts.protocol.is_finished() {
            self.parts = Some(parts);
            return Err(WriteRefusal::Failed(LiveTransient::refused("the model finished the run: no action is taken after it")));
        }
        let time = match at {
            ActAt::Now => None,
            ActAt::Time(time) => Some(time),
        };
        let (outcome, parts) = self.with_protocol(parts, None, |protocol| protocol.act_judged(&works, time));
        self.parts = Some(parts);
        outcome.map_err(WriteRefusal::Failed)?;
        if at == ActAt::Now {
            self.keep_due(writes)?;
        }
        Ok(())
    }

    /// Keeps `writes` as due at the next microstep, in place of what the same params were given at this instant before.
    fn keep_due(&mut self, writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        let targets = self.write_targets(writes)?;
        self.due_params.retain(|(net, _)| !targets.iter().any(|(written, _)| written == net));
        self.due_params.extend(targets);
        Ok(())
    }

    /// [`LiveTransient::set_together`] before the first call: for the start the circuit keeps the writes, for a later time the
    /// run is given them when it begins.
    fn set_before(&mut self, writes: &[ParamWrite], at: ActAt) -> Result<(), WriteRefusal> {
        let later = match at {
            ActAt::Now => None,
            ActAt::Time(time) => {
                let tick = self.digital_plan().resolution.tick_of(time).map_err(|error| WriteRefusal::Failed(LiveTransient::refused(error.to_string())))?;
                (tick.0 > self.start_tick()).then_some(time)
            }
        };
        let Some(time) = later else {
            self.circuit.set_together(writes)?;
            // a structural param binds the circuit again
            return self.offer_again().map_err(WriteRefusal::Failed);
        };
        self.inside_works(writes)?;
        for ParamWrite { path, param, value } in writes {
            let action = LiveAction::Set { path: path.clone(), param: param.clone(), value: value.clone() };
            self.given.push(GivenAction { time: Some(time), action, net: None, judged: true });
        }
        Ok(())
    }

    /// The commit of each of `writes` inside the run; a structural param is refused, for its instances would have to be
    /// created again.
    fn inside_works(&self, writes: &[ParamWrite]) -> Result<Vec<HostWork>, WriteRefusal> {
        let nets = &self.digital_plan().nets;
        let targets = self.write_targets(writes)?;
        if let Some(index) = targets.iter().position(|(net, _)| nets[net.0 as usize].structural) {
            let error = LiveTransient::refused(format!("`{}.{}` is structural: it does not change inside a transient", writes[index].path, writes[index].param));
            return Err(WriteRefusal::Value { index, error });
        }
        Ok(targets.into_iter().map(|(net, bytes)| HostWork::Commit { net: NetId(net.0), bytes }).collect())
    }

    /// The net and the bytes of each of `writes`: a param no pin holds and a value that does not fit are refused, naming the
    /// place of the write.
    fn write_targets(&self, writes: &[ParamWrite]) -> Result<WriteTargets, WriteRefusal> {
        let target = |write: &ParamWrite| {
            let net = *self.circuit.abi.names.params.get(&(write.path.clone(), write.param.clone())).ok_or_else(|| "no device pin holds that param".to_string())?;
            let layout = self.digital_plan().net_layout(net).ok_or_else(|| "it has no layout".to_string())?;
            write.value.encode(layout).map(|bytes| (net, bytes))
        };
        let refused = |index: usize, why: String| WriteRefusal::Value { index, error: LiveTransient::refused(format!("`{}.{}`: {why}", writes[index].path, writes[index].param)) };
        writes.iter().enumerate().map(|(index, write)| target(write).map_err(|why| refused(index, why))).collect()
    }
}
