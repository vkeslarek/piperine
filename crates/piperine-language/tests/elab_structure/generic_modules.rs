//! Scope: the elaborator's generic module instances (part III §8): one body per distinct list of
//! generic arguments, a false module `where` reported for the instance, a chain of growing arguments bounded, the lengths
//! over the params of a module compared in each body, the traits an `impl` gives a type built from a parameter, and the POM
//! left as written.

use piperine_ir::{CarrierRole, Ir};
use piperine_language::elaboration::Elaborator;
use piperine_language::pom::{Design, DesignDiagnostic};

/// A design over the real standard library, elaborated, generic modules among them.
struct ModuleElaboration;

impl ModuleElaboration {
    /// The elaboration of `top` of `src`.
    fn run(src: &str, top: &str) -> Result<Ir, Vec<DesignDiagnostic>> {
        let design = Design::builder().source("top.msl", src).build();
        assert!(design.diagnostics().is_empty(), "the source must be clean: {:?}", design.diagnostics());
        Elaborator::new(&design).run(top)
    }

    /// The `(code, message)` of each diagnostic of elaborating `top`.
    fn refused(src: &str, top: &str) -> Vec<(String, String)> {
        match Self::run(src, top) {
            Ok(_) => Vec::new(),
            Err(found) => found.iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect(),
        }
    }
}

#[test]
fn one_body_per_distinct_module_instance_and_the_pom_as_written() {
    // GN-15 AC 1, GN-13 AC 4: a placement is lowered at its arguments, equal arguments share one body, and the POM keeps
    // the generic module and each placement as written
    let src = "module Tap<const N: usize>(a: Electrical, b: Electrical) where N >= 1 { k: f64 = 1.0; }\n\
               module Top() { signal x: Electrical; signal y: Electrical;\n\
               let p = Tap::<2>(x, y); let q = Tap::<2>(y, x); let r = Tap::<3>(x, y); }\n";
    let ir = ModuleElaboration::run(src, "Top").unwrap_or_else(|found| panic!("{found:?}"));
    assert!(ir.check().is_empty(), "{:?}", ir.check());
    let mut names: Vec<String> = ir.bodies().map(|body| body.name().to_string()).collect();
    names.sort();
    assert_eq!(names, ["Tap::<2>", "Tap::<3>", "Top"], "one body per distinct list of arguments");
    let design = Design::builder().source("top.msl", src).build();
    let tap = design.module("Tap").expect("the generic module stays in the POM");
    assert_eq!(tap.generics().len(), 1, "its generic parameter is as written");
    let top = design.module("Top").expect("Top");
    assert_eq!(top.instances().len(), 3, "each placement is walkable as written");
    assert_eq!(design.modules().len(), 2, "no instance body is a module of the POM");
}

#[test]
fn a_false_module_where_is_e0304_naming_the_instance() {
    // GN-13 AC 4: the `where` of a module is discharged for each instance; a false one names `Tap::<0>`. Re-pinned from
    // `E0304`, the code of a `where` that is no `bool` expression: a false `where` is `E0317` whatever writes it (question 12, §8.1.1); the
    // test keeps the name the proofs cite
    let src = "module Tap<const N: usize>(a: Electrical, b: Electrical) where N >= 1 { }\n\
               module Top() { signal x: Electrical; signal y: Electrical; let p = Tap::<0>(x, y); }\n";
    let found = ModuleElaboration::refused(src, "Top");
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0317"], "{found:?}");
    assert!(found[0].1.contains("`Tap::<0>`"), "{}", found[0].1);
}

#[test]
fn a_chain_of_growing_module_arguments_is_e0341() {
    // D7: a module that places itself at a growing argument never ends; the chain is cut at depth 1 024 naming the module
    let src = "module Grow<const N: usize>(a: Electrical) { let next = Grow::<{ N + 1 }>(a); }\n\
               module Top() { signal x: Electrical; let g = Grow::<1>(x); }\n";
    let found = ModuleElaboration::refused(src, "Top");
    assert!(found.iter().any(|(code, message)| code == "E0341" && message.contains("Grow")), "{found:?}");
}

#[test]
fn a_chain_of_module_arguments_that_double_is_e0106() {
    // Appendix C.2: the type argument has 2^k values at the k-th level, so the limit on the parts of a type comes before the instance depth
    let src = "module Grow<T>(a: Electrical) { let next = Grow::<(T, T)>(a); }\n\
               module Top() { signal x: Electrical; let g = Grow::<f64>(x); }\n";
    let found = ModuleElaboration::refused(src, "Top");
    assert!(found.iter().any(|(code, message)| code == "E0106" && message.contains("`Grow`")), "{found:?}");
}

