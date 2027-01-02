//! A case: one MSL file of `cases/<part>/` whose header says which items it holds and what must happen to it.
//!
//! The header is the block of `//!` lines the file opens with; every line of it is one entry:
//!
//! ```text
//! //! items: 3.4.2, 3.4.3
//! //! expect: run transient stop=20n max_step=1n
//! //! checks: 3.4.2, 3.4.3
//! ```
//!
//! | `expect:` | What must happen |
//! | --------- | ---------------- |
//! | `accept` | the program has no diagnostic, not even a warning |
//! | `refuse E0318 at 7:21` | exactly this error, at this line and column, both from 1; one line per error |
//! | `refuse E0414 in analog.msl` | the same, its position in another file, by the name a report gives it: a module of `std` |
//! | `warn W0101 at 5:25` | the program is accepted with exactly this warning; one line per warning |
//! | `run <analysis> [key=value …]` | the run ends, and all the entries below hold; there is at least one |
//! | `fail <analysis> [key=value …] E0501` | the program is accepted and its run fails with this code |
//!
//! | Entry of a case that is run | What must be so |
//! | --------------------------- | --------------- |
//! | `checks: 3.4.2, 3.4.3 low` | the `require` of each name ran and passed, and no `require` ran that no entry lists; a name is its item, with more words after a space when an item needs several |
//! | `std_checks: hold, 22.5.5/2 setup` | the same of a `require` that a module of `std` writes with a name of its own; after an item, its passing proves the item |
//! | `row: <item>: <column> at <point> is <value> [within <contract>]` | the cell of the table, in the row whose first cell is the point (a frequency, a swept value, a time, a signal, a param); one line per cell |
//! | `record: <item>: <stream> count <number>` | the run wrote so many records of the stream |
//! | `record: <item>: <stream>[<place>].<field> is <value> [within <contract>]` | the field of that record of the stream, the first being 0 |
//!
//! Each item of a case that is run is named by one of these entries. The keys of a run are those of a run request (`CaseRun::KEYS`; `print` and `wrt` may
//! come more than once), a number takes the suffixes of a literal, and `set:<path>=<value>` gives a param its value. A contract is a constant of
//! `ToleranceContract`: a real is always claimed within one, a phase, which a table gives in degrees, within `AC_PHASE`, any other value by its text alone. Any
//! other remark goes in a `//` comment.

use std::path::{Path, PathBuf};

use piperine_api::{HostValue, RequestOverrides};
use piperine_language::msl::lexer::NumberLiteral;

use crate::ledger::CitedCase;
use crate::run_expectation::RunExpectation;

/// Where a diagnostic points.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticPlace {
    /// The line and the column of its primary label in the case, both from 1: `7:21`.
    Case(String),
    /// The name of another file, which holds its primary label.
    File(String),
}

/// A diagnostic and its place.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlacedCode {
    /// The diagnostic's code.
    pub code: String,
    /// Where it points.
    pub place: DiagnosticPlace,
}

impl PlacedCode {
    /// The diagnostic written `E0318 at 7:21` or `E0414 in analog.msl`.
    fn parse(text: &str) -> Result<PlacedCode, String> {
        let fault = || format!("`{text}` is not `<code> at <line>:<column>` or `<code> in <file>`");
        if let Some((code, file)) = text.split_once(" in ") {
            let named = CaseFile::is_code(code) && file.ends_with(".msl") && !file.contains(' ');
            return if named { Ok(PlacedCode { code: code.to_string(), place: DiagnosticPlace::File(file.to_string()) }) } else { Err(fault()) };
        }
        let (code, place) = text.split_once(" at ").ok_or_else(fault)?;
        let (line, column) = place.split_once(':').ok_or_else(fault)?;
        if !CaseFile::is_code(code) || line.parse::<usize>().is_err() || column.parse::<usize>().is_err() {
            return Err(fault());
        }
        Ok(PlacedCode { code: code.to_string(), place: DiagnosticPlace::Case(place.to_string()) })
    }
}

