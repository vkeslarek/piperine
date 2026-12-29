//! What a parse leaves on the heap. A process that reads many designs parses `std` again for each, so a parse whose
//! result was dropped must keep no byte live: the grammar it built is freed with it.

use piperine_language::msl::parser::{ExpressionGrammar, GenericsGrammar, ModuleGrammar, PatternGrammar, SourceParser, TypeGrammar};

use crate::HEAP;

/// Each entry point that builds a grammar, over a text it reads.
struct Entries;

impl Entries {
    /// A file of `std` with items, types, patterns and expressions.
    const FILE: &'static str = include_str!("../../../piperine-language/std/logic.msl");

    /// Parses one text at every entry point and drops the results.
    fn parse_each() {
        drop(SourceParser::parse(Self::FILE));
        drop(SourceParser::parse("fn f( { let a = (1 + ; }\n)"));
        drop(ExpressionGrammar::parse("match x { Some(a) if a > 0 => a as Bit<8>, _ => { 0 } }"));
        drop(ExpressionGrammar::parse_block("{ let (a, b): (Real, Real) = f(x); if a > b { a } else if b > 0.0 { b } else { 0.0 } }"));
        drop(PatternGrammar::parse("Point { x, y: [a, .., b] } | _"));
        drop(TypeGrammar::parse("Option<[(Real, Bit<8>); 4]>?"));
        drop(GenericsGrammar::parse("<T: Add + Mul = Real, const N: u32 = 4>"));
        drop(ModuleGrammar::parse("for i in 0..4 { if i > 1 { wire w: Electrical; } }"));
    }
}

#[test]
fn a_second_parse_keeps_the_live_heap_constant() {
    let _turn = HEAP.alone();
    // what the process allocates once (lazy tables, the parser's stack) is in place after one round
    Entries::parse_each();
    let before = HEAP.begin();
    for _ in 0..8 {
        Entries::parse_each();
    }
    let after = HEAP.begin();
    assert_eq!(after, before, "8 rounds of parsing left {} bytes live", after.saturating_sub(before));
}