#[test]
fn a_param_read_by_a_generic_argument_or_a_length_is_structural() {
    // GN-20 AC 1 (§8.1.2): `count` is read by the const generic argument of `Taps::<{ count }>` and `n` by the length of an
    // array: each fixes structure, so each param is `structural` in the body that holds it and the body is lowered per value
    let src = "module Taps<const N: usize>(a: Electrical) { signal rails: [Electrical; N]; }\n\
               module Top() { count: usize = 2; n: usize = 3; signal x: Electrical; signal sized: [Electrical; n]; let t = Taps::<{ count }>(x); }\n";
    let ir = ModuleElaboration::run(src, "Top").unwrap_or_else(|found| panic!("{found:?}"));
    assert!(ir.check().is_empty(), "{:?}", ir.check());
    let top = ir.bodies().find(|body| body.name().starts_with("Top")).expect("a body of Top");
    let structural: Vec<&str> = top.params().iter().filter(|param| param.is_structural()).map(|param| param.name.as_str()).collect();
    assert_eq!(structural, ["count", "n"], "the params the generic argument and the length read");
    assert!(ir.bodies().any(|body| body.name() == "Taps::<2>"), "the instance takes the value of `count`");
}

#[test]
fn a_resolved_nature_parameter_lowers_to_a_resolved_carrier_of_the_instance_nature() {
    // §22.3: `Tribuf<W>` placed on `Line` is the body `Tribuf::<Line>`, whose `w` is a resolved carrier of `Line` driven
    // by the instance, and the placement on a nature without the `impl` is refused at the check, not here
    let src = "nature Line; impl Discrete<Driven> for Line {}\n\
               impl Resolve<Driven> for Line { fn resolve<const N: usize>(drives: [Driven; N]) -> Driven { Driven::strongest(drives) } }\n\
               module Top() { signal n: Line; let a = Tribuf(n, true, true); let b = Pullup(n); }\n";
    let ir = ModuleElaboration::run(src, "Top").unwrap_or_else(|found| panic!("{found:?}"));
    assert!(ir.check().is_empty(), "{:?}", ir.check());
    let names: Vec<String> = ir.bodies().map(|body| body.name().to_string()).collect();
    assert!(names.iter().any(|name| name == "Tribuf::<Line>") && names.iter().any(|name| name == "Pullup::<Line>"), "{names:?}");
    let tribuf = ir.bodies().find(|body| body.name() == "Tribuf::<Line>").expect("the instance body");
    let w = tribuf.carriers().iter().find(|carrier| carrier.name == "w").expect("the port `w`");
    assert!(matches!(w.role, CarrierRole::Resolved { port: true, .. }), "`w` is a resolved port of the instance: {:?}", w.role);
    let net = ir.nets().find(|net| net.path() == "Top.n").expect("the net of `n`");
    let resolution = net.resolution().expect("`n` is a resolved net of `Line`");
    assert_eq!(resolution.drives.len(), 2, "the tribuf and the pull-up each hold one drive of it");
}

#[test]
fn a_generic_module_passing_its_resolved_nature_on_lowers_its_inner_instances_at_the_nature() {
    // §22.3.8: `Tgate<W>` places `Tran(a, y, s)` on its own `W`; the instance `Tgate::<Line>` places `Tran::<Line>`, not a
    // body of the parameter
    let src = "nature Line; impl Discrete<Driven> for Line {}\n\
               impl Resolve<Driven> for Line { fn resolve<const N: usize>(drives: [Driven; N]) -> Driven { Driven::strongest(drives) } }\n\
               module Top() { signal a: Line; signal y: Line; let g = Tgate(a, y, true, false); }\n";
    let ir = ModuleElaboration::run(src, "Top").unwrap_or_else(|found| panic!("{found:?}"));
    assert!(ir.check().is_empty(), "{:?}", ir.check());
    let names: Vec<String> = ir.bodies().map(|body| body.name().to_string()).collect();
    assert!(names.iter().any(|name| name == "Tran::<Line>") && names.iter().all(|name| !name.contains("::<W>")), "{names:?}");
}

/// `Tri` has a param of length `N + 1`, placed by `Outer` at its own `M`: the length is judged at each instantiation of `Outer`.
struct NestedLength;

impl NestedLength {
    /// The design of `Outer::<top_argument>` placing `Tri::<M>` with `values` as its coefficients, `length` the length `Tri` declares.
    fn source(length: &str, values: &str, top_argument: u32) -> String {
        format!(
            "module Tri<const N: usize>(p: Electrical, n: Electrical) {{ c: [f64; {length}]; }}\nanalog<N> for Tri<N> {{ i(p, n) +> v(p, n) * c[0]; }}\n\
             module Outer<const M: usize>(p: Electrical) {{ let t = Tri::<M> {{ c: [{values}] }}(p, gnd); }}\n\
             module Top() {{ signal a: Electrical; let o = Outer::<{top_argument}>(a); }}\n"
        )
    }
}

