//! Scope: the elaborator's generic instances (part I §3.8): the
//! elaborator reads the type table only through the substitution of the instance being lowered, a
//! generic function is instantiated once for each list of arguments, an instantiation that makes a
//! `where`, a length or a constant invalid is reported naming the item and its arguments, and the
//! POM keeps the generic item as written.

use std::path::{Path, PathBuf};
use piperine_language::elaboration::Elaborator;
use piperine_language::pom::{CrateGraph, Design, DesignBuilder, StandardLibrary};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::refusals::ElaborationRefusals;
use piperine_language_fixtures::elaboration_forms::IrReading;




/// The source files of `piperine_language::elaboration`.
struct ElaborationSources;

impl ElaborationSources {
    /// Every `.rs` file below `src/elaboration`, with its path relative to the crate.
    fn files() -> Vec<(PathBuf, String)> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/elaboration");
        let mut found = Vec::new();
        Self::collect(&root, &mut found);
        found.sort();
        found.into_iter().map(|path| (path.strip_prefix(env!("CARGO_MANIFEST_DIR")).unwrap_or(&path).to_path_buf(), std::fs::read_to_string(&path).unwrap_or_default())).collect()
    }

    /// Appends the `.rs` files below `directory` to `found`.
    fn collect(directory: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(directory).expect("src/elaboration is readable").flatten() {
            let path = entry.path();
            if path.is_dir() {
                Self::collect(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }
}

#[test]
fn the_elaborator_reads_types_only_through_the_substitution() {
    // GN-01 AC 1, C47: no `CheckedType::Param` reaches the IR because the elaborator reads the type table of an expression, a
    // binding and a written type only through `typed`, `typed_local` and `typed_written`, which apply the substitution
    // of the instance being lowered; the three raw reads live in `ConstEval` (`elaboration/constants/`) and nowhere else
    let mut direct: Vec<String> = Vec::new();
    for (path, text) in ElaborationSources::files() {
        for (number, line) in text.lines().enumerate() {
            let reads = [".types.ty(", ".types.local(", ".types.written("].iter().any(|read| line.contains(read));
            if reads && !(path.starts_with("src/elaboration/constants/evaluator.rs") || path.starts_with("src/elaboration/constants/evaluator")) {
                direct.push(format!("{}:{}: {}", path.display(), number + 1, line.trim()));
            }
        }
    }
    assert!(direct.is_empty(), "a direct read of the type table outside `ConstEval`:\n{}", direct.join("\n"));
    let consts = ElaborationSources::files().into_iter().find(|(path, _)| path.ends_with("elaboration/constants/evaluator.rs")).map(|(_, text)| text).unwrap_or_default();
    for helper in ["fn typed(", "fn typed_local(", "fn typed_written("] {
        assert!(consts.contains(helper), "ConstEval has `{helper}`");
    }
}

/// A design whose `analog` block calls the generic functions of `items` with `statement`, and the diagnostics of elaborating it.
struct GenericCall;

impl GenericCall {
    /// The `(code, message)` of each diagnostic of elaborating `Top`, whose `analog` runs `statement`, after `items`.
    fn found(items: &str, statement: &str) -> Vec<(String, String)> {
        let src = format!("{items}\nmodule Top() {{ signal o: Electrical; }}\nanalog for Top {{ {statement} }}\n");
        match SourceElaboration::run(&src, "Top") {
            Ok(_) => Vec::new(),
            Err(found) => found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect(),
        }
    }
}

#[test]
fn a_false_where_is_e0127_naming_the_instantiation() {
    // §3 rule 8, GN-01 AC 4: the `where` is checked for each instantiation; a false one is E0127 naming `clamp::<1>`
    let items = "fn clamp<const N: usize>(x: f64) -> f64 where N > 2 { x }";
    let found = GenericCall::found(items, "v(o) +> clamp::<1>(1.0);");
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0127"], "{found:?}");
    assert!(found[0].1.contains("the `where` of `clamp::<1>` is false"), "{}", found[0].1);
    // a true `where` passes the instantiation, which is then lowered
    assert_eq!(GenericCall::found(items, "v(o) +> clamp::<3>(1.0);"), Vec::<(String, String)>::new());
}

#[test]
fn instantiation_errors_name_the_item_and_its_arguments() {
    // GN-07 AC 3: two lengths that differ at an instantiation, and a const expression that fails, are reported at the
    // instantiation naming the item and its arguments
    // the lengths meet through a callee: `need`'s `K + 1` is not a length of `grown`, so `grown` is judged at each instantiation (§1.2.3)
    let items = "fn need<const K: usize>(a: [f64; K + 1]) -> f64 { a[0] }\nfn grown<const N: usize>(a: [f64; N]) -> f64 { need::<N>(a) }\nfn shrunk<const N: usize>(a: [f64; N]) -> f64 { let b = [0.0; N - 1]; 1.0 }";
    let lengths = GenericCall::found(items, "let r = grown([1.0, 2.0]);");
    assert!(lengths.iter().any(|(code, message)| code == "E0180" && message.contains("`grown::<2>`") && message.contains("an array of 3 elements is expected, found one of 2")), "{lengths:?}");
    let constant = GenericCall::found(items, "let e: [f64; 0] = []; let r = shrunk(e);");
    assert!(constant.iter().any(|(code, message)| code == "E0104" && message.contains("`shrunk::<0>`")), "{constant:?}");
}

#[test]
fn an_instance_whose_array_is_past_the_limit_is_e0104() {
    // Appendix C.2.1: the limit of 2^32 elements holds for a length the arguments or the params of the instance give, of a repeat
    // literal, a field of a generic struct and a carrier array
    let items = "struct Buffer<const N: usize> { words: [f64; N] }\nfn made<const N: usize>() -> f64 { let a = [0.0; N]; a[0] }\nfn first(b: Buffer<4294967297>) -> f64 { 1.0 }";
    let past = |found: &[(String, String)]| found.iter().any(|(code, message)| code == "E0104" && message.contains("an array of 4294967297 elements"));
    let field = GenericCall::found(items, "v(o) +> 1.0;");
    assert!(past(&field), "{field:?}");
    let literal = GenericCall::found(&items.replace("Buffer<4294967297>", "Buffer<2>"), "v(o) +> made::<4294967297>();");
    assert!(past(&literal), "{literal:?}");
    // a length a param of the module gives, of a carrier array
    let carriers = SourceElaboration::run("module Top() { n: u64 = 4294967297; signal s: [Bit; n] = [false; n]; }", "Top").expect_err("an array past the limit");
    assert!(carriers.iter().any(|d| d.diagnostic.code == "E0104" && d.diagnostic.message.contains("an array of 4294967297 elements")), "{:?}", SourceElaboration::codes(&carriers));
}

#[test]
fn a_generic_instance_past_the_limit_is_one_e0104_wherever_it_is_written() {
    // Appendix C.2.1: the limit holds for every array type, so for the field of an instance the top reaches (the parameter of a function it
    // calls) as for one it does not: a parameter, a result, a `let`, an optional or an argument of another instance. Each distinct
    // instance is judged once, at the field, whose span is reported once
    let items = "struct Buffer<const N: usize> { words: [f64; N] }\nstruct Pair<const N: usize> { left: Buffer<N> }\nenum Held<const N: usize> { Empty, Full([f64; N]) }\nstruct Bus<const N: usize> { out d: [Bit; N] }\n";
    let past = [("E0104".to_string(), "an array of 4294967297 elements".to_string())];
    let found = |written: &str, statement: &str| -> Vec<(String, String)> {
        GenericCall::found(&format!("{items}{written}"), statement).into_iter().map(|(code, message)| (code, message.chars().take(past[0].1.len()).collect())).collect()
    };
    assert_eq!(found("fn first(b: Buffer<4294967297>?) -> f64 { 1.0 }", "v(o) +> first(None);"), past);
    for written in [
        "fn first(b: Buffer<4294967297>, c: Buffer<4294967297>) -> f64 { 1.0 }",
        "fn first(b: Buffer<4294967297>) -> f64 { b.words[0] }",
        "fn first(b: f64) -> f64 { let c: Buffer<4294967297>? = None; b }",
        "fn first(b: Pair<4294967297>) -> f64 { 1.0 }",
        "fn first(b: Buffer<4294967297>?) -> f64 { 1.0 }",
        "fn first(b: Held<4294967297>) -> f64 { 1.0 }",
        "fn first(b: Bus<4294967297>) -> bool { true }",
    ] {
        assert_eq!(found(written, "v(o) +> 1.0;"), past, "{written}");
    }
    // the limit itself is within, and a generic item writes no number of elements
    assert_eq!(found("fn first(b: Buffer<4294967296>) -> f64 { 1.0 }\nfn any<const N: usize>(b: Buffer<N>) -> f64 { 1.0 }", "v(o) +> 1.0;"), Vec::<(String, String)>::new());
}

#[test]
fn an_array_of_more_nodes_than_32_bits_number_is_e0104() {
    // Appendix C.2.1: an array holds 2^32 elements, and a body numbers its nodes in 32 bits, so 2^32 nodes have one too many; the
    // count is the product of the lengths, and an array of carriers of the same length is one carrier
    for (declared, reported) in [("[Electrical; n]", "an array of 4294967296 nodes after 0 others"), ("[[Electrical; 65536]; 65536]", "an array of 4294967296 nodes after 0 others")] {
        let found = SourceElaboration::run(&format!("module Top() {{ n: u64 = 4294967296; signal s: {declared}; }}"), "Top").expect_err("more nodes than the body numbers");
        assert_eq!(SourceElaboration::codes(&found), ["E0104"], "{declared}");
        assert!(found[0].diagnostic.message.contains(reported), "{}", found[0].diagnostic.message);
    }
    SourceElaboration::ir("module Top() { signal s: [[Bit; 65536]; 65536] = [[false; 65536]; 65536]; }", "Top");
    // a carrier array whose own count is past 64 bits
    let found = SourceElaboration::run("module Top() { signal s: [[Bit; 4294967296]; 4294967296] = [[false; 4294967296]; 4294967296]; }", "Top").expect_err("more elements than 64 bits count");
    assert_eq!(SourceElaboration::codes(&found), ["E0104"]);
}

/// The IR functions of a design: their names and the instances they record.
struct IrFunctions;

impl IrFunctions {
    /// The elaborated `Top` of `src`, which must pass `Ir::check`.
    fn of(items: &str, statements: &str) -> piperine_ir::Ir {
        SourceElaboration::ir(&format!("{items}\nmodule Top() {{ signal o: Electrical; }}\nanalog for Top {{ {statements} }}\n"), "Top")
    }

    /// The names of the functions, in id order.
    fn names(ir: &piperine_ir::Ir) -> Vec<String> {
        ir.functions().map(|function| function.name().to_string()).collect()
    }
}

#[test]
fn one_ir_function_per_distinct_instantiation_named_by_its_arguments() {
    // GN-02 AC 1, §3.8.10: a generic function is one IR function for each list of arguments, named from the function and
    // them, and each records the instance it is; a function as written records none
    let items = "fn pick<T>(a: T, b: T) -> T { a }\nfn plain(x: f64) -> f64 { x }";
    let ir = IrFunctions::of(items, "let x = pick(1.0, 2.0); let y = pick(true, false); let z = pick(3u8, 4u8); let w = plain(1.0); v(o) +> x + w;");
    let mut names = IrFunctions::names(&ir);
    names.sort();
    assert_eq!(names, ["pick::<bool>", "pick::<f64>", "pick::<u8>", "plain"]);
    for function in ir.functions() {
        match function.name() {
            "plain" => assert!(function.instance().is_none()),
            name => {
                let instance = function.instance().unwrap_or_else(|| panic!("`{name}` records its instance"));
                assert_eq!(instance.item, "pick");
                assert_eq!(instance.name(), name);
            }
        }
    }
}

#[test]
fn a_const_argument_over_const_parameters_wraps_at_its_type() {
    // EVAL-01 (§1 rule 6, §3.8.5): an argument over const parameters is the value the evaluator gives it, each operator at its type: 255
    // and 1 of `u8` are 0, not 256
    let items = "fn counted<const K: usize>(x: f64) -> f64 { x }\nfn over<const N: usize>(x: f64) -> f64 { counted::<{ ((N as u8) + 1u8) as usize }>(x) }";
    let ir = IrFunctions::of(items, "let x = over::<255>(1.0); v(o) +> x;");
    let mut names = IrFunctions::names(&ir);
    names.sort();
    assert_eq!(names, ["counted::<0>", "over::<255>"]);
}

#[test]
fn equal_arguments_make_one_instance() {
    // §3.8.10: two calls with equal arguments are one instance, whatever the values they pass
    let items = "fn pick<T>(a: T, b: T) -> T { a }";
    let ir = IrFunctions::of(items, "let x = pick(1.0, 2.0); let y = pick(3.0, 4.0); let z = pick::<f64>(5.0, 6.0); v(o) +> x + y + z;");
    assert_eq!(IrFunctions::names(&ir), ["pick::<f64>"]);
}

#[test]
fn an_endless_instantiation_chain_is_e0106() {
    // D7, re-pinned by EVAL-07 (Appendix C.2): `deep::<(f64,)>`, `deep::<((f64,),)>`, ... never ends: the 1 025th specialisation of
    // one function is the specialisation limit, `E0106` naming the function. It was `E0341` while a chain of open instantiations
    // was the bound; `E0341` is the instance depth of modules alone.
    let items = "fn deep<T>(x: T) -> f64 { deep((x,)) }";
    let found = GenericCall::found(items, "v(o) +> deep(1.0);");
    assert!(found.iter().any(|(code, message)| code == "E0106" && message.contains("`deep`")), "{found:?}");
}

#[test]
fn an_instantiation_chain_whose_type_doubles_is_e0106() {
    // Appendix C.2: `grow::<(f64, f64)>`, `grow::<((f64, f64), (f64, f64))>`, ... has 2^k values at its k-th level, so memory ends
    // long before 1 024 specialisations: the limit on the parts of a type ends it, naming the function. The chain goes
    // through a function, a method and two functions in turn
    let chains = [
        ("grow", "fn grow<T>(x: T, n: u32) -> u32 { if n == 0 { 0 } else { grow((x, x), n - 1) } }", "grow(1.0, 3)"),
        ("grow", "trait Grow { fn grow(self, n: u32) -> u32; }\nimpl<T> Grow for T { fn grow(self, n: u32) -> u32 { if n == 0 { 0 } else { (self, self).grow(n - 1) } } }", "1.0.grow(3)"),
        ("turn", "fn turn_one<T>(x: T, n: u32) -> u32 { if n == 0 { 0 } else { turn_two((x, x), n - 1) } }\nfn turn_two<T>(x: T, n: u32) -> u32 { if n == 0 { 0 } else { turn_one([(x, x); 2], n - 1) } }", "turn_one(1.0, 3)"),
    ];
    for (name, items, call) in chains {
        let found = GenericCall::found(items, &format!("let k = {call}; v(o) +> k as f64;"));
        assert!(found.iter().any(|(code, message)| code == "E0106" && message.contains(name) && message.contains("65536 parts")), "{name}: {found:?}");
        assert!(found.iter().all(|(code, _)| code == "E0106"), "{name}: {found:?}");
    }
}

/// Types that double at each step.
struct DoublingSource;

impl DoublingSource {
    /// `let`s that bind `a0` to a pair of `first` and each next name, up to `a{last}`, to a pair of the one before: with a `first` of one part,
    /// `a{k}` has 2^(k + 2) - 1.
    fn pairs(first: &str, last: usize) -> String {
        std::iter::once(format!("let a0 = ({first}, {first}); ")).chain((1..=last).map(|step| format!("let a{step} = (a{0}, a{0}); ", step - 1))).collect()
    }

    /// Structs `S0` to `S{last}`: `S0` holds two `f64` and each next one two of the one before.
    fn structs(last: usize) -> String {
        std::iter::once("struct S0 { a: f64, b: f64 }\n".to_string()).chain((1..=last).map(|step| format!("struct S{step} {{ a: S{0}, b: S{0} }}\n", step - 1))).collect()
    }
}

#[test]
fn a_type_has_at_most_65536_parts() {
    // Appendix C.2: `a14` has 65 535 parts, so a tuple of it alone has 65 536 and one more field is past the limit. Pairs of pairs with no
    // end in sight are the one `E0106` of the first type past it
    let names = DoublingSource::pairs("1.0", 14);
    let found = |last: &str| GenericCall::found("", &format!("{names}let whole = {last}; v(o) +> 1.0;"));
    assert_eq!(found("(a14,)"), Vec::<(String, String)>::new());
    let past = vec![("E0106".to_string(), "this type has more than 65536 parts (Appendix C.2)".to_string())];
    assert_eq!(found("(a14, 1.0)"), past);
    assert_eq!(GenericCall::found("", &format!("{}v(o) +> 1.0;", DoublingSource::pairs("1.0", 60))), past);
}

#[test]
fn the_fields_of_a_structure_are_parts_of_it() {
    // Appendix C.2: a struct of 2 000 fields is a type of 2 001 parts; structs that each hold two of the one before have 2^k values. The
    // top reads each function, for the run of a top reports what the top reaches
    let fields: String = (0..2000).map(|index| format!("f{index}: f64, ")).collect();
    assert_eq!(GenericCall::found(&format!("struct Wide {{ {fields} }}\nfn first(w: Wide) -> f64 {{ w.f0 + w.f1999 }}"), "let read = first; v(o) +> 1.0;"), Vec::<(String, String)>::new());
    let found = GenericCall::found(&format!("{}fn last(s: S60) -> f64 {{ 1.0 }}", DoublingSource::structs(60)), "let read = last; v(o) +> 1.0;");
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0106"], "{found:?}");
}

#[test]
fn a_type_the_code_of_an_instance_makes_is_held_to_the_limit() {
    // Appendix C.2: the argument has 2 047 parts and, for a `T` of one part, the largest type of `widen` 2 047 too: each is within the
    // limit and the type the instance makes of them is not
    let items = format!("fn widen<T>(x: T) -> f64 {{ {}1.0 }}", DoublingSource::pairs("x", 9));
    assert_eq!(GenericCall::found(&items, "v(o) +> widen(1.0);"), Vec::<(String, String)>::new());
    let found = GenericCall::found(&items, &format!("{}v(o) +> widen(a9);", DoublingSource::pairs("1.0", 9)));
    assert!(found.iter().any(|(code, message)| code == "E0106" && message.contains("`widen`")), "{found:?}");
}

/// The declarations of a design named `name`, with whether each writes a `<..>` list.
struct Declarations;

impl Declarations {
    /// The `generics_span.is_some()` of each declaration of `design` called `name`, in declaration order.
    fn written_generic(design: &piperine_language::pom::Design, name: &str) -> Vec<bool> {
        (0..design.declaration_count())
            .map(|index| design.declaration_data(piperine_language::pom::DeclarationId(index as u32)))
            .filter(|data| data.name.as_ref().is_some_and(|written| written.text == name))
            .map(|data| data.generics_span.is_some())
            .collect()
    }
}

#[test]
fn the_pom_keeps_the_generic_function_as_written() {
    // GN-02 AC 2, MD-25: elaboration only reads the design: the POM holds `pick<T>` once, with its list, before and after
    // instantiating it at `f64` and at `u8`, and no declaration is named for an instance (`pick::<f64>`); the instances
    // are IR functions
    let src = "fn pick<T>(a: T, b: T) -> T { a }\nmodule Top() { signal o: Electrical; }\nanalog for Top { let x = pick(1.0, 2.0); let y = pick(3u8, 4u8); v(o) +> x; }\n";
    let design = SourceElaboration::design(src);
    assert!(design.diagnostics().is_empty(), "{:?}", SourceElaboration::codes(design.diagnostics()));
    let before = Declarations::written_generic(&design, "pick");
    let ir = piperine_language::elaboration::Elaborator::new(&design).run("Top").unwrap_or_else(|found| panic!("{found:?}"));
    assert_eq!(before, [true], "one `pick`, written with its list");
    assert_eq!(Declarations::written_generic(&design, "pick"), before, "elaboration leaves the POM as it was");
    assert!(Declarations::written_generic(&design, "pick::<f64>").is_empty() && Declarations::written_generic(&design, "pick::<u8>").is_empty(), "no declaration for an instance");
    assert_eq!(IrFunctions::names(&ir).len(), 2, "the instances are IR functions");
}

#[test]
fn a_bound_that_writes_the_trait_arguments_picks_the_impl_of_that_list() {
    // GN-04 AC 5, T36: two `impl`s of `Convert<T>` for one type, `Convert<f64>` and `Convert<u8>`, are two IR functions,
    // and a call through `C: Convert<f64>` or `C: Convert<u8>` runs the one of its list (the bound's argument also gives
    // the result its type)
    let items = "trait Convert<T> { fn to(self) -> T; }\nstruct Cell;\nimpl Convert<f64> for Cell { fn to(self) -> f64 { 1.5 } }\nimpl Convert<u8> for Cell { fn to(self) -> u8 { 7 } }\nfn as_real<C: Convert<f64>>(c: C) -> f64 { c.to() }\nfn as_byte<C: Convert<u8>>(c: C) -> u8 { c.to() }";
    let ir = IrFunctions::of(items, "v(o) +> as_real(Cell) + as_byte(Cell) as f64;");
    // re-pinned by T180: an impl function's name carries the path of its trait (`FunctionName`)
    assert_eq!(IrFunctions::names(&ir), ["as_real::<Cell>", "Cell.Convert.to::<f64>", "as_byte::<Cell>", "Cell.Convert.to::<u8>"]);
}

#[test]
fn a_pattern_call_lowers_in_any_position() {
    // replaces `a_generic_extern_call_is_never_dropped_in_any_position` (T45, GAPS L68): `matches_bits` is lowered, never
    // dropped and never refused, wherever the function holding it is called from (a reaction, `analog` or a `let`) and
    // wherever it stands in the function (tail, `if` arm, block tail, `match` arm, `let`): the elaborated IR holds its masks
    let tails = [
        "fn f(x: Logic<8>) -> bool { matches_bits(x, \"0000001x\") }",
        "fn f(x: Logic<8>) -> bool { if x.is_x() { matches_bits(x, \"0000001x\") } else { false } }",
        "fn f(x: Logic<8>) -> bool { { matches_bits(x, \"0000001x\") } }",
        "fn f(x: Logic<8>) -> bool { match x.is_x() { true => false, false => matches_bits(x, \"0000001x\") } }",
        "fn f(x: Logic<8>) -> bool { let y = matches_bits(x, \"0000001x\"); y }",
    ];
    let positions = [
        "module Top(in clk: Bit, out d: Bit = false) { }\ndigital for Top { on clk.rise() { d <- f(Logic::from(3u8)); } }",
        "module Top() { signal o: Electrical; }\nanalog for Top { let y = f(Logic::from(3u8)); v(o) +> if y { 1.0 } else { 0.0 }; }",
        "module Top() { signal o: Electrical; let b = f(Logic::from(3u8)); }\nanalog for Top { v(o) +> if b { 1.0 } else { 0.0 }; }",
    ];
    for tail in tails {
        for position in positions {
            let src = format!("{tail}\n{position}\n");
            let found = ElaborationRefusals::of(&src);
            assert!(found.is_empty(), "{tail}\n{position}\n{found:?}");
        }
    }
}

#[test]
fn a_logic_call_in_a_function_tail_lowers() {
    // replaces `a_logic_call_in_a_function_tail_is_refused_by_name` (T45, GAPS L68): `logic("00000011")` as a function
    // tail, called from a reaction, `analog` and a body `let`, elaborates
    let tail = "fn g() -> Logic<8> { logic(\"0000001x\") }";
    for position in [
        "module Top(in clk: Bit, out d: Bit<Logic<8>>) { }\ndigital for Top { on clk.rise() { d <- g(); } }",
        "module Top() { signal o: Electrical; }\nanalog for Top { v(o) +> if g().is_high() { 1.0 } else { 0.0 }; }",
        "module Top() { signal o: Electrical; let b = g(); }\nanalog for Top { v(o) +> if b.is_high() { 1.0 } else { 0.0 }; }",
    ] {
        let found = ElaborationRefusals::of(&format!("{tail}\n{position}\n"));
        assert!(found.is_empty(), "{position}\n{found:?}");
    }
}

/// One value of each layout `encode` and `decode` lower through the level cast, with its level count.
struct LayoutCases;

impl LayoutCases {
    /// The `(name, value written in a call, level count)` of each layout of part I §2 rule 2 to 6 that is no `bool`,
    /// unsigned integer or hand-written type.
    const ALL: [(&'static str, &'static str, u32); 6] = [
        ("f64", "1.5", 64),
        ("i8", "-3i8", 8),
        ("struct", "Trio { a: 1u8, b: true, c: 2u8 }", 17),
        ("enum", "Mode::Y", 2),
        ("tuple", "(1u8, true)", 9),
        ("array", "[1u8, 2u8]", 16),
    ];

    /// A source whose reaction calls `function` on `value`, over the declarations every case uses.
    fn source(function: &str, value: &str) -> String {
        format!(
            "#[derive(Repr)]\nstruct Trio {{ a: u8, b: bool, c: u8 }}\n#[derive(Repr, PartialEq)]\nenum Mode {{ X, Y, Z }}\n\
             fn first<T: Repr>(x: T) -> bool {{ x.encode()[0] }}\n\
             fn back<T: Repr>(x: T) -> bool {{ match T::decode(x.encode()) {{ Some(_) => true, None => false }} }}\n\
             module Top(in clk: Bit, out d: Bit = false) {{ }}\n\
             digital for Top {{ on clk.rise() {{ d <- {function}({value}); }} }}\n"
        )
    }
}

#[test]
fn encode_and_decode_of_every_layout_lower_through_the_level_cast() {
    // GN-01 AC 1 residual (GAPS L70), §2 rules 2 to 6 and 9: `x.encode()` of `f64`, a signed integer, a derived struct,
    // enum, tuple and array is a `LevelCast` of `x` to `[bool; WIDTH]`, and `T::decode(levels)` into them a `LevelCast`
    // of the levels to `T`; the IR checks, and no `P0001` names either call
    for (name, value, levels) in LayoutCases::ALL {
        for function in ["first", "back"] {
            let ir = SourceElaboration::ir(&LayoutCases::source(function, value), "Top");
            let text = ir.to_string();
            assert!(text.contains("level_cast"), "{name} through `{function}` holds a level cast:\n{text}");
            assert!(text.contains(&format!("[bool; {levels}]")), "{name} through `{function}` names `[bool; {levels}]`:\n{text}");
        }
    }
}

#[test]
fn cast_between_widths_is_e0127_naming_both_types() {
    // §22.1.3 rule 2 as amended by T55: `cast` is `std/values.msl`'s generic function whose `where A::WIDTH == B::WIDTH` is
    // false for a cast between types of different widths, so the instantiation is `E0127` naming `cast::<Mode, u8>`
    let found = ElaborationRefusals::of("#[derive(Repr)] enum Mode { Idle, Run, Halt }\nmodule Top() { }\nanalog for Top { let a = cast::<Mode, u8>(Mode::Run); }\n");
    assert!(found.iter().any(|(code, message)| code == "E0127" && message.contains("Mode") && message.contains("u8")), "{found:?}");
}

/// A generic `Pair<T>` whose `Repr` is written by hand (two copies of the levels of `T`), carried at two arguments.
struct HandWrittenPair;

impl HandWrittenPair {
    /// The source: `Pair<u8>` and `Pair<bool>` each carried, so each instance is reached.
    const SOURCE: &'static str = "#[derive(PartialEq)] struct Pair<T> { a: T, b: T }\n\
        impl<T: Repr> Repr for Pair<T> {\n\
            const WIDTH: u32 = 2 * T::WIDTH;\n\
            fn encode(self) -> [bool; 2 * T::WIDTH] { let first = self.a.encode(); let second = self.b.encode(); [false; 2 * T::WIDTH] }\n\
            fn decode(levels: [bool; 2 * T::WIDTH]) -> Option<Pair<T>> { None }\n\
        }\n\
        module Top() { signal s: Bit<Pair<u8>> = Pair { a: 1u8, b: 2u8 }; signal t: Bit<Pair<bool>> = Pair { a: true, b: false }; }\n";
}

#[test]
fn each_instance_of_a_generic_hand_written_repr_has_its_own_codec() {
    // GN-32 AC 1 (§2 rule 2, §3.8.10): `Pair<u8>` and `Pair<bool>` are two arena entries, each `ReprForm::HandWritten` with the
    // folded `WIDTH` (`2 * T::WIDTH`: 16 and 2) and its own `encode` and `decode` named for the instance
    let ir = SourceElaboration::ir(HandWrittenPair::SOURCE, "Top");
    let mut found: Vec<(String, u32)> = Vec::new();
    for ty in ir.types() {
        if let piperine_ir::ReprForm::HandWritten { width, encode, decode, .. } = &ty.repr {
            let instance = ty.instance.as_ref().expect("a hand-written instance is an instance").arguments.join(", ");
            assert!(ir.function(*encode).name().contains("encode") && ir.function(*encode).name().contains(&instance), "{}", ir.function(*encode).name());
            assert!(ir.function(*decode).name().contains("decode") && ir.function(*decode).name().contains(&instance), "{}", ir.function(*decode).name());
            found.push((instance, *width));
        }
    }
    found.sort();
    assert_eq!(found, [("bool".to_string(), 2), ("u8".to_string(), 16)]);
}

#[test]
fn a_hand_written_repr_lowers_under_a_top_that_has_ports() {
    // §2 rule 2: the `encode` of a hand-written `Repr` that compares with a variant of its own type is lowered after the
    // top is placed; a top with a port placed by the host elaborates as any other (the elaborator once indexed past its
    // own tables here, `emitted.rs`)
    let src = "\
        #[derive(PartialEq)]\n\
        enum Gray { A, B }\n\
        impl Repr for Gray {\n\
            const WIDTH: u32 = 2;\n\
            fn encode(self) -> [bool; 2] { [self == Gray::B || self == Gray::A, self == Gray::B] }\n\
            fn decode(levels: [bool; 2]) -> Option<Gray> { Some(if levels[0] { Gray::B } else { Gray::A }) }\n\
        }\n\
        fn rank(g: Gray) -> f64 { match g { Gray::A => 1.0, Gray::B => 2.0 } }\n\
        module Leaf(p: Electrical) { g: Gray = Gray::B; }\n\
        analog for Leaf { v(p, gnd) +> rank(g); }\n";
    let ir = SourceElaboration::ir(src, "Leaf");
    assert!(ir.check().is_empty(), "{:?}", ir.check());
}

#[test]
fn a_const_fn_and_a_generic_repeat_fold_in_a_const_context() {
    // GN-14 AC 2 (§3.8, §1.8): a `const fn` called as a param value folds with arrays and loops, and an array repeat whose
    // length reads a const generic folds in a generic `const fn` called with explicit arguments
    let src = "\
        fn poly_q(coefficients: [f64; 3]) -> f64 { let sum = 0.0; for k in 0..3 { sum += coefficients[k] * (k as f64 + 1.0); } sum }\n\
        fn zeros<const N: usize>() -> [f64; N + 1] { [0.0; N + 1] }\n\
        fn tail_sum<const N: usize>(xs: [f64; N]) -> f64 { let wide = [1.0; N + 1]; let sum = 0.0; for k in 0..N + 1 { sum += wide[k]; } sum + xs[N - 1] }\n\
        module Top() {\n\
            q: f64 = poly_q([1.0, 2.0, 3.0]);\n\
            z: f64 = zeros::<3>()[3] + 7.0;\n\
            t: f64 = tail_sum([4.0, 5.0]);\n\
        }\n";
    let ir = SourceElaboration::ir(src, "Top");
    let real = |name: &str| match IrReading::default_of(&ir, name) {
        piperine_ir::TypeConstant::Real(value) => value.get(),
        other => panic!("{name} is {other:?}"),
    };
    assert_eq!(real("q"), 1.0 + 4.0 + 9.0, "a `const fn` over an array and a loop");
    assert_eq!(real("z"), 7.0, "an array repeat of a generic length (3 + 1 = 4 elements)");
    assert_eq!(real("t"), 3.0 + 5.0, "a repeat of `N + 1` read in a loop");
}

#[test]
fn a_struct_that_holds_a_generic_instance_has_the_instances_entry() {
    // resolved-nets T27 (the library's `Driven` holds a `Logic<1>`): a struct whose field is the instance `G<1>` of a generic
    // struct gets an arena entry for that instance too, so its constant is a struct of a struct and the IR checks
    let src = "\
        #[derive(Repr)]\n\
        struct G<const N: usize> { x: UInt<N> }\n\
        #[derive(Repr)]\n\
        struct H { g: G<1> }\n\
        module Top() { signal h: Bit<H> = H { g: G { x: 1 } }; }\n";
    let ir = SourceElaboration::ir(src, "Top");
    assert!(ir.check().is_empty(), "the IR with a nested generic instance checks");
}

/// A struct with a generic method over a length `K + 1`, called by a generic function over its own `N`.
struct MethodLength;

impl MethodLength {
    /// The items: the method, and a function that calls it with `b` written as `second`.
    fn items(second: &str) -> String {
        format!(
            "struct Gauge {{ gain: f64 }}\nimpl Gauge {{ fn pair<const K: usize>(self, a: [f64; K], b: [f64; K + 1]) -> f64 {{ a[0] * b[0] * self.gain }} }}\n\
             fn call<const N: usize>(a: [f64; N], b: {second}) -> f64 {{ let g = Gauge {{ gain: 2.0 }}; g.pair(a, b) }}"
        )
    }
}

#[test]
fn a_generic_method_over_a_length_elaborates_when_the_count_is_right() {
    // the method's `K` is inferred as `N` from `a`, so `b` must be `[f64; N + 1]`: three values after two
    let found = GenericCall::found(&MethodLength::items("[f64; N + 1]"), "v(o) +> call([1.0, 2.0], [1.0, 2.0, 3.0]);");
    assert_eq!(found, Vec::<(String, String)>::new());
}

#[test]
fn a_generic_method_over_a_length_is_e0180_naming_the_instantiation_when_the_count_is_wrong() {
    // `b` is `[f64; N]` where the method wants `[f64; N + 1]`: judged when `call::<2>` is instantiated
    let found = GenericCall::found(&MethodLength::items("[f64; N]"), "v(o) +> call([1.0, 2.0], [1.0, 2.0]);");
    assert!(found.iter().any(|(code, message)| code == "E0180" && message.contains("`call::<2>`") && message.contains("an array of 3 elements is expected, found one of 2")), "{found:?}");
}

/// A struct whose methods take written generic arguments: a const length `K + 1` and a type `T`.
struct MethodWrittenArguments;

impl MethodWrittenArguments {
    /// The `(code, message)` of elaborating `statement`, after the struct and a caller `call` that holds `body`.
    fn found(call: &str, statement: &str) -> Vec<(String, String)> {
        let items = format!(
            "struct Gauge {{ gain: f64 }}\nimpl Gauge {{\n    fn first<const K: usize>(self, a: [f64; K + 1]) -> f64 {{ a[0] * self.gain }}\n    fn pick<T>(self, x: T) -> T {{ x }}\n}}\n{call}"
        );
        GenericCall::found(&items, statement)
    }
}

#[test]
fn a_method_with_written_arguments_with_a_const_length_resolves_the_method_generics_when_the_count_is_right() {
    // `first::<N>` fixes `K = N`, so `a` must be `[f64; N + 1]`
    let call = "fn fits<const N: usize>(a: [f64; N + 1]) -> f64 { let g = Gauge { gain: 2.0 }; g.first::<N>(a) }";
    assert_eq!(MethodWrittenArguments::found(call, "v(o) +> fits::<2>([1.0, 2.0, 3.0]);"), Vec::<(String, String)>::new());
    // at a literal, `first::<2>` wants three values
    let literal = "fn at_two() -> f64 { let g = Gauge { gain: 2.0 }; g.first::<2>([1.0, 2.0, 3.0]) }";
    assert_eq!(MethodWrittenArguments::found(literal, "v(o) +> at_two();"), Vec::<(String, String)>::new());
}

#[test]
fn a_method_with_written_arguments_with_a_const_length_is_e0180_when_the_count_is_wrong() {
    let literal = "fn at_two() -> f64 { let g = Gauge { gain: 2.0 }; g.first::<2>([1.0, 2.0]) }";
    let found = MethodWrittenArguments::found(literal, "v(o) +> at_two();");
    assert!(found.iter().any(|(code, message)| code == "E0180" && message.contains("[f64; 3]") && message.contains("[f64; 2]")), "{found:?}");
    // through the caller's own `N`: the instantiation is judged
    let call = "fn short<const N: usize>(a: [f64; N]) -> f64 { let g = Gauge { gain: 2.0 }; g.first::<N>(a) }";
    let judged = MethodWrittenArguments::found(call, "v(o) +> short([1.0, 2.0]);");
    assert!(judged.iter().any(|(code, message)| code == "E0180" && message.contains("`short::<2>`")), "{judged:?}");
}

#[test]
fn a_method_with_written_arguments_with_a_type_argument_is_the_argument_the_method_takes() {
    let found = MethodWrittenArguments::found("fn same() -> f64 { let g = Gauge { gain: 2.0 }; g.pick::<f64>(1.5) }", "v(o) +> same();");
    assert_eq!(found, Vec::<(String, String)>::new());
}

#[test]
fn a_method_with_written_arguments_that_conflicts_with_the_argument_or_the_count_is_refused_as_a_function_is() {
    // `pick::<bool>(1.5)`: the written `T = bool` meets an `f64`, so no candidate takes the argument: `E0161`, the code of a method by
    // the dot (§3.2.18; it was the `E0180` of a function's turbofish until the decision of 2026-12-24)
    let conflict = MethodWrittenArguments::found("fn clash() -> f64 { let g = Gauge { gain: 2.0 }; if g.pick::<bool>(1.5) { 1.0 } else { 0.0 } }", "v(o) +> clash();");
    assert!(conflict.iter().any(|(code, _)| code == "E0161"), "{conflict:?}");
    // two arguments for one parameter: E0187, as for a function
    let count = MethodWrittenArguments::found("fn many() -> f64 { let g = Gauge { gain: 2.0 }; g.pick::<f64, f64>(1.5) }", "v(o) +> many();");
    assert!(count.iter().any(|(code, message)| code == "E0187" && message.contains("takes at most 1 generic arguments, found 2")), "{count:?}");
}

#[test]
fn encode_of_a_concrete_built_in_or_derived_value_lowers_as_a_parameter_does() {
    // §2 rule 8 and NAME-06 AC 6: `x.encode()` and `Repr::encode(x)` on a `u8`, an `f64` and a derived struct are found by the
    // lookup of the `impl Repr` of `std` or of the derive, and lower to the levels of the value as the call through `T: Repr` does
    for (name, value, levels) in [("u8", "let x: u8 = 5u8;", 8), ("f64", "let x: f64 = 1.5;", 64), ("struct", "let x = Trio { a: 1u8, b: true, c: 2u8 };", 17)] {
        for call in ["x.encode()", "Repr::encode(x)"] {
            let source = format!(
                "#[derive(Repr)]\nstruct Trio {{ a: u8, b: bool, c: u8 }}\nmodule Top(in clk: Bit, out d: Bit = false) {{ }}\n\
                 digital for Top {{ on clk.rise() {{ {value} let l = {call}; d <- l[0]; }} }}\n"
            );
            let text = SourceElaboration::ir(&source, "Top").to_string();
            assert!(text.contains(&format!("[bool; {levels}]")), "{name} through `{call}` holds its levels:\n{text}");
        }
    }
}

#[test]
fn decode_through_the_name_of_a_derived_type_lowers_as_a_parameter_does() {
    // `Trio::decode(levels)` of a type that derives `Repr` is the level cast of the levels to the type, as `T::decode` is
    let source = "#[derive(Repr)]\nstruct Trio { a: u8, b: bool, c: u8 }\nmodule Top(in clk: Bit, out d: Bit = false) { }\n\
                  digital for Top { on clk.rise() { let t = Trio { a: 1u8, b: true, c: 2u8 }; match Trio::decode(t.encode()) { Some(_) => { d <- true; } None => { d <- false; } } } }\n";
    let text = SourceElaboration::ir(source, "Top").to_string();
    assert!(text.contains("level_cast"), "the decode is a level cast:\n{text}");
}

/// The names of the free functions of designs whose files hold functions of one name.
struct SharedNames;

impl SharedNames {
    /// The whole standard library, its root file ending with `items`.
    fn library(items: &str) -> DesignBuilder {
        StandardLibrary::paths().fold(Design::builder(), |builder, path| {
            let text = StandardLibrary::file(path).unwrap_or_default();
            let text = if path == "std/lib.msl" { format!("{text}\n{items}\n") } else { text.to_string() };
            builder.std_source(path, text)
        })
    }

    /// The sorted names of the functions of the elaborated `Top` of `design`, which must be clean and pass `Ir::check`.
    fn of(design: &Design) -> Vec<String> {
        assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics());
        let ir = Elaborator::new(design).run("Top").unwrap_or_else(|found| panic!("{found:?}"));
        assert_eq!(ir.check(), vec![], "{ir}");
        let mut names = IrFunctions::names(&ir);
        names.sort();
        names
    }

    /// The source of a `Top` whose `analog` block contributes `value`, after `items`.
    fn top(items: &str, value: &str) -> String {
        format!("{items}\nmodule Top() {{ signal o: Electrical; }}\nanalog for Top {{ v(o) +> {value}; }}\n")
    }
}

#[test]
fn functions_of_one_name_are_named_by_their_paths() {
    // T893 (fault F10): two private functions of one name in two files of the library are two functions of the IR, named by their
    // paths; the name of one does not change with what else the design reads, so a design that reads one file names it the same
    let diode = "pub mod diode { fn density(x: f64) -> f64 { x * 2.0 } pub fn one(x: f64) -> f64 { density(x) } }";
    let jfet = "pub mod jfet { fn density(x: f64) -> f64 { x * 3.0 } pub fn two(x: f64) -> f64 { density(x) } }";
    let both = SharedNames::top("use std::parts::diode::one;\nuse std::parts::jfet::two;", "one(1.0) + two(1.0)");
    let expected = ["std::parts::diode::density", "std::parts::diode::one", "std::parts::jfet::density", "std::parts::jfet::two"];
    for order in [[diode, jfet], [jfet, diode]] {
        let design = SharedNames::library(&format!("pub mod parts {{ {} }}", order.join(" "))).source("top.msl", both.as_str()).build();
        assert_eq!(SharedNames::of(&design), expected, "the order of the files names nothing");
    }
    let alone = SharedNames::library(&format!("pub mod parts {{ {diode} }}")).source("top.msl", SharedNames::top("use std::parts::diode::one;", "one(1.0)")).build();
    assert_eq!(SharedNames::of(&alone), expected[..2], "the names of a design that reads one of the two");

    // the functions of two `mod`s of a project, and the instances of a generic function they and their closures are given to
    let apply = "fn apply<G: Fn(f64) -> f64>(g: G, x: f64) -> f64 { g(x) }";
    let a = "mod a { pub fn f(x: f64) -> f64 { x } pub fn held(x: f64) -> f64 { super::apply(|y: f64| y + 1.0, x) } }";
    let b = "mod b { pub fn f(x: f64) -> f64 { x * 2.0 } pub fn held(x: f64) -> f64 { super::apply(|y: f64| y + 2.0, x) } }";
    for items in [[apply, a, b], [b, a, apply]] {
        let source = SharedNames::top(&items.join("\n"), "apply(a::f, 1.0) + apply(b::f, 1.0) + a::held(1.0) + b::held(1.0)");
        let names = SharedNames::of(&SourceElaboration::design(&source));
        for name in ["a::f", "b::f", "a::held", "b::held", "apply::<a::f>", "apply::<b::f>", "apply::<closure$a::held$0>", "apply::<closure$b::held$0>"] {
            assert_eq!(names.iter().filter(|found| *found == name).count(), 1, "`{name}`: {names:?}");
        }
    }
}

#[test]
fn functions_of_one_path_in_two_crates_are_named_by_their_crates() {
    // T893: `fir::gain` of the root crate and of a dependency are two functions, each named by its crate
    let mut graph = CrateGraph::new();
    let bench = graph.add_crate("bench", "bench.msl").expect("the bench crate");
    let filters = graph.add_crate("filters", "filters.msl").expect("the filters crate");
    graph.add_dependency(bench, "filters", filters).expect("the bench depends on filters");
    let source = SharedNames::top("mod fir { pub fn gain(x: f64) -> f64 { x } }", "fir::gain(1.0) + filters::fir::gain(1.0)");
    let design = Design::builder().source("bench.msl", source).source("filters.msl", "pub mod fir { pub fn gain(x: f64) -> f64 { x * 2.0 } }\n").crates(graph).build();
    assert_eq!(SharedNames::of(&design), ["crate$bench::fir::gain", "crate$filters::fir::gain"]);
}
