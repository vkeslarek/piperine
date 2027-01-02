//! The guards of the SPICE model library `std::spice`: the notice, its header and its sentence, the map of ngspice's
//! parameters, the interface pages, the excluded devices and the generated terminal-list modules. Each guard is shown on a
//! violating input and a clean one, and then run over the library as it is.

/// The notice of ngspice-47's `COPYING`, the 'Modified BSD' section, as ngspice gives it.
const NGSPICE_LICENCE: &str = "Copyright 1985 - 2018, Regents of the University of California and others

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
this list of conditions and the following disclaimer in the documentation
and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
contributors may be used to endorse or promote products derived from this
software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS \"AS IS\"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.";

/// The notice of the library: the licence and an empty list of derived files.
const LIST_HEADING: &str = "Files this library derives from:";

mod notice {
    use super::{LIST_HEADING, NGSPICE_LICENCE};
    use piperine_repository_guards::{SpiceNoticeRules, SpiceSource};

    /// A notice that holds the licence and lists `files`.
    struct NoticeText;

    impl NoticeText {
        /// The licence, the heading and one entry per file.
        fn listing(files: &[&str]) -> String {
            let entries: String = files.iter().map(|file| format!("- {file}\n")).collect();
            format!("Notice\n\n{NGSPICE_LICENCE}\n\n{LIST_HEADING}\n{entries}")
        }
    }

    /// A model file: the header over `files`, then a module whose description ends with the sentence over `files`.
    struct ModelText;

    impl ModelText {
        /// The file of a clean model.
        fn clean(files: &str) -> String {
            format!("// Derived from ngspice-47: {files}.\n{}\n\n/// A resistor.\n/// From ngspice-47 `{files}`; see `std/spice/NOTICE`.\npub module Resistor(p: Electrical, n: Electrical) {{ r: f64 = 1k; }}\n", SpiceNoticeRules::HEADER_LICENCE)
        }
    }

    #[test]
    fn the_notice_of_ngspice_and_the_library_files_pass_the_rules() {
        // a clean library: the notice lists the file the model names, the header and the sentence are as fixed
        let notice = NoticeText::listing(&["src/spicelib/devices/res/resload.c"]);
        let sources = [SpiceSource::new("passive.msl", &ModelText::clean("src/spicelib/devices/res/resload.c")), SpiceSource::new("mod.msl", "pub mod passive;\n")];
        assert_eq!(SpiceNoticeRules::violations(&sources, &notice, NGSPICE_LICENCE), Vec::<String>::new());
    }

