//! The host's view of an accepted step: the seam a host puts a recorder on, so it can keep the
//! rows it prints and not the steps the solver took.
//!
//! The owner calls `StepObserver::step` once for the start of a transient and once for every
//! accepted step, right after the sink has been handed every observation up to the step's time
//! and both sides have settled the instant. A rejected or retaken attempt is never observed. The
//! view is by reference: a time, the analog solution and a reader of the discrete nets, nothing
//! allocated per step and nothing of probes, grids or tables.

use super::sides::{AnalogSide, DigitalSide, NetId};

/// What a host receives for each accepted step.
pub trait StepObserver {
    /// One accepted step, final: the sink has every observation up to `step.time()`.
    fn step(&mut self, step: &StepView<'_>);
}

/// A reader of discrete nets by id, over a `DigitalSide`. Kept: it erases the side's type behind `StepView`,
/// which a host names without parameters; `DigitalSide` has an associated `Mark` and is not object safe.
pub(super) trait NetRead {
    /// The current bytes of a discrete net, if the side knows its identifier.
    fn net(&self, id: NetId) -> Option<&[u8]>;
    /// The net's bytes as printed (`DigitalSide::net_bytes`).
    fn net_bytes(&self, id: NetId) -> Option<std::borrow::Cow<'_, [u8]>>;
}

/// Adapts a discrete side to the type-erased step net reader.
pub(super) struct StepNets<'a, D: DigitalSide>(pub(super) &'a D);

impl<D: DigitalSide> NetRead for StepNets<'_, D> {
    fn net(&self, id: NetId) -> Option<&[u8]> {
        self.0.net(id)
    }

    fn net_bytes(&self, id: NetId) -> Option<std::borrow::Cow<'_, [u8]>> {
        self.0.net_bytes(id)
    }
}

/// A reader of the operating-point variables of an analog side, by instance path and name. Kept: it erases the side's
/// type behind `StepView`, as `NetRead` does; `AnalogSide` has an associated `Mark` and is not object safe.
pub(super) trait VariableRead {
    /// The bytes of the variable at the last accepted solution, if the side keeps it.
    fn variable(&self, instance: &str, name: &str) -> Option<&[u8]>;
}

/// Adapts an analog side to the type-erased step variable reader.
pub(super) struct StepVariables<'a, A: AnalogSide>(pub(super) &'a A);

impl<A: AnalogSide> VariableRead for StepVariables<'_, A> {
    fn variable(&self, instance: &str, name: &str) -> Option<&[u8]> {
        self.0.operating_point_variable(instance, name)
    }
}

/// The reader of a step that has no analog side to read: no variable.
pub(super) struct NoVariables;

impl VariableRead for NoVariables {
    fn variable(&self, _instance: &str, _name: &str) -> Option<&[u8]> {
        None
    }
}

/// One accepted step, by reference: valid for the call of `StepObserver::step` only.
pub struct StepView<'a> {
    time: f64,
    solution: &'a [f64],
    nets: &'a dyn NetRead,
    variables: &'a dyn VariableRead,
}

impl<'a> StepView<'a> {
    /// The call both sites make: the observer, if any, sees the sides at `time` (the owner's).
    pub(super) fn observe<D: DigitalSide, A: AnalogSide>(
        observer: &mut Option<Box<dyn StepObserver>>,
        time: f64,
        discrete: &D,
        analog: &A,
    ) {
        if let Some(observer) = observer {
            let nets = StepNets(discrete);
            let variables = StepVariables(analog);
            observer.step(&StepView::new(analog.step_time().unwrap_or(time), analog.solution(), &nets).with_variables(&variables));
        }
    }

    /// Borrows the analog solution and discrete nets at an accepted time.
    pub(super) fn new(time: f64, solution: &'a [f64], nets: &'a dyn NetRead) -> StepView<'a> {
        StepView { time, solution, nets, variables: &NoVariables }
    }

    /// The same view, reading operating-point variables through `variables`.
    pub(super) fn with_variables(self, variables: &'a dyn VariableRead) -> StepView<'a> {
        StepView { variables, ..self }
    }

    /// The step's time in seconds: the analog side's own time of the step when it keeps one (the
    /// time of the step it records), else the owner's tick time.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// The solution at an unknown's index (`AnalogReference::index`), `None` past the vector.
    pub fn unknown(&self, index: usize) -> Option<f64> {
        self.solution.get(index).copied()
    }

    /// A discrete net's bytes after the step's instant; `None` for a net the side does not know.
    pub fn net(&self, id: NetId) -> Option<&[u8]> {
        self.nets.net(id)
    }

    /// A discrete net's bytes as a host prints them: [`net`](StepView::net), and for an array net the bytes of every
    /// element one after another, built per call.
    pub fn net_bytes(&self, id: NetId) -> Option<std::borrow::Cow<'_, [u8]>> {
        self.nets.net_bytes(id)
    }

    /// The bytes of operating-point variable `name` of instance `instance` at this step (ABI §6.5); `None` for a
    /// variable the analog side does not keep.
    pub fn operating_point_variable(&self, instance: &str, name: &str) -> Option<&[u8]> {
        self.variables.variable(instance, name)
    }
}
