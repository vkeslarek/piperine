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
//! | `warn W0101 at 5:25` | the program is accepted with exactly this warning; one line per warning |
//! | `run <analysis> [key=value …]` | the run ends, and the `require` of each name in `checks:` ran and passed |
//! | `fail <analysis> [key=value …] E0501` | the program is accepted and its run fails with this code |
//!
//! The keys are those of a run request (`CaseRun::KEYS`), a value takes the suffixes of a literal, and `set:<path>=<value>` gives a param its value. A
//! check is named after its item, with more words after a space when an item needs several. Any other remark goes in a `//` comment.

use std::path::{Path, PathBuf};

use piperine_api::RequestOverrides;
use piperine_language::msl::lexer::NumberLiteral;

use crate::ledger::CitedCase;

/// A diagnostic at a place of the case, both counted from 1.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlacedCode {
    /// The diagnostic's code.
    pub code: String,
    /// The line and the column of its primary label; `file:line:column` when the label is in another file than the case.
    pub place: String,
}

impl PlacedCode {
    /// The diagnostic written `E0318 at 7:21`.
    fn parse(text: &str) -> Result<PlacedCode, String> {
        let fault = || format!("`{text}` is not `<code> at <line>:<column>`");
        let (code, place) = text.split_once(" at ").ok_or_else(fault)?;
        let (line, column) = place.split_once(':').ok_or_else(fault)?;
        if !CaseFile::is_code(code) || line.parse::<usize>().is_err() || column.parse::<usize>().is_err() {
            return Err(fault());
        }
        Ok(PlacedCode { code: code.to_string(), place: place.to_string() })
    }
}

