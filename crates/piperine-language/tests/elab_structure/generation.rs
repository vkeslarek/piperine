//! Scope: generation in a module body elaborated (part III §8.2.7, §8.2.23, §8.2.24): a `for` over
//! module items unrolls into one element of an array per iteration (placements named `name[k]`, nodes an array of nodes,
//! carriers an array carrier, definitions one drive each, hoisted placements one frame each, a `let` read outside an array), an
//! `if` keeps the arm its condition selects, an empty range makes an empty array, and a reference into an arm that was not
//! elaborated or past a generated array is `E0342`. Each test states the rule it proves.


use piperine_ir::Ir;
use piperine_language::elaboration::Elaborator;
use piperine_language::pom::DesignDiagnostic;
use piperine_language_fixtures::elaboration::SourceElaboration;

/// Sources elaborated with generation in a body.
struct GenerationSources;

impl GenerationSources {
    /// The natures and the parts every source places.
    const HEAD: &'static str = "nature E; impl Potential<Voltage> for E { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; } impl Flow<Current> for E { const UNITS: str = \"A\"; const ABSTOL: f64 = 1p; }\nmodule Resistor(p: E, n: E) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n";

    /// `src` after the parts, elaborated from `Top`.
    fn run(src: &str) -> Result<Ir, Vec<DesignDiagnostic>> {
        let design = SourceElaboration::design(&format!("{}{src}", Self::HEAD));
        assert!(design.diagnostics().is_empty(), "the source must be clean: {:?}", SourceElaboration::codes(design.diagnostics()));
        Elaborator::new(&design).run("Top")
    }