#[test]
fn a_length_over_a_const_generic_placed_under_a_generic_placer_is_judged_at_the_placer_instance() {
    // §1.2.3: `c: [f64; N + 1]` placed as `Tri::<M>` inside `Outer::<2>` is `[f64; 3]`: three values fit
    let ir = ModuleElaboration::run(&NestedLength::source("N + 1", "1.0, 2.0, 3.0", 2), "Top").unwrap_or_else(|found| panic!("{found:?}"));
    assert!(ir.check().is_empty(), "{:?}", ir.check());
    // `N * (N + 1) / 2` at `Outer::<3>` is `[f64; 6]`
    let triangle = ModuleElaboration::run(&NestedLength::source("N * (N + 1) / 2", "1.0, 2.0, 3.0, 4.0, 5.0, 6.0", 3), "Top").unwrap_or_else(|found| panic!("{found:?}"));
    assert!(triangle.check().is_empty(), "{:?}", triangle.check());
}

#[test]
fn a_wrong_count_of_values_under_a_generic_placer_is_e0180_naming_the_instance() {
    // three values against `[f64; 4]` at `Outer::<3>`, and five against `[f64; 6]`
    for (length, values, argument) in [("N + 1", "1.0, 2.0, 3.0", 3), ("N * (N + 1) / 2", "1.0, 2.0, 3.0, 4.0, 5.0", 3)] {
        let found = ModuleElaboration::refused(&NestedLength::source(length, values, argument), "Top");
        assert!(found.iter().any(|(code, message)| code == "E0180" && message.contains("Outer::<3>")), "{length}: {found:?}");
    }
}

/// A source generic over a waveform with a default, and the waveforms a placement may name.
const WAVEFORM_SOURCE: &str = "trait Waveform { }\n\
module no_waveform() -> f64 { 0.0 }\n\
module ramp() -> f64 { slope: f64 = 1.0; slope }\n\
impl Waveform for no_waveform { }\n\
impl Waveform for ramp { }\n\
module VoltageSource<W: Waveform + Fn() -> f64 = no_waveform>(p: Electrical, n: Electrical) { waveform: W = no_waveform {}; pub let w = waveform(); }\n";

#[test]
fn a_placement_that_leaves_the_template_out_places_the_default() {
    // SM-20 (§8.4.3): a placement that neither writes nor infers `W` places `no_waveform`; one that binds `ramp` places `ramp`
    let bare = format!("{WAVEFORM_SOURCE}module Top() {{ signal a: Electrical; let v = VoltageSource(a, gnd); }}\n");
    let ir = ModuleElaboration::run(&bare, "Top").unwrap_or_else(|found| panic!("{found:?}"));
    let placed: Vec<String> = ir.instances().map(|i| format!("{} {}", i.path(), i.body().name())).collect();
    assert!(ir.instance_at("Top.v").is_some_and(|instance| instance.body().name().contains("module `no_waveform`")), "the default waveform is placed: {placed:?}");
    let bound = format!("{WAVEFORM_SOURCE}module Top() {{ signal a: Electrical; let v = VoltageSource(a, gnd) {{ waveform: ramp {{ slope: 2.0 }} }}; }}\n");
    let ir = ModuleElaboration::run(&bound, "Top").unwrap_or_else(|found| panic!("{found:?}"));
    let placed: Vec<String> = ir.instances().map(|i| format!("{} {}", i.path(), i.body().name())).collect();
    assert!(ir.instance_at("Top.v").is_some_and(|instance| instance.body().name().contains("module `ramp`")), "the bound waveform is placed: {placed:?}");
}

#[test]
fn a_trait_constant_folds_at_the_instantiation() {
    // §3.7.1: `W::GIVEN` of a module generic over `W: Waveform` is the value the impl of the module `W` names gives
    let items = "trait Waveform { const GIVEN: bool; }\n\
                 module pulse() -> f64 { 1.0 }\n\
                 module idle() -> f64 { 0.0 }\n\
                 impl Waveform for pulse { const GIVEN: bool = true; }\n\
                 impl Waveform for idle { const GIVEN: bool = false; }\n\
                 module Source<W: Waveform + Fn() -> f64>(a: Electrical) { given: bool = W::GIVEN; }\n";
    let source = format!("{items}module Top() {{ signal a: Electrical; let lit = Source::<pulse>(a); let dark = Source::<idle>(a); }}\n");
    let ir = ModuleElaboration::run(&source, "Top").unwrap_or_else(|found| panic!("{found:?}"));
    let given = |path: &str| ir.instance_at(path).and_then(|instance| instance.param(0).copied()).unwrap_or_else(|| panic!("no param at {path}"));
    assert_eq!(given("Top.lit"), piperine_ir::TypeConstant::Bool(true));
    assert_eq!(given("Top.dark"), piperine_ir::TypeConstant::Bool(false));
}