    #[test]
    fn a_notice_without_the_terms_or_the_list_is_refused() {
        let altered = NGSPICE_LICENCE.replace("Redistribution and use", "Use");
        let found = SpiceNoticeRules::violations(&[], &format!("Notice\n\n{altered}\n\n{LIST_HEADING}\n"), NGSPICE_LICENCE);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("Modified BSD notice verbatim"), "{found:?}");
        let found = SpiceNoticeRules::violations(&[], &format!("Notice\n\n{NGSPICE_LICENCE}\n"), NGSPICE_LICENCE);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains(LIST_HEADING), "{found:?}");
    }

    #[test]
    fn a_model_file_without_the_header_is_refused() {
        let notice = NoticeText::listing(&["a.c"]);
        let without = ModelText::clean("a.c").lines().skip(2).collect::<Vec<_>>().join("\n");
        let found = SpiceNoticeRules::violations(&[SpiceSource::new("passive.msl", &without)], &notice, NGSPICE_LICENCE);
        assert_eq!(found.len(), 2, "both lines of the header are missing: {found:?}");
        assert!(found.iter().all(|line| line.contains("passive.msl")), "{found:?}");
        let licence_only = ModelText::clean("a.c").replace(SpiceNoticeRules::HEADER_LICENCE, "// Copyright someone");
        let found = SpiceNoticeRules::violations(&[SpiceSource::new("passive.msl", &licence_only)], &notice, NGSPICE_LICENCE);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("licence line"), "{found:?}");
    }

    #[test]
    fn a_model_file_under_a_bsim4_licence_carries_its_own_licence_line() {
        let notice = NoticeText::listing(&["a.c"]);
        for (path, line) in [("bsim/bsim4.msl", SpiceNoticeRules::HEADER_LICENCE_BSIM4), ("bsim/bsim4_v7.msl", SpiceNoticeRules::HEADER_LICENCE_BSIM4_TERMS), ("mesfet/mesa.msl", SpiceNoticeRules::HEADER_LICENCE_MESA)] {
            let text = ModelText::clean("a.c").replace(SpiceNoticeRules::HEADER_LICENCE, line);
            assert!(SpiceNoticeRules::violations(&[SpiceSource::new(path, &text)], &notice, NGSPICE_LICENCE).is_empty(), "{path}: {line}");
        }
    }

    #[test]
    fn a_licence_line_on_the_wrong_file_is_refused() {
        let notice = NoticeText::listing(&["a.c"]);
        for (path, line) in [
            ("bsim/bsim4.msl", SpiceNoticeRules::HEADER_LICENCE),
            ("bsim/bsim4.msl", SpiceNoticeRules::HEADER_LICENCE_BSIM4_TERMS),
            ("bsim/bsim4_v5.msl", SpiceNoticeRules::HEADER_LICENCE_BSIM4),
            ("passive/capacitor.msl", SpiceNoticeRules::HEADER_LICENCE_BSIM4),
            ("diode/diode.msl", SpiceNoticeRules::HEADER_LICENCE_BSIM4_TERMS),
            ("mesfet/mesa.msl", SpiceNoticeRules::HEADER_LICENCE),
            ("mesfet/hfet1.msl", SpiceNoticeRules::HEADER_LICENCE_MESA),
        ] {
            let text = ModelText::clean("a.c").replace(SpiceNoticeRules::HEADER_LICENCE, line);
            let found = SpiceNoticeRules::violations(&[SpiceSource::new(path, &text)], &notice, NGSPICE_LICENCE);
            assert_eq!(found.len(), 1, "{path}: {found:?}");
            assert!(found[0].contains("licence line"), "{path}: {found:?}");
        }
    }

    #[test]
    fn a_module_whose_description_does_not_name_its_source_and_the_notice_is_refused() {
        let notice = NoticeText::listing(&["a.c"]);
        let sentence = "/// From ngspice-47 `a.c`; see `std/spice/NOTICE`.\n";
        for (what, text) in [
            ("no description", ModelText::clean("a.c").replace("/// A resistor.\n", "").replace(sentence, "")),
            ("a description with no sentence", ModelText::clean("a.c").replace(sentence, "")),
            ("a sentence that does not name the notice", ModelText::clean("a.c").replace("`a.c`; see `std/spice/NOTICE`.", "`a.c`.")),
        ] {
            let found = SpiceNoticeRules::violations(&[SpiceSource::new("passive.msl", &text)], &notice, NGSPICE_LICENCE);
            assert_eq!(found.len(), 1, "{what}: {found:?}");
            assert!(found[0].contains("module `Resistor`"), "{what}: {found:?}");
        }
        let behind_attribute = ModelText::clean("a.c").replace("pub module", "#[doc = \"x\"]\npub module");
        assert!(SpiceNoticeRules::violations(&[SpiceSource::new("passive.msl", &behind_attribute)], &notice, NGSPICE_LICENCE).is_empty(), "an attribute between the description and the module is skipped");
    }

    #[test]
    fn a_file_the_notice_does_not_list_is_refused_in_the_header_and_in_the_sentence() {
        let notice = NoticeText::listing(&["a.c"]);
        let found = SpiceNoticeRules::violations(&[SpiceSource::new("passive.msl", &ModelText::clean("b.c"))], &notice, NGSPICE_LICENCE);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.iter().all(|line| line.contains("`b.c`") && line.contains("does not list")), "{found:?}");
        let several = SpiceNoticeRules::violations(&[SpiceSource::new("passive.msl", &ModelText::clean("a.c, b.c"))], &notice, NGSPICE_LICENCE);
        assert_eq!(several.len(), 2, "each file is checked: {several:?}");
    }

    #[test]
    fn a_namespace_file_needs_no_header_but_a_module_in_it_needs_the_sentence() {
        let notice = NoticeText::listing(&[]);
        assert!(SpiceNoticeRules::violations(&[SpiceSource::new("bipolar/mod.msl", "pub mod bjt;\n")], &notice, NGSPICE_LICENCE).is_empty());
        let found = SpiceNoticeRules::violations(&[SpiceSource::new("mod.msl", "module Stray() {}\n")], &notice, NGSPICE_LICENCE);
        assert_eq!(found.len(), 1, "{found:?}");
    }

    #[test]
    fn the_standard_librarys_spice_namespace_carries_the_notice() {
        let notice = SpiceNoticeRules::notice_of_workspace();
        let found = SpiceNoticeRules::violations(&SpiceSource::of_workspace(), &notice, NGSPICE_LICENCE);
        assert!(found.is_empty(), "{found:#?}");
    }
}

