//! Scope: elaboration values (P2.1, P2.2; Part I §1.2.9 to §1.2.11, §3 rule 7, §8.4.1, §13 rule 8, H.7): a value whose type has
//! no `Repr` and is no `fn` pointer is a choice among a finite set of leaves, each a site of the source, with a selector and the
//! environment of each leaf. The tests read the leaf sets of `piperine_language::evaluation::LeafSets` over a checked source.

use piperine_ir::ValueType;
use piperine_language::evaluation::{LeafKind, LeafSets, Selector};
use piperine_language::pom::{BodyExpressionId, Design, Reflect};
use piperine_language::types::Types;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::{ElaborationForms, IrReading};

/// A checked source and the leaf sets of its elaboration values, read by the text of the source's own expressions.
struct LeafProbe {
    /// The source text.
    source: String,
    /// The design of the source.
    design: Design,
}

impl LeafProbe {
    /// The source `source`, with no diagnostic.
    fn new(source: &str) -> LeafProbe {
        let design = SourceElaboration::design(source);
        assert!(design.diagnostics().is_empty(), "{:?}", design.diagnostics().iter().map(|d| (d.diagnostic.code.to_string(), d.diagnostic.message.clone())).collect::<Vec<_>>());
        LeafProbe { source: source.to_string(), design }
    }

    /// The expression of the source whose text is exactly `snippet`, its first occurrence in the first occurrence of `context`.
    fn expression(&self, snippet: &str, context: &str) -> BodyExpressionId {
        let around = self.source.find(context).unwrap_or_else(|| panic!("no `{context}` in the source"));
        let start = around + self.source[around..].find(snippet).unwrap_or_else(|| panic!("no `{snippet}` in `{context}`"));
        let file = self.design.declaration_data(self.design.module("Top").expect("Top").declaration().id()).file;
        (0..self.design.expression_count() as u32)
            .map(BodyExpressionId)
            .find(|id| {
                let node = self.design.expression_node(*id);
                node.span.start == start && node.span.end == start + snippet.len() && self.design.declaration_data(node.owner).file == file
            })
            .unwrap_or_else(|| panic!("no expression spans `{snippet}`"))
    }

    /// The text of the source at `expression`; `<std>` for a site of the standard library.
    fn text(&self, expression: BodyExpressionId) -> &str {
        let node = self.design.expression_node(expression);
        let file = self.design.declaration_data(self.design.module("Top").expect("Top").declaration().id()).file;
        if self.design.declaration_data(node.owner).file != file {
            return "<std>";
        }
        &self.source[node.span.start..node.span.end]
    }

    /// The leaves of the expression `snippet` (found in `context`): each leaf's site as text, and its kind; with the selector.
    fn leaves(&self, snippet: &str, context: &str) -> (Vec<(String, LeafKind)>, Selector) {
        let types = Types::check(&self.design, "Top").expect("the source checks");
        let sets = LeafSets::of(&self.design, &types);
        let value = sets.value(&self.design, &types, self.expression(snippet, context)).unwrap_or_else(|| panic!("`{snippet}` is no elaboration value"));
        (value.leaves.leaves().map(|leaf| (self.text(leaf.site).to_string(), leaf.kind)).collect(), value.selector)
    }

    /// Whether the expression `snippet` has a leaf set: whether its type is an elaboration value's.
    fn is_elaboration_value(&self, snippet: &str, context: &str) -> bool {
        let types = Types::check(&self.design, "Top").expect("the source checks");
        LeafSets::of(&self.design, &types).of_expression(self.expression(snippet, context)).is_some()
    }
}

