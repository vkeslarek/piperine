//! The array pin in the plan (ABI §4.2, §7.1): an array of carriers is one discrete pin with an element count and
//! the layout of one element, whose initial value is one element or every element; a read of a constant element is a
//! read naming the element, a whole read a `WHOLE_ARRAY` read, and an element or field commit a commit site over the
//! byte range it writes inside one element.

use piperine_abi::raw::{RawDiscretePin, RawRead, RawShape, RawWrite, WHOLE_ARRAY, aspect};
use piperine_ir::{
    AggregateData, BodyId, BodySpec, Carrier, CarrierRole, CommitTarget, TypeConstant, Event, EventSource, Expression, InstanceSpec, Ir, IrBuilder, IrNetId, BuildNetSpec, IrOrigin, Projection,
    DigitalReaction, Statement, ValueType,
};
use piperine_ir_fixtures::operators::{OperatorWrites, Operators};
use piperine_plan::BodyPlan;

/// The bodies of the carrier-array tests, each beside the MSL it transcribes, and the design placing one.
struct ArrayDesign;

impl ArrayDesign {
    const FILE: &'static str = "ram.msl";

    fn origin(line: u32) -> IrOrigin {
        IrOrigin { file: ArrayDesign::FILE.into(), line, column: 5 }
    }

    /// The `Ram` body with no carrier yet.
    fn spec() -> BodySpec {
        BodySpec {
            name: "Ram".into(),
            origin: ArrayDesign::origin(1),
            params: vec![],
            nodes: vec![],
            branches: vec![],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: None,
            children: vec![],
        }
    }

    fn carrier(name: &str, ty: ValueType, init: Option<TypeConstant>, count: Option<u64>, line: u32) -> Carrier {
        Carrier { name: name.into(), value_type: ty, role: CarrierRole::Signal, initial_value: init, origin: ArrayDesign::origin(line), count }
    }

    /// The checked design placing `body` once under the top.
    fn design(mut b: IrBuilder, body: BodyId, carriers: &[(&str, ValueType)]) -> Ir {
        let top = b.next_instance_id();
        let nets: Vec<IrNetId> = carriers
            .iter()
            .map(|(name, ty)| b.net(BuildNetSpec { path: format!("Ram.{name}"), value_type: ty.clone(), declared_by: top, initial_value: None, origin: ArrayDesign::origin(2) }))
            .collect();
        let id = b.instance(InstanceSpec { path: "Ram".into(), name: "Ram".into(), body, parent: None, nodes: vec![], params: vec![], origin: ArrayDesign::origin(1) });
        b.bind_nets(id, nets).unwrap();
        let ir = b.finish(id);
        assert_eq!(ir.check(), vec![], "the fixture passes check()");
        ir
    }

    /// `signal mem: [Bit<u8>; 8] = 0x5a; signal bits: [Bit; 3] = [true, false, true]; signal en: Bit;` with a
    /// reaction that reads `mem[2]`, `mem[1].prev()` and the whole `bits`, and an event on `mem[3].changed()`.
    fn memory() -> (Ir, BodyId) {
        let mut b = IrBuilder::new();
        let body = b.body(ArrayDesign::spec());
        b.carrier(body, ArrayDesign::carrier("mem", ValueType::UnsignedInteger(8), Some(TypeConstant::Integer(0x5a)), Some(8), 2)).expect("a body this builder handed out");
        let every = b.aggregate(AggregateData {
            value_type: ValueType::Array(Box::new(ValueType::Bool), 3),
            variant: None,
            parts: vec![TypeConstant::Bool(true), TypeConstant::Bool(false), TypeConstant::Bool(true)],
        });
        b.carrier(body, ArrayDesign::carrier("bits", ValueType::Bool, Some(TypeConstant::Aggregate(every)), Some(3), 3)).expect("a body this builder handed out");
        b.carrier(body, ArrayDesign::carrier("en", ValueType::Bool, None, None, 4)).expect("a body this builder handed out");
        let go = b.event(body, Event { source: EventSource::Settle, guard: None, origin: ArrayDesign::origin(5) }).expect("a body this builder handed out");
        b.event(body, Event { source: EventSource::ElementChanged { carrier: 0, element: 3 }, guard: None, origin: ArrayDesign::origin(6) }).expect("a body this builder handed out");
        let two = b.expression(Expression::Integer(2), ValueType::UnsignedInteger(8), ArrayDesign::origin(7));
        let one = b.expression(Expression::Integer(1), ValueType::UnsignedInteger(8), ArrayDesign::origin(7));
        let read = b.expression(Expression::CarrierElement { carrier: 0, index: two }, ValueType::UnsignedInteger(8), ArrayDesign::origin(7));
        let previous = b.expression(Expression::ElementPrevious { carrier: 0, index: one }, ValueType::UnsignedInteger(8), ArrayDesign::origin(8));
        let whole = b.expression(Expression::Carrier(1), ValueType::Array(Box::new(ValueType::Bool), 3), ArrayDesign::origin(9));
        let stmts = [read, previous, whole].into_iter().enumerate().map(|(k, init)| b.statement(Statement::Let { local: k as u32, initial_value: init })).collect();
        let locals = vec![
            piperine_ir::Local { name: "a".into(), value_type: ValueType::UnsignedInteger(8), mutable: false },
            piperine_ir::Local { name: "b".into(), value_type: ValueType::UnsignedInteger(8), mutable: false },
            piperine_ir::Local { name: "c".into(), value_type: ValueType::Array(Box::new(ValueType::Bool), 3), mutable: false },
        ];
        b.reaction(body, DigitalReaction { on: vec![go], statements: stmts, locals, origin: ArrayDesign::origin(7) }).expect("a body this builder handed out");
        (ArrayDesign::design(b, body, &[("mem", ValueType::UnsignedInteger(8)), ("bits", ValueType::Bool), ("en", ValueType::Bool)]), body)
    }