#[test]
fn what_a_generic_module_writes_folds_under_the_arguments_of_its_instance() {
    // T894 (fault F6; §8.1.1, §8.1.16, §8.1.19): the `where` of a param, the value a child is given and the default of a param that
    // a later default reads each call or read what depends on `N`, and each is folded for the instance: `N` is 2 or 3 as it is placed
    let items = "fn is_pair<const N: usize>(m: [f64; N]) -> bool { N == 2 }\n\
                 fn total<const N: usize>(m: [f64; N]) -> f64 { if N == 3 { m[0] * 3.0 } else { 0.0 } }\n\
                 module Child(a: Electrical) { sum: f64 = 1.0; }\n\
                 module Pair<const N: usize>(a: [Electrical; N]) { r: [f64; N] where is_pair(r); }\n\
                 module Given<const N: usize>(a: Electrical) { r: [f64; N]; let c = Child(a) { sum: total(r) }; }\n\
                 module Keyed<const N: usize>(a: Electrical) { base: f64 = if N == 2 { 1.5 } else { 0.5 }; twice: f64 = base * 2.0; }\n\
                 module Around<const N: usize>(a: Electrical) { let two = Keyed::<2>(a); let three = Keyed::<3>(a); }\n";
    let top = |body: &str| format!("{items}module Top() {{ signal x: Electrical; signal pair: [Electrical; 2]; signal trio: [Electrical; 3]; {body} }}\n");

    let ir = ModuleElaboration::run(&top("let p = Pair(pair) { r: [1.0, 1.0] }; let g = Given::<3>(x) { r: [2.0, 2.0, 2.0] }; let o = Around::<3>(x);"), "Top").unwrap_or_else(|found| panic!("{found:?}"));
    assert!(ir.check().is_empty(), "{:?}", ir.check());
    assert!(ir.instance_at("Top.p").is_some());
    let sum = ir.instance_at("Top.g.c").and_then(|child| child.param(0).copied());
    assert_eq!(sum, Some(piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(6.0))), "three of 2.0");
    for (path, twice) in [("Top.o.two", 3.0), ("Top.o.three", 1.0)] {
        let held = ir.instance_at(path).and_then(|keyed| keyed.param(1).copied());
        assert_eq!(held, Some(piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(twice))), "the defaults of {path} read its own `N`, whatever the `N` around it");
    }

    // the same `where` at three elements is false, and is the refusal of a `where`
    let found = ModuleElaboration::refused(&top("let p = Pair(trio) { r: [1.0, 1.0, 1.0] };"), "Top");
    assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0317"], "{found:?}");
}

/// A module `D` with a length over its param `n`, placed by `Top` with the block `given`.
struct SizedModule;

impl SizedModule {
    /// The source of `D`, whose items are `items`, placed with `given` (` { n: 2 }`, or nothing).
    fn source(items: &str, given: &str) -> String {
        format!("{items}\nmodule Top() {{ signal a: Electrical; let d = D(a){given}; }}\n")
    }
}

#[test]
fn a_length_over_a_param_is_compared_in_each_body() {
    // §1.2.3 with §8.1.2: `[f64; n]` has its length in the body `n` is known for, so the two that met in the module are compared
    // there: one body of `D` agrees and another does not
    let expected = "an array of 3 elements is expected, found one of 2";
    let differ = |found: &[(String, String)]| found.iter().any(|(code, message)| code == "E0180" && message.contains("mismatched types in `D`") && message.contains(expected));
    let forms = [
        "module D(p: Electrical) { n: usize = 3; }\nanalog for D { let x: [f64; n] = [1.0, 2.0]; i(p) +> x[0]; }",
        "module D(p: Electrical) { n: usize = 3; t: [f64; n] = [1.0, 2.0]; }\nanalog for D { i(p) +> t[0]; }",
        "module D(p: Electrical) { n: usize = 1; }\nanalog for D { let x: [f64; n + 2] = [1.0, 2.0]; i(p) +> x[0]; }",
    ];
    for form in forms {
        let found = ModuleElaboration::refused(&SizedModule::source(form, ""), "Top");
        assert!(differ(&found), "{form}: {found:?}");
    }
    assert!(ModuleElaboration::run(&SizedModule::source(forms[0], " { n: 2 }"), "Top").is_ok(), "two elements where `n` is 2");
    // the length found is the one over the param, handed to a function and as the argument of a generic type
    let passed = "fn first(x: [f64; 3]) -> f64 { x[0] }\nmodule D(p: Electrical) { n: usize = 2; }\nanalog for D { i(p) +> first([1.0; n]); }";
    let found = ModuleElaboration::refused(&SizedModule::source(passed, ""), "Top");
    assert!(differ(&found), "{found:?}");
    let argument = "struct Tail<const N: usize> { w: [f64; N] }\nmodule D(p: Electrical) { n: usize = 3; }\nanalog for D { let t: Tail<{ n }> = Tail { w: [1.0, 2.0] }; i(p) +> t.w[0]; }";
    let found = ModuleElaboration::refused(&SizedModule::source(argument, ""), "Top");
    assert!(differ(&found), "{found:?}");
    // inside the type argument of an `Option`
    let held = "module D(p: Electrical) { n: usize = 3; }\nanalog for D { let x: Option<[f64; n]> = Some([1.0, 2.0]); i(p) +> v(p); }";
    let found = ModuleElaboration::refused(&SizedModule::source(held, ""), "Top");
    assert!(differ(&found), "{found:?}");
}

