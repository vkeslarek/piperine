//! The layouts and bytes of the number widths in the plan (ABI §4.2, ABI §10): `f32` is the `F32` leaf, `f16` one `U16`, `f128` one `U64` field of
//! `count` 2 and an integer of `N > 64` bits one `U64` field of `count` `ceil(N/64)`, low limb
//! first, alone, in a struct, in an array and in a record field. The oracle is the spec's §2 table
//! (the IEEE 754 bit pattern; two's complement) written out by hand in each expectation.

use piperine_abi::raw::{RawDiscretePin, RawShape, ShapeLayout, leaf};
use piperine_ir::{AggregateData, BodyId, BodySpec, Carrier, CarrierRole, TypeConstant, Derives, TypeFieldsForm, InstanceSpec, Ir, IrBuilder, IrNetId, BuildNetSpec, IrOrigin, TypeData, ModelTypeKind, ValueType, WideData};
use piperine_plan::{BodyPlan, CarrierLayout, CompositeLayout, NumberLayout, PinLayout};

/// The designs of the number-width tests: a body `Num` with carriers, placed once, and the `Pair` struct it may hold.
pub(crate) struct NumberDesign;

impl NumberDesign {
    fn origin(line: u32) -> IrOrigin {
        IrOrigin { file: "numbers.msl".into(), line, column: 5 }
    }

    /// The body `Num` with no carrier yet.
    fn spec() -> BodySpec {
        BodySpec { name: "Num".into(), origin: NumberDesign::origin(1), params: vec![], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] }
    }

    fn carrier(name: &str, ty: ValueType, init: Option<TypeConstant>, count: Option<u64>, line: u32) -> Carrier {
        Carrier { name: name.into(), value_type: ty, role: CarrierRole::Signal, initial_value: init, origin: NumberDesign::origin(line), count }
    }

    /// The checked design placing `body` once, a net per carrier.
    fn design(mut b: IrBuilder, body: BodyId, carriers: &[(&str, ValueType)]) -> Ir {
        let top = b.next_instance_id();
        let nets: Vec<IrNetId> = carriers
            .iter()
            .map(|(name, ty)| b.net(BuildNetSpec { path: format!("Num.{name}"), value_type: ty.clone(), declared_by: top, initial_value: None, origin: NumberDesign::origin(2) }))
            .collect();
        let id = b.instance(InstanceSpec { path: "Num".into(), name: "Num".into(), body, parent: None, nodes: vec![], params: vec![], origin: NumberDesign::origin(1) });
        b.bind_nets(id, nets).unwrap();
        let ir = b.finish(id);
        assert_eq!(ir.check(), vec![], "the fixture passes check()");
        ir
    }

    /// A checked design of one body with no carrier.
    pub(crate) fn empty() -> Ir {
        let mut b = IrBuilder::new();
        let body = b.body(NumberDesign::spec());
        NumberDesign::design(b, body, &[])
    }

    /// `(f128, u100)` as a source struct `Pair`.
    fn pair(b: &mut IrBuilder) -> ValueType {
        let id = b.type_data(TypeData {
            name: "Pair".into(),
            path: "m::Pair".into(),
            origin: NumberDesign::origin(3),
            kind: ModelTypeKind::Struct { form: TypeFieldsForm::Named, fields: vec![("x".into(), ValueType::F128), ("n".into(), ValueType::UnsignedInteger(100))] },
            derives: Derives::default(),
            instance: None,
            repr: Default::default(),
        });
        ValueType::Struct(id)
    }
}

/// A pin of a shape by name, and the fields of its layout.
struct PinReading;

impl PinReading {
    /// A discrete pin of `shape` by name: a carrier is a discrete pin.
    fn pin<'a, 's>(shape: &'a RawShape<'s>, name: &str) -> &'a RawDiscretePin<'s> {
        shape.discrete_pins.iter().find(|p| p.name.as_str() == name).unwrap_or_else(|| panic!("no discrete pin `{name}`"))
    }

    /// The fields of a layout as `(leaf, offset, count)`.
    fn fields(layout: &ShapeLayout<'_>) -> Vec<(u32, u32, u32)> {
        layout.fields.iter().map(|f| (f.leaf, f.offset, f.count)).collect()
    }
}

