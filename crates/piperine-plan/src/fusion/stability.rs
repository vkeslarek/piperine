//! `InputStability` (design.md §8.4, "Closed"): whether each boundary input of a domain changes only at an instant's
//! first microstep. A domain whose inputs are all stable is closed: its later passes run inside one call. A commit
//! with a literal delay lands at a first microstep only when the delay is a tick or more: a positive delay that rounds
//! to no tick is the next microstep (part V §15 T3). The tick is the session's, which the plan does not know, so the
//! stability names the shortest delay it rests on (`least_delay`) and the bind holds the unit to one pass a call when
//! that delay is no tick.

use crate::fusion::nets::FusionInputs;
use crate::fusion::state::{BoundarySource, FusedBoundary};

/// The boundary inputs of a domain that may change after an instant's first microstep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputStability {
    /// The names of the unstable inputs, in input order.
    pub unstable: Vec<String>,
    /// The shortest literal delay, in seconds, of a commit to an input net from outside the domain: what "lands at an
    /// instant's first microstep" rests on. `None` when no input is committed with a delay.
    pub least_delay: Option<LiteralDelay>,
}

/// A literal delay of a commit, in seconds. Two are equal when their bits are, so a plan that holds one is `Eq`.
#[derive(Clone, Copy, Debug)]
pub struct LiteralDelay(pub(crate) f64);

impl LiteralDelay {
    /// The delay in seconds.
    pub fn seconds(self) -> f64 {
        self.0
    }
}

impl PartialEq for LiteralDelay {
    fn eq(&self, other: &LiteralDelay) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for LiteralDelay {}

impl InputStability {
    /// The stability of each input of `boundary`. A param changes only by a host write; a net is stable when every
    /// writer outside the domain lands at an instant's first microstep: a commit whose `after` is a literal greater
    /// than 0 (`LATER`; of a tick or more, which the bind checks against `least_delay`), a `cross` watch of the analog
    /// boundary; or it has no writer (a host write). Any other writer, and any doubt (a definition, a delay that is an
    /// expression), is unstable.
    pub fn of(inputs: &FusionInputs<'_>, boundary: &FusedBoundary) -> InputStability {
        let unstable = boundary
            .inputs
            .iter()
            .filter(|input| match input.source {
                BoundarySource::Param { .. } => false,
                BoundarySource::Net(net) => !inputs.nets.is_stable(&net),
            })
            .map(|input| input.name.clone())
            .collect();
        let delays = boundary.inputs.iter().filter_map(|input| match input.source {
            BoundarySource::Param { .. } => None,
            BoundarySource::Net(net) => inputs.nets.least_delay(&net),
        });
        InputStability { unstable, least_delay: delays.min_by(|one, other| one.0.total_cmp(&other.0)) }
    }

    /// Whether the domain is closed: every input stable.
    pub fn is_closed(&self) -> bool {
        self.unstable.is_empty()
    }
}
