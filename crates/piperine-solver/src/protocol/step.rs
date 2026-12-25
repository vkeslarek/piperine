//! The host's view of an accepted step: the seam a host puts a recorder on, so it can keep the
//! rows it prints and not the steps the solver took.
//!
//! The owner calls `StepObserver::step` once for the start of a transient and once for every
//! accepted step, right after the sink has been handed every observation up to the step's time
//! and both sides have settled the instant. A rejected or retaken attempt is never observed. The
//! view is by reference: a time, the analog solution and a reader of the discrete nets, nothing
//! allocated per step and nothing of probes, grids or tables.


use super::gradient::GradientView;
use super::sides::{AnalogSide, DigitalSide, NetId, VariableReading};

/// What a host receives for each accepted step.
pub trait StepObserver {
    /// One accepted step, final: the sink has every observation up to `step.time()`.
    fn step(&mut self, step: &StepView<'_>);
}

/// A reader of discrete nets by id, over a `DigitalSide`. Kept: it erases the side's type behind `StepView`,
/// which a host names without parameters; `DigitalSide` has an associated `Mark` and is not object safe.
pub(crate) trait NetRead {
    /// The current bytes of a discrete net, if the side knows its identifier.
    fn net(&self, id: NetId) -> Option<&[u8]>;
    /// Part of the net's bytes as printed (`DigitalSide::net_window`).
    fn net_window(&self, id: NetId, offset: u64, length: usize) -> Option<std::borrow::Cow<'_, [u8]>>;
}

/// Adapts a discrete side to the type-erased step net reader.
pub(super) struct StepNets<'a, D: DigitalSide>(pub(super) &'a D);

impl<D: DigitalSide> NetRead for StepNets<'_, D> {
    fn net(&self, id: NetId) -> Option<&[u8]> {
        self.0.net(id)
    }

    fn net_window(&self, id: NetId, offset: u64, length: usize) -> Option<std::borrow::Cow<'_, [u8]>> {
        self.0.net_window(id, offset, length)
    }
}

/// A reader of the operating-point variables of an analog side, by instance path and name. Kept: it erases the side's
/// type behind `StepView`, as `NetRead` does; `AnalogSide` has an associated `Mark` and is not object safe.
pub(crate) trait VariableRead {
    /// What the variable gave at the last accepted solution, if the side keeps it: its bytes, or the message of the panic of its function.
    fn variable(&self, instance: &str, name: &str) -> Option<VariableReading<'_>>;
}

/// Adapts an analog side to the type-erased step variable reader.
pub(super) struct StepVariables<'a, A: AnalogSide>(pub(super) &'a A);

impl<A: AnalogSide> VariableRead for StepVariables<'_, A> {
    fn variable(&self, instance: &str, name: &str) -> Option<VariableReading<'_>> {
        self.0.operating_point_variable(instance, name)
    }
}

/// The flow of an instance's term at one accepted step. It erases the analog side's type behind `StepView`, as
/// `VariableRead` does.
pub trait TermRead {
    /// The flow of term `term` of instance `instance` at the step; `None` for a term the side does not know.
    fn term_value(&self, instance: &str, term: &str) -> Option<f64>;
}

/// Adapts an analog side to the type-erased step term reader.
pub(super) struct StepTerms<'a, A: AnalogSide>(pub(super) &'a A);

impl<A: AnalogSide> TermRead for StepTerms<'_, A> {
    fn term_value(&self, instance: &str, term: &str) -> Option<f64> {
        self.0.term_value(instance, term)
    }
}

/// The reader of a step that has no analog side to read: no variable and no term.
pub(super) struct NoVariables;

impl TermRead for NoVariables {
    fn term_value(&self, _instance: &str, _term: &str) -> Option<f64> {
        None
    }
}

impl VariableRead for NoVariables {
    fn variable(&self, _instance: &str, _name: &str) -> Option<VariableReading<'_>> {
        None
    }
}

/// One accepted step, by reference: valid for the call of `StepObserver::step` only.
pub struct StepView<'a> {
    time: f64,
    instant_time: f64,
    solution: &'a [f64],
    nets: &'a dyn NetRead,
    variables: &'a dyn VariableRead,
    terms: &'a dyn TermRead,
    microstep: u32,
    gradients: Option<&'a GradientView>,
}

