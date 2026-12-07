//! Scope: chapter 19 of the Book, "Writing a device": the devices the chapter writes in Rust against the authoring
//! surface of `piperine-abi`, by hand and with the attributes of `piperine-abi-macros`. Each `rust` listing of the
//! chapter is a region of a file under `tests/book/listings/`, a module of this target, and each test here builds
//! the device of a listing, runs it and asserts the value the chapter states about it. Each test opens with the
//! inventory ids it holds, from `tests/book/inventory.tsv`. The tests arrive with the sections of the chapter.

use crate::listing_guard::{ListingGuard, Planted, Tree};
use crate::support;

use support::rust_listing::{HeldText, RustListing};

#[test]
fn every_rust_listing_is_a_region_of_a_compiled_file() {
    // ABI-18 AC 5: a `rust` listing equals a marked region of a source file that the `book` target compiles, and
    // its test uses that module; a pinned listing is lines of its file, and its test compares them
    let tree = Tree::read();
    ListingGuard::expect_none("every rust listing is a region of a compiled file", tree.guard().listings_that_are_no_region());
    ListingGuard::expect_none("the test of a listing holds it", tree.guard().rows_whose_test_does_not_hold_the_listing());

    let planted = Planted::clean();
    for offences in [planted.judged(&planted.rows, &|guard| guard.listings_that_are_no_region()), planted.judged(&planted.rows, &|guard| guard.rows_whose_test_does_not_hold_the_listing())] {
        assert!(offences.is_empty(), "a clean planted tree breaks no rule: {offences:?}");
    }
    // the Book prints another text than the file, a region the file lacks, a file that is no module, a block that
    // names nothing, a pinned file that does not exist
    let chapter = Planted::CHAPTER
        .replace("    0.5\n}</pre>", "    0.75\n}</pre>")
        .replace("gate.rs#type", "gate.rs#kind")
        .replace("data-lang=\"rust\" data-held=\"golden/gate.expanded.rs\"", "data-lang=\"rust\"")
        .replace("<pre data-lang=\"sh\">cargo test</pre>", "<pre data-lang=\"rust\" data-held=\"golden/none.rs\">x</pre><pre data-lang=\"rust\" data-listing=\"lone.rs#all\">pub struct Lone;</pre>");
    let broken = Planted::with_chapter(&chapter);
    std::fs::write(broken.root.path().join("tests/book/listings/lone.rs"), "// listing all\npub struct Lone;\n// end listing\n").expect("a planted file");
    let found = broken.judged(&broken.rows, &|guard| guard.listings_that_are_no_region());
    assert_eq!(found.len(), 5, "{found:?}");
    assert_eq!(found[0], "demo#3: the `rust` block names no region (`data-listing`) and no pinned file (`data-held`)");
    assert!(found[1].starts_with("demo#1: ") && found[1].ends_with("gate.rs: no line `// listing kind`"), "{}", found[1]);
    assert_eq!(found[2], "demo#2: the block is not the region `gate.rs#level`: line 3: the file has \"    0.5\", the Book has \"    0.75\"");
    assert_eq!(found[3], "demo#4: the pinned file `golden/none.rs` does not exist");
    assert_eq!(found[4], "demo#5: `lone.rs#all` is no module of the `book` target: `tests/book/main.rs` has no `pub mod lone;`");
    // a test that never names the row, and one that does not use the module or compare the lines
    let mut misheld = planted.rows.clone();
    misheld[1].covered_by = "piperine/book::demo::says_nothing".to_string();
    misheld[2].covered_by = "piperine/book::demo::the_gate_is_half_open".to_string();
    let found = planted.judged(&misheld, &|guard| guard.rows_whose_test_does_not_hold_the_listing());
    assert_eq!(
        found,
        vec![
            "demo#2: its test `piperine/book::demo::says_nothing` never names the row",
            "demo#2: its test `piperine/book::demo::says_nothing` does not use the module its listing is a region of",
            "demo#3: its test `piperine/book::demo::the_gate_is_half_open` never names the row",
            "demo#3: its test `piperine/book::demo::the_gate_is_half_open` does not compare the block with its file through `HeldText`",
        ]
    );
    // a region is the lines between its marks without their common indentation; a region never holds another
    assert_eq!(RustListing::region(Planted::LISTING, "level"), Ok("/// The level.\npub fn level(&self) -> f64 {\n    0.5\n}".to_string()));
    assert_eq!(RustListing::region("// listing a\nx\n", "a"), Err("the region `a` has no `// end listing`".to_string()));
    assert_eq!(RustListing::region("// listing a\n// listing b\n// end listing\n", "a"), Err("the region `a` holds another `// listing b`: a region closes before the next opens".to_string()));
    assert_eq!(RustListing::parse_name("gate.rs#level"), Some(("gate.rs", "level")));
    assert_eq!((RustListing::parse_name("gate#level"), RustListing::parse_name("gate.rs#")), (None, None));
    // pinned lines are consecutive lines of their file, the indentation of each side aside
    assert_eq!(HeldText::line_in("impl Gate {\n    const LEVEL: u32 = 0;\n    fn declare() {}\n}\n", "const LEVEL: u32 = 0;\nfn declare() {}"), Some(2));
    assert_eq!(HeldText::line_in("impl Gate {\n    const LEVEL: u32 = 0;\n\n    fn declare() {}\n}\n", "const LEVEL: u32 = 0;\nfn declare() {}"), None);
    assert_eq!(HeldText::read_line_in(planted.root.path(), "golden/gate.expanded.rs", planted.book.blocks()[2].text()), Ok(2));
}
