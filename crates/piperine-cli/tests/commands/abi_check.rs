//! `piperine abi-check` run as a child process: its lines, their order and its exit codes.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_transpile::CacheEntry;

use super::process::PiperineProcess;
use super::project_directories::ProjectDirectory;

/// A library to check, in a directory of its own.
struct CheckedLibrary {
    /// The directory the command runs in, removed when the test ends.
    directory: tempfile::TempDir,
    /// The file of the library.
    file: PathBuf,
}

impl CheckedLibrary {
    /// The device in C of `piperine-abi-conformance`, built with `defines` (the head of its source lists the switches).
    fn in_c(defines: &[&str]) -> CheckedLibrary {
        let directory = tempfile::tempdir().expect("a directory for the library");
        let file = directory.path().join("libdevice.so");
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../piperine-abi-conformance/fixtures/device.c");
        let output = Command::new("cc").args(["-std=c11", "-shared", "-fPIC"]).args(defines).arg(&source).arg("-o").arg(&file).output();
        let output = output.unwrap_or_else(|error| panic!("`cc` runs, as it does where `rustc` links: {error}"));
        assert!(output.status.success(), "{} builds with {defines:?}:\n{}", source.display(), PiperineProcess::text(&output.stderr));
        CheckedLibrary { directory, file }
    }

    /// The library the transpiler builds of a design whose every device is of `std::spice`.
    fn of_the_standard_library() -> CheckedLibrary {
        let manifest = "[package]\nname = \"rectifier\"\nversion = \"0.1.0\"\n\n[run.op]\nbench = \"benches/rectifier.msl\"\nanalysis = \"op\"\n";
        let bench = "use std::spice::diode::Diode;\nuse std::spice::passive::Resistor;\nuse std::spice::source::VoltageSource;\n\n\
                     module Rectifier() {\n    signal input: Electrical;\n    signal load: Electrical;\n    let supply = VoltageSource(input, gnd) { dc: Some(0.7) };\n    \
                     let diode = Diode(input, load);\n    let resistor = Resistor(load, gnd) { r: 1000.0 };\n}\n";
        let directory = ProjectDirectory::written(&[("Piperine.toml", manifest), ("benches/rectifier.msl", bench), ("src/lib.msl", "")]);
        let built = PiperineProcess::stdout_of(&PiperineProcess::piperine_shared(directory.path(), &["build", "--verbose"]));
        let source = built.lines().nth(1).unwrap_or_else(|| panic!("the path of the generated source in\n{built}"));
        let entry = Path::new(source).parent().expect("the source is in its cache entry");
        let file = CacheEntry::at(entry).library();
        CheckedLibrary { directory, file }
    }

    /// `piperine abi-check` of the library.
    fn check(&self) -> Output {
        PiperineProcess::piperine_shared(self.directory.path(), &["abi-check", &self.file.to_string_lossy()])
    }

    /// The lines of a check that must have found the library conforming.
    fn lines_of_kept_sections(&self) -> Vec<String> {
        let out = self.check();
        assert_eq!(out.status.code(), Some(0), "stdout:\n{}\nstderr:\n{}", PiperineProcess::text(&out.stdout), PiperineProcess::text(&out.stderr));
        let lines = PiperineProcess::lines_of(&out);
        assert_eq!(lines[0], format!("checking {}", self.file.display()));
        assert!(lines.iter().any(|line| line.starts_with('§') && line.ends_with(": passed")), "some section is seen to pass: {lines:#?}");
        assert!(lines.iter().all(|line| !line.contains(": failed: ")), "{lines:#?}");
        assert!(lines[lines.len() - 1].contains(" passed, 0 failed, "), "the summary comes last: {lines:#?}");
        lines
    }

    /// The message of a check of the file `path`, which the loader must refuse: exit 1, and no section reported.
    fn refused(path: &Path) -> String {
        let directory = tempfile::tempdir().expect("a directory to run in");
        let out = PiperineProcess::piperine_shared(directory.path(), &["abi-check", &path.to_string_lossy()]);
        let message = PiperineProcess::failed(&out, 1);
        assert_eq!(PiperineProcess::lines_of(&out), [format!("checking {}", path.display())], "no section is reported of a file that is no library");
        message
    }
}

#[test]
fn a_library_in_c_that_keeps_the_abi_exits_0() {
    // CONF-17 AC 1 and 7
    let lines = CheckedLibrary::in_c(&[]).lines_of_kept_sections();
    assert!(lines.iter().any(|line| line.starts_with("§8.4 comparing_resistor `current`: ")), "a line for each function: {lines:#?}");
}

