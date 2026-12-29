//! Scope: the SPICE model library of the standard library, `std::spice` (§22.13): `skeleton` holds the namespaces, the
//! constants and the instance temperature, the rule that no item is visible without its path, and Appendix I, the
//! catalogue the library's sources generate.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use piperine_language::pom::{Declaration, Design, Namespace, Reflect, ReflectedFunction, ReflectedModule, ReflectedTrait};

use crate::on_demand::WholeLibrary;

/// The library as the tests of this file read it, and the catalogue it generates.
pub(crate) struct SpiceLibrary;

impl SpiceLibrary {
    /// The embedded library with every namespace reached, so every file of `std::spice` is read.
    pub(crate) fn design() -> Design {
        Design::builder().source("top.msl", WholeLibrary::top()).build()
    }

    /// The namespace `std::spice`, as the POM holds it.
    pub(crate) fn root(design: &Design) -> Namespace<'_> {
        design.std_crate().find("spice").and_then(|found| found.as_namespace()).expect("std declares `spice`")
    }
}

/// What `std::spice` does not provide, as the model map of the devices not written in MSL lists it
/// (`.specs/features/spice-models/models/excluded.md`).
struct ExcludedModels {
    /// Each device not provided: its ngspice name and what it is.
    devices: Vec<(String, String)>,
    /// Each family of XSPICE code models not provided.
    families: Vec<ExcludedFamily>,
}

/// One family of XSPICE code models.
struct ExcludedFamily {
    /// The name of the family.
    name: String,
    /// The code models of the family, as the map writes the list.
    models: String,
}

impl ExcludedModels {
    /// The models the map lists.
    fn read() -> ExcludedModels {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.specs/features/spice-models/models/excluded.md");
        let map = std::fs::read_to_string(path).expect("the map of the models not written");
        let mut devices = Vec::new();
        let mut families = Vec::new();
        let mut device = None;
        for line in map.lines() {
            if let Some(heading) = line.strip_prefix("## ") {
                device = heading.strip_prefix('`').and_then(|rest| rest.split_once('`')).map(|(name, _)| name.to_string());
            } else if let Some(note) = line.strip_prefix("| Note | ").and_then(|rest| rest.strip_suffix(" |")) {
                devices.extend(device.take().map(|name| (name, note.to_string())));
            } else if let Some((name, rest)) = line.strip_prefix("**`").and_then(|rest| rest.split_once("`** (")) {
                let (_, models) = rest.split_once("): ").expect("a family lists its models");
                families.push(ExcludedFamily { name: name.to_string(), models: models.trim_end_matches('.').to_string() });
            }
        }
        ExcludedModels { devices, families }
    }

    /// Appends section `number` of the appendix: every device and code model not provided, each by name.
    fn section(&self, page: &mut String, number: usize) {
        page.push_str(&format!("## I.{number} Not provided\n\n"));
        page.push_str("Devices and code models of ngspice-47 that `std::spice` does not write, each by name. There is no follow-up planned for any of them and no owner: they are out of the language's scope, not deferred. A design that needs a behavior of the second kind writes the module (MSL expresses the same blocks); one that needs the first kind reaches an external simulator by `extern \"cosim\"` (§8.5).\n\n");
        page.push_str(&format!("**Devices: {}, not provided.** A CIDER device solves drift-diffusion on a mesh and is a solver, not a compact model; `ndev` is a socket to an external simulator.\n\n", self.devices.len()));
        page.push_str("| Name | What it is |\n| --- | --- |\n");
        for (name, what) in &self.devices {
            page.push_str(&format!("| `{name}` | {} |\n", AppendixI::cell(what)));
        }
        let count: usize = self.families.iter().map(ExcludedFamily::count).sum();
        page.push_str(&format!("\n**XSPICE code models: {count}, not provided.** A behavioural block library, not device physics; MSL writes the same blocks as modules.\n\n"));
        page.push_str("| Family | Code models |\n| --- | --- |\n");
        for family in &self.families {
            page.push_str(&format!("| {} ({}) | {} |\n", family.name, family.count(), family.models));
        }
        page.push('\n');
    }
}

impl ExcludedFamily {
    /// How many code models the family holds.
    fn count(&self) -> usize {
        self.models.split(", ").count()
    }
}

/// Appendix I of the specification, `docs/spec/appendix_i_spice.md`, generated from the library's own sources: every
/// namespace of `std::spice` with its constants and functions, and each module with its ports and params.
pub(crate) struct AppendixI;

impl AppendixI {
    /// The environment variable that makes the freshness test write the file instead of comparing with it.
    const WRITE: &str = "PIPERINE_WRITE_APPENDIX_I";

    /// What the page says before the generated sections.
    const INTRODUCTION: &str = "# Appendix I. The SPICE model library\n\nThis appendix is normative. It is the catalogue of record of `std::spice` (§22.13): every namespace, constant, function and module of the library, each module with its ports and each param with its type, default, `where` condition and meaning. It is generated from the library's sources (`crates/piperine-language/std/spice/`) by the test `spice::skeleton::appendix_i_is_fresh`, which fails when this page and the sources differ; to change a row, change the source and generate the page again with `PIPERINE_WRITE_APPENDIX_I=1`.\n";

