//! What the documents say of the batches: the run keys, the ledger of gaps and the decision log. Lane I.

use piperine_repository_guards::SourceTree;

/// One document of the repository, read as text.
struct Document(String);

impl Document {
    /// The file `path`, relative to the workspace root.
    fn read(path: &str) -> Document {
        let file = SourceTree::workspace_root().join(path);
        Document(std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display())))
    }

    /// The lines that are rows of a table and name the run key `key` as one: "the run key is `key`".
    fn run_key_rows(&self, key: &str) -> Vec<&str> {
        let named = format!("the run key is `{key}`");
        self.0.lines().filter(|line| line.starts_with('|') && line.contains(&named)).collect()
    }
}

#[test]
fn smo16_ac3_appendix_c_lists_the_five_run_keys() {
    // one row for each key, in the one place run keys are listed
    let appendix = Document::read("docs/spec/appendix_c_implementation.md");
    for key in ["sweeps", "mc", "vary", "optimize", "jobs"] {
        assert_eq!(appendix.run_key_rows(key).len(), 1, "Appendix C has one row for the run key `{key}`");
    }
    // Part VIII says what the loops are and cites that list
    let host = Document::read("docs/spec/part_viii_host.md");
    assert!(host.0.lines().any(|line| line.starts_with('|') && line.contains("the loops over runs") && line.contains("Appendix C.2.1")), "the table of session options cites the list");
    assert!(host.0.contains("project.monte_carlo(") && host.0.contains("project.optimize("), "the sketches are the calls of the host");
}