impl std::fmt::Display for PlacedCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} at {}", self.code, self.place)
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
    pub const KEYS: [&str; 14] = ["top", "stop", "max_step", "print_step", "sweep", "from", "to", "step", "per_decade", "points", "temp", "resolution", "maxmicro", "maxrounds"];

    /// The run written `transient stop=20n max_step=1n`.
    fn parse(text: &str) -> Result<CaseRun, String> {
        let mut words = text.split_whitespace();
        let analysis = words.next().ok_or("no analysis is named")?.to_string();
        let keys = words.map(|word| word.split_once('=').map(|(key, value)| (key.to_string(), value.to_string())).ok_or_else(|| format!("`{word}` is not `key=value`"))).collect::<Result<_, _>>()?;
        let run = CaseRun { keys, analysis };
        run.overrides()?;
        Ok(run)
    }

    /// The request this run is.
    pub fn overrides(&self) -> Result<RequestOverrides, String> {
        let mut request = RequestOverrides { analysis: Some(self.analysis.clone()), ..RequestOverrides::default() };
        for (key, value) in &self.keys {
            if let Some(path) = key.strip_prefix("set:") {
                request.param_texts.push((path.to_string(), value.clone()));
                continue;
            }
            match key.as_str() {
                "top" => request.top = Some(value.clone()),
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
    fn real(text: &str) -> Result<f64, String> {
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
    /// The run ends, and each named check ran and passed.
    Run {
        /// The run.
        run: CaseRun,
        /// The names of the `require` checks.
        checks: Vec<String>,
    },
    /// The run fails.
    Fail {
        /// The run.
        run: CaseRun,
        /// The code it fails with.
        code: String,
    },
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
        let entries = text.lines().map_while(|line| line.strip_prefix("//!")).map(|line| line.split_once(':').map(|(key, value)| (key.trim(), value.trim())).ok_or_else(|| format!("the header line `{}` is not `key: value`", line.trim())));
        let entries = entries.collect::<Result<Vec<(&str, &str)>, String>>()?;
        if let Some((key, _)) = entries.iter().find(|(key, _)| !["items", "expect", "checks"].contains(key)) {
            return Err(format!("`{key}` is no entry of a header (`items`, `expect`, `checks`)"));
        }
        let listed = |wanted: &str| -> Vec<String> { entries.iter().filter(|(key, _)| *key == wanted).flat_map(|(_, value)| value.split(',')).map(|part| part.trim().to_string()).filter(|part| !part.is_empty()).collect() };
        let items = listed("items");
        if items.is_empty() {
            return Err("the header names no item (`//! items: 8.2.3`)".to_string());
        }
        let expected: Vec<&str> = entries.iter().filter(|(key, _)| *key == "expect").map(|(_, value)| *value).collect();
        let expectation = CaseExpectation::parse(&expected, listed("checks"))?;
        expectation.hold_items(&items)?;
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
    /// The expectation the `expect:` entries give, with the names of `checks:`.
    fn parse(expected: &[&str], checks: Vec<String>) -> Result<CaseExpectation, String> {
        let runs = expected.iter().any(|entry| entry.starts_with("run "));
        if !runs && !checks.is_empty() {
            return Err("`checks` belongs to a case that is run".to_string());
        }
        match expected {
            [] => Err("the header says nothing of what must happen (`//! expect: accept`)".to_string()),
            ["accept"] => Ok(CaseExpectation::Accept),
            [entry] if runs => {
                let run = CaseRun::parse(&entry["run ".len()..])?;
                if checks.is_empty() {
                    return Err("a case that is run names its checks (`//! checks: 3.4.2`)".to_string());
                }
                Ok(CaseExpectation::Run { run, checks })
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

    /// Whether each check is named after one of `items`, and each item has a check; the fault otherwise.
    fn hold_items(&self, items: &[String]) -> Result<(), String> {
        let CaseExpectation::Run { checks, .. } = self else { return Ok(()) };
        let names = |check: &str, item: &str| check.strip_prefix(item).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '));
        if let Some(check) = checks.iter().find(|check| !items.iter().any(|item| names(check, item))) {
            return Err(format!("the check `{check}` is named after none of the items"));
        }
        match items.iter().find(|item| !checks.iter().any(|check| names(check, item))) {
            Some(item) => Err(format!("the item `{item}` has no check")),
            None => Ok(()),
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
        let placed = |code: &str, place: &str| PlacedCode { code: code.to_string(), place: place.to_string() };
        assert_eq!(Header::expectation("//! items: 8.2.3, 8.2.4\n//! expect: accept"), CaseExpectation::Accept);
        assert_eq!(Header::expectation("//! items: 8.2.3\n//! expect: refuse E0319 at 9:1\n//! expect: refuse E0318 at 7:21"), CaseExpectation::Refuse(vec![placed("E0318", "7:21"), placed("E0319", "9:1")]));
        assert_eq!(Header::expectation("//! items: W0101\n//! expect: warn W0101 at 5:25"), CaseExpectation::Warn(vec![placed("W0101", "5:25")]));
        let CaseExpectation::Run { run, checks } = Header::expectation("//! items: 3.4.2, note 3.4/1\n//! expect: run dc sweep=Top.x from=-1 to=1m step=0.5\n//! checks: 3.4.2 low, 3.4.2 high, note 3.4/1") else { panic!("a run") };
        assert_eq!(checks, ["3.4.2 low", "3.4.2 high", "note 3.4/1"]);
        let request = run.overrides().expect("the request");
        assert_eq!((request.sweep.as_deref(), request.from, request.to, request.step), (Some("Top.x"), Some(-1.0), Some(1e-3), Some(0.5)));
        let CaseExpectation::Fail { run, code } = Header::expectation("//! items: 15/I3\n//! expect: fail transient stop=20n set:Top.n=0x10 E0501") else { panic!("a failure") };
        let request = run.overrides().expect("the request");
        assert_eq!((code.as_str(), request.stop, request.param_texts), ("E0501", Some(20e-9), vec![("Top.n".to_string(), "0x10".to_string())]));
    }

    #[test]
    fn a_header_with_a_fault_is_refused() {
        assert_eq!(Header::fault("module Top() {}\n"), "the header names no item (`//! items: 8.2.3`)");
        assert_eq!(Header::fault("//! items: 1.1\n"), "the header says nothing of what must happen (`//! expect: accept`)");
        assert_eq!(Header::fault("//! items: 1.1\n//! expect: refuse E0318\n"), "`E0318` is not `<code> at <line>:<column>`");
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
        assert_eq!(Header::fault("//! remark: a\n"), "`remark` is no entry of a header (`items`, `expect`, `checks`)");
    }
}