impl<'a> StepView<'a> {
    /// The call both sites make: the observer, if any, sees the sides in the row at `row`, at the instant the owner's clock reads as
    /// `time`.
    pub(super) fn observe<D: DigitalSide, A: AnalogSide>(
        observer: &mut Option<Box<dyn StepObserver + '_>>,
        (row, time): (f64, f64),
        discrete: &D,
        analog: &A,
        gradients: Option<&GradientView>,
    ) {
        if let Some(observer) = observer {
            let nets = StepNets(discrete);
            let (variables, terms) = (StepVariables(analog), StepTerms(analog));
            let step = StepView::new(row, analog.solution(), &nets);
            observer.step(&step.with_instant_time(time).with_microstep(discrete.last_microstep()).with_variables(&variables).with_terms(&terms).with_gradients(gradients));
        }
    }

    /// Borrows the analog solution and discrete nets at an accepted time.
    pub(crate) fn new(time: f64, solution: &'a [f64], nets: &'a dyn NetRead) -> StepView<'a> {
        StepView { time, instant_time: time, solution, nets, variables: &NoVariables, terms: &NoVariables, microstep: 0, gradients: None }
    }

    /// The same view, of the instant the owner's clock reads `instant_time`.
    fn with_instant_time(self, instant_time: f64) -> StepView<'a> {
        StepView { instant_time, ..self }
    }

    /// The time of the instant of the step as the owner's clock reads it, seconds: where a run paused after this step is
    /// said to be. [`StepView::time`] is the time of the row, which may differ from it by less than one tick.
    pub fn instant_time(&self) -> f64 {
        self.instant_time
    }

    /// The same view, of an instant whose last microstep is `microstep`.
    pub(crate) fn with_microstep(self, microstep: u32) -> StepView<'a> {
        StepView { microstep, ..self }
    }

    /// The same view, with the derivatives `gradients` of the step.
    pub(crate) fn with_gradients(self, gradients: Option<&'a GradientView>) -> StepView<'a> {
        StepView { gradients, ..self }
    }

    /// The derivatives of the step with respect to the params the run was asked for; `None` in a run asked for none.
    pub fn gradients(&self) -> Option<&GradientView> {
        self.gradients
    }

    /// The last microstep of the instant of the step.
    pub fn microstep(&self) -> u32 {
        self.microstep
    }

    /// The same view, reading operating-point variables through `variables`.
    pub(crate) fn with_variables(self, variables: &'a dyn VariableRead) -> StepView<'a> {
        StepView { variables, ..self }
    }

    /// The same view, reading the flows of terms through `terms`.
    pub(crate) fn with_terms(self, terms: &'a dyn TermRead) -> StepView<'a> {
        StepView { terms, ..self }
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

    /// The `length` bytes of a discrete net from byte `offset` on, as a host prints them: the elements of an array net stand
    /// one after another, and only the ones the range covers are read. `None` past the net's end.
    pub fn net_window(&self, id: NetId, offset: u64, length: usize) -> Option<std::borrow::Cow<'_, [u8]>> {
        self.nets.net_window(id, offset, length)
    }

    /// The bytes of operating-point variable `name` of instance `instance` at this step (ABI §6.5); `None` for a
    /// variable the analog side does not keep, and for one that has no value there (`variable_value` says why).
    pub fn operating_point_variable(&self, instance: &str, name: &str) -> Option<&[u8]> {
        self.variable_value(instance, name)?.ok()
    }

    /// What operating-point variable `name` of instance `instance` gave at this step: its bytes, or the panic of its
    /// function (§21 rule 6). `None` for a variable the analog side does not keep.
    pub fn variable_value(&self, instance: &str, name: &str) -> Option<VariableReading<'_>> {
        self.variables.variable(instance, name)
    }

    /// The flow of term `term` of instance `instance` at this step: the value of a `FLOW` term, the companion current
    /// of a `DDT` term (0 at a start from an operating point). `None` for a term the analog side does not know, and at
    /// the start of a run re-entered from a captured step unless the run records terms.
    pub fn term_value(&self, instance: &str, term: &str) -> Option<f64> {
        self.terms.term_value(instance, term)
    }
}