    /// The IR of `src`, which elaborates and checks.
    fn ir(src: &str) -> Ir {
        let ir = Self::run(src).unwrap_or_else(|found| panic!("elaboration refused: {:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()));
        assert!(ir.check().is_empty(), "{:?}", ir.check());
        ir
    }

    /// The codes and messages of the elaboration of `src`, which fails.
    fn refused(src: &str) -> Vec<(String, String)> {
        Self::run(src).err().expect("the elaboration must be refused").iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect()
    }

    /// The names of the children of the body `Top`.
    fn children(ir: &Ir) -> Vec<String> {
        let body = ir.bodies().find(|b| b.name() == "Top" || b.name().starts_with("Top~")).expect("a body Top");
        body.children().iter().map(|c| c.name.clone()).collect()
    }

    /// The names of the nodes of the body `Top`, and its arrays of nodes as `(name, count)`.
    fn nodes(ir: &Ir) -> (Vec<String>, Vec<(String, u32)>) {
        let body = ir.bodies().find(|b| b.name() == "Top" || b.name().starts_with("Top~")).expect("a body Top");
        (body.nodes().iter().map(|n| n.name.clone()).collect(), body.node_arrays().iter().map(|a| (a.name.clone(), a.count)).collect())
    }
}

#[test]
fn generation_for_makes_arrays_and_if_keeps_the_taken_arm() {
    // §8.2.23: one element per iteration, indexed from 0, a nested `for` nesting the array
    let src = "module Top() {\n  signal a: E;\n  for k in 0..3 { let rk = Resistor(a, gnd) { r: 1k }; }\n  for i in 0..2 { for j in 0..2 { let cell = Resistor(a, gnd) { r: 2k }; } }\n}\n";
    let ir = GenerationSources::ir(src);
    assert_eq!(GenerationSources::children(&ir), ["rk[0]", "rk[1]", "rk[2]", "cell[0][0]", "cell[0][1]", "cell[1][0]", "cell[1][1]"]);
    // the loop variable is a constant of each iteration: a param block over it, and an index of an array of nodes
    let chain = "module Top() {\n  signal a: E;\n  signal tap: [E; 4];\n  for k in 0..3 { let rk = Resistor(tap[k], tap[k + 1]) { r: 1k * ((k + 1) as f64) }; }\n}\n";
    let ir = GenerationSources::ir(chain);
    assert_eq!(GenerationSources::children(&ir), ["rk[0]", "rk[1]", "rk[2]"]);
    let body = ir.bodies().find(|b| b.name() == "Top" || b.name().starts_with("Top~")).unwrap();
    let firsts: Vec<_> = body.children().iter().map(|c| c.nodes.clone()).collect();
    assert_eq!(firsts[0][1], firsts[1][0], "tap[1] joins section 0 and section 1");
    assert_ne!(firsts[0][0], firsts[2][1]);
    // a node declared in the loop is an array of nodes, and the name inside is the iteration's element
    let nodes = "module Top() {\n  signal a: E;\n  for k in 0..3 { signal mid: E; let r1 = Resistor(a, mid) { r: 1k }; let r2 = Resistor(mid, gnd) { r: 1k }; }\n}\n";
    let ir = GenerationSources::ir(nodes);
    let (names, arrays) = GenerationSources::nodes(&ir);
    assert!(["mid[0]", "mid[1]", "mid[2]"].iter().all(|name| names.iter().any(|n| n == name)), "{names:?}");
    assert_eq!(arrays, [("mid".to_string(), 3)]);
    // an `if` over a param elaborates its taken arm only
    let arms = "module Top() {\n  mode: usize = 2;\n  signal a: E;\n  if mode > 1 { let big = Resistor(a, gnd) { r: 1k }; } else { let small = Resistor(a, gnd) { r: 1k }; }\n}\n";
    assert_eq!(GenerationSources::children(&GenerationSources::ir(arms)), ["big"]);
    // the param a range reads is structural: the body is one variant per value
    let counted = "module Top() {\n  count: usize = 2;\n  signal a: E;\n  for k in 0..count { let rk = Resistor(a, gnd) { r: 1k }; }\n}\n";
    assert_eq!(GenerationSources::children(&GenerationSources::ir(counted)), ["rk[0]", "rk[1]"]);
}

#[test]
fn an_untaken_arm_or_an_index_outside_is_e0342() {
    // §8.2.24: a reference to an item of an arm that was not elaborated
    let arm = "module Top() {\n  mode: usize = 0;\n  signal a: E;\n  if mode > 1 { signal extra: E; }\n  let r = Resistor(a, extra) { r: 1k };\n}\n";
    let found = GenerationSources::refused(arm);
    assert!(found.iter().any(|(code, message)| code == "E0342" && message.contains("extra")), "{found:?}");
    // §8.2.23: an index outside a generated array
    let outside = "module Top() {\n  signal a: E;\n  for k in 0..3 { signal mid: E; let r1 = Resistor(a, mid) { r: 1k }; }\n  let r = Resistor(a, mid[3]) { r: 1k };\n}\n";
    let found = GenerationSources::refused(outside);
    assert!(found.iter().any(|(code, message)| code == "E0342" && message.contains("mid")), "{found:?}");
    let inside = "module Top() {\n  signal a: E;\n  for k in 0..3 { signal mid: E; let r1 = Resistor(a, mid) { r: 1k }; }\n  let r = Resistor(a, mid[2]) { r: 1k };\n}\n";
    assert!(GenerationSources::run(inside).is_ok(), "the last element exists");
}

#[test]
fn an_empty_generation_range_makes_an_empty_array() {
    // §8.2.23: a range of no iteration is an array of no element
    let src = "module Top() {\n  count: usize = 0;\n  signal a: E;\n  for k in 0..count { signal mid: E; let rk = Resistor(a, mid) { r: 1k }; }\n  let r = Resistor(a, gnd) { r: 1k };\n}\n";
    let ir = GenerationSources::ir(src);
    assert_eq!(GenerationSources::children(&ir), ["r"]);
    assert!(GenerationSources::nodes(&ir).1.is_empty(), "no node array");
}

#[test]
fn a_recursion_by_generation_unrolls() {
    // §8.2.7: a module that places itself under an `if` whose condition ends the recursion unrolls into nested instances;
    // the generic form counts down its const generic, the plain form a param it hands to the next level
    let generic = "module Chain<const N: usize>(a: E, b: E) where N >= 1 {\n  if N == 1 { let last = Resistor(a, b) { r: 1k }; } else {\n    signal mid: E;\n    let head = Resistor(a, mid) { r: 1k };\n    let rest = Chain::<{ N - 1 }>(mid, b);\n  }\n}\nmodule Top() { signal a: E; signal b: E; let c = Chain::<3>(a, b); }\n";
    let ir = GenerationSources::ir(generic);
    let names: Vec<String> = ir.bodies().map(|b| b.name().to_string()).collect();
    assert!(names.iter().any(|n| n.starts_with("Chain::<3>")) && names.iter().any(|n| n.starts_with("Chain::<2>")) && names.iter().any(|n| n.starts_with("Chain::<1>")), "{names:?}");
    let plain = "module Down(a: E, b: E) {\n  depth: usize = 2;\n  if depth == 0 { let last = Resistor(a, b) { r: 1k }; } else {\n    signal mid: E;\n    let head = Resistor(a, mid) { r: 1k };\n    let rest = Down(mid, b) { depth: depth - 1 };\n  }\n}\nmodule Top() { signal a: E; signal b: E; let c = Down(a, b); }\n";
    let ir = GenerationSources::ir(plain);
    assert!(ir.bodies().filter(|b| b.name().starts_with("Down")).count() >= 3, "one body for each depth");
}

#[test]
fn a_generation_recursion_that_does_not_end_is_e0341() {
    // §8.2.7: a recursion that does not end is an error naming the module, at the depth bound
    let generic = "module Forever<const N: usize>(a: E) {\n  if N > 0 { let next = Forever::<{ N + 1 }>(a); }\n}\nmodule Top() { signal a: E; let c = Forever::<1>(a); }\n";
    let found = GenerationSources::refused(generic);
    assert!(found.iter().any(|(code, message)| code == "E0341" && message.contains("Forever")), "{found:?}");
    let plain = "module Loop(a: E) {\n  depth: usize = 1;\n  if depth > 0 { let again = Loop(a) { depth: depth + 1 }; }\n}\nmodule Top() { signal a: E; let c = Loop(a); }\n";
    let found = GenerationSources::refused(plain);
    assert!(found.iter().any(|(code, message)| code == "E0341" && message.contains("Loop")), "{found:?}");
}

/// Sources whose `digital` blocks hold generation.
struct AdmittedDigital;

impl AdmittedDigital {
    /// The IR of `src` after the natures, which elaborates and checks.
    fn ir(src: &str) -> Ir {
        let design = SourceElaboration::design(&format!("{}{src}", GenerationSources::HEAD));
        assert!(design.diagnostics().is_empty(), "the source must be clean: {:?}", SourceElaboration::codes(design.diagnostics()));
        let ir = Elaborator::new(&design).run("Top").unwrap_or_else(|found| panic!("elaboration refused: {:?}", found.iter().map(|d| (&d.diagnostic.code, &d.diagnostic.message)).collect::<Vec<_>>()));
        assert!(ir.check().is_empty(), "{:?}", ir.check());
        ir
    }

    /// The reactions of the body `Top`, as the text of the structural print lists them.
    fn reactions(ir: &Ir) -> usize {
        ir.bodies().find(|b| b.name() == "Top" || b.name().starts_with("Top~")).expect("a body Top").reactions().len()
    }
}

#[test]
fn generated_reactions_are_one_per_iteration_in_source_order() {
    // GN-19 AC 1, AC 2 (§12.1.2): a `for` around reactions makes one reaction per iteration, its event over the iteration's
    // element; the reactions of one iteration keep their source order and the iterations follow one another, all inside the
    // place the `for` has among the block's reactions
    let src = "module Top() {\n  signal lines: [Bit; 3] = [false; 3];\n  signal hits: [Bit<u8>; 3] = [0; 3];\n  signal first: Bit<u8> = 0;\n  signal last: Bit<u8> = 0;\n}\ndigital for Top {\n  on lines[0].fall() { first <- 1; }\n  for k in 0..3 {\n    on lines[k].rise() { hits[k] <- (k as u8) + 1; }\n    on lines[k].fall() { hits[k] <- 0; }\n  }\n  on lines[2].fall() { last <- 1; }\n}\n";
    let ir = AdmittedDigital::ir(src);
    assert_eq!(AdmittedDigital::reactions(&ir), 1 + 3 * 2 + 1, "the written reactions and two for each iteration");
    // the order of the sites: the first reaction is the `first` commit, the last is the `last` commit, the six between are the loop's
    let body = ir.bodies().find(|b| b.name() == "Top").unwrap();
    let events: Vec<_> = body.reactions().iter().map(|r| format!("{:?}", r.on)).collect();
    assert_eq!(events.len(), 8);
    assert_eq!(events[1..7].iter().collect::<std::collections::BTreeSet<_>>().len(), 6, "six distinct events, one reaction for each iteration and edge: {events:?}");
    // an `if` in the block selects its arm by a param
    let arms = "module Top() {\n  signal lines: [Bit; 2] = [false; 2];\n  fast: bool = true;\n  signal a: Bit<u8> = 0;\n}\ndigital for Top {\n  if fast { on lines[0].rise() { a <- 1; } } else { on lines[1].rise() { a <- 2; } }\n}\n";
    assert_eq!(AdmittedDigital::reactions(&AdmittedDigital::ir(arms)), 1);
}

/// The body `Top` of an elaborated design.
struct TopBody;

impl TopBody {
    /// The body `Top` of `ir`.
    fn of(ir: &Ir) -> piperine_ir::Body<'_> {
        ir.bodies().find(|b| b.name() == "Top" || b.name().starts_with("Top~")).expect("a body Top")
    }

    /// The carrier `name` of the body `Top`.
    fn carrier<'a>(ir: &'a Ir, name: &str) -> &'a piperine_ir::Carrier {
        Self::of(ir).carriers().iter().find(|c| c.name == name).unwrap_or_else(|| panic!("a carrier `{name}`"))
    }

    /// The elements of the carrier `name` the definitions of `Top` drive, in the order of the drives.
    fn defined_elements(ir: &Ir, name: &str) -> Vec<Option<u64>> {
        let body = Self::of(ir);
        let index = body.carriers().iter().position(|c| c.name == name).unwrap_or_else(|| panic!("a carrier `{name}`")) as u32;
        body.drives().iter().filter(|d| d.carrier == index).map(|d| d.element).collect()
    }
}

