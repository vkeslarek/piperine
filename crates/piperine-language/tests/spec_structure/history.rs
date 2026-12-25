//! Scope: a value has no memory, a carrier has (Part II §5.3.12, Part IV §14 rule 3a). Every MSL text of the repository, the `.msl`
//! files, the blocks of `docs/spec/`, `docs/pom/` and the Book, names a carrier in the first place of a function that reads the
//! past of one: a node, a signal, an element or an item of one, never an expression. The compiler refuses the expression
//! (`E0187`); the guard says it of the texts no test compiles, the fragments among them.

use std::path::{Path, PathBuf};

use piperine_language_fixtures::spec_corpus::{BlockClass, SpecCorpus};

/// One MSL text of the repository and where it stands.
struct MslText {
    place: String,
    text: String,
}

impl MslText {
    /// The root of the repository.
    fn repository() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The text of the file at `path`.
    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    /// Every file of the extension `extension` below `directory`, in path order; build outputs are no source.
    fn files(directory: &Path, extension: &str) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut pending = vec![directory.to_path_buf()];
        while let Some(at) = pending.pop() {
            for entry in std::fs::read_dir(&at).unwrap_or_else(|error| panic!("{}: {error}", at.display())) {
                let path = entry.expect("a directory entry").path();
                if path.is_dir() && path.file_name().is_some_and(|name| name != "target") {
                    pending.push(path);
                } else if path.extension().is_some_and(|written| written == extension) {
                    found.push(path);
                }
            }
        }
        found.sort();
        found
    }

    /// Whether the text is a conformance case that says the compiler refuses it (`//! expect: refuse E0187 at 6:17`).
    fn is_refused(&self) -> bool {
        self.text.lines().take_while(|line| line.starts_with("//!")).any(|line| line.starts_with("//! expect: refuse"))
    }

    /// The `.msl` files of the crates, the root tests, the examples and the feature's merge point, the refused cases left out.
    fn sources() -> Vec<MslText> {
        let roots = ["crates", "tests", "examples", ".specs/features/spec-closure/merge-point"];
        let files = roots.iter().flat_map(|root| MslText::files(&MslText::repository().join(root), "msl"));
        files.map(|path| MslText { place: path.display().to_string(), text: MslText::read(&path) }).filter(|text| !text.is_refused()).collect()
    }

    /// The fenced blocks of the specification and of the guide to the POM, the ones a fence says are refused left out.
    fn fences() -> Vec<MslText> {
        let guide = MslText::files(&MslText::repository().join("docs/pom"), "md");
        let blocks = SpecCorpus::corpus().into_iter().chain(guide.iter().flat_map(|path| SpecCorpus::extract(&path.display().to_string(), &MslText::read(path))));
        blocks.filter(|block| block.class != BlockClass::CompileFail).map(|block| MslText { place: format!("{}:{}", block.file, block.line), text: block.text }).collect()
    }

    /// The `msl` blocks of the Book.
    fn listings() -> Vec<MslText> {
        let html = piperine_language_fixtures::book_assembly::BookAssembly::read(&MslText::repository());
        let blocks = html.split("<pre data-lang=\"msl\"").skip(1).filter_map(|rest| rest.split_once("</pre>")).filter_map(|(block, _)| block.split_once('>'));
        let decode = |text: &str| text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
        blocks.enumerate().map(|(at, (_, text))| MslText { place: format!("the Book's msl block {}", at + 1), text: decode(text) }).collect()
    }

    /// Every MSL text of the repository.
    fn all() -> Vec<MslText> {
        MslText::sources().into_iter().chain(MslText::fences()).chain(MslText::listings()).collect()
    }

    /// The text with its line comments cut.
    fn code(&self) -> String {
        self.text.lines().map(|line| line.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n")
    }
}

/// A call of a function by name, with its first argument as written.
struct CarrierCall;

impl CarrierCall {
    /// The first argument of every call of `function` in `code`; a declaration (`fn ddt<..>(`, `module ddt(`) is no call.
    fn first_arguments(code: &str, function: &str) -> Vec<String> {
        let opened = format!("{function}(");
        let mut found = Vec::new();
        for (at, _) in code.match_indices(&opened) {
            let before = &code[..at];
            let part_of_a_name = before.chars().next_back().is_some_and(|character| character.is_alphanumeric() || matches!(character, '_' | '.'));
            let declared = ["fn", "module"].iter().any(|word| before.trim_end().ends_with(word));
            if !part_of_a_name && !declared {
                found.push(CarrierCall::argument_at(&code[at + opened.len()..]));
            }
        }
        found
    }

    /// The text up to the `,` or the `)` that ends the argument `rest` starts with.
    fn argument_at(rest: &str) -> String {
        let mut depth = 0usize;
        for (at, character) in rest.char_indices() {
            match character {
                ',' | ')' if depth == 0 => return rest[..at].trim().to_string(),
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        rest.trim().to_string()
    }

    /// Whether `argument` names a carrier: a path, its items and its elements, whose indices may be any expression, or a choice
    /// between such names.
    fn names_a_carrier(argument: &str) -> bool {
        if ["if ", "match "].iter().any(|choice| argument.starts_with(choice)) {
            return true;
        }
        let mut depth = 0usize;
        let mut outside = String::new();
        for character in argument.chars() {
            match character {
                '[' => depth += 1,
                ']' => depth = depth.saturating_sub(1),
                _ if depth == 0 => outside.push(character),
                _ => {}
            }
        }
        let starts = outside.chars().next().is_some_and(|first| first.is_alphabetic() || first == '_');
        starts && outside.chars().all(|character| character.is_alphanumeric() || matches!(character, '_' | '.' | ':'))
    }

    /// The sites of `functions` whose first argument names no carrier, one line for each.
    fn over_a_value(functions: &[&str]) -> Vec<String> {
        let mut offences = Vec::new();
        for text in MslText::all() {
            let code = text.code();
            for function in functions {
                let refused = CarrierCall::first_arguments(&code, function).into_iter().filter(|argument| !CarrierCall::names_a_carrier(argument));
                offences.extend(refused.map(|argument| format!("{}: {function}({argument}, ..)", text.place)));
            }
        }
        offences
    }
}

#[test]
fn no_site_takes_an_expression() {
    assert_eq!(CarrierCall::over_a_value(&["ddt", "delay", "convolve", "last_accepted"]), Vec::<String>::new());
}

#[test]
fn no_event_or_limit_site_takes_an_expression() {
    assert_eq!(CarrierCall::over_a_value(&["cross", "above", "absdelta", "last_crossing", "limit"]), Vec::<String>::new());
}

#[test]
fn the_guard_reads_a_carrier_and_an_expression_apart() {
    let code = "i(p, n) +> ddt(q) + ddt(c * v(p, n), 1.0) + ddt(q[k + 1].core, n) + my_ddt(1.0) + ddt(ddt(x));";
    let arguments = CarrierCall::first_arguments(code, "ddt");
    assert_eq!(arguments, ["q", "c * v(p, n)", "q[k + 1].core", "ddt(x)", "x"]);
    assert_eq!(arguments.iter().map(|argument| CarrierCall::names_a_carrier(argument)).collect::<Vec<_>>(), [true, false, true, false, true]);
    assert_eq!(CarrierCall::first_arguments("pub extern \"intrinsic\" fn ddt(a: N);", "ddt"), Vec::<String>::new());
    assert!(MslText::all().len() > 500, "the guard reads the repository's texts");
}