#[test]
fn elab01_ac1_treat_value_whose_type_has_no_repr() {
    // ELAB-01 AC 1: a `str`, a closure, a template, an instance name, an `Iterator<T>`, an `Event`, a reference and an aggregate
    // with such a part are elaboration values, each with a finite set of leaves that are sites of the source.
    let source = "fn label(c: bool) -> str { let s = if c { \"high\" } else { \"low\" }; s }\n\
                  fn wrap(n: u8) -> u8 { let g = |x: u8| x; let i = 0u8; while i < n { g = |x: u8| g(x) + i; i += 1; } g(10) }\n\
                  fn pick(c: bool, k: u8) -> u8 { let pair = (if c { |x: u8| x + k } else { |x: u8| x }, label(c)); let f = pair.0; f(1) }\n\
                  fn twice(xs: [u8; 3]) -> u8 { let it = xs.iter().map(|x| x * 2); it.sum() }\n\
                  fn rate_of(a: Electrical) -> f64 { v(a) * 2.0 }\n\
                  module Cell(a: Electrical) { }\n\
                  analog for Cell { i(a) +> v(a); }\n\
                  module Top(in clk: Bit, out q: Bit<u8> = 0) { signal x: Electrical; signal y: Electrical; let c0 = Cell(x); let up = clk.rise(); }\n\
                  analog for Top { let r = rate_of(x) + rate_of(y); i(x) +> r; }\n\
                  digital for Top { on clk.rise() { q <- (label(true) == \"high\") as u8 + wrap(3) + pick(false, 1) + twice([1, 2, 3]); } }";
    let probe = LeafProbe::new(source);

    // a `str` chosen by a run-time condition: two text leaves, the literals; the function's result holds both
    let (leaves, selector) = probe.leaves("s", "s }");
    assert_eq!(leaves, [("\"high\"".to_string(), LeafKind::Text), ("\"low\"".to_string(), LeafKind::Text)]);
    assert_eq!(selector, Selector::Chosen);
    assert_eq!(probe.leaves("label(true)", "label(true)").0.len(), 2);

    // a closure that wraps itself in a run-time loop: its local holds two leaves, the closure it starts with and the one assigned
    // in the loop, the least fixed point over the loop; the call reads both
    let (leaves, selector) = probe.leaves("g", "g(10)");
    assert_eq!(leaves, [("|x: u8| x".to_string(), LeafKind::Closure), ("|x: u8| g(x) + i".to_string(), LeafKind::Closure)]);
    assert_eq!(selector, Selector::Chosen);

    // an aggregate with such parts: the tuple holds the two closures of its first field and the two texts of its second
    let (leaves, _) = probe.leaves("(if c { |x: u8| x + k } else { |x: u8| x }, label(c))", "let pair");
    assert_eq!(leaves.iter().map(|(_, kind)| *kind).collect::<Vec<_>>(), [LeafKind::Text, LeafKind::Text, LeafKind::Closure, LeafKind::Closure]);

    // an iterator chain is one leaf, the adaptor that makes it; a reference parameter holds the carriers bound at its calls
    assert_eq!(probe.leaves("it", "it.sum()"), (vec![("xs.iter().map(|x| x * 2)".to_string(), LeafKind::Iterator)], Selector::Fixed(0)));
    assert_eq!(probe.leaves("a", "a) * 2.0").0, [("x".to_string(), LeafKind::Reference), ("y".to_string(), LeafKind::Reference)]);

    // an instance name: one leaf, the placement; an event: the leaf of `std`'s `rise`, the event its body makes
    assert_eq!(probe.leaves("Cell(x)", "let c0").0, [("Cell(x)".to_string(), LeafKind::Instance)]);
    assert_eq!(probe.leaves("clk.rise()", "let up").0, [("<std>".to_string(), LeafKind::Event)]);

    // a value with a `Repr` is no elaboration value
    assert!(!probe.is_elaboration_value("(label(true) == \"high\") as u8", "q <-"));
}