#[test]
fn each_new_scalar_has_its_leaf_count_and_bytes() {
    // §2 table, ABI §4.2: alone, a scalar is the leaf, its count, its size and its bytes
    let f32_layout = CarrierLayout::of(&ValueType::F32).expect("an f32 pin");
    assert_eq!((f32_layout.size, f32_layout.align, PinReading::fields(f32_layout)), (4, 4, vec![(leaf::F32, 0, 1)]));
    let f16_layout = CarrierLayout::of(&ValueType::F16).expect("an f16 pin");
    assert_eq!((f16_layout.size, f16_layout.align, PinReading::fields(f16_layout)), (2, 2, vec![(leaf::U16, 0, 1)]));
    let f128_layout = CarrierLayout::of(&ValueType::F128).expect("an f128 pin");
    assert_eq!((f128_layout.size, f128_layout.align, PinReading::fields(f128_layout)), (16, 8, vec![(leaf::U64, 0, 2)]));
    assert_eq!(CarrierLayout::of(&ValueType::UnsignedInteger(200)).map(|l| l.size), None, "a wide integer's layout depends on its width: it is a composite leaf");

    // the bit patterns of 1.5 in each format, little-endian
    assert_eq!(CarrierLayout::bytes(&ValueType::F32, TypeConstant::FloatBits(0x3fc0_0000)), Some(vec![0x00, 0x00, 0xc0, 0x3f]));
    assert_eq!(CarrierLayout::bytes(&ValueType::F16, TypeConstant::FloatBits(0x3e00)), Some(vec![0x00, 0x3e]));
    assert_eq!(CarrierLayout::bytes(&ValueType::F128, TypeConstant::FloatBits(0x3fff_8000_0000_0000_0000_0000_0000_0000)), Some({
        let mut bytes = vec![0u8; 16];
        bytes[14] = 0xff;
        bytes[15] = 0x3f;
        bytes[13] = 0x80;
        bytes
    }));
    assert_eq!(CarrierLayout::bytes(&ValueType::F16, TypeConstant::FloatBits(0x1_0000)), None, "a bit past the width is no f16");
    assert_eq!(CarrierLayout::bytes(&ValueType::F32, TypeConstant::Real(1.5f64.into())), None, "an f64 constant is no f32");

    // a wide integer: one U64 field of ceil(N/64) elements, low limb first
    let ir = NumberDesign::empty();
    for (width, count) in [(65u32, 2u32), (128, 2), (129, 3), (200, 4), (4096, 64)] {
        let layout = CompositeLayout::of(&ir, &ValueType::UnsignedInteger(width)).expect("a wide integer");
        assert_eq!((layout.width(), layout.leaves().len()), (count * 8, 1), "u{width}");
        let fields = layout.abi_fields();
        assert_eq!((fields[0].leaf, fields[0].offset, fields[0].count), (leaf::U64, 0, count), "u{width}");
        assert_eq!(NumberLayout::field_of(&ValueType::Integer(width)), Some((leaf::U64, count, count * 8)));
    }
    assert_eq!(NumberLayout::field_of(&ValueType::UnsignedInteger(64)), None, "64 bits and below keep today's layouts");
}

