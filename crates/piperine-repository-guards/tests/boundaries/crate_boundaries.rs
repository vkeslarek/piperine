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

/// What a firmware depends on: the traits and the descriptions, on every chip.
const EMBEDDED: &str = "piperine-embedded";
/// The support crate of the ESP32.
const EMBEDDED_ESP32: &str = "piperine-embedded-esp32";
/// The simulated chip.
const MCU: &str = "piperine-mcu";
/// Embassy on the simulated chip.
const MCU_EMBASSY: &str = "piperine-mcu-embassy";
/// The dev-only crate of the MCU's fixture libraries and test firmwares.
const MCU_FIXTURES: &str = "piperine-mcu-fixtures";

/// Reads which crates a manifest's product tables (`[dependencies]`, `[build-dependencies]`, and their
/// `[target.….dependencies]` forms; never `[dev-dependencies]`) name, and its features.
struct ProductDependencies;

impl ProductDependencies {
    /// Whether the table `header` (the text between the brackets) is a product dependency table, and the key it
    /// names when it is the dotted form (`dependencies.piperine-x`).
    fn table(header: &str) -> Option<Option<String>> {
        let header = header.trim();
        for kind in ["build-dependencies", "dependencies"] {
            if header == kind || header.ends_with(&format!(".{kind}")) {
                return Some(None);
            }
            if let Some((before, key)) = header.rsplit_once(&format!("{kind}.")) {
                let whole = before.is_empty() || before.ends_with('.');
                if whole && !before.ends_with("dev-") {
                    return Some(Some(key.trim_matches('"').to_string()));
                }
            }
        }
        None
    }

    /// Each dependency the product tables of `manifest` name, with whether it is `optional = true`, in order.
    fn of(manifest: &str) -> Vec<(String, bool)> {
        let mut found: Vec<(String, bool)> = Vec::new();
        let mut inside = false;
        for line in manifest.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')) {
            if let Some(header) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
                let table = ProductDependencies::table(header);
                inside = matches!(table, Some(None));
                if let Some(Some(key)) = table {
                    found.push((key, false));
                }
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            // A dotted key (`piperine-x.workspace = true`, `piperine-x.optional = true`) names the dependency before
            // its first dot.
            let (key, field) = key.trim().split_once('.').unwrap_or((key.trim(), ""));
            let key = key.trim().trim_matches('"').to_string();
            if inside {
                let optional = value.replace(' ', "").contains("optional=true") || (field.trim() == "optional" && value.trim() == "true");
                match found.iter_mut().find(|(named, _)| *named == key).filter(|_| !field.is_empty()) {
                    Some(entry) => entry.1 |= optional,
                    None => found.push((key, optional)),
                }
            } else if key == "optional" && value.trim() == "true" {
                // `optional = true` inside a dotted table marks the dependency that table named.
                if let Some(last) = found.last_mut() {
                    last.1 = true;
                }
            }
        }
        found
    }

    /// The names of the dependencies `manifest`'s product tables name.
    fn names(manifest: &str) -> Vec<String> {
        let mut names: Vec<String> = ProductDependencies::of(manifest).into_iter().map(|(name, _)| name).collect();
        names.sort();
        names.dedup();
        names
    }

    /// The names of the dependencies that are not optional: what a build without any feature links.
    fn always(manifest: &str) -> Vec<String> {
        let mut names: Vec<String> = ProductDependencies::of(manifest).into_iter().filter(|(_, optional)| !optional).map(|(name, _)| name).collect();
        names.sort();
        names
    }

    /// Each feature of `manifest` and the entries it lists, from its `[features]` table.
    fn features(manifest: &str) -> Vec<(String, Vec<String>)> {
        SourceTree::manifest_section(manifest, "features")
            .lines()
            .filter_map(|line| line.split_once('='))
            .map(|(name, list)| {
                let entries = list.trim().trim_start_matches('[').trim_end_matches(']').split(',').map(|entry| entry.trim().trim_matches('"').to_string()).filter(|entry| !entry.is_empty()).collect();
                (name.trim().to_string(), entries)
            })
            .collect()
    }

    /// The features of `manifest` that turn on an optional dependency (`dep:x`, or the name of an optional
    /// dependency), each with the dependency it turns on.
    fn optional_switches(manifest: &str) -> Vec<(String, String)> {
        let optional: Vec<String> = ProductDependencies::of(manifest).into_iter().filter(|(_, optional)| *optional).map(|(name, _)| name).collect();
        let mut switches = Vec::new();
        for (feature, entries) in ProductDependencies::features(manifest) {
            for entry in entries {
                let dependency = entry.strip_prefix("dep:").unwrap_or(&entry).split(['/', '?']).next().unwrap_or("").to_string();
                if optional.contains(&dependency) {
                    switches.push((feature.clone(), dependency));
                }
            }
        }
        switches
    }

    /// The manifest of a crate of `SourceTree::crate_names`: the root one for `piperine`.
    fn manifest_of(name: &str) -> String {
        if name == "piperine" {
            return std::fs::read_to_string(SourceTree::workspace_root().join("Cargo.toml")).expect("read the root manifest");
        }
        SourceTree::crate_manifest(name)
    }

    /// The crates other than `except` whose product tables name `dependency`.
    fn dependents_of(dependency: &str, except: &[&str]) -> Vec<String> {
        SourceTree::crate_names()
            .into_iter()
            .filter(|name| !except.contains(&name.as_str()))
            .filter(|name| ProductDependencies::names(&ProductDependencies::manifest_of(name)).iter().any(|named| named == dependency))
            .collect()
    }
}

