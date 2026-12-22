//! Scope: elaboration values (P2.1, P2.2; Part I §1.2.9 to §1.2.11, §3 rule 7, §8.4.1, §13 rule 8, H.7): a value whose type has
//! no `Repr` and is no `fn` pointer is a choice among a finite set of leaves, each a site of the source, with a selector and the
//! environment of each leaf. The tests read the leaf sets of `piperine_language::evaluation::LeafSets` over a checked source.

use piperine_language::evaluation::{LeafKind, LeafSets, Selector};
use piperine_language::pom::{BodyExpressionId, Design, Reflect};
use piperine_language::types::Types;
use piperine_language_fixtures::elaboration::SourceElaboration;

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
