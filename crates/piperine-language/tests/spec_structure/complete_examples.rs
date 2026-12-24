//! Scope: the complete examples of `docs/spec/`. A fence marked ```` ```rust,complete ```` is a whole program: the guard checks each with
//! the front end of the branch, as `piperine check` does a library (parse, resolve, then the type check of every item of every crate but
//! `std`), and a marked fence that does not check fails naming its file and line. A plain ```` ```rust ```` fence that checks is a whole program
//! that lost its mark, and fails too.

use piperine_language::pom::Design;
use piperine_language::types::Types;
use piperine_language_fixtures::spec_corpus::{BlockClass, SpecBlock, SpecCorpus};

/// The check of one example by the front end.
struct ExampleCheck;

impl ExampleCheck {
    /// The diagnostics of a program as `code: message` lines: those of the design, or when it has none, those of the type check.
    fn diagnostics(text: &str) -> Vec<String> {
        let design = Design::builder().source("example.msl", text).build();
        if !design.diagnostics().is_empty() {
            return design.diagnostics().iter().map(|found| format!("{}: {}", found.diagnostic.code, found.diagnostic.message)).collect();
        }
        match Types::check_model(&design) {
            Ok(()) => Vec::new(),
            Err(found) => found.iter().map(|found| format!("{}: {}", found.diagnostic.code, found.diagnostic.message)).collect(),
        }
    }

    /// The marked examples of the specification.
    fn marked() -> Vec<SpecBlock> {
        SpecCorpus::corpus().into_iter().filter(|block| block.complete).collect()
    }

    /// The plain ```` ```rust ```` fences of `blocks` that check: each is a whole program without its mark, as `file:line`.
    fn unmarked(blocks: &[SpecBlock]) -> Vec<String> {
        blocks
            .iter()
            .filter(|block| block.class == BlockClass::Valid && !block.complete && Self::diagnostics(&block.text).is_empty())
            .map(|block| format!("{}:{}", block.file, block.line))
            .collect()
    }

    /// What the plain fences of `blocks` use that is refused as not supported (`P0001`), sorted.
    fn unsupported(blocks: &[SpecBlock]) -> Vec<String> {
        let plain = blocks.iter().filter(|block| block.class == BlockClass::Valid && !block.complete);
        let mut found: Vec<String> = plain.flat_map(|block| Self::diagnostics(&block.text)).filter_map(|line| line.strip_prefix("P0001: ").map(str::to_string)).collect();
        found.sort();
        found
    }

    /// The marked examples that do not check, each as `file:line: diagnostics`.
    fn failures(blocks: &[SpecBlock]) -> Vec<String> {
        blocks
            .iter()
            .filter(|block| block.class == BlockClass::Valid)
            .filter_map(|block| {
                let found = Self::diagnostics(&block.text);
                (!found.is_empty()).then(|| format!("{}:{}: {}", block.file, block.line, found.join("; ")))
            })
            .collect()
    }
}

#[test]
fn every_marked_example_checks() {
    let marked = ExampleCheck::marked();
    assert_eq!(ExampleCheck::failures(&marked), Vec::<String>::new(), "every ```rust,complete fence of docs/spec checks");
}

#[test]
fn text01_ac2_run_piperine_check_over_example_spec_marked() {
    let marked = ExampleCheck::marked();
    assert!(marked.len() >= 38, "the specification marks its complete programs: {} found", marked.len());
    assert_eq!(ExampleCheck::failures(&marked), Vec::<String>::new(), "each marked example parses, resolves and type-checks");
    let broken = SpecCorpus::extract("demo.md", "```rust,complete\nmodule M() { let x: f64 = NoSuchName; }\n```\n```rust,complete\nmodule N() { }\n```\n");
    assert_eq!(broken.len(), 2);
    assert!(broken.iter().all(|block| block.complete));
    let failures = ExampleCheck::failures(&broken);
    assert_eq!(failures.len(), 1, "a marked example that does not check is reported: {failures:?}");
    assert!(failures[0].starts_with("demo.md:1: "), "{failures:?}");
    let unmarked = SpecCorpus::extract("demo.md", "```rust\nmodule M() { let x: f64 = NoSuchName; }\n```\n");
    assert!(unmarked.iter().all(|block| !block.complete), "a plain fence is not marked");
}

#[test]
fn no_complete_example_is_unmarked() {
    // TEXT-01 AC 2: the mark says "whole program", so a plain fence that checks as one is marked too
    assert_eq!(ExampleCheck::unmarked(&SpecCorpus::corpus()), Vec::<String>::new(), "a ```rust fence that checks is a complete program: mark it ```rust,complete");
    let planted = SpecCorpus::extract("demo.md", "```rust\nmodule M() { }\n```\n```rust\nmodule N() { signal s: NoSuchType; }\n```\n```rust,complete\nmodule O() { }\n```\n");
    assert_eq!(ExampleCheck::unmarked(&planted), ["demo.md:1"], "the first checks and has no mark, the second does not check, the third is marked");
}

#[test]
fn the_plain_examples_use_no_unsupported_form_but_the_foreign_models() {
    // GAPS L12 and L33, both owned by `foreign-models`: each stands in a fence of its own, so what stood beside it is checked
    let unsupported = ExampleCheck::unsupported(&SpecCorpus::corpus());
    assert_eq!(unsupported, ["`extern \"osdi\" module` is not supported yet", "`extern` function is not supported yet"]);
}
