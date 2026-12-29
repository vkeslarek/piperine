//! The runner of a batch: its worker threads, the order its points are delivered in, the window of points ahead and the cancel.
//!
//! Data path: the calling thread takes a point from the iterator, gets its design from the [`DesignCache`] and sends both to a
//! worker; the worker opens, runs and drops the point's session and sends its end back; the calling thread delivers the ends in
//! the order it took the points. A build is made on the calling thread, so two never overlap. What is delivered does not
//! depend on the number of threads: with one job the calling thread runs each point itself, by the same rules.

use std::any::Any;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};

use super::{BatchOptions, CutPoint};
use super::design_cache::DesignCache;
use super::point::{BatchPoint, PointOutcome};
use crate::cancel::CancelToken;
use crate::compiled_design::CompiledDesign;
use crate::failure::Failure;
use crate::request::RunSpec;

/// Runs the points of a batch: one request on one design, and how many at once.
pub(crate) struct BatchRunner<'a> {
    /// The design the batch was given.
    design: &'a CompiledDesign,
    /// The request each point runs.
    spec: &'a RunSpec,
    /// How the batch runs.
    options: &'a BatchOptions,
    /// The points the token found in the middle of their run.
    cut: RefCell<Vec<CutPoint>>,
}

impl BatchOptions {
    /// The most points of a batch that run at once, whatever number is asked: each is a thread with a circuit of its own, and
    /// a number typed wrong must not ask the system for millions of them.
    pub const MOST_AT_ONCE: usize = 256;

    /// How many points of a batch of `spec` run at once on `design`: the number these options name, else the one the request
    /// names, else 1 for a design whose sessions share state, else one for each core; never more than
    /// [`BatchOptions::MOST_AT_ONCE`]. A batch of fewer points runs all of them at once.
    pub fn points_at_once(&self, design: &CompiledDesign, spec: &RunSpec) -> usize {
        BatchOptions::count(self.jobs.or(spec.jobs), design.shares_state_between_sessions())
    }

    /// How many points run at once when `given` were asked, for a design whose sessions share state or not.
    fn count(given: Option<usize>, shares_state: bool) -> usize {
        let asked = match given {
            Some(jobs) => jobs,
            None if shares_state => 1,
            None => std::thread::available_parallelism().map_or(1, NonZeroUsize::get),
        };
        asked.min(BatchOptions::MOST_AT_ONCE)
    }
}

