//! The capped run of DP-P1 AC 1: the target's own executable run again under `ulimit -v` of 2 GiB, for `counter64` at 20 000 000 cycles.

use std::process::Command;

use crate::gate::{BenchGate, BenchVerdict};

/// The variable the capped child carries, so it does not run a capped run of its own.
const CHILD_VARIABLE: &str = "DIGITAL_BENCH_CAPPED_CHILD";

/// The re-run of the target under a memory cap.
pub struct BenchCappedRun;

impl BenchCappedRun {
    /// The cycles of the capped run.
    const CYCLES: u64 = 20_000_000;

    /// Whether this process is the capped child.
    pub fn is_child() -> bool {
        std::env::var_os(CHILD_VARIABLE).is_some()
    }

    /// Whether the capped run is asked for: `DIGITAL_BENCH_LONG=1`, and this is not the child.
    pub fn is_asked() -> bool {
        !BenchCappedRun::is_child() && std::env::var("DIGITAL_BENCH_LONG").is_ok_and(|text| text == "1")
    }

    /// Runs the capped child and judges `GATE DP-P1.1`: it must complete and print its probe equal to the cycles.
    pub fn gate() -> BenchGate {
        let executable = std::env::current_exe().expect("the target's executable");
        let script = format!("ulimit -v 2097152; exec \"{}\" --nocapture --exact digital_throughput", executable.display());
        let output = Command::new("sh")
            .args(["-c", &script])
            .env(CHILD_VARIABLE, "1")
            .env("DIGITAL_BENCH", "counter64")
            .env("DIGITAL_BENCH_CYCLES", BenchCappedRun::CYCLES.to_string())
            .output();
        let verdict = match output {
            Ok(done) => BenchCappedRun::judge(done.status.success(), &String::from_utf8_lossy(&done.stdout)),
            Err(error) => BenchVerdict::Skipped(format!("the child did not start: {error}")),
        };
        BenchGate { criterion: "DP-P1.1".into(), case: "counter64".into(), statement: format!("{} cycles under ulimit -v 2 GiB completes with probe = cycles", BenchCappedRun::CYCLES), verdict }
    }

    /// Pass when the child exited cleanly and its `CASE` record ends with the probe equal to the cycles.
    pub fn judge(succeeded: bool, stdout: &str) -> BenchVerdict {
        let wanted = format!("probe={}", BenchCappedRun::CYCLES);
        let printed = stdout.lines().filter_map(BenchCappedRun::case_record).any(|record| record.trim_end().ends_with(&wanted));
        if succeeded && printed { BenchVerdict::Pass } else { BenchVerdict::Fail }
    }

    /// The `CASE counter64` record of a line, wherever libtest puts it: at the start, or after the
    /// `test digital_throughput ... ` prefix that `--nocapture` writes before the first line a test prints.
    fn case_record(line: &str) -> Option<&str> {
        const RECORD: &str = "CASE counter64 ";
        let (prefix, _) = line.split_once(RECORD)?;
        (prefix.is_empty() || prefix.ends_with(' ')).then(|| &line[prefix.len()..])
    }
}

#[cfg(test)]
mod tests {
    use super::BenchCappedRun;
    use crate::gate::BenchVerdict;

    #[test]
    fn a_child_that_died_or_printed_another_probe_fails() {
        let good = "CASE counter64 cycles=20000000 ns/cycle=1 probe=20000000\n";
        assert_eq!(BenchCappedRun::judge(true, good), BenchVerdict::Pass);
        assert_eq!(BenchCappedRun::judge(false, good), BenchVerdict::Fail);
        assert_eq!(BenchCappedRun::judge(true, "CASE counter64 cycles=20000000 probe=7\n"), BenchVerdict::Fail);
    }

    #[test]
    fn the_case_record_is_found_after_the_prefix_libtest_writes_under_nocapture() {
        let prefixed = "test digital_throughput ... CASE counter64 cycles=20000000 ns/cycle=1 probe=20000000\n";
        let plain = "running 1 test\nCASE counter64 cycles=20000000 ns/cycle=1 probe=20000000\n";
        assert_eq!(BenchCappedRun::judge(true, prefixed), BenchVerdict::Pass);
        assert_eq!(BenchCappedRun::judge(true, plain), BenchVerdict::Pass);
        assert_eq!(BenchCappedRun::judge(false, prefixed), BenchVerdict::Fail);
        assert_eq!(BenchCappedRun::judge(true, "test digital_throughput ... CASE counter64 cycles=20000000 probe=7\n"), BenchVerdict::Fail);
        assert_eq!(BenchCappedRun::judge(true, "test digital_throughput ... NOTACASE counter64 probe=20000000\n"), BenchVerdict::Fail);
    }
}