#[test]
fn a_value_given_to_a_module_is_compared_with_the_length_its_params_give() {
    // §8.1.2 and §8.1.13: the length wanted reads the params of the module placed, the one found those of the module that places it
    let param = "module D(p: Electrical) { n: usize = 2; t: [f64; n]; }\nanalog for D { i(p) +> t[0]; }";
    assert!(ModuleElaboration::run(&SizedModule::source(param, " { t: [1.0, 2.0] }"), "Top").is_ok());
    let found = ModuleElaboration::refused(&SizedModule::source(param, " { n: 3, t: [1.0, 2.0] }"), "Top");
    assert!(found.iter().any(|(code, message)| code == "E0180" && message == "mismatched types in `D`: an array of 3 elements is expected, found one of 2"), "{found:?}");
    // a value input of a module with a result, whose body is part of the one that places it
    let input = |length: u32| format!("module H(x: [f64; n]) -> f64 {{ n: usize = {length}; x[0] }}\nmodule D(p: Electrical) {{ }}\nanalog for D {{ i(p) +> H([v(p), v(p)]); }}");
    assert!(ModuleElaboration::run(&SizedModule::source(&input(2), ""), "Top").is_ok());
    let found = ModuleElaboration::refused(&SizedModule::source(&input(3), ""), "Top");
    assert!(found.iter().any(|(code, message)| code == "E0180" && message == "mismatched types in `H`: an array of 3 elements is expected, found one of 2"), "{found:?}");
}

/// The programs that hand an array to a module `C` whose param `t` has the length `n`.
struct GivenArray;

impl GivenArray {
    /// `C`, then `items`.
    fn source(items: &str) -> String {
        format!("module C(p: Electrical) {{ pub n: usize = 2; pub t: [f64; n]; }}\nanalog for C {{ i(p) +> t[0]; }}\n{items}")
    }

    /// Asserts that `items` elaborate when `length` stands for `accepted`, and are `E0180` of `module` and nothing else, with 3 elements wanted
    /// and 2 found, when it stands for `refused`.
    fn holds(items: &str, length: &str, (accepted, refused): (&str, &str), module: &str) {
        let accepted = GivenArray::source(&items.replace(length, accepted));
        assert!(ModuleElaboration::run(&accepted, "Top").is_ok(), "{accepted}: {:?}", ModuleElaboration::run(&accepted, "Top").err());
        let refused = GivenArray::source(&items.replace(length, refused));
        let found = ModuleElaboration::refused(&refused, "Top");
        let wanted = ("E0180".to_string(), format!("mismatched types in `{module}`: an array of 3 elements is expected, found one of 2"));
        assert!(!found.is_empty() && found.iter().all(|each| *each == wanted), "{refused}: {found:?}");
    }
}

#[test]
fn a_length_in_a_template_is_read_where_the_template_is_written() {
    // §8.4.1 with §8.1.2: `B` places the template `A` writes, and reads neither the `m` of `A` nor its value; the length is that of `A`,
    // in a param of module type, a default, and what a function gives
    for items in [
        "module B(p: Electrical) { cell: C; m: usize = 3; let x = cell(p); }\nmodule Top() { m: usize = LEN; signal a: Electrical; let b = B(a) { cell: C { n: 3, t: [1.0; m] } }; }",
        "module Top() { m: usize = LEN; cell: C = C { n: 3, t: [1.0; m] }; signal a: Electrical; let x = cell(a); }",
        "fn pick() -> C { C { n: 3, t: [1.0; LEN] } }\nmodule Top() { cell: C = pick(); signal a: Electrical; let x = cell(a); }",
    ] {
        GivenArray::holds(items, "LEN", ("3", "2"), "C");
    }
}

