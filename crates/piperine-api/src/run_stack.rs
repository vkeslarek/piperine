//! [`RunStack`]: the stack a run works on, whatever thread the host calls from.
//!
//! The code generated for a device keeps the values of its equations in its frame, which grows with the model: a HiSIM2 transistor
//! takes about 768 KiB, and a model a few times larger does not fit the 2 MiB a thread has by default, where an overflow ends the
//! process of the host. A run therefore works on a stack of its own, on the thread of the caller: nothing it holds has to be
//! `Send`, and a device may hold its caller for as long as it needs. The sink of the host is the one piece of a run that is the
//! host's code, and it may ask for the bounds of the stack of its thread, as an interpreter does: it runs on the stack of the
//! caller, below the call that asked for the run.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use corosensei::stack::DefaultStack;
use corosensei::{CoroutineResult, ScopedCoroutine, Yielder};

use crate::failure::Failure;
use crate::record::Record;
use crate::run_control::Progress;
use crate::run_sink::RunSink;
use crate::table::TableCell;

/// A stack lent to one call of a session. A thread keeps the last one it used, so a session stepped many times maps it once.
pub(crate) struct RunStack(DefaultStack);

impl RunStack {
    /// The bytes of a run's stack: 64 MiB, reserved and held only as far as a run reaches.
    const BYTES: usize = 64 << 20;

    /// The stack this thread kept, or a new one; a failure when the system has no room for it.
    pub(crate) fn lent() -> Result<RunStack, Failure> {
        let kept = RunStack::exchange_spare(None);
        let stack = kept.map_or_else(|| DefaultStack::new(RunStack::BYTES), Ok);
        stack.map(RunStack).map_err(|error| Failure::Backend(format!("the system gives no stack of {} bytes for the run: {error}", RunStack::BYTES)))
    }

    /// Puts `stack` where the thread keeps its spare one, and gives what was there. A thread that is ending keeps none.
    fn exchange_spare(stack: Option<DefaultStack>) -> Option<DefaultStack> {
        thread_local! {
            static SPARE: Cell<Option<DefaultStack>> = const { Cell::new(None) };
        }
        SPARE.try_with(|spare| spare.replace(stack)).ok().flatten()
    }

    /// Runs `work`, which calls no code of the host, on this stack. A panic of `work` is the panic of the caller.
    pub(crate) fn run<R>(mut self, work: impl FnOnce() -> R) -> R {
        let given = corosensei::on_stack(&mut self.0, work);
        RunStack::exchange_spare(Some(self.0));
        given
    }

    /// Runs `work` on this stack, with a sink that hands each call to `sink` on the stack of the caller. A panic of `work` is the
    /// panic of the caller; one of `sink` goes through `work` first, as if `work` had called it.
    pub(crate) fn observed<R>(mut self, sink: &mut dyn RunSink, work: impl FnOnce(&mut dyn RunSink) -> R) -> R {
        let waiting = RefCell::new(HostCall::Answered);
        let solving = ScopedCoroutine::<(), (), R, _>::with_stack(&mut self.0, |solver: &Yielder<(), ()>, ()| work(&mut AskingSink { waiting: &waiting, solver, cells: Vec::new() }));
        let given = solving.scope(|mut solving| {
            loop {
                match solving.as_mut().resume(()) {
                    CoroutineResult::Return(given) => break given,
                    CoroutineResult::Yield(()) => {
                        let answered = waiting.replace(HostCall::Answered).answer(sink);
                        waiting.replace(answered);
                    }
                }
            }
        });
        RunStack::exchange_spare(Some(self.0));
        given
    }
}

/// A call of the host's sink, on its way from the stack of the run to that of the caller and back.
enum HostCall {
    /// Nothing is asked.
    Answered,
    /// [`RunSink::record`].
    Record(Record),
    /// [`RunSink::columns`].
    Columns(Vec<String>),
    /// [`RunSink::row`]; its cells go back to be used again.
    Row(Vec<TableCell>),
    /// [`RunSink::progress`].
    Progress(Progress),
    /// The sink panicked with this.
    Panicked(Box<dyn Any + Send>),
}

impl HostCall {
    /// Makes the call on `sink`: the call itself, done, or the panic of the sink.
    fn answer(self, sink: &mut dyn RunSink) -> HostCall {
        // a panic is raised again at once where the run called the sink, so nobody sees what it left half done
        let made = catch_unwind(AssertUnwindSafe(|| match &self {
            HostCall::Record(record) => sink.record(record),
            HostCall::Columns(columns) => sink.columns(columns),
            HostCall::Row(cells) => sink.row(cells),
            HostCall::Progress(progress) => sink.progress(progress),
            HostCall::Answered | HostCall::Panicked(_) => {}
        }));
        made.map_or_else(HostCall::Panicked, |()| self)
    }
}

/// The sink a run is given on its own stack: each call waits in `waiting` while the caller makes it on the sink of the host.
struct AskingSink<'c> {
    /// Where the call lies between the two stacks.
    waiting: &'c RefCell<HostCall>,
    /// What gives the thread back to the stack of the caller.
    solver: &'c Yielder<(), ()>,
    /// The room of the last row.
    cells: Vec<TableCell>,
}