#[test]
fn a_carrier_declared_in_a_generation_for_is_an_array_of_one_element_per_iteration() {
    // §8.2.23: `signal s` in `for k in 0..3` is the array `s` of 3 carriers; each starts at its own iteration's initial value,
    // and the name inside the loop is the iteration's element (the definition of `s` there drives element `k`)
    let src = "module Top(in clk: Bit) {\n  for k in 0..3 { signal s: Bit<u8> = (k as u8) + 1; }\n  signal z: Bit<u8>;\n  z = s[0] + s[2];\n}\n";
    let ir = GenerationSources::ir(src);
    let carrier = TopBody::carrier(&ir, "s");
    assert_eq!(carrier.count, Some(3), "one carrier per iteration");
    let Some(piperine_ir::TypeConstant::Aggregate(init)) = carrier.initial_value else { panic!("an array initial value: {:?}", carrier.initial_value) };
    let parts: Vec<String> = ir.aggregate(init).parts.iter().map(|p| format!("{p:?}")).collect();
    assert_eq!(parts, ["Integer(1)", "Integer(2)", "Integer(3)"], "element k starts at k + 1");
    let defined = "module Top(in clk: Bit) {\n  for i in 0..2 { for j in 0..2 { signal s: Bit; s = clk; } }\n}\n";
    let ir = GenerationSources::ir(defined);
    assert_eq!(TopBody::carrier(&ir, "s").count, Some(4), "nested loops nest the array: 2 x 2 elements");
    assert_eq!(TopBody::defined_elements(&ir, "s"), [Some(0), Some(1), Some(2), Some(3)], "each iteration defines its own element, row-major");
}

#[test]
fn a_generic_argument_over_the_index_of_a_generation_is_its_value_in_each_iteration() {
    // §3.9.2, §8.1.2: `M::<{ k }>` places the instance of the iteration's `k`, an ordinary placement and one with a result
    let module = "module M<const N: usize>(in x: [Bit; N], out q: Bit<usize>) { q = N; }\n";
    let ir = GenerationSources::ir(&format!("{module}module Top(in a: [Bit; 1], in b: [Bit; 2]) {{ signal y: [Bit<usize>; 3]; for k in 1..3 {{ if k == 1 {{ let m = M::<{{ k }}>(a, y[k]); }} else {{ let n = M::<{{ k }}>(b, y[k]); }} }} y[0] = 0; }}\n"));
    let text = ir.to_string();
    assert!(text.contains("M::<1>") && text.contains("M::<2>"), "one body for each argument: {text}");
    let result = "module R<const N: usize>(x: usize) -> usize { x * N }\nmodule Top(in c: Bit<usize>) { signal y: [Bit<usize>; 3]; for k in 0..3 { y[k] = R::<{ k + 1 }>(c); } }\n";
    let ir = GenerationSources::ir(result);
    assert_eq!(TopBody::defined_elements(&ir, "y"), [Some(0), Some(1), Some(2)]);
    let other = format!("{module}module Top(in b: [Bit; 2]) {{ signal y: [Bit<usize>; 3]; for k in 0..3 {{ let m = M::<{{ k }}>(b, y[k]); }} }}\n");
    let refused = GenerationSources::run(&other).expect_err("a port of 0, then of 1, given 2 elements");
    assert!(SourceElaboration::codes(&refused).iter().all(|code| code == "E0313"), "{:?}", SourceElaboration::codes(&refused));
}