mod map {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use piperine_repository_guards::SourceTree;

    /// The feature's directory: the tools, the rendered map and the design.
    struct SpiceFeature;

    impl SpiceFeature {
        /// `.specs/features/spice-models`.
        fn directory() -> PathBuf {
            SourceTree::workspace_root().join(".specs/features/spice-models")
        }

        /// The text of `models/parameters.tsv`.
        fn parameters() -> String {
            std::fs::read_to_string(SpiceFeature::directory().join("models/parameters.tsv")).expect("models/parameters.tsv")
        }
    }

    /// One row of `models/parameters.tsv`.
    struct ParameterRow {
        device: String,
        table: String,
        name: String,
        msl_name: String,
        exclusion: String,
    }

    impl ParameterRow {
        /// The rows of the file, without its heading.
        fn all() -> Vec<ParameterRow> {
            let text = SpiceFeature::parameters();
            let mut lines = text.lines();
            assert_eq!(lines.next(), Some("device\ttable\tngspice name\tMSL name\ttype\texclusion"), "the heading of the file");
            lines
                .map(|line| {
                    let cells: Vec<&str> = line.split('\t').collect();
                    assert_eq!(cells.len(), 6, "six cells in `{line}`");
                    ParameterRow { device: cells[0].into(), table: cells[1].into(), name: cells[2].into(), msl_name: cells[3].into(), exclusion: cells[5].into() }
                })
                .collect()
        }
    }

    /// The rendering of the map from a checkout of ngspice, in a directory of its own.
    struct Rendering;

    impl Rendering {
        /// Extracts the inventory of `source` and renders the map into `output`.
        fn render(source: &Path, output: &Path) {
            let tools = SpiceFeature::directory().join("tools");
            let inventory = output.join("inventory.json");
            let extracted = Command::new("python3").arg(tools.join("extract.py")).arg(source).arg(&inventory).output().expect("python3 is installed: the map check never skips");
            assert!(extracted.status.success(), "extract.py exits 0: {}", String::from_utf8_lossy(&extracted.stderr));
            let rendered = Command::new("python3").arg(tools.join("render.py")).arg(&inventory).arg(output.join("models")).output().expect("python3 is installed");
            assert!(rendered.status.success(), "render.py exits 0: {}", String::from_utf8_lossy(&rendered.stderr));
        }

        /// The files of a directory by name, with their bytes.
        fn files(directory: &Path) -> BTreeMap<String, Vec<u8>> {
            std::fs::read_dir(directory)
                .unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
                .map(|entry| entry.expect("a directory entry").path())
                .filter(|path| path.is_file())
                .map(|path| (path.file_name().expect("a name").to_string_lossy().into_owned(), std::fs::read(&path).expect("a readable file")))
                .collect()
        }
    }

    /// The `Id` of each row of the table of design section 3.9.
    struct ClosedList;

    impl ClosedList {
        /// The ids in the order of the table.
        fn ids() -> Vec<String> {
            let design = std::fs::read_to_string(SpiceFeature::directory().join("design.md")).expect("design.md");
            let section = design.split("### 3.9 ").nth(1).expect("section 3.9").split("\n---").next().expect("the section ends");
            section.lines().filter(|line| line.starts_with("| `")).filter_map(|line| line.split('|').nth(1)).map(|cell| cell.trim().trim_matches('`').to_string()).collect()
        }
    }