impl std::fmt::Display for PlacedCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.place {
            DiagnosticPlace::Case(place) => write!(formatter, "{} at {place}", self.code),
            DiagnosticPlace::File(file) => write!(formatter, "{} in {file}", self.code),
        }
    }
}

/// The run a case asks for.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CaseRun {
    /// The analysis and its keys, in the order written: `("stop", "20n")`.
    pub keys: Vec<(String, String)>,
    /// The analysis.
    pub analysis: String,
}

impl CaseRun {
    /// The keys of a run request a case may give.
    pub const KEYS: [&str; 17] = ["top", "print", "output", "wrt", "stop", "max_step", "print_step", "sweep", "from", "to", "step", "per_decade", "points", "temp", "resolution", "maxmicro", "maxrounds"];

    /// The run written `transient stop=20n max_step=1n`.
    fn parse(text: &str) -> Result<CaseRun, String> {
        let mut words = text.split_whitespace();
        let analysis = words.next().ok_or("no analysis is named")?.to_string();
        let keys = words.map(|word| word.split_once('=').map(|(key, value)| (key.to_string(), value.to_string())).ok_or_else(|| format!("`{word}` is not `key=value`"))).collect::<Result<_, _>>()?;
        let run = CaseRun { keys, analysis };
        run.overrides()?;
        Ok(run)
    }

    /// Whether the run names its top module.
    pub fn names_top(&self) -> bool {
        self.keys.iter().any(|(key, _)| key == "top")
    }

    /// The request this run is.
    pub fn overrides(&self) -> Result<RequestOverrides, String> {
        let mut request = RequestOverrides { analysis: Some(self.analysis.clone()), ..RequestOverrides::default() };
        for (key, value) in &self.keys {
            if let Some(path) = key.strip_prefix("set:") {
                request.params.push((path.to_string(), HostValue::Text(value.clone())));
                continue;
            }
            match key.as_str() {
                "top" => request.top = Some(value.clone()),
                "print" => request.print.push(value.clone()),
                "output" => request.output = Some(value.clone()),
                "wrt" => request.with_respect_to.push(value.clone()),
                "sweep" => request.sweep = Some(value.clone()),
                "stop" => request.stop = Some(CaseRun::real(value)?),
                "max_step" => request.max_step = Some(CaseRun::real(value)?),
                "print_step" => request.print_step = Some(CaseRun::real(value)?),
                "from" => request.from = Some(CaseRun::real(value)?),
                "to" => request.to = Some(CaseRun::real(value)?),
                "step" => request.step = Some(CaseRun::real(value)?),
                "temp" => request.temp = Some(CaseRun::real(value)?),
                "resolution" => request.resolution = Some(CaseRun::real(value)?),
                "per_decade" => request.per_decade = Some(CaseRun::count(value)?),
                "points" => request.points = Some(CaseRun::count(value)?),
                "maxmicro" => request.maxmicro = Some(CaseRun::count(value)?),
                "maxrounds" => request.maxrounds = Some(CaseRun::count(value)?),
                _ => return Err(format!("`{key}` is no key of a run ({})", CaseRun::KEYS.join(", "))),
            }
        }
        Ok(request)
    }

    /// The real written `text`, with a suffix or a sign.
    pub(crate) fn real(text: &str) -> Result<f64, String> {
        let (sign, digits) = text.strip_prefix('-').map_or((1.0, text), |digits| (-1.0, digits));
        let starts = digits.starts_with(|c: char| c.is_ascii_digit());
        let value = if starts { NumberLiteral::new(digits).float_value() } else { f64::NAN };
        if value.is_nan() { Err(format!("`{text}` is not a number")) } else { Ok(sign * value) }
    }

    /// The whole number written `text`.
    fn count(text: &str) -> Result<u32, String> {
        text.parse().map_err(|_| format!("`{text}` is not a whole number"))
    }
}