#[test]
fn a_definition_in_generation_is_one_drive_per_iteration_its_arm_takes() {
    // §8.2.23, §8.2.24: `y[k] = ..` in `for k in 0..3` drives elements 0, 1 and 2; an `if` inside the loop gives each
    // iteration the arm its condition takes, and an `if` outside a loop elaborates the taken arm's definition only
    let ir = GenerationSources::ir("module Top(in clk: Bit) { signal y: [Bit; 3]; for k in 0..3 { y[k] = clk; } }\n");
    assert_eq!(TopBody::defined_elements(&ir, "y"), [Some(0), Some(1), Some(2)]);
    let arms = "module Top(in clk: Bit) { signal y: [Bit; 2]; for k in 0..2 { if k == 0 { y[k] = clk; } else { y[k] = !clk; } } }\n";
    assert_eq!(TopBody::defined_elements(&GenerationSources::ir(arms), "y"), [Some(0), Some(1)]);
    let chosen = "module Top(in clk: Bit) { mode: usize = 2; signal y: Bit; if mode > 1 { y = clk; } else { y = !clk; } }\n";
    assert_eq!(TopBody::defined_elements(&GenerationSources::ir(chosen), "y"), [None], "one definition of the whole carrier");
    // a definition inside the loop of a carrier declared there, and one by index outside it
    let carriers = "module Top(in clk: Bit) { for k in 0..2 { signal s: Bit; s = !clk; } signal z: Bit; z = s[0] & s[1]; }\n";
    assert_eq!(TopBody::defined_elements(&GenerationSources::ir(carriers), "s"), [Some(0), Some(1)]);
}

#[test]
fn a_hoisted_placement_in_generation_is_one_frame_per_iteration_and_its_let_an_array() {
    // §8.2.23: `let y = idt(1.0)` in `for k in 0..2` hoists `y[0]` and `y[1]`, each with its own state node; outside the loop
    // `y[1]` reads the second
    let src = "module Top(a: E, b: E) { for k in 0..2 { let y = idt(1.0); } }\nanalog for Top { i(a, b) +> y[0] + y[1]; }\n";
    let ir = GenerationSources::ir(src);
    let hoisted: Vec<String> = TopBody::of(&ir).hoisted().iter().map(|h| h.name.clone()).collect();
    assert_eq!(hoisted, ["y[0]", "y[1]"]);
    let (names, _) = GenerationSources::nodes(&ir);
    assert!(names.iter().any(|n| n == "y[0].y") && names.iter().any(|n| n == "y[1].y"), "{names:?}");
    // a module with a value input hoisted in a loop reads the iteration's element of a carrier declared there
    let digital = "module Not(x: bool) -> bool { !x }\nmodule Top(in clk: Bit) { for k in 0..2 { signal s: Bit; s = clk; signal t: Bit; t = Not(s); } }\n";
    let ir = GenerationSources::ir(digital);
    assert_eq!(TopBody::defined_elements(&ir, "t"), [Some(0), Some(1)]);
}

#[test]
fn a_let_in_generation_read_outside_its_loops_is_the_array_of_its_values() {
    // §8.2.23: `c` of `for i in 0..2 { for j in 0..3 { let c = .. } }` is a 2 x 3 array outside the loops: `c[1][2]` is the
    // value of iteration (1, 2), `1 * 3 + 2 + 1 = 6`, folded into a param
    let src = "module Top(a: E) { for i in 0..2 { for j in 0..3 { let c = ((i * 3 + j) as f64) + 1.0; } } let r = Resistor(a, gnd) { r: c[1][2] * 1k }; }\n";
    let ir = GenerationSources::ir(src);
    let child = &TopBody::of(&ir).children()[0];
    assert_eq!(child.name, "r");
    let resistor = ir.instance_at("Top.r").expect("the resistor");
    assert_eq!(resistor.params().first().map(|p| p.to_string().parse::<f64>().ok()), Some(Some(6e3)));
    // §8.2.24: a `let` of an arm that was not elaborated, read, is E0342 naming it
    let untaken = "module Top(a: E) { mode: usize = 0; if mode > 0 { let c = 2.0; } let r = Resistor(a, gnd) { r: c * 1k }; }\n";
    let found = GenerationSources::refused(untaken);
    assert!(found.iter().any(|(code, message)| code == "E0342" && message.contains("`c`")), "{found:?}");
}

impl TopBody {
    /// The lengths and the held places of the array `name`; `None` when its element `k` is `name[k]`.
    fn element_names(ir: &Ir, name: &str) -> Option<(Vec<u64>, Option<Vec<u64>>)> {
        Self::of(ir).element_names(name).map(|names| (names.lengths.clone(), names.held.clone()))
    }