#[test]
fn elab02_ac1_elaboration_value_chosen_run_time_called_read() {
    // C108 (ELAB-02 AC 1): a closure chosen at run time is a value of the enum over its leaves, the variant its leaf and the
    // fields the locals it captures; a call evaluates its argument once, into a local, then dispatches on the value. The local is
    // read (`let h = g`) and assigned a third leaf in a branch, and a `return` in a leaf leaves its arm.
    let items = "fn pick(c: bool, a: u8) -> u8 {
        let k = a + 1;
        let g = if c { |x: u8| x + k } else { |x: u8| x * 2 };
        let h = g;
        let first = g(a);
        if a > 3 { g = |x: u8| { if x > 100 { return 0; } x - 1 }; }
        first + g(a + 1) + h(1)
    }";
    let ir = SourceElaboration::ir(&ElaborationForms::reacting(items, "q <- pick(q > 3, q);"), "Top");
    let text = IrReading::function_text(&ir, "pick");

    // the local holds the enum: each closure literal is the variant of its leaf, its field the `k` it captures
    assert!(text.contains("local mut g: t0") && text.contains("local h: t0"), "{text}");
    assert!(text.contains("let g = if c { (Leaves::Leaf0(k) : t0) } else { (Leaves::Leaf1() : t0) }"), "{text}");
    assert!(text.contains("if (a > 3u8) { g = (Leaves::Leaf2() : t0) } else { () }"), "{text}");
    // read: the value is copied whole
    assert!(text.contains("let h = g"), "{text}");
    // called: the call of the dispatch function of the enum, which takes the value and the argument, so the argument is evaluated
    // once, before the dispatch
    assert!(text.contains("let first = pick$leaves1(g, a)"), "{text}");
    assert!(text.contains("((first + pick$leaves1(g, (a + 1u8))) + pick$leaves1(h, 1u8))"), "{text}");
    assert!(!text.contains("|x|"), "{text}");
    // the dispatch: one arm per leaf, its captures bound to the variant's fields; a `return` in a leaf leaves its arm
    let dispatch = IrReading::function_text(&ir, "pick$leaves1");
    assert!(dispatch.starts_with("fn pick$leaves1(value: t0, argument0: u8) -> u8"), "{dispatch}");
    let arms = "Leaves::Leaf0(k) => (argument0 + k); Leaves::Leaf1() => (argument0 * 2u8); Leaves::Leaf2() => { if (argument0 > 100u8) { (return 0u8 : ()) } else { () }; (argument0 - 1u8) }";
    assert!(dispatch.contains(&format!("(dispatch value {{ {arms} }} : u8)")), "{dispatch}");
    // the IR checks (`SourceElaboration::ir`) and reads back as it was written
    let round_trip: piperine_ir::Ir = serde_json::from_str(&serde_json::to_string(&ir).expect("serializes")).expect("deserializes");
    assert_eq!(round_trip, ir);

    // the same function evaluated at elaboration gives what the dispatch gives at run time: `g(7) + g(8) + h(1)` = 15 + 7 + 9
    let values = IrReading::param_values(&ElaborationForms::with_params(items, "p: u8 = pick(true, 7);"));
    assert_eq!(values, vec!["31".to_string()]);
}

/// A `loop` gives what its `break`s do (§1.8.10): the leaves of the closures they carry reach the loop and its `let`, and the
/// group is lowered as an enum, as the one an `if` chooses is. A `break` of a loop inside it gives nothing to it.
#[test]
fn the_leaves_of_a_loop_are_those_its_breaks_carry() {
    let items = "fn pick(c: bool, a: u8) -> u8 {
        let k = a + 1;
        let g = loop { if c { break |x: u8| x + k; } let n = loop { break 3u8; }; if n > a { break |x: u8| x * 2; } };
        g(a)
    }";
    let source = ElaborationForms::reacting(items, "q <- pick(q > 3, q);");
    let (leaves, selector) = LeafProbe::new(&source).leaves("g", "g(a)");
    assert_eq!(leaves, [("|x: u8| x + k".to_string(), LeafKind::Closure), ("|x: u8| x * 2".to_string(), LeafKind::Closure)]);
    assert_eq!(selector, Selector::Chosen);
    let ir = SourceElaboration::ir(&source, "Top");
    let text = IrReading::function_text(&ir, "pick");
    assert!(text.contains("break (Leaves::Leaf0(k) : t0)") && text.contains("break (Leaves::Leaf1() : t0)"), "{text}");
    assert!(text.contains("pick$leaves1(g, a)"), "{text}");
}