    /// The path of the page.
    pub(crate) fn path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec/appendix_i_spice.md")
    }

    /// The page the library's sources generate.
    pub(crate) fn render(design: &Design) -> String {
        let mut page = String::from(AppendixI::INTRODUCTION);
        page.push('\n');
        let mut number = 0;
        AppendixI::namespace(&mut page, &mut number, "std::spice", SpiceLibrary::root(design));
        ExcludedModels::read().section(&mut page, number + 1);
        page
    }

    /// The section of `namespace` (named `path`) and then the sections of the namespaces inside it.
    fn namespace(page: &mut String, number: &mut usize, path: &str, namespace: Namespace<'_>) {
        *number += 1;
        page.push_str(&format!("## I.{number} `{path}`\n\n"));
        let description = AppendixI::description(namespace);
        if !description.is_empty() {
            page.push_str(&format!("{description}\n\n"));
        }
        AppendixI::constants(page, namespace);
        AppendixI::functions(page, namespace);
        AppendixI::traits(page, namespace);
        AppendixI::structs(page, namespace);
        AppendixI::modules(page, namespace);
        for inner in namespace.submodules() {
            let name = inner.name().expect("a namespace has a name");
            AppendixI::namespace(page, number, &format!("{path}::{name}"), inner);
        }
    }

    /// The text of the `//!` comments of the file a namespace is the top of, as one line.
    fn description(namespace: Namespace<'_>) -> String {
        namespace.docs().iter().filter(|doc| doc.inner).map(|doc| doc.text.trim()).collect::<Vec<_>>().join(" ")
    }

    /// The text of the `///` comments of `item`, as one line.
    fn documentation<'d>(item: impl Reflect<'d>) -> String {
        item.docs().iter().filter(|doc| !doc.inner).map(|doc| doc.text.trim()).collect::<Vec<_>>().join(" ")
    }

    /// A table cell: the text with its bars escaped and no line break.
    fn cell(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ").replace('|', "\\|")
    }

    /// The table of the `pub` constants of a namespace.
    fn constants(page: &mut String, namespace: Namespace<'_>) {
        let constants: Vec<_> = namespace.items().into_iter().filter_map(Declaration::as_const).filter(|constant| constant.is_pub()).collect();
        if constants.is_empty() {
            return;
        }
        page.push_str("| Constant | Type | Value | Meaning |\n| --- | --- | --- | --- |\n");
        for constant in constants {
            let value = constant.value().map(|value| value.text()).unwrap_or_default();
            let name = constant.name().expect("a constant has a name");
            page.push_str(&format!("| `{name}` | `{}` | `{}` | {} |\n", AppendixI::cell(constant.value_type().text()), AppendixI::cell(value), AppendixI::cell(&AppendixI::documentation(constant))));
        }
        page.push('\n');
    }

    /// The table of the `pub` functions of a namespace.
    fn functions(page: &mut String, namespace: Namespace<'_>) {
        let functions: Vec<_> = namespace.items().into_iter().filter_map(Declaration::as_function).filter(|function| function.is_pub()).collect();
        if functions.is_empty() {
            return;
        }
        page.push_str("| Function | Meaning |\n| --- | --- |\n");
        for function in functions {
            page.push_str(&format!("| `{}` | {} |\n", AppendixI::cell(&AppendixI::signature(function)), AppendixI::cell(&AppendixI::documentation(function))));
        }
        page.push('\n');
    }

    /// `fn name(param: Type, …) -> Type`.
    fn signature(function: ReflectedFunction<'_>) -> String {
        let params: Vec<String> = function
            .params()
            .into_iter()
            .map(|param| format!("{}: {}", param.name().unwrap_or("self"), param.value_type().map(|value_type| value_type.text()).unwrap_or_default()))
            .collect();
        let returned = function.return_type().map(|value_type| format!(" -> {}", value_type.text())).unwrap_or_default();
        format!("fn {}({}){returned}", function.name().expect("a function has a name"), params.join(", "))
    }

    /// One subsection per `pub` trait of a namespace: its meaning, the table of its constants and the table of its `impl`s
    /// with the value each gives them.
    fn traits(page: &mut String, namespace: Namespace<'_>) {
        for declaration in namespace.items().into_iter().filter(|item| item.is_pub()) {
            let Some(found) = declaration.as_trait() else { continue };
            page.push_str(&format!("### trait `{}`\n\n{}\n\n", declaration.name().expect("a trait has a name"), AppendixI::documentation(declaration)));
            AppendixI::trait_constants(page, found);
            AppendixI::trait_impls(page, found);
        }
    }

    /// One subsection per `pub` struct of a namespace: its meaning and the table of its fields.
    fn structs(page: &mut String, namespace: Namespace<'_>) {
        for declaration in namespace.items().into_iter().filter(|item| item.is_pub()) {
            let Some(found) = declaration.as_struct() else { continue };
            page.push_str(&format!("### struct `{}`\n\n{}\n\n", declaration.name().expect("a struct has a name"), AppendixI::documentation(declaration)));
            page.push_str("| Field | Type | Meaning |\n| --- | --- | --- |\n");
            for field in found.fields() {
                page.push_str(&format!("| `{}` | `{}` | {} |\n", field.name().expect("a field has a name"), AppendixI::cell(field.value_type().text()), AppendixI::cell(&AppendixI::documentation(field))));
            }
            page.push('\n');
        }
    }

    /// The table of the constants a trait declares.
    fn trait_constants(page: &mut String, found: ReflectedTrait<'_>) {
        page.push_str("| Constant | Type | Meaning |\n| --- | --- | --- |\n");
        for constant in found.items().into_iter().filter_map(Declaration::as_const) {
            page.push_str(&format!("| `{}` | `{}` | {} |\n", constant.name().expect("a constant has a name"), AppendixI::cell(constant.value_type().text()), AppendixI::cell(&AppendixI::documentation(constant))));
        }
        page.push('\n');
    }

    /// The table of the `impl`s of a trait: the type and the value it gives each constant.
    fn trait_impls(page: &mut String, found: ReflectedTrait<'_>) {
        page.push_str("| Implemented for | Constants |\n| --- | --- |\n");
        for implementation in found.impls() {
            let given: Vec<String> = implementation
                .items()
                .into_iter()
                .filter_map(Declaration::as_const)
                .map(|constant| format!("`{} = {}`", constant.name().expect("a constant has a name"), constant.value().map(|value| AppendixI::cell(value.text())).unwrap_or_default()))
                .collect();
            page.push_str(&format!("| `{}` | {} |\n", AppendixI::cell(implementation.self_value_type().text()), given.join(", ")));
        }
        page.push('\n');
    }

    /// One subsection per `pub` module of a namespace: its name with its generic parameters, its meaning, its ports and its params.
    fn modules(page: &mut String, namespace: Namespace<'_>) {
        for module in namespace.items().into_iter().filter_map(Declaration::as_module).filter(|module| module.is_pub()) {
            let generics: Vec<String> = module.generics().iter().map(|generic| AppendixI::cell(generic.text())).collect();
            let heading = if generics.is_empty() { String::new() } else { format!("<{}>", generics.join(", ")) };
            page.push_str(&format!("### `{}{heading}`\n\n{}\n\n", module.name().expect("a module has a name"), AppendixI::documentation(module)));
            AppendixI::ports(page, module);
            AppendixI::params(page, module);
        }
    }

    /// The table of the ports of a module.
    fn ports(page: &mut String, module: ReflectedModule<'_>) {
        page.push_str("| Port | Type |\n| --- | --- |\n");
        for port in module.ports() {
            page.push_str(&format!("| `{}` | `{}` |\n", port.name().expect("a port has a name"), AppendixI::cell(port.value_type().text())));
        }
        page.push('\n');
    }

    /// The table of the params of a module.
    fn params(page: &mut String, module: ReflectedModule<'_>) {
        let params = module.params();
        if params.is_empty() {
            return;
        }
        page.push_str("| Param | Type | Default | Where | Meaning |\n| --- | --- | --- | --- | --- |\n");
        for param in params {
            let default = param.default().map(|default| format!("`{}`", AppendixI::cell(default.text()))).unwrap_or_else(|| "required".to_string());
            let condition = param.where_clause().map(|condition| format!("`{}`", AppendixI::cell(condition.text()))).unwrap_or_else(|| "—".to_string());
            page.push_str(&format!(
                "| `{}` | `{}` | {default} | {condition} | {} |\n",
                param.name().expect("a param has a name"),
                AppendixI::cell(param.value_type().text()),
                AppendixI::cell(&AppendixI::documentation(param))
            ));
        }
        page.push('\n');
    }

    /// The page as committed.
    pub(crate) fn committed() -> String {
        std::fs::read_to_string(AppendixI::path()).unwrap_or_else(|error| panic!("{}: {error}", AppendixI::path().display()))
    }

    /// Writes the generated page when the environment asks for it; true when it did.
    pub(crate) fn write_when_asked(generated: &str) -> bool {
        let asked = std::env::var_os(AppendixI::WRITE).is_some();
        if asked {
            std::fs::write(AppendixI::path(), generated).unwrap_or_else(|error| panic!("{}: {error}", AppendixI::path().display()));
        }
        asked
    }
}