    /// The elements of the initial value of the array `name`, in the order they are stored.
    fn initial_elements(ir: &Ir, name: &str) -> Vec<String> {
        let carrier = Self::carrier(ir, name);
        let Some(piperine_ir::TypeConstant::Aggregate(initial)) = carrier.initial_value else { panic!("an array initial value: {:?}", carrier.initial_value) };
        ir.aggregate(initial).parts.iter().map(|part| format!("{part:?}")).collect()
    }
}

#[test]
fn an_item_only_some_iterations_elaborate_is_refused_by_name() {
    // re-pinned by GEN-01 (§8.2.7), its name kept for the proofs that cite it: `s` of `if k == 0` in `for k in 0..2` was refused `P0001`; it is an array of 2 places that
    // holds the element 0 alone
    let gaps = "module Top(in clk: Bit) { for k in 0..2 { if k == 0 { signal s: Bit = false; } } }\n";
    let ir = GenerationSources::ir(gaps);
    assert_eq!(TopBody::carrier(&ir, "s").count, Some(1), "one element is stored");
    assert_eq!(TopBody::element_names(&ir, "s"), Some((vec![2], Some(vec![0]))));
}

#[test]
fn gen01_ac1_item_declared_under_generation_declare_array_keyed() {
    // GEN-01 AC 1 (§8.2.7): `for k in 0..3 { pub signal q: .. }` declares `q[0..3]`, one element per iteration; an array with no
    // gap needs no record of its names, and `q[1]` is its element 1
    let src = "module Top(in clk: Bit) {\n  for k in 0..3 { pub signal q: Bit<u8> = (k as u8) + 5; }\n  signal z: Bit<u8>;\n  z = q[1];\n}\n";
    let ir = GenerationSources::ir(src);
    assert_eq!(TopBody::carrier(&ir, "q").count, Some(3));
    assert_eq!(TopBody::initial_elements(&ir, "q"), ["Integer(5)", "Integer(6)", "Integer(7)"]);
    assert_eq!(TopBody::element_names(&ir, "q"), None, "element k is `q[k]`");
    // nested loops nest the array: its record names `g[i][j]`, every place held
    let nested = "module Top(in clk: Bit) { for i in 0..2 { for j in 0..3 { signal g: Bit = false; } } }\n";
    assert_eq!(TopBody::element_names(&GenerationSources::ir(nested), "g"), Some((vec![2, 3], None)));
    // a parent reaches the element, by an index known at elaboration or computed by the run, and one element of a generated `let`
    let made = "module Made() { for k in 0..3 { pub signal q: Bit<u8> = (k as u8) + 5; pub let c = (k as f64) + 1.0; } }\n";
    let read = format!("{made}module Top(in at: Bit<u8>) {{ let m = Made(); signal y: Bit<u8>; signal z: Bit<u8>; y = m.q[1]; z = m.q[at as usize]; signal w: Bit<f64>; w = m.c[1]; }}\n");
    let ir = GenerationSources::ir(&read);
    assert_eq!(ir.check(), vec![], "{ir}");
    let reached = TopBody::carrier(&ir, "m.q");
    assert_eq!((reached.count, &reached.role), (Some(3), &piperine_ir::CarrierRole::Reached));
    assert!(ir.to_string().contains("drive w = ((1i32 as f64) + 1.0)"), "c[1] = 1 + 1: {ir}");
}

#[test]
fn gen01_ac2_inner_elaborates_item_some_iterations_only_array() {
    // GEN-01 AC 2 (§8.2.7): the array holds an element for the iterations that elaborate it alone, each under its iteration
    let src = "module Top(in clk: Bit) {\n  for k in 0..4 { if k % 2 == 0 { signal q: Bit<u8> = k as u8; } }\n  signal z: Bit<u8>;\n  z = q[0] + q[2];\n}\n";
    let ir = GenerationSources::ir(src);
    assert_eq!(TopBody::carrier(&ir, "q").count, Some(2), "iterations 0 and 2");
    assert_eq!(TopBody::initial_elements(&ir, "q"), ["Integer(0)", "Integer(2)"]);
    assert_eq!(TopBody::element_names(&ir, "q"), Some((vec![4], Some(vec![0, 2]))));
    // nodes and children: the iteration's index, never the place it is stored at
    let nodes = "module Top(a: E) { for k in 0..3 { if k != 1 { signal mid: E; let r = Resistor(a, mid) { r: 1k }; } } let last = Resistor(mid[2], gnd) { r: 1k }; }\n";
    let ir = GenerationSources::ir(nodes);
    let (names, arrays) = GenerationSources::nodes(&ir);
    assert_eq!(names.iter().filter(|name| name.starts_with("mid")).collect::<Vec<_>>(), ["mid[0]", "mid[2]"]);
    assert_eq!(arrays, [("mid".to_string(), 2)]);
    assert_eq!(GenerationSources::children(&ir), ["r[0]", "r[2]", "last"]);
    let children = TopBody::of(&ir).children();
    assert_eq!(children[2].nodes[0], children[1].nodes[1], "`mid[2]` is the node iteration 2 hands `r`");
    // a definition in an arm drives the elements of its iterations, by where they are stored
    let driven = "module Top(in clk: Bit) { for k in 0..3 { if k > 0 { signal s: Bit; s = clk; } } }\n";
    assert_eq!(TopBody::defined_elements(&GenerationSources::ir(driven), "s"), [Some(0), Some(1)]);
    // a range that reads an outer variable: rows of 0, 1 and 2 elements in an array as wide as the longest, 3 x 2
    let ragged = "module Top(in clk: Bit) { for i in 0..3 { for j in 0..i { signal t: Bit<u8> = (i * 3 + j) as u8; } } }\n";
    let ir = GenerationSources::ir(ragged);
    assert_eq!(TopBody::element_names(&ir, "t"), Some((vec![3, 2], Some(vec![2, 4, 5]))), "t[1][0], t[2][0] and t[2][1]");
    assert_eq!(TopBody::initial_elements(&ir, "t"), ["Integer(3)", "Integer(6)", "Integer(7)"]);
}