#[test]
fn elab02_ac1_text_and_reference_leaves_chosen_run_time_dispatch() {
    // C108 (ELAB-02 AC 1): a text chosen by `if` on a param keeps both leaves, the emitted value their index; a reference chosen
    // by a `match` on a probe is probed, and named as the probe of `ddx`, each by the choice over its arms, which reads the
    // scrutinee once. The reference as the target of a commit is not covered here.
    let src = "module Top(in clk: Bit) { signal x: Electrical; signal p: Electrical; signal q: Electrical; signal o: Electrical; k: u8 = 1; }\n\
               digital for Top { on clk.rise() { emit(\"s\", v: if k > 0 { \"pass\" } else { \"fail\" }); } }\n\
               analog for Top { i(x, gnd) +> v(x); i(p, gnd) +> v(p); \
               i(o, gnd) +> v(match v(q) > 0.5 { true => x, false => p }) + ddx(2.0 * v(x), v(match v(q) > 0.5 { true => x, false => p })); }";
    let ir = SourceElaboration::ir(src, "Top");
    assert!(["pass", "fail"].iter().all(|leaf| ir.texts().iter().any(|text| text == leaf)), "{:?}", ir.texts());
    let text = ir.print_structural();
    assert!(text.contains("probe(x, gnd)") && text.contains("probe(p, gnd)"), "{text}");
    assert_eq!(text.matches("probe(q, gnd)").count(), 2, "the scrutinee once for the probe and once for the derivative:\n{text}");
}

#[test]
fn closure_groups_through_nested_tuples_whole_tuples_and_method_returns_lower_as_enums() {
    // C108 (ELAB-02 AC 1): a group held in a tuple inside a tuple, one given whole to a function as a tuple, one an `impl`
    // function returns and one a generic function returns are each an enum
    let items = "fn double(x: u8) -> u8 { x * 2 }
    struct Chooser { bias: u8 }
    impl Chooser { fn choose(self, c: bool) -> fn(u8) -> u8 { if c && self.bias == 0 { |x: u8| x + 1 } else { double } } }
    fn pickier<T>(c: bool, seed: T) -> fn(u8) -> u8 { if c { |x: u8| x + 3 } else { double } }
    fn first(t: (fn(u8) -> u8, u8)) -> u8 { let f = t.0; f(t.1) }
    fn pick(c: bool, a: u8) -> u8 {
        let k = a + 1;
        let g = if c { |x: u8| x + k } else { double };
        let nested = ((g, 1u8), 2u8);
        let inner = nested.0;
        let h = inner.0;
        let e = if c { |x: u8| x + 1 } else { double };
        let t = (e, a);
        let s = Chooser { bias: 0 };
        let m = s.choose(c);
        let n = pickier(c, a);
        h(1) + first(t) + m(a) + n(a)
    }";
    let ir = SourceElaboration::ir(&ElaborationForms::reacting(items, "q <- pick(q > 3, q);"), "Top");

    let first = ir.functions().find(|function| function.name() == "first").expect("`first`");
    assert!(matches!(&first.params()[0].value_type, ValueType::Tuple(parts) if matches!(parts[0], ValueType::Enum(_))), "{:?}", first.params()[0].value_type);
    for name in ["choose", "pickier"] {
        let returning = ir.functions().find(|function| function.name().contains(name) && !function.name().contains("$leaves")).unwrap_or_else(|| panic!("no `{name}`: {}", ir.print_structural()));
        assert!(matches!(returning.return_type(), ValueType::Enum(_)), "{name}: {:?}", returning.return_type());
    }
    let pick = IrReading::function_text(&ir, "pick");
    assert!(!pick.contains("|x|"), "{pick}");

    // with `a = 7` the arms of `c` give `9 + 8 + 8 + 10` and `2 + 14 + 14 + 14`
    for (chosen, expected) in [("true", "35"), ("false", "44")] {
        let values = IrReading::param_values(&ElaborationForms::with_params(items, &format!("p: u8 = pick({chosen}, 7);")));
        assert_eq!(values, vec![expected.to_string()], "c = {chosen}");
    }
}

