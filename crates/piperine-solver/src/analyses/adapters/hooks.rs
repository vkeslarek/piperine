//! What a host lends to the runs of a solver: its sink, its waiters and its step observer.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_analog_solver::error::{AnalogError, Result, SolverDomain};

use crate::circuit::bind::{BindBound, NetKey};
use crate::protocol::{AnalogSide, DigitalSide, EventNetId, HostContext, Protocol, RecordGradient, SideObservation, Sink, SinkInterest, StepObserver, StepView, Waiter};

/// The host's one sink where the solver keeps it, behind a cell every run of the solver writes through.
/// The sink's own lifetime is not part of the trait, so what an analysis borrows may be shorter than it.
pub(crate) trait SinkCell {
    /// Hands the sink an observation.
    fn observe(&self, o: &SideObservation);

    /// Hands the sink a derivative of a record.
    fn record_gradient(&self, record: &SideObservation, gradient: RecordGradient<'_>);

    /// What the sink reads.
    fn interest(&self) -> SinkInterest;
}

impl SinkCell for RefCell<Box<dyn Sink + '_>> {
    fn observe(&self, o: &SideObservation) {
        self.borrow_mut().observe(o);
    }

    fn record_gradient(&self, record: &SideObservation, gradient: RecordGradient<'_>) {
        self.borrow_mut().record_gradient(record, gradient);
    }

    fn interest(&self) -> SinkInterest {
        self.borrow().interest()
    }
}

/// The host's sink seen by a transient that an analysis runs only to reach its operating point: what is observed at
/// the start time, the operating point's, reaches the sink, and what comes after it does not.
pub(crate) struct AtStartSink<'s>(pub(crate) &'s dyn SinkCell);

impl SinkCell for AtStartSink<'_> {
    fn observe(&self, o: &SideObservation) {
        if o.time == 0.0 {
            self.0.observe(o);
        }
    }

    fn record_gradient(&self, record: &SideObservation, gradient: RecordGradient<'_>) {
        if record.time == 0.0 {
            self.0.record_gradient(record, gradient);
        }
    }

    fn interest(&self) -> SinkInterest {
        self.0.interest()
    }
}

/// The host's sink and waiters (`Solver::with_sink`, `Solver::on_event`),
/// lent to every analysis a solver runs and forwarded to each run's protocol.
#[derive(Clone, Default)]
pub(crate) struct HostHooks<'s> {
    /// The solver's sink, borrowed for as long as the analysis.
    pub(crate) sink: Option<&'s dyn SinkCell>,
    /// Waiters by event net name.
    pub(crate) waiters: Vec<(String, Rc<RefCell<Waiter>>)>,
    /// The host's observer of accepted steps (a transient's).
    pub(crate) observer: Option<Rc<RefCell<Box<dyn StepObserver>>>>,
}

/// The solver's sink as one run's protocol owns it.
struct SharedSink<'s>(&'s dyn SinkCell);

impl Sink for SharedSink<'_> {
    fn observe(&mut self, o: &SideObservation) {
        self.0.observe(o);
    }

    fn record_gradient(&mut self, record: &SideObservation, gradient: RecordGradient<'_>) {
        self.0.record_gradient(record, gradient);
    }

    fn interest(&self) -> SinkInterest {
        self.0.interest()
    }
}

/// An observer every run shares.
struct SharedObserver(Rc<RefCell<Box<dyn StepObserver>>>);

impl StepObserver for SharedObserver {
    fn step(&mut self, step: &StepView<'_>) {
        self.0.borrow_mut().step(step);
    }
}

impl<'s> HostHooks<'s> {
    /// The hooks of one analysis: the waiters and the observer of `kept`, and the solver's `sink` borrowed.
    pub(crate) fn lend<'o>(kept: &HostHooks<'static>, sink: &'s Option<RefCell<Box<dyn Sink + 'o>>>) -> HostHooks<'s> {
        let mut hooks: HostHooks<'s> = kept.clone();
        hooks.sink = sink.as_ref().map(|cell| cell as &dyn SinkCell);
        hooks
    }

    /// The net of each waiter, by name.
    pub(crate) fn nets(&self, bound: &BindBound) -> Result<Vec<EventNetId>> {
        self.waiters
            .iter()
            .map(|(name, _)| {
                bound.names.nets.get(&NetKey::Wire(name.to_string())).map(|n| EventNetId(n.0)).ok_or_else(|| {
                    AnalogError::simple(SolverDomain::Digital, format!("a host waiter names no event net `{name}`"))
                })
            })
            .collect()
    }

    /// Installs the sink and the waiters (on `nets`, from `nets`) on a run's protocol.
    pub(crate) fn install<D: DigitalSide, A: AnalogSide>(
        &self,
        mut p: Protocol<'s, D, A>,
        nets: &[EventNetId],
    ) -> Protocol<'s, D, A> {
        if let Some(sink) = self.sink {
            p = p.with_sink(Box::new(SharedSink(sink)));
        }
        if let Some(observer) = &self.observer {
            p = p.with_step_observer(Box::new(SharedObserver(Rc::clone(observer))));
        }
        for ((_, waiter), net) in self.waiters.iter().zip(nets) {
            let waiter = Rc::clone(waiter);
            p.on_event(*net, Box::new(move |cx: &mut HostContext<'_>| (waiter.borrow_mut())(cx)));
        }
        p
    }
}