/// What must happen to a case.
#[derive(Clone, Debug, PartialEq)]
pub enum CaseExpectation {
    /// No diagnostic.
    Accept,
    /// Exactly these errors.
    Refuse(Vec<PlacedCode>),
    /// Accepted, with exactly these warnings.
    Warn(Vec<PlacedCode>),
    /// The run ends, and what the header expects of it is so.
    Run {
        /// The run.
        run: CaseRun,
        /// What must be so.
        expected: RunExpectation,
    },
    /// The run fails.
    Fail {
        /// The run.
        run: CaseRun,
        /// The code it fails with.
        code: String,
    },
}

/// The entries of a header, in the order written.
struct CaseHeader<'t> {
    /// The key and the value of each.
    entries: Vec<(&'t str, &'t str)>,
}

impl<'t> CaseHeader<'t> {
    /// The entries that say what must be so of a run.
    const OF_A_RUN: [&'static str; 4] = ["checks", "std_checks", "row", "record"];

    /// The header `text` opens with.
    fn read(text: &'t str) -> Result<CaseHeader<'t>, String> {
        let entry = |line: &'t str| line.split_once(':').map(|(key, value)| (key.trim(), value.trim())).ok_or_else(|| format!("the header line `{}` is not `key: value`", line.trim()));
        let entries = text.lines().map_while(|line| line.strip_prefix("//!")).map(entry).collect::<Result<Vec<_>, String>>()?;
        let known = |key: &str| ["items", "expect"].contains(&key) || CaseHeader::OF_A_RUN.contains(&key);
        match entries.iter().find(|(key, _)| !known(key)) {
            Some((key, _)) => Err(format!("`{key}` is no entry of a header (`items`, `expect`, `{}`)", CaseHeader::OF_A_RUN.join("`, `"))),
            None => Ok(CaseHeader { entries }),
        }
    }

    /// The value of every entry `wanted`.
    fn values(&self, wanted: &str) -> Vec<&'t str> {
        self.entries.iter().filter(|(key, _)| *key == wanted).map(|(_, value)| *value).collect()
    }

    /// The names the entries `wanted` list, separated by commas.
    fn listed(&self, wanted: &str) -> Vec<String> {
        self.values(wanted).into_iter().flat_map(|value| value.split(',')).map(|part| part.trim().to_string()).filter(|part| !part.is_empty()).collect()
    }

    /// The first entry that says what must be so of a run.
    fn run_entry(&self) -> Option<&'t str> {
        self.entries.iter().map(|(key, _)| *key).find(|key| CaseHeader::OF_A_RUN.contains(key))
    }
}

/// A case, its header read.
#[derive(Clone, Debug, PartialEq)]
pub struct CaseFile {
    /// Its path under `cases/`, as a ledger row cites it.
    pub name: String,
    /// The file.
    pub path: PathBuf,
    /// The items its header names.
    pub items: Vec<String>,
    /// What must happen to it.
    pub expectation: CaseExpectation,
}

