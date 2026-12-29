//! What the documents say of gradients once the feature is delivered: no row of `GAPS.md` and no owner of its codes is left,
//! and the ABI says how a last-accepted term is differentiated.

use piperine_repository_guards::SourceTree;

/// A document of the repository as the gradient guards read it.
struct GradientDocument(String);

impl GradientDocument {
    /// The file `path`, relative to the workspace root.
    fn read(path: &str) -> GradientDocument {
        let file = SourceTree::workspace_root().join(path);
        GradientDocument(std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display())))
    }

    /// The table rows that are a row `| <id> |` of one of `ids`, or that name one of `words`.
    fn rows_of<'d>(&'d self, ids: &[&str], words: &[&str]) -> Vec<&'d str> {
        let opens = |line: &str| ids.iter().any(|id| line.starts_with(&format!("| {id} |")));
        self.0.lines().filter(|line| line.starts_with('|') && (opens(line) || words.iter().any(|word| line.contains(word)))).collect()
    }

    /// The text from the paragraph that starts with `opening` to the next one that starts in bold.
    fn section(&self, opening: &str) -> String {
        let Some(at) = self.0.find(opening) else { return String::new() };
        let rest = &self.0[at + opening.len()..];
        rest.split("\n**").next().unwrap_or(rest).split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

#[test]
fn gaps_lists_no_gradient_row() {
    // H8 and H21 are closed, and the three codes are raised, so no row owns them
    let gaps = GradientDocument::read("GAPS.md");
    assert_eq!(gaps.rows_of(&["H8", "H21"], &["method = \"gradient\""]), Vec::<&str>::new(), "the rows of the gradients are gone");
    let owners = GradientDocument::read("crates/piperine-language/tests/support/code_owners.tsv");
    let owned: Vec<&str> = owners.0.lines().filter(|line| ["E0807", "E0808", "E0809"].iter().any(|code| line.starts_with(code))).collect();
    assert_eq!(owned, Vec::<&str>::new(), "a source raises each of the three codes");
}

#[test]
fn the_abi_says_how_a_last_accepted_term_is_differentiated() {
    // the sensitivity of the term is that of its value at the previous accepted solution
    let tables = GradientDocument::read("docs/abi/part_ii_tables.md");
    let section = tables.section("**6.1.2 Last-accepted terms.**");
    for said in ["Along a trajectory", "sensitivity of the value it keeps", "previous accepted solution"] {
        assert!(section.contains(said), "ABI §6.1.2 says \"{said}\": {section}");
    }
}
