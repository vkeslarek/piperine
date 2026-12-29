//! What a net did over a run, and the record a second simulator left of it. The unit is one line per instant at which the net changed, with the value it
//! had when the instant went quiet: a transient of an MSL design and a Verilog testbench are brought to it, so neither one's microsteps count.
//!
//! A twin is a Verilog file of `oracle/verilog/` whose module `testbench` prints `<net> <time> <binary digits>` with `$display` on each change, the initial
//! values at time 0 included, and calls `$finish`. Its record is the file `<twin>.changes` beside it:
//!
//! ```text
//! # verilator 5.032
//! # sha256 <of the .v file>
//! q	5000000	1
//! ```
//!
//! The time of a record is in ticks of one femtosecond, the solver's. A gate run only reads records; with `PIPERINE_RECORD_VERILATOR=1` in the environment
//! the same test runs Verilator and writes them.

use std::path::{Path, PathBuf};
use std::process::Command;

use piperine_parity::mixed_design::Seen;
use sha2::{Digest, Sha256};

/// What a named net did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeList {
    /// The name the record gives the net.
    pub net: String,
    /// `(tick, value as binary digits, the highest first)`, one entry per instant at which the net changed, in order; the first is its initial value.
    pub changes: Vec<(i64, String)>,
}

impl ChangeList {
    /// The changes of `net`: of the entries of one tick the last is kept, and an entry that repeats the value before it is no change.
    pub fn new(net: &str, entries: impl IntoIterator<Item = (i64, String)>) -> ChangeList {
        let mut quiet: Vec<(i64, String)> = Vec::new();
        for (tick, value) in entries {
            match quiet.last_mut() {
                Some(last) if last.0 == tick => last.1 = value,
                _ => quiet.push((tick, value)),
            }
        }
        let mut changes: Vec<(i64, String)> = Vec::new();
        for (tick, value) in quiet {
            if changes.last().is_none_or(|(_, held)| *held != value) {
                changes.push((tick, value));
            }
        }
        ChangeList { net: net.to_string(), changes }
    }

    /// The changes of the net at `path` (`Top.q`) in what a transient of an MSL design observed, under the record's name `net`: the lowest `width` bits of
    /// its bytes, the low byte first. For a net of a `bool` or of an unsigned integer.
    pub fn of_run(seen: &Seen, path: &str, net: &str, width: usize) -> ChangeList {
        ChangeList::new(net, seen.series_of(path).into_iter().map(|(tick, bytes)| (tick, ChangeList::digits(&bytes, width))))
    }

    /// The lowest `width` bits of `bytes`, the low byte first, written the highest bit first.
    fn digits(bytes: &[u8], width: usize) -> String {
        let bit = |index: usize| bytes.get(index / 8).is_some_and(|byte| byte >> (index % 8) & 1 == 1);
        (0..width).rev().map(|index| if bit(index) { '1' } else { '0' }).collect()
    }

    /// The first instant at which this list and `other` hold different values, naming the net, the tick and what each holds; `None` when they are equal.
    pub fn difference_from(&self, other: &ChangeList, (mine, theirs): (&str, &str)) -> Option<String> {
        let at = (0..self.changes.len().max(other.changes.len())).find(|index| self.changes.get(*index) != other.changes.get(*index))?;
        let ticks = [self, other].into_iter().filter_map(|list| list.changes.get(at)).map(|(tick, _)| *tick);
        let tick = ticks.min()?;
        Some(format!("net `{}`: at tick {tick} {mine} holds {}, {theirs} {}", self.net, self.value_at(tick), other.value_at(tick)))
    }

    /// The value held at `tick`, as a report writes it.
    fn value_at(&self, tick: i64) -> String {
        self.changes.iter().rev().find(|(change, _)| *change <= tick).map_or_else(|| "nothing yet".to_string(), |(_, value)| format!("`{value}`"))
    }
}

/// The record of one twin: which tool made it, from which text, and what each net did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OracleRecord {
    /// The version of the tool.
    pub version: String,
    /// The SHA-256 of the twin's Verilog text it was made from, in hex digits.
    pub twin_hash: String,
    /// The nets, in the order each is first named.
    pub nets: Vec<ChangeList>,
}

