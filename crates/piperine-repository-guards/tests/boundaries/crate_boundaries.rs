//! Structural guards for the three-crate solver split:
//! `piperine-solver` owns the events and the public face; `piperine-analog-solver`
//! and `piperine-digital-solver` depend on nothing in the tree but the device ABI
//! crate `piperine-abi` (MD-61), which is a leaf; they name nothing of each
//! other's domain and hold the modules the design assigns them.

use piperine_repository_guards::SourceTree;

/// Reads the crates the solver split names and judges their sources and manifests.
struct SolverCrates;

impl SolverCrates {
    /// `file: name` for every `names` entry found in a `.rs` under `crate_name`.
    fn names_in_crate(crate_name: &str, names: &[&str]) -> Vec<String> {
        let mut found = Vec::new();
        for file in SourceTree::rust_files_under(&SourceTree::crate_directory(crate_name)) {
            let text = std::fs::read_to_string(&file).expect("read source");
            for n in names.iter().filter(|n| text.contains(**n)) {
                found.push(format!("{}: {n}", file.display()));
            }
        }
        found
    }

    /// The lines of `text` that test whether a write is a pin's (`write.aspect()` against `DiscretePinValue` or
    /// `EventPinFired`) or that negate a comparison of a write (`write.aspect() !=`, the shape of the trace test of
    /// `is_called_for_itself`): the kind of a function, and what it is called for, are decided in the ABI crate alone.
    fn pin_write_tests(text: &str) -> Vec<String> {
        text.lines()
            .map(str::trim)
            .filter(|line| !line.starts_with("//") && line.contains("write.aspect()") && (line.contains("DiscretePinValue") || line.contains("EventPinFired") || line.contains("write.aspect() !=")))
            .map(str::to_string)
            .collect()
    }

    /// `file: line` for every test of a pin write in the sources of `crate_name`.
    fn pin_write_tests_in_crate(crate_name: &str) -> Vec<String> {
        let mut found = Vec::new();
        for file in SourceTree::rust_files_under(&SourceTree::crate_directory(crate_name).join("src")) {
            let text = std::fs::read_to_string(&file).expect("read source");
            found.extend(Self::pin_write_tests(&text).into_iter().map(|line| format!("{}: {line}", file.display())));
        }
        found
    }

    /// The `piperine-*` dependency keys of a manifest, in any table: a key line
    /// (`piperine-x = ...`) and a table header (`[dependencies.piperine-x]`,
    /// `[dev-dependencies.piperine-x]`, `[build-dependencies.piperine-x]`).
    fn workspace_dependencies(text: &str) -> Vec<String> {
        let mut out = Vec::new();
        for line in text.lines().map(str::trim).filter(|line| !line.contains(FIXTURES)) {
            if line.starts_with("piperine-") {
                out.push(line.split(['=', ' ', '.']).next().unwrap_or("").to_string());
            } else if let Some(header) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                let table_key = ["dependencies.", "dev-dependencies.", "build-dependencies."]
                    .iter()
                    .find_map(|t| header.rsplit_once(t).filter(|(_, k)| k.starts_with("piperine-")));
                if let Some((_, key)) = table_key {
                    out.push(key.trim_matches('"').to_string());
                }
            }
        }
        out
    }

    /// The workspace crates a sub-solver manifest names other than `piperine-abi`
    /// (MD-61), and its path dependencies on anything else.
    fn sub_solver_violations(text: &str) -> Vec<String> {
        let mut out: Vec<String> = Self::workspace_dependencies(text).into_iter().filter(|d| d != ABI).collect();
        for line in text.lines().map(str::trim) {
            if line.contains("path =") && !line.starts_with(ABI) && !line.starts_with(FIXTURES) {
                out.push(format!("path dependency: {line}"));
            }
        }
        out
    }
}

/// The analog sub-solver crate.
const ANALOG: &str = "piperine-analog-solver";
/// The digital sub-solver crate.
const DIGITAL: &str = "piperine-digital-solver";
/// The dev-only crate of hand-written devices: the one in-tree edge a back-end crate's tests may add.
const FIXTURES: &str = "piperine-device-fixtures";
/// The owner crate over both sub-solvers.
const OWNER: &str = "piperine-solver";
/// The device ABI crate every sub-solver depends on.
const ABI: &str = "piperine-abi";

/// The modules the analog sub-solver holds.
const ANALOG_MODULES: &[&str] = &[
    "error.rs",
    "math.rs",
    "math/number.rs",
    "math/linear.rs",
    "math/circular_array.rs",
    "math/initial_value.rs",
    "math/faer.rs",
    "math/newton_raphson.rs",
    "math/integration.rs",
    "netlist.rs",
    "tolerances.rs",
    "configuration.rs",
    "convergence.rs",
    "stamp_validation.rs",
    "crossing.rs",
];

/// The modules the digital sub-solver holds.
const DIGITAL_MODULES: &[&str] = &[
    "engine/advance.rs",
    "dag.rs",
    "engine.rs",
    "error.rs",
    "engine/instant.rs",
    "limits.rs",
    "net.rs",
    "observe.rs",
    "plan.rs",
    "queue.rs",
    "run.rs",
    "store.rs",
    "tick.rs",
];

