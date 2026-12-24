//! Scope: MSL parse-phase diagnostics (`piperine_language::msl`): the spec's error
//! codes at the offending span, recovery, professional messages and their
//! rendering. the first step is the nesting
//! limit and the in-expression `+>` / `<-` error; later steps add the context
//! errors, recovery and the message shape; a later step adds one fixture per
//! parse-phase row of the spec's error tables and the guard that keeps the
//! fixtures complete; the last checks the miette graphical rendering.

use piperine_language::msl::{Diagnostic, Severity, Span};
use piperine_language::msl::parser::{ExpressionGrammar, MAX_DEPTH, SourceParser};

#[test]
fn depth_over_256_is_diagnostic_not_overflow() {
    // MSLP-04 AC 6: 300 nested parentheses give a depth diagnostic, and the
    // parser neither overflows the stack nor keeps descending.
    assert_eq!(MAX_DEPTH, 256);
    let src = format!("{}1{}", "(".repeat(300), ")".repeat(300));
    let (expr, diags) = ExpressionGrammar::parse(&src);
    assert!(expr.is_some(), "a partial tree is still returned");
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].code, "E0910");
    // The label sits on the first parenthesis past the limit.
    assert_eq!(diags[0].span().start, 256);

    // Exactly at the limit is fine.
    let src = format!("{}1{}", "(".repeat(256), ")".repeat(256));
    let (_, diags) = ExpressionGrammar::parse(&src);
    assert!(diags.is_empty(), "{diags:?}");

    // Blocks, `if` bodies and calls nest through more grammar layers per
    // level than parentheses; the limit holds for them too.
    for (open, close) in [("{ ", " }"), ("if a { ", " }"), ("f(", ")"), ("[", "]")] {
        let src = format!("{}1{}", open.repeat(255), close.repeat(255));
        let (_, diags) = ExpressionGrammar::parse(&src);
        assert!(diags.is_empty(), "{open:?} at depth 255: {diags:?}");
        let src = format!("{}1{}", open.repeat(400), close.repeat(400));
        let (_, diags) = ExpressionGrammar::parse(&src);
        assert!(diags.iter().all(|d| d.code == "E0910") && !diags.is_empty(), "{open:?} at 400: {diags:?}");
    }

    // A much deeper source (and other delimiters) is still one diagnostic.
    let src = format!("{}1{}", "[".repeat(5000), "]".repeat(5000));
    let (_, diags) = ExpressionGrammar::parse(&src);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].code, "E0910");
}

/// The nesting shapes that use no delimiter, as `chain_source` builds them.
const CHAINS: &[&str] = &["unary minus", "closure chain", "return chain", "generic angle"];

/// The source texts of deeply nested chains of one syntactic kind.
struct ChainSource;

impl ChainSource {
    fn chain_source(kind: &str, n: usize) -> String {
        match kind {
            "unary minus" => format!("fn f() -> f64 {{ {}1 }}", "-".repeat(n)),
            "binary +1" => format!("fn f() -> f64 {{ 1{} }}", "+1".repeat(n)),
            "cast chain" => format!("fn f() -> f64 {{ 1 {}}}", "as f64 ".repeat(n)),
            "closure chain" => format!("fn f() {{ {}1 }}", "|x| ".repeat(n)),
            "return chain" => format!("fn f() -> f64 {{ {}1 }}", "return ".repeat(n)),
            "else-if chain" => format!("fn f() {{ if a {{}} {}}}", "else if a {} ".repeat(n)),
            _ => format!("fn f() -> {}u8{} {{ 1 }}", "Option<".repeat(n), ">".repeat(n)),
        }
    }

    fn flat_source(kind: &str, n: usize) -> String {
        match kind {
            "sum" => format!("fn f() -> f64 {{ 1{} }}", "+1".repeat(n - 1)),
            "method calls" => format!("fn f() -> f64 {{ a{} }}", ".g()".repeat(n)),
            "casts" => format!("fn f() -> f64 {{ 1 {}}}", "as f64 ".repeat(n)),
            "else-if arms" => format!("fn f() {{ if a {{}} {}}}", "else if a {} ".repeat(n)),
            _ => format!("fn f() -> f64 {{ a{} }}", "?".repeat(n)),
        }
    }
}

/// The diagnostics of parsing a source: codes with spans, code with covered text and message, or exactly one.
struct ParsedFaults;

impl ParsedFaults {
    /// The codes of a source's diagnostics with their spans.
    fn codes(src: &str) -> Vec<(&'static str, Span)> {
        SourceParser::parse(src)
            .diagnostics
            .iter()
            .map(|d| (&*Box::leak(d.code.to_string().into_boxed_str()), d.span()))
            .collect()
    }

    /// The diagnostics of `src` as (code, text the span covers, message).
    fn faults(src: &str) -> Vec<(String, String, String)> {
        SourceParser::parse(src)
            .diagnostics
            .iter()
            .map(|d| (d.code.to_string(), src[d.span().start..d.span().end].to_string(), d.message.clone()))
            .collect()
    }

    /// Exactly one diagnostic: its code, the text its span covers, whether it has a help.
    fn only(src: &str) -> (String, String, bool) {
        let r = SourceParser::parse(src);
        assert_eq!(r.diagnostics.len(), 1, "{src:?}: {:?}", r.diagnostics);
        let d = &r.diagnostics[0];
        (d.code.to_string(), src[d.span().start..d.span().end].to_string(), d.help.is_some())
    }
}

/// The error codes of the specification whose phase is `parse`.
struct SpecErrorTable;

impl SpecErrorTable {
    /// The codes of every spec error-table row whose phase is `parse`.
    fn spec_parse_phase_codes() -> std::collections::BTreeSet<String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec");
        let mut codes = std::collections::BTreeSet::new();
        for entry in std::fs::read_dir(dir).expect("docs/spec exists") {
            let path = entry.expect("directory entry").path();
            if path.extension().is_none_or(|e| e != "md") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("spec file is UTF-8");
            for line in text.lines() {
                let cells: Vec<&str> = line.trim().trim_matches('|').split('|').map(str::trim).collect();
                let Some(first) = cells.first() else { continue };
                let Some(code) = first.strip_prefix("`E").and_then(|c| c.strip_suffix('`')) else { continue };
                if code.len() == 4 && code.bytes().all(|b| b.is_ascii_digit()) && cells.last().is_some_and(|phases| phases.split(';').any(|phase| phase.trim() == "parse")) {
                    codes.insert(format!("E{code}"));
                }
            }
        }
        codes
    }
}

impl Fixture {
    fn fixture(code: &'static str, prefix: &str, at: &'static str, suffix: &str) -> Fixture {
        Fixture { code, prefix: prefix.to_string(), at, suffix: suffix.to_string() }
    }

    /// Every parse-phase row of the spec's error tables, at least once.
    fn fixtures() -> Vec<Fixture> {
        vec![
            // Part I
            Fixture::fixture("E0101", "fn f() { let x: ", "dyn", " T = 1; }"),
            Fixture::fixture("E0101", "fn f() { ", "unsafe", " { } }"),
            Fixture::fixture("E0101", "", "async", " fn f() {}"),
            Fixture::fixture("E0101", "fn f(x: ", "&mut", " u8) {}"),
            Fixture::fixture("E0121", "fn f() { ", "x +> 1.0;", " }"),
            Fixture::fixture("E0142", "fn f() { g(a: 1, ", "2", "); }"),
            Fixture::fixture("E0143", "fn f(x: f64 ", "= 1.0", ") {}"),
            Fixture::fixture("E0143", "fn f(", "...", ") {}"),
            Fixture::fixture("E0143", "fn f() {} fn ", "f", "(x: u8) {}"),
            // Part III
            Fixture::fixture("E0302", "module M(a: Bit) { ", "a", " }"),
            Fixture::fixture("E0303", "fn f() { ", "module M() {}", " }"),
            Fixture::fixture("E0303", "module M() { ", "module N() {}", " }"),
            Fixture::fixture("E0383", "fn f() { ", "alias A = M { r: 1.0 };", " }"),
            Fixture::fixture("E0383", "module M() { ", "alias A = N;", " }"),
            Fixture::fixture("E0903", "module M() { let ", "mut", " x = 1; }"),
            // Part IV
            Fixture::fixture("E0404", "analog for M { ", "q <- 1;", " }"),
            Fixture::fixture("E0404", "digital for M { on e { ", "i(p, n) +> 1.0;", " } }"),
            Fixture::fixture("E0434", "digital for M { ", "q <- 1;", " }"),
            // Appendix A
            Fixture::fixture("E0900", "fn f( ", "{", " }"),
            Fixture::fixture("E0900", "fn f() { let x = 1 ", "}", ""),
            Fixture::fixture("E0900", "fn f() {} ", "/*", " never closed"),
            Fixture::fixture("E0901", "fn f() { ", "println!(\"x\")", "; }"),
            Fixture::fixture("E0902", "const A: f64 = ", "1e3m", ";"),
            Fixture::fixture("E0903", "fn ", "out", "() {}"),
            // The row's other half: a Rust keyword no production accepts.
            Fixture::fixture("E0903", "", "type", " A = u8;"),
            Fixture::fixture("E0903", "", "static", " X: u8 = 1;"),
            Fixture::fixture("E0903", "fn f() { ", "yield", " 1; }"),
            Fixture::fixture("E0903", "fn f() { let ", "self", " = 1; }"),
            // An SI letter with letters that are no type suffix: an unknown suffix.
            Fixture::fixture("E0900", "const A: f64 = ", "1meg", ";"),
            Fixture::fixture("E0905", "const A: u8 = ", "'a'", ";"),
            Fixture::fixture("E0909", "const A: f64 = ", "9999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999T", ";"),
            Fixture::fixture("E0907", "fn f() { let x = a ", "+>", " b; }"),
            Fixture::fixture("E0907", "fn f() { g(a ", "<-", " b); }"),
            // The 257th nested delimiter.
            Fixture {
                code: "E0910",
                prefix: format!("const A: u8 = {}", "[".repeat(256)),
                at: "[",
                suffix: format!("1{};", "]".repeat(257)),
            },
        ]
    }
}

impl Removed {
    const fn removed(row: &'static str, src: &'static str, code: &'static str, message: &'static str, help: &'static str) -> Removed {
        Removed { row, source: src, code, message, help }
    }
}

#[test]
fn nesting_without_delimiters_is_also_bounded() {
    // MSLP-04 AC 6 says "nesting", not "delimiters": prefix, closure,
    // `return` and generic nesting past 256 levels give
    // E0910 and no stack overflow, parse and print, on an 8 MiB stack.
    let handle = std::thread::Builder::new()
        .stack_size(8 << 20)
        .spawn(|| {
            for kind in CHAINS {
                let deep = SourceParser::parse(&ChainSource::chain_source(kind, 20000));
                assert!(
                    deep.diagnostics.iter().any(|d| d.code == "E0910"),
                    "{kind}: no E0910 at 20000: {:?}",
                    deep.diagnostics.iter().map(|d| &*d.code).collect::<Vec<_>>()
                );
                let _ = piperine_language::msl::SyntaxPrinter::print(&deep.file);
                let ok = SourceParser::parse(&ChainSource::chain_source(kind, 100));
                assert!(ok.diagnostics.is_empty(), "{kind} at 100: {:?}", ok.diagnostics);
            }
        })
        .expect("spawn the 8 MiB test thread");
    handle.join().expect("no stack overflow, no panic");
}

#[test]
fn plus_greater_than_and_commit_inside_an_expression_report_e0907() {
    // Appendix A.5 rule 6 / A.6: neither token is an expression operator.
    for (src, at) in [("let x = a +> b;", 10), ("f(a <- b)", 4), ("c = (a +> b);", 7)] {
        let wrapped = format!("{{ {src} }}");
        let (_, diags) = piperine_language::msl::parser::ExpressionGrammar::parse_block(&wrapped);
        assert!(!diags.is_empty(), "{src:?} must not parse");
        assert_eq!(diags[0].code, "E0907", "{src:?}: {diags:?}");
        assert_eq!(diags[0].span(), Span::new(at + 2, at + 4), "{src:?}");
        assert!(diags[0].help.is_some());
    }
}