#[test]
fn eval03_ac3_function_has_elaboration_value_type_signature_specialise() {
    // C154 (EVAL-03 AC 3): `apply` takes a closure through its `F: Fn` bound. Its arguments `g` and `h` are chosen at run time,
    // so each has a leaf set of two closures: `apply` is one IR function for `g`'s set and one for `h`'s, the memoised one of
    // `g` called by both calls that give it `g`, and its parameter is the enum over the set, the selector and the environment a
    // run-time argument.
    let items = "fn apply<F: Fn(u8) -> u8>(f: F, x: u8) -> u8 { f(x) }
    fn pick(c: bool, a: u8) -> u8 {
        let k = a + 1;
        let g = if c { |x: u8| x + k } else { |x: u8| x * 2 };
        let h = if c { |x: u8| x - 1 } else { |x: u8| x + 3 };
        apply(g, a) + apply(g, 1) + apply(h, a)
    }";
    let ir = SourceElaboration::ir(&ElaborationForms::reacting(items, "q <- pick(q > 3, q);"), "Top");

    let specialised: Vec<_> = ir.functions().filter(|function| function.name().starts_with("apply::<")).collect();
    let names: Vec<&str> = specialised.iter().map(|function| function.name()).collect();
    assert_eq!(specialised.len(), 2, "{names:?}");
    assert!(names.iter().all(|name| name.contains("$set")), "{names:?}");
    let parameters: Vec<&ValueType> = specialised.iter().map(|function| &function.params()[0].value_type).collect();
    assert!(parameters.iter().all(|parameter| matches!(parameter, ValueType::Enum(_))), "{parameters:?}");
    assert_ne!(parameters[0], parameters[1], "{parameters:?}");
    let text = IrReading::function_text(&ir, "pick");
    assert!(!text.contains("|x|"), "{text}");
    let round_trip: piperine_ir::Ir = serde_json::from_str(&serde_json::to_string(&ir).expect("serializes")).expect("deserializes");
    assert_eq!(round_trip, ir);

    // `g(7) + g(1) + h(7)` with `c` true and `a = 7`: `15 + 9 + 6`
    let values = IrReading::param_values(&ElaborationForms::with_params(items, "p: u8 = pick(true, 7);"));
    assert_eq!(values, vec!["30".to_string()]);
}

#[test]
fn closure_groups_through_arguments_tuples_and_returns_lower_as_enums() {
    // C108 (ELAB-02 AC 1): a group of a closure and a function item chosen at run time is one enum where it is given to a
    // function (`apply`, specialised for it), held in a tuple and read out of it, and returned (`choose`, whose result is the
    // enum); it is called in a function, a reaction and an `analog` block. No value of it is a function value.
    let items = "fn double(x: u8) -> u8 { x * 2 }
    fn apply<F: Fn(u8) -> u8>(f: F, x: u8) -> u8 { f(x) }
    fn choose(c: bool) -> fn(u8) -> u8 { if c { |x: u8| x + 1 } else { double } }
    fn pick(c: bool, a: u8) -> u8 {
        let k = a + 1;
        let g = if c { |x: u8| x + k } else { double };
        let t = (g, 1u8);
        let h = t.0;
        let r = choose(c);
        apply(g, a) + h(1) + r(a)
    }";
    let ir = SourceElaboration::ir(&ElaborationForms::reacting(items, "q <- pick(q > 3, q);"), "Top");

    let apply = ir.functions().find(|function| function.name().starts_with("apply::<")).expect("the specialisation of `apply`");
    assert!(apply.name().contains("$set") && matches!(apply.params()[0].value_type, ValueType::Enum(_)), "{}", apply.name());
    let choose = ir.functions().find(|function| function.name() == "choose").expect("`choose`");
    assert!(matches!(choose.return_type(), ValueType::Enum(_)), "{:?}", choose.return_type());
    let dispatched: Vec<String> = ir.functions().map(|function| function.name().to_string()).filter(|name| name.contains("$leaves")).collect();
    assert_eq!(dispatched.len(), 2, "one for the group of `pick` and one for the group of `choose`: {dispatched:?}");
    let pick = IrReading::function_text(&ir, "pick");
    assert!(!pick.contains("|x|"), "{pick}");

    // with `a = 7`: the closure gives `15 + 9 + 8`, `double` gives `14 + 2 + 14`
    for (chosen, expected) in [("true", "32"), ("false", "30")] {
        let values = IrReading::param_values(&ElaborationForms::with_params(items, &format!("p: u8 = pick({chosen}, 7);")));
        assert_eq!(values, vec![expected.to_string()], "c = {chosen}");
    }

    // in a reaction and in an `analog` block the group is the body's own
    let double = "fn double(x: u8) -> u8 { x * 2 }";
    let reaction = ElaborationForms::reacting(double, "let k = q + 1; let g = if q > 3 { |x: u8| x + k } else { double }; q <- g(q);");
    let analog = format!("{double}\nmodule Top() {{ signal o: Electrical; signal a: Electrical; }}\nanalog for Top {{ let g = if v(a) > 0.0 {{ |x: u8| x + 1 }} else {{ double }}; i(o) +> g(3) as f64; }}");
    for source in [reaction, analog] {
        let ir = SourceElaboration::ir(&source, "Top");
        assert!(ir.functions().any(|function| function.name().contains("$leaves")), "{}", ir.print_structural());
        assert!(!ir.print_structural().contains("|x|"), "{}", ir.print_structural());
    }
}

