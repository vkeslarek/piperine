//! The structural guards over the tracking files the repository keeps next to its sources:
//! the buck's README names the commands that run it, `ROADMAP.md` is forward-looking, `GAPS.md` lists exactly the error codes no source raises, no row a closed feature owned and an owner for each it left out, and
//! the `generics` feature's `checks.md` gathers every check of its task files once. The tests that
//! pinned a sentence a closed feature left in a repository record left with code-clarity.

use piperine_repository_guards::SourceTree;

/// Reads the files of the repository the guards below judge.
struct RepositoryRecords;

impl RepositoryRecords {
    /// The text of a file of the repository, by path from its root.
    fn read(path: &str) -> String {
        std::fs::read_to_string(SourceTree::workspace_root().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
    }
}

#[test]
fn the_buck_readme_says_how_to_run_it() {
    // CLI-20 AC 5 and long-run LR-18: `examples/buck/README.md` gives the command lines that run the
    // buck: `piperine run startup`, `piperine test`, and the whole start on a fine grid from flags.
    // Its prose is not pinned: the sentence and absence checks left with code-clarity T10.
    let readme = RepositoryRecords::read("examples/buck/README.md");
    for command in ["piperine run startup", "piperine test", "--print-step 1e-8 --csv", "--plot"] {
        assert!(readme.contains(command), "the README gives the command line `{command}`");
    }
}

#[test]
fn the_buck_readme_says_when_to_run_the_buck_on_demand() {
    // integrated-tests IT-13 AC 1: the "On demand" block holds the four `cargo test` lines of every
    // registered target, says that `cargo test` skips them, when they run, and how to only compile them
    let readme = RepositoryRecords::read("examples/buck/README.md");
    let block = &readme[readme.find("## On demand").expect("the README has an \"On demand\" block")..];
    for line in [
        "cargo test -p piperine-parity --test buck_whole --test buck_dpwm --test buck_control --test buck_boundary --test buck_power --test buck_supervisor --test buck_closed_loop",
        "cargo test -p piperine-api --test buck_long",
        "cargo test -p piperine-cli --test buck --test book_buck",
        "cargo test -p piperine --test buck_scenarios --test book_buck",
    ] {
        assert!(block.contains(line), "the block holds `{line}`");
    }
    for held in ["`cargo test` skips", "once at a feature's close", "examples/buck/**", "--no-run", "cargo test -p piperine --test integrated"] {
        assert!(block.contains(held), "the block says `{held}`");
    }
}

#[test]
fn the_roadmap_is_forward_looking() {
    // ROADMAP.md rewrite (user, 2026-11-21: "limpar ... coloca certinho, tabelado, o que tem no pool de
    // desenvolvimento"), rearranged by the user on 2026-12-29: the roadmap lists only what is in flight or
    // waits, in tables, and carries no delivery history (that lives in STATE.md). Order: written first,
    // then approved, then not yet approved, numbered through; the ideas and specifications after them
    let roadmap = RepositoryRecords::read("ROADMAP.md");
    for section in [
        "## North star",
        "## Order of work",
        "### 1. Written: merge, verify, close",
        "### 2. Approved: build",
        "### 3. Not approved yet, in the order the Volterine editor needs them",
        "### v0.6: what the Volterine editor waits for",
        "## Decisions waiting for the user",
    ] {
        assert!(roadmap.lines().any(|line| line == section), "ROADMAP.md has the heading `{section}`");
    }
    for stale in [
        "## Queue after ir-rust",
        "✅ **Delivered",
        "PHDL",
        "Python host:",
        "## V1 status",
        "## Development pool",
        "### In flight",
        "### Waiting, in order",
        "### After the review",
        "stops after item 13",
        "| `spec-closure` |",
        "| `code-clarity` |",
    ] {
        assert!(!roadmap.contains(stale), "ROADMAP.md still carries `{stale}`");
    }
    // the rows of the order of work, as (number, feature cell)
    let numbered: Vec<(usize, &str)> = roadmap
        .lines()
        .filter_map(|line| {
            let mut cells = line.strip_prefix("| ")?.split(" | ");
            Some((cells.next()?.parse().ok()?, cells.next()?))
        })
        .collect();
    assert_eq!(numbered.iter().map(|row| row.0).collect::<Vec<_>>(), (1..=16).collect::<Vec<_>>(), "the order of work is numbered 1 to 16");
    assert!(roadmap.contains("The list of v0.6 ends here"), "the roadmap says where v0.6 stops");
    let specified = |name: &str| SourceTree::workspace_root().join(".specs/features").join(name).is_dir();
    for (number, name) in [
        (1, "cli-packages"),
        (2, "host-iii"),
        (2, "host-analyses"),
        (3, "sweeps-montecarlo-optimization"),
        (4, "gradients"),
        (5, "conformance"),
        (6, "spice-models"),
        (9, "book-excellence"),
        (10, "analog-optimization"),
        (12, "source-edits"),
        (13, "design-attributes"),
        (14, "lang-server"),
        (15, "pss-improvements"),
        (16, "device-plugins"),
    ] {
        assert!(specified(name), ".specs/features/{name} exists");
        let rows: Vec<usize> = numbered.iter().filter(|row| row.1.contains(&format!("`{name}`"))).map(|row| row.0).collect();
        assert_eq!(rows, [number], "`{name}` has one row in the order of work");
    }
    // planned after v0.6, or an idea
    for name in [
        "multi-rate",
        "surrogate-models",
        "periodic-small-signal",
        "foreign-models",
        "ngspice-models",
        "arduino-simulator",
        "kicad-plugin",
        "esp32-simulator",
    ] {
        assert!(specified(name), ".specs/features/{name} exists");
        let rows = roadmap.lines().filter(|line| line.starts_with(&format!("| `{name}` |"))).count();
        assert_eq!(rows, 1, "`{name}` has one row");
    }
}

#[test]
fn gaps_section_10_lists_exactly_the_owned_codes() {
    // params-and-io PI-14 AC 1 (T44): section 10's list of the codes no source mentions is exactly the rows of `code_owners.tsv`, and its
    // heading counts them.
    let gaps = RepositoryRecords::read("GAPS.md");
    let owners = RepositoryRecords::read("crates/piperine-language/tests/support/code_owners.tsv");
    let mut allowed: Vec<&str> = owners.lines().filter(|line| !line.starts_with('#') && !line.is_empty()).filter_map(|line| line.split('\t').next()).collect();
    allowed.sort_unstable();
    let listed = gaps.split("**Error codes of the spec that no source file mentions").nth(1).and_then(|s| s.split("by the elaborator.\n`").nth(1)).and_then(|s| s.split('`').next()).expect("section 10 lists the unraised codes");
    let mut listed: Vec<&str> = listed.split_whitespace().collect();
    listed.sort_unstable();
    assert_eq!(listed, allowed, "section 10 lists exactly the rows of code_owners.tsv");
    assert!(gaps.contains(&format!("({} of ", allowed.len())), "the heading counts the listed codes");
    for delivered in ["E0614", "E0703", "E0704", "E0705", "E0706"] {
        assert!(!allowed.contains(&delivered), "{delivered} is raised and is no entry");
    }
}

/// `GAPS.md` read by its entries: each has an id, a section and its text.
struct GapsFile {
    text: String,
}

impl GapsFile {
    /// The rows of `GAPS.md` that `spec-closure` closes, by id: its spec's "`GAPS.md` rows in scope", less the four that never had
    /// one (three notes of §4.7 and the list of unraised codes, which `gaps_section_10_lists_exactly_the_owned_codes` holds).
    const IN_SCOPE: [&'static str; 44] = [
        "L58", "L59", "L62", "L73", "L74", "L75", "L76", "L83", "L84", "L85", "L86", "L87", "L92", "L93", "L94", "L95", "L96", "L97", "L101", "L102", "L103", "D3",
        "QC3", "G1", "G2", "G4", "G5", "X2", "H3", "H4", "H5", "H9", "H13", "H16", "H17", "H18", "U1", "U2", "U3", "U4", "U6", "U8", "U9", "U11",
    ];

