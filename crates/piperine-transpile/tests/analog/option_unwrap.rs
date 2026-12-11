//! `unwrap` on an `Option` param or local in an `analog` block, with no guard in the same expression (Appendix H.4
//! rule 2): the body is built by hand, compiled, and its terms function is called through the ABI. A `Some` gives its
//! payload; a `None` is a fault of the call that names `unwrap` on a `None`, which the host reports as `E0105`
//! with the instance and the time. Expected currents are written from that rule, never from the printed source.
//!
//! ```text
//! module Gate(p: Electrical, n: Electrical) { gain: f64?; }
//! analog for Gate { i(p, n) +> v(p, n) * gain.unwrap(); }
//! ```
#![cfg(unix)]

use piperine_abi::caller::{CallError, DeviceHandle};
use piperine_abi::raw::{List, RawRead, aspect};
use piperine_ir::{
    Addend, BodyId, BodyNode, BodySpec, Branch, BranchKind, BinaryOp, Expression, IrBuilder, Local, NodeRole, Operator, QuantityRole, Statement, Terminal, ValueType,
};
use piperine_plan::Modules;
use piperine_transpile::Transpiler;

use piperine_ir_fixtures::digital;
use piperine_ir_fixtures::single_body;

use digital::{Buck, DigitalExpressionBuilder};
use piperine_parity::compile_cache::CompileCache;
use single_body::Alone;

const F: &str = "unwrap.msl";

/// Where the `Option` the gate unwraps is read from.
#[derive(Clone, Copy)]
enum Source {
    /// The param `gain` itself.
    Param,
    /// A local bound to the param by a `let` in a block.
    Local,
}

/// The `Gate` body and the current it carries.
struct UnwrapBody;

impl UnwrapBody {
    /// The `Gate` body above, unwrapping its param from `source`.
    fn gate(b: &mut IrBuilder, source: Source) -> BodyId {
        let el = Buck::electrical(b);
        let node = |name: &str, col: u32| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: Buck::origin(F, 1, col) };
        let option = ValueType::Option(Box::new(ValueType::F64));
        let mut x = DigitalExpressionBuilder::new(b, F, 2, 30);
        let volts = x.probe(Terminal::Node(0), Terminal::Node(1));
        let param = x.param(0, option.clone());
        let (held, locals) = match source {
            Source::Param => (param, vec![]),
            Source::Local => (param, vec![Local { name: "held".into(), value_type: option.clone(), mutable: false }]),
        };
        let option_read = match source {
            Source::Param => held,
            Source::Local => x.local(0, option.clone()),
        };
        let is = x.builder.expression(Expression::OptionPart { option: option_read, part: piperine_ir::LevelPart::Is }, ValueType::Bool, x.origin());
        let payload = x.option_value(option_read, ValueType::F64);
        let unwrapped = x.builder.expression(Expression::Unwrap { is, value: payload, message: None }, ValueType::F64, x.origin());
        let gain = match source {
            Source::Param => unwrapped,
            Source::Local => {
                let bind = x.let_(0, held);
                x.block(vec![bind], Some(unwrapped), ValueType::F64)
            }
        };
        let value = x.bin(BinaryOp::Mul, volts, gain, ValueType::F64);
        let stmt = b.statement(Statement::Contribute { branch: 0, quantity: QuantityRole::Flow, addends: vec![Addend { operator: Operator::Direct, negated: false, value }] });
        let mut gain_param = Buck::param("gain", F, 1, None, None);
        gain_param.value_type = option;
        b.body(BodySpec {
            params: vec![gain_param],
            nodes: vec![node("p", 20), node("n", 34)],
            branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
            analog: Some(vec![stmt]),
            locals,
            ..Buck::spec("Gate", F, 1)
        })
    }

    /// The current the gate carries at 2 V when `gain` is `gain`, or the call's fault.
    fn current(source: Source, gain: Option<f64>) -> Result<f64, CallError> {
        let mut ir = IrBuilder::new();
        let body = UnwrapBody::gate(&mut ir, source);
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
            .map(|c: &RawRead| match c.aspect {
                aspect::CONTINUOUS_PIN_VALUE => {
                    let name = ListedItems::items(&shape.continuous_pins)[c.index as usize].name;
                    (if name.as_str() == "p" { 2.0f64 } else { 0.0 }).to_le_bytes().to_vec()
                }
                // the param `gain`: the presence byte, then its value (the encoding of an `Option` pin)
                _ => {
                    let mut bytes = vec![u8::from(gain.is_some())];
                    bytes.extend(gain.unwrap_or(0.0).to_le_bytes());
                    bytes
                }
            })
            .collect();
        let reads: Vec<&[u8]> = reads.iter().map(Vec::as_slice).collect();
        let partials = function.partials.len();
        let mut out = [0u8; 8];
        let mut jac = vec![0.0; partials];
        handle.evaluate(k as u32, &reads, &mut [&mut out[..]], &vec![1; partials], &mut jac)?;
        Ok(f64::from_le_bytes(out))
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
fn sm14_ac1_p_unwrap_called_option_param_local_no() {
    // an `unwrap` of a `Some` is its payload: the current is the voltage (2 V) times it, from a param and from a local
    assert_eq!(UnwrapBody::current(Source::Param, Some(3.0)).expect("a Some unwraps"), 2.0 * 3.0);
    assert_eq!(UnwrapBody::current(Source::Local, Some(-0.5)).expect("a Some unwraps"), 2.0 * -0.5);
}

#[test]
fn sm14_ac2_value_none_run_run_fail_e0105_naming() {
    // an `unwrap` of a `None` is a fault of the call that says so; the host reports it as `E0105` naming the
    // instance and the time (`Failure::from_fault`, held by the `piperine-api` targets)
    for source in [Source::Param, Source::Local] {
        let fault = UnwrapBody::current(source, None).expect_err("a None does not unwrap");
        assert!(fault.to_string().contains("called `Option::unwrap()` on a `None` value"), "{fault}");
    }
}
