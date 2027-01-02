//! Scope: how a body is named in the comments of the printed Rust (the IR path and the origin of each item). The name of a body holds the
//! value of every param that fixes it, so the comment above its module has it whole, once, and every item in it is under the name of the
//! source module and its own origin: the printed text is in line with the params, however many of them have a `where`.

use std::sync::Arc;

use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_transpile::Transpiler;

/// A resistor whose params are a chain, each one more than the one before and with a `where` over it, the last the length of an
/// array: every param fixes the body (§8.1.2). Printed.
struct CheckedChain;

impl CheckedChain {
    /// The printed Rust of the design whose resistor has `links` params after `p0`.
    fn printed(links: usize) -> String {
        let params: String = (1..=links).map(|link| format!("    p{link}: usize = p{0} + 1 where p{link} > p{0};\n", link - 1)).collect();
        let source = format!("module Top() {{ signal o: Electrical; let r = Chain(o); }}\nmodule Chain(a: Electrical) {{\n    p0: usize = 1;\n{params}    signal q: [Electrical; {{ p{links} }}];\n}}\nanalog for Chain {{ i(a) +> v(a); i(q[0]) +> v(q[0]); }}\n");
        let transpiler = Transpiler::new(Arc::new(SourceElaboration::ir(&source, "Top"))).unwrap_or_else(|refused| panic!("{refused}"));
        transpiler.source().unwrap_or_else(|refused| panic!("{refused}"))
    }
}

#[test]
fn an_item_of_a_body_is_under_the_name_of_its_module_and_its_place() {
    let links = 20;
    let printed = CheckedChain::printed(links);
    let comments: Vec<&str> = printed.lines().map(str::trim_start).filter(|line| line.starts_with("// ") && line.contains("Chain")).collect();
    let whole: Vec<&&str> = comments.iter().filter(|line| line.contains('~')).collect();
    assert_eq!(whole.len(), 1, "the values are written once: {whole:?}");
    assert!(whole[0].starts_with("// body Chain~p0=1,p1=2,"), "{}", whole[0]);
    // `p7` is the seventh line after `p0`, which is the third of the file
    let check = comments.iter().find(|line| line.contains(".p7: its `where`")).expect("the check of p7");
    assert_eq!(*check, "// Chain.p7: its `where` @ top.msl:10:5");
    let checks = comments.iter().filter(|line| line.contains(": its `where` @ ")).count();
    assert_eq!(checks, links, "one for each `where`");
}

#[test]
fn the_printed_text_is_in_line_with_the_checked_params() {
    let (half, whole) = (CheckedChain::printed(200).len(), CheckedChain::printed(400).len());
    assert!(whole < 5 * half / 2, "{half} bytes for 200 params, {whole} for 400");
}