impl<'a> BatchRunner<'a> {
    /// The runner of `spec` on `design`.
    pub(crate) fn new(design: &'a CompiledDesign, spec: &'a RunSpec, options: &'a BatchOptions) -> BatchRunner<'a> {
        BatchRunner { design, spec, options, cut: RefCell::default() }
    }

    /// How many points run at once: the number given, else 1 for a design whose sessions share state, else one for each core.
    pub(crate) fn jobs(&self) -> usize {
        self.options.points_at_once(self.design, self.spec)
    }

    /// Runs every point and hands each outcome to `deliver` in the order of `points`; `Failure::Cancelled` when the token is
    /// cancelled, once every point that finished was delivered. `P0010` for no thread at all, and for a request that names a
    /// file every point would write.
    pub(crate) fn run(&self, points: &mut dyn Iterator<Item = BatchPoint>, deliver: &mut dyn FnMut(PointOutcome)) -> Result<(), Failure> {
        self.refuse_no_jobs()?;
        self.refuse_shared_files()?;
        match self.jobs() {
            1 => self.run_here(points, deliver),
            jobs => self.run_on_threads(jobs, points, deliver),
        }
    }

    /// The points the token found in the middle of their run.
    pub(crate) fn cut(&self) -> Vec<CutPoint> {
        self.cut.take()
    }

    /// The number of threads the options name, else the one the request names.
    fn given_jobs(&self) -> Option<usize> {
        self.options.jobs.or(self.spec.jobs)
    }

    /// Whether the points of `design` run one at a time in this batch, whatever the points beside them: the sessions of the
    /// design share state and no number of threads was given.
    fn runs_alone(&self, design: &CompiledDesign) -> bool {
        self.given_jobs().is_none() && design.shares_state_between_sessions()
    }

    /// `P0010` for `jobs = 0`.
    fn refuse_no_jobs(&self) -> Result<(), Failure> {
        match self.given_jobs() {
            Some(0) => Err(Failure::Host { code: "P0010", message: "`jobs` is at least 1: a batch runs that many points at once".to_string() }),
            _ => Ok(()),
        }
    }

    /// `P0010` for a `table_file` or a `record_file`: every point would write the same file over the others'.
    fn refuse_shared_files(&self) -> Result<(), Failure> {
        let options = &self.spec.options;
        let named = [("table_file", options.table_file.is_some()), ("record_file", options.record_file.is_some())];
        match named.iter().find(|(_, given)| *given) {
            Some((key, _)) => Err(Failure::Host {
                code: "P0010",
                message: format!("`{key}` is the file of one run and a batch has many, which would each write it: take the points from the batch's sink"),
            }),
            None => Ok(()),
        }
    }

    /// Whether the token of the batch, or the one of its request, was cancelled.
    fn is_cancelled(&self) -> bool {
        [&self.options.cancel, &self.spec.options.cancel].into_iter().flatten().any(CancelToken::is_cancelled)
    }

    /// Every point run on the calling thread.
    fn run_here(&self, points: &mut dyn Iterator<Item = BatchPoint>, deliver: &mut dyn FnMut(PointOutcome)) -> Result<(), Failure> {
        let mut designs = DesignCache::new(self.design, self.options);
        while !self.is_cancelled() {
            let Some(point) = points.next() else { return Ok(()) };
            let end = match designs.design(self.spec, &point) {
                Ok(design) => PointEnd::of(point, &design, self.spec, self.options.cancel.as_ref()),
                Err(failure) => PointEnd::without_design(point, failure),
            };
            match end {
                PointEnd::Finished(outcome) => deliver(outcome),
                PointEnd::Cancelled(cut) => {
                    self.cut.borrow_mut().push(cut);
                    return Err(Failure::Cancelled);
                }
                PointEnd::Panicked(failure) => return Err(failure),
            }
        }
        Err(Failure::Cancelled)
    }

    /// Every point run on one of at most `jobs` threads, which end before this returns. A thread is started only for a point
    /// no other thread is free for, so there are never more of them than points.
    fn run_on_threads(&self, jobs: usize, points: &mut dyn Iterator<Item = BatchPoint>, deliver: &mut dyn FnMut(PointOutcome)) -> Result<(), Failure> {
        let (sender, queue) = channel();
        let (done, ends) = channel();
        let (queue, halted) = (Mutex::new(queue), AtomicBool::new(false));
        let worker = PointWorker { queue: &queue, done, halted: &halted, spec: self.spec, cancel: self.options.cancel.as_ref() };
        std::thread::scope(|scope| {
            let mut hire = || {
                let worker = worker.clone();
                std::thread::Builder::new().spawn_scoped(scope, move || worker.work()).map(drop)
            };
            let mut coordinator = Coordinator {
                runner: self,
                jobs,
                designs: DesignCache::new(self.design, self.options),
                hire: &mut hire,
                hired: 0,
                sender,
                ends,
                halted: &halted,
                waiting: None,
                sent: 0,
                running: 0,
                delivered: 0,
                arrived: BTreeMap::new(),
                alone: false,
                stopped: false,
            };
            coordinator.run(points, deliver)
        })
    }
}

/// How a point ended.
enum PointEnd {
    /// It ran, or a refusal or a failure of its own stopped it.
    Finished(PointOutcome),
    /// The token stopped it: it has no outcome.
    Cancelled(CutPoint),
    /// The code that ran it panicked, which ends the batch with this failure.
    Panicked(Failure),
}

impl PointEnd {
    /// The end of `point`, run now on `design`.
    fn of(point: BatchPoint, design: &CompiledDesign, spec: &RunSpec, cancel: Option<&CancelToken>) -> PointEnd {
        PointEnd::caught(point.index, || point.run(design, spec, cancel))
    }

