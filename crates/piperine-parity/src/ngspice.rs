//! Locating and running ngspice. The golden side of a parity test is ngspice run at test time;
//! its absence fails loud unless `PIPERINE_NGSPICE=skip` says the comparison is off.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::corpus::Corpus;
use crate::golden::{Complex, Golden};
use crate::scratch::ScratchDirectory;

/// The name of the environment variable that picks the binary or turns the comparison off.
const VARIABLE: &str = "PIPERINE_NGSPICE";

/// What the lookup decided.
#[derive(Clone, Debug, PartialEq)]
pub enum NgspiceLookup {
    /// A binary selected for reference runs.
    Binary(PathBuf),
    /// Reference comparisons are disabled.
    Skip,
}

/// What a run gave: ngspice's output, or nothing because the comparison is disabled.
#[derive(Debug)]
pub enum NgspiceReference {
    /// The captured result of a reference run.
    Golden(Golden),
    /// No reference run was made because comparisons are disabled.
    Skipped,
}

/// The value of one `name = value` line of ngspice's `print`: a real (`v1#input_impedance =
/// 4.000000e+03`) or a complex number, `re,im` (`pole(1) = -1.33333e+03,0.000000e+00`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Printed {
    /// A real-valued result.
    Real(f64),
    /// A complex-valued result.
    Complex(Complex),
}

/// A located ngspice (or the decision to skip it).
#[derive(Clone, Debug)]
pub struct Ngspice {
    lookup: NgspiceLookup,
}

impl Ngspice {
    /// Uses a previously resolved binary or skip decision for reference runs.
    pub fn new(lookup: NgspiceLookup) -> Self {
        Ngspice { lookup }
    }

    /// The decision from the variable's value and the `PATH` value, both given: a path in the
    /// variable wins, the literal `skip` disables the comparison, otherwise `ngspice` is searched
    /// on the `PATH`. An error names what was looked for and the opt-out.
    pub fn locate(variable: Option<&str>, path: Option<&OsStr>) -> Result<NgspiceLookup, String> {
        match variable.filter(|value| !value.is_empty()) {
            Some("skip") => return Ok(NgspiceLookup::Skip),
            Some(given) => {
                return if Path::new(given).is_file() {
                    Ok(NgspiceLookup::Binary(PathBuf::from(given)))
                } else {
                    Err(format!("{VARIABLE}={given} names no file; set it to an ngspice binary, unset it, or set {VARIABLE}=skip to disable the comparison"))
                };
            }
            None => {}
        }
        let searched = path.map(OsString::from).unwrap_or_default();
        for directory in std::env::split_paths(&searched) {
            let candidate = directory.join("ngspice");
            if candidate.is_file() {
                return Ok(NgspiceLookup::Binary(candidate));
            }
        }
        Err(format!(
            "ngspice not found: looked at {VARIABLE} (unset) and for `ngspice` on PATH ({}); install ngspice or set {VARIABLE}=skip to disable the comparison",
            searched.to_string_lossy()
        ))
    }

    /// The lookup from the process environment. Panics with the lookup's message: it serves tests only.
    pub fn from_environment() -> Self {
        let variable = std::env::var(VARIABLE).ok();
        let path = std::env::var_os("PATH");
        match Self::locate(variable.as_deref(), path.as_deref()) {
            Ok(lookup) => Ngspice { lookup },
            Err(message) => panic!("{message}"),
        }
    }

    /// Every `name = value` line of `stdout` whose value is a number or a `re,im` pair, in order;
    /// a line of any other shape (a banner, `Note: ...`, an expression) is not one.
    pub fn print_lines(stdout: &str) -> Vec<(String, Printed)> {
        let number = |text: &str| text.trim().parse::<f64>().ok();
        stdout
            .lines()
            .filter_map(|line| {
                let (name, value) = line.split_once('=')?;
                let value = match value.split_once(',') {
                    Some((re, im)) => Printed::Complex(Complex { real: number(re)?, imaginary: number(im)? }),
                    None => Printed::Real(number(value)?),
                };
                Some((name.trim().to_string(), value))
            })
            .collect()
    }

    /// The line a skipped fixture prints.
    pub fn skip_line(fixture: &str) -> String {
        format!("SKIP {fixture}: ngspice comparison disabled by {VARIABLE}=skip")
    }

    /// The `.cir` of a fixture, as an absolute path.
    pub fn fixture_path(fixture: &str) -> PathBuf {
        Corpus::of_repository().netlist(fixture)
    }

    /// Runs `ngspice -b <fixture>.cir` in a new scratch directory. Panics, naming the fixture and
    /// ngspice's captured output, when ngspice cannot start or exits non-zero.
    pub fn run(&self, fixture: &str) -> NgspiceReference {
        self.run_file(fixture, &Self::fixture_path(fixture))
    }

    /// Runs `ngspice -b <netlist>` in a new scratch directory, the run reported under the name `fixture`: the
    /// netlist is any file, where [`run`](Self::run) takes one of the corpus. The failures are `run`'s.
    pub fn run_file(&self, fixture: &str, netlist: &Path) -> NgspiceReference {
        let binary = match &self.lookup {
            NgspiceLookup::Skip => {
                println!("{}", Self::skip_line(fixture));
                return NgspiceReference::Skipped;
            }
            NgspiceLookup::Binary(binary) => binary,
        };
        let scratch = ScratchDirectory::create(fixture);
        let output = Command::new(binary)
            .arg("-b")
            .arg(netlist)
            .current_dir(scratch.path())
            .output()
            .unwrap_or_else(|error| panic!("{fixture}: cannot run {}: {error}", binary.display()));
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        if !output.status.success() {
            panic!("{fixture}: ngspice exited with {}\n--- ngspice stdout ---\n{stdout}\n--- ngspice stderr ---\n{stderr}", output.status);
        }
        NgspiceReference::Golden(Golden::new(fixture, stdout, stderr, Self::version(binary), scratch))
    }