#[test]
fn a_length_read_through_an_instance_is_the_one_of_that_instance() {
    // §8.2.8 with §1.2.3: `c.t` is an array of the `n` of `c`, whatever the module that reads it, held by a `let`, handed to a
    // function, chosen beside the one of another instance, and read through the child of a child
    let placed = "module Top() { signal a: Electrical; let c = C(a) { n: LEN, t: [1.0; LEN] }; let d = C(a) { n: 3, t: [1.0; 3] }; }\n";
    for read in ["let x: [f64; 3] = c.t; i(a) +> x[0];", "i(a) +> first(c.t);", "let x = if v(a) > 0.0 { d.t } else { c.t }; i(a) +> x[0];"] {
        GivenArray::holds(&format!("fn first(x: [f64; 3]) -> f64 {{ x[0] }}\n{placed}analog for Top {{ {read} }}"), "LEN", ("3", "2"), "Top");
    }
    let nested = "module P(p: Electrical) { m: usize = 1; pub let c = C(p) { n: m + 1, t: [1.0; m + 1] }; }\nmodule Top() { signal a: Electrical; let q = P(a) { m: LEN }; }\nanalog for Top { let x: [f64; 3] = q.c.t; i(a) +> x[0]; }";
    GivenArray::holds(nested, "LEN", ("2", "1"), "Top");
}

#[test]
fn a_module_that_places_itself_keeps_its_params_apart_from_those_it_gives() {
    // §8.1.2: in the block of `M(p) { n: n - 1, t: .. }` the length wanted is the `n` given and every other length is the `n` of the
    // body that places; an arm a body does not elaborate compares nothing (the body where `n` is 1)
    let module = |given: &str| format!("fn head<const K: usize>(x: [f64; K]) -> [f64; 1] {{ [x[0]] }}\nmodule M(p: Electrical) {{ n: usize = 1; t: [f64; n]; if n > 1 {{ let c = M(p) {{ {given} }}; }} }}\nanalog for M {{ i(p) +> t[0]; }}\nmodule Top() {{ signal a: Electrical; let m = M(a) {{ n: 3, t: [1.0; 3] }}; }}");
    for accepted in ["n: n - 1, t: [1.0; n - 1]", "n: 1, t: head::<{ n }>([1.0; n])"] {
        let source = module(accepted);
        assert!(ModuleElaboration::run(&source, "Top").is_ok(), "{source}: {:?}", ModuleElaboration::run(&source, "Top").err());
    }
    // the first placement is of `n: 2`, whose param is given the three elements of the body it is placed in
    let found = ModuleElaboration::refused(&module("n: n - 1, t: [1.0; n]"), "Top");
    assert!(found.contains(&("E0180".to_string(), "mismatched types in `M`: an array of 2 elements is expected, found one of 3".to_string())), "{found:?}");
    let found = ModuleElaboration::refused(&module("n: 1, t: head::<{ n }>([1.0, 2.0])"), "Top");
    assert!(found.contains(&("E0180".to_string(), "mismatched types in `M`: an array of 3 elements is expected, found one of 2".to_string())), "{found:?}");
}

#[test]
fn a_const_argument_is_inferred_from_the_length_a_param_declares() {
    // §1.5 and P5.2 with §8.1.2: the expected type of `t` fixes the `N` of `make`, over the `n` this placement gives, written before or
    // after `t`, by default, or by a template; the `N` a call writes is compared with it
    let make = "fn make<const N: usize>() -> [f64; N] { [2.0; N] }\n";
    for items in [
        "module Top() { signal a: Electrical; let c = C(a) { n: 3, t: CALL }; }",
        "module Top() { signal a: Electrical; let c = C(a) { t: CALL, n: 3 }; }",
        "module Top() { m: usize = 2; signal a: Electrical; let c = C(a) { n: m + 1, t: CALL }; }",
        "module Top() { cell: C = C { n: 3, t: CALL }; signal a: Electrical; let x = cell(a); }",
        "module B(p: Electrical) { cell: C; let x = cell(p); }\nmodule Top() { signal a: Electrical; let b = B(a) { cell: C { n: 3, t: CALL } }; }",
        "module E(p: Electrical) { n: usize = 3; t: [f64; n]; }\nanalog for E { i(p) +> t[0]; }\nmodule Top() { signal a: Electrical; let e = E(a) { t: CALL }; }",
    ] {
        let module = if items.starts_with("module E") { "E" } else { "C" };
        GivenArray::holds(&format!("{make}{items}"), "CALL", ("make()", "make::<2>()"), module);
    }
    // the array the call gives has the three elements, in the instance
    let ir = ModuleElaboration::run(&GivenArray::source(&format!("{make}module Top() {{ signal a: Electrical; let c = C(a) {{ n: 3, t: make() }}; }}")), "Top").expect("three elements");
    let Some(piperine_ir::TypeConstant::Aggregate(held)) = ir.instance_at("Top.c").and_then(|child| child.param(1).copied()) else { panic!("`t` is an array") };
    assert_eq!(ir.aggregate(held).parts.len(), 3);
}

/// The generic items over an open type `T` the tests of its `impl`s place and call.
struct OpenImplementations;