    /// The end `run`, the run of the point `index`, gives. A panic is caught where it happens and not at the join of its
    /// thread, so the calling thread hears of it in the point's turn. Nothing the unwind passed is used again: the session is
    /// the point's own and is dropped by it, and a design is never written after its build.
    fn caught(index: u32, run: impl FnOnce() -> PointOutcome) -> PointEnd {
        match catch_unwind(AssertUnwindSafe(run)) {
            Ok(outcome) if matches!(outcome.result, Err(Failure::Cancelled)) => PointEnd::Cancelled(CutPoint { index: outcome.index, values: outcome.values }),
            Ok(outcome) => PointEnd::Finished(outcome),
            Err(payload) => PointEnd::Panicked(Failure::Backend(format!("the run of point {index} panicked: {}", PointEnd::panic_text(payload.as_ref())))),
        }
    }

    /// The end of a point that has no design: the token stopped it while it was built, or it does not build.
    fn without_design(point: BatchPoint, failure: Failure) -> PointEnd {
        match failure {
            Failure::Cancelled => PointEnd::Cancelled(CutPoint { index: point.index, values: point.values }),
            failure => PointEnd::Finished(point.failed(failure)),
        }
    }

    /// The message a panic carries.
    fn panic_text(payload: &(dyn Any + Send)) -> &str {
        payload.downcast_ref::<String>().map(String::as_str).or_else(|| payload.downcast_ref::<&'static str>().copied()).unwrap_or("it carries no message")
    }
}

/// A point sent to a worker.
struct PointJob {
    /// Its place in the order the points were taken.
    turn: usize,
    /// The point.
    point: BatchPoint,
    /// The design it runs on.
    design: CompiledDesign,
}

/// A point a worker is done with.
struct PointReturn {
    /// Its place in the order the points were taken.
    turn: usize,
    /// How it ended.
    end: PointEnd,
}

/// What each thread of a batch does.
#[derive(Clone)]
struct PointWorker<'w> {
    /// The points sent, which the workers take from one after another.
    queue: &'w Mutex<Receiver<PointJob>>,
    /// Where the ends go.
    done: Sender<PointReturn>,
    /// Whether the batch is over, so that a point still in the queue is not run.
    halted: &'w AtomicBool,
    /// The request each point runs.
    spec: &'w RunSpec,
    /// The token of the batch.
    cancel: Option<&'w CancelToken>,
}

impl PointWorker<'_> {
    /// Runs points until the batch sends no more.
    fn work(&self) {
        while let Some(PointJob { turn, point, design }) = self.next() {
            let end = PointEnd::of(point, &design, self.spec, self.cancel);
            if self.done.send(PointReturn { turn, end }).is_err() {
                return;
            }
        }
    }

    /// The next point sent, waited for; `None` once the batch is over. The queue is free again when this returns.
    fn next(&self) -> Option<PointJob> {
        let job = self.queue.lock().unwrap_or_else(PoisonError::into_inner).recv().ok()?;
        (!self.halted.load(Ordering::Relaxed)).then_some(job)
    }
}