#[test]
fn a_library_built_from_the_standard_library_keeps_the_abi() {
    // CONF-17 AC 1 and 7
    CheckedLibrary::of_the_standard_library().lines_of_kept_sections();
}

#[test]
fn a_broken_section_is_named_with_its_cause() {
    // CONF-17 AC 2: the section, the device type, the entry and the cause, and exit 1
    let out = CheckedLibrary::in_c(&["-DBREAK_PARTIAL"]).check();
    let stdout = PiperineProcess::text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}{}", PiperineProcess::text(&out.stderr));
    let failed: Vec<&str> = stdout.lines().filter(|line| line.contains(": failed: ")).collect();
    assert!(!failed.is_empty() && failed.iter().all(|line| line.starts_with("§8.4 comparing_resistor `current`: failed: ")), "{stdout}");
    let summary = stdout.lines().last().expect("a summary");
    assert!(summary.contains(&format!(" passed, {} failed, ", failed.len())), "the summary counts the failures: {stdout}");
}

#[test]
fn a_library_that_ends_the_process_is_named_by_the_last_line() {
    // CONF-17 AC 3: `current` aborts, so nothing after the call is printed; what was printed before it names the section, the device type and the function
    let out = CheckedLibrary::in_c(&["-DBREAK_PROCESS"]).check();
    let stdout = PiperineProcess::text(&out.stdout);
    assert!(!out.status.success(), "the process ended inside the library:\n{stdout}");
    let last = stdout.lines().last().expect("a line before the call");
    assert!(last.starts_with("§8.") && last.ends_with(" comparing_resistor `current`: "), "the check that was running:\n{stdout}");
}

#[test]
fn a_library_with_no_device_type_is_no_pass() {
    // CONF-17 AC 6: nothing was checked, so the exit is 1 and no summary says 0 failed
    let library = CheckedLibrary::in_c(&["-DNO_DEVICE_TYPE"]);
    let message = CheckedLibrary::refused(&library.file);
    assert_eq!(message.trim_end(), format!("error: {}: the library has no device type, so there is nothing to check", library.file.display()));
}

#[test]
fn a_file_that_is_no_device_library_is_refused_with_its_cause() {
    // CONF-17 AC 4: an absent file, a text file and a library with no entry
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let (missing, text) = (scratch.path().join("libmissing.so"), scratch.path().join("libtext.so"));
    std::fs::write(&text, "not a library").expect("the scratch file writes");
    let refused = [(missing, "the file cannot be read: "), (text, "cannot be opened: "), (McuFixtureLibrary::path(McuFixtureLibrary::NO_ENTRY), "has no symbol `piperine_abi_1`")];
    for (path, cause) in refused {
        let message = CheckedLibrary::refused(&path);
        assert!(message.starts_with(&format!("error: {}: {cause}", path.display())), "{message}");
    }
}

#[test]
fn a_library_of_another_version_is_refused_with_its_cause() {
    // CONF-17 AC 4 by ABI §11.3 and §11.5, as the loader of an external module words it
    let refused = [
        (McuFixtureLibrary::SMALL_SIZE, "Library.size 8 is smaller than the "),
        (McuFixtureLibrary::NEWER_MINOR, "Library.minor "),
        (McuFixtureLibrary::STALE_REVISION, "it was built against piperine-abi r"),
    ];
    for (name, cause) in refused {
        let path = McuFixtureLibrary::path(name);
        let message = CheckedLibrary::refused(&path);
        assert!(message.starts_with(&format!("error: {}: {cause}", path.display())), "{message}");
    }
}

#[test]
fn the_help_names_the_exit_codes() {
    let stdout = PiperineProcess::stdout_of(&PiperineProcess::piperine(&["abi-check", "--help"]));
    for line in ["  0  every check that ran passed", "  1  a check failed, nothing could be checked, or the file is no device library", "  2  the command line is wrong"] {
        assert!(stdout.lines().any(|printed| printed == line), "`{line}` in\n{stdout}");
    }
}

#[test]
fn a_missing_library_argument_is_a_usage_error() {
    let out = PiperineProcess::piperine(&["abi-check"]);
    let message = PiperineProcess::failed(&out, 2);
    assert!(message.starts_with("error:") && message.contains("<LIBRARY>"), "{message}");
}