impl OpenImplementations {
    /// A type with a layout written by hand over that of its argument, a derived one, and a trait the library does not know.
    const ITEMS: &str = "struct Hand<T> { v: T }\n\
        impl<T: Repr> Repr for Hand<T> { const WIDTH: u32 = T::WIDTH + 1; fn encode(self) -> [bool; T::WIDTH + 1] { [true; T::WIDTH + 1] } fn decode(levels: [bool; T::WIDTH + 1]) -> Option<Hand<T>> { None } }\n\
        #[derive(Repr, PartialEq)]\nstruct Derived<T> { a: T, b: u8 }\n\
        trait Counted { fn size(self) -> u32; }\nimpl Counted for bool { fn size(self) -> u32 { 1 } }\n\
        impl<T: Counted> Counted for Option<T> { fn size(self) -> u32 { match self { Some(x) => x.size() + 1, None => 1 } } }\n\
        impl<A: Counted, B: Counted> Counted for (A, B) { fn size(self) -> u32 { self.0.size() + self.1.size() } }\n\
        fn sized<T: Counted>(x: T) -> u32 { x.size() }\n\
        trait Wire: Repr { fn number(self) -> u8; }\nimpl Wire for u8 { fn number(self) -> u8 { self } }\n\
        trait Compared: PartialEq { fn number(self) -> u8; }\nimpl Compared for u8 { fn number(self) -> u8 { self } }\n";

    /// The codes elaborating the items, `more` and a `Top` that holds `params` gives.
    fn codes(more: &str, params: &str) -> Vec<String> {
        let source = format!("{}{more}\nmodule Top() {{ {params} }}\n", Self::ITEMS);
        let design = Design::builder().source("top.msl", &source).build();
        let mut codes: Vec<String> = design.diagnostics().iter().map(|found| found.diagnostic.code.to_string()).collect();
        if codes.is_empty() {
            codes.extend(Elaborator::new(&design).run("Top").err().into_iter().flatten().map(|found| found.diagnostic.code.to_string()));
        }
        codes
    }

    /// The values of the params of a `Top` that holds `params`, printed.
    fn values(more: &str, params: &str) -> Vec<String> {
        let source = format!("{}{more}\nmodule Top() {{ {params} }}\n", Self::ITEMS);
        let ir = ModuleElaboration::run(&source, "Top").unwrap_or_else(|found| panic!("{more}: {found:?}"));
        ir.instance_at("Top").expect("the top instance").params().iter().map(|value| value.to_string()).collect()
    }
}

#[test]
fn a_carrier_of_a_type_built_from_a_bounded_parameter_has_a_layout() {
    // §3.8.7 and §2 rules 1 to 3: the `Repr` of an option, a tuple, an array, a derive and a written `impl` follows from the bound of
    // `T`; the instance has the carrier with its start value and the width of the type at its argument
    for (held, start, width) in [("Option<T>", "None", "9"), ("(T, u8)", "(x, 7)", "16"), ("[T; 2]", "[x, x]", "16"), ("Hand<T>", "Hand { v: x }", "9"), ("Derived<T>", "Derived { a: x, b: 2 }", "16"), ("Option<(T, T)>", "None", "17")] {
        let source = format!("{}module Hold<T: Repr>(in p: Bit<bool>) {{ x: T; signal y: Bit<{held}> = {start}; }}\nmodule Top() {{ signal b: Bit<bool> = false; let h = Hold::<u8>(b) {{ x: 3 }}; }}\n", OpenImplementations::ITEMS);
        let ir = ModuleElaboration::run(&source, "Top").unwrap_or_else(|found| panic!("{held}: {found:?}"));
        assert!(ir.check().is_empty(), "{held}: {:?}", ir.check());
        let hold = ir.bodies().find(|body| body.name().starts_with("Hold::<")).expect("the instance");
        let carrier = hold.carriers().iter().find(|carrier| carrier.name == "y").expect("the carrier `y`");
        if start == "None" {
            let Some(piperine_ir::TypeConstant::Aggregate(none)) = carrier.initial_value else { panic!("{held}: `y` starts at `None`, found {:?}", carrier.initial_value) };
            assert_eq!((ir.aggregate(none).variant, ir.aggregate(none).parts.len()), (Some(0), 0), "{held}");
        }
        let more = format!("fn width_of<T: Repr>(x: T) -> u32 {{ x.encode().len() as u32 }}\nfn levels<T: Repr>(x: T) -> u32 {{ let y: {held} = {start}; width_of(y) }}");
        assert_eq!(OpenImplementations::values(&more, "w: u32 = levels(3u8);"), [width], "{held}");
    }
}

#[test]
fn a_carrier_of_a_width_a_const_parameter_gives_has_a_layout() {
    // §2 rule 1: `UInt<N>` has a `Repr` for every `N`, and so has the derived `Logic<N>`
    for held in ["Logic<N>", "UInt<N>"] {
        let source = format!("module Hold<const N: usize>(in x: Bit<{held}>) {{ signal y: Bit<{held}>; y = x; }}\nmodule Top(in b: Bit<{}>) {{ let h = Hold::<3>(b); }}\n", held.replace('N', "3"));
        let ir = ModuleElaboration::run(&source, "Top").unwrap_or_else(|found| panic!("{held}: {found:?}"));
        assert!(ir.check().is_empty(), "{held}: {:?}", ir.check());
        assert!(ir.bodies().any(|body| body.name() == "Hold::<3>"), "{held}");
    }
}