#[test]
fn piperine_embedded_depends_on_the_embedded_hal_family_only() {
    let manifest = SourceTree::crate_manifest(EMBEDDED);
    let family = ["embedded-can", "embedded-hal", "embedded-hal-async", "embedded-hal-nb", "embedded-io", "embedded-io-06", "embedded-io-async", "embedded-io-async-06", "nb"];
    assert_eq!(ProductDependencies::names(&manifest), family, "{EMBEDDED} names other dependencies");
    let library = std::fs::read_to_string(SourceTree::crate_directory(EMBEDDED).join("src/lib.rs")).expect("read the library root");
    assert!(library.lines().any(|line| line == "#![no_std]"), "{EMBEDDED} is no_std");
}

#[test]
fn piperine_mcu_depends_on_the_embedded_crate_and_the_abi_in_the_tree() {
    let manifest = SourceTree::crate_manifest(MCU);
    let named = ["critical-section", "libloading", "object", ABI, EMBEDDED, "rustc-demangle"];
    assert_eq!(ProductDependencies::names(&manifest), named, "{MCU} names other dependencies");
    // The loader is the program's alone: no firmware's library links it.
    assert_eq!(ProductDependencies::optional_switches(&manifest), vec![("runner".to_string(), "libloading".to_string())], "only `runner` turns the loader on");
    assert!(!ProductDependencies::always(&manifest).contains(&"libloading".to_string()), "without features {MCU} opens no library");
    let defaults = ProductDependencies::features(&manifest).into_iter().find(|(name, _)| name == "default").map(|(_, entries)| entries);
    assert_eq!(defaults, Some(Vec::new()), "no feature of {MCU} is on by default");
    // The reader catches a dependency added in any product table form, and leaves dev-dependencies out.
    let planted = "[dependencies]\nembedded-hal = \"1\"\n[dev-dependencies]\npiperine-solver = { path = \"../piperine-solver\" }\n[target.'cfg(unix)'.dependencies.piperine-ir]\npath = \"../piperine-ir\"\n[build-dependencies]\ncc = \"1\"\n";
    assert_eq!(ProductDependencies::names(planted), vec!["cc".to_string(), "embedded-hal".to_string(), "piperine-ir".to_string()]);
    // A dotted key names the dependency before its first dot.
    let dotted = "[dependencies]\npiperine-mcu.workspace = true\npiperine-abi.path = \"../piperine-abi\"\npiperine-abi.optional = true\n";
    assert_eq!(ProductDependencies::names(dotted), vec![ABI.to_string(), MCU.to_string()]);
    assert_eq!(ProductDependencies::always(dotted), vec![MCU.to_string()], "the dotted `optional` marks its dependency");
}

