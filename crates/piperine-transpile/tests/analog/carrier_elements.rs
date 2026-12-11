//! An element of an array carrier read inside an `analog` block (MSL §1.5.12): the body is built by hand,
//! compiled, and its terms function is called through the ABI. The element is read like any value, so the
//! current is the voltage times the element's value. Expected currents are written from that rule, never from the
//! printed source.
//!
//! ```text
//! module Gate(p: Electrical, n: Electrical) { signal history: Bit<[f64; 4]>; }
//! analog for Gate { i(p, n) +> v(p, n) * history[2]; }
//! ```
#![cfg(unix)]

use piperine_abi::caller::DeviceHandle;
use piperine_abi::raw::{List, RawRead, aspect};
use piperine_ir::{
    Addend, BinaryOp, BodyId, BodyNode, BodySpec, Branch, BranchKind, Carrier, CarrierRole, Expression, IrBuilder, NodeRole, Operator, QuantityRole, Statement, Terminal, ValueType,
};
use piperine_plan::Modules;
use piperine_transpile::Transpiler;

use piperine_ir_fixtures::digital;
use piperine_ir_fixtures::single_body;

use digital::{Buck, DigitalExpressionBuilder};
use piperine_parity::compile_cache::CompileCache;
use single_body::Alone;

const F: &str = "history.msl";

/// The `Gate` body and the current it carries.
struct HistoryBody;

impl HistoryBody {
    /// The `Gate` body above.
    fn gate(b: &mut IrBuilder) -> BodyId {
        let el = Buck::electrical(b);
        let node = |name: &str, col: u32| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: Buck::origin(F, 1, col) };
        let array = ValueType::Array(Box::new(ValueType::F64), 4);
        let mut x = DigitalExpressionBuilder::new(b, F, 2, 30);
        let volts = x.probe(Terminal::Node(0), Terminal::Node(1));
        let two = x.integer(2, ValueType::Integer(32));
        let whole = x.carrier(0, array.clone());
        let element = x.builder.expression(Expression::Index { expression: whole, index: two }, ValueType::F64, x.origin());
        let value = x.bin(BinaryOp::Mul, volts, element, ValueType::F64);
        let stmt = b.statement(Statement::Contribute { branch: 0, quantity: QuantityRole::Flow, addends: vec![Addend { operator: Operator::Direct, negated: false, value }] });
        let body = b.body(BodySpec {
            nodes: vec![node("p", 20), node("n", 34)],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            analog: Some(vec![stmt]),
            ..Buck::spec("Gate", F, 1)
        });
        b.carrier(body, Carrier { count: None, ..Buck::carrier("history", array, CarrierRole::Signal, None, F, 1, 50) }).expect("a body this builder handed out");
        body
    }

    /// The current the gate carries at 2 V when element 2 of `history` holds `element`.
    fn current(element: f64) -> f64 {
        let mut ir = IrBuilder::new();
        let body = HistoryBody::gate(&mut ir);
        let ir = Alone::finish(ir);
        let settings = CompileCache::shared().settings();
        let compiled = Transpiler::new(std::sync::Arc::new(ir)).unwrap_or_else(|e| panic!("{e}")).compile(&settings).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(compiled.report().warnings, "", "the generated source compiles with no warning");
        let module = Modules::module(&compiled, body).expect("the gate's module");
        let handle = DeviceHandle::create(module, &[]).unwrap_or_else(|e| panic!("create: {e}"));
        let shape = handle.shape();
        let k = ListedItems::items(&shape.functions).iter().position(|f| f.name.as_str() == "terms").expect("terms");
        let function = ListedItems::items(&shape.functions)[k];
        let reads: Vec<Vec<u8>> = ListedItems::items(&function.reads)
            .iter()
            .map(|c: &RawRead| {
                let name = match c.aspect {
                    aspect::CONTINUOUS_PIN_VALUE => ListedItems::items(&shape.continuous_pins)[c.index as usize].name,
                    aspect::DISCRETE_PIN_VALUE => ListedItems::items(&shape.discrete_pins)[c.index as usize].name,
                    other => panic!("a gate reads pins, not the aspect {other}"),
                };
                let values: [f64; 4] = match name.as_str() {
                    "p" => [2.0; 4],
                    "n" => [0.0; 4],
                    // the array holds `element` at 2 and a different value at every other index
                    _ => [7.0, 9.0, element, 11.0],
                };
                let width = if name.as_str() == "history" { 4 } else { 1 };
                values[..width].iter().flat_map(|v| v.to_le_bytes()).collect()
            })
            .collect();
        let reads: Vec<&[u8]> = reads.iter().map(Vec::as_slice).collect();
        let partials = function.partials.len();
        let mut out = [0u8; 8];
        let mut jac = vec![0.0; partials];
        handle.evaluate(k as u32, &reads, &mut [&mut out[..]], &vec![1; partials], &mut jac).unwrap_or_else(|e| panic!("{e}"));
        f64::from_le_bytes(out)
    }
}

/// The elements of an ABI list.
struct ListedItems;

impl ListedItems {
    fn items<T: Copy>(list: &List<'_, T>) -> Vec<T> {
        (0..list.len()).map(|i| *list.get(i).expect("a readable element")).collect()
    }
}

#[test]
fn sm12_ac1_signal_history_bit_f64_4_read_history() {
    // `history[2]` is one value like any other: the current is the voltage (2 V) times it
    assert_eq!(HistoryBody::current(3.0), 2.0 * 3.0);
    assert_eq!(HistoryBody::current(-0.5), 2.0 * -0.5);
}
