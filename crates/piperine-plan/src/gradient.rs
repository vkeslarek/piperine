//! What a design is differentiated against (LRM §21 rule 7, §23.3): which params have a gradient, and which reads of
//! each body a build has to declare partials for.
//!
//! [`GradientReach`] answers for the design as written: a host lists it whether or not it asks for a gradient.
//! [`GradientReads`] answers for one request. The empty request is every build of a run with no gradient, and it changes
//! nothing of that build.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{BodyId, InstanceId, Ir};

/// Why a param has no gradient (§21 rule 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GradientObstacle {
    /// It only selects: a `match`, an `if`, a generation.
    Selects,
    /// It reaches only discrete values that are not real, a `where` or nothing.
    DiscreteOnly,
    /// A write of it makes the instance again.
    Structural,
    /// It is no `f64`.
    NotFloat,
    /// It is of an instance whose device is a foreign library.
    Foreign,
}

/// Which params of a design have a gradient.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GradientReach {
    /// The reason of each param that has none, or that it has one, by instance and param. A param the walk does not meet
    /// has no entry.
    params: BTreeMap<(InstanceId, u32), Result<(), GradientObstacle>>,
}

impl GradientReach {
    /// The params of `ir` a gradient can be taken against. The walk is not written: no param has one.
    pub fn of(_ir: &Ir) -> GradientReach {
        GradientReach::default()
    }

    /// Whether param `param` (its index in the body) of `instance` has a gradient, or why it has none. A param the walk
    /// did not meet reaches no real value: `DiscreteOnly`.
    pub fn param(&self, instance: InstanceId, param: u32) -> Result<(), GradientObstacle> {
        self.params.get(&(instance, param)).copied().unwrap_or(Err(GradientObstacle::DiscreteOnly))
    }
}

/// The reads of one body whose partials a request needs: what may move in a run with gradients. An event moves the time and what it
/// commits for the whole circuit, so a body no param reaches needs its carriers and its time all the same.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BodyGradientReads {
    /// The params, by index in the body: those asked and every one derived from them.
    pub params: BTreeSet<u32>,
    /// The carriers with an `f64` in their value that a term, the input of a limit or a crossing of the body reads, by index in the body.
    pub carriers: BTreeSet<u32>,
    /// Whether one of those reads the time: an event moves the end of a step.
    pub time: bool,
}

impl BodyGradientReads {
    /// Whether the body needs no partial of this request.
    pub fn is_empty(&self) -> bool {
        self.params.is_empty() && self.carriers.is_empty() && !self.time
    }
}

/// What a build has to differentiate: per body, its reads. Two instances of one body share its code, so the reads of a
/// body are those of all its instances.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GradientReads {
    /// Every body of the design that reads something that may move; none for the empty request.
    bodies: BTreeMap<BodyId, BodyGradientReads>,
}

impl GradientReads {
    /// The reads of a request for `params`, closed over the params others derive from them, with what each body of the
    /// design reads of the carriers and of the time. The walk is not written and this is empty: the solver refuses a run with a request.
    pub fn of(_ir: &Ir, _params: &[(InstanceId, u32)]) -> GradientReads {
        GradientReads::default()
    }

    /// The reads of `body`: empty for one that reads nothing that may move, and for every one with the empty request.
    pub fn body(&self, body: BodyId) -> BodyGradientReads {
        self.bodies.get(&body).cloned().unwrap_or_default()
    }

    /// Whether the build is that of a run with no gradient.
    pub fn is_empty(&self) -> bool {
        self.bodies.values().all(BodyGradientReads::is_empty)
    }
}