#[test]
fn the_three_solver_crates_exist() {
    for name in [OWNER, ANALOG, DIGITAL] {
        let dir = SourceTree::crate_directory(name);
        assert!(dir.join("Cargo.toml").is_file(), "{name} has no Cargo.toml");
        assert!(dir.join("src/lib.rs").is_file(), "{name} has no src/lib.rs");
    }
}

#[test]
fn sub_solvers_depend_on_the_abi_crate_only() {
    for name in [ANALOG, DIGITAL] {
        let found = SolverCrates::sub_solver_violations(&SourceTree::crate_manifest(name));
        assert!(found.is_empty(), "{name} manifest names workspace crates other than {ABI}: {found:?}");
    }
    // The scan still catches a sub-solver depending on the other one.
    let planted = "[dependencies]\npiperine-abi = { path = \"../piperine-abi\" }\npiperine-digital-solver = { path = \"../piperine-digital-solver\" }\n";
    let found = SolverCrates::sub_solver_violations(planted);
    assert!(found.iter().any(|f| f == DIGITAL), "a planted dependency on {DIGITAL} is not caught: {found:?}");
    assert!(SolverCrates::sub_solver_violations("[dependencies]\npiperine-abi = { path = \"../piperine-abi\" }\n").is_empty());
}

#[test]
fn abi_crate_is_a_leaf() {
    let text = SourceTree::crate_manifest(ABI);
    assert!(!text.lines().any(|line| line.contains("path =") && !line.starts_with(FIXTURES)), "{ABI} manifest holds a path dependency");
    let deps = SolverCrates::workspace_dependencies(&text);
    assert!(deps.is_empty(), "{ABI} manifest names workspace crates: {deps:?}");
    let root = std::fs::read_to_string(SourceTree::workspace_root().join("Cargo.toml")).expect("read the root manifest");
    assert!(root.contains("\"crates/piperine-abi\""), "the workspace does not list {ABI}");
}

#[test]
fn owner_depends_on_the_abi_and_both_sub_solvers_only() {
    let mut deps = SolverCrates::workspace_dependencies(&SourceTree::crate_manifest(OWNER));
    deps.sort();
    deps.dedup();
    assert_eq!(deps, vec![ABI.to_string(), ANALOG.to_string(), DIGITAL.to_string()]);
}

#[test]
fn analog_sources_name_no_digital_type() {
    let found = SolverCrates::names_in_crate(
        ANALOG,
        &["LogicValue", "DigitalNet", "DigitalEvent", "DigitalState", "DigitalDevice", "DigitalPlan", "NetId"],
    );
    assert!(found.is_empty(), "analog crate names digital types:\n{}", found.join("\n"));
}

#[test]
fn digital_sources_name_no_analog_type() {
    let found = SolverCrates::names_in_crate(
        DIGITAL,
        &["Stamp", "Netlist", "AnalogReference", "Tolerances", "NewtonRaphsonSolver", "AnalogPlan", "Assembly"],
    );
    assert!(found.is_empty(), "digital crate names analog types:\n{}", found.join("\n"));
}

#[test]
fn each_sub_solver_holds_its_modules() {
    for (name, modules) in [(ANALOG, ANALOG_MODULES), (DIGITAL, DIGITAL_MODULES)] {
        for m in modules {
            let path = SourceTree::crate_directory(name).join("src").join(m);
            assert!(path.is_file(), "{name} is missing src/{m}");
        }
    }
    for gone in ["math", "analog.rs", "digital", "error.rs"] {
        let path = SourceTree::crate_directory(OWNER).join("src").join(gone);
        assert!(!path.exists(), "the owner still has src/{gone}");
    }
}

#[test]
fn the_manifest_scan_reads_table_form_dependencies() {
    let planted = "[package]\nname = \"x\"\n\n[dependencies.piperine-language]\npath = \"../piperine-language\"\n\n[dev-dependencies.piperine-ir]\nworkspace = true\n";
    assert_eq!(SolverCrates::workspace_dependencies(planted), vec!["piperine-language", "piperine-ir"]);
    assert_eq!(SolverCrates::workspace_dependencies("[dependencies]\npiperine-a = { path = \"a\" }\n"), vec!["piperine-a"]);
    assert!(SolverCrates::workspace_dependencies("[dependencies]\nfaer = \"1\"\n").is_empty());
}

#[test]
fn the_function_kind_is_decided_in_the_abi_crate() {
    for crate_name in [ANALOG, DIGITAL, OWNER] {
        let found = SolverCrates::pin_write_tests_in_crate(crate_name);
        assert!(found.is_empty(), "{crate_name} tests whether a write is a pin's; use `FunctionKind::of`:\n{}", found.join("\n"));
    }
    let planted = "let analog = writes.iter().all(|typed| !matches!(typed.write.aspect(), Aspect::DiscretePinValue));\nlet name = typed.write.aspect().name();\nlet called = writes.iter().any(|typed| typed.write.aspect() != Aspect::TraceRecord);";
    assert_eq!(SolverCrates::pin_write_tests(planted).len(), 2, "a planted test of a pin write and a planted trace test are found");
}