#[test]
fn gen01_ac3_element_was_not_elaborated_index_out_range() {
    // GEN-01 AC 3 (§8.2.7): an index known at elaboration that names a gap, or lies outside the array, is E0342 (an index of the
    // run ends the run with E0105: `piperine-api`, `host/carrier_arrays.rs`)
    let item = |index: &str| format!("module Top(in clk: Bit) {{\n  for k in 0..3 {{ if k != 1 {{ signal q: Bit = false; }} }}\n  signal z: Bit;\n  z = q[{index}];\n}}\n");
    let gap = GenerationSources::refused(&item("1"));
    assert!(gap.iter().any(|(code, message)| code == "E0342" && message.contains("the generated array `q` has no element `q[1]`")), "{gap:?}");
    let past = GenerationSources::refused(&item("3"));
    assert!(past.iter().any(|(code, message)| code == "E0342" && message.contains("the element 3 of the generated array `q` does not exist: it has 3")), "{past:?}");
    let node = "module Top(a: E) { for k in 0..3 { if k != 1 { signal mid: E; let r = Resistor(a, mid) { r: 1k }; } } let last = Resistor(mid[1], gnd) { r: 1k }; }\n";
    let found = GenerationSources::refused(node);
    assert!(found.iter().any(|(code, message)| code == "E0342" && message.contains("`mid[1]`")), "{found:?}");
    let binding = |index: &str| format!("module Top(a: E) {{ for k in 0..3 {{ if k != 1 {{ let c = (k as f64) + 1.0; }} }} let r = Resistor(a, gnd) {{ r: c[{index}] }}; }}\n");
    let found = GenerationSources::refused(&binding("1"));
    assert!(found.iter().any(|(code, message)| code == "E0342" && message.contains("`c[1]`")), "{found:?}");
    let ir = GenerationSources::ir(&binding("2"));
    let resistor = ir.instance_at("Top.r").expect("the resistor");
    assert_eq!(resistor.params().first().map(|p| p.to_string().parse::<f64>().ok()), Some(Some(3.0)));
    // an index of the run reads the map of the places: the IR holds the fault of a place with no element, and none with no gap
    let run = |arm: &str| GenerationSources::ir(&format!("module Top(in at: Bit<u8>) {{\n  for k in 0..3 {{ if {arm} {{ signal q: Bit = false; }} }}\n  signal z: Bit;\n  z = q[at];\n}}\n")).to_string();
    assert!(run("k != 1").contains("has no element at that index"));
    assert!(!run("k != 7").contains("has no element at that index"), "an array with no gap has no table");
}

#[test]
fn a_let_under_an_inner_for_of_no_iteration_is_an_array_of_empty_arrays() {
    // §8.2.23: the outer `for` makes two elements whatever the inner one runs, so `c` is `[[f64; 0]; 2]` with two parts
    let src = "fn rows<const N: usize, const M: usize>(of: [[f64; M]; N]) -> u8 { N as u8 }\n\
               module Top(in clk: Bit) { for i in 0..2 { for j in 0..0 { let c = 1.0; } } signal z: Bit<u8>; z = rows(c); }\n";
    assert_eq!(GenerationSources::ir(src).check(), vec![], "an array literal has as many parts as its type says");
}

#[test]
fn a_generated_array_with_a_gap_has_no_value_as_a_whole() {
    // §8.2.7: handed over whole, `q` lacks the element `q[1]`: E0342 naming it
    let src = "module Sink(in d: [Bit; 3]) { }\nmodule Top(in clk: Bit) { for k in 0..3 { if k != 1 { signal q: Bit = false; } } let sink = Sink(q); }\n";
    let found = GenerationSources::refused(src);
    assert!(found.iter().any(|(code, message)| code == "E0342" && message.contains("the generated array `q` has no value as a whole: it has no element `q[1]`")), "{found:?}");
}

#[test]
fn edge4_generated_array_has_no_element_k_0() {
    // edge case 4 (§8.2.7): `for k in 0..0` makes an array of no element, and `q[0]` is E0342
    let src = "module Top(in clk: Bit) { for k in 0..0 { pub signal q: Bit = false; } signal z: Bit; z = q[0]; }\n";
    let found = GenerationSources::refused(src);
    assert!(found.iter().any(|(code, message)| code == "E0342" && message.contains("the element 0 of the generated array `q` does not exist: it has 0")), "{found:?}");
    // the same through a child
    let through = "module Made() { for k in 0..0 { pub signal q: Bit = false; } }\nmodule Top() { let m = Made(); signal z: Bit; z = m.q[0]; }\n";
    let found = GenerationSources::refused(through);
    assert!(found.iter().any(|(code, _)| code == "E0342"), "{found:?}");
}

#[test]
fn an_element_no_iteration_takes_out_of_a_pattern_is_refused() {
    // §8.2.24: a name a pattern takes in an arm of some iterations has their elements alone, as a plain `let` has, whether the
    // body reads it, a param or the parent
    let made = "module Load(out q: Bit<u8>) { k: u8; q = k; }\nmodule Made() { for k in 0..3 { if k != 1 { pub let (c, _) = (k as u8, 0u8); } } }\n";
    for reads in ["signal z: Bit<u8>; z = c[1];", "signal z: Bit<u8>; z = c[3];", "signal z: Bit<u8>; let load = Load { k: c[1] }(z);", "signal z: Bit<u8>; let made = Made(); z = made.c[1];"] {
        let found = GenerationSources::refused(&format!("{made}module Top() {{ for k in 0..3 {{ if k != 1 {{ let (c, _) = (k as u8, 0u8); }} }} {reads} }}\n"));
        assert_eq!(found.iter().map(|(code, _)| code.as_str()).collect::<Vec<_>>(), ["E0342"], "{reads}: {found:?}");
    }
}