    /// `signal words: [(Bit, Bit<u16>); 4]; signal pair: (Bit, Bit<u16>, Bit<u8>);` with a reaction committing
    /// `words[2].1 <- 7`, `pair.2 <- 3` and `words[1] <- (false, 9)`.
    fn fields() -> (Ir, BodyId) {
        let mut b = IrBuilder::new();
        let body = b.body(ArrayDesign::spec());
        let word = ValueType::Tuple(vec![ValueType::Bool, ValueType::UnsignedInteger(16)]);
        let pair = ValueType::Tuple(vec![ValueType::Bool, ValueType::UnsignedInteger(16), ValueType::UnsignedInteger(8)]);
        b.carrier(body, ArrayDesign::carrier("words", word.clone(), None, Some(4), 2)).expect("a body this builder handed out");
        b.carrier(body, ArrayDesign::carrier("pair", pair, None, None, 3)).expect("a body this builder handed out");
        let go = b.event(body, Event { source: EventSource::Settle, guard: None, origin: ArrayDesign::origin(4) }).expect("a body this builder handed out");
        let int = |b: &mut IrBuilder, n: i128, bits: u32| b.expression(Expression::Integer(n), ValueType::UnsignedInteger(bits), ArrayDesign::origin(5));
        let (two, one) = (int(&mut b, 2, 8), int(&mut b, 1, 8));
        let (seven, three, nine) = (int(&mut b, 7, 16), int(&mut b, 3, 8), int(&mut b, 9, 16));
        let off = b.expression(Expression::Bool(false), ValueType::Bool, ArrayDesign::origin(5));
        let value = b.expression(Expression::Tuple(vec![off, nine]), word, ArrayDesign::origin(5));
        let stmts = vec![
            b.statement(Statement::Commit { carrier: 0, value: seven, after: None, target: Some(CommitTarget { element: Some(two), path: vec![Projection::Field(1)] }) }),
            b.statement(Statement::Commit { carrier: 1, value: three, after: None, target: Some(CommitTarget { element: None, path: vec![Projection::Field(2)] }) }),
            b.statement(Statement::Commit { carrier: 0, value, after: None, target: Some(CommitTarget { element: Some(one), path: vec![] }) }),
        ];
        b.reaction(body, DigitalReaction { on: vec![go], statements: stmts, locals: vec![], origin: ArrayDesign::origin(5) }).expect("a body this builder handed out");
        let word = ValueType::Tuple(vec![ValueType::Bool, ValueType::UnsignedInteger(16)]);
        let pair = ValueType::Tuple(vec![ValueType::Bool, ValueType::UnsignedInteger(16), ValueType::UnsignedInteger(8)]);
        (ArrayDesign::design(b, body, &[("words", word), ("pair", pair)]), body)
    }
}

/// A discrete pin of a shape by name.
struct PinLookup;

impl PinLookup {
    /// The discrete pin of `shape` named `name`: a carrier, and an array of carriers, is a discrete pin.
    fn pin<'a, 's>(shape: &'a RawShape<'s>, name: &str) -> &'a RawDiscretePin<'s> {
        shape.discrete_pins.iter().find(|p| p.name.as_str() == name).unwrap_or_else(|| panic!("no discrete pin `{name}`"))
    }

    /// The row of the discrete pin `name`.
    fn row(shape: &RawShape<'_>, name: &str) -> u32 {
        shape.discrete_pins.iter().position(|p| p.name.as_str() == name).unwrap_or_else(|| panic!("no discrete pin `{name}`")) as u32
    }

    /// A read of `aspect` of the discrete pin at `index`, element `element`.
    fn read(aspect: u32, index: u32, element: u64) -> RawRead {
        RawRead { aspect, index, element }
    }
}