mod skeleton {
    use piperine_ir::{IrReal, TypeConstant};
    use piperine_language::elaboration::{Bindings, ConstEval};
    use piperine_language::pom::{Design, Reflect};
    use piperine_language::types::Types;

    use super::{AppendixI, SpiceLibrary};

    /// The names `std::spice::constants` declares and the values ngspice-47 gives them: the C text of
    /// `src/include/ngspice/const.h` and `src/main.c`, each restated here with the C operations in the C order.
    struct NgspiceConstants;

    impl NgspiceConstants {
        /// `(name in the library, C name, value of the C definition)`.
        fn table() -> Vec<(&'static str, &'static str, f64)> {
            let pi = 3.1415926535897932384626433832795_f64;
            let celsius_to_kelvin = 273.15_f64;
            let charge = 1.6021766208e-19_f64;
            let boltzmann = 1.38064852e-23_f64;
            let light = 299792458.0_f64;
            let permeability = 4.0 * pi * 1e-7;
            let permittivity = 1.0 / (permeability * light * light);
            let reference = 27.0 + celsius_to_kelvin;
            vec![
                ("CHARGE", "CHARGE", charge),
                ("BOLTZMANN", "CONSTboltz", boltzmann),
                ("PLANCK", "CONSTplanck", 6.626070040e-34),
                ("VACUUM_PERMEABILITY", "CONSTmuZero", permeability),
                ("VACUUM_PERMITTIVITY", "CONSTepsZero", permittivity),
                ("SILICON_DIOXIDE_RELATIVE_PERMITTIVITY", "CONSTepsrSiO2", 3.9),
                ("SILICON_DIOXIDE_PERMITTIVITY", "CONSTepsSiO2", 3.9 * permittivity),
                ("REFERENCE_TEMPERATURE", "REFTEMP", reference),
                ("BOLTZMANN_OVER_CHARGE", "CONSTKoverQ", boltzmann / charge),
                ("VT0", "CONSTvt0", boltzmann * reference / charge),
            ]
        }
    }

    /// A design that places no model: a bench with one param per name read through a path, evaluated as the elaborator does.
    struct Evaluation;

    impl Evaluation {
        /// The value of the constant at `path` (`std::spice::constants::CHARGE`).
        fn constant(path: &str) -> TypeConstant {
            let design = Design::builder().source("bench.msl", format!("module Bench() {{ value: f64 = {path}; }}\n")).build();
            assert!(design.diagnostics().is_empty(), "{path}: {:?}", design.diagnostics());
            let types = Types::check(&design, "Bench").expect("the bench is in the subset");
            let mut evaluator = ConstEval::new(&design, &types);
            let default = design.module("Bench").expect("Bench").param("value").expect("value").default().expect("a default").id();
            evaluator.value(default, &Bindings::new()).unwrap_or_else(|fault| panic!("{path}: {fault:?}"))
        }
    }

