//! The documentation guards: every type, trait, function and method of product code carries a
//! doc comment, and every crate root denies missing docs. Ratchets over `allowances/<crate>/<guard>.tsv`.

mod batches;
mod gradients;
mod spice;

use piperine_repository_guards::{AbiCiteRules, AbiSections, CitingFile, DocumentationRules, ItemScan, SectionMap, SourceTree};

#[test]
fn every_item_is_documented() {
    let scan = ItemScan::of(&SourceTree::of_workspace());
    DocumentationRules::undocumented_items(&scan).judge("undocumented_items").assert_clean("undocumented_items");
}

#[test]
fn every_crate_denies_missing_docs() {
    let tree = SourceTree::of_workspace();
    let scan = ItemScan::of(&tree);
    DocumentationRules::crates_without_the_deny(&tree, &scan).judge("missing_docs_deny").assert_clean("missing_docs_deny");
}

#[test]
fn no_feature_or_task_id_in_a_doc_comment() {
    let tree = SourceTree::of_workspace();
    DocumentationRules::feature_or_task_ids_in_doc_comments(&tree).judge("requirement_tags").assert_clean("requirement_tags");
}

/// The specification of the device ABI, `docs/abi/`, read as (file name, text) pairs so a violating tree can be tested.
struct AbiSpecification {
    files: Vec<(String, String)>,
}

impl AbiSpecification {
    /// Reads every Markdown file under `docs/abi/`.
    fn read() -> AbiSpecification {
        let directory = SourceTree::workspace_root().join("docs/abi");
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&directory).expect("docs/abi exists").flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".md") {
                files.push((name, std::fs::read_to_string(entry.path()).expect("read a file of docs/abi")));
            }
        }
        files.sort();
        AbiSpecification { files }
    }

    /// A specification over given files.
    fn of(files: &[(&str, &str)]) -> AbiSpecification {
        AbiSpecification { files: files.iter().map(|(name, text)| (name.to_string(), text.to_string())).collect() }
    }

    /// The text of one file, empty when it is absent.
    fn text(&self, name: &str) -> &str {
        self.files.iter().find(|(file, _)| file == name).map(|(_, text)| text.as_str()).unwrap_or("")
    }

    /// The files other than the index that the index does not link.
    fn files_missing_from_the_index(&self) -> Vec<String> {
        let index = self.text("index.md");
        self.files.iter().map(|(name, _)| name.clone()).filter(|name| name != "index.md" && !index.contains(name.as_str())).collect()
    }

    /// The GitHub-style anchor of a heading line: lower case, punctuation dropped, spaces as hyphens.
    fn anchor(heading: &str) -> String {
        heading.trim_start_matches('#').trim().to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-' || *c == '_').collect::<String>().replace(' ', "-")
    }

    /// Whether a Markdown text has a heading with the anchor.
    fn has_anchor(text: &str, anchor: &str) -> bool {
        AbiSpecification::heading_lines(text).iter().any(|line| AbiSpecification::anchor(line) == anchor)
    }

    /// The targets of every inline link `](target)` of a text.
    fn link_targets(text: &str) -> Vec<String> {
        text.split("](").skip(1).filter_map(|rest| rest.split(')').next()).map(str::to_string).collect()
    }

    /// The links that do not resolve: a file that does not exist, or an anchor no heading of the file gives.
    fn broken_links(&self) -> Vec<String> {
        let root = SourceTree::workspace_root().join("docs/abi");
        let mut broken = Vec::new();
        for (name, text) in &self.files {
            for target in AbiSpecification::link_targets(text).into_iter().filter(|target| !target.contains("://") && !target.starts_with("mailto:")) {
                let (path, anchor) = target.split_once('#').map_or((target.as_str(), None), |(path, anchor)| (path, Some(anchor)));
                let own = path.is_empty();
                let content = if own { Some(text.clone()) } else { self.files.iter().find(|(file, _)| file == path).map(|(_, text)| text.clone()).or_else(|| std::fs::read_to_string(root.join(path)).ok()) };
                let resolved = content.is_some_and(|content| anchor.is_none_or(|anchor| !path.ends_with(".md") && !own || AbiSpecification::has_anchor(&content, anchor)));
                if !resolved {
                    broken.push(format!("{name}: {target}"));
                }
            }
        }
        broken
    }

    /// The text of a page without its tags and with its entities decoded.
    fn visible_text(page: &str) -> String {
        let mut text = String::new();
        let mut inside_tag = false;
        for character in page.chars() {
            match character {
                '<' => inside_tag = true,
                '>' => inside_tag = false,
                _ if !inside_tag => text.push(character),
                _ => {}
            }
        }
        text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#x27;", "'").replace("&amp;", "&")
    }

    /// The heading lines of a Markdown text, outside its fenced code.
    fn heading_lines(content: &str) -> Vec<String> {
        let mut inside_fence = false;
        let mut headings = Vec::new();
        for line in content.lines() {
            if line.starts_with("```") {
                inside_fence = !inside_fence;
            } else if !inside_fence && line.starts_with('#') {
                headings.push(line.to_string());
            }
        }
        headings
    }

    /// The headings of the files that the page does not hold: each heading line, without its marks, appears in the page's text.
    fn headings_missing_from(&self, page: &str) -> Vec<String> {
        let text = AbiSpecification::visible_text(page);
        let flat = |heading: &str| heading.trim_start_matches('#').trim().replace(['`', '*'], "");
        self.files
            .iter()
            .flat_map(|(name, content)| AbiSpecification::heading_lines(content).into_iter().map(move |line| (name, flat(&line))))
            .filter(|(_, heading)| !text.contains(heading.as_str()))
            .map(|(name, heading)| format!("{name}: {heading}"))
            .collect()
    }

    /// The files that write the retired spelling `analysis(Static)` of the equilibrium query.
    fn files_writing_the_retired_static_spelling(&self) -> Vec<String> {
        self.files.iter().filter(|(_, text)| text.contains("analysis(Static)")).map(|(name, _)| name.clone()).collect()
    }

    /// Whether any file spells the equilibrium query as `is_static()`.
    fn writes_is_static(&self) -> bool {
        self.files.iter().any(|(_, text)| text.contains("is_static()"))
    }

    /// The tables of the `Shape` listing of part I: the fields of type `List<...>`.
    fn shape_tables(&self) -> Vec<String> {
        let Some(listing) = self.text("part_i_packaging.md").split("pub struct Shape {").nth(1).and_then(|rest| rest.split("\n}").next()) else { return Vec::new() };
        listing.lines().filter_map(|line| line.trim().strip_prefix("pub ")).filter(|line| line.contains("List<")).filter_map(|line| line.split(':').next()).map(str::to_string).collect()
    }

    /// The tables of the shape that have no contract row (`| `table` | sentence |`) in part I.
    fn tables_without_a_contract(&self) -> Vec<String> {
        let part = self.text("part_i_packaging.md");
        self.shape_tables().into_iter().filter(|table| !part.lines().any(|line| line.starts_with(&format!("| `{table}` |")))).collect()
    }
}