impl OracleRecord {
    /// The record written `text`.
    pub fn parse(text: &str) -> Result<OracleRecord, String> {
        let headed = |name: &str| text.lines().find_map(|line| line.strip_prefix(&format!("# {name} "))).map(|value| value.trim().to_string()).ok_or_else(|| format!("no line `# {name} …`"));
        let lines = text.lines().filter(|line| !line.is_empty() && !line.starts_with('#'));
        let entries = lines.map(|line| match line.split('\t').collect::<Vec<_>>()[..] {
            [net, tick, value] => tick.parse::<i64>().map(|tick| (net.to_string(), tick, value.to_string())).map_err(|error| format!("`{line}`: {error}")),
            _ => Err(format!("`{line}` is not `net<TAB>tick<TAB>value`")),
        });
        Ok(OracleRecord { version: headed("verilator")?, twin_hash: headed("sha256")?, nets: OracleRecord::by_net(&entries.collect::<Result<Vec<_>, _>>()?) })
    }

    /// The record as its file holds it.
    pub fn text(&self) -> String {
        let lines = self.nets.iter().flat_map(|list| list.changes.iter().map(move |(tick, value)| format!("{}\t{tick}\t{value}\n", list.net)));
        format!("# verilator {}\n# sha256 {}\n{}", self.version, self.twin_hash, lines.collect::<String>())
    }

    /// What the record says of `net`.
    pub fn net(&self, net: &str) -> Result<&ChangeList, String> {
        self.nets.iter().find(|list| list.net == net).ok_or_else(|| format!("the record has no net `{net}` (it has {})", self.nets.iter().map(|list| list.net.as_str()).collect::<Vec<_>>().join(", ")))
    }

    /// The entries grouped by net, in the order each net is first named.
    fn by_net(entries: &[(String, i64, String)]) -> Vec<ChangeList> {
        let mut names: Vec<&str> = Vec::new();
        for (net, _, _) in entries {
            if !names.contains(&net.as_str()) {
                names.push(net);
            }
        }
        let of_net = |name: &str| ChangeList::new(name, entries.iter().filter(|(net, _, _)| net == name).map(|(_, tick, value)| (*tick, value.clone())));
        names.into_iter().map(of_net).collect()
    }