    #[test]
    fn a_constant_resolves_by_its_path_and_not_by_its_bare_name() {
        let imported = Design::builder().source("bench.msl", "use std::spice::constants::CHARGE;\nconst X: f64 = CHARGE;\n").build();
        assert!(imported.diagnostics().is_empty(), "{:?}", imported.diagnostics());
        let bare = Design::builder().source("bench.msl", "const X: f64 = CHARGE;\n").build();
        assert!(!bare.diagnostics().is_empty(), "`CHARGE` alone names nothing");
    }

    #[test]
    fn no_item_of_the_library_is_visible_without_its_path() {
        let design = SpiceLibrary::design();
        let mut names = Vec::new();
        for namespace in ["spice", "spice::constants", "spice::temperature"] {
            let declared = design.std_crate().find(namespace).and_then(|found| found.as_namespace()).expect("the namespace");
            names.extend(declared.items().into_iter().filter(|item| item.is_pub() && item.as_namespace().is_none()).filter_map(|item| item.name().map(str::to_string)));
        }
        assert!(names.contains(&"NGSPICE_VERSION".to_string()) && names.contains(&"device_kelvin".to_string()), "{names:?}");
        for name in names.iter().filter(|name| !["PI"].contains(&name.as_str())) {
            let source = format!("module Bench() {{ value: f64 = {name}; }}\n");
            let bench = Design::builder().source("bench.msl", source).build();
            assert!(!bench.diagnostics().is_empty(), "`{name}` names nothing without its path");
        }
        let prelude = design.std_crate().find("prelude").and_then(|found| found.as_namespace()).expect("the prelude");
        let reexported = prelude.items().into_iter().filter_map(|item| item.as_use()).any(|import| import.text().contains("spice"));
        assert!(!reexported, "the prelude re-exports nothing of `std::spice`");
    }

    #[test]
    fn the_constants_equal_ngspice_47_to_the_last_digit() {
        let table = NgspiceConstants::table();
        let design = SpiceLibrary::design();
        let declared = design.std_crate().find("spice::constants").and_then(|found| found.as_namespace()).expect("constants");
        let names: Vec<&str> = declared.items().into_iter().filter(|item| item.is_pub()).filter_map(|item| item.name()).collect();
        assert_eq!(names.len(), table.len(), "every constant of the library is in the table and conversely: {names:?}");
        for (name, c_name, expected) in table {
            let found = Evaluation::constant(&format!("std::spice::constants::{name}"));
            assert_eq!(found, TypeConstant::Real(IrReal::new(expected)), "{name} is ngspice's `{c_name}`");
        }
    }

    #[test]
    fn the_version_is_the_release_the_library_is_written_from() {
        let design = SpiceLibrary::design();
        let version = design.std_crate().find("spice::NGSPICE_VERSION").and_then(|found| found.as_const()).expect("the version");
        assert_eq!(version.value().map(|value| value.text().to_string()).as_deref(), Some("\"ngspice-47\""));
    }

    #[test]
    fn appendix_i_is_fresh() {
        let design = SpiceLibrary::design();
        let generated = AppendixI::render(&design);
        if AppendixI::write_when_asked(&generated) {
            return;
        }
        assert_eq!(AppendixI::committed(), generated, "docs/spec/appendix_i_spice.md differs from what the sources generate; run the test with PIPERINE_WRITE_APPENDIX_I=1");
    }

    #[test]
    fn appendix_i_is_in_the_file_map_and_the_navigation() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let map = std::fs::read_to_string(root.join("docs/spec/index.md")).expect("index.md");
        assert!(map.contains("appendix_i_spice.md"), "§0.8 lists the file");
        let navigation = std::fs::read_to_string(root.join("mkdocs.yml")).expect("mkdocs.yml");
        let line = navigation.lines().find(|line| line.contains("spec/appendix_i_spice.md")).expect("a navigation entry");
        assert!(line.contains("I."), "{line}");
    }

    #[test]
    fn the_page_lists_every_constant_with_its_value() {
        let design = SpiceLibrary::design();
        let page = AppendixI::render(&design);
        for (name, _, _) in NgspiceConstants::table() {
            assert!(page.contains(&format!("| `{name}` | `f64` |")), "Appendix I has a row for `{name}`");
        }
        assert!(page.contains("| `NGSPICE_VERSION` | `str` | `\"ngspice-47\"` |"));
        assert!(page.contains("`fn device_kelvin(temp: Option<f64>, dtemp: f64) -> f64`"));
    }

    #[test]
    fn a_module_has_a_subsection_with_its_ports_and_its_params() {
        let source = "//! A namespace.\n/// A device.\npub module Device(p: Electrical, n: Electrical) {\n    /// The size, metres.\n    w: f64 = 1.0 where w > 0.0;\n    /// The kind.\n    k: u32;\n}\n";
        let design = Design::builder().std_source("std/lib.msl", "pub mod prelude;\npub mod spice;\n").std_source("std/prelude.msl", "").std_source("std/spice.msl", source).source("top.msl", "use std::spice as library;\n").build();
        let page = AppendixI::render(&design);
        assert!(page.contains("### `Device`\n\nA device.\n"), "{page}");
        assert!(page.contains("| `p` | `Electrical` |"), "{page}");
        assert!(page.contains("| `w` | `f64` | `1.0` | `w > 0.0` | The size, metres. |"), "{page}");
        assert!(page.contains("| `k` | `u32` | required | — | The kind. |"), "{page}");
    }

    #[test]
    fn device_kelvin_is_a_function_of_the_temperature_namespace() {
        let design = SpiceLibrary::design();
        let function = design.std_crate().find("spice::temperature::device_kelvin").and_then(|found| found.as_function()).expect("device_kelvin");
        assert!(function.is_pub());
        assert_eq!(function.params().len(), 2);
        assert_eq!(function.return_type().map(|value_type| value_type.text()), Some("f64"));
    }
}