#[test]
fn every_file_of_the_abi_specification_is_in_its_index() {
    assert_eq!(AbiSpecification::read().files_missing_from_the_index(), Vec::<String>::new(), "docs/abi/index.md links every file of the specification");
    let violating = AbiSpecification::of(&[("index.md", "[a](a.md)"), ("a.md", ""), ("b.md", "")]);
    assert_eq!(violating.files_missing_from_the_index(), ["b.md".to_string()]);
    assert!(AbiSpecification::of(&[("index.md", "[a](a.md#x)"), ("a.md", "")]).files_missing_from_the_index().is_empty());
}

#[test]
fn every_link_of_the_abi_specification_resolves() {
    assert_eq!(AbiSpecification::read().broken_links(), Vec::<String>::new(), "every internal link and every link into docs/spec resolves");
    let violating = AbiSpecification::of(&[("index.md", "[a](a.md#missing) [b](nowhere.md) [c](#top) [d](../spec/index.md)"), ("a.md", "# Present\n")]);
    assert_eq!(violating.broken_links(), ["index.md: a.md#missing".to_string(), "index.md: nowhere.md".to_string(), "index.md: #top".to_string()]);
    assert!(AbiSpecification::of(&[("index.md", "[a](a.md#present) [c](#top) [d](../spec/index.md#0-concepts)\n# Top\n"), ("a.md", "# Present\n")]).broken_links().is_empty());
}

#[test]
fn every_table_of_a_shape_has_its_contract() {
    assert_eq!(AbiSpecification::read().tables_without_a_contract(), Vec::<String>::new(), "each table of the Shape listing has a contract row in part I");
    let listing = "pub struct Shape {\n    pub size: u32,\n    pub terms: List<Term>,\n    pub limits: List<Limit>,\n}\n";
    let violating = AbiSpecification::of(&[("part_i_packaging.md", &format!("```rust\n{listing}\n```\n| `terms` | Add the value. |\n"))]);
    assert_eq!(violating.tables_without_a_contract(), ["limits".to_string()]);
    assert!(AbiSpecification::of(&[("part_i_packaging.md", "no listing yet")]).tables_without_a_contract().is_empty());
}