    /// What `models/<family>.md` says about each device: the settable counts of its tables.
    struct MapCounts;

    impl MapCounts {
        /// `(device, table)` to the count a heading states: `**Instance parameters: 13 settable.**`, `**Table `X`: 5 settable.**`.
        fn all() -> BTreeMap<(String, String), usize> {
            let mut counts = BTreeMap::new();
            let directory = SpiceFeature::directory().join("models");
            for (name, bytes) in Rendering::files(&directory) {
                if !name.ends_with(".md") || name.starts_with('_') || name == "excluded.md" {
                    continue;
                }
                let text = String::from_utf8(bytes).expect("UTF-8");
                let mut device = String::new();
                for line in text.lines() {
                    if let Some(rest) = line.strip_prefix("## `") {
                        device = rest.split('`').next().expect("a device name").to_string();
                    }
                    if let Some((table, count)) = MapCounts::heading(line) {
                        counts.insert((device.clone(), table), count);
                    }
                }
            }
            counts
        }

        /// The table and the count of a heading line, if it is one.
        fn heading(line: &str) -> Option<(String, usize)> {
            let inside = line.strip_prefix("**")?;
            let (table, rest) = if let Some(rest) = inside.strip_prefix("Instance parameters: ") {
                ("instance".to_string(), rest)
            } else if let Some(rest) = inside.strip_prefix("Model parameters: ") {
                ("model".to_string(), rest)
            } else {
                let rest = inside.strip_prefix("Table `")?;
                let (name, rest) = rest.split_once("`: ")?;
                (name.to_string(), rest)
            };
            let count = rest.split_whitespace().next()?.parse().ok()?;
            Some((table, count))
        }
    }

    #[test]
    fn a_fresh_rendering_is_byte_identical() {
        let Some(source) = std::env::var_os("NGSPICE_SOURCE") else {
            eprintln!("SKIP spice::map::a_fresh_rendering_is_byte_identical: NGSPICE_SOURCE names no ngspice-47 checkout, so nothing was rendered and nothing was compared");
            return;
        };
        let output = tempfile::tempdir().expect("a scratch directory");
        Rendering::render(Path::new(&source), output.path());
        let fresh = Rendering::files(&output.path().join("models"));
        let committed = Rendering::files(&SpiceFeature::directory().join("models"));
        assert_eq!(fresh.keys().collect::<Vec<_>>(), committed.keys().collect::<Vec<_>>(), "the rendering and the committed map hold the same files");
        for (name, bytes) in fresh {
            assert!(committed[&name] == bytes, "models/{name} differs from a fresh rendering");
        }
    }

    #[test]
    fn the_extractor_reads_the_files_in_a_fixed_order() {
        let extract = std::fs::read_to_string(SpiceFeature::directory().join("tools/extract.py")).expect("extract.py");
        assert!(extract.contains("sorted(fns)") && extract.contains("dirnames.sort()"), "the files are read in sorted order, so the rendering does not depend on the file system");
    }

    #[test]
    fn parameters_has_one_row_per_settable_parameter_of_the_in_scope_devices() {
        let rows = ParameterRow::all();
        assert_eq!(rows.len(), 11034, "762 instance and 10,272 model parameters: the 757 instance ones of ngspice's input tables and the `off` of the MESFETs and `m` of `mes` its setters set, and the 10,270 model ones and `rel`, `abs` of `ltra`, which its table marks output-only and its setter sets");
        assert_eq!(rows.iter().filter(|row| row.table == "instance").count(), 762);
        let devices: BTreeSet<&str> = rows.iter().map(|row| row.device.as_str()).collect();
        assert_eq!(devices.len(), 51, "51 directories, one of which also holds the mutual inductor");
        assert!(rows.iter().any(|row| row.device == "ind" && row.table == "MUTpTable"), "the mutual inductor is the 52nd device");
        let mut counted: BTreeMap<(String, String), usize> = BTreeMap::new();
        for row in &rows {
            *counted.entry((row.device.clone(), row.table.clone())).or_default() += 1;
        }
        let stated = MapCounts::all();
        for (key, count) in &counted {
            assert_eq!(stated.get(key), Some(count), "the map says {:?} settable for {key:?}", stated.get(key));
        }
        for (key, count) in stated.iter().filter(|(_, count)| **count > 0) {
            assert_eq!(counted.get(key), Some(count), "the file holds the rows the map states for {key:?}");
        }
    }

