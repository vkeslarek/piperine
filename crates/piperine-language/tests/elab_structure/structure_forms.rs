//! Scope: the forms of the `Structure` family of the refusal table (REF-07 AC 1): each runs, or has the code of the rule it breaks.
//! A generation `for` over anything a `for` runs over (§8.2.23, §1.8.9), arrays of templates in arrays and out of functions, params
//! that hold a `str` or a module in a part (§8.1.15), a param value with a `let` of its own, and a recursion of an `analog` block
//! that returns early. What the runs give is measured in `piperine-parity`, `source_structure/generation.rs`.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// Sources whose `Top` places cells that hold an integer.
struct CellSources;

impl CellSources {
    /// The cell, and the modules that place it through a param.
    const HEAD: &'static str = "module Cell(p: Electrical) { n: usize = 1; }\n\
        module Pair(q: Electrical) { cells: [Cell; 2]; let a = cells[0](q); let b = cells[1](q); }\n\
        module Each(q: Electrical) { cells: [Cell; 2]; for cell in cells { let c = cell(q); } }\n\
        module Grid(q: Electrical) { grid: [[Cell; 2]; 2]; let a = grid[1][0](q); let b = grid[0][1](q); }\n\
        module Labeled(q: Electrical) { row: (str, usize); let a = Cell(q) { n: row.1 }; }\n\
        module Maybe(q: Electrical) { cell: Cell? = None; let a = Cell(q) { n: match cell { Some(_) => 2, None => 3 } }; }\n\
        module Scaled(q: Electrical) { k: usize = 3; let a = Cell(q) { n: { let twice = k * 2; twice + 1 } }; }\n\
        fn pick(n: usize) -> [Cell; 2] { [Cell { n }, Cell { n: n + 1 }] }\n";

    /// The source of a `Top` with the node `x` and the items `items`.
    fn top(items: &str) -> String {
        format!("{}module Top() {{ signal x: Electrical; {items} }}\n", Self::HEAD)
    }

    /// The first param of the instance at `path` of the `Top` of `items`.
    fn param(items: &str, path: &str) -> String {
        let ir = SourceElaboration::ir(&Self::top(items), "Top");
        let instance = ir.instance_at(path).unwrap_or_else(|| panic!("{items}: no instance `{path}`"));
        instance.params().first().map(|value| value.to_string()).unwrap_or_else(|| panic!("{items}: `{path}` has no param"))
    }

    /// The codes and messages of the diagnostics of `source`, which is refused.
    fn refused(source: &str) -> Vec<(String, String)> {
        let found = SourceElaboration::run(source, "Top").err().unwrap_or_else(|| panic!("{source} is refused"));
        found.iter().map(|found| (found.diagnostic.code.to_string(), found.diagnostic.message.clone())).collect()
    }
}

#[test]
fn ref07_ac1_row_structure_family_names_template_array_generated() {
    // REF-07 AC 1 (T326): every form was `P0001`; each instance holds the integer its template or its iteration gives
    for (items, path, expected) in [
        // an array of templates from a function, a `match` and a block
        ("let t = Pair(x) { cells: pick(4) };", "Top.t.b", "5"),
        ("let t = Pair(x) { cells: match 2 { 1 => pick(1), _ => pick(6) } };", "Top.t.a", "6"),
        ("let t = Pair(x) { cells: { let first = 8usize; [Cell { n: first }, Cell { n: first + 1 }] } };", "Top.t.b", "9"),
        ("let t = Pair(x) { cells: { let first = Cell { n: 8 }; [first, Cell { n: 9 }] } };", "Top.t.a", "8"),
        // arrays of arrays of templates
        ("let t = Grid(x) { grid: [pick(1), pick(3)] };", "Top.t.a", "3"),
        ("let t = Grid(x) { grid: [pick(1), pick(3)] };", "Top.t.b", "2"),
        // a param with a `str` or a template in a part
        ("let t = Labeled(x) { row: (\"load\", 8) };", "Top.t.a", "8"),
        ("let t = Maybe(x);", "Top.t.a", "3"),
        ("let t = Maybe(x) { cell: Cell { n: 7 } };", "Top.t.a", "2"),
        // a param value with a `let` over a param of the parent
        ("let t = Scaled(x);", "Top.t.a", "7"),
        // a generation `for` over an array, a range held by a name, an iterator with a pattern, and templates
        ("for k in [5usize, 7] { let c = Cell(x) { n: k }; }", "Top.c[1]", "7"),
        ("let steps = 2usize..4; for k in steps { let c = Cell(x) { n: k }; }", "Top.c[1]", "3"),
        ("for (k, n) in [5usize, 7].iter().enumerate() { let c = Cell(x) { n: 10 * n + k }; }", "Top.c[1]", "71"),
        ("for row in [[1usize, 2], [3, 4]] { for n in row { let c = Cell(x) { n }; } }", "Top.c[1][0]", "3"),
        ("let t = Each(x) { cells: pick(4) };", "Top.t.c[1]", "5"),
        // a `let` of the loop read inside it and past it
        ("for n in [5usize, 7] { let twice = n * 2; let c = Cell(x) { n: twice }; }", "Top.c[1]", "14"),
        ("for n in [5usize, 7] { let twice = n * 2; } let c = Cell(x) { n: twice[0] };", "Top.c", "10"),
    ] {
        assert_eq!(CellSources::param(items, path), expected, "{items}: {path}");
    }
    let forms = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/refusal/forms.rs")).expect("the refusal table is readable");
    for form in ["GenerationForOverAnythingButRangeWith", "ArrayOfTemplatesThatIsNotWritten", "LetInParamValue", "WindowOfArrayOfCarriersAtOut", "ParamOfType"] {
        assert!(!forms.contains(form), "the row `{form}` is deleted");
    }
}