    /// The SHA-256 of `text`, in hex digits.
    pub fn hash(text: &str) -> String {
        Sha256::digest(text.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

/// A Verilog twin and the tool that records it.
#[derive(Clone, Debug)]
pub struct VerilogTwin {
    directory: PathBuf,
    name: String,
    /// How many ticks of one femtosecond one unit of the testbench's `$time` is.
    ticks_per_unit: i64,
    program: String,
}

impl VerilogTwin {
    /// The variable that asks for the record to be written instead of read.
    pub const RECORDING: &str = "PIPERINE_RECORD_VERILATOR";

    /// The twin `<name>.v` of `oracle/verilog/`, whose testbench prints times of `ticks_per_unit` femtoseconds each (1 000 000 under `` `timescale 1ns/1ns ``).
    pub fn new(name: &str, ticks_per_unit: i64) -> VerilogTwin {
        VerilogTwin { directory: Path::new(env!("CARGO_MANIFEST_DIR")).join("oracle/verilog"), name: name.to_string(), ticks_per_unit, program: "verilator".to_string() }
    }

    /// The twin's record: read and held to the twin's text, or made anew and written when the environment asks for it.
    pub fn record(&self) -> Result<OracleRecord, String> {
        if std::env::var_os(VerilogTwin::RECORDING).is_some_and(|value| value == "1") { self.record_anew() } else { self.recorded() }
    }

    /// The record on disk; the fault when there is none, or when it was made from another text of the twin.
    pub fn recorded(&self) -> Result<OracleRecord, String> {
        let again = format!("record it again with `{}=1 cargo test -p piperine-conformance --test conformance oracle_digital`", VerilogTwin::RECORDING);
        let path = self.path("changes");
        let text = std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}; {again}", path.display()))?;
        let record = OracleRecord::parse(&text).map_err(|fault| format!("{}: {fault}", path.display()))?;
        if record.twin_hash != OracleRecord::hash(&self.source()?) {
            return Err(format!("the twin `{}` was edited after its record was made; {again}", self.name));
        }
        Ok(record)
    }

    /// Runs the tool on the twin and writes its record.
    pub fn record_anew(&self) -> Result<OracleRecord, String> {
        let source = self.source()?;
        let version = self.run_tool(&["--version"])?;
        let version = version.split_whitespace().nth(1).unwrap_or(version.trim()).to_string();
        let build = tempfile::tempdir().map_err(|error| format!("a build directory: {error}"))?;
        let (directory, file) = (build.path().to_string_lossy().into_owned(), self.path("v").to_string_lossy().into_owned());
        self.run_tool(&["--binary", "--timing", "-j", "1", "--top-module", "testbench", "--Mdir", &directory, "-o", "twin", &file])?;
        let printed = VerilogTwin::output_of(&build.path().join("twin").to_string_lossy(), &[])?;
        let record = OracleRecord { version, twin_hash: OracleRecord::hash(&source), nets: OracleRecord::by_net(&self.entries(&printed)?) };
        let path = self.path("changes");
        std::fs::write(&path, record.text()).map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(record)
    }

    /// The entries the testbench printed; a line that starts with `-` is the tool's own (`- twin.v:9: Verilog $finish`).
    fn entries(&self, printed: &str) -> Result<Vec<(String, i64, String)>, String> {
        let lines = printed.lines().filter(|line| !line.trim().is_empty() && !line.starts_with('-'));
        let entry = |line: &str| {
            let fault = || format!("the testbench of `{}` printed `{line}`, not `<net> <time> <binary digits>`", self.name);
            let words: Vec<&str> = line.split_whitespace().collect();
            let [net, time, value] = words[..] else { return Err(fault()) };
            let time: i64 = time.parse().map_err(|_| fault())?;
            Ok((net.to_string(), time * self.ticks_per_unit, value.to_string()))
        };
        lines.map(entry).collect()
    }

    /// The Verilog text of the twin.
    fn source(&self) -> Result<String, String> {
        let path = self.path("v");
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))
    }

    /// The twin's file with `extension`.
    fn path(&self, extension: &str) -> PathBuf {
        self.directory.join(format!("{}.{extension}", self.name))
    }

    /// Runs the recording tool with `arguments`; what it printed.
    fn run_tool(&self, arguments: &[&str]) -> Result<String, String> {
        VerilogTwin::output_of(&self.program, arguments)
    }