    #[test]
    fn every_row_is_a_param_or_a_row_of_the_closed_list_and_never_neither() {
        let ids = ClosedList::ids();
        assert_eq!(ids.len(), 20, "the closed list of design section 3.9: {ids:?}");
        let rows = ParameterRow::all();
        let mut used = BTreeSet::new();
        for row in &rows {
            let which = format!("{} {} `{}`", row.device, row.table, row.name);
            assert!(row.msl_name.is_empty() != row.exclusion.is_empty(), "{which} has an MSL name or an exclusion, and not both and not neither");
            if !row.exclusion.is_empty() {
                assert!(ids.contains(&row.exclusion), "{which} names `{}`, which is no row of the closed list", row.exclusion);
                used.insert(row.exclusion.clone());
            }
        }
        let unused: Vec<&String> = ids.iter().filter(|id| !used.contains(*id)).collect();
        assert_eq!(unused, ["sens", "model-keyword"], "the extractor drops `sens_*` and the type keywords before the count, so no row carries these two");
    }
}

mod interface {
    //! The interface page of a family (design §14): `interface/<family>.md` holds a row for each param of each module the
    //! family's namespace delivers. The rule reads text only: the `.msl` files of `std/spice/<family>/` and the page.

    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use piperine_repository_guards::{SourceTree, SpiceSource};

    /// A module and its params, read from the text of a family's files.
    #[derive(Debug, PartialEq)]
    struct ModuleText {
        name: String,
        params: Vec<String>,
    }

    impl ModuleText {
        /// The modules a family's file declares: `module Name(...) {` and, inside its braces, each line `name: Type`.
        fn of(text: &str) -> Vec<ModuleText> {
            let mut modules = Vec::new();
            let mut open: Option<(ModuleText, i32)> = None;
            for line in text.lines() {
                let trimmed = line.trim();
                if let Some((module, depth)) = open.as_mut() {
                    if *depth == 1 {
                        if let Some((name, _)) = trimmed.split_once(':').filter(|(name, _)| !name.is_empty() && name.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '_') && !name.starts_with("//")) {
                            module.params.push(name.to_string());
                        }
                    }
                    *depth += trimmed.matches('{').count() as i32 - trimmed.matches('}').count() as i32;
                    if *depth <= 0 {
                        modules.extend(open.take().map(|(module, _)| module));
                    }
                } else if let Some(name) = ModuleText::declared(trimmed) {
                    let depth = trimmed.matches('{').count() as i32 - trimmed.matches('}').count() as i32;
                    let mut module = ModuleText { name, params: Vec::new() };
                    if depth == 0 && trimmed.contains('{') {
                        module.params = ModuleText::inline(trimmed);
                        modules.push(module);
                    } else {
                        open = Some((module, depth));
                    }
                }
            }
            modules
        }

        /// The params of a module written on one line: the `name: Type;` items between its braces.
        fn inline(line: &str) -> Vec<String> {
            let body = line.split_once('{').map(|(_, rest)| rest.trim_end_matches('}')).unwrap_or_default();
            body.split(';').filter_map(|item| item.split_once(':')).map(|(name, _)| name.trim().to_string()).filter(|name| !name.is_empty()).collect()
        }

