//! A chain of a hundred thousand definitions, built by hand (FS-P3 AC 6): each `Mix` defines its output from the
//! output of the one before, so the design is one domain whose static order is the chain. The plan, the grouping and
//! the order walk it without recursion: the test runs on a thread with a stack of 256 KiB, where a walk that recursed
//! once per definition would overflow.

use piperine_ir::{BinaryOp, CarrierRole, Drive, Ir, IrOrigin};
use piperine_ir_fixtures::digital::{Buck, DigitalExpressionBuilder, ValueAliases};
use piperine_ir_fixtures::mixed_design::TopDesign;
use piperine_plan::FusedOrder;

use crate::fusion_source::FusionSource;

/// The chain `Top.m1` to `Top.m<depth>`: `m<k>` reads `c<k - 1>` and defines `c<k>`.
struct DefinitionChain;

impl DefinitionChain {
    /// The definitions of the chain.
    const DEPTH: usize = 100_000;

    /// The stack the planning thread runs on: far less than a recursion per definition takes.
    const STACK: usize = 256 * 1024;

    /// `module Mix(in a: Bit<u32>, out y: Bit<u32>) { y = a + 7; }` placed `depth` times, each on the net the one
    /// before defines.
    fn ir(depth: usize) -> Ir {
        let mut design = TopDesign::new();
        let word = ValueAliases::unsigned(32);
        let b = &mut design.builder;
        let mix = b.body(Buck::spec("Mix", "chain.msl", 1));
        b.carrier(mix, Buck::carrier("a", word.clone(), CarrierRole::In, None, "chain.msl", 1, 12)).unwrap_or_else(|e| panic!("{e:?}"));
        b.carrier(mix, Buck::carrier("y", word.clone(), CarrierRole::Out, None, "chain.msl", 1, 30)).unwrap_or_else(|e| panic!("{e:?}"));
        let mut x = DigitalExpressionBuilder::new(b, "chain.msl", 2, 9);
        let a = x.carrier(0, word.clone());
        let seven = x.integer(7, word.clone());
        let value = x.bin(BinaryOp::Add, a, seven, word.clone());
        b.drive(mix, Drive { carrier: 1, value, after: None, origin: IrOrigin { file: "chain.msl".into(), line: 2, column: 5 }, element: None, path: Vec::new() }).unwrap_or_else(|e| panic!("{e:?}"));
        for k in 1..=depth {
            design.place(&format!("m{k}"), mix, Vec::new(), &[(&format!("c{}", k - 1), word.clone()), (&format!("c{k}"), word.clone())]);
        }
        design.finish()
    }
}

#[test]
fn a_chain_of_a_hundred_thousand_definitions_is_ordered_without_recursion() {
    let ir = DefinitionChain::ir(DefinitionChain::DEPTH);
    let ordered = std::thread::Builder::new()
        .stack_size(DefinitionChain::STACK)
        .spawn(move || {
            let design = FusionSource::planned(ir);
            let (domain, _, _) = design.only_domain();
            let order = FusedOrder::of(&design.usage, &domain);
            order.definitions.iter().map(|(instance, _)| design.path(*instance)).collect::<Vec<String>>()
        })
        .unwrap_or_else(|e| panic!("the planning thread: {e}"))
        .join()
        .unwrap_or_else(|_| panic!("the chain is planned, grouped and ordered on a stack of {} bytes", DefinitionChain::STACK));
    assert_eq!(ordered.len(), DefinitionChain::DEPTH, "every definition of the chain is placed");
    for (k, path) in ordered.iter().enumerate() {
        assert_eq!(*path, format!("Top.m{}", k + 1), "the chain's definitions in the chain's order");
    }
}