    /// The version line the located binary prints for `--version`; none when the comparison is disabled.
    pub fn reported_version(&self) -> Option<String> {
        match &self.lookup {
            NgspiceLookup::Skip => None,
            NgspiceLookup::Binary(binary) => Some(Self::version(binary)),
        }
    }

    /// Reads the ngspice version line, or a placeholder when none is printed.
    fn version(binary: &Path) -> String {
        let output = Command::new(binary)
            .arg("--version")
            .output()
            .unwrap_or_else(|error| panic!("cannot run {} --version: {error}", binary.display()));
        String::from_utf8_lossy(&output.stdout).lines().map(str::trim).find(|line| line.contains("ngspice")).unwrap_or("ngspice (version line not found)").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory holding an empty file named `ngspice`, standing in for the binary.
    struct EmptyBinaryDirectory;

    impl EmptyBinaryDirectory {
        fn directory_with_ngspice() -> tempfile::TempDir {
            let directory = tempfile::tempdir().expect("temp dir");
            std::fs::write(directory.path().join("ngspice"), "").expect("write a stand-in binary");
            directory
        }
    }

    #[test]
    fn print_lines_parse_to_named_values() {
        // the lines ngspice 47 prints for `.tf`, `.pz` (`vol pz`) and `.sens`, between banners
        let stdout = "Circuit: * tf\nNo. of Data Rows : 1\ntransfer_function = 7.500000e-01\noutput_impedance_at_v(out) = 7.500000e+02\n\
                      v1#input_impedance = 4.000000e+03\npole(1) = -1.33333e+03,0.000000e+00\nzero(1) = -1.00000e+06,-2.5e+00\n\
                      r1 = -1.87500e-03\nNote: Simulation executed from .control section \nbad = oops\nalso = 1.0,x\n";
        let lines = Ngspice::print_lines(stdout);
        let names: Vec<&str> = lines.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["transfer_function", "output_impedance_at_v(out)", "v1#input_impedance", "pole(1)", "zero(1)", "r1"]);
        assert_eq!(lines[0].1, Printed::Real(0.75));
        assert_eq!(lines[1].1, Printed::Real(750.0));
        assert_eq!(lines[2].1, Printed::Real(4000.0));
        assert_eq!(lines[3].1, Printed::Complex(Complex { real: -1333.33, imaginary: 0.0 }));
        assert_eq!(lines[4].1, Printed::Complex(Complex { real: -1e6, imaginary: -2.5 }));
        assert_eq!(lines[5].1, Printed::Real(-1.875e-3));
    }

    #[test]
    fn the_binary_comes_from_the_variable_or_the_path() {
        let on_path = EmptyBinaryDirectory::directory_with_ngspice();
        let elsewhere = EmptyBinaryDirectory::directory_with_ngspice();
        let named = elsewhere.path().join("ngspice");
        let path = std::env::join_paths([on_path.path()]).expect("join paths");

        let from_variable = Ngspice::locate(named.to_str(), Some(&path));
        assert_eq!(from_variable, Ok(NgspiceLookup::Binary(named.clone())), "a path in the variable wins over PATH");
        let from_path = Ngspice::locate(None, Some(&path));
        assert_eq!(from_path, Ok(NgspiceLookup::Binary(on_path.path().join("ngspice"))));
        let from_empty = Ngspice::locate(Some(""), Some(&path));
        assert_eq!(from_empty, from_path, "an empty variable is unset");
        let missing = on_path.path().join("absent");
        assert!(Ngspice::locate(missing.to_str(), Some(&path)).is_err(), "a variable naming no file fails loud");
    }

    #[test]
    fn a_missing_binary_fails_naming_the_exclusion() {
        let empty = tempfile::tempdir().expect("temp dir");
        let path = std::env::join_paths([empty.path()]).expect("join paths");
        let message = Ngspice::locate(None, Some(&path)).expect_err("no binary on PATH");
        assert!(message.contains("PIPERINE_NGSPICE"), "{message}");
        assert!(message.contains("PIPERINE_NGSPICE=skip"), "{message}");
        assert!(message.contains("ngspice"), "{message}");
        assert!(message.contains(&*path.to_string_lossy()), "names what it searched: {message}");
        assert!(Ngspice::locate(None, None).is_err(), "no PATH at all is a miss too");
    }

    #[test]
    fn skip_passes_and_prints_one_line() {
        assert_eq!(Ngspice::locate(Some("skip"), None), Ok(NgspiceLookup::Skip), "skip wins even with no PATH");
        let line = Ngspice::skip_line("divider");
        assert_eq!(line, "SKIP divider: ngspice comparison disabled by PIPERINE_NGSPICE=skip");
        assert_eq!(line.lines().count(), 1);
        assert!(matches!(Ngspice::new(NgspiceLookup::Skip).run("divider"), NgspiceReference::Skipped));
    }
}