        /// The name in a line `pub module Name(` or `module Name(`.
        fn declared(line: &str) -> Option<String> {
            let rest = line.strip_prefix("pub ").unwrap_or(line).strip_prefix("module ")?;
            Some(rest.split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '_')).next()?.to_string())
        }
    }

    /// The rule: a family that delivers a module has a page with a row per param.
    struct InterfaceRule;

    impl InterfaceRule {
        /// The sentences naming each family without a page and each param without a row; `pages` maps a family to its text.
        fn violations(families: &BTreeMap<String, Vec<ModuleText>>, pages: &BTreeMap<String, String>) -> Vec<String> {
            let mut found = Vec::new();
            for (family, modules) in families.iter().filter(|(_, modules)| !modules.is_empty()) {
                let Some(page) = pages.get(family) else {
                    found.push(format!("{family}: no interface page `interface/{family}.md`"));
                    continue;
                };
                for module in modules {
                    for param in module.params.iter().filter(|param| !page.contains(&format!("| `{param}` |"))) {
                        found.push(format!("{family}: the page has no row for `{}::{param}`", module.name));
                    }
                }
            }
            found
        }
    }

    /// The families and pages of the workspace.
    struct Workspace;

    impl Workspace {
        /// The modules of each family of `std/spice/`, a family being the directory below it.
        fn families() -> BTreeMap<String, Vec<ModuleText>> {
            let mut families: BTreeMap<String, Vec<ModuleText>> = BTreeMap::new();
            for source in SpiceSource::of_workspace() {
                if let Some((family, _)) = source.path.split_once('/') {
                    families.entry(family.to_string()).or_default().extend(ModuleText::of(&source.text));
                }
            }
            families
        }

        /// The pages that exist, by family.
        fn pages() -> BTreeMap<String, String> {
            let directory: PathBuf = SourceTree::workspace_root().join(".specs/features/spice-models/interface");
            let Ok(entries) = std::fs::read_dir(directory) else { return BTreeMap::new() };
            entries.flatten().filter_map(|entry| Some((entry.path().file_stem()?.to_string_lossy().into_owned(), std::fs::read_to_string(entry.path()).ok()?))).collect()
        }
    }

    #[test]
    fn a_family_with_a_module_and_no_page_is_refused_naming_the_family() {
        let families = BTreeMap::from([("diode".to_string(), ModuleText::of("pub module Diode(a: Electrical, k: Electrical) {\n    is: f64 = 1e-14;\n}\n"))]);
        let found = InterfaceRule::violations(&families, &BTreeMap::new());
        assert_eq!(found, vec!["diode: no interface page `interface/diode.md`".to_string()]);
    }

    #[test]
    fn a_page_without_a_row_for_a_param_is_refused_naming_the_module_and_the_param() {
        let families = BTreeMap::from([("diode".to_string(), ModuleText::of("/// A diode.\npub module Diode(a: Electrical, k: Electrical) {\n    /// The saturation current.\n    is: f64 = 1e-14;\n    rs: f64 = 0.0;\n}\n"))]);
        let pages = BTreeMap::from([("diode".to_string(), "| Param | Unit |\n| `is` | A |\n".to_string())]);
        assert_eq!(InterfaceRule::violations(&families, &pages), vec!["diode: the page has no row for `Diode::rs`".to_string()]);
        let complete = BTreeMap::from([("diode".to_string(), "| `is` | A |\n| `rs` | ohm |\n".to_string())]);
        assert!(InterfaceRule::violations(&families, &complete).is_empty());
    }

    #[test]
    fn the_params_of_a_module_are_the_lines_of_its_own_level() {
        let modules = ModuleText::of("pub module A(p: Electrical) {\n    x: f64;\n    analog {\n        y: f64;\n    }\n}\nmodule B(p: Electrical) { z: f64; }\n");
        assert_eq!(modules[0], ModuleText { name: "A".into(), params: vec!["x".into()] });
        assert_eq!(modules[1], ModuleText { name: "B".into(), params: vec!["z".into()] });
    }

    #[test]
    fn the_standard_library_as_it_is_has_a_page_for_each_family_with_a_module() {
        let found = InterfaceRule::violations(&Workspace::families(), &Workspace::pages());
        assert!(found.is_empty(), "{found:#?}");
    }
}

mod excluded {
    use std::collections::BTreeSet;

    use piperine_repository_guards::SourceTree;

    /// The names `models/excluded.md` lists as not provided, and the rows of `GAPS.md` that say so.
    struct ExcludedNames;