mod gates {
    //! The gates of the library that read the POM (design §6.4): parameter completeness, name fidelity, the names that are no
    //! param, the `///` on every module and param, and no `extern` module or intrinsic. Each runs on plain data a test
    //! writes (a violating input and a clean one) and then on the library as it is.

    use std::collections::{BTreeMap, BTreeSet};
    use std::path::PathBuf;

    use piperine_language::pom::{Declaration, Namespace, Reflect};

    use super::SpiceLibrary;

    /// A module of `std::spice` as the gates read it, taken from the POM or written by a test.
    #[derive(Clone, Debug)]
    struct DeliveredModule {
        name: String,
        public: bool,
        documented: bool,
        external: bool,
        params: Vec<DeliveredParam>,
    }

    /// A param of a delivered module.
    #[derive(Clone, Debug)]
    struct DeliveredParam {
        name: String,
        documented: bool,
    }

    /// A row of `models/parameters.tsv`: a parameter of an ngspice device and the MSL name it has, none when excluded.
    #[derive(Clone, Debug)]
    struct MapRow {
        device: String,
        ngspice_name: String,
        msl_name: String,
        exclusion: String,
    }

    /// A row of `spice_devices.tsv`: a device, its family, its phase and the modules that deliver it.
    #[derive(Clone, Debug)]
    struct DeviceRow {
        device: String,
        family: String,
        phase: u32,
        modules: Vec<String>,
    }

    /// The two tables the gates read: the map of parameters and the device table.
    struct GateTables;

    impl GateTables {
        /// The map the extractor wrote.
        fn map() -> Vec<MapRow> {
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.specs/features/spice-models/models/parameters.tsv");
            let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            text.lines().skip(1).map(|line| line.split('\t').collect::<Vec<_>>()).map(|cells| MapRow { device: cells[0].to_string(), ngspice_name: cells[2].to_string(), msl_name: cells[3].to_string(), exclusion: cells.get(5).copied().unwrap_or("").to_string() }).collect()
        }

        /// The device table.
        fn devices() -> Vec<DeviceRow> {
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/std/spice_devices.tsv");
            let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            text.lines().skip(1).map(|line| line.split('\t').collect::<Vec<_>>()).map(|cells| DeviceRow { device: cells[0].to_string(), family: cells[1].to_string(), phase: cells[2].parse().expect("a phase"), modules: cells.get(3).copied().unwrap_or("").split(',').filter(|module| !module.is_empty()).map(str::to_string).collect() }).collect()
        }
    }

    /// The gates over plain data.
    struct SpiceGates;