#[test]
fn the_levels_of_a_type_built_from_a_parameter_are_read_in_each_instance() {
    // §2: `x.encode()` of an `Option<T>` has `1 + T::WIDTH` levels, level 0 the tag and the rest false for `None`
    let more = "fn width<T: Repr>(x: T) -> u32 { Option::<T>::WIDTH }\n\
                fn length<T: Repr>(x: Option<T>) -> usize { let levels = x.encode(); levels.len() }\n\
                fn raised<T: Repr>(x: Option<T>) -> usize { let levels = x.encode(); levels.iter().filter(|level: bool| level).count() }\n\
                fn tag<T: Repr>(x: Option<T>) -> bool { x.encode()[0] }\n\
                fn pair<T: Repr>(x: T) -> usize { let levels = (x, true).encode(); levels.len() }\n\
                fn logic<const N: usize>(x: Logic<N>) -> usize { let levels = x.encode(); levels.len() }";
    let params = "a: u32 = width(3u8); b: u32 = width(true); c: usize = length(Some(3u8)); d: usize = length(Some(true)); \
                  e: usize = raised(Some(3u8)); f: usize = raised::<u8>(None); g: bool = tag(Some(0u8)); h: bool = tag::<u8>(None); i: usize = logic(Logic::<3>::default()); j: usize = pair(3u8);";
    assert_eq!(OpenImplementations::values(more, params), ["9", "2", "9", "2", "3", "0", "true", "false", "6", "9"]);
}

#[test]
fn a_type_built_from_an_unbounded_parameter_has_no_layout() {
    // §3.8.9: inside the item, a type parameter offers what its bounds offer, whatever the instance gives it
    for held in ["T", "Option<T>", "(T, u8)", "[T; 2]", "Hand<T>", "Derived<T>"] {
        let source = format!("{}module Hold<T>(in p: Bit<bool>) {{ x: T; signal y: Bit<{held}>; }}\nmodule Top() {{ signal b: Bit<bool> = false; let h = Hold::<u8>(b) {{ x: 3 }}; }}\n", OpenImplementations::ITEMS);
        let found = ModuleElaboration::refused(&source, "Top");
        assert!(found.iter().any(|(code, message)| code == "E0112" && message.contains("Repr")), "{held}: {found:?}");
    }
}

#[test]
fn an_implementation_gives_its_trait_only_where_its_own_bounds_hold() {
    // §3.8.7, for a trait the library does not know: `Option<T>` and `(A, B)` have it from the bounds of their parts
    let bounded = "fn one<T: Counted>(x: T) -> u32 { sized(Some(x)) }\nfn two<T: Counted>(x: T) -> u32 { sized((x, Some((x, x)))) }";
    assert_eq!(OpenImplementations::values(bounded, "a: u32 = one(true); b: u32 = two(true); c: u32 = sized(Some(Some(true)));"), ["2", "4", "3"]);
    for (more, params) in [
        ("fn one<T>(x: T) -> u32 { sized(Some(x)) }", "a: u32 = one(true);"),
        ("fn two<T: Counted, U>(x: T, y: U) -> u32 { sized((x, y)) }", "a: u32 = two(true, true);"),
        ("", "a: u32 = sized(Some(1u8));"),
        ("", "a: u32 = sized(Some((true, 1.5)));"),
        ("fn need<T: Default>(x: T) -> bool { true }\nimpl<T: Default> Default for Hand<T> { fn default() -> Self { Hand { v: T::default() } } }\nstruct Plain { a: bool }", "a: bool = need(Hand { v: Plain { a: true } });"),
    ] {
        assert_eq!(OpenImplementations::codes(more, params), ["E0187"], "{more} {params}");
    }
}

#[test]
fn a_bound_gives_the_library_traits_its_trait_requires() {
    // §3.7.3: `T: Wire` with `trait Wire: Repr` has a `Repr`, and `T: Compared` with `trait Compared: PartialEq` an `==`
    let more = "fn width<T: Repr>(x: T) -> u32 { T::WIDTH }\nfn through<T: Wire>(x: T) -> u32 { width(x) + T::WIDTH + width(Some(x)) }\n\
                fn same<T: PartialEq>(x: T, y: T) -> bool { x == y }\nfn compared<T: Compared>(x: T, y: T) -> bool { same(x, y) && x == y }";
    assert_eq!(OpenImplementations::values(more, "a: u32 = through(3u8); b: bool = compared(3u8, 3); c: bool = compared(3u8, 4);"), ["25", "true", "false"]);
}