#[test]
fn an_array_of_carriers_is_one_array_pin() {
    // CV-23, CV-27 AC 1, ABI §4.2: one discrete pin per array, its element count elements of one element's layout,
    // never one pin per element
    let (ir, body) = ArrayDesign::memory();
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    assert_eq!(shape.discrete_pins.iter().filter(|p| p.name.as_str() != "en").count(), 2, "two arrays, two pins");
    let mem = PinLookup::pin(shape, "mem");
    assert_eq!((mem.element_count, mem.layout.size), (8, 1), "`[Bit<u8>; 8]`: a discrete pin of eight elements of one byte");
    // §3.1: `[x; K]` gives one element's bytes
    assert_eq!(mem.initial_value.as_slice(), [0x5a], "the repeat form holds one element");
    let bits = PinLookup::pin(shape, "bits");
    assert_eq!((bits.element_count, bits.layout.size), (3, 1));
    // §3.1: `[a, b, c]` gives every element's bytes
    assert_eq!(bits.initial_value.as_slice(), [1, 0, 1], "the each form holds every element");
    assert_eq!(PinLookup::pin(shape, "en").element_count, 0, "a scalar carrier has no element count");

    // ABI §7.1: the reaction reads `mem[2]`, `mem[1].prev()` as element reads and `bits` through a WHOLE_ARRAY read
    let reaction = shape.reactions.iter().find(|r| r.name.as_str() == "reaction:0").expect("the reaction");
    let reads: Vec<RawRead> = reaction.reads.iter().copied().collect();
    let (mem_pin, bits_pin) = (PinLookup::row(shape, "mem"), PinLookup::row(shape, "bits"));
    assert!(reads.iter().all(|read| matches!(read.aspect, aspect::DISCRETE_PIN_VALUE | aspect::DISCRETE_PIN_PREVIOUS)), "reads of pins: {reads:?}");
    assert!(reads.contains(&PinLookup::read(aspect::DISCRETE_PIN_VALUE, mem_pin, 2)), "mem[2]: {reads:?}");
    assert!(reads.contains(&PinLookup::read(aspect::DISCRETE_PIN_PREVIOUS, mem_pin, 1)), "mem[1].prev(): {reads:?}");
    assert!(reads.contains(&PinLookup::read(aspect::DISCRETE_PIN_VALUE, bits_pin, WHOLE_ARRAY)), "the whole array: {reads:?}");

    // CV-24: `on mem[3].changed()` is the event function reading that element's value and CHANGED byte
    let event = shape.functions.iter().find(|f| f.name.as_str() == "event:1").expect("the element event's function");
    let event_reads: Vec<RawRead> = event.reads.iter().copied().collect();
    assert_eq!(
        event_reads,
        vec![PinLookup::read(aspect::DISCRETE_PIN_VALUE, mem_pin, 3), PinLookup::read(aspect::DISCRETE_PIN_CHANGED, mem_pin, 3)],
        "element 3's value and changed byte"
    );
}

#[test]
fn a_field_commit_is_a_statement_over_its_levels() {
    // CV-25, ABI §7.2: a commit site declares the byte range it writes inside one element; `words[2].1 <- 7` writes
    // the `u16` at byte 1 of a 3-byte element, `pair.2 <- 3` the byte at 3 of a scalar pin, and `words[1] <- ..` the
    // whole element
    let (ir, body) = ArrayDesign::fields();
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    let pin = |name| RawWrite { aspect: aspect::DISCRETE_PIN_VALUE, index: PinLookup::row(shape, name) };
    let (words, pair) = (pin("words"), pin("pair"));
    assert_eq!((PinLookup::pin(shape, "words").element_count, PinLookup::pin(shape, "words").layout.size), (4, 3));
    let reaction = shape.reactions.iter().find(|r| r.name.as_str() == "reaction:0").expect("the reaction");
    let writes: Vec<(RawWrite, u32, u32)> = reaction.commit_sites.iter().map(|site| (site.target, site.offset, site.length)).collect();
    assert_eq!(writes, vec![(words, 1, 2), (pair, 3, 1), (words, 0, 3)], "the byte range of each commit");
}

/// A body whose `analog` block reads an array of carriers, which the elaborator never emits (abi.md §7.3 condition 3).
struct AnalogArrayRead;

impl AnalogArrayRead {
    /// `signal mem: [f64; 4];` and `i(a, gnd) +> mem[2];`
    fn ir() -> Ir {
        Operators::ir(|b| {
            let at = Operators::at();
            let index = b.expression(Expression::Integer(2), ValueType::UnsignedInteger(8), at.clone());
            let read = b.expression(Expression::CarrierElement { carrier: 0, index }, ValueType::F64, at.clone());
            let memory = Carrier { name: "mem".into(), value_type: ValueType::F64, role: CarrierRole::Signal, initial_value: None, origin: at, count: Some(4) };
            OperatorWrites { analog: vec![Operators::contribute(b, read)], carriers: vec![memory], ..OperatorWrites::default() }
        })
    }
}

#[test]
fn an_analog_function_that_reads_an_array_is_refused_by_name() {
    // abi.md §7.3 condition 3: the plan refuses a foreign producer's analog read of an array pin
    let ir = AnalogArrayRead::ir();
    let refused = BodyPlan::build(ir.bodies().next().expect("a body")).expect_err("the analog read of an array is refused");
    assert_eq!(refused.body, "Op");
    assert!(refused.detail.contains("the analog function terms reads the array pin mem"), "{}", refused.detail);
}