impl AskingSink<'_> {
    /// Has the caller make `call`, and gives it back; a panic of the host's sink goes on from here.
    fn ask(&mut self, call: HostCall) -> HostCall {
        self.waiting.replace(call);
        self.solver.suspend(());
        match self.waiting.replace(HostCall::Answered) {
            HostCall::Panicked(payload) => resume_unwind(payload),
            answered => answered,
        }
    }
}

impl RunSink for AskingSink<'_> {
    fn record(&mut self, record: &Record) {
        self.ask(HostCall::Record(record.clone()));
    }

    fn columns(&mut self, columns: &[String]) {
        self.ask(HostCall::Columns(columns.to_vec()));
    }

    fn row(&mut self, row: &[TableCell]) {
        let mut cells = std::mem::take(&mut self.cells);
        cells.clear();
        cells.extend_from_slice(row);
        if let HostCall::Row(cells) = self.ask(HostCall::Row(cells)) {
            self.cells = cells;
        }
    }

    fn progress(&mut self, progress: &Progress) {
        self.ask(HostCall::Progress(*progress));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run_sink::Unobserved;

    /// Where a stack is: the address of a local of the function that asks.
    struct Place;

    impl Place {
        /// An address in the frame of this call.
        #[inline(never)]
        fn here() -> usize {
            let local = 0_u8;
            std::ptr::from_ref(std::hint::black_box(&local)).addr()
        }

        /// The depth reached, `depth`, a kilobyte of stack at each level.
        fn descend(depth: usize) -> usize {
            let held = std::hint::black_box([1_u8; 1024]);
            if depth == 0 { 0 } else { Place::descend(depth - 1) + usize::from(held[depth % 1024]) }
        }
    }

    /// A sink that keeps what it got and where it ran.
    #[derive(Default)]
    struct Placed {
        rows: Vec<Vec<TableCell>>,
        places: Vec<usize>,
    }

    impl RunSink for Placed {
        fn row(&mut self, row: &[TableCell]) {
            self.rows.push(row.to_vec());
            self.places.push(Place::here());
        }
    }

    /// A sink that panics at a row.
    struct PanicAtRow;

    impl RunSink for PanicAtRow {
        fn row(&mut self, _: &[TableCell]) {
            std::panic::panic_any(7_u8);
        }
    }

    #[test]
    fn a_run_has_its_stack_on_a_small_thread() {
        // 32 000 levels of a kilobyte, on a thread of 256 KiB, with a sink and with none
        let thread = std::thread::Builder::new().stack_size(256 << 10).spawn(|| {
            let observed = RunStack::lent().expect("a stack").observed(&mut Unobserved, |_| Place::descend(32_000));
            (observed, RunStack::lent().expect("a stack").run(|| Place::descend(32_000)))
        });
        assert_eq!(thread.expect("the system starts a thread").join().expect("the recursion ends"), (32_000, 32_000));
    }

    #[test]
    fn the_sink_runs_on_the_stack_of_the_caller() {
        let mut sink = Placed::default();
        let rows = [vec![TableCell::Real(1.0), TableCell::Bool(true)], vec![TableCell::Text("a".into())]];
        let run = RunStack::lent().expect("a stack").observed(&mut sink, |sink| {
            rows.iter().for_each(|row| sink.row(row));
            Place::here()
        });
        let caller = Place::here();
        assert_eq!(sink.rows, rows, "every row, in order");
        assert!(sink.places.iter().all(|place| place.abs_diff(caller) < 64 << 10), "the sink is a few frames from its caller");
        assert!(run.abs_diff(caller) > 64 << 10, "the run is on another stack");
    }

    #[test]
    fn a_thread_keeps_the_stack_of_its_last_run() {
        let place = || RunStack::lent().expect("a stack").run(Place::here);
        assert_eq!(place(), place());
    }

    #[test]
    fn a_panic_of_the_run_and_one_of_the_sink_are_the_panic_of_the_caller() {
        let run = catch_unwind(|| RunStack::lent().expect("a stack").observed(&mut Unobserved, |_| std::panic::panic_any(5_u8)));
        assert_eq!(run.expect_err("the run panics").downcast_ref::<u8>(), Some(&5));
        // the run between the two is unwound: what it holds is dropped
        let held = std::rc::Rc::new(());
        let kept = std::rc::Rc::clone(&held);
        let sink = catch_unwind(AssertUnwindSafe(|| {
            RunStack::lent().expect("a stack").observed(&mut PanicAtRow, move |sink| {
                let _kept = kept;
                sink.row(&[]);
            });
        }));
        assert_eq!(sink.expect_err("the sink panics").downcast_ref::<u8>(), Some(&7));
        assert_eq!(std::rc::Rc::strong_count(&held), 1);
        assert_eq!(RunStack::lent().expect("a stack").run(|| 3), 3, "the thread runs again");
    }

    #[test]
    fn a_sink_may_run_another_run() {
        /// A sink that starts a run at each row.
        struct Nested(usize);
        impl RunSink for Nested {
            fn row(&mut self, _: &[TableCell]) {
                self.0 += RunStack::lent().expect("a stack").observed(&mut Unobserved, |sink| {
                    sink.row(&[]);
                    Place::descend(4_000)
                });
            }
        }
        let mut sink = Nested(0);
        RunStack::lent().expect("a stack").observed(&mut sink, |sink| (0..2).for_each(|_| sink.row(&[])));
        assert_eq!(sink.0, 8_000);
    }
}