    impl SpiceGates {
        /// The names the rename table gives (design §3.2): a param may carry one though no ngspice table does (`tnom` is the
        /// run's `.options tnom` of a device whose model table has none).
        const RENAMED: [&'static str; 15] = ["tnom", "as_", "pub_", "icvds", "icvgs", "icvbs", "mj", "m_knee", "d_active", "ps_sat", "dtemp_model", "initial", "polarity", "interpolation", "step_control"];

        /// The param that stands in the module for the rows a closed-list row of design §3.9 takes out of it: the waveform of
        /// an independent source and the value of a behavioural one.
        const STANDS_FOR: [(&'static str, &'static str); 2] = [("waveform", "waveform"), ("expression", "value")];

        /// The waveform modules, whose params are the elements of a real vector of ngspice (`pulse`, `sin`, ..), which its
        /// table names as a whole: no ngspice name is there to compare them with (design §3.9, `waveform`).
        const WAVEFORMS: [&'static str; 9] = ["no_waveform", "pulse", "sine", "exponential", "piecewise_linear", "frequency_modulated", "amplitude_modulated", "transient_noise", "transient_random"];

        /// Word parts a name must not use: the abbreviations of ngspice's own letters and the usual shortenings. `Bjt` is the
        /// device's established name written as a word (design §3.2 rule 4).
        const ABBREVIATIONS: [&'static str; 23] = ["res", "cap", "ind", "dio", "mos", "sw", "csw", "tra", "txl", "cpl", "ltra", "urc", "tmp", "num", "val", "cfg", "cnt", "idx", "vol", "cur", "src", "dst", "ctrl"];

        /// Each non-excluded row of `device` is a param of one of its delivered `modules`; a sentence names the model and the parameter.
        fn completeness(device: &str, rows: &[MapRow], modules: &[DeliveredModule]) -> Vec<String> {
            let declared: BTreeSet<&str> = modules.iter().flat_map(|module| module.params.iter().map(|param| param.name.as_str())).collect();
            rows.iter()
                .filter(|row| row.device == device && row.exclusion.is_empty())
                .filter(|row| !declared.contains(row.msl_name.as_str()))
                .map(|row| format!("{device}: the parameter `{}` (ngspice `{}`) is no param of its modules and is not in the closed list of design 3.9", row.msl_name, row.ngspice_name))
                .collect()
        }

        /// Each param of `modules` is the MSL name of a row of `device` or a name of the rename table.
        fn fidelity(device: &str, rows: &[MapRow], modules: &[DeliveredModule]) -> Vec<String> {
            let known: BTreeSet<&str> = rows.iter().filter(|row| row.device == device).map(|row| row.msl_name.as_str()).chain(Self::RENAMED).chain(Self::STANDS_FOR.into_iter().filter(|(exclusion, _)| rows.iter().any(|row| row.device == device && row.exclusion == *exclusion)).map(|(_, param)| param)).collect();
            let mut found = Vec::new();
            for module in modules.iter().filter(|module| !Self::WAVEFORMS.contains(&module.name.as_str())) {
                for param in module.params.iter().filter(|param| !known.contains(param.name.as_str())) {
                    found.push(format!("{device}: `{}::{}` is neither an ngspice name of the device nor in the rename table", module.name, param.name));
                }
            }
            found
        }

        /// The parts of a name, split on `_` and before each capital that follows a lower-case letter.
        fn parts(name: &str) -> Vec<String> {
            let mut parts = Vec::new();
            let mut current = String::new();
            let mut previous_lower = false;
            for letter in name.chars() {
                if letter == '_' || (letter.is_uppercase() && previous_lower) {
                    if !current.is_empty() {
                        parts.push(std::mem::take(&mut current));
                    }
                }
                if letter != '_' {
                    current.push(letter.to_ascii_lowercase());
                }
                previous_lower = letter.is_lowercase();
            }
            if !current.is_empty() {
                parts.push(current);
            }
            parts
        }

        /// A module, function or namespace name that is no param: no abbreviation among its words.
        fn full_words(names: &[String]) -> Vec<String> {
            let mut found = Vec::new();
            for name in names {
                for part in Self::parts(name).iter().filter(|part| Self::ABBREVIATIONS.contains(&part.as_str())) {
                    found.push(format!("`{name}` abbreviates a word as `{part}`: names are full words, or an acronym of design 3.2"));
                }
            }
            found
        }

        /// A module and each param carries a `///`.
        fn documentation(modules: &[DeliveredModule]) -> Vec<String> {
            let mut found = Vec::new();
            for module in modules {
                if !module.documented {
                    found.push(format!("`{}` has no `///`", module.name));
                }
                for param in module.params.iter().filter(|param| !param.documented) {
                    found.push(format!("`{}::{}` has no `///`", module.name, param.name));
                }
            }
            found
        }

        /// No module is `extern` or an intrinsic.
        fn no_external(modules: &[DeliveredModule]) -> Vec<String> {
            modules.iter().filter(|module| module.external).map(|module| format!("`{}` is an extern module or an intrinsic: the library is MSL source", module.name)).collect()
        }

        /// The devices with no delivered module, by phase: `phase 4: dio, urc`.
        fn not_yet_delivered(devices: &[DeviceRow], delivered: &BTreeSet<String>) -> Vec<String> {
            let mut by_phase: BTreeMap<u32, Vec<&str>> = BTreeMap::new();
            for device in devices.iter().filter(|device| !device.modules.iter().any(|module| delivered.contains(module))) {
                by_phase.entry(device.phase).or_default().push(&device.device);
            }
            by_phase.into_iter().map(|(phase, names)| format!("not yet delivered, phase {phase}: {}", names.join(", "))).collect()
        }

        /// A public module of a family that no device row names: a phase delivers a module and the table in one commit. A
        /// private module is the body the public ones share (`Soi3Device`), which no design can name and no row delivers.
        fn unowned(family: &str, devices: &[DeviceRow], delivered: &[DeliveredModule]) -> Vec<String> {
            let owned: BTreeSet<&str> = devices.iter().filter(|device| device.family == family).flat_map(|device| device.modules.iter().map(String::as_str)).collect();
            delivered.iter().filter(|module| module.public && !owned.contains(module.name.as_str())).map(|module| format!("`{family}::{}` is the module of no device of spice_devices.tsv", module.name)).collect()
        }
    }

    /// The library as the POM holds it.
    struct DeliveredLibrary;

    impl DeliveredLibrary {
        /// The modules of each family namespace of `std::spice`, those of its submodules included (`bsim::bsim4`).
        fn families() -> BTreeMap<String, Vec<DeliveredModule>> {
            let design = SpiceLibrary::design();
            let mut families = BTreeMap::new();
            for family in SpiceLibrary::root(&design).submodules() {
                let name = family.name().expect("a family has a name").to_string();
                let mut modules = Vec::new();
                Self::collect(family, &mut modules);
                families.insert(name, modules);
            }
            families
        }

        /// Adds the modules declared in `namespace` and in every namespace inside it to `modules`, in source order.
        fn collect(namespace: Namespace<'_>, modules: &mut Vec<DeliveredModule>) {
            modules.extend(namespace.items().into_iter().filter_map(Declaration::as_module).map(|module| DeliveredModule {
                name: module.name().expect("a module has a name").to_string(),
                public: module.is_pub(),
                documented: module.docs().iter().any(|doc| !doc.inner),
                external: module.is_extern() || module.is_intrinsic(),
                params: module.params().into_iter().map(|param| DeliveredParam { name: param.name().expect("a param has a name").to_string(), documented: param.docs().iter().any(|doc| !doc.inner) }).collect(),
            }));
            for inner in namespace.submodules() {
                Self::collect(inner, modules);
            }
        }
    }

    /// The inputs the violating and clean cases of the gates are built from.
    struct Inputs;

    impl Inputs {
        /// The map's rows of one device: `(ngspice name, MSL name, exclusion)` for each.
        fn rows(device: &str, names: &[(&str, &str, &str)]) -> Vec<MapRow> {
            names.iter().map(|(ngspice, msl, exclusion)| MapRow { device: device.to_string(), ngspice_name: ngspice.to_string(), msl_name: msl.to_string(), exclusion: exclusion.to_string() }).collect()
        }

        /// A delivered module with documented params of the given names.
        fn module(name: &str, params: &[&str]) -> DeliveredModule {
            DeliveredModule { name: name.to_string(), public: true, documented: true, external: false, params: params.iter().map(|param| DeliveredParam { name: param.to_string(), documented: true }).collect() }
        }
    }

    #[test]
    fn a_parameter_missing_from_a_module_is_reported_with_the_model_and_the_parameter() {
        let map = Inputs::rows("res", &[("resistance", "resistance", ""), ("tc1", "tc1", ""), ("sens_param", "", "host-drive")]);
        let found = SpiceGates::completeness("res", &map, &[Inputs::module("Resistor", &["resistance"])]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("res:") && found[0].contains("`tc1`"), "{found:?}");
        assert!(SpiceGates::completeness("res", &map, &[Inputs::module("Resistor", &["resistance", "tc1"])]).is_empty(), "an excluded row is no param");
    }

    #[test]
    fn a_parameter_with_a_name_ngspice_does_not_have_is_reported() {
        let map = Inputs::rows("dio", &[("is", "is", ""), ("m", "mj", "")]);
        let found = SpiceGates::fidelity("dio", &map, &[Inputs::module("Diode", &["is", "mj", "saturation"])]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("`Diode::saturation`"), "{found:?}");
        assert!(SpiceGates::fidelity("dio", &map, &[Inputs::module("Diode", &["is", "mj", "polarity"])]).is_empty());
        assert_eq!(SpiceGates::fidelity("dio", &map, &[Inputs::module("Diode", &["waveform"])]).len(), 1, "a waveform stands for rows this device does not have");
        let source = Inputs::rows("vsrc", &[("dc", "dc", ""), ("pulse", "", "waveform")]);
        assert!(SpiceGates::fidelity("vsrc", &source, &[Inputs::module("VoltageSource", &["dc", "waveform"]), Inputs::module("pulse", &["v1"])]).is_empty());
    }

    #[test]
    fn a_name_that_abbreviates_a_word_is_reported_and_full_words_and_acronyms_are_not() {
        let found = SpiceGates::full_words(&["Res".to_string(), "temp_ctrl".to_string(), "DiodeCap".to_string()]);
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found[0].contains("`Res`") && found[1].contains("`ctrl`") && found[2].contains("`cap`"), "{found:?}");
        assert!(SpiceGates::full_words(&["Resistor".to_string(), "Bsim4".to_string(), "device_kelvin".to_string(), "JunctionCapacitance".to_string()]).is_empty());
    }

    #[test]
    fn a_module_or_a_param_without_a_doc_comment_is_reported() {
        let mut bare = Inputs::module("Resistor", &["resistance"]);
        bare.documented = false;
        bare.params[0].documented = false;
        let found = SpiceGates::documentation(&[bare]);
        assert_eq!(found, vec!["`Resistor` has no `///`".to_string(), "`Resistor::resistance` has no `///`".to_string()]);
        assert!(SpiceGates::documentation(&[Inputs::module("Resistor", &["resistance"])]).is_empty());
    }

    #[test]
    fn an_extern_module_or_an_intrinsic_is_reported() {
        let mut external = Inputs::module("Resistor", &[]);
        external.external = true;
        let found = SpiceGates::no_external(&[external]);
        assert!(found.len() == 1 && found[0].contains("`Resistor`"), "{found:?}");
        assert!(SpiceGates::no_external(&[Inputs::module("Resistor", &[])]).is_empty());
    }

    #[test]
    fn a_model_absent_from_the_library_is_not_yet_delivered_by_phase() {
        let devices = vec![
            DeviceRow { device: "res".into(), family: "passive".into(), phase: 1, modules: vec!["Resistor".into()] },
            DeviceRow { device: "cap".into(), family: "passive".into(), phase: 1, modules: vec![] },
            DeviceRow { device: "dio".into(), family: "diode".into(), phase: 4, modules: vec![] },
        ];
        let delivered: BTreeSet<String> = ["Resistor".to_string()].into();
        assert_eq!(SpiceGates::not_yet_delivered(&devices, &delivered), vec!["not yet delivered, phase 1: cap".to_string(), "not yet delivered, phase 4: dio".to_string()]);
        let found = SpiceGates::unowned("passive", &devices, &[Inputs::module("Resistor", &[]), Inputs::module("Stray", &[])]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("`passive::Stray`"), "{found:?}");
        let mut shared = Inputs::module("ResistorDevice", &[]);
        shared.public = false;
        assert!(SpiceGates::unowned("passive", &devices, &[Inputs::module("Resistor", &[]), shared]).is_empty(), "a private module is delivered by the public ones");
    }

    #[test]
    fn the_library_as_it_is_passes_every_gate_and_reports_what_is_not_yet_delivered() {
        let map = GateTables::map();
        let devices = GateTables::devices();
        let families = DeliveredLibrary::families();
        let mut found = Vec::new();
        let mut delivered_names = BTreeSet::new();
        for (family, modules) in &families {
            found.extend(SpiceGates::unowned(family, &devices, modules));
            found.extend(SpiceGates::documentation(modules));
            found.extend(SpiceGates::no_external(modules));
            found.extend(SpiceGates::full_words(&modules.iter().map(|module| module.name.clone()).collect::<Vec<_>>()));
            delivered_names.extend(modules.iter().map(|module| module.name.clone()));
        }
        for device in &devices {
            let modules: Vec<DeliveredModule> = families.get(&device.family).map(|all| all.iter().filter(|module| device.modules.contains(&module.name)).cloned().collect()).unwrap_or_default();
            if modules.is_empty() {
                continue;
            }
            found.extend(SpiceGates::completeness(&device.device, &map, &modules));
            found.extend(SpiceGates::fidelity(&device.device, &map, &modules));
        }
        assert!(found.is_empty(), "{}", found.join("\n"));
        let pending = SpiceGates::not_yet_delivered(&devices, &delivered_names);
        println!("{}", pending.join("\n"));
        let mut phases: Vec<u32> = devices.iter().map(|device| device.phase).collect();
        phases.sort();
        phases.dedup();
        if delivered_names.is_empty() {
            assert_eq!(pending.len(), phases.len(), "with no module delivered every phase with a device is reported once: {pending:?}");
        }
    }

    #[test]
    fn the_device_table_has_a_row_for_every_device_of_the_map() {
        let map: BTreeSet<String> = GateTables::map().into_iter().map(|row| row.device).collect();
        let table: BTreeSet<String> = GateTables::devices().into_iter().map(|row| row.device).collect();
        assert_eq!(map, table);
    }
}

/// The variants of one device: the modules of `std::spice` that declare no behaviour and place one and the same module
/// once, each a list of params and terminals of its own handed on to it.
struct DeviceVariants<'d> {
    /// The variants, in source order.
    variants: Vec<ReflectedModule<'d>>,
}

impl<'d> DeviceVariants<'d> {
    /// Every device of `std::spice` that two modules or more are variants of, by the path of the device.
    fn of(design: &'d Design) -> BTreeMap<String, DeviceVariants<'d>> {
        let mut found: BTreeMap<String, DeviceVariants<'d>> = BTreeMap::new();
        for module in design.std_crate().modules() {
            if !module.declaration().qualified_name().starts_with("spice::") || !module.behaviors().is_empty() {
                continue;
            }
            let instances = module.instances();
            let [instance] = instances[..] else { continue };
            let Some(device) = instance.module() else { continue };
            found.entry(device.declaration().qualified_name()).or_insert_with(|| DeviceVariants { variants: Vec::new() }).variants.push(module);
        }
        found.retain(|_, device| device.variants.len() > 1);
        found
    }

    /// What a variant with `terminals` says to the device's `param`, which it has no param for: which terminals it has.
    /// `None` for a param that says no such thing.
    fn constant(param: &str, terminals: &[&str]) -> Option<&'static str> {
        let has = |terminal: &str| terminals.contains(&terminal);
        let flag = |terminal: &str| Some(if has(terminal) { "true" } else { "false" });
        match param {
            "thermal_port" => flag("t"),
            "substrate_port" => flag("sub"),
            "body_port" => flag("b"),
            "cosubnode" => Some(if has("sub") { "1" } else { "0" }),
            "body" if has("b") => Some("SoiBody::Node"),
            "body" if has("p") => Some("SoiBody::Contact"),
            "body" => Some("SoiBody::Floating"),
            _ => None,
        }
    }