impl CaseFile {
    /// The directory of the cases of this crate.
    pub fn directory() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("cases")
    }

    /// The case at `name` under `cases/`; what is wrong with its header, or that it cannot be read, otherwise.
    pub fn read(name: &str) -> Result<CaseFile, String> {
        let path = CaseFile::directory().join(name);
        let text = std::fs::read_to_string(&path).map_err(|error| format!("{name}: {error}"))?;
        CaseFile::of_text(name, &text).map_err(|fault| format!("{name}: {fault}"))
    }

    /// The case named `name` with the text `text`.
    pub fn of_text(name: &str, text: &str) -> Result<CaseFile, String> {
        let header = CaseHeader::read(text)?;
        let items = header.listed("items");
        if items.is_empty() {
            return Err("the header names no item (`//! items: 8.2.3`)".to_string());
        }
        let expected = RunExpectation::parse(header.listed("checks"), &header.listed("std_checks"), &header.values("row"), &header.values("record"), &items)?;
        let expectation = CaseExpectation::parse(&header.values("expect"), header.run_entry(), expected)?;
        if let CaseExpectation::Run { expected, .. } = &expectation {
            expected.hold_items(&items, text)?;
        }
        Ok(CaseFile { name: name.to_string(), path: CaseFile::directory().join(name), items, expectation })
    }

    /// The cases of the folder `part`, in the order of their names, each read or the fault of its header.
    pub fn of_part(part: &str) -> Vec<Result<CaseFile, String>> {
        let directory = CaseFile::directory().join(part);
        let entries = std::fs::read_dir(&directory).unwrap_or_else(|error| panic!("{}: {error}", directory.display()));
        let mut names: Vec<String> = entries.map(|entry| entry.unwrap_or_else(|error| panic!("{}: {error}", directory.display())).file_name().to_string_lossy().into_owned()).filter(|name| name.ends_with(".msl")).collect();
        names.sort();
        names.iter().map(|name| CaseFile::read(&format!("{part}/{name}"))).collect()
    }

    /// Whether the case compiles a design.
    pub fn compiles(&self) -> bool {
        matches!(self.expectation, CaseExpectation::Run { .. } | CaseExpectation::Fail { .. })
    }

    /// What a ledger row that cites the case reads of it.
    pub fn cited(&self) -> CitedCase {
        let codes = match &self.expectation {
            CaseExpectation::Accept | CaseExpectation::Run { .. } => Vec::new(),
            CaseExpectation::Refuse(placed) | CaseExpectation::Warn(placed) => placed.iter().map(|placed| placed.code.clone()).collect(),
            CaseExpectation::Fail { code, .. } => vec![code.clone()],
        };
        CitedCase { items: self.items.clone(), codes }
    }

    /// Whether `text` is written as a code: a capital letter and four digits.
    fn is_code(text: &str) -> bool {
        crate::inventory::ItemId::new(text).is_code()
    }
}

impl CaseExpectation {
    /// The expectation the `entries` of `expect:` give. A case that is run expects `expected` of its run; `run_entry` is the first entry that says so, and
    /// a fault of any other case.
    fn parse(entries: &[&str], run_entry: Option<&str>, expected: RunExpectation) -> Result<CaseExpectation, String> {
        let runs = entries.iter().any(|entry| entry.starts_with("run "));
        if let Some(entry) = run_entry.filter(|_| !runs) {
            return Err(format!("`{entry}` belongs to a case that is run"));
        }
        match entries {
            [] => Err("the header says nothing of what must happen (`//! expect: accept`)".to_string()),
            ["accept"] => Ok(CaseExpectation::Accept),
            [entry] if runs => {
                let run = CaseRun::parse(&entry["run ".len()..])?;
                if expected.is_empty() {
                    return Err("a case that is run names its checks (`//! checks: 3.4.2`)".to_string());
                }
                Ok(CaseExpectation::Run { run, expected })
            }
            [entry] if entry.starts_with("fail ") => {
                let (run, code) = entry["fail ".len()..].rsplit_once(' ').filter(|(_, code)| CaseFile::is_code(code)).ok_or_else(|| format!("`{entry}` ends in no code"))?;
                Ok(CaseExpectation::Fail { run: CaseRun::parse(run)?, code: code.to_string() })
            }
            entries => CaseExpectation::placed(entries),
        }
    }