#[test]
fn a_generated_let_that_reads_another_reads_its_own_iteration() {
    // §8.2.23: `b` of iteration `k` reads `c` of iteration `k`: c = 1, 2, 3 and b = 2, 4, 6, so 2 + 10 * 4 + 100 * 6 = 642
    let src = "module Top(a: E) { for k in 0..3 { let c = (k as f64) + 1.0; let b = c * 2.0; } let r = Resistor(a, gnd) { r: b[0] + 10.0 * b[1] + 100.0 * b[2] }; }\n";
    let ir = GenerationSources::ir(src);
    let resistor = ir.instance_at("Top.r").expect("the resistor");
    assert_eq!(resistor.params().first().map(|p| p.to_string().parse::<f64>().ok()), Some(Some(642.0)));
}

#[test]
fn a_member_of_a_generated_instance_is_read_by_its_iteration_or_its_ordinal() {
    // §8.2.8, §8.2.23: inside the loop `c.m` is the member of the iteration's instance (`w[k] = c.m` reads `c[k].m`); outside,
    // `c[1].m` and `c[1][0].m` name one by its ordinals; an ordinal the generation never made is E0342
    let cell = "module Cell(in d: Bit, out q: Bit) { pub signal m: Bit; m = !d; q = d; }\n";
    let inside = format!("{cell}module Top(in clk: Bit) {{ signal y: [Bit; 2]; signal w: [Bit; 2]; for k in 0..2 {{ let c = Cell(clk, y[k]); w[k] = c.m; }} }}\n");
    let ir = GenerationSources::ir(&inside);
    let reached: Vec<String> = TopBody::of(&ir).carriers().iter().filter(|c| c.role == piperine_ir::CarrierRole::Reached).map(|c| c.name.clone()).collect();
    assert_eq!(reached, ["c[0].m", "c[1].m"], "each iteration reads its own instance's member");
    assert_eq!(TopBody::defined_elements(&ir, "w"), [Some(0), Some(1)]);
    let nested = format!("{cell}module Top(in clk: Bit) {{ signal y: [Bit; 4]; for i in 0..2 {{ for j in 0..2 {{ let c = Cell(clk, y[i * 2 + j]); }} }} signal z: Bit; z = c[1][0].m; }}\n");
    let ir = GenerationSources::ir(&nested);
    assert!(TopBody::of(&ir).carriers().iter().any(|c| c.name == "c[1][0].m"), "the instance (1, 0) is read");
    let past = format!("{cell}module Top(in clk: Bit) {{ signal y: [Bit; 2]; for k in 0..2 {{ let c = Cell(clk, y[k]); }} signal z: Bit; z = c[2].m; }}\n");
    let found = GenerationSources::refused(&past);
    assert!(found.iter().any(|(code, message)| code == "E0342" && message.contains("`c`")), "{found:?}");
}

#[test]
fn generation_in_a_hoisted_module_unrolls_under_its_frame() {
    // §8.2.23 with §8.3.12: each placement of a module with a result is a frame that unrolls the generation of its own body under
    // its own params: `Pick` places 2 carriers for `n = 2` and 3 for `n = 3`, named under the placement with the iteration's
    // subscript, and the `if` of its body keeps the arm its param selects
    let src = "module Pick(x: u8) -> u8 {\n  n: usize = 2;\n  for k in 0..n { signal s: Bit<u8>; s = x + (k as u8); }\n  if n > 2 { signal extra: Bit<u8>; extra = x; }\n  s[0]\n}\nmodule Top() {\n  signal a: Bit<u8> = 1;\n  signal y: Bit<u8>;\n  signal z: Bit<u8>;\n  let low = Pick(a);\n  let high = Pick(a) { n: 3 };\n  y = low;\n  z = high;\n}\n";
    let ir = GenerationSources::ir(src);
    let body = ir.bodies().find(|b| b.name() == "Top").expect("the body Top");
    let counts: Vec<(String, Option<u64>)> = body.carriers().iter().map(|c| (c.name.clone(), c.count)).collect();
    for wanted in [("low.s", Some(2)), ("high.s", Some(3)), ("high.extra", None)] {
        assert!(counts.iter().any(|(name, count)| (name.as_str(), *count) == wanted), "{wanted:?} in {counts:?}");
    }
    assert!(!counts.iter().any(|(name, _)| name == "low.extra"), "the frame of `n = 2` does not take the `if`: {counts:?}");
}

