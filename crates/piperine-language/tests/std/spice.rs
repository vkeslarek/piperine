//! Scope: the SPICE model library of the standard library, `std::spice` (§22.13): `skeleton` holds the namespaces, the
//! constants and the instance temperature, the rule that no item is visible without its path, and Appendix I, the
//! catalogue the library's sources generate.

use std::path::PathBuf;

use piperine_language::pom::{Declaration, Design, Namespace, Reflect, ReflectedFunction, ReflectedModule};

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

    /// One subsection per `pub` module of a namespace: its meaning, its ports and its params.
    fn modules(page: &mut String, namespace: Namespace<'_>) {
        for module in namespace.items().into_iter().filter_map(Declaration::as_module).filter(|module| module.is_pub()) {
            page.push_str(&format!("### `{}`\n\n{}\n\n", module.name().expect("a module has a name"), AppendixI::documentation(module)));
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
                ("ROOT_TWO", "CONSTsqrt2", 1.4142135623730950488016887242097),
                ("PI", "CONSTpi", pi),
                ("EULER_NUMBER", "CONSTnap", 2.7182818284590452353602874713527),
                ("LOG10_E", "CONSTlog10e", 0.43429448190325182765112891891661),
                ("LOG2_E", "CONSTlog2e", 1.4426950408889634073599246810019),
                ("SPEED_OF_LIGHT", "CONSTc", light),
                ("CELSIUS_TO_KELVIN", "CONSTCtoK", celsius_to_kelvin),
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
