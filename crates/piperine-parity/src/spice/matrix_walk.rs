//! The walk of a whole matrix in processes of its own: the cases are shared out over parts, each part is one run of the
//! program `walk_matrix`, and at most [`WalkSlot::LIMIT`] of them run at once in a test process, whatever its threads. The
//! memory of a matrix is thus that of a few cases. A part that ends in the middle of a case, or is stopped above
//! [`PartProcess::MEMORY_LIMIT_KIBIBYTES`], fails that case, and a new process walks the cases after it: no case is dropped.
//! The lines of a case are written out as the case ends ([`CaseEcho`]), so a walk that is stopped loses no case that ended.

use std::collections::VecDeque;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::io::Write;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use crate::spice::case_report::CaseReport;
use crate::spice::matrix::Matrix;

/// The walk of a matrix, or of some of its cases, by processes that run `walk_matrix`.
pub struct MatrixWalk {
    program: PathBuf,
    matrix: String,
    cases: Vec<String>,
    echo: Echo,
}

/// Where the lines of an ended case go.
type Echo = Arc<dyn Fn(&str) + Send + Sync>;

impl MatrixWalk {
    /// The cases one process walks. A part starts one process and reads the library once, so a small matrix is one part.
    const CASES_PER_PART: usize = 8;

    /// The walk of every case of `matrix` (`family/matrix`), whose directory is `directory`, by the program `program`. A
    /// matrix that is refused or incomplete has no walk: the message names each cell.
    pub fn new(program: &Path, matrix: &str, directory: &Path) -> Result<MatrixWalk, String> {
        let read = Matrix::read(directory).map_err(|refusal| refusal.to_string())?;
        let incomplete = read.incomplete(directory);
        if !incomplete.is_empty() {
            return Err(incomplete.join("\n"));
        }
        let cases = read.cases().into_iter().map(String::from).collect();
        // written to the handle itself: the capture of a test takes what `print!` writes and drops it with a stopped run
        let echo: Echo = Arc::new(|line: &str| {
            let _ = writeln!(std::io::stderr(), "{line}");
        });
        Ok(MatrixWalk { program: program.to_path_buf(), matrix: matrix.to_string(), cases, echo })
    }

    /// The walk whose ended cases are written by `echo`, in the place of the standard error of the process.
    pub fn echoing_to(mut self, echo: impl Fn(&str) + Send + Sync + 'static) -> MatrixWalk {
        self.echo = Arc::new(echo);
        self
    }

    /// The walk without the cases `split`, which other tests walk. A name no case has is refused, so a renamed case is not
    /// walked twice.
    pub fn without(mut self, split: &[&str]) -> Result<MatrixWalk, String> {
        self.require(split)?;
        self.cases.retain(|case| !split.contains(&case.as_str()));
        Ok(self)
    }

    /// The walk of the case `case` alone.
    pub fn only(mut self, case: &str) -> Result<MatrixWalk, String> {
        self.require(&[case])?;
        self.cases.retain(|kept| kept == case);
        Ok(self)
    }

    /// Refuses a name of `names` no case of the matrix has.
    fn require(&self, names: &[&str]) -> Result<(), String> {
        match names.iter().find(|name| !self.cases.iter().any(|case| case == *name)) {
            Some(unknown) => Err(format!("no cell of {} has the case `{unknown}`", self.matrix)),
            None => Ok(()),
        }
    }

    /// Walks every case and returns what each came to, the cases of a part together.
    pub fn walk(&self) -> WalkedMatrix {
        let parts = self.cases.len().div_ceil(Self::CASES_PER_PART);
        let queue: Mutex<VecDeque<Vec<String>>> = Mutex::new((0..parts).map(|part| self.cases.iter().skip(part).step_by(parts).cloned().collect()).collect());
        let reports = Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for _ in 0..parts.min(WalkSlot::LIMIT) {
                scope.spawn(|| self.walk_parts(&queue, &reports));
            }
        });
        WalkedMatrix { matrix: self.matrix.clone(), reports: reports.into_inner().unwrap_or_else(PoisonError::into_inner) }
    }

    /// Takes parts from `queue` until it is empty and adds their reports to `reports`.
    fn walk_parts(&self, queue: &Mutex<VecDeque<Vec<String>>>, reports: &Mutex<Vec<CaseReport>>) {
        loop {
            let next = queue.lock().unwrap_or_else(PoisonError::into_inner).pop_front();
            let Some(part) = next else { return };
            let walked = self.walk_part(part);
            reports.lock().unwrap_or_else(PoisonError::into_inner).extend(walked);
        }
    }

    /// Walks the cases `left` in one process, and in another those a process that broke did not reach.
    fn walk_part(&self, mut left: Vec<String>) -> Vec<CaseReport> {
        let mut reports = Vec::new();
        while !left.is_empty() {
            let ended = {
                let _slot = WalkSlot::take();
                PartProcess::run(&self.program, &self.matrix, &left, CaseEcho::new(&self.matrix, self.echo.clone()))
            };
            let walked = ended.reports(&left);
            left.retain(|case| !walked.iter().any(|report| &report.case == case));
            reports.extend(walked);
        }
        reports
    }
}

