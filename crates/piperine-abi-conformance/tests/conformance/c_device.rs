//! The C device library, built with `cc` and opened as a file. `fixtures/device.c` is written from `docs/abi/` alone: built with no switch it conforms, and
//! each of its eighteen switches breaks one section, which the loader or one check reports and no other check does.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use piperine_abi_conformance::{CheckName, CheckOutcome, ConformanceLine, ConformanceSink, LibraryConformance};
use piperine_transpile::{Cache, ExternalLibrary};

/// The C device library built with one switch, or with none, in a directory of its own.
struct CDeviceLibrary {
    /// Holds the library and the loader's cache, removed when the test ends.
    directory: tempfile::TempDir,
}

impl CDeviceLibrary {
    /// The name every device type line of the library carries.
    const DEVICE_TYPE: &'static str = "comparing_resistor";

    /// The library that keeps the ABI.
    fn with_no_switch() -> CDeviceLibrary {
        CDeviceLibrary::compiled(&[])
    }

    /// The library that breaks what `switch` says (the head of `fixtures/device.c` lists them).
    fn broken_by(switch: &str) -> CDeviceLibrary {
        CDeviceLibrary::compiled(&[&format!("-D{switch}")])
    }

    /// `fixtures/device.c` built by `cc` with `defines`, no warning allowed.
    fn compiled(defines: &[&str]) -> CDeviceLibrary {
        let library = CDeviceLibrary { directory: tempfile::tempdir().expect("a directory for the library") };
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/device.c");
        let output = Command::new("cc")
            .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-shared", "-fPIC"])
            .args(defines)
            .arg(&source)
            .arg("-o")
            .arg(library.file())
            .output()
            .unwrap_or_else(|error| panic!("`cc` runs, as it does where `rustc` links: {error}"));
        assert!(output.status.success(), "{} builds with {defines:?}:\n{}", source.display(), String::from_utf8_lossy(&output.stderr));
        library
    }

