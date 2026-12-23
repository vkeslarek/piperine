//! Walks one part of a matrix of the SPICE models against ngspice in a process of its own, and reports every cell:
//! `walk_matrix <family/matrix> <part>/<parts> [<case> ...] [-<case> ...]`. The named cases are the only ones walked,
//! or, with none named, every case but those written with a `-`; of them this process takes each `parts`-th from the
//! `part`-th on, counted from 1. A cell that fails does not end the walk, as it does in the matrix's own test; the exit
//! status is a failure when one did.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use piperine_parity::ngspice::Ngspice;
use piperine_parity::spice::walker::MatrixWalker;

/// The part of a matrix one process walks.
struct MatrixPart {
    /// The matrix, `family/matrix` under `tests/spice`.
    matrix: String,
    /// The number of this part, from 1.
    part: usize,
    /// The number of parts.
    parts: usize,
    /// The only cases walked; empty for every case.
    named: Vec<String>,
    /// The cases left to another process.
    left_out: Vec<String>,
}

impl MatrixPart {
    /// How the program is called.
    const USAGE: &'static str = "walk_matrix <family/matrix> <part>/<parts> [<case> ...] [-<case> ...]";

    /// The part the arguments state.
    fn of(arguments: &[String]) -> Result<MatrixPart, String> {
        let [matrix, share, cases @ ..] = arguments else { return Err(Self::USAGE.to_string()) };
        let numbers = share.split_once('/').and_then(|(part, parts)| Some((part.parse::<usize>().ok()?, parts.parse::<usize>().ok()?)));
        let Some((part, parts)) = numbers.filter(|(part, parts)| (1..=*parts).contains(part)) else {
            return Err(format!("`{share}` is no part of a matrix: {}", Self::USAGE));
        };
        let left_out = cases.iter().filter_map(|case| case.strip_prefix('-')).map(String::from).collect();
        let named = cases.iter().filter(|case| !case.starts_with('-')).cloned().collect();
        Ok(MatrixPart { matrix: matrix.clone(), part, parts, named, left_out })
    }

    /// The cases of `walker`'s matrix this process walks. A name no case has is refused, so a renamed case is not lost.
    fn cases(&self, walker: &MatrixWalker) -> Result<Vec<String>, String> {
        let every = walker.cases();
        if let Some(unknown) = self.named.iter().chain(&self.left_out).find(|name| !every.contains(&name.as_str())) {
            return Err(format!("no cell of {} has the case `{unknown}`", self.matrix));
        }
        let taken = |case: &&str| (self.named.is_empty() || self.named.iter().any(|name| name == case)) && !self.left_out.iter().any(|name| name == case);
        Ok(every.into_iter().filter(taken).skip(self.part - 1).step_by(self.parts).map(String::from).collect())
    }

    /// The most memory this process has held, as Linux states it; empty elsewhere.
    fn peak_memory() -> String {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        status.lines().find_map(|line| line.strip_prefix("VmHWM:")).map(|size| size.trim().to_string()).unwrap_or_default()
    }

    /// What the cells of `case` came to: the number of comparisons, or the text of the failure.
    fn outcome(walker: &MatrixWalker, case: &str) -> Result<usize, String> {
        match catch_unwind(AssertUnwindSafe(|| walker.walk_case(case))) {
            Ok(walked) => walked.map(|cells| cells.iter().map(|cell| cell.comparisons).sum()),
            Err(payload) => Err(payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| payload.downcast_ref::<&str>().map(|text| text.to_string()))
                .unwrap_or_else(|| "a panic with no text".to_string())),
        }
    }

    /// Walks the part, a line for each case, and returns the number of cases that failed.
    fn walk(&self) -> Result<usize, String> {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/spice").join(&self.matrix);
        let walker = MatrixWalker::new(&directory, Ngspice::from_environment())?;
        let mut failed = 0;
        for case in self.cases(&walker)? {
            let started = Instant::now();
            let outcome = Self::outcome(&walker, &case);
            let spent = started.elapsed().as_secs_f64();
            let peak = Self::peak_memory();
            match outcome {
                Ok(comparisons) => println!("PASS {}/{case}: {comparisons} comparisons, {spent:.1} s, peak {peak}", self.matrix),
                Err(failure) => {
                    failed += 1;
                    println!("FAIL {}/{case}: {spent:.1} s, peak {peak}\n{failure}", self.matrix);
                }
            }
        }
        Ok(failed)
    }
}

/// Walks the part the arguments state.
fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match MatrixPart::of(&arguments).and_then(|part| part.walk()) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(failed) => {
            println!("{failed} cases failed");
            ExitCode::FAILURE
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}