/// What a walk of a matrix came to.
#[derive(Clone, Debug)]
pub struct WalkedMatrix {
    matrix: String,
    reports: Vec<CaseReport>,
}

impl WalkedMatrix {
    /// What each case came to.
    pub fn reports(&self) -> &[CaseReport] {
        &self.reports
    }

    /// The most memory a process of the walk held, the programs it ran included [KiB].
    pub fn peak_kibibytes(&self) -> u64 {
        self.reports.iter().map(|report| report.peak_kibibytes).max().unwrap_or(0)
    }

    /// The number of cells and of comparisons, or every failure of the walk; both tell the time and the peak memory.
    pub fn totals(&self) -> Result<(usize, usize), String> {
        let failures: Vec<String> = self.reports.iter().filter(|report| report.failure.is_some()).map(CaseReport::lines).collect();
        let seconds: f64 = self.reports.iter().map(|report| report.seconds).sum();
        let summary = format!("{}: {} cases, {} failed, {seconds:.0} s of processes, peak {} MiB", self.matrix, self.reports.len(), failures.len(), self.peak_kibibytes() / 1024);
        for report in &self.reports {
            println!("{}/{}", self.matrix, report.lines());
        }
        println!("{summary}");
        if failures.is_empty() {
            Ok((self.reports.iter().map(|report| report.cells).sum(), self.reports.iter().map(|report| report.comparisons).sum()))
        } else {
            Err(format!("{summary}\n{}", failures.join("\n")))
        }
    }
}

/// The right to run one part: a process has [`LIMIT`](Self::LIMIT) of them, given back when dropped.
struct WalkSlot;

/// The slots taken.
static TAKEN: Mutex<usize> = Mutex::new(0);

/// Told when a slot is given back.
static GIVEN_BACK: Condvar = Condvar::new();

impl WalkSlot {
    /// The parts that run at once.
    const LIMIT: usize = 3;

    /// Waits for a slot and takes it.
    fn take() -> WalkSlot {
        let taken = TAKEN.lock().unwrap_or_else(PoisonError::into_inner);
        let mut free = GIVEN_BACK.wait_while(taken, |taken| *taken >= Self::LIMIT).unwrap_or_else(PoisonError::into_inner);
        *free += 1;
        WalkSlot
    }
}

impl Drop for WalkSlot {
    /// Gives the slot back.
    fn drop(&mut self) {
        *TAKEN.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        GIVEN_BACK.notify_one();
    }
}

/// What one run of `walk_matrix` left.
struct PartProcess {
    /// What it wrote to its output.
    output: String,
    /// How it ended, with the last lines of its error output.
    ending: String,
    /// The most memory it and the programs it ran held together [KiB].
    peak_kibibytes: u64,
}

impl PartProcess {
    /// The memory a part may hold, `rustc` and ngspice included: 6 GiB.
    const MEMORY_LIMIT_KIBIBYTES: u64 = 6 * 1024 * 1024;
    /// The time between two readings of a part's memory.
    const READING_INTERVAL: Duration = Duration::from_millis(100);
    /// The lines of the error output a failure quotes.
    const QUOTED_LINES: usize = 20;

    /// Runs `program` on `cases` of `matrix` and waits for its end.
    fn run(program: &Path, matrix: &str, cases: &[String], echo: CaseEcho) -> PartProcess {
        Self::watched(program, matrix, cases, echo).unwrap_or_else(|error| PartProcess { output: String::new(), ending: format!("{} did not run: {error}", program.display()), peak_kibibytes: 0 })
    }

    /// Runs `program`, its output and errors into files, so that nothing waits on a full pipe.
    fn watched(program: &Path, matrix: &str, cases: &[String], mut echo: CaseEcho) -> std::io::Result<PartProcess> {
        let directory = tempfile::tempdir()?;
        let (output, errors) = (directory.path().join("output"), directory.path().join("errors"));
        let mut child = Command::new(program).arg(matrix).arg("1/1").args(cases).stdin(Stdio::null()).stdout(File::create(&output)?).stderr(File::create(&errors)?).spawn()?;
        let mut peak_kibibytes = 0;
        let (status, stopped) = Self::wait(&mut child, &mut peak_kibibytes, || echo.follow(&output))?;
        echo.follow(&output);
        let written = String::from_utf8_lossy(&std::fs::read(&errors)?).into_owned();
        let lines: Vec<&str> = written.lines().collect();
        let quoted = lines[lines.len().saturating_sub(Self::QUOTED_LINES)..].join("\n");
        let cause = if stopped { format!("stopped at {} MiB, above the {} a part may hold", peak_kibibytes / 1024, Self::MEMORY_LIMIT_KIBIBYTES / 1024) } else { status.to_string() };
        Ok(PartProcess { output: String::from_utf8_lossy(&std::fs::read(&output)?).into_owned(), ending: format!("the process of the part ended: {cause}\n{quoted}"), peak_kibibytes })
    }