#[test]
fn elab06_ac5_closure_map_value_no_closure_literal_accept() {
    // ELAB-06 AC 5 (§22.11): the function `map`, `and_then` and `then` take is any value of its type, a `let` bound closure, a
    // function item or a parameter, not only a literal
    let items = "fn twice(x: u8) -> u8 { x * 2 }\nfn halved(x: u8) -> u8? { if x > 1 { Some(x / 2) } else { None } }\nfn seven() -> u8 { 7 }\n\
        fn mapped(f: fn(u8) -> u8) -> u8 { Some(3u8).map(f).unwrap_or(0) }";
    let params = "a: u8 = { let f = |x: u8| x + 1; Some(1u8).map(f).unwrap_or(0) }; b: u8 = Some(8u8).and_then(halved).unwrap_or(0); c: u8 = true.then(seven).unwrap_or(0); d: u8 = mapped(twice);";
    let values = IrReading::param_values(&ElaborationForms::with_params(items, params));
    assert_eq!(values, ["2", "4", "7", "6"]);
}

/// The designs of C123: one per kind of elaboration value, each bound, passed, returned, stored or chosen as its kind allows.
struct ValuePositions;

impl ValuePositions {
    /// The reactions of a `Top` with a carrier `q: Bit<u8>`, each after the items it calls.
    const REACTIONS: [(&'static str, &'static str, &'static str); 4] = [
        ("range", "fn span(n: u8) -> Range<u8> { 0u8..n } fn sum(r: Range<u8>) -> u8 { r.sum() } struct Held { r: Range<u8> }",
         "let r = if q > 1 { span(q) } else { 1u8..3 }; r = 0u8..2; let h = Held { r: r }; q <- sum(h.r) + match q { 0 => 0u8..1, _ => span(3) }.sum();"),
        ("iterator", "fn odd(n: u8) -> Iterator<u8> { (0u8..n).filter(|x| x % 2 == 1) } fn sum(i: Iterator<u8>) -> u8 { i.sum() } struct Held { i: Iterator<u8> }",
         "let i = if q > 1 { odd(q) } else { [1u8, 2].iter() }; i = odd(3); let h = Held { i: i }; q <- sum(h.i) + match q { 0 => odd(1), _ => odd(5) }.sum();"),
        ("closure", "fn adder() -> fn(u8) -> u8 { |x: u8| x + 2 } fn call<F: Fn(u8) -> u8>(f: F) -> u8 { f(1) }",
         "let f = if q > 1 { adder() } else { |x: u8| x + q }; f = |x: u8| x * 3; let pair = (f, 1u8); q <- call(pair.0);"),
        ("text", "fn name(c: bool) -> str { if c { \"high\" } else { \"low\" } }",
         "let s = name(q > 1); s = \"high\"; let pair = (s, 1u8); q <- (pair.0 == match q { 0 => \"low\", _ => name(true) }) as u8;"),
    ];

    /// A `Top` whose `analog` block binds, passes, returns and chooses a bundle, one whose reaction binds, chooses and indexes an
    /// array of carriers, one whose head chooses, passes and stores events, and one that places the template a function chooses.
    const MODULES: [(&'static str, &'static str); 4] = [
        ("bundle", "struct Pair { p: Electrical, n: Electrical }\nfn volts(b: Pair) -> f64 { v(b.p, b.n) }\n\
          fn first(s: bool, a: Pair, b: Pair) -> Pair { if s { a } else { b } }\n\
          module Top() { signal a: Pair; signal b: Pair; k: f64 = 1.0; }\n\
          analog for Top { let c: Pair = a; let d = if k > 0.5 { a } else { b }; let e = first(k > 2.0, c, b); let f = if v(d.p) > 1.0 { d } else { e };\n\
          i(a.p, a.n) +> volts(c) + volts(d); i(b.p, b.n) +> volts(e) + v(f.p) - v(f.n); }"),
        ("array of carriers", "const FIRST: bool = true;\nmodule Top(in clk: Bit) { signal m: [Bit<u8>; 2] = [0, 0]; signal o: [Bit<u8>; 2] = [0, 0]; }\n\
          digital for Top { on clk.rise() { let t: [Bit<u8>; 2] = if FIRST { m } else { o }; t[1] <- t[0] + 1; } }"),
        ("event", "fn other(e: Event) -> Event { e }\nmodule Top(in clk: Bit, in go: Bit) { signal q: Bit<u8> = 0; let pair = (clk.rise(), 1u8); }\n\
          digital for Top { on other(if go { pair.0 } else { clk.fall() }) { q <- 1; } }"),
        ("template", "module Cell(a: Electrical) { cs: f64 = 1.0; }\nanalog for Cell { i(a, gnd) +> cs * v(a); }\n\
          fn pick(big: bool) -> Cell { if big { Cell { cs: 2.0 } } else { Cell } }\n\
          module Top() { signal x: Electrical; let t = if true { pick(true) } else { Cell }; let c1 = t(x); }"),
    ];
}

#[test]
fn elab06_ac1_bundle_array_carriers_template_str_range_iterator() {
    // C123 (ELAB-06 AC 1): each kind is accepted bound by a `let`, assigned, passed, returned, stored in an aggregate, matched and
    // chosen by an `if`, and its IR checks (`SourceElaboration::ir`).
    for (kind, items, body) in ValuePositions::REACTIONS {
        let ir = SourceElaboration::ir(&ElaborationForms::reacting(items, body), "Top");
        assert!(ir.print_structural().contains("Top"), "{kind}");
    }
    for (kind, source) in ValuePositions::MODULES {
        let ir = SourceElaboration::ir(source, "Top");
        assert!(ir.print_structural().contains("Top"), "{kind}");
    }

    // a loop over a range written where it runs, or bound by a `let`, reads its bounds: no range is made
    let text = IrReading::function_text(&SourceElaboration::ir(&ElaborationForms::reacting("fn sum(n: u8) -> u8 { let t = 0u8; for k in 0u8..n { t += k; } let r = 0u8..n; t + r.sum() }", "q <- sum(q);"), "Top"), "sum");
    assert!(!text.contains("true") && !text.contains("call_value"), "{text}");
    // the evaluator gives what the run gives: 0 + 1 + 2 and 1 + 3
    let items = "fn span(n: u8) -> Range<u8> { 0u8..n } fn odd(n: u8) -> Iterator<u8> { (0u8..n).filter(|x| x % 2 == 1) }";
    assert_eq!(IrReading::param_values(&ElaborationForms::with_params(items, "p: u8 = span(3).sum() * 10 + odd(5).sum();")), vec!["34".to_string()]);
}

#[test]
fn a_filter_closure_stands_once_where_what_passes_is_numbered() {
    // T884, H.7 rule 4: a closure runs once per element, so its body is written in one loop only: read by a consumer, where both
    // sides of a `zip` are filtered, and held as a value, where what passes is gathered (one array of the source's 4, blocks of 64)
    let items = "fn read(n: u32) -> u32 { (0u32..n).filter(|x| x % 7 == 1).zip((0u32..n).filter(|y| y % 5 == 2)).fold(0u32, |a, (x, y)| a + x * y) }\n\
        fn known(a: u32) -> Iterator<(usize, u32)> { [a, 2, 3, 4].iter().filter(|x| x % 7 == 1).enumerate() }\n\
        fn unknown(n: u32) -> Iterator<(usize, u32)> { (0u32..n).filter(|x| x % 7 == 1).enumerate() }";
    let ir = SourceElaboration::ir(&ElaborationForms::reacting(items, "q <- (read(q as u32) + known(q as u32).count() as u32 + unknown(q as u32).count() as u32) as u8;"), "Top");
    let (read, known, unknown) = (IrReading::function_text(&ir, "read"), IrReading::function_text(&ir, "known"), IrReading::function_text(&ir, "unknown"));
    assert_eq!((read.matches("% 7u32").count(), read.matches("% 5u32").count()), (1, 1), "{read}");
    assert_eq!((known.matches("% 7u32").count(), known.contains("% 64u64")), (1, false), "{known}");
    assert_eq!((unknown.matches("% 7u32").count(), unknown.contains("% 64u64")), (1, true), "{unknown}");
}