#[test]
fn sm09_ac2_initial_value_written_generation_reads_both_loop() {
    // SM-09 AC 2 (§5.1.5, §8.2.23): an initial value written in generation that reads the loop variable and a param starts each
    // element at its own value: `k * base` with `base = 10` is 0, 10 and 20
    let src = "module Top(in clk: Bit) {\n  base: u8 = 10;\n  for k in 0..3 { signal s: Bit<u8> = (k as u8) * base; }\n  signal z: Bit<u8>;\n  z = s[0] + s[2];\n}\n";
    let ir = GenerationSources::ir(src);
    let body = ir.bodies().find(|b| b.name().starts_with("Top")).expect("a body Top");
    let carrier = body.carriers().iter().find(|c| c.name == "s").expect("the array carrier s");
    assert_eq!(carrier.count, Some(3), "one carrier per iteration");
    let Some(piperine_ir::TypeConstant::Aggregate(init)) = carrier.initial_value else { panic!("an array initial value: {:?}", carrier.initial_value) };
    let parts: Vec<String> = ir.aggregate(init).parts.iter().map(|p| format!("{p:?}")).collect();
    assert_eq!(parts, ["Integer(0)", "Integer(10)", "Integer(20)"], "element k starts at k * base");

    // §5.1.5: an initial value is of stage at most `param`: a probe is `E0210`, an `analysis`-stage read is `E0323`
    let probe = "module Top(a: Electrical) { signal x: Bit<f64> = v(a); }\n";
    // re-pinned: `temperature()` is an `Option<f64>`, so the old snippet was also a type mismatch (`E0210`) at the same span,
    // which sorts before the stage; the read is now `unwrap_or`ed to an `f64` and stays the `analysis`-stage `E0323` of row 10
    let environment = "module Top() { signal x: Bit<f64> = temperature().unwrap_or(1.0); }\n";
    for (src, code) in [(probe, "E0210"), (environment, "E0323")] {
        let design = SourceElaboration::design(src);
        let found = SourceElaboration::codes(design.diagnostics());
        let found = if found.is_empty() { SourceElaboration::run(src, "Top").err().map(|d| SourceElaboration::codes(&d)).unwrap_or_default() } else { found };
        assert!(found.iter().any(|c| c == code), "{src}: {found:?}");
    }
}

/// The forms that name a carrier `q`, or an array of two `a`, which a generation `if` over `fitted` declares.
struct ArmCarrier;

impl ArmCarrier {
    /// Each form: what the arm declares, the items of `Top` beside it and the `digital` block of `Top`.
    const FORMS: [(&'static str, &'static str, &'static str); 11] = [
        ("signal q: Bit = false;", "y = q;", ""),
        ("signal a: [Bit; 2] = [false, true];", "y = a[1];", ""),
        ("signal a: [Bit; 2] = [false, true];", "signal z: [Bit; 2]; z = a; y = z[1];", ""),
        ("signal q: Bit = false;", "let reader = Reader(q, y);", ""),
        ("signal q: Bit;", "let source = Source(q); y = c;", ""),
        ("signal a: [Bit; 2] = [false, true];", "let source = Source(a[0]); y = c;", ""),
        ("signal q: Bit;", "q = c; y = c;", ""),
        ("signal a: [Bit; 2];", "a[0] = c; a[1] = c; y = c;", ""),
        ("signal q: Bit = false;", "y = c;", "digital for Top { on at(1n) { q <- true; } }"),
        ("signal q: Bit = false;", "signal w: Bit = false; y = w;", "digital for Top { on at(1n) { w <- q.prev(); } }"),
        ("signal q: Bit = false;", "signal w: Bit = false; y = w;", "digital for Top { on q.changed() { w <- true; } }"),
    ];

    /// The design of `form`, whose arm is elaborated when `fitted`.
    fn design(form: (&str, &str, &str), fitted: bool) -> String {
        let (declared, items, reactions) = form;
        format!(
            "module Reader(in a: Bit, out o: Bit) {{ o = a; }}\nmodule Source(out o: Bit = true) {{ }}\n\
             module Top() {{ fitted: bool = {fitted}; signal c: Bit = false; signal y: Bit; if fitted {{ {declared} }} {items} }}\n{reactions}"
        )
    }
}

#[test]
fn a_carrier_of_an_untaken_arm_is_e0342_in_every_form_that_names_it() {
    // §8.2.24: a reference to an item that does not exist is an elaboration error, whatever names it: a definition, an element, a
    // whole array, an `in` and an `out` port, the target of a definition and of a commit, a method and an event
    for form in ArmCarrier::FORMS {
        let found = GenerationSources::refused(&ArmCarrier::design(form, false));
        let name = if form.0.contains("signal q") { "`q`" } else { "`a`" };
        assert!(found.iter().all(|(code, message)| code == "E0342" && message.contains(name)), "{form:?}: {found:?}");
    }
}

#[test]
fn a_carrier_of_the_taken_arm_is_a_carrier_of_the_body() {
    // §8.2.24: the arm that is elaborated declares its item as the body does: with no `for` around it, it is one carrier, or the
    // array written, and starts at the value written
    for form in ArmCarrier::FORMS {
        if let Err(found) = GenerationSources::run(&ArmCarrier::design(form, true)) {
            panic!("{form:?}: {:?}", found.iter().map(|d| &d.diagnostic.message).collect::<Vec<_>>());
        }
    }
    let ir = GenerationSources::ir(&ArmCarrier::design(("signal q: Bit = true;", "y = q;", ""), true));
    let carrier = TopBody::carrier(&ir, "q");
    assert_eq!((carrier.count, carrier.initial_value), (None, Some(piperine_ir::TypeConstant::Bool(true))));
    let ir = GenerationSources::ir(&ArmCarrier::design(("signal p: Bit = true;", "y = c;", ""), true).replace("if fitted {", "if !fitted { } else {"));
    assert_eq!(TopBody::carrier(&ir, "p").initial_value, Some(piperine_ir::TypeConstant::Bool(true)), "the `else` arm");
}

#[test]
fn a_type_over_the_index_of_its_loop_is_said_once() {
    // §8.2.23: the elaboration adds no fault of the width or of the length to the one that says why the signal has no one type
    for written in ["signal s: Bit<UInt<{ i }>> = 0;", "signal s: [Bit; i] = [false; i];"] {
        let found = GenerationSources::refused(&format!("module Top() {{ for i in 1..3 {{ {written} }} }}\n"));
        assert!(matches!(&found[..], [(code, message)] if code == "E0188" && message.contains("the type of `s` reads `i`")), "{written}: {found:?}");
    }
}