/// The calling thread's part of a batch on several threads: what it sent, what came back and what it delivered.
struct Coordinator<'c> {
    /// The request, the options and the tokens.
    runner: &'c BatchRunner<'c>,
    /// The most points that run at once.
    jobs: usize,
    /// The design of each structure.
    designs: DesignCache,
    /// Starts one more worker, or says why the system gives no thread.
    hire: &'c mut dyn FnMut() -> std::io::Result<()>,
    /// The workers started.
    hired: usize,
    /// Where the points go.
    sender: Sender<PointJob>,
    /// Where the ends come from.
    ends: Receiver<PointReturn>,
    /// Tells the workers that the batch is over.
    halted: &'c AtomicBool,
    /// A point taken, with its design, that may not start beside the ones that run.
    waiting: Option<(BatchPoint, CompiledDesign)>,
    /// The points that have a turn: sent to a worker, or ended before that by the failure of their design.
    sent: usize,
    /// The points sent to a worker and not back.
    running: usize,
    /// The turns that are over.
    delivered: usize,
    /// The ends that came ahead of their turn, by turn.
    arrived: BTreeMap<usize, PointEnd>,
    /// Whether the point that runs must run alone.
    alone: bool,
    /// Whether a token was cancelled: no point is taken any more.
    stopped: bool,
}

impl Drop for Coordinator<'_> {
    /// The batch is over, by its end or by a panic of the sink: a point still in the queue is not run.
    fn drop(&mut self) {
        self.halted.store(true, Ordering::Relaxed);
    }
}