#[test]
fn the_chip_hal_is_behind_the_feature_chip_alone() {
    let manifest = SourceTree::crate_manifest(EMBEDDED_ESP32);
    assert_eq!(ProductDependencies::always(&manifest), vec![EMBEDDED.to_string()], "without features {EMBEDDED_ESP32} links {EMBEDDED} alone");
    assert_eq!(ProductDependencies::optional_switches(&manifest), vec![("chip".to_string(), "esp-hal".to_string())], "only `chip` turns the HAL on");
    let defaults = ProductDependencies::features(&manifest).into_iter().find(|(name, _)| name == "default").map(|(_, entries)| entries);
    assert_eq!(defaults, Some(Vec::new()), "no feature is on by default");
    // An optional dependency in a dotted table is read as optional.
    let planted = "[dependencies]\nembedded-hal = \"1\"\n[dependencies.piperine-abi]\npath = \"../piperine-abi\"\noptional = true\n[features]\nsimulator = [\"dep:piperine-abi\"]\n";
    assert_eq!(ProductDependencies::always(planted), vec!["embedded-hal".to_string()]);
    assert_eq!(ProductDependencies::optional_switches(planted), vec![("simulator".to_string(), ABI.to_string())]);
}

#[test]
fn no_core_crate_depends_on_the_simulated_chip_or_the_embedded_crates() {
    let allowed: [(&str, &[&str]); 4] =
        [(MCU, &[MCU_FIXTURES, MCU_EMBASSY]), (EMBEDDED, &[MCU, MCU_FIXTURES, EMBEDDED_ESP32]), (EMBEDDED_ESP32, &[]), (MCU_EMBASSY, &[])];
    for (name, dependents) in allowed {
        let others = ProductDependencies::dependents_of(name, dependents);
        assert!(others.is_empty(), "only {dependents:?} may depend on {name}: {others:?}");
    }
}

/// The macros of the standard library a crate of a firmware may call.
const STANDARD_MACROS: [&str; 20] = [
    "assert", "assert_eq", "assert_ne", "cfg", "debug_assert", "eprintln", "format", "format_args", "include_str", "matches", "panic", "print", "println", "thread_local",
    "todo", "unimplemented", "unreachable", "vec", "write", "writeln",
];

/// Collects the macros a source defines or calls that are not of the standard library.
#[derive(Default)]
struct ForeignMacros {
    /// The names.
    found: Vec<String>,
}

impl ForeignMacros {
    /// The names in `text`, a Rust source.
    fn in_source(text: &str) -> Vec<String> {
        let file = syn::parse_file(text).expect("the source parses");
        let mut macros = ForeignMacros::default();
        syn::visit::visit_file(&mut macros, &file);
        macros.found
    }

    /// `file: name` for each in the sources of the crate `name`.
    fn in_crate(name: &str) -> Vec<String> {
        let mut found = Vec::new();
        for file in SourceTree::rust_files_under(&SourceTree::crate_directory(name).join("src")) {
            let text = std::fs::read_to_string(&file).expect("read source");
            found.extend(ForeignMacros::in_source(&text).into_iter().map(|called| format!("{}: {called}", file.display())));
        }
        found
    }
}

impl<'ast> syn::visit::Visit<'ast> for ForeignMacros {
    /// Keeps a macro whose name is not one of the standard library's; `macro_rules` is none of them.
    fn visit_macro(&mut self, called: &'ast syn::Macro) {
        let path: Vec<String> = called.path.segments.iter().map(|segment| segment.ident.to_string()).collect();
        let standard = matches!(path.as_slice(), [name] if STANDARD_MACROS.contains(&name.as_str()));
        if !standard {
            self.found.push(path.join("::"));
        }
        syn::visit::visit_macro(self, called);
    }
}

#[test]
fn the_embedded_crates_define_and_call_no_macro() {
    for name in [EMBEDDED, EMBEDDED_ESP32, MCU, MCU_EMBASSY] {
        let found = ForeignMacros::in_crate(name);
        assert!(found.is_empty(), "{name} defines or calls a macro that is not of the standard library:\n{}", found.join("\n"));
    }
    let planted = "macro_rules! twice { () => {}; }\nfn run() { nb::block!(poll()); panic!(\"no\"); critical_section::with!(); }\n";
    assert_eq!(ForeignMacros::in_source(planted), ["macro_rules", "nb::block", "critical_section::with"]);
}

#[test]
fn piperine_mcu_fixtures_is_a_dev_dependency_only() {
    let dependents = ProductDependencies::dependents_of(MCU_FIXTURES, &[]);
    assert!(dependents.is_empty(), "{MCU_FIXTURES} is a dev-dependency only: {dependents:?}");
}
