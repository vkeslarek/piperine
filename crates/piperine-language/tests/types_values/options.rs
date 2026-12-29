//! `Option<T>` is an ordinary `std` enum and `T?` is the type form that writes it: the type of a `T?` in each type
//! position is the type of `Option<T>`, and no source of the checker names `Option`.

use std::path::{Path, PathBuf};

use piperine_language::types::CheckedType;
use piperine_language_fixtures::checked::CheckedSource;

/// The source files of the checker (`src/types`), read to see which words they use.
struct CheckerSources {
    /// Every `.rs` file under `src/types`, with its text.
    files: Vec<(PathBuf, String)>,
}

impl CheckerSources {
    /// The sources of the checker of this crate.
    fn read() -> CheckerSources {
        let mut files = Vec::new();
        Self::collect(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("types"), &mut files);
        files.sort();
        CheckerSources { files }
    }

    /// Adds every `.rs` file under `directory` to `files`.
    fn collect(directory: &Path, files: &mut Vec<(PathBuf, String)>) {
        for entry in std::fs::read_dir(directory).expect("the checker's source directory reads") {
            let path = entry.expect("a directory entry reads").path();
            if path.is_dir() {
                Self::collect(&path, files);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let text = std::fs::read_to_string(&path).expect("a checker source reads");
                files.push((path, text));
            }
        }
    }

    /// Whether the word at `at` in `line` is the name of the language's optional enum: `Option` neither followed by `<` or `::`
    /// (Rust's own `Option<T>` and its associated functions) nor part of a longer word.
    fn names_the_enum(line: &str, at: usize) -> bool {
        let after = &line[at + "Option".len()..];
        let before = line[..at].chars().next_back();
        let part_of_a_word = before.is_some_and(|c| c.is_alphanumeric() || c == '_');
        // `Optional` is another word; `OptionSome` and `OptionUnwrap` are the enum's items
        let longer_word = after.chars().next().is_some_and(|c| c.is_lowercase());
        !part_of_a_word && !longer_word && !after.starts_with('<') && !after.starts_with("::")
    }

    /// Every line of code (a comment line is skipped) that names the optional enum, as `file:line: text`.
    fn lines_naming_option(&self) -> Vec<String> {
        let mut found = Vec::new();
        for (path, text) in &self.files {
            for (number, line) in text.lines().enumerate() {
                if line.trim_start().starts_with("//") {
                    continue;
                }
                if line.match_indices("Option").any(|(at, _)| Self::names_the_enum(line, at)) {
                    found.push(format!("{}:{}: {}", path.display(), number + 1, line.trim()));
                }
            }
        }
        found
    }
}

#[test]
fn name13_ac3_t_written_type_position_type_let_field() {
    // `T?` is read as `Option<T>` in the type of a `let`, a field, a result, a parameter, a param, a generic argument and an
    // `analog` `let`: each is the type the spelling `Option<T>` has
    let items = "struct Holder { f: u8? }\nstruct Wrap<T> { v: T }\nfn pass(p: u8?) -> u8? { p }\n";
    let body = "let a: u8? = None; let b: Option<u8> = None; let h = Holder { f: None }; let f = h.f; let w: Wrap<u8?> = Wrap { v: None }; let r = pass(None);";
    let names = ["a", "b", "f", "w", "r"];
    let types = CheckedSource::standard_local_types(items, body, &names);
    let design = CheckedSource::standard_design_of(&CheckedSource::source(items, body));
    let wanted = CheckedSource::optional_in(&design, CheckedType::UnsignedInteger(8));
    assert_eq!(types[0], wanted, "a `let`");
    assert_eq!(types[1], wanted, "the spelling `Option<u8>`");
    assert_eq!(types[2], wanted, "a field");
    assert_eq!(types[4], wanted, "a parameter and a result");
    let CheckedType::Struct(wrapped) = &types[3] else { panic!("`Wrap<u8?>` is a struct: {:?}", types[3]) };
    assert_eq!(wrapped.arguments, [piperine_language::types::GenericValue::Type(wanted.clone())], "a generic argument");
}

#[test]
fn no_checker_source_names_option() {
    // NAME-13 AC 1 and T188: the checker states no rule for `Option` that it does not state for every enum, so no file under
    // `src/types` names the enum, its variants or its methods (Rust's own `Option<T>` is not the enum)
    let found = CheckerSources::read().lines_naming_option();
    assert!(found.is_empty(), "the checker names `Option`:\n{}", found.join("\n"));
}

#[test]
fn a_comparison_of_an_option_of_a_function_is_refused_by_name() {
    // H.8 rules 6 and 7: a function pointer has `Debug` only, so `Option<fn>` has neither `PartialEq` nor `PartialOrd`; the
    // checker says so where the operator is written, and no generated type is asked for what it cannot have
    for (operator, wanted) in [("==", "`PartialEq`"), ("<", "`PartialOrd`")] {
        let items = "fn inc(x: u8) -> u8 { x + 1 }";
        let body = format!("let a = Some(inc); let b = Some(inc); let c = a {operator} b;");
        let (source, found) = CheckedSource::standard_body_diagnostics(items, &body);
        let messages = CheckedSource::messages(&found);
        assert!(messages.len() == 1 && messages[0].0 == "E0180" && messages[0].1.contains(wanted) && messages[0].1.contains("Option<fn(u8) -> u8>"), "{source}: {messages:?}");
    }
}

#[test]
fn chk01_ac6_model_calls_option_expect_report_e0161_unwrap() {
    // CHK-01 AC 6: `Option::expect` is no method of the library, a call is `E0161`; `unwrap` stays
    let refused = CheckedSource::source("", "let o: Option<u8> = Some(3); let r = o.expect(\"a reading\");");
    let found = CheckedSource::standard_expected_diagnostics(&refused);
    assert_eq!(CheckedSource::codes(&found), ["E0161"], "{:?}", CheckedSource::messages(&found));
    assert!(found[0].diagnostic.message.contains("no method `expect`"), "{}", found[0].diagnostic.message);
    let kept = CheckedSource::source("", "let o: Option<u8> = Some(3); let r = o.unwrap();");
    let outcome = CheckedSource::standard_outcome(&kept);
    assert!(outcome.is_empty(), "`unwrap` stays: {outcome:?}");
}