#[test]
fn a_generation_for_over_an_array_with_no_element_makes_none() {
    // §8.2.23: no element, no iteration, as an empty range
    let source = format!("const NONE: [usize; 0] = [];\n{}", CellSources::top("for n in NONE { let c = Cell(x) { n }; }"));
    let ir = SourceElaboration::ir(&source, "Top");
    assert!(ir.instance_at("Top.c[0]").is_none());
}

#[test]
fn a_param_value_with_a_let_is_computed_by_a_function_of_the_params_it_reads() {
    // §8.1.19, §8.1.23: the value stays an expression over the param of the parent, which a host `set` changes, so the body holds a
    // call of it and not the constant
    let ir = SourceElaboration::ir(&CellSources::top("let t = Scaled(x);"), "Top");
    assert!(ir.check().is_empty(), "{:?}", ir.check());
    assert!(ir.to_string().contains("given$fn"), "{ir}");
}

#[test]
fn a_param_of_a_type_that_is_no_value_type_is_e0180() {
    // §8.1.15 (T326): a node, a carrier and a function type (each was `P0001`)
    for written in ["Electrical", "Bit", "fn(f64) -> f64"] {
        let found = CellSources::refused(&format!("module Top() {{ p: {written}; }}\n"));
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0180"], "{written}: {found:?}");
        assert!(found[0].1.contains("a value type a param may hold"), "{written}: {found:?}");
    }
}

#[test]
fn a_let_that_reads_itself_through_a_child_is_e0332() {
    // §8.2.16 (T326): `y` of `Loop` is the `y` of its own child (it was `P0001`)
    let found = CellSources::refused("module Loop(p: Electrical) { pub let y = inner.y; let inner = Loop(p); }\nmodule Top() { signal a: Electrical; let t = Loop(a); }\n");
    assert!(found.iter().any(|(code, message)| code == "E0332" && message.contains("the `let` `y` reads itself through a child of its own module")), "{found:?}");
    assert!(found.iter().all(|(code, _)| code != "P0001"), "{found:?}");
}

#[test]
fn a_recursion_of_an_analog_block_that_returns_early_is_unrolled() {
    // §3 rule 12 (T326): `grown(v, 2)` is three bodies; the call after the `return` taken is not made, so the
    // recursion ends where its decision folds. A decision the run makes does not fold: `E0126`
    let recursion = "fn grown(x: f64, n: i32) -> f64 { if n == 0 { return x; } grown(2.0 * x, n - 1) }\nmodule Top() { signal a: Electrical; }\n";
    let ir = SourceElaboration::ir(&format!("{recursion}analog for Top {{ i(a, gnd) +> grown(v(a, gnd), 2); }}\n"), "Top");
    assert!(ir.check().is_empty(), "{:?}", ir.check());
    let found = CellSources::refused(&format!("{recursion}analog for Top {{ i(a, gnd) +> grown(v(a, gnd), if v(a, gnd) > 0.5 {{ 2 }} else {{ 1 }}); }}\n"));
    assert!(found.iter().any(|(code, message)| code == "E0126" && message.contains("the recursion of `grown` cannot be unrolled")), "{found:?}");
    assert!(found.iter().all(|(code, _)| code != "P0001"), "{found:?}");
}

#[test]
fn a_call_that_emits_or_takes_a_text_of_the_run_is_differentiated() {
    // §14.5 (T326): the call goes to the differentiator whole, its records written where it is called
    for (function, call) in [
        ("fn seen(x: f64) -> f64 { emit(\"seen\", x: x); 2.0 * x }", "seen(v(a, gnd))"),
        ("fn tagged(tag: str, x: f64) -> f64 { emit(\"seen\", tag: tag, x: x); 2.0 * x }", "tagged(if v(a, gnd) > 0.5 { \"high\" } else { \"low\" }, v(a, gnd))"),
    ] {
        let source = format!("{function}\nmodule Top() {{ signal a: Electrical; }}\nanalog for Top {{ i(a, gnd) +> ddx({call}, v(a, gnd)); }}\n");
        let ir = SourceElaboration::ir(&source, "Top");
        assert!(ir.check().is_empty(), "{source}: {:?}", ir.check());
    }
}