    /// The owner that spec gives to each row it leaves out, with a text its entry names the owner by. The rows of §4.9 have the names
    /// of their table instead of an id.
    const OUTSIDE: [(&'static str, &'static [&'static str]); 17] = [
        ("`host-iii`", &["H1", "H6", "H19"]),
        ("`host-analyses`", &["H2", "H14"]),
        ("`sweeps-montecarlo-optimization`", &["H7", "L61"]),
        ("`gradients`", &["H8"]),
        ("`foreign-models`", &["L12", "L33"]),
        ("`lang-server`", &["B3"]),
        ("`python-host`", &["B4"]),
        ("`spice-models`", &["L100"]),
        ("none, by the language's design", &["`distof1`, `distof2` (id `distortion`)"]),
        ("the host surface", &["`portnum`, `z0`, `pwr`, `freq`, `phase` (id `port-analysis`)", "`external`, `snd` (id `host-drive`)"]),
        ("`surrogate-models`", &["V13"]),
        ("`periodic-small-signal`", &["V16", "H15"]),
        ("`device-plugins`", &["V17"]),
        ("`digital-performance` follow-up", &["V18"]),
        ("`front-end-scaling`", &["V19", "V27", "V28", "V29", "V30"]),
        ("`fusion-widening`", &["V20", "V21", "V22", "V23", "V24", "V25"]),
        ("`cli-packages`", &["H10"]),
    ];

    /// The word of the "Counts" line for each section whose entries have ids.
    const COUNTED: [(&'static str, &'static str); 7] =
        [("2", "broken"), ("3", "silent"), ("4", "loud"), ("5", "spec hole"), ("6", "solver and performance point"), ("7", "host gap"), ("8", "unproven")];

    /// `GAPS.md` of this repository.
    fn read() -> GapsFile {
        GapsFile { text: RepositoryRecords::read("GAPS.md") }
    }

    /// Whether `word` is the id of an entry: capitals, then digits (`L107`, `QC3`).
    fn is_an_id(word: &str) -> bool {
        let digits = word.trim_start_matches(|letter: char| letter.is_ascii_uppercase());
        digits.len() < word.len() && !digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit())
    }

    /// The id of the entry `line` opens: a table row, a heading `### B3.` or a bold item `- **QC3 `.
    fn opened_by(line: &str) -> Option<&str> {
        let rest = line.strip_prefix("| ").or_else(|| line.strip_prefix("### ")).or_else(|| line.strip_prefix("- **"))?;
        let word = rest.split([' ', '.']).next()?;
        Self::is_an_id(word).then_some(word)
    }

    /// The lines of the section `number`.
    fn section(&self, number: &str) -> Vec<&str> {
        let heading = format!("## {number}. ");
        self.text.lines().skip_while(|line| !line.starts_with(&heading)).skip(1).take_while(|line| !line.starts_with("## ")).collect()
    }

    /// The ids of the entries of the section `number`, in order.
    fn entries(&self, number: &str) -> Vec<&str> {
        self.section(number).into_iter().filter_map(Self::opened_by).collect()
    }

    /// The ids the index at the top of the file lists for the section `number`.
    fn indexed(&self, number: &str) -> Vec<&str> {
        let opener = format!("| §{number} ");
        let row = self.text.lines().find(|line| line.starts_with(&opener)).unwrap_or_else(|| panic!("the index has no row for §{number}"));
        row.split([' ', ',', ';', '|']).filter(|word| Self::is_an_id(word)).collect()
    }

    /// The text of the entry `id`: its table row, or the lines under its heading or its item. `None` for a row the file no longer has.
    fn entry(&self, id: &str) -> Option<String> {
        let lines: Vec<&str> = self.text.lines().collect();
        let row = format!("| {id} |");
        if let Some(line) = lines.iter().find(|line| line.starts_with(&row)) {
            return Some(line.to_string());
        }
        let at = lines.iter().position(|line| !line.starts_with('|') && Self::opened_by(line) == Some(id))?;
        let rest = lines[at + 1..].iter().take_while(|line| !line.starts_with('#') && !line.starts_with("---"));
        Some(std::iter::once(&lines[at]).chain(rest).copied().collect::<Vec<_>>().join("\n"))
    }

    /// The number the "Counts" paragraph gives for `word`.
    fn counted(&self, word: &str) -> usize {
        let counts = self.text.split("**Counts.**").nth(1).and_then(|rest| rest.split("\n\n").next()).expect("GAPS.md has a Counts paragraph");
        let count = counts.split([',', '.']).find_map(|part| part.trim().split_once(' ').filter(|(_, named)| named.trim_end_matches('s') == word));
        count.and_then(|(number, _)| number.parse().ok()).unwrap_or_else(|| panic!("the counts give no number of `{word}`: {counts}"))
    }
}

#[test]
fn proof04_ac1_feature_merges_gaps_md_list_no_row() {
    // spec-closure PROOF-04 AC 1 (C369): `GAPS.md` lists no row of the 48 in scope; a row the feature leaves out names the owner its
    // spec gives it, and one its owner has closed is gone; the index and the counts are the entries the file has
    let gaps = GapsFile::read();
    let left: Vec<&str> = GapsFile::IN_SCOPE.into_iter().filter(|id| gaps.entry(id).is_some()).collect();
    assert_eq!(left, Vec::<&str>::new(), "rows in the scope of spec-closure that are still listed");
    for note in ["wider than 64 bits in the compiled", "deliver no records"] {
        assert!(!gaps.section("4").iter().any(|line| line.contains(note)), "§4.7 still has the note `{note}`");
    }
    for (owner, ids) in GapsFile::OUTSIDE {
        for id in ids {
            let named = gaps.entry(id).is_none_or(|entry| entry.contains(owner));
            assert!(named, "{id} does not name its owner {owner}");
        }
    }
    for (section, word) in GapsFile::COUNTED {
        let mut entries = gaps.entries(section);
        entries.sort_unstable();
        let mut indexed = gaps.indexed(section);
        indexed.sort_unstable();
        assert_eq!(indexed, entries, "the index lists the entries of §{section}");
        assert_eq!(gaps.counted(word), entries.len(), "the count of `{word}`");
    }
}

/// The decisions of `spec-closure` that `.specs/STATE.md` records, and the items of Appendix G it answers.
struct ClosureDecisions;

impl ClosureDecisions {
    /// Each decision's number and a text its entry holds.
    const RECORDED: [(u32, &'static str); 8] = [
        (95, "`emit` record"),
        (97, "twelve exceptions"),
        (98, "`const`, `param`, `analysis`, `discrete`, `solve`, `continuous`, `linearized`"),
        (99, "`<module>#[<k>]`"),
        (100, "known by its name alone"),
        (101, "`E0231`"),
        (102, "`SFix<N, F>`"),
        (103, "A value has no memory and a carrier has"),
    ];

    /// The entry `MD-<number>` of `state`: its heading and the lines to the next heading.
    fn entry(state: &str, number: u32) -> Option<&str> {
        let heading = format!("\n### MD-{number}: ");
        let from = &state[state.find(&heading)? + 1..];
        Some(from.split("\n##").next().unwrap_or(from))
    }

    /// The status the first table of Appendix G gives the item `id`: its last cell.
    fn status<'a>(appendix: &'a str, id: &str) -> Option<&'a str> {
        let row = appendix.lines().find(|line| line.starts_with(&format!("| {id} |")))?;
        row.trim_end_matches([' ', '|']).rsplit(" | ").next()
    }
}

#[test]
fn proof04_ac2_feature_merges_appendix_g_record_g1_g2() {
    // spec-closure PROOF-04 AC 2 (C370): Appendix G records G1 (fixed point is a library) and G2 (`where` on a signal) with the
    // answer, G.67 and G.68 are closed, and `.specs/STATE.md` holds the decisions of the feature
    let appendix = RepositoryRecords::read("docs/spec/appendix_g_scope.md");
    for (id, answer) in [("G1", "a library in MSL"), ("G2", "`where` on a signal")] {
        let row = appendix.lines().find(|line| line.starts_with(&format!("| {id} |"))).unwrap_or_else(|| panic!("Appendix G has no row {id}"));
        assert!(row.contains(answer), "{id} is recorded with its answer: {row}");
    }
    let state = RepositoryRecords::read(".specs/STATE.md");
    for (number, held) in ClosureDecisions::RECORDED {
        let entry = ClosureDecisions::entry(&state, number).unwrap_or_else(|| panic!("STATE.md has no MD-{number}"));
        assert!(entry.contains(held) && entry.contains("**Status:**"), "MD-{number} states `{held}` and its status: {entry}");
    }
    for id in ["G.67", "G.68"] {
        assert_eq!(ClosureDecisions::status(&appendix, id), Some("Closed"), "{id}");
    }
}

#[test]
fn the_generics_checks_file_holds_every_phase() {
    // generics GN-31 AC 1 (T115): `checks.md` gathers the build line, the union of the `Run` lines and every check of the four
    // task files (the GN-30 checks once), so one `check_proofs.py generics` runs the whole feature
    let checks = RepositoryRecords::read(".specs/features/generics/checks.md");
    assert!(checks.contains("**Build**: `cargo build"), "the build line");
    for file in ["tasks.md", "tasks-c.md", "tasks-d.md", "tasks-e.md"] {
        let tasks = RepositoryRecords::read(&format!(".specs/features/generics/{file}"));
        let section = tasks.split("\n## Checks\n").nth(1).and_then(|s| s.split("\n## Handoff").next()).expect("a Checks section");
        for line in section.lines().filter(|l| l.starts_with("**C")) {
            let (id, rest) = line.trim_start_matches("**").split_once("** - ").expect("a check line");
            if rest.contains("(GN-30,") {
                continue;
            }
            assert!(checks.contains(&format!("**{id}** - ")), "{file}: the check {id} is in checks.md");
        }
        for run in tasks.lines().filter(|l| l.starts_with("**Run ")) {
            assert!(checks.contains(run), "{file}: `{run}` is in checks.md");
        }
    }
    assert_eq!(checks.matches("(GN-30, AC 1").count(), 1, "the twins check stands once");
    assert_eq!(checks.matches("(GN-30, AC 2").count(), 1, "the warning-free build check stands once");
}

#[test]
fn the_generics_check_ids_are_unique_across_its_phases() {
    // generics GN-31 AC 1: a check id names one claim in the feature's `checks.md` and in the four task files (the GN-30 checks of
    // phases C to E stand once, as the twins and warning-free-build checks of `tasks.md`), so a proof is reported under its own claim
    let mut seen: Vec<(String, String)> = Vec::new();
    for file in ["tasks.md", "tasks-c.md", "tasks-d.md", "tasks-e.md", "checks.md"] {
        let text = RepositoryRecords::read(&format!(".specs/features/generics/{file}"));
        let section = if file == "checks.md" { text.split("\n## Checks\n").nth(1) } else { text.split("\n## Checks\n").nth(1).and_then(|s| s.split("\n## Handoff").next()) };
        let mut ids: Vec<&str> = Vec::new();
        for line in section.expect("a Checks section").lines().filter(|l| l.starts_with("**C")) {
            let id = line.trim_start_matches("**").split("** - ").next().expect("a check id");
            if file != "tasks.md" && file != "checks.md" && line.contains("(GN-30,") {
                continue;
            }
            assert!(!ids.contains(&id), "{file}: the check id {id} is used twice");
            ids.push(id);
            if file != "checks.md" {
                if let Some((other, _)) = seen.iter().find(|(known, _)| known == id) {
                    panic!("{file}: the check id {id} is also in {other}");
                }
                seen.push((id.to_string(), file.to_string()));
            }
        }
    }
}