    impl ExcludedNames {
        /// The devices the page heads with `` ## `name`: `` and the code models of its bold lists `` **`library`** (n): `a`, `b`. ``.
        fn listed(page: &str) -> (Vec<String>, Vec<String>) {
            let devices = page.lines().filter(|line| line.starts_with("## `")).filter_map(|line| line.split('`').nth(1)).map(str::to_string).collect();
            let code_models = page.lines().filter(|line| line.starts_with("**`")).flat_map(ExcludedNames::names_after_count).collect();
            (devices, code_models)
        }

        /// The backticked names after the `(n):` of one library line.
        fn names_after_count(line: &str) -> Vec<String> {
            let list = line.split("):").nth(1).unwrap_or_default();
            list.split('`').skip(1).step_by(2).map(str::to_string).collect()
        }

        /// The names that open a table row of `gaps`: `` | `name` | ``.
        fn rows(gaps: &str) -> BTreeSet<String> {
            gaps.lines().filter_map(|line| line.strip_prefix("| `")).filter_map(|rest| rest.split_once("` |")).map(|(name, _)| name.to_string()).collect()
        }

        /// The names of `listed` that no row of `gaps` carries with the statement that it is not provided.
        fn missing(listed: &[String], gaps: &str) -> Vec<String> {
            let rows = ExcludedNames::rows(gaps);
            let stated: BTreeSet<String> = gaps.lines().filter(|line| line.contains("not provided")).filter_map(|line| line.strip_prefix("| `")).filter_map(|rest| rest.split_once("` |")).map(|(name, _)| name.to_string()).collect();
            listed.iter().filter(|name| !rows.contains(*name) || !stated.contains(*name)).cloned().collect()
        }
    }

    #[test]
    fn a_name_without_a_row_that_says_not_provided_is_found() {
        let page = "## `numd`: a\n\n**`analog`** (2): `gain`, `limit`.\n\n**`table`** (1): `table2d`.\n";
        let (devices, code_models) = ExcludedNames::listed(page);
        assert_eq!((devices.as_slice(), code_models.as_slice()), (&["numd".to_string()][..], &["gain".to_string(), "limit".to_string(), "table2d".to_string()][..]));
        let gaps = "| `numd` | device | x; not provided (D6) | none |\n| `gain` | code model | not provided (D7) |\n| `limit` | code model | provided in part |\n";
        assert_eq!(ExcludedNames::missing(&code_models, gaps), vec!["limit".to_string(), "table2d".to_string()]);
    }

    #[test]
    fn every_excluded_device_and_code_model_is_a_row_of_the_gaps_file_that_says_not_provided() {
        // SPM-04: the six devices and the 81 code models are listed by name, each as not provided
        let page = std::fs::read_to_string(SourceTree::workspace_root().join(".specs/features/spice-models/models/excluded.md")).expect("models/excluded.md");
        let gaps = std::fs::read_to_string(SourceTree::workspace_root().join("GAPS.md")).expect("GAPS.md");
        let (devices, code_models) = ExcludedNames::listed(&page);
        assert_eq!(devices.len(), 6, "the six excluded devices: {devices:?}");
        assert_eq!(code_models.len(), 81, "the 81 code models of the seven libraries");
        assert_eq!(code_models.iter().collect::<BTreeSet<_>>().len(), 81, "no name twice");
        let listed: Vec<String> = devices.into_iter().chain(code_models).collect();
        assert_eq!(ExcludedNames::missing(&listed, &gaps), Vec::<String>::new(), "a row of GAPS.md says `not provided` for each name");
    }
}

mod variants {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    use piperine_repository_guards::SourceTree;

    /// The generator of the terminal-list modules of the SOI and HiSIM_HV devices: `tools/variants.py` of the feature
    /// `spice-models`, which writes each public module's param block from its private `<Device>Device` module.
    struct VariantsTool;

    impl VariantsTool {
        /// The library's `std/spice` directory.
        fn library() -> PathBuf {
            SourceTree::workspace_root().join("crates/piperine-language/std/spice")
        }

        /// The run of `variants.py --check` over the `std/spice` directory `library`.
        fn check(library: &Path) -> Output {
            let tool = SourceTree::workspace_root().join(".specs/features/spice-models/tools/variants.py");
            Command::new("python3").arg("-I").arg(tool).arg("--check").env("VARIANTS_STD", library).output().expect("python3 is installed: the variants check never skips")
        }

