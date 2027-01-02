//! Where each operator runs: the unit its frame is merged into (Appendix C.1.1). An operator is an instance with a
//! path of its own; that its code runs with its placer's is a choice of the plan, no rule of the source. The choice is one: a frame goes
//! where its placer goes, into the fused unit of a domain or the device of the placer, so an operator never keeps its placer out of a
//! domain by being one, and is never left out for itself.

use std::collections::BTreeMap;

use piperine_ir::{InstanceId, Ir};

use super::exclusion::{FusionCandidates, InstanceStanding};
use super::FusedDomainPlan;

/// The unit a frame runs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameUnit {
    /// The fused unit of the domain of this index.
    Domain(usize),
    /// The device of the placer, which stays on the solver's own engine.
    Device(InstanceId),
    /// No unit: the placer has nothing that runs in the digital engine and no device.
    Inert,
}

/// The frame of one operator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergedFrame {
    /// The path of the operator.
    pub path: String,
    /// The instance that places it, whose body holds its code.
    pub placer: InstanceId,
    /// The unit it runs in.
    pub unit: FrameUnit,
}

/// The frame of every operator of a design.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MergedFrames {
    frames: Vec<MergedFrame>,
}

impl MergedFrames {
    /// The frame of each operator of `ir`, given the unit of its placer in `domains` and `standings`.
    pub(super) fn of(ir: &Ir, domains: &[FusedDomainPlan], standings: &FusionCandidates) -> MergedFrames {
        let held: BTreeMap<InstanceId, usize> = domains.iter().enumerate().flat_map(|(k, domain)| domain.domain.members.iter().map(move |member| (*member, k))).collect();
        let mut frames = Vec::new();
        for placer in ir.instances() {
            let unit = Self::unit_of(placer.id(), &held, standings);
            frames.extend(ir.operators_of(placer).map(|operator| MergedFrame { path: operator.path(), placer: placer.id(), unit }));
        }
        MergedFrames { frames }
    }

    /// The unit `placer` runs in.
    fn unit_of(placer: InstanceId, held: &BTreeMap<InstanceId, usize>, standings: &FusionCandidates) -> FrameUnit {
        if let Some(domain) = held.get(&placer) {
            return FrameUnit::Domain(*domain);
        }
        match standings.standing(placer) {
            InstanceStanding::Inert => FrameUnit::Inert,
            _ => FrameUnit::Device(placer),
        }
    }

    /// Every frame, by placer in the order of the instances.
    pub fn all(&self) -> &[MergedFrame] {
        &self.frames
    }

    /// The frame of the operator at `path`; `None` when `path` names none.
    pub fn at(&self, path: &str) -> Option<&MergedFrame> {
        self.frames.iter().find(|frame| frame.path == path)
    }
}