    /// Where a variant does not hand on its params and terminals as they are, or says another thing of them than another
    /// variant does.
    fn faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        // the first variant to say each thing: a default and its `where`, the params bound, the net of a port it lacks
        let mut said: BTreeMap<String, (String, String)> = BTreeMap::new();
        for variant in &self.variants {
            let name = variant.declaration().qualified_name();
            let instance = variant.instances()[0];
            let bindings: BTreeMap<&str, &str> = instance.callee().fields().into_iter().chain(instance.param_bindings()).map(|binding| (binding.name(), binding.value().text())).collect();
            let params: BTreeSet<&str> = variant.params().into_iter().filter_map(|param| param.declaration().name()).collect();
            let mut claims = vec![("the params of the device bound".to_string(), bindings.keys().copied().collect::<Vec<_>>().join(", "))];
            for param in variant.params() {
                let param_name = param.declaration().name().expect("a param has a name");
                if bindings.get(param_name) != Some(&param_name) {
                    faults.push(format!("{name}: `{param_name}` goes to the device as {:?}", bindings.get(param_name)));
                }
                let written = (param.default().map(|value| value.text()), param.where_clause().map(|value| value.text()));
                claims.push((format!("the default and `where` of `{param_name}`"), format!("{written:?}")));
            }
            let device = instance.module().expect("a variant places a module");
            let nets: Vec<&str> = instance.connections().into_iter().map(|net| net.text()).collect();
            let terminals: Vec<&str> = variant.ports().into_iter().filter_map(|port| port.declaration().name()).collect();
            for (bound, value) in bindings.iter().filter(|(bound, _)| !params.contains(**bound)) {
                if Self::constant(bound, &terminals) != Some(*value) {
                    faults.push(format!("{name}: the device's `{bound}` is `{value}` with the terminals {}", terminals.join(", ")));
                }
            }
            // every param is given by the variant, so no default of the device is ever read; `vbsusr_evaluation` alone is
            // the device's word to the copy of itself it places
            let unbound = |param: &&str| !bindings.contains_key(param) && *param != "vbsusr_evaluation";
            for param in device.params().into_iter().filter_map(|param| param.declaration().name()).filter(unbound) {
                faults.push(format!("{name}: the device's `{param}` can not be given"));
            }
            for (port, net) in device.ports().into_iter().zip(&nets) {
                let port_name = port.declaration().name().expect("a port has a name");
                if terminals.contains(&port_name) {
                    if *net != port_name {
                        faults.push(format!("{name}: the device's `{port_name}` is connected to `{net}`, not to the terminal `{port_name}`"));
                    }
                } else {
                    if terminals.contains(net) {
                        faults.push(format!("{name}: the terminal `{net}` is connected to the device's `{port_name}`"));
                    }
                    claims.push((format!("what stands at the device's `{port_name}` with no terminal"), net.to_string()));
                }
            }
            for terminal in &terminals {
                if !nets.contains(terminal) {
                    faults.push(format!("{name}: the terminal `{terminal}` reaches no port of the device"));
                }
            }
            for (subject, claim) in claims {
                let (first, held) = said.entry(subject.clone()).or_insert_with(|| (name.clone(), claim.clone()));
                if *held != claim {
                    faults.push(format!("{name}: {subject} is `{claim}`, and `{held}` in {first}"));
                }
            }
        }
        faults
    }
}

#[test]
fn every_variant_of_a_spice_device_hands_its_params_and_terminals_on_as_they_are() {
    // a variant (a body node, a substrate, a self-heating terminal) is its own list of params and terminals: no value of it
    // is compared where the plain one is, so what it hands to the device is held here
    let design = SpiceLibrary::design();
    let devices = DeviceVariants::of(&design);
    let variants: usize = devices.values().map(|device| device.variants.len()).sum();
    assert_eq!((devices.len(), variants), (7, 35), "the devices with variants and their variants: {:?}", devices.keys());
    let faults: Vec<String> = devices.values().flat_map(DeviceVariants::faults).collect();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