        /// A copy of `relative` (a path below `std/spice`) in `directory`, with the last line of its text that holds
        /// `from` changed to hold `to`: a hand edit of a generated module.
        fn edited_copy(directory: &Path, relative: &str, from: &str, to: &str) {
            let text = std::fs::read_to_string(VariantsTool::library().join(relative)).expect("the device file");
            let at = text.rfind(from).expect("the text to edit is in the file");
            let edited = format!("{}{}{}", &text[..at], to, &text[at + from.len()..]);
            let target = directory.join(relative);
            std::fs::create_dir_all(target.parent().expect("a file below std/spice")).expect("the copy's directory");
            std::fs::write(target, edited).expect("the edited copy");
        }
    }

    #[test]
    fn a_hand_edit_of_a_generated_terminal_list_module_is_refused() {
        let copy = tempfile::tempdir().expect("a scratch directory");
        VariantsTool::edited_copy(copy.path(), "soi/bsim3_soi_pd.msl", "    tox: f64", "    tox_hand_edited: f64");
        let output = VariantsTool::check(copy.path());
        assert!(!output.status.success(), "variants.py --check refuses the edited copy");
        assert!(String::from_utf8_lossy(&output.stdout).contains("soi/bsim3_soi_pd.msl"), "it names the file: {}", String::from_utf8_lossy(&output.stdout));
    }

    #[test]
    fn every_generated_terminal_list_module_of_the_library_is_as_the_generator_writes_it() {
        let output = VariantsTool::check(&VariantsTool::library());
        assert!(output.status.success(), "variants.py --check: {}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    }
}

mod interface_tool {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    use piperine_repository_guards::SourceTree;

    /// The writer of the interface pages: `tools/interface.py` of the feature `spice-models`. Its `--check` compares each page
    /// it writes with what it writes, and each row of the page with the param of the module.
    struct InterfaceTool;

    impl InterfaceTool {
        /// The directory of the feature.
        fn feature() -> PathBuf {
            SourceTree::workspace_root().join(".specs/features/spice-models")
        }

        /// The run of `interface.py --check` over the pages of the directory `pages`.
        fn check(pages: &Path) -> Output {
            let tool = InterfaceTool::feature().join("tools/interface.py");
            Command::new("python3").arg("-I").arg(tool).arg("--check").env("INTERFACE_PAGES", pages).output().expect("python3 is installed: the interface check never skips")
        }

        /// A copy of the pages in `directory`, with the first `from` of `page` changed to `to`: a hand edit of a page.
        fn edited_copy(directory: &Path, page: &str, from: &str, to: &str) {
            for entry in std::fs::read_dir(InterfaceTool::feature().join("interface")).expect("the pages' directory") {
                let path = entry.expect("a page").path();
                std::fs::copy(&path, directory.join(path.file_name().expect("a page has a name"))).expect("the page's copy");
            }
            let target = directory.join(page);
            let text = std::fs::read_to_string(&target).expect("the page");
            assert!(text.contains(from), "the text to edit is in {page}");
            std::fs::write(target, text.replacen(from, to, 1)).expect("the edited page");
        }
    }

    #[test]
    fn a_hand_edit_of_an_interface_page_is_refused() {
        let copy = tempfile::tempdir().expect("a scratch directory");
        InterfaceTool::edited_copy(copy.path(), "jfet.md", "`f64 = 27.0`", "`f64 = 25.0`");
        let output = InterfaceTool::check(copy.path());
        let said = String::from_utf8_lossy(&output.stdout);
        assert!(!output.status.success(), "interface.py --check refuses the edited copy");
        assert!(said.contains("the page is not what `tools/interface.py jfet` writes"), "it names the page: {said}");
        assert!(said.contains("in the module"), "it names the row that is not the module's param: {said}");
    }

    #[test]
    fn every_interface_page_is_as_the_tool_writes_it_and_states_the_params_of_its_modules() {
        let output = InterfaceTool::check(&InterfaceTool::feature().join("interface"));
        assert!(output.status.success(), "interface.py --check: {}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    }
}