    /// Runs `program`; what it printed, or the fault naming it.
    fn output_of(program: &str, arguments: &[&str]) -> Result<String, String> {
        let output = Command::new(program).args(arguments).output().map_err(|error| format!("`{program}` cannot be run, and a record is made with it: {error}"))?;
        if !output.status.success() {
            return Err(format!("`{program} {}` failed: {}", arguments.join(" "), String::from_utf8_lossy(&output.stderr)));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lists and twins of the tests.
    struct Planted;

    impl Planted {
        /// The list of `q` with these changes.
        fn list(changes: &[(i64, &str)]) -> ChangeList {
            ChangeList::new("q", changes.iter().map(|(tick, value)| (*tick, value.to_string())))
        }

        /// The first difference between two lists of `q`.
        fn difference(mine: &[(i64, &str)], theirs: &[(i64, &str)]) -> Option<String> {
            Planted::list(mine).difference_from(&Planted::list(theirs), ("the design", "the record"))
        }

        /// A twin in `directory`, recorded by `program`.
        fn twin(directory: &Path, program: &str) -> VerilogTwin {
            VerilogTwin { directory: directory.to_path_buf(), name: "flop".to_string(), ticks_per_unit: 1000, program: program.to_string() }
        }
    }

    #[test]
    fn an_instant_counts_once_and_a_repeated_value_is_no_change() {
        assert_eq!(Planted::list(&[(0, "0"), (5, "1"), (5, "0"), (7, "0"), (9, "0"), (9, "1")]).changes, [(0, "0".to_string()), (9, "1".to_string())]);
        assert_eq!(ChangeList::digits(&[0b1010_0001, 0b10], 10), "1010100001");
        assert_eq!(ChangeList::digits(&[1], 1), "1");
    }

    #[test]
    fn the_first_difference_is_named() {
        let record = [(0, "0"), (10, "1"), (20, "0")];
        assert_eq!(Planted::difference(&record, &record), None);
        assert_eq!(Planted::difference(&[(0, "0"), (12, "1"), (20, "0")], &record).as_deref(), Some("net `q`: at tick 10 the design holds `0`, the record `1`"));
        assert_eq!(Planted::difference(&[(0, "0"), (10, "1")], &record).as_deref(), Some("net `q`: at tick 20 the design holds `1`, the record `0`"));
        assert_eq!(Planted::difference(&[(0, "0"), (10, "x"), (20, "0")], &record).as_deref(), Some("net `q`: at tick 10 the design holds `x`, the record `1`"));
        assert_eq!(Planted::difference(&[], &record).as_deref(), Some("net `q`: at tick 0 the design holds nothing yet, the record `0`"));
    }

    #[test]
    fn a_record_reads_back_as_it_was_written() {
        let text = "# verilator 5.032\n# sha256 ab\nq\t0\t0\nn\t0\t00\nq\t5\t1\n";
        let record = OracleRecord::parse(text).expect("a record");
        assert_eq!((record.version.as_str(), record.twin_hash.as_str()), ("5.032", "ab"));
        assert_eq!(record.net("q"), Ok(&Planted::list(&[(0, "0"), (5, "1")])));
        assert_eq!(record.net("d"), Err("the record has no net `d` (it has q, n)".to_string()));
        assert_eq!(OracleRecord::parse(&record.text()), Ok(record));
        assert_eq!(OracleRecord::parse("q\t0\t0\n"), Err("no line `# verilator …`".to_string()));
        assert_eq!(OracleRecord::parse("# verilator 5\n# sha256 ab\nq 0 0\n"), Err("`q 0 0` is not `net<TAB>tick<TAB>value`".to_string()));
    }

    #[test]
    fn a_record_of_another_twin_is_refused() {
        let directory = tempfile::tempdir().expect("a directory");
        let twin = Planted::twin(directory.path(), "verilator");
        std::fs::write(twin.path("v"), "module testbench; endmodule\n").expect("the twin");
        std::fs::write(twin.path("changes"), format!("# verilator 5.032\n# sha256 {}\nq\t0\t1\n", OracleRecord::hash("module testbench; endmodule\n"))).expect("the record");
        assert_eq!(twin.recorded().expect("the record is the twin's").net("q"), Ok(&Planted::list(&[(0, "1")])));
        std::fs::write(twin.path("v"), "module testbench; initial $finish; endmodule\n").expect("the twin");
        assert_eq!(twin.recorded(), Err("the twin `flop` was edited after its record was made; record it again with `PIPERINE_RECORD_VERILATOR=1 cargo test -p piperine-conformance --test conformance oracle_digital`".to_string()));
    }

    #[test]
    fn recording_without_the_tool_fails_naming_it() {
        let directory = tempfile::tempdir().expect("a directory");
        let twin = Planted::twin(directory.path(), "no-such-verilator");
        std::fs::write(twin.path("v"), "module testbench; endmodule\n").expect("the twin");
        let fault = twin.record_anew().expect_err("no tool");
        assert!(fault.starts_with("`no-such-verilator` cannot be run, and a record is made with it: "), "{fault}");
    }

    #[test]
    fn what_the_testbench_prints_is_read_in_ticks() {
        let twin = Planted::twin(Path::new("."), "verilator");
        assert_eq!(twin.entries("q 0 0\n\nq 5 1\n- flop.v:9: Verilog $finish\n"), Ok(vec![("q".to_string(), 0, "0".to_string()), ("q".to_string(), 5000, "1".to_string())]));
        assert_eq!(twin.entries("ready\n"), Err("the testbench of `flop` printed `ready`, not `<net> <time> <binary digits>`".to_string()));
    }
}