#[test]
fn forbidden_forms_in_a_function_body_report_e0121() {
    // Part I §3 rule 6: a function body has no `signal`, `<-`, `+>`
    // and no `on` (`bound_step` is a function since code-clarity T107: its class judges it).
    for (src, at, len) in [
        ("fn f() { signal x: Bit; }", 9, 14),
        ("fn f() { on clk.rise() { q <- d; } }", 9, 25),
        ("fn f() { q <- d; }", 9, 7),
        ("fn f() { i(p, n) +> 1.0; }", 9, 15),
        // Nested in control flow and closures: still the function body.
        ("fn f() { if a { x +> 1.0; } }", 16, 9),
        ("fn f() { let g = |x| { y <- x; }; }", 23, 7),
    ] {
        let found = ParsedFaults::codes(src);
        assert!(
            found.contains(&("E0121", Span::new(at, at + len))),
            "{src:?}: {found:?}"
        );
    }
    // The same statements are fine outside a function body.
    let r = SourceParser::parse("fn f() {} struct S;");
    assert!(r.diagnostics.is_empty());
    // A method body is a function body.
    let found = ParsedFaults::codes("impl X { fn f(self) { q <- 1; } }");
    assert!(found.iter().any(|(c, _)| *c == "E0121"), "{found:?}");
}

#[test]
fn every_macro_reports_e0901() {
    // Appendix A.1 rule 4: any `path !` followed by a delimiter, and
    // `macro_rules`, are errors; output and a file's text are the functions `emit` and `include_str`.
    for (src, at, len) in [
        ("fn f() { println!(\"x\"); }", 9, 13),
        ("fn f() { let v = vec![1, 2]; }", 17, 10),
        ("fn f() { a::b!{ } }", 9, 8),
        ("macro_rules! m { () => {} }", 0, 27),
        ("const A: str = include_str!(\"a.txt\");", 15, 21),
    ] {
        let found = ParsedFaults::codes(src);
        assert!(found.contains(&("E0901", Span::new(at, at + len))), "{src:?}: {found:?}");
    }
    // The same in the two item positions, whatever the name: a file's top and a module body.
    for src in [
        "foo!(\"a\", x: 1);",
        "emit!(\"a\", x: 1);",
        "module M() { foo!(\"a\", x: 1); }",
        "module M() { emit!(\"a\", x: 1); }",
    ] {
        let found = ParsedFaults::codes(src);
        assert!(!found.is_empty() && found.iter().all(|(code, _)| *code == "E0901"), "{src:?}: {found:?}");
    }
    let r = SourceParser::parse("fn f() { emit(\"sim\", finish: true); } const A: str = include_str(\"a.txt\");");
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
}

#[test]
fn keyword_as_identifier_reports_e0903() {
    // Appendix A.1 rule 5: an added keyword is not an identifier, nor is a
    // Rust keyword (`out` is reserved, so `fn out()` is an error).
    for (src, at, len) in [
        ("fn out() {}", 3, 3),
        ("fn f(on: u8) {}", 5, 2),
        ("struct S { after: u8 }", 11, 5),
        ("fn f() { let flip = 1; }", 13, 4),
        ("const module: u8 = 1;", 6, 6),
    ] {
        let found = ParsedFaults::codes(src);
        assert_eq!(found.first(), Some(&("E0903", Span::new(at, at + len))), "{src:?}: {found:?}");
    }
    // Contextual keywords stay identifiers.
    let r = SourceParser::parse("fn analog() {} fn flow(potential: u8, value: u8, resolve: u8) {}");
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
}

/// Reads the Rust sources under `src/msl`.
struct MslSourceFiles;

impl MslSourceFiles {
    // ...and no thread is spawned by any MSL source: none names a stack size.
    fn sources(dir: &std::path::Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("src/msl is readable") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                MslSourceFiles::sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(std::fs::read_to_string(&path).expect("source"));
            }
        }
    }
}

