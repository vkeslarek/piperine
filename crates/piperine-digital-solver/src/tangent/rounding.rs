//! Where the code of a device rounds a real it reads on its way to what it writes: to an `f16`, an `f32` or an `f128`, whose
//! derivative no difference tells, because the step of the difference is rounded away with the rest. The owner knows it from the
//! compiler of the device; a derivative is lost there only when what is rounded moves.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::difference::{CallOutput, CallReads};
use super::{CarrierTangents, TangentCause};

/// A call of a device, by its index in the instance's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoundedCall {
    /// A definition or a `resolve`.
    Function(u32),
    /// A reaction.
    Reaction(u32),
}

/// A read that a call rounds before it writes what it computes from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoundedSite {
    /// The position of the instance in the plan.
    pub instance: u32,
    /// The call.
    pub call: RoundedCall,
    /// The position of the read in those of the call.
    pub read: u32,
    /// The position of the write in those of the function, or the statement of the reaction.
    pub write: u32,
    /// Whether it is the delay of the commit that is computed from it, and not what is written.
    pub delay: bool,
    /// The cause that names it.
    pub cause: TangentCause,
}

/// What the owner tells of the code of the instances.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ToldRounding {
    /// Every rounding of the instances of `described`.
    sites: Vec<RoundedSite>,
    /// The instances whose code is known.
    described: BTreeSet<u32>,
}

/// Something of what one call wrote, computed from a rounded read that moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RoundedWrite {
    /// The write.
    pub(crate) write: u32,
    /// Whether it is its delay.
    pub(crate) delay: bool,
    /// Why it has no derivative.
    pub(crate) cause: TangentCause,
}

impl CarrierTangents {
    /// The tangents of a design that rounds at `sites`, which are all those of the instances `described`, by position in the plan. The
    /// code of any other instance is unknown: it is taken to round what it writes to a net with an `f32`.
    pub fn with_rounded(mut self, sites: Vec<RoundedSite>, described: Vec<u32>) -> CarrierTangents {
        self.state.rounded = Arc::new(ToldRounding { sites, described: described.into_iter().collect() });
        self
    }

    /// What the call `call` of the instance at `instance` wrote, of `made`, from a rounded read that moves as `reads` says.
    pub(super) fn rounded_writes(&self, (instance, call): (usize, RoundedCall), made: &[CallOutput], reads: &CallReads) -> Vec<RoundedWrite> {
        let (rounded, instance) = (&self.state.rounded, instance as u32);
        if reads.is_still() {
            return Vec::new();
        }
        if rounded.described.contains(&instance) {
            let moving = |site: &&RoundedSite| site.instance == instance && site.call == call && reads.moving_cells().contains(&site.read);
            return rounded.sites.iter().filter(moving).map(|site| RoundedWrite { write: site.write, delay: site.delay, cause: site.cause }).collect();
        }
        let narrow = |output: &CallOutput| {
            let net = output.net.filter(|net| self.state.reals.leaves(*net).is_narrow())?;
            Some(RoundedWrite { write: output.statement, delay: false, cause: TangentCause::Narrow { net: net.0 } })
        };
        made.iter().filter_map(narrow).collect()
    }
}