#[test]
fn a_new_scalar_inside_a_composite_is_one_leaf_with_its_count() {
    let mut b = IrBuilder::new();
    let pair = NumberDesign::pair(&mut b);
    let body = b.body(NumberDesign::spec());
    // `signal wide: u200 = 0x1_0000_0000_0000_0003;` (limbs 3, 1, 0, 0)
    let wide_value = b.wide(WideData { limbs: vec![3, 1, 0, 0] });
    b.carrier(body, NumberDesign::carrier("wide", ValueType::UnsignedInteger(200), Some(TypeConstant::Wide(wide_value)), None, 2)).expect("a body this builder handed out");
    // `signal minus: i70 = -1;` (two limbs of ones)
    let minus_one = b.wide(WideData { limbs: vec![u64::MAX, u64::MAX] });
    b.carrier(body, NumberDesign::carrier("minus", ValueType::Integer(70), Some(TypeConstant::Wide(minus_one)), None, 3)).expect("a body this builder handed out");
    b.carrier(body, NumberDesign::carrier("single", ValueType::F32, Some(TypeConstant::FloatBits(0x3f80_0000)), None, 4)).expect("a body this builder handed out");
    b.carrier(body, NumberDesign::carrier("half", ValueType::F16, None, None, 5)).expect("a body this builder handed out");
    b.carrier(body, NumberDesign::carrier("quad", ValueType::F128, Some(TypeConstant::FloatBits(1)), None, 6)).expect("a body this builder handed out");
    let pair_value = {
        let wide = b.wide(WideData { limbs: vec![9, 0] });
        b.aggregate(AggregateData { value_type: pair.clone(), variant: None, parts: vec![TypeConstant::FloatBits(0x3fff_0000_0000_0000_0000_0000_0000_0000), TypeConstant::Wide(wide)] })
    };
    b.carrier(body, NumberDesign::carrier("pair", pair.clone(), Some(TypeConstant::Aggregate(pair_value)), None, 7)).expect("a body this builder handed out");
    b.carrier(body, NumberDesign::carrier("row", ValueType::F128, None, Some(3), 8)).expect("a body this builder handed out");
    let triple = ValueType::Array(Box::new(ValueType::F16), 3);
    b.carrier(body, NumberDesign::carrier("halves", triple.clone(), None, None, 9)).expect("a body this builder handed out");
    let ir = NumberDesign::design(
        b,
        body,
        &[("wide", ValueType::UnsignedInteger(200)), ("minus", ValueType::Integer(70)), ("single", ValueType::F32), ("half", ValueType::F16), ("quad", ValueType::F128), ("pair", pair.clone()), ("row", ValueType::F128), ("halves", triple)],
    );
    let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
    let shape = plan.shape();
    assert_eq!(piperine_abi::validate::Validator::check(shape), Ok(()), "a U64 field of count > 1 and an f32 pin validate (ABI §4.2)");

    let wide = PinReading::pin(shape, "wide");
    assert_eq!((wide.layout.size, PinReading::fields(&wide.layout)), (32, vec![(leaf::U64, 0, 4)]), "a discrete pin");
    let mut expected = vec![0u8; 32];
    expected[0] = 3;
    expected[8] = 1;
    assert_eq!(wide.initial_value.as_slice(), expected.as_slice(), "u200 held as four limbs, low limb first");
    let minus = PinReading::pin(shape, "minus");
    assert_eq!((minus.layout.size, PinReading::fields(&minus.layout)), (16, vec![(leaf::U64, 0, 2)]));
    assert_eq!(minus.initial_value.as_slice(), [0xff; 16].as_slice(), "i70 of -1 is sign-extended to the limb boundary");
    assert_eq!(PinReading::fields(&PinReading::pin(shape, "single").layout), vec![(leaf::F32, 0, 1)]);
    assert_eq!(PinReading::pin(shape, "single").initial_value.as_slice(), [0, 0, 0x80, 0x3f].as_slice());
    assert_eq!(PinReading::fields(&PinReading::pin(shape, "half").layout), vec![(leaf::U16, 0, 1)]);
    let quad = PinReading::pin(shape, "quad");
    assert_eq!((quad.layout.size, quad.layout.align, PinReading::fields(&quad.layout)), (16, 8, vec![(leaf::U64, 0, 2)]));
    assert_eq!(quad.initial_value.as_slice()[0], 1);

    // a struct is one leaf per field, each with its own count: `Pair { x: f128, n: u100 }`
    let pair_pin = PinReading::pin(shape, "pair");
    assert_eq!((pair_pin.layout.size, pair_pin.layout.align), (32, 1), "a composite is unaligned bytes");
    assert_eq!(PinReading::fields(&pair_pin.layout), vec![(leaf::U64, 0, 2), (leaf::U64, 16, 2)]);
    let names: Vec<&str> = pair_pin.layout.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["x", "n"]);
    assert_eq!(pair_pin.initial_value.as_slice()[14..16], [0xff, 0x3f], "x is 1.0 in binary128: the top two bytes of the sixteen");
    assert_eq!(pair_pin.initial_value.as_slice()[16], 9, "n is the value 9 in its limbs");

    // an array of an f128 carrier is an array pin of elements of one layout; an array value is one leaf per element
    let row = PinReading::pin(shape, "row");
    assert_eq!((row.element_count, row.layout.size, PinReading::fields(&row.layout)), (3, 16, vec![(leaf::U64, 0, 2)]));
    let halves = PinReading::pin(shape, "halves");
    assert_eq!(PinReading::fields(&halves.layout), vec![(leaf::U16, 0, 1), (leaf::U16, 2, 1), (leaf::U16, 4, 1)]);

    // P4: the layout is a function of the IR type alone, so two pins of one type are equal
    let (first, second) = (PinLayout::in_ir(&ir, &ValueType::UnsignedInteger(200)).expect("u200"), PinLayout::in_ir(&ir, &ValueType::UnsignedInteger(200)).expect("u200"));
    assert_eq!(first.size(), 32);
    assert!(piperine_abi::raw::ShapeLayout::equals(&first.layout(&first.fields()), &second.layout(&second.fields())));
}

#[test]
fn a_record_field_of_a_new_scalar_is_laid_out_after_its_alignment() {
    // a stream's record pin lays each field at the next offset its alignment allows: a `bool`, then an f128
    // (align 8) at byte 8, then an f16 at byte 24
    use piperine_ir::{Stream, StreamField};
    let stream = Stream {
        name: "samples".into(),
        operator: None,
        fields: vec![
            StreamField { name: "valid".into(), value_type: ValueType::Bool },
            StreamField { name: "value".into(), value_type: ValueType::F128 },
            StreamField { name: "tag".into(), value_type: ValueType::F16 },
        ],
    };
    let layout = piperine_plan::RecordLayout::of(&stream).expect("a record of numbers");
    assert_eq!(layout.fields.iter().map(|(offset, _)| *offset).collect::<Vec<_>>(), vec![0, 8, 24]);
    assert_eq!((layout.size, layout.align), (32, 8));
}