    /// Waits for the end of `child`, reading its memory on the way, and stops it, and the programs it runs, above the limit;
    /// returns how it ended and whether it was stopped.
    fn wait(child: &mut Child, peak_kibibytes: &mut u64, mut at_each_reading: impl FnMut()) -> std::io::Result<(ExitStatus, bool)> {
        loop {
            at_each_reading();
            if let Some(status) = child.try_wait()? {
                return Ok((status, false));
            }
            let running = ProcessMemory::of_descendants(child.id());
            *peak_kibibytes = (*peak_kibibytes).max(running.iter().map(|program| program.resident_kibibytes).sum());
            if *peak_kibibytes > Self::MEMORY_LIMIT_KIBIBYTES {
                child.kill()?;
                let status = child.wait()?;
                ProcessMemory::stop(&running[1..]);
                return Ok((status, true));
            }
            std::thread::sleep(Self::READING_INTERVAL);
        }
    }

    /// The reports of the cases of `asked` this run settled. A case it began and did not end fails with how the process
    /// ended; when it settled none at all, every case fails with it, so a program that cannot walk is not started forever.
    fn reports(&self, asked: &[String]) -> Vec<CaseReport> {
        let (mut reports, open) = CaseReport::read(&self.output);
        reports.retain(|report| asked.contains(&report.case));
        for report in &mut reports {
            report.peak_kibibytes = report.peak_kibibytes.max(self.peak_kibibytes);
        }
        let mut broken: Vec<&String> = asked.iter().filter(|case| open.as_ref() == Some(*case)).collect();
        if broken.is_empty() && reports.is_empty() {
            broken.extend(asked);
        }
        reports.extend(broken.into_iter().map(|case| CaseReport { case: case.clone(), cells: 0, comparisons: 0, seconds: 0.0, peak_kibibytes: self.peak_kibibytes, failure: Some(self.ending.clone()) }));
        reports
    }
}

/// What follows the output of one part as it grows and writes out the lines of each case that ended.
struct CaseEcho {
    matrix: String,
    echo: Echo,
    /// The bytes of the output already written out or passed over.
    followed: usize,
}

impl CaseEcho {
    /// The echo of one part of `matrix` through `echo`, nothing followed yet.
    fn new(matrix: &str, echo: Echo) -> CaseEcho {
        CaseEcho { matrix: matrix.to_string(), echo, followed: 0 }
    }

    /// Writes out what the file `output` gained since the last call: the whole lines of the reports, the line a case begins
    /// with and a line not yet whole left out.
    fn follow(&mut self, output: &Path) {
        let Ok(written) = std::fs::read(output) else { return };
        let gained = &written[self.followed.min(written.len())..];
        let Some(end) = gained.iter().rposition(|byte| *byte == b'\n') else { return };
        for line in String::from_utf8_lossy(&gained[..end]).lines() {
            if !CaseReport::is_start(line) {
                (self.echo)(&format!("{}/{line}", self.matrix));
            }
        }
        self.followed += end + 1;
    }
}

/// A running program and the memory it holds, as Linux tells them under `/proc`; elsewhere nothing is known of either.
struct ProcessMemory {
    /// The process id.
    process: u32,
    /// The memory it holds now [KiB].
    resident_kibibytes: u64,
}

impl ProcessMemory {
    /// The process `root` first, then every process it started and those started.
    fn of_descendants(root: u32) -> Vec<ProcessMemory> {
        let mut found = vec![ProcessMemory::of(root)];
        let mut next = 0;
        while next < found.len() {
            let children = Self::children(found[next].process);
            found.extend(children.into_iter().map(ProcessMemory::of));
            next += 1;
        }
        found
    }

    /// The memory `process` holds; 0 for one that ended.
    fn of(process: u32) -> ProcessMemory {
        let status = std::fs::read_to_string(format!("/proc/{process}/status")).unwrap_or_default();
        let resident = status.lines().find_map(|line| line.strip_prefix("VmRSS:")).and_then(|size| size.split_whitespace().next()?.parse().ok());
        ProcessMemory { process, resident_kibibytes: resident.unwrap_or(0) }
    }

    /// The processes the threads of `process` started and that still run.
    fn children(process: u32) -> Vec<u32> {
        let Ok(threads) = std::fs::read_dir(format!("/proc/{process}/task")) else { return Vec::new() };
        let lists = threads.flatten().filter_map(|thread| std::fs::read_to_string(thread.path().join("children")).ok());
        lists.flat_map(|list| list.split_whitespace().filter_map(|child| child.parse().ok()).collect::<Vec<u32>>()).collect()
    }

    /// Stops `running`, each by its own id: a `rustc` or an ngspice whose part was stopped. One that ended is no error.
    fn stop(running: &[ProcessMemory]) {
        for program in running {
            let _ = Command::new("kill").arg("-KILL").arg(program.process.to_string()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
    }
}