#[test]
fn the_abi_specification_builds_to_one_page() {
    let output = std::env::temp_dir().join("piperine-abi-specification-page.html");
    let _ = std::fs::remove_file(&output);
    let root = SourceTree::workspace_root();
    let status = std::process::Command::new("python3").arg("docs/abi/build.py").arg(&output).current_dir(&root).status().expect("python3 is installed: the specification check never skips");
    assert!(status.success(), "python3 docs/abi/build.py <output> exits 0");
    let page = std::fs::read_to_string(&output).expect("build.py wrote the page");
    assert_eq!(AbiSpecification::read().headings_missing_from(&page), Vec::<String>::new(), "the page holds every heading of every file of the index");
    let ignored = std::process::Command::new("git").args(["check-ignore", "-q", "docs/abi/index.html"]).current_dir(&root).status().expect("git is installed");
    assert!(ignored.success(), "git ignores the built page docs/abi/index.html");
    let violating = AbiSpecification::of(&[("a.md", "# Title\n## `Code` section\n")]);
    assert_eq!(violating.headings_missing_from("<h1>Title</h1>"), ["a.md: Code section".to_string()]);
    assert!(violating.headings_missing_from("<h1>Title</h1><h2><code>Code</code> section</h2>").is_empty());
}

#[test]
fn the_specification_site_lists_the_abi() {
    let site = std::fs::read_to_string(SourceTree::workspace_root().join("mkdocs-spec.yml")).expect("read mkdocs-spec.yml");
    assert!(site.contains("Device ABI:"), "mkdocs-spec.yml has a \"Device ABI\" section");
    let unlisted: Vec<String> = AbiSpecification::read().files.iter().map(|(name, _)| name.clone()).filter(|name| !site.contains(&format!("abi/{name}"))).collect();
    assert_eq!(unlisted, Vec::<String>::new(), "mkdocs-spec.yml lists every file of docs/abi");
}

#[test]
fn no_file_cites_the_retired_abi_document() {
    let files = CitingFile::of_workspace();
    AbiCiteRules::retired_document_cites(&files).judge("no_file_cites_the_retired_abi_document").assert_clean("no_file_cites_the_retired_abi_document");
    let name = AbiCiteRules::retired_document_name();
    let violating = [CitingFile::new("demo", &format!("// {name} §3 and again {name} R5"))];
    assert_eq!(AbiCiteRules::retired_document_cites(&violating).count(), 2);
}

#[test]
fn every_cited_abi_section_exists() {
    let files = CitingFile::of_workspace();
    AbiCiteRules::unresolved_cites(&files, &AbiSections::of_workspace()).judge("every_cited_abi_section_exists").assert_clean("every_cited_abi_section_exists");
    let sections = AbiSections::of_files(&[("part.md".to_string(), "## 8. Entry points\n".to_string())]);
    let violating = [CitingFile::new("demo", "// ABI §8 holds, ABI §42.1 does not")];
    assert_eq!(AbiCiteRules::unresolved_cites(&violating, &sections).count(), 1);
}

#[test]
fn the_section_map_names_a_place_for_every_section_of_the_retired_document() {
    let map = SectionMap::of_workspace();
    assert_eq!(map.faults(&AbiSections::of_workspace()), Vec::<String>::new(), "every target exists and every gone says why");
    let retired = std::fs::read_to_string(SourceTree::workspace_root().join(".specs/features/device-abi/abi.md")).expect("the retired document, or its pointer");
    assert_eq!(map.headings_without_a_row(&retired), Vec::<String>::new(), "every heading of the retired document has a row");
}

#[test]
fn text02_ac1_feature_merges_docs_abi_state_cd_112() {
    let specification = AbiSpecification::read();
    assert_eq!(specification.files_writing_the_retired_static_spelling(), Vec::<String>::new(), "docs/abi writes is_static(), never analysis(Static)");
    assert!(specification.writes_is_static(), "docs/abi names the equilibrium query is_static()");
    let violating = AbiSpecification::of(&[("a.md", "read analysis(Static) here"), ("b.md", "read is_static() here")]);
    assert_eq!(violating.files_writing_the_retired_static_spelling(), ["a.md".to_string()]);
    assert!(violating.writes_is_static());
    assert!(!AbiSpecification::of(&[("a.md", "nothing")]).writes_is_static());
}