impl Coordinator<'_> {
    /// Takes, sends and delivers until every point is delivered, a token is cancelled or a point panicked.
    fn run(&mut self, points: &mut dyn Iterator<Item = BatchPoint>, deliver: &mut dyn FnMut(PointOutcome)) -> Result<(), Failure> {
        // an iterator that ended is not asked again
        let mut points = points.fuse();
        loop {
            while let Ok(back) = self.ends.try_recv() {
                self.take_back(back);
            }
            self.deliver_in_order(deliver)?;
            self.stopped |= self.runner.is_cancelled();
            if self.send_next(&mut points)? {
                continue;
            }
            if self.running == 0 {
                return if self.stopped { Err(Failure::Cancelled) } else { Ok(()) };
            }
            let back = self.ends.recv().map_err(|_| Coordinator::no_worker())?;
            self.take_back(back);
        }
    }

    /// Keeps the end of a point until its turn.
    fn take_back(&mut self, back: PointReturn) {
        self.running -= 1;
        self.alone &= self.running > 0;
        self.arrived.insert(back.turn, back.end);
    }

    /// Delivers every outcome whose turn it is. A point the token stopped has none, and its turn is passed over: a point after
    /// it that finished is still delivered.
    fn deliver_in_order(&mut self, deliver: &mut dyn FnMut(PointOutcome)) -> Result<(), Failure> {
        while let Some(end) = self.arrived.remove(&self.delivered) {
            self.delivered += 1;
            match end {
                PointEnd::Finished(outcome) => deliver(outcome),
                PointEnd::Cancelled(cut) => {
                    self.runner.cut.borrow_mut().push(cut);
                    self.stopped = true;
                }
                PointEnd::Panicked(failure) => return Err(failure),
            }
        }
        Ok(())
    }

    /// Whether another point may have a turn: the window holds `2 * jobs` points not yet delivered.
    fn has_room(&self) -> bool {
        !self.stopped && !self.alone && self.sent < self.delivered.saturating_add(self.jobs.saturating_mul(2))
    }

    /// Gives the next point its turn, building its design when it is the first of its structure. `false` when none may have one
    /// now, or none is left.
    fn send_next(&mut self, points: &mut dyn Iterator<Item = BatchPoint>) -> Result<bool, Failure> {
        if !self.has_room() {
            return Ok(false);
        }
        let (point, design) = match self.waiting.take() {
            Some(waiting) => waiting,
            None => {
                let Some(point) = points.next() else { return Ok(false) };
                match self.designs.design(self.runner.spec, &point) {
                    Ok(design) => (point, design),
                    Err(failure) => {
                        self.arrived.insert(self.sent, PointEnd::without_design(point, failure));
                        self.sent += 1;
                        return Ok(true);
                    }
                }
            }
        };
        let alone = self.runner.runs_alone(&design);
        if alone && self.running > 0 {
            self.waiting = Some((point, design));
            return Ok(false);
        }
        self.alone = alone;
        self.send(point, design)?;
        Ok(true)
    }

    /// Sends `point` to the workers, one more of them when each has a point already and `jobs` allows it.
    fn send(&mut self, point: BatchPoint, design: CompiledDesign) -> Result<(), Failure> {
        if self.hired <= self.running && self.hired < self.jobs {
            (self.hire)().map_err(|error| Coordinator::no_thread(self.hired, &error))?;
            self.hired += 1;
        }
        self.sender.send(PointJob { turn: self.sent, point, design }).map_err(|_| Coordinator::no_worker())?;
        self.sent += 1;
        self.running += 1;
        Ok(())
    }

    /// The failure of a thread the system did not give, with `hired` of them at work.
    fn no_thread(hired: usize, error: &std::io::Error) -> Failure {
        Failure::Backend(format!("the batch could not start thread {}: {error}; `jobs` asks for fewer", hired + 1))
    }

    /// The failure of a channel whose other side is gone, which no worker leaves while the batch runs.
    fn no_worker() -> Failure {
        Failure::Backend("the threads of the batch ended before its points".to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::path::Path;

    use piperine_parity::compile_cache::CompileCache;

    use super::*;
    use crate::host_value::HostValue;
    use crate::project::Project;
    use crate::request::RequestOverrides;

    /// A transient of the fixture `batch_divider`, and its design.
    struct DividerBatch {
        spec: RunSpec,
        design: CompiledDesign,
    }

    impl DividerBatch {
        /// The request with `change` made to it, and the design.
        fn built(change: impl FnOnce(&mut RunSpec)) -> DividerBatch {
            let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/batch_divider.msl");
            let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
            let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), ..RequestOverrides::default() };
            let mut spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
            let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
            change(&mut spec);
            DividerBatch { spec, design }
        }

        /// `count` points, each with a resistance of its own.
        fn points(count: u32) -> impl Iterator<Item = BatchPoint> {
            (0..count).map(|index| BatchPoint { index, values: vec![("Divider.r1.r".to_string(), HostValue::Real(1e3 + f64::from(index)))] })
        }

        /// What a run of three points with `options` is refused with; no point is delivered.
        fn refused(&self, options: &BatchOptions) -> String {
            let refused = BatchRunner::new(&self.design, &self.spec, options).run(&mut DividerBatch::points(3), &mut |outcome| panic!("point {} ran", outcome.index));
            match refused {
                Err(Failure::Host { code: "P0010", message }) => message,
                other => panic!("P0010, found {other:?}"),
            }
        }
    }

    #[test]
    fn a_design_that_shares_state_runs_one_point_at_a_time() {
        let cores = std::thread::available_parallelism().map_or(1, NonZeroUsize::get);
        assert_eq!(BatchOptions::count(None, true), 1);
        assert_eq!(BatchOptions::count(Some(4), true), 4);
        assert_eq!(BatchOptions::count(None, false), cores.min(BatchOptions::MOST_AT_ONCE));
        assert_eq!(BatchOptions::count(Some(4), false), 4);
    }

    #[test]
    fn a_number_beyond_the_cap_is_the_cap_and_few_points_start_few_threads() {
        assert_eq!(BatchOptions::count(Some(BatchOptions::MOST_AT_ONCE), false), BatchOptions::MOST_AT_ONCE);
        assert_eq!(BatchOptions::count(Some(usize::MAX), false), BatchOptions::MOST_AT_ONCE);
        assert_eq!(BatchOptions::count(Some(usize::MAX), true), BatchOptions::MOST_AT_ONCE);
        let batch = DividerBatch::built(|_| {});
        let options = BatchOptions { jobs: Some(usize::MAX), ..BatchOptions::default() };
        let mut delivered = 0;
        let ran = BatchRunner::new(&batch.design, &batch.spec, &options).run(&mut DividerBatch::points(3), &mut |outcome| {
            assert!(outcome.result.is_ok(), "{:?}", outcome.result);
            delivered += 1;
        });
        assert!(ran.is_ok(), "{ran:?}");
        assert_eq!(delivered, 3);
    }

    #[test]
    fn a_thread_the_system_does_not_give_is_a_failure() {
        let batch = DividerBatch::built(|_| {});
        let options = BatchOptions { jobs: Some(2), ..BatchOptions::default() };
        let runner = BatchRunner::new(&batch.design, &batch.spec, &options);
        let (sender, _queue) = channel();
        let (_done, ends) = channel();
        let halted = AtomicBool::new(false);
        let mut coordinator = Coordinator {
            runner: &runner,
            jobs: 2,
            designs: DesignCache::new(&batch.design, &options),
            hire: &mut || Err(std::io::Error::other("no more threads")),
            hired: 0,
            sender,
            ends,
            halted: &halted,
            waiting: None,
            sent: 0,
            running: 0,
            delivered: 0,
            arrived: BTreeMap::new(),
            alone: false,
            stopped: false,
        };
        match coordinator.run(&mut DividerBatch::points(3), &mut |outcome| panic!("point {} ran", outcome.index)) {
            Err(Failure::Backend(message)) => assert!(message.contains("thread 1") && message.contains("no more threads"), "{message}"),
            other => panic!("a failure of the batch, found {other:?}"),
        }
    }

    #[test]
    fn smo07_no_point_is_taken_beyond_the_window() {
        let batch = DividerBatch::built(|_| {});
        for jobs in [1, 2, 3] {
            let options = BatchOptions { jobs: Some(jobs), ..BatchOptions::default() };
            let (taken, delivered) = (Cell::new(0), Cell::new(0));
            let mut points = DividerBatch::points(20).inspect(|point| {
                assert!((point.index as usize) < delivered.get() + 2 * jobs, "point {} is taken after {} with jobs = {jobs}", point.index, delivered.get());
                taken.set(taken.get() + 1);
            });
            let ran = BatchRunner::new(&batch.design, &batch.spec, &options).run(&mut points, &mut |outcome| {
                assert_eq!(outcome.index as usize, delivered.get(), "jobs = {jobs}");
                assert!(outcome.result.is_ok(), "{:?}", outcome.result);
                delivered.set(delivered.get() + 1);
            });
            assert!(ran.is_ok(), "{ran:?}");
            assert_eq!((taken.get(), delivered.get()), (20, 20), "jobs = {jobs}");
        }
    }

    #[test]
    fn a_batch_of_no_thread_is_p0010() {
        let given = DividerBatch::built(|_| {}).refused(&BatchOptions { jobs: Some(0), ..BatchOptions::default() });
        assert!(given.contains("`jobs`"), "{given}");
        let requested = DividerBatch::built(|spec| spec.jobs = Some(0)).refused(&BatchOptions::default());
        assert!(requested.contains("`jobs`"), "{requested}");
    }

    #[test]
    fn a_file_every_point_would_write_is_p0010() {
        let table = DividerBatch::built(|spec| spec.options.table_file = Some("rows.csv".into())).refused(&BatchOptions::default());
        assert!(table.contains("`table_file`"), "{table}");
        let records = DividerBatch::built(|spec| spec.options.record_file = Some("records.jsonl".into())).refused(&BatchOptions::default());
        assert!(records.contains("`record_file`"), "{records}");
    }

    #[test]
    fn a_panic_of_a_point_is_a_failure_that_names_it() {
        match PointEnd::caught(5, || panic!("a defect")) {
            PointEnd::Panicked(Failure::Backend(message)) => assert_eq!(message, "the run of point 5 panicked: a defect"),
            _ => panic!("the panic is caught"),
        }
    }
}