    /// The errors or the warnings of `entries`, all of one kind.
    fn placed(entries: &[&str]) -> Result<CaseExpectation, String> {
        let all = |form: &str| entries.iter().map(|entry| entry.strip_prefix(form)).collect::<Option<Vec<&str>>>();
        let read = |texts: Vec<&str>| {
            let mut placed = texts.into_iter().map(PlacedCode::parse).collect::<Result<Vec<_>, _>>()?;
            placed.sort();
            Ok::<_, String>(placed)
        };
        if let Some(refused) = all("refuse ") {
            return read(refused).map(CaseExpectation::Refuse);
        }
        match all("warn ") {
            Some(warned) => read(warned).map(CaseExpectation::Warn),
            None => Err(format!("`{}` is not one of `accept`, `refuse`, `warn`, `run` and `fail`", entries.join("`, `"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads the headers of the tests.
    struct Header;

    impl Header {
        /// The expectation of a file with this header.
        fn expectation(header: &str) -> CaseExpectation {
            CaseFile::of_text("s/x.msl", &format!("{header}\nmodule Top() {{}}\n")).unwrap_or_else(|fault| panic!("{header}: {fault}")).expectation
        }

        /// The fault of a file with this header.
        fn fault(header: &str) -> String {
            CaseFile::of_text("s/x.msl", header).expect_err("the header has a fault")
        }
    }

    #[test]
    fn every_form_of_header_is_read() {
        let placed = |code: &str, place: &str| PlacedCode { code: code.to_string(), place: DiagnosticPlace::Case(place.to_string()) };
        assert_eq!(Header::expectation("//! items: 8.2.3, 8.2.4\n//! expect: accept"), CaseExpectation::Accept);
        assert_eq!(Header::expectation("//! items: 8.2.3\n//! expect: refuse E0319 at 9:1\n//! expect: refuse E0318 at 7:21"), CaseExpectation::Refuse(vec![placed("E0318", "7:21"), placed("E0319", "9:1")]));
        assert_eq!(Header::expectation("//! items: W0101\n//! expect: warn W0101 at 5:25"), CaseExpectation::Warn(vec![placed("W0101", "5:25")]));
        let CaseExpectation::Run { run, expected } = Header::expectation("//! items: 3.4.2, note 3.4/1\n//! expect: run dc sweep=Top.x from=-1 to=1m step=0.5\n//! checks: 3.4.2 low, 3.4.2 high, note 3.4/1") else { panic!("a run") };
        assert_eq!(expected.checks, ["3.4.2 low", "3.4.2 high", "note 3.4/1"]);
        let request = run.overrides().expect("the request");
        assert_eq!((request.sweep.as_deref(), request.from, request.to, request.step), (Some("Top.x"), Some(-1.0), Some(1e-3), Some(0.5)));
        let CaseExpectation::Fail { run, code } = Header::expectation("//! items: 15/I3\n//! expect: fail transient stop=20n set:Top.n=0x10 E0501") else { panic!("a failure") };
        let request = run.overrides().expect("the request");
        assert_eq!((code.as_str(), request.stop, request.params), ("E0501", Some(20e-9), vec![("Top.n".to_string(), HostValue::Text("0x10".to_string()))]));
    }

    #[test]
    fn a_diagnostic_in_another_file_is_read_by_its_name() {
        let CaseExpectation::Refuse(placed) = Header::expectation("//! items: 11/3\n//! expect: refuse E0414 in analog.msl\n//! expect: refuse E0414 at 6:13") else { panic!("a refusal") };
        assert_eq!(placed.iter().map(PlacedCode::to_string).collect::<Vec<_>>(), ["E0414 at 6:13", "E0414 in analog.msl"]);
        let fault = |text: &str| assert_eq!(Header::fault(&format!("//! items: 11/3\n//! expect: refuse {text}\n")), format!("`{text}` is not `<code> at <line>:<column>` or `<code> in <file>`"));
        fault("E0414 in analog");
        fault("E04 in analog.msl");
        fault("E0414 in analog.msl at 6:13");
    }

    #[test]
    fn a_run_names_what_it_prints_measures_and_differentiates_by() {
        let CaseExpectation::Run { run, .. } = Header::expectation("//! items: 1.1\n//! expect: run sens print=Top.a print=Top.b output=Top.c wrt=Top.r wrt=Top.s\n//! checks: 1.1") else { panic!("a run") };
        let request = run.overrides().expect("the request");
        assert_eq!((request.print, request.output.as_deref(), request.with_respect_to), (vec!["Top.a".to_string(), "Top.b".to_string()], Some("Top.c"), vec!["Top.r".to_string(), "Top.s".to_string()]));
    }

    #[test]
    fn the_claims_and_the_checks_of_the_library_are_read() {
        let header = "//! items: 1.1, 1.2, 1.3\n//! expect: run op\n//! std_checks: hold, 1.1 setup\n//! row: 1.2: value at Top.a is 5\n//! record: 1.3: trace count 2";
        let CaseExpectation::Run { expected, .. } = Header::expectation(header) else { panic!("a run") };
        assert!(expected.checks.is_empty());
        assert_eq!(expected.library_checks.iter().map(|check| (check.item.as_deref(), check.name.as_str())).collect::<Vec<_>>(), [(None, "hold"), (Some("1.1"), "setup")]);
        assert_eq!(expected.claims.iter().map(|claim| claim.item.as_str()).collect::<Vec<_>>(), ["1.2", "1.3"]);
    }

    #[test]
    fn a_claim_or_a_check_of_the_library_with_a_fault_is_refused() {
        let fault = |entries: &str| Header::fault(&format!("//! items: 1.1\n//! expect: run op\n{entries}\nmodule Top() {{ require(\"own\", true); }}\n"));
        assert_eq!(fault("//! std_checks: hold"), "the item `1.1` has no check");
        assert_eq!(fault("//! checks: 1.1\n//! std_checks: own"), "the check `own` is written by the case and not by `std`: name it after an item");
        assert_eq!(fault("//! record: 1.2: trace count 2"), "the claim of `1.2` is of none of the items");
        assert_eq!(Header::fault("//! items: 1.1\n//! expect: accept\n//! row: 1.1: value at Top.a is 5\n"), "`row` belongs to a case that is run");
    }

    #[test]
    fn a_header_with_a_fault_is_refused() {
        assert_eq!(Header::fault("module Top() {}\n"), "the header names no item (`//! items: 8.2.3`)");
        assert_eq!(Header::fault("//! items: 1.1\n"), "the header says nothing of what must happen (`//! expect: accept`)");
        assert_eq!(Header::fault("//! items: 1.1\n//! expect: refuse E0318\n"), "`E0318` is not `<code> at <line>:<column>` or `<code> in <file>`");
        assert_eq!(Header::fault("//! items: 1.1\n//! expect: maybe\n"), "`maybe` is not one of `accept`, `refuse`, `warn`, `run` and `fail`");
        assert_eq!(Header::fault("//! items: 1.1\n//! expect: accept\n//! expect: refuse E0318 at 1:1\n"), "`accept`, `refuse E0318 at 1:1` is not one of `accept`, `refuse`, `warn`, `run` and `fail`");
        assert_eq!(Header::fault("//! items: 1.1\n//! expect: run op\n"), "a case that is run names its checks (`//! checks: 3.4.2`)");
        assert_eq!(Header::fault("//! items: 1.1\n//! expect: run op\n//! checks: 1.2\n"), "the check `1.2` is named after none of the items");
        assert_eq!(Header::fault("//! items: 1.1, 1.2\n//! expect: run op\n//! checks: 1.1\n"), "the item `1.2` has no check");
        assert_eq!(Header::fault("//! items: 1.1\n//! expect: accept\n//! checks: 1.1\n"), "`checks` belongs to a case that is run");
        assert_eq!(Header::fault("//! items: 1.1\n//! expect: fail op\n"), "`fail op` ends in no code");
        assert!(Header::fault("//! items: 1.1\n//! expect: run op stp=1\n//! checks: 1.1\n").starts_with("`stp` is no key of a run"));
        assert_eq!(Header::fault("//! items: 1.1\n//! expect: run op stop=soon\n//! checks: 1.1\n"), "`soon` is not a number");
        assert_eq!(Header::fault("//! A remark\n"), "the header line `A remark` is not `key: value`");
        assert_eq!(Header::fault("//! remark: a\n"), "`remark` is no entry of a header (`items`, `expect`, `checks`, `std_checks`, `row`, `record`)");
    }
}