    /// The file of the library.
    fn file(&self) -> PathBuf {
        self.directory.path().join(format!("{}device{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX))
    }

    /// The library as the loader of an external module opens it, or the cause of its refusal.
    fn open(&self) -> Result<ExternalLibrary, String> {
        let cache = Cache::at(&self.directory.path().join("cache")).unwrap_or_else(|error| panic!("{error}"));
        ExternalLibrary::at(&self.file(), &cache)
    }

    /// The lines of the kit's run over the library.
    fn checked(&self) -> CheckedLines {
        let library = self.open().unwrap_or_else(|cause| panic!("the library opens: {cause}"));
        let mut lines = CheckedLines::default();
        let kept = LibraryConformance::of(library.device_types()).run(&mut lines);
        assert_eq!(kept, lines.failures().is_empty(), "the verdict is that of the lines: {:#?}", lines.finished);
        assert_eq!(lines.running, None, "every check that started ended");
        lines
    }
}

/// The lines of a run, each held to the check that was announced before it.
#[derive(Default)]
struct CheckedLines {
    /// The check that started and did not end.
    running: Option<(&'static str, String, Option<String>)>,
    /// The checks that ended, in order.
    finished: Vec<ConformanceLine>,
}

impl ConformanceSink for CheckedLines {
    fn starting(&mut self, check: CheckName<'_>) {
        assert_eq!(self.running, None, "one check at a time");
        self.running = Some((check.section, check.device_type.to_string(), check.entry.map(str::to_string)));
    }

    fn finished(&mut self, line: &ConformanceLine) {
        let announced = self.running.take().expect("a check is announced before it runs");
        assert_eq!(announced, (line.section, line.device_type.clone(), line.entry.clone()), "the line is of the check announced");
        self.finished.push(line.clone());
    }
}

impl CheckedLines {
    /// The lines of the checks that failed.
    fn failures(&self) -> Vec<&ConformanceLine> {
        self.finished.iter().filter(|line| line.outcome.is_failure()).collect()
    }

    /// Whether some line of `section` says it was kept.
    fn passed(&self, section: &str) -> bool {
        self.finished.iter().any(|line| line.section == section && line.outcome == CheckOutcome::Passed)
    }
}

/// A switch the kit answers, and where.
struct BrokenSection {
    /// The switch of `fixtures/device.c`.
    switch: &'static str,
    /// The one section that fails.
    section: &'static str,
    /// The function or the reaction it fails for; `None` for the device type itself.
    entry: Option<&'static str>,
}

impl BrokenSection {
    /// The library built with the switch fails its section, for its entry, and no other.
    fn is_the_only_one_reported(&self) {
        let lines = CDeviceLibrary::broken_by(self.switch).checked();
        let failures = lines.failures();
        let sections: BTreeSet<&str> = failures.iter().map(|line| line.section).collect();
        assert_eq!(sections, BTreeSet::from([self.section]), "{} breaks {} and nothing else: {failures:#?}", self.switch, self.section);
        for line in failures {
            assert_eq!((line.device_type.as_str(), line.entry.as_deref()), (CDeviceLibrary::DEVICE_TYPE, self.entry), "{}: {line:?}", self.switch);
        }
    }
}

#[test]
fn a_device_in_c_keeps_the_abi() {
    // CONF-17 AC 7: a device type written in C keeps every section; the ones the switches break are seen to pass, so a switch's failure is the switch's
    let lines = CDeviceLibrary::with_no_switch().checked();
    assert!(lines.failures().is_empty(), "{:#?}", lines.failures());
    for section in ["2.2", "2.3", "3.2", "3.3", "8.1.3", "8.1.4", "8.2", "8.4", "8.5"] {
        assert!(lines.passed(section), "§{section} is seen to pass: {:#?}", lines.finished);
    }
}

#[test]
fn another_symbol_is_refused_at_open() {
    // ABI §2.1
    let cause = CDeviceLibrary::broken_by("BREAK_SYMBOL").open().expect_err("no entry");
    assert_eq!(cause, "has no symbol `piperine_abi_1`");
}

#[test]
fn a_small_size_is_refused_at_open() {
    // ABI §11.3: the size stops at the device types, 40 of the 64 bytes
    let cause = CDeviceLibrary::broken_by("BREAK_SIZE").open().expect_err("a small library");
    assert_eq!(cause, "Library.size 40 is smaller than the 64 this host reads");
}

#[test]
fn a_newer_minor_is_refused_at_open() {
    // ABI §11.3
    let cause = CDeviceLibrary::broken_by("BREAK_MINOR").open().expect_err("a newer library");
    assert_eq!(cause, format!("Library.minor {} is newer than the host's {}", u32::MAX, piperine_abi::raw::MINOR));
}

#[test]
fn a_library_built_against_an_older_commit_site_is_refused_by_its_revision() {
    // ABI §11.5: its list of commit sites has a stride V1 accepts, and the word the least delay is read from would name pin 0
    let cause = CDeviceLibrary::broken_by("BREAK_REVISION").open().expect_err("a library of an older header");
    assert_eq!(cause, format!("its build string `a C compiler` names no revision of piperine-abi, and this host reads piperine-abi r{}", piperine_abi::raw::REVISION));
}

#[test]
fn a_constant_left_at_zero_fails_the_default_shape() {
    // ABI §2.2, by rule V2 of §10
    BrokenSection { switch: "BREAK_CONSTANT", section: "2.2", entry: None }.is_the_only_one_reported();
}

#[test]
fn a_null_entry_fails() {
    // ABI §2.3
    BrokenSection { switch: "BREAK_ENTRY", section: "2.3", entry: None }.is_the_only_one_reported();
}

#[test]
fn a_shape_broken_while_an_instance_uses_it_fails() {
    // ABI §3.2
    BrokenSection { switch: "BREAK_SHAPE", section: "3.2", entry: None }.is_the_only_one_reported();
}

#[test]
fn a_null_instance_answered_with_ok_fails() {
    // ABI §8.2
    BrokenSection { switch: "BREAK_CREATE", section: "8.2", entry: None }.is_the_only_one_reported();
}

#[test]
fn a_pointer_kept_into_the_values_of_create_fails() {
    // ABI §8.2, preconditions: the values live for the call
    BrokenSection { switch: "BREAK_VALUES", section: "8.2", entry: None }.is_the_only_one_reported();
}

#[test]
fn a_message_that_is_no_text_fails() {
    // ABI §8.1.4
    BrokenSection { switch: "BREAK_MESSAGE", section: "8.1.4", entry: Some("current") }.is_the_only_one_reported();
}

#[test]
fn a_length_past_the_text_fails() {
    // ABI §8.1.4
    BrokenSection { switch: "BREAK_LENGTH", section: "8.1.4", entry: Some("current") }.is_the_only_one_reported();
}

#[test]
fn a_message_left_with_ok_fails() {
    // ABI §8.1.4
    BrokenSection { switch: "BREAK_SUCCESS", section: "8.1.4", entry: Some("current") }.is_the_only_one_reported();
}

#[test]
fn a_message_create_leaves_with_ok_fails() {
    // ABI §8.1.4
    BrokenSection { switch: "BREAK_CREATED", section: "8.1.4", entry: None }.is_the_only_one_reported();
}

#[test]
fn a_parameter_lost_by_create_fails() {
    // ABI §3.3
    BrokenSection { switch: "BREAK_PARAMETER", section: "3.3", entry: None }.is_the_only_one_reported();
}

#[test]
fn a_function_that_keeps_another_call_fails() {
    // ABI §8.4, purity: only a call of `margins` at another point, between two of `current`, shows it
    BrokenSection { switch: "BREAK_PURITY", section: "8.4", entry: Some("current") }.is_the_only_one_reported();
}

#[test]
fn a_wrong_partial_fails() {
    // ABI §8.4, postconditions
    BrokenSection { switch: "BREAK_PARTIAL", section: "8.4", entry: Some("current") }.is_the_only_one_reported();
}

#[test]
fn a_byte_changed_past_a_write_buffer_fails() {
    // ABI §8.1.3
    BrokenSection { switch: "BREAK_BUFFER", section: "8.1.3", entry: Some("current") }.is_the_only_one_reported();
}

#[test]
fn a_commit_outside_its_site_fails() {
    // ABI §8.5: the only effect of a reaction is the commits its sites declare
    BrokenSection { switch: "BREAK_COMMIT", section: "8.5", entry: Some("compare") }.is_the_only_one_reported();
}