#[test]
fn depth_limit_fits_8mib_stack_in_debug() {
    // MSLP-04 AC 7: 256 nesting levels parse on the caller's thread with an
    // 8 MiB stack (the default main-thread size), 300 report E0910, and the
    // parser spawns no larger-stack thread of its own.
    let handle = std::thread::Builder::new()
        .stack_size(8 << 20)
        .spawn(|| {
            for (open, close) in [("(", ")"), ("{ ", " }"), ("[", "]"), ("f(", ")"), ("if a { ", " }")] {
                let src = format!("{}1{}", open.repeat(256), close.repeat(256));
                let (expr, diags) = ExpressionGrammar::parse(&src);
                assert!(expr.is_some(), "{open:?} at 256");
                assert!(diags.is_empty(), "{open:?} at 256: {diags:?}");
                let src = format!("{}1{}", open.repeat(300), close.repeat(300));
                let (_, diags) = ExpressionGrammar::parse(&src);
                assert!(
                    !diags.is_empty() && diags.iter().all(|d| d.code == "E0910"),
                    "{open:?} at 300: {diags:?}"
                );
            }
            // The whole-file entry holds too, on the same stack.
            let body = format!("{}1{}", "{ ".repeat(250), " }".repeat(250));
            let r = SourceParser::parse(&format!("fn f() {{ {body} }}"));
            assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
        })
        .expect("spawn the 8 MiB test thread");
    handle.join().expect("no stack overflow, no panic");

    // The fit rests on chumsky's `stacker` feature (heap-grown stack segments,
    // allowed by AC 7), so the manifest declares it explicitly rather than by
    // default...
    let manifest = include_str!("../../Cargo.toml");
    let chumsky = manifest.lines().find(|l| l.starts_with("chumsky")).expect("chumsky dependency");
    assert!(chumsky.contains("\"stacker\""), "stacker is declared: {chumsky}");
    let mut all = Vec::new();
    MslSourceFiles::sources(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/msl"), &mut all);
    assert!(all.len() >= 10, "{} sources scanned", all.len());
    assert!(
        all.iter().all(|s| !s.contains("stack_size") && !s.contains("thread::")),
        "the parser runs on the caller's thread"
    );
}

#[test]
fn statements_of_the_wrong_block_kind_report_e0404() {
    // Part IV §10 rule 8: a well-formed statement in a block of the wrong
    // kind is E0404 (E0907 is `+>` or `<-` inside an expression).
    for (src, what) in [
        // `<-` and `on` in an analog block.
        ("analog for M { q <- 1; }", "q <- 1;"),
        ("analog for M { on e { } }", "on e { }"),
        // `+>` in a reaction (nested blocks too; `bound_step` is a function since code-clarity T107, `E0450` there).
        ("digital for M { on e { i(p, n) +> 1.0; } }", "i(p, n) +> 1.0;"),
        ("digital for M { on e { if a { i(p, n) +> 1.0; } } }", "i(p, n) +> 1.0;"),
        // In a closure outside a function.
        ("analog for M { let f = |x| { q <- x; }; }", "q <- x;"),
        ("digital for M { on e { let f = |x| { i(p, n) +> x; }; } }", "i(p, n) +> x;"),
        // In a module-body expression.
        ("module M() { let f = |x| { q <- x; }; }", "q <- x;"),
    ] {
        let found = ParsedFaults::codes(src);
        let at = src.find(what).expect("fixture holds its statement");
        assert!(found.contains(&("E0404", Span::new(at, at + what.len()))), "{src:?}: {found:?}");
        assert!(!found.iter().any(|(c, _)| *c == "E0121"), "{src:?}: {found:?}");
    }
    // Well-placed statements are clean.
    for src in [
        "analog for M { i(p, n) +> 1.0; bound_step(1.0); if a { j(p, n) +> 2.0; } }",
        "digital for M { on e { q <- 1; if a { q <- 2 after 1n; } } }",
    ] {
        let found = ParsedFaults::codes(src);
        assert!(found.is_empty(), "{src:?}: {found:?}");
    }
}

#[test]
fn an_on_every_inside_a_reaction_is_a_placement_in_a_reaction_body_e0350() {
    // mixed~98e4dc1b of the Book (chapter 9, part III §8.3.4): `on every(..) { .. }` written inside
    // another reaction places the event module `every` there (E0350); any other `on` in a reaction
    // stays E0404
    let src = "digital for M { on at(1u) { on every(0.0, 10u) { } } }";
    let found = ParsedFaults::codes(src);
    let at = src.find("on every(0.0, 10u) { }").expect("fixture holds its statement");
    assert_eq!(found, [("E0350", Span::new(at, at + "on every(0.0, 10u) { }".len()))], "{found:?}");
    let src = "digital for M { on at(1u) { on clk.rise() { } } }";
    assert!(ParsedFaults::codes(src).iter().all(|(code, _)| *code == "E0404"), "{:?}", ParsedFaults::codes(src));
    // the call anywhere in the event expression places the module: a conjunct, a parenthesis
    for event in ["every(0.0, 10u) && en", "en && every(0.0, 10u)", "(every(0.0, 10u))"] {
        let src = format!("digital for M {{ on at(1u) {{ on {event} {{ }} }} }}");
        let found = ParsedFaults::codes(&src);
        let at = src.find("on every").or_else(|| src.find("on en")).or_else(|| src.find("on (")).expect("fixture holds its statement");
        let end = at + format!("on {event} {{ }}").len();
        assert_eq!(found, [("E0350", Span::new(at, end))], "{src}: {found:?}");
    }
    let src = "digital for M { on at(1u) { on a && b { } } }";
    assert!(ParsedFaults::codes(src).iter().all(|(code, _)| *code == "E0404"), "{:?}", ParsedFaults::codes(src));
}

#[test]
fn an_emit_bang_reports_e0901_naming_the_function() {
    // part VI §19 and Appendix A.1 rule 4 (code-clarity T122): output is the function `emit`; `emit!(` is a macro
    // invocation, `E0901` at the invocation with the help "write `emit(…)`", in an expression, in a module body and
    // among the items of a file, the items after it still parsing
    for src in ["fn f() { emit!(\"hello\"); }", "module M() { emit!(\"hello\"); let x = 1.0; }", "emit!(\"hello\");\nmodule M() { }"] {
        let result = SourceParser::parse(src);
        let at = src.find("emit!(").expect("fixture holds its invocation");
        let found: Vec<_> = result.diagnostics.iter().map(|d| (d.code.to_string(), d.primary.0)).collect();
        assert_eq!(found.len(), 1, "{src:?}: {:?}", result.diagnostics);
        assert_eq!(found[0].0, "E0901".to_string(), "{src:?}");
        assert_eq!(found[0].1.start, at, "{src:?}");
        assert!(result.diagnostics[0].help.as_deref().is_some_and(|help| help.contains("write `emit(…)`")), "{src:?}: {:?}", result.diagnostics);
    }
}

#[test]
fn a_statement_outside_a_reaction_in_digital_reports_e0434() {
    let found = ParsedFaults::codes("digital for M { q <- 1; on e { } }");
    assert_eq!(found, [("E0434", Span::new(16, 23))]);
    // Inside a generation too.
    let found = ParsedFaults::codes("digital for M { for i in 0..2 { x = 1; } }");
    assert_eq!(found.first().map(|f| f.0), Some("E0434"), "{found:?}");
}

#[test]
fn module_forms_report_e0302_and_e0303() {
    // E0302: a result expression needs `-> T`.
    assert_eq!(ParsedFaults::codes("module M(a: Bit) { a }"), [("E0302", Span::new(19, 20))]);
    assert!(ParsedFaults::codes("module M(a: Bit) -> Bit { a }").is_empty());
    // E0303: a module in a block or a function.
    let found = ParsedFaults::codes("fn f() { module M() {} }");
    assert!(found.contains(&("E0303", Span::new(9, 22))), "{found:?}");
}

#[test]
fn ref09_ac1_item_stands_where_grammar_does_not_place() {
    // REF-09 AC 1: an item where the grammar does not place it is a parse error, `E0383` for an alias and `E0303` for a module;
    // `E0121` is the code of a carrier or a reaction in a `fn` body, `E0404` in another block.
    let cases = [
        // an alias and a module in a module body, a block and a function
        ("module M() { alias R = Resistor; }", "E0383"),
        ("analog for M { alias R = Resistor; }", "E0383"),
        ("fn f() { alias R = Resistor; }", "E0383"),
        ("module M() { module N() { } }", "E0303"),
        ("analog for M { module N() { } }", "E0303"),
        ("fn f() { module N() { } }", "E0303"),
        // a carrier and a reaction outside their blocks
        ("fn f() { signal s: Bit; }", "E0121"),
        ("fn f() { on e { } }", "E0121"),
        ("analog for M { on e { } }", "E0404"),
        // what only a file holds, in a block and a module body
        ("fn f() { nature N; }", "E0900"),
        ("module M() { nature N; }", "E0900"),
        ("fn f() { analog for M { } }", "E0900"),
        ("module M() { digital for N { } }", "E0900"),
        // the parts of an item among the items of a file
        ("signal s: Bit;", "E0900"),
        ("let x = 1;", "E0900"),
        ("on e { }", "E0900"),
        ("param r: f64;", "E0900"),
        // an `impl` and a `trait` hold functions and constants alone
        ("impl S { struct T { } }", "E0900"),
        ("trait Tr { enum E { A } }", "E0900"),
    ];
    for (source, code) in cases {
        let found = ParsedFaults::faults(source);
        assert!(found.first().is_some_and(|fault| fault.0 == code), "{source}: {code}, got {found:?}");
    }
    // the value items stand in a block of every kind
    for block in ["fn f() { ITEM }", "analog for M { ITEM }", "digital for M { on e { ITEM } }"] {
        for item in ["const N: u8 = 1;", "fn g() -> u8 { 1 }", "struct S { a: u8 }", "enum E { A, B }", "trait Tr { fn t(self) -> u8; }", "impl S { fn h(self) -> u8 { 1 } }", "use a::b;"] {
            let source = block.replacen("ITEM", item, 1);
            assert!(ParsedFaults::faults(&source).is_empty(), "{source}: {:?}", ParsedFaults::faults(&source));
        }
    }
}

#[test]
fn let_mut_in_a_module_body_is_e0903() {
    // VS-02 AC 2 (A.1, B.3.6): `mut` is a reserved word wherever it stands, a module body
    // included; the module-body rule `E0331` no longer exists.
    assert_eq!(ParsedFaults::codes("module M() { let mut x = 1; }"), [("E0903", Span::new(17, 20))]);
}

#[test]
fn the_markers_are_reserved_words_with_a_help_each() {
    // VS-02 AC 1 (B.3.6): `mut`, `ref` and `move` are each `E0903` at the word, once, and the help
    // names the plain form of that word.
    for (src, word, at, help) in [
        ("fn f() { let mut x = 0; }", "mut", 13, "let x"),
        ("fn f() { match v { ref y => { } _ => { } } }", "ref", 19, "plain name"),
        ("fn f() { let g = move |a| a; }", "move", 17, "|x| e"),
        ("fn f(mut x: u8) { }", "mut", 5, "let x"),
    ] {
        let r = SourceParser::parse(src);
        assert_eq!(r.diagnostics.len(), 1, "{src}: {:?}", r.diagnostics);
        let d = &r.diagnostics[0];
        assert_eq!((d.code.as_ref(), d.span()), ("E0903", Span::new(at, at + word.len())), "{src}");
        assert!(d.message.contains(&format!("`{word}`")), "{src}: {}", d.message);
        assert!(d.help.as_deref().is_some_and(|h| h.contains(help)), "{src}: {:?}", d.help);
    }
}

#[test]
fn e0102_and_e0331_are_raised_nowhere() {
    // VS-02 AC 3: both codes are retired (G.71); no source of the forms they named raises them.
    for src in [
        "module M() { let mut x = 1; }",
        "fn f() { let mut x = 1; }",
        "fn f(x: &mut u8) { }",
        "fn f() { let r = &mut x; }",
        "fn f(x: &u8) { }",
    ] {
        let found = ParsedFaults::codes(src);
        assert!(found.iter().all(|(code, _)| *code != "E0102" && *code != "E0331"), "{src}: {found:?}");
    }
}

#[test]
fn multiple_errors_in_source_order_with_partial_ast() {
    // MSLP-04 AC 3: three independent errors give three diagnostics, in
    // source order, and a partial AST that keeps every valid item.
    let src = "fn a() {}\nstruct { x: u8 }\nfn b() { let = 1; let y = 2; }\nconst C: u8 = ;\nfn d() {}";
    let r = SourceParser::parse(src);
    let spans: Vec<Span> = r.diagnostics.iter().map(|d| d.span()).collect();
    let at = |needle: &str| {
        let i = src.find(needle).unwrap();
        Span::new(i, i + needle.len())
    };
    assert_eq!(spans, [at("{ x: u8 }"), at("= 1;"), at(";\nfn d")].map(|s| Span::new(s.start, s.start + 1)), "{:?}", r.diagnostics);
    assert!(r.diagnostics.iter().all(|d| d.code == "E0900"), "{:?}", r.diagnostics);
    assert!(spans.windows(2).all(|w| w[0].start < w[1].start), "source order");

    use piperine_language::msl::ast::{SyntaxExpressionKind, ItemKind, SyntaxStatementKind};
    let fns: Vec<&str> = r
        .file
        .items
        .iter()
        .filter_map(|i| match &i.kind {
            ItemKind::Fn(f) => Some(f.name.name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(fns, ["a", "b", "d"], "the valid items survive");
    assert!(r.file.items.iter().any(|i| matches!(i.kind, ItemKind::Error)), "the broken items are error nodes");
    // `b` keeps the statement after its broken one.
    let ItemKind::Fn(b) = &r.file.items.iter().find(|i| matches!(&i.kind, ItemKind::Fn(f) if f.name.name == "b")).unwrap().kind
    else {
        unreachable!()
    };
    let body = b.body.as_ref().unwrap();
    assert!(matches!(&body.statements[0].kind, SyntaxStatementKind::Expression { expression: expr, .. } if matches!(expr.kind, SyntaxExpressionKind::Error)));
    assert!(matches!(body.statements[1].kind, SyntaxStatementKind::Let { .. }));

    // Errors inside one block are each reported, and the function stays.
    let r = SourceParser::parse("fn f() { let = 1; x +; let ok = 3; }");
    assert_eq!(r.diagnostics.len(), 2, "{:?}", r.diagnostics);
    assert_eq!(r.file.items.len(), 1);

    // Within a module body, a behavior block and a reaction.
    for src in [
        "module M(a: Bit) { r: ; s: f64; }\nfn later() {}",
        "analog for M { i(p, n) +> ; j(p, n) +> 1.0; }\nfn later() {}",
        "digital for M { on e { q <- ; r <- 1; } }\nfn later() {}",
        "nature N { potential: }\nfn later() {}",
    ] {
        let r = SourceParser::parse(src);
        assert_eq!(r.diagnostics.len(), 1, "{src:?}: {:?}", r.diagnostics);
        assert!(
            matches!(&r.file.items.last().unwrap().kind, ItemKind::Fn(f) if f.name.name == "later"),
            "{src:?}: the item after the error still parses"
        );
    }

    // A closing delimiter with no opener is skipped, once.
    let r = SourceParser::parse("}\nfn f() {}");
    assert_eq!(r.diagnostics.len(), 1);
    assert_eq!(r.diagnostics[0].message, "unmatched `}`");
    assert!(r.file.items.iter().any(|i| matches!(&i.kind, ItemKind::Fn(f) if f.name.name == "f")));
    // The module result is not mistaken for a broken item.
    assert!(SourceParser::parse("module M(a: Bit) -> Bit { r: f64; a }").diagnostics.is_empty());
}

#[test]
fn unexpected_token_names_found_and_expected() {
    // MSLP-04 AC 4: the message names the found token and what was expected.
    for (src, found, expected) in [
        ("fn f() { let x = 1 }", "`}`", "`;`"),
        ("const C: u8 = ;", "`;`", "expression"),
        ("fn f( { }", "`{`", "`)`"),
        ("struct S { a: u8, , }", "`,`", "identifier"),
        // a nature's name is an identifier; any body after it is the refusal of the nature body (§4), not this message
        ("nature ;", "`;`", "identifier"),
        ("fn f() {", "end of input", "`}`"),
    ] {
        let r = SourceParser::parse(src);
        let d = &r.diagnostics[0];
        assert_eq!(d.code, "E0900", "{src:?}");
        assert!(
            d.message.starts_with(&format!("unexpected {found}, expected ")) && d.message.contains(expected),
            "{src:?}: {}",
            d.message
        );
    }
    // The expected set is summarized: the dozens of operators that could
    // continue an expression collapse into one phrase, and no message lists
    // more than six alternatives.
    let r = SourceParser::parse("fn f() { let x = 1 }");
    assert_eq!(r.diagnostics[0].message, "unexpected `}`, expected `;` or an operator");
    for src in ["fn f() { let x = 1 }", "digital for M { on { } }", "struct S { a: u8, , }", "fn f( { }"] {
        for d in SourceParser::parse(src).diagnostics {
            let listed = d.message.split_once("expected ").map_or(0, |(_, rest)| rest.split(", ").count());
            assert!(listed <= 6, "{src:?}: {}", d.message);
        }
    }
}

#[test]
fn diagnostic_has_code_message_label_help() {
    // MSLP-04 AC 2: every diagnostic has a code, a one-line message, a
    // primary label at a span inside the source, and a help line naming the
    // correct form for each spec row (the generic E0900 syntax error has none).
    let deep = format!("const A: u8 = {}1{};", "[".repeat(300), "]".repeat(300));
    let fixtures = [
        ("E0910", deep.as_str()),
        ("E0101", "fn f() { let x: dyn T = 1; }"),
        ("E0121", "fn f() { x +> 1.0; }"),
        ("E0302", "module M(a: Bit) { a }"),
        ("E0303", "fn f() { module M() {} }"),
        ("E0903", "module M() { let mut x = 1; }"),
        ("E0404", "analog for M { q <- 1; }"),
        ("E0434", "digital for M { q <- 1; }"),
        ("E0901", "fn f() { println!(\"x\"); }"),
        ("E0902", "const A: f64 = 1e3m;"),
        ("E0903", "fn out() {}"),
        ("E0905", "const A: u8 = 'a';"),
        ("E0907", "fn f() { let x = a +> b; }"),
        ("E0900", "fn f( { }"),
    ];
    for (code, src) in fixtures {
        let r = SourceParser::parse(src);
        let d = r
            .diagnostics
            .iter()
            .find(|d| d.code == code)
            .unwrap_or_else(|| panic!("{src:?} does not report {code}: {:?}", r.diagnostics));
        assert!(!d.message.is_empty() && !d.message.contains('\n'), "{code}: message {:?}", d.message);
        assert!(!d.primary.1.is_empty(), "{code}: primary label text");
        assert!(d.span().start <= d.span().end && d.span().end <= src.len(), "{code}: span {:?}", d.span());
        assert!(!d.span().is_empty() || d.span().end == src.len(), "{code}: an empty label span away from the end");
        if code != "E0900" {
            assert!(d.help.as_deref().is_some_and(|h| !h.is_empty()), "{code}: help names the correct form");
        }
    }
    // Lexical errors come with the same shape.
    for (code, src) in [("E0900", "/* never closed"), ("E0900", "const A: &str = \"open")] {
        let r = SourceParser::parse(src);
        let d = r.diagnostics.iter().find(|d| d.code == code).expect(src);
        assert!(!d.message.is_empty() && !d.primary.1.is_empty() && d.help.is_some(), "{src:?}");
    }
}

#[test]
fn empty_source_empty_file() {
    // MSLP-06: an empty source is an empty file and no diagnostics; so is a
    // source of whitespace and comments.
    for src in ["", "   \n\t\n", "// just a comment\n/* and another */\n"] {
        let r = SourceParser::parse(src);
        assert!(r.file.items.is_empty() && r.file.inner_docs.is_empty(), "{src:?}");
        assert!(r.diagnostics.is_empty(), "{src:?}: {:?}", r.diagnostics);
    }
    let r = piperine_language::msl::parser::SourceParser::parse_bytes(b"");
    assert!(r.file.items.is_empty() && r.diagnostics.is_empty());
    // Inner doc comments alone make a file with docs and no items.
    let r = SourceParser::parse("//! The crate docs.\n");
    assert_eq!((r.file.inner_docs.len(), r.file.items.len(), r.diagnostics.len()), (1, 0, 0));
    // Invalid UTF-8: one diagnostic and no items.
    let r = piperine_language::msl::parser::SourceParser::parse_bytes(&[b'f', b'n', 0xff, 0xfe]);
    assert_eq!(r.diagnostics.len(), 1);
    assert!(r.file.items.is_empty());
}

// ---- one fixture per parse-phase error row (T13) -----------------------------------------------

/// A minimal source for one spec error row: `prefix + at + suffix`, where
/// `at` is the text the diagnostic must label (`E0xxx` at exactly that span).
struct Fixture {
    code: &'static str,
    prefix: String,
    at: &'static str,
    suffix: String,
}

#[test]
fn parse_phase_rows_report_their_codes() {
    // MSLP-04 AC 1: the minimal source of each parse-phase row reports that
    // row's code at the offending span.
    for f in Fixture::fixtures() {
        let src = format!("{}{}{}", f.prefix, f.at, f.suffix);
        let span = Span::new(f.prefix.len(), f.prefix.len() + f.at.len());
        let found = ParsedFaults::codes(&src);
        assert!(
            found.contains(&(f.code, span)),
            "{}: {:?} labels {span:?} ({:?}); found {found:?}",
            f.code,
            src,
            f.at
        );
    }
}

#[test]
fn every_parse_phase_row_has_a_fixture() {
    // A parse-phase row added to the spec without a fixture fails here.
    let spec = SpecErrorTable::spec_parse_phase_codes();
    assert!(spec.len() >= 16, "the spec's tables list at least the 14 rows and E0900/E0910 (E0908 retired by explicit-unknowns): {spec:?}");
    let covered: std::collections::BTreeSet<String> = Fixture::fixtures().iter().map(|f| f.code.to_string()).collect();
    let missing: Vec<&String> = spec.difference(&covered).collect();
    assert!(missing.is_empty(), "parse-phase rows without a fixture: {missing:?}");
    // And a fixture for a code the spec does not list as `parse` is stale.
    let stale: Vec<&String> = covered.difference(&spec).collect();
    assert!(stale.is_empty(), "fixtures for codes that are not parse-phase rows: {stale:?}");
}

#[test]
fn rendered_output_is_miette_graphical() {
    // MSLP-04 AC 5: a rendered diagnostic is a miette graphical report that
    // shows the code, the source line, the underline at the span and the
    // help line. One diagnostic per family: E0907 (a context error),
    // E0900 (a syntax error) and E0902 (a lexical error).
    for (code, src) in [
        ("E0907", "fn f() { let x = a +> b; }"),
        ("E0900", "}\nfn f() {}"),
        ("E0902", "const A: f64 = 1e3m;"),
    ] {
        let r = SourceParser::parse(src);
        let d = r.diagnostics.iter().find(|d| d.code == code).unwrap_or_else(|| panic!("{code}: {:?}", r.diagnostics));
        let out = d.render("model.msl", src);
        let lines: Vec<&str> = out.lines().collect();

        // The code, on its own line, and the message under the error mark.
        assert!(lines.iter().any(|l| l.trim() == code), "{code}: code line in\n{out}");
        assert!(out.contains(&format!("× {}", d.message)), "{code}: message in\n{out}");
        // The file name with the line and column of the span start.
        let (line_no, col) = {
            let before = &src[..d.span().start];
            (before.matches('\n').count() + 1, before.len() - before.rfind('\n').map_or(0, |i| i + 1) + 1)
        };
        assert!(out.contains(&format!("[model.msl:{line_no}:{col}]")), "{code}: location in\n{out}");

        // The source line, then, under the span, an underline as long as the span.
        let src_line = src.lines().nth(line_no - 1).unwrap();
        let at = lines
            .iter()
            .position(|l| l.contains("│") && l.ends_with(src_line))
            .unwrap_or_else(|| panic!("{code}: source line in\n{out}"));
        let start_in_line = lines[at].chars().count() - src_line.chars().count() + (col - 1);
        let underline: Vec<char> = lines[at + 1].chars().collect();
        assert!(underline.contains(&'·'), "{code}: an underline row follows the source line:\n{out}");
        let marks = |c: &char| matches!(c, '─' | '┬' | '┴' | '┼');
        let first = underline.iter().position(marks).unwrap_or_else(|| panic!("{code}: underline in\n{out}"));
        assert_eq!(first, start_in_line, "{code}: the underline starts at the span:\n{out}");
        let run = underline[first..].iter().take_while(|c| marks(c)).count();
        assert_eq!(run, d.span().len(), "{code}: the underline is the span's length:\n{out}");
        // The label text hangs off the underline.
        assert!(lines[at + 2].contains(&d.primary.1), "{code}: label text in\n{out}");

        // The help line.
        let help = d.help.as_deref().unwrap_or_else(|| panic!("{code}: this diagnostic names its fix"));
        assert!(lines.iter().any(|l| l.trim() == format!("help: {help}")), "{code}: help in\n{out}");
    }
}

#[test]
fn keyword_diagnostics_cover_both_halves_of_e0903() {
    // Appendix A row E0903: "a keyword used as an identifier, or a Rust
    // keyword where no production accepts it". Every unused Rust keyword,
    // and the path keywords as bindings.
    for kw in ["type", "static", "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen"] {
        let src = format!("fn f() {{ {kw} 1; }}");
        let found = ParsedFaults::codes(&src);
        assert_eq!(found.first(), Some(&("E0903", Span::new(9, 9 + kw.len()))), "{kw}: {found:?}");
    }
    for (src, at, len) in [
        ("fn f() { let self = 1; }", 13, 4),
        ("fn f() { let Self = 1; }", 13, 4),
        ("fn f() { let super = 1; }", 13, 5),
        ("fn f() { let crate = 1; }", 13, 5),
        ("fn f() { for self in x {} }", 13, 4),
        ("fn f() { let (a, self) = t; }", 17, 4),
    ] {
        let found = ParsedFaults::codes(src);
        assert_eq!(found, vec![("E0903", Span::new(at, at + len))], "{src:?}");
    }
    // As a path segment or a constructor the same words stay valid.
    let r = SourceParser::parse("impl S { fn f(self) -> Self { Self { a: self.a } } fn g() -> u8 { crate::x + super::y } }");
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
}

#[test]
fn unclosed_delimiter_is_reported_at_the_opener() {
    // The fault is the opening delimiter, not the end of the file: the
    // primary label sits on it, a second label on what met it first.
    let src = "fn f() { g(1, 2; h(3); }";
    let r = SourceParser::parse(src);
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let d = &r.diagnostics[0];
    assert_eq!((&*d.code, d.span()), ("E0900", Span::new(10, 11)));
    assert_eq!(d.secondary.first().map(|(s, _)| *s), Some(Span::new(23, 24)), "{d:?}");
    assert!(d.message.contains("expected `)`"), "{}", d.message);

    // At the end of input the second label is the end.
    let r = SourceParser::parse("fn f() { let x = 1;");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert_eq!(r.diagnostics[0].span(), Span::new(7, 8));
    assert!(r.diagnostics[0].message.starts_with("unexpected end of input, expected `}`"));

    // Source order: the unclosed `[` of the first function precedes the later
    // function's own error, though the parser ran to the end of the file.
    let src = "fn f() { let x = [1, 2; let y = 3; }\nfn g() { let = 1; }";
    let found = ParsedFaults::codes(src);
    let at = src.find('[').unwrap();
    assert_eq!(found.first(), Some(&("E0900", Span::new(at, at + 1))), "{found:?}");
    let later = src.find("= 1; }").unwrap();
    assert!(found.contains(&("E0900", Span::new(later, later + 1))), "{found:?}");
    assert!(found.windows(2).all(|w| w[0].1.start <= w[1].1.start));
    assert_eq!(found.len(), 2, "{found:?}");
}

#[test]
fn one_fault_is_one_diagnostic() {
    // No second error after the end of input for a fault already reported.
    for src in [
        "fn f() { let s = \"abc",
        "fn f() {\n/* abc\n}",
        "fn a() {}\nfn f() { let s = \"abc\nfn g() {}",
    ] {
        let found = ParsedFaults::codes(src);
        assert_eq!(found.len(), 1, "{src:?}: {found:?}");
    }
    // A generation `if` in a digital block takes an `else`; the statement in
    // it is E0434 alone.
    let src = "digital for M { if c { on e {} } else { y = 2; } }";
    let at = src.find("y = 2;").unwrap();
    assert_eq!(ParsedFaults::codes(src), vec![("E0434", Span::new(at, at + 6))]);
}

#[test]
fn fields_in_the_head_of_a_body_are_one_e0900_at_the_colon() {
    // §1.5.17: a struct expression or a param block in a head is written in parentheses; the parser reads on at the brace of the
    // body, so the `else` and the rest of the condition are no second fault
    // (`@` marks the `:` of the field)
    for marked in [
        "fn f(a: A) -> u8 { if a == A { x@ 1 } { 1 } else { 0 } }",
        "analog for Line { if Gain(v(a)) { k@ 2.0 } > 0.0 { i(a, gnd) +> v(a); } }",
        "fn f(a: A) -> u8 { if a == A { x@ B { y: 1 } } { 1 } else { 0 } }",
        "fn f(a: A) { while a == A { x@ 1 } { g(); } }",
        "fn f(a: A) { for k in A { x@ 1 } { g(k); } }",
        "fn f(a: A) -> u8 { match A { x@ 1 } { _ => 1 } }",
        "module M() { if n == A { x@ 1 } { signal s: Bit; } else { signal t: Bit; } }",
        "module M() { for k in A { x@ 1 } { signal s: Bit; } }",
        "digital for M { if n == A { x@ 1 } { on e { } } }",
        "digital for M { on changed(A { x: 1 }) { q <- 1; } on rise(c) == A { x@ 1 } { q <- 1; } }",
    ] {
        let colon = marked.find('@').expect("the mark");
        let form = marked.replace('@', ":");
        assert_eq!(ParsedFaults::codes(&form), [("E0900", Span::new(colon, colon + 1))], "{form}");
    }
    // in parentheses it is a value, and a fault inside the body is still that fault alone
    assert!(ParsedFaults::codes("fn f(a: A) -> u8 { if (a == A { x: 1 }) { 1 } else { 0 } }").is_empty());
    assert_eq!(ParsedFaults::codes("fn f(a: bool) { if a { x: 1 } }").len(), 1);
    // a param in a generation is a body that begins the same way: the checker refuses it (`E0322`, §8.1.20), not the parser
    assert!(ParsedFaults::codes("module M() { if n == 2 { x: f64 = 1.0; } else { y: f64 = 1.0; } }").is_empty());
}

#[test]
fn comparisons_do_not_chain() {
    // Rust 2024 makes `==`, `!=`, `<`, `<=`, `>`, `>=` one non-associative
    // level: a chain is an error, a parenthesized one is not.
    for src in ["a < b < c", "a == b == c", "a <= b > c", "a != b < c", "a as u8 < b"] {
        let (_, diags) = ExpressionGrammar::parse(src);
        assert!(!diags.is_empty() && diags.iter().all(|d| d.code == "E0900"), "{src:?}: {diags:?}");
    }
    for src in ["(a < b) == (c < d)", "a == b && c < d", "a < b || c > d", "a as u8 > b as u8"] {
        let (_, diags) = ExpressionGrammar::parse(src);
        assert!(diags.is_empty(), "{src:?}: {diags:?}");
    }
}

#[test]
fn raw_identifier_of_another_word_is_e0900() {
    // POL-10 AC 2: `r#` before any word but the seven added keywords is one
    // E0900 that lists the seven; `r#out` itself is accepted.
    for word in ["type", "in", "foo"] {
        let src = format!("const X: u8 = r#{word};");
        let r = SourceParser::parse(&src);
        assert_eq!(r.diagnostics.len(), 1, "{src}: {:?}", r.diagnostics);
        let d = &r.diagnostics[0];
        assert_eq!(d.code, "E0900", "{src}");
        for seven in ["module", "nature", "signal", "on", "out", "flip", "after"] {
            assert!(d.message.contains(seven), "{src}: {}", d.message);
        }
        let at = src.find("r#").unwrap();
        assert_eq!(d.span().start, at, "{src}");
    }
    let ok = SourceParser::parse("const r#out: u8 = 1;");
    assert!(ok.diagnostics.is_empty(), "{:?}", ok.diagnostics);
}

#[test]
fn dangling_doc_comment_has_its_own_message() {
    // POL-12 AC 2: a doc comment followed by `}` or the end of input is one
    // E0900 labelled at the comment, saying it documents nothing.
    for (src, comment) in [
        ("fn f() { let x = 1; /// nothing\n}", "/// nothing"),
        ("fn f() { /// only\n}", "/// only"),
        ("const X: u8 = 1;\n/// nothing", "/// nothing"),
        ("module M() { signal a: u8; /// last\n}", "/// last"),
    ] {
        let r = SourceParser::parse(src);
        assert_eq!(r.diagnostics.len(), 1, "{src:?}: {:?}", r.diagnostics);
        let d = &r.diagnostics[0];
        assert_eq!(d.code, "E0900", "{src:?}");
        assert!(d.message.contains("documents nothing"), "{src:?}: {}", d.message);
        let at = src.find(comment).unwrap();
        assert_eq!(d.span().start, at, "{src:?}");
        assert_eq!(d.span().end, at + comment.len(), "{src:?}");
    }
}

#[test]
fn commit_target_must_be_a_place() {
    // POL-14 AC 1: seven non-places (a tuple index is none: B.3.2 `place` has `.IDENT` only) give one E0900 over the left side; four places are clean.
    for lhs in ["-q", "a + b", "f(q)", "q.x()", "q as u8", "q.0", "a.b.1"] {
        let src = format!("digital for M {{ on e {{ {lhs} <- 1; }} }}");
        let found = ParsedFaults::faults(&src);
        assert_eq!(found.len(), 1, "{lhs}: {found:?}");
        assert_eq!((found[0].0.as_str(), found[0].1.as_str()), ("E0900", lhs), "{lhs}");
        assert!(found[0].2.starts_with("expected a place"), "{}", found[0].2);
        for named in ["carrier", "`x[i]`", "`x.f`"] {
            assert!(found[0].2.contains(named), "{named} in {}", found[0].2);
        }
        // The commit stays in the tree, its left side as written.
        let file = SourceParser::parse(&src).file;
        let piperine_language::msl::ast::ItemKind::Behavior(b) = &file.items[0].kind else { panic!("{file:?}") };
        let piperine_language::msl::ast::BehaviorBody::Digital(items) = &b.body else { panic!() };
        let piperine_language::msl::ast::DigitalItemKind::Reaction(r) = &items[0].kind else { panic!("{items:?}") };
        assert!(
            matches!(&r.body.statements[0].kind, piperine_language::msl::ast::SyntaxStatementKind::Commit { place, .. } if place.span.0.end - place.span.0.start == lhs.len()),
            "{lhs}: {:?}",
            r.body.statements
        );
    }
    for lhs in ["q", "q[0]", "st.n", "a.b[2].c"] {
        let src = format!("digital for M {{ on e {{ {lhs} <- 1; }} }}");
        assert!(ParsedFaults::faults(&src).is_empty(), "{lhs}: {:?}", ParsedFaults::faults(&src));
    }
}

#[test]
fn parenthesized_place_is_rejected_in_both_forms() {
    // POL-14 AC 2: a definition and a commit alike.
    for src in ["module M() { (q) = 1; }", "digital for M { on e { (q) <- 1; } }"] {
        let found = ParsedFaults::faults(src);
        assert_eq!(found.len(), 1, "{src}: {found:?}");
        assert_eq!((found[0].0.as_str(), found[0].1.as_str()), ("E0900", "(q)"), "{src}");
        assert!(found[0].2.starts_with("expected a place"), "{}", found[0].2);
    }
    assert!(ParsedFaults::faults("module M() { q.f[1] = 1; }").is_empty());
    // The definition rejects a tuple index too, so both forms agree.
    assert_eq!(ParsedFaults::faults("module M() { q.0 = 1; }").len(), 1);
}

#[test]
fn signal_outside_a_module_body_is_e0404() {
    // POL-14 AC 3: `signal` in `analog`, a reaction or a closure outside a function.
    for src in [
        "analog for M { signal t: E; }",
        "digital for M { on e { signal t: E; } }",
        "module M() { let f = || { signal t: E; }; }",
    ] {
        assert_eq!(ParsedFaults::only(src), ("E0404".into(), "signal t: E;".into(), true), "{src}");
    }
}

#[test]
fn behavior_statements_in_a_module_body_are_e0404() {
    // POL-14 AC 4: one diagnostic each, over the statement, with a help.
    for stmt in ["q <- 1;", "i(a) +> 1.0;", "on e { }", "bound_step(1.0);"] {
        let src = format!("module M() {{ {stmt} }}");
        assert_eq!(ParsedFaults::only(&src), ("E0404".into(), stmt.into(), true), "{src}");
    }
    // A module body that is only items stays clean.
    assert!(ParsedFaults::faults("module M() { signal s: Bit; q = 1; }").is_empty());
}

#[test]
fn function_body_reports_e0121_only() {
    // POL-14 AC 5: the four forms in a `fn` body, closures inside it included (`bound_step` left the list with
    // code-clarity T107: a function, judged by its class).
    for stmt in ["x +> 1.0;", "q <- 1;", "on e { }", "signal s: E;"] {
        for src in [format!("fn f() {{ {stmt} }}"), format!("fn f() {{ let g = || {{ {stmt} }}; }}")] {
            let found = ParsedFaults::faults(&src);
            assert_eq!(found.len(), 1, "{src}: {found:?}");
            assert_eq!(found[0].0, "E0121", "{src}");
        }
    }
}

#[test]
fn pub_on_a_behavior_block_is_e0900() {
    // POL-14 AC 6: one E0900 at `pub` with a help; the block is still a Behavior item.
    for src in ["pub analog for M { }", "pub digital for M { }"] {
        let r = SourceParser::parse(src);
        assert_eq!(r.diagnostics.len(), 1, "{src}: {:?}", r.diagnostics);
        let d = &r.diagnostics[0];
        assert_eq!(d.code, "E0900");
        assert_eq!(d.span(), Span::new(0, 3), "{src}");
        assert!(d.help.as_deref().is_some_and(|h| h.contains("visibility")), "{:?}", d.help);
        assert_eq!(r.file.items.len(), 1, "{src}");
        assert!(matches!(r.file.items[0].kind, piperine_language::msl::ast::ItemKind::Behavior(_)), "{src}");
    }
    assert!(ParsedFaults::faults("analog for M { }").is_empty());
}

#[test]
fn forms_outside_the_grammar_are_parse_errors() {
    // POL-14 AC 7: one E0900 for each.
    for src in ["nature A { }", "module M() { signal g: (Bit, Bit); }", "module M() { signal h: (Bit,); }"] {
        let found = ParsedFaults::faults(src);
        assert_eq!(found.len(), 1, "{src}: {found:?}");
        assert_eq!(found[0].0, "E0900", "{src}");
    }
    // The same in a block statement.
    assert_eq!(ParsedFaults::faults("analog for M { signal h: (Bit,); }").iter().filter(|f| f.0 == "E0900").count(), 1);
    // A reference is its own removed form (B.3.6), not a sigtype fault.
    assert_eq!(ParsedFaults::faults("module M() { signal h: &Bit; }").iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["E0101"]);
    // A port of value type `(Bit, Bit)` is unaffected: only `signal` uses a sigtype.
    assert!(ParsedFaults::faults("module M(a: (Bit, Bit)) { }").is_empty());
    // Carrier types stay clean.
    assert!(ParsedFaults::faults("module M() { signal a: Bit; signal b: flip Stream<T>; signal c: [Bit; 4]; }").is_empty());
}

// ---- the removed Rust forms of B.3.6 (POL-09 AC 5 to 7) ---------------------------------------

/// One removed form: the start of its B.3.6 first cell, a source that uses it
/// once, the code of its row, a phrase its message holds (it names the form)
/// and a phrase its help holds (it names what to write instead).
struct Removed {
    row: &'static str,
    source: &'static str,
    code: &'static str,
    message: &'static str,
    help: &'static str,
}

const REMOVED: &[Removed] = &[
    Removed::removed("type aliases", "type T = f64;", "E0903", "type aliases are not part of the language", "write the type out"),
    Removed::removed("associated types", "trait Tr { type X; }", "E0903", "associated types are not part of the language", "name the type where it is used"),
    Removed::removed("associated types", "impl Tr for S { type X = u8; }", "E0903", "associated types are not part of the language", "name the type where it is used"),
    Removed::removed("`static` items", "static X: u8 = 1;", "E0903", "`static` items are not part of the language", "`const`"),
    Removed::removed("trait-bound `where` clauses", "fn f<T>(x: T) where T: Tr { }", "E0900", "trait-bound `where` clauses are not part of the language", "<T: Tr>"),
    Removed::removed("`impl Trait` types", "fn f(x: impl Tr) { }", "E0900", "`impl Trait` types are not part of the language", "<T: Tr>"),
    Removed::removed("qualified paths", "fn f() { let x: <T as Tr>::X = 1; }", "E0900", "qualified paths are not part of the language", "T::X"),
    Removed::removed("qualified paths", "fn f() { let x = <T as Tr>::g(); }", "E0900", "qualified paths are not part of the language", "T::X"),
    Removed::removed("restricted visibility", "pub(crate) fn f() { }", "E0900", "restricted visibility is not part of the language", "`pub`"),
    Removed::removed("restricted visibility", "pub(super) struct S;", "E0900", "restricted visibility is not part of the language", "`pub`"),
    Removed::removed("loop labels", "fn f() { 'a: loop { } }", "E0905", "loop labels are not part of the language", "restructure the loop"),
    Removed::removed("loop labels", "fn f() { loop { break 'a; } }", "E0905", "loop labels are not part of the language", "restructure the loop"),
    Removed::removed("references and borrows", "impl S { fn h(&self) { } }", "E0101", "references and borrows are not part of the language", "write `self`"),
    Removed::removed("references and borrows", "impl S { fn h(&mut self) { } }", "E0101", "references and borrows are not part of the language", "write `self`"),
    Removed::removed("references and borrows", "fn f(x: &u8) { }", "E0101", "references and borrows are not part of the language", "pass the value itself"),
    Removed::removed("references and borrows", "fn f(x: &mut [u8; 2]) { }", "E0101", "references and borrows are not part of the language", "every value is copied"),
    Removed::removed("references and borrows", "fn f() { let x = &a; }", "E0101", "references and borrows are not part of the language", "pass the value itself"),
    Removed::removed("references and borrows", "fn f() { let x = &&a; }", "E0101", "references and borrows are not part of the language", "pass the value itself"),
    Removed::removed("references and borrows", "fn f() { let x = &mut a; }", "E0101", "references and borrows are not part of the language", "pass the value itself"),
    Removed::removed("references and borrows", "fn f() { let x = *a; }", "E0101", "references and borrows are not part of the language", "pass the value itself"),
    Removed::removed("references and borrows", "fn f() { match v { &p => { } _ => { } } }", "E0101", "references and borrows are not part of the language", "pass the value itself"),
    Removed::removed("pattern parameters", "fn f((a, b): (u8, u8)) { }", "E0900", "pattern parameters are not part of the language", "a plain name"),
    Removed::removed("the markers `mut`, `ref` and `move`", "fn f(mut x: u8) { }", "E0903", "`mut` is a reserved keyword", "`let x`"),
    Removed::removed("the markers `mut`, `ref` and `move`", "fn f() { let mut x = 0; }", "E0903", "`mut` is a reserved keyword", "`let x`"),
    Removed::removed("the markers `mut`, `ref` and `move`", "fn f() { match v { ref y => { } _ => { } } }", "E0903", "`ref` is a reserved keyword", "plain name"),
    Removed::removed("the markers `mut`, `ref` and `move`", "fn f() { let g = move |a| a; }", "E0903", "`move` is a reserved keyword", "`|x| e`"),
    Removed::removed("half-open range patterns", "fn f() { match x { ..5 => { } _ => { } } }", "E0900", "half-open range patterns are not part of the language", "`..=x`"),
    Removed::removed("a leading `::`", "fn f() { let x = ::a::b; }", "E0900", "a leading `::` is not part of the language", "a path from a name in scope"),
    Removed::removed("a leading `::`", "use ::a::b;", "E0900", "a leading `::` is not part of the language", "a path from a name in scope"),
    Removed::removed("a leading `::`", "use ::a::{b, c};", "E0900", "a leading `::` is not part of the language", "a path from a name in scope"),
    Removed::removed("trait-bound `where` clauses", "struct S<T> where T: Tr { a: T }", "E0900", "trait-bound `where` clauses are not part of the language", "<T: Tr>"),
    Removed::removed("trait-bound `where` clauses", "impl<T> S<T> where T: Tr { }", "E0900", "trait-bound `where` clauses are not part of the language", "<T: Tr>"),
    Removed::removed("trait-bound `where` clauses", "impl<T> Tr for S<T> where T: Tr { }", "E0900", "trait-bound `where` clauses are not part of the language", "<T: Tr>"),
    Removed::removed("trait-bound `where` clauses", "trait Tr<T> where T: U { }", "E0900", "trait-bound `where` clauses are not part of the language", "<T: Tr>"),
    Removed::removed("trait-bound `where` clauses", "enum E<T> where T: Tr { A }", "E0900", "trait-bound `where` clauses are not part of the language", "<T: Tr>"),
    Removed::removed("named function-pointer parameters", "fn f(p: fn(x: f64) -> f64) { }", "E0900", "named function-pointer parameters are not part of the language", "`fn(f64) -> f64`"),
    Removed::removed("named function-pointer parameters", "fn f() -> fn(x: f64) { }", "E0900", "named function-pointer parameters are not part of the language", "`fn(f64) -> f64`"),
    Removed::removed("attributes and doc comments on a generic parameter", "fn f(/// x\n y: f64) { }", "E0900", "attributes and doc comments on generic parameters", "on the item"),
    Removed::removed("attributes and doc comments on a generic parameter", "fn f<#[a] T>() { }", "E0900", "attributes and doc comments on generic parameters", "on the item"),
    Removed::removed("attributes and doc comments on a generic parameter", "fn f<\n/// x\nT>() { }", "E0900", "attributes and doc comments on generic parameters", "on the item"),
    Removed::removed("attributes and doc comments on a generic parameter", "fn f() { S { #[a] x: 1 }; }", "E0900", "attributes and doc comments on generic parameters", "on the item"),
    Removed::removed("attributes and doc comments on a generic parameter", "fn f() { S { /// d\n x: 1 }; }", "E0900", "attributes and doc comments on generic parameters", "on the item"),
    Removed::removed("inner attributes", "#![allow(x)] fn f() { }", "E0900", "inner attributes are not part of the language", "an outer attribute"),
    Removed::removed("the never type", "fn f() -> ! { }", "E0900", "the never type is not part of the language", "a unit return type"),
    Removed::removed("raw-pointer types", "fn f(p: *const u8) { }", "E0900", "raw-pointer types are not part of the language", "a value or an array"),
    Removed::removed("raw-pointer types", "fn f(p: *mut u8) { }", "E0900", "raw-pointer types are not part of the language", "a value or an array"),
    Removed::removed("`union` items", "union U { a: u8 }", "E0900", "`union` items are not part of the language", "`struct`"),
    Removed::removed("`extern` blocks", "extern \"C\" { fn f(); }", "E0900", "`extern` blocks are not part of the language", "`extern \"C\" fn`"),
    Removed::removed("`const fn`", "const fn f() { }", "E0900", "`const fn` is not part of the language", "write `fn`"),
    Removed::removed("`const fn`", "pub const fn f(x: u8) -> u8 { x }", "E0900", "`const fn` is not part of the language", "write `fn`"),
    Removed::removed("`extern crate` items", "extern crate util;", "E0900", "`extern crate` is not part of the language", "[dependencies]"),
];

#[test]
fn eval04_ac2_keyword_const_written_before_fn_report_parse() {
    // EVAL-04 AC 2 (B.3.6): `const` before `fn` is `E0900` at the keyword, once, and the function still parses; a `const` item is not it.
    assert_eq!(ParsedFaults::codes("const fn f() { }"), [("E0900", Span::new(0, 5))]);
    assert_eq!(ParsedFaults::codes("pub const fn f() { }"), [("E0900", Span::new(4, 9))]);
    assert_eq!(ParsedFaults::codes("impl S { const fn h(self) { } }"), [("E0900", Span::new(9, 14))]);
    assert!(ParsedFaults::faults("const A: u32 = 1; fn f() { }").is_empty());
}

#[test]
fn removed_rust_forms_report_targeted_messages() {
    // POL-09 AC 5: one diagnostic per use, the code of its row, a message that
    // names the form and a help that names what to write instead.
    for r in REMOVED {
        let parsed = SourceParser::parse(r.source);
        assert_eq!(parsed.diagnostics.len(), 1, "{}: {:?}", r.source, parsed.diagnostics);
        let d = &parsed.diagnostics[0];
        assert_eq!(d.code, r.code, "{}", r.source);
        assert!(d.message.contains(r.message), "{}: message {:?} lacks {:?}", r.source, d.message, r.message);
        assert!(d.help.as_deref().is_some_and(|h| h.contains(r.help)), "{}: help {:?} lacks {:?}", r.source, d.help, r.help);
    }
    // The existing spans of `type` and `static` hold: the keyword.
    assert_eq!(ParsedFaults::codes("type A = u8;"), [("E0903", Span::new(0, 4))]);
    assert_eq!(ParsedFaults::codes("static X: u8 = 1;"), [("E0903", Span::new(0, 6))]);
    // Forms next to a removed one stay accepted.
    for src in [
        "impl S { fn h(self) { } }",
        "pub fn f() { }",
        "fn f(x: u8) -> f64 { 1.0 }",
        "fn f() { match x { 1..=5 => { } _ => { } } }",
        "fn f() { let x = a::b; }",
        "#[derive(Repr)] struct S;",
        "extern \"C\" fn f();",
        "fn f<T: Tr>(x: T) { }",
        "fn f() { let a = 1 - 1; let g = x * 2; }",
        "fn f() { let a = x && !y; g(a & -b); let c = a * (b); }",
        "fn f(p: fn(f64) -> f64) { }",
    ] {
        let found = ParsedFaults::faults(src);
        assert!(found.is_empty(), "{src}: {found:?}");
    }
}

#[test]
fn every_error_code_row_has_a_fixture() {
    // POL-09 AC 6: one fixture at least per row of B.3.6, matched by the first cell.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec/appendix_b_grammar.md");
    let text = std::fs::read_to_string(path).expect("appendix B is UTF-8");
    let sec = text.split("### B.3.6").nth(1).and_then(|s| s.split("\n## ").next()).expect("B.3.6");
    let cells: Vec<&str> = sec
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| Form") && !l.starts_with("| ---"))
        .filter_map(|l| l.trim_matches('|').split('|').next())
        .map(str::trim)
        .collect();
    assert_eq!(cells.len(), 22, "{cells:?}");
    for cell in &cells {
        assert!(REMOVED.iter().any(|r| cell.starts_with(r.row)), "B.3.6 row `{cell}` has no fixture");
    }
    for r in REMOVED {
        assert!(cells.iter().any(|c| c.starts_with(r.row)), "fixture `{}` matches no row of B.3.6", r.row);
    }
}

#[test]
fn every_reference_form_is_e0101_once() {
    // VS-01 AC 1 (B.3.6): each reference form is `E0101` at the form, once, with a help that says to
    // pass the value itself; a receiver's help says `self`.
    for (src, at, form) in [
        ("fn f(x: &u8) { }", 8, "&"),
        ("fn f(x: &mut u8) { }", 8, "&mut"),
        ("fn f(x: &&u8) { }", 8, "&&"),
        ("fn f() { let y = &x; }", 17, "&"),
        ("fn f() { let y = &&x; }", 17, "&&"),
        ("fn f() { let y = &mut x; }", 17, "&mut"),
        ("fn f() { let y = *x; }", 17, "*"),
        ("fn f() { match v { &p => { } _ => { } } }", 19, "&"),
        ("impl S { fn h(&self) { } }", 14, "&self"),
        ("impl S { fn h(&mut self) { } }", 14, "&mut self"),
    ] {
        let r = SourceParser::parse(src);
        let hits: Vec<_> = r.diagnostics.iter().filter(|d| d.code == "E0101").collect();
        assert_eq!(hits.len(), 1, "{src}: {:?}", r.diagnostics);
        assert_eq!(r.diagnostics.len(), 1, "{src}: nothing else is reported: {:?}", r.diagnostics);
        let d = hits[0];
        let expected = if form.ends_with("self") { (at, at + form.len()) } else { (at, at + form.len()) };
        assert_eq!((d.span().start, d.span().end), expected, "{src}");
        let help = d.help.as_deref().unwrap_or_default();
        assert!(help.contains(if form.ends_with("self") { "`self`" } else { "pass the value itself" }), "{src}: {help}");
    }
}

#[test]
fn a_lifetime_is_e0905_static_included() {
    // VS-01 AC 2 (A.6): a lifetime is a token of a dropped class, `'static` as any other.
    for (src, at, lifetime) in [
        ("const A: &'static str = \"a\";", 10, "'static"),
        ("fn f(x: &'a u8) { }", 9, "'a"),
        ("fn f<'a>() { }", 5, "'a"),
    ] {
        let r = SourceParser::parse(src);
        let d = r.diagnostics.iter().find(|d| d.code == "E0905").unwrap_or_else(|| panic!("{src}: {:?}", r.diagnostics));
        assert_eq!((d.span().start, d.span().end), (at, at + lifetime.len()), "{src}");
        assert_eq!(r.diagnostics.iter().filter(|d| d.code == "E0905").count(), 1, "{src}");
    }
}

#[test]
fn a_slice_type_does_not_parse() {
    // VS-01 AC 3 (B.3.7): `[T]` is no type; an array type has its length.
    for src in ["fn f(x: [u8]) { }", "const A: [f64] = x;", "fn f() -> [Bit] { }"] {
        let r = SourceParser::parse(src);
        assert!(r.diagnostics.iter().any(|d| d.code == "E0900"), "{src}: {:?}", r.diagnostics);
    }
    assert!(ParsedFaults::faults("fn f(x: [u8; 2]) { }").is_empty());
}

#[test]
fn binary_ampersand_and_star_still_parse() {
    // VS-01 AC 4: the operand position decides; the binary operators are not references.
    for src in [
        "fn f() { let c = a & -b; }",
        "fn f() { let c = a && !b; }",
        "fn f() { let c = a * (b); }",
        "fn f() { let c = (a) & (b) && c * d; }",
        "fn f() { let c = a & b & c; }",
        "fn f() { let c = x.y & z[1] * w(2); }",
    ] {
        let found = ParsedFaults::faults(src);
        assert!(found.is_empty(), "{src}: {found:?}");
    }
}

#[test]
fn body_let_annotation_has_its_own_message() {
    // POL-09 AC 7: one E0900 that says a body `let` takes no type annotation.
    let src = "module M() { let y: f64 = 1.0; }";
    let found = ParsedFaults::faults(src);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "E0900");
    assert!(found[0].2.contains("body `let` takes no type annotation"), "{}", found[0].2);
    // A `let` in a function keeps its annotation.
    assert!(ParsedFaults::faults("fn f() { let y: f64 = 1.0; }").is_empty());
}

/// A flat chain of `n` links, as `flat_source` builds it.
const FLAT: &[&str] = &["sum", "method calls", "casts", "else-if arms", "try"];

#[test]
fn flat_chains_up_to_4096_links_are_not_nesting() {
    // POL-15 AC 2: 4096 links parse clean; print, build and to_ast finish on
    // an 8 MiB debug stack.
    let handle = std::thread::Builder::new()
        .stack_size(8 << 20)
        .spawn(|| {
            for kind in FLAT {
                let src = ChainSource::flat_source(kind, 4096);
                let r = SourceParser::parse(&src);
                assert!(r.diagnostics.is_empty(), "{kind}: {:?}", r.diagnostics.iter().take(2).collect::<Vec<_>>());
                let printed = piperine_language::msl::SyntaxPrinter::print(&r.file);
                assert!(printed.len() > 4096, "{kind}");
                let design = piperine_language::pom::Design::builder().source("f.msl", src.as_str()).build();
                for file in design.files() {
                    let _ = file.to_ast();
                }
            }
        })
        .expect("spawn the 8 MiB test thread");
    handle.join().expect("no stack overflow, no panic");
}

#[test]
fn flat_chain_past_4096_links_is_e0910() {
    // POL-15 AC 3: 4097 and 20000 links give exactly one E0910 naming the
    // bound; the chain inside 10 nested parentheses is summed along its path.
    let handle = std::thread::Builder::new()
        .stack_size(8 << 20)
        .spawn(|| {
            for n in [4097, 20000] {
                // `n` links: `n` plus signs, so the sum has `n + 1` terms.
                let r = SourceParser::parse(&ChainSource::flat_source("sum", n + 1));
                let e: Vec<_> = r.diagnostics.iter().filter(|d| d.code == "E0910").collect();
                assert_eq!(e.len(), 1, "{n} terms: {:?}", r.diagnostics);
                assert!(e[0].message.contains("4096"), "{}", e[0].message);
                assert_eq!(r.diagnostics.len(), 1, "{n} terms: {:?}", r.diagnostics);
                let _ = piperine_language::msl::SyntaxPrinter::print(&r.file);
            }
            let nested = format!("fn f() -> f64 {{ {}1{}{} }}", "(".repeat(10), "+1".repeat(4097), ")".repeat(10));
            let r = SourceParser::parse(&nested);
            assert_eq!(r.diagnostics.iter().filter(|d| d.code == "E0910").count(), 1, "{:?}", r.diagnostics);
        })
        .expect("spawn");
    handle.join().expect("no stack overflow, no panic");
}

#[test]
fn bad_where_list_is_one_diagnostic() {
    // POL-16 AC 1: a comma in a `where` is one diagnostic, labelled at the
    // comma; the module keeps its name and its generic.
    let src = "module M<const N: u32>() where N > 0, N < 5 { }";
    let r = SourceParser::parse(src);
    let comma = src.find(',').unwrap();
    let found: Vec<_> = r.diagnostics.iter().map(|d| (&*d.code, d.span())).collect();
    assert_eq!(found, vec![("E0900", Span::new(comma, comma + 1))], "{:?}", r.diagnostics);
    assert_eq!(r.file.items.len(), 1);
    let piperine_language::msl::ast::ItemKind::Module(m) = &r.file.items[0].kind else {
        panic!("M is a Module item, not {:?}", r.file.items[0].kind)
    };
    assert_eq!(m.name.name, "M");
    let generics = m.generics.as_ref().expect("the generic list is kept");
    assert_eq!(generics.params.len(), 1);
    assert_eq!(generics.params[0].name.name, "N");

    // An item keyword inside a generic list is not a place to resume: a bad
    // default is one diagnostic and the next item parses.
    let src = "module M<const N: u32 = , const K: u32>() { }\nfn g() {}";
    let r = SourceParser::parse(src);
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert!(r.file.items.iter().any(|i| matches!(&i.kind, piperine_language::msl::ast::ItemKind::Fn(f) if f.name.name == "g")));
}

#[test]
fn statement_errors_recover_inside_the_block() {
    // POL-16 AC 2: a bad statement is skipped to its `;`; the block, its
    // item and the statements after it survive.
    use piperine_language::msl::ast::{SyntaxExpressionKind, ItemKind, SyntaxStatementKind};
    let src = "fn f() { let a = ; foo(; let c = 3; }";
    let r = SourceParser::parse(src);
    let first_semi = src.find(';').unwrap();
    assert!(
        r.diagnostics.iter().any(|d| d.span().start == first_semi),
        "a diagnostic at the first `;`: {:?}",
        r.diagnostics
    );
    let let_c = src.find("let c").unwrap();
    assert!(
        r.diagnostics.iter().all(|d| !(d.span().start >= let_c && d.span().start < let_c + "let c = 3;".len())),
        "no diagnostic labels `let c = 3;`: {:?}",
        r.diagnostics
    );
    assert_eq!(r.file.items.len(), 1, "{:?}", r.file.items);
    let ItemKind::Fn(f) = &r.file.items[0].kind else { panic!("{:?}", r.file.items[0].kind) };
    let body = f.body.as_ref().expect("the function keeps its body");
    let lets: Vec<_> = body.statements.iter().filter(|s| matches!(s.kind, SyntaxStatementKind::Let { initial_value: Some(_), .. })).collect();
    assert_eq!(lets.len(), 1, "{:?}", body.statements);
    assert_eq!(lets[0].span.0, Span::new(let_c, let_c + "let c = 3;".len()));
    // The statements that failed are error nodes, in place.
    let errors = body
        .statements
        .iter()
        .filter(|s| matches!(&s.kind, SyntaxStatementKind::Expression { expression: expr, .. } if matches!(expr.kind, SyntaxExpressionKind::Error)))
        .count();
    assert!(errors >= 1, "{:?}", body.statements);
}

#[test]
fn a_bad_port_keeps_the_module() {
    // POL-16 AC 3: one bad port is one diagnostic, at the `,`; the module
    // keeps its other ports and its body, and the bad port is not invented.
    use piperine_language::msl::ast::{ItemKind, ModuleItemKind};
    let src = "module M(in a: , b: Bit) { signal s: Bit; }";
    let r = SourceParser::parse(src);
    let comma = src.find(',').unwrap();
    let found: Vec<_> = r.diagnostics.iter().map(|d| (&*d.code, d.span())).collect();
    assert_eq!(found, vec![("E0900", Span::new(comma, comma + 1))], "{:?}", r.diagnostics);
    assert_eq!(r.file.items.len(), 1);
    let ItemKind::Module(m) = &r.file.items[0].kind else { panic!("{:?}", r.file.items[0].kind) };
    assert_eq!(m.ports.iter().map(|p| p.name.name.as_str()).collect::<Vec<_>>(), ["b"]);
    assert!(m.body.iter().any(|i| matches!(&i.kind, ModuleItemKind::Signal { name, .. } if name.name == "s")), "{:?}", m.body);

    // The last port bad, and a bad port in the middle of three.
    let r = SourceParser::parse("module M(a: Bit, b: ) { }");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let ItemKind::Module(m) = &r.file.items[0].kind else { panic!() };
    assert_eq!(m.ports.iter().map(|p| p.name.name.as_str()).collect::<Vec<_>>(), ["a"]);
    let r = SourceParser::parse("module M(a: Bit, in : Bit, c: Bit) { }");
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    let ItemKind::Module(m) = &r.file.items[0].kind else { panic!() };
    assert_eq!(m.ports.iter().map(|p| p.name.name.as_str()).collect::<Vec<_>>(), ["a", "c"]);
}

#[test]
fn comparison_lists_are_not_nesting() {
    // POL-15 / D8: a `<` only counts as nesting when a `>` closes it as a
    // generic list; N comma-separated comparisons never do.
    let n = 1000;
    let cmp = |sep: &str| vec!["a < b"; n].join(sep);
    let sources = [
        format!("fn f() {{ let v = [{}]; }}", cmp(", ")),
        format!("fn f() {{ g({}); }}", cmp(", ")),
        format!("fn f() {{ let t = ({}); }}", cmp(", ")),
        format!("fn f() {{ let s = S {{ {} }}; }}", (0..n).map(|i| format!("a{i}: x < 1")).collect::<Vec<_>>().join(", ")),
        format!("fn f() {{ match x {{ {} }} }}", (0..n).map(|i| format!("{i} => a < b,")).collect::<String>()),
        format!("module M() {{ let v = [{}]; }}", cmp(", ")),
        format!("fn f() {{ let v = [{}]; }}", vec!["a < b, c > d"; n].join(", ")),
    ];
    for src in &sources {
        let r = SourceParser::parse(src);
        assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics.iter().take(2).collect::<Vec<_>>());
    }
    // Real generic nesting is still bounded.
    let deep = format!("fn f() -> {}u8{} {{ 1 }}", "Option<".repeat(300), ">".repeat(300));
    assert!(SourceParser::parse(&deep).diagnostics.iter().any(|d| d.code == "E0910"));
}

#[test]
fn flat_chains_survive_a_default_2_mib_thread() {
    // POL-15 AC 2: the bound must hold on spawned threads, not only an 8 MiB
    // main stack: parse, build and print of a 4096-term sum.
    let handle = std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(|| {
            for kind in FLAT {
                let src = ChainSource::flat_source(kind, 4096);
                let r = SourceParser::parse(&src);
                assert!(r.diagnostics.is_empty(), "{kind}: {:?}", r.diagnostics.iter().take(2).collect::<Vec<_>>());
                let printed = piperine_language::msl::SyntaxPrinter::print(&r.file);
                assert!(printed.len() > 4096, "{kind}");
                let design = piperine_language::pom::Design::builder().source("f.msl", src.as_str()).build();
                for file in design.files() {
                    let _ = file.to_ast();
                }
            }
        })
        .expect("spawn the 2 MiB test thread");
    handle.join().expect("no stack overflow, no panic");
}

#[test]
fn reserved_keyword_help_is_true_and_a_doc_before_else_documents_nothing() {
    // D15: an added keyword used as a name is told to write `r#word`; another
    // reserved word is not told raw identifiers are unsupported (A.1 rule 5).
    let help = |src: &str| {
        let r = SourceParser::parse(src);
        assert_eq!(r.diagnostics.len(), 1, "{src}: {:?}", r.diagnostics);
        assert_eq!(r.diagnostics[0].code, "E0903", "{src}");
        r.diagnostics[0].help.clone().unwrap_or_default()
    };
    let out = help("fn f() { let out = 1; }");
    assert!(out.contains("r#out"), "{out}");
    let yielded = help("fn f() { let yield = 1; }");
    assert!(!yielded.contains("not supported"), "{yielded}");
    assert!(yielded.contains("choose another name"), "{yielded}");
    // A doc comment before `else` documents nothing: one E0900, no keyword fault.
    let src = "fn f() { if a { } /// x\nelse { } }";
    let r = SourceParser::parse(src);
    assert_eq!(r.diagnostics.len(), 1, "{:?}", r.diagnostics);
    assert_eq!(r.diagnostics[0].code, "E0900");
    assert!(r.diagnostics[0].message.contains("documents nothing"), "{}", r.diagnostics[0].message);
    assert_eq!(&src[r.diagnostics[0].span().start..r.diagnostics[0].span().end], "/// x");
}

#[test]
fn extern_crate_is_a_removed_form() {
    // PKG-01 AC 9: exactly one E0900 at `extern`, the item kept as an error, the rest of the file parsed.
    let parsed = SourceParser::parse("extern crate util;");
    assert_eq!(parsed.diagnostics.len(), 1, "{:?}", parsed.diagnostics);
    let d = &parsed.diagnostics[0];
    assert_eq!(d.code, "E0900");
    assert!(d.message.contains("`extern crate` is not part of the language"), "{}", d.message);
    assert!(d.help.as_deref().is_some_and(|h| h.contains("[dependencies]")), "{:?}", d.help);
    assert_eq!(ParsedFaults::codes("extern crate util;"), [("E0900", Span::new(0, 6))]);
    assert_eq!(ParsedFaults::codes("extern crate util as u;\nfn f() { }"), [("E0900", Span::new(0, 6))]);
    // `extern "C" fn` and an `extern` block keep their own behaviour.
    assert!(ParsedFaults::faults("extern \"C\" fn f();").is_empty());
    assert_eq!(ParsedFaults::faults("extern \"C\" { fn f(); }").len(), 1);
}

#[test]
fn diag03_ac1_give_diagnostic_severity_warning_have_a_warning_code() {
    let warning = Diagnostic::warning("W0101", "`x` already has the type `u8`", Span::new(0, 1), "a cast to the same type");
    assert_eq!(warning.severity, Severity::Warning);
    assert!(warning.is_warning());
    let digits = warning.code.strip_prefix('W').expect("a warning code starts with `W`");
    assert!(digits.len() == 4 && digits.chars().all(|c| c.is_ascii_digit()), "{}", warning.code);
    assert_eq!(miette::Diagnostic::severity(&warning), Some(miette::Severity::Warning));

    let denied = warning.clone().denied();
    assert_eq!(denied.severity, Severity::Error);
    assert_eq!((&denied.code, &denied.message), (&warning.code, &warning.message));

    let error = Diagnostic::new("E0180", "mismatched types", Span::new(0, 1), "here");
    assert_eq!(error.severity, Severity::Error);
    assert_eq!(miette::Diagnostic::severity(&error), None);
}

#[test]
fn diag01_ac1_source_holds_uppercase_radix_prefix_0x_prefixed() {
    // DIAG-01 AC 1: each form no production derives is one `E0900`
    for src in [
        "module M() { p: u8 = 0X1F; }",
        "module M() { p: u8 = 0x_; }",
        "module M() { p: str = \"\\u{_41}\"; }",
        "module M() { let y = (,); }",
        "module M() { let y = 1..=; }",
        "module M() { let y = ..=; }",
        "fn f(x: u8) -> u8 { match x { 1..= => 1, _ => 0 } }",
        "fn f(s: S) -> u8 { let S { a, .., } = s; a }",
        "module M(p: flip flip Stream) { }",
        "analog for M { bound_step(1.0) }",
        "analog<T, U,> for M<T, U> { }",
        "module M() { let y = t.01; }",
        "module M() { let y = t.0x1; }",
        "module M() { let y = t.1u8; }",
        "module M() { let y = t.1_0; }",
        "module M() { let y = t.0.01; }",
    ] {
        let found = ParsedFaults::faults(src);
        assert_eq!(found.len(), 1, "{src}: {found:?}");
        assert_eq!(found[0].0, "E0900", "{src}: {found:?}");
    }
    for src in ["module M() { let y = (); }", "module M() { let y = t.0.1; }", "fn f(s: S) -> u8 { let S { a, .. } = s; a }", "analog for M { if x { bound_step(1.0); } }", "module M(p: flip Stream) { }"] {
        assert!(ParsedFaults::faults(src).is_empty(), "{src}: {:?}", ParsedFaults::faults(src));
    }
}

#[test]
fn diag01_ac4_q_0_1_written_among_items_module() {
    // DIAG-01 AC 4 (B.3.3 item 4): a tuple index is no place, so a definition or a commit of one is `E0900`
    // "expected a place" among the items of a module body too
    for src in ["module M() { q.0 = 1; }", "module M() { q.0 <- 1; }"] {
        let found = ParsedFaults::faults(src);
        assert_eq!(found.len(), 1, "{src}: {found:?}");
        assert_eq!((found[0].0.as_str(), found[0].1.as_str()), ("E0900", "q.0"), "{src}");
        assert!(found[0].2.starts_with("expected a place"), "{}", found[0].2);
    }
}

#[test]
fn diag01_ac3_attribute_has_form_row_4_does_not() {
    // DIAG-01 AC 3 (A.1, the form column): an input the row of the attribute does not state is one `E0904` naming it
    for (item, attribute) in [
        ("#[doc(\"x\")]\nfn f() {}", "doc"),
        ("#[doc]\nfn f() {}", "doc"),
        ("#[derive = \"Repr\"]\nstruct S { a: u8 }", "derive"),
        ("#[repr = \"u8\"]\nenum E { A, B }", "repr"),
    ] {
        let found = piperine_language_fixtures::checked::CheckedSource::standard_findings(&format!("{item}\nmodule Top() {{ }}\n"));
        assert_eq!(found.len(), 1, "{item}: {found:?}");
        assert_eq!(found[0].0, "E0904", "{item}: {found:?}");
        assert!(found[0].1.contains(&format!("`#[{attribute}]` is written")), "{item}: {found:?}");
    }
    let clean = "#[doc = \"x\"]\nfn f() {}\n#[derive(PartialEq)]\nstruct S { a: u8 }\n#[repr(u8)]\nenum E { A, B }\nmodule Top() { }\n";
    assert_eq!(piperine_language_fixtures::checked::CheckedSource::standard_findings(clean), []);
}

#[test]
fn diag04_ac1_primary_span_diagnostic_std_file_print_text() {
    // DIAG-04 AC 1 (CD-91): a reset that reads a probe makes `idt` select its contribution by it (`E0414`). The primary
    // span is in `analog.msl`, whose line the report prints, and a second label prints the user's call
    let source = "module Top(a: Electrical, o: Electrical) {}\nanalog for Top { v(o) +> idt(v(a), 0.0, reset: v(a) > 1.0); }";
    let design = piperine_language::pom::Design::builder().source("top.msl", source).build();
    let found = piperine_language::elaboration::Elaborator::new(&design).run("Top").expect_err("E0414");
    let fault = found.iter().find(|d| d.diagnostic.code == "E0414").unwrap_or_else(|| panic!("{found:?}"));
    let file = &design.files()[fault.file.index()];
    assert!(file.name().ends_with("analog.msl"), "{}", file.name());
    let report = fault.diagnostic.render(file.name(), file.text());
    assert!(report.contains("potential(y) +> ic.unwrap_or(0.0);"), "{report}");
    assert!(report.contains("v(o) +> idt(v(a), 0.0, reset: v(a) > 1.0);"), "{report}");
}

/// Two files of a model, the second holding the function a call of the first reaches, and the `E0704` elaboration says
/// in it.
struct FaultInAnotherFile;

impl FaultInAnotherFile {
    /// A table whose abscissas fall, read by `table_model` (`E0704`, §22.2.15 rule 3).
    const BAD_TABLE: &'static str = "table_model(x, [(1.0, 0.0), (0.0, 1.0)], \"1\")";

    /// Asserts that elaborating `top` over `helpers` gives one `E0704`, in `helpers.msl`, whose report prints the line of
    /// the table and the line `call` of the user's file.
    fn assert_labelled(helpers: &str, top: &str, call: &str) {
        let design = piperine_language::pom::Design::builder().source("top.msl", top).source("helpers.msl", helpers).build();
        let found = piperine_language::elaboration::Elaborator::new(&design).run("Top").expect_err("E0704");
        assert_eq!(found.iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), ["E0704"], "{found:?}");
        let file = &design.files()[found[0].file.index()];
        assert!(file.name().ends_with("helpers.msl"), "{}", file.name());
        let report = found[0].diagnostic.render(file.name(), file.text());
        assert!(report.contains(FaultInAnotherFile::BAD_TABLE) && report.contains(call), "{report}");
    }
}

#[test]
fn diag04_ac1_an_option_function_of_another_file_labels_the_call() {
    // DIAG-04 AC 1: a function that takes a `str` is inlined where it is called; one that returns an `Option` too, so a
    // fault of its body prints its own file and the call
    let helpers = format!("pub fn bad(x: f64, tag: str) -> Option<f64> {{ Some({}) }}\n", FaultInAnotherFile::BAD_TABLE);
    let top = "mod helpers;\nuse helpers::bad;\nmodule Top(a: Electrical) {}\nanalog for Top { i(a) +> bad(v(a), \"t\").unwrap_or(0.0); }";
    FaultInAnotherFile::assert_labelled(&helpers, top, "i(a) +> bad(v(a), \"t\").unwrap_or(0.0);");
}

#[test]
fn diag04_ac1_a_function_expanded_for_ddx_labels_the_call() {
    // DIAG-04 AC 1: `ddx` expands the function it differentiates, and a fault of its body prints its own file and the call
    let helpers = format!("pub fn bad(x: f64) -> f64 {{ {} }}\n", FaultInAnotherFile::BAD_TABLE);
    let top = "mod helpers;\nuse helpers::bad;\nmodule Top(a: Electrical) {}\nanalog for Top { i(a) +> ddx(bad(v(a)), v(a)); }";
    FaultInAnotherFile::assert_labelled(&helpers, top, "i(a) +> ddx(bad(v(a)), v(a));");
}

#[test]
fn fields_in_the_head_of_a_generation_are_one_e0900_at_the_colon() {
    // §8.3.11, §8.2.7: the `{` after the head of a generation `if` or `for` opens its body, as it does after one of a block, so the fields
    // of a param block there are one fault and the items of the body and after it are read, their own faults included
    // (`@` marks the `:` of the field)
    for marked in [
        "module Line(a: Electrical) { if Gain(1.0) { k@ 2.0 } > 0.0 { signal q: Electrical; } signal z: Electrical; }",
        "module Line(a: Electrical) { if big { } else if Gain(1.0) { k@ 2.0 } > 0.0 { signal q: Electrical; } else { signal r: Electrical; } }",
        "module Line(a: Electrical) { for j in Gain(1.0) { k@ 2.0 }..3 { signal q: Electrical; } }",
    ] {
        let colon = marked.find('@').expect("the mark");
        let form = marked.replace('@', ":");
        assert_eq!(ParsedFaults::codes(&form), [("E0900", Span::new(colon, colon + 1))], "{form}");
    }
    let two = "module Line(a: Electrical) { if Gain(1.0) { k: 2.0 } > 0.0 { signal q: Electrical; } signal : Electrical; }";
    assert_eq!(ParsedFaults::codes(two).len(), 2, "the fault of the item after it is told too: {:?}", ParsedFaults::codes(two));
}
