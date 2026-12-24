//! Scope: the ABI layout of an IR aggregate type (spec §2, ABI §4.2, ABI §10): the leaves a composite pin lists, the equality of two pins of one
//! net, a one-variant enum's payload-only layout and the zero levels of an empty struct. Each
//! expected offset is the byte offset §2's table gives: the parts' value bytes one after another,
//! the first lowest, and nothing else (ABI §4.2).

use piperine_abi::raw::ShapeLayout;
use piperine_abi::raw::leaf;
use piperine_ir::{
    AggregateData, BodySpec, TypeConstant, Derives, Expression, TypeFieldsForm, BuildFunctionSpec, InstanceSpec, Ir, IrBuilder, Local, IrOrigin, IrReal, ReprForm, TypeData, IrTypeId, ModelTypeKind, ValueType, TypeVariantData,
};
use piperine_plan::{CompositeLayout, PinLayout};

/// The types of the fixture's arena.
struct Types {
    pair: IrTypeId,
    tagged_type: IrTypeId,
    marker: IrTypeId,
    single: IrTypeId,
}

impl Types {
    fn origin() -> IrOrigin {
        IrOrigin { file: "composite.msl".into(), line: 1, column: 1 }
    }

    fn derives() -> Derives {
        Derives { clone: true, copy: true, partial_eq: true, repr: true, ..Derives::default() }
    }

    /// `struct Pair { a: f64, b: bool }`, `enum Tx { Idle = 0, Data { n: u3 } = 1, Stop = 2 }`
    /// with a 2-level tag, `struct Marker`, and `enum Only { One { n: u8 } }`.
    fn add(b: &mut IrBuilder) -> Types {
        let pair = b.type_data(TypeData {
            name: "Pair".into(),
            path: "m::Pair".into(),
            origin: Types::origin(),
            kind: ModelTypeKind::Struct { form: TypeFieldsForm::Named, fields: vec![("a".into(), ValueType::F64), ("b".into(), ValueType::Bool)] },
            derives: Types::derives(),
            instance: None,
            repr: Default::default(),
        });
        let variant = |name: &str, discriminant, form, fields: Vec<(String, ValueType)>| TypeVariantData { name: name.into(), discriminant, form, fields };
        let tagged_type = b.type_data(TypeData {
            name: "Tx".into(),
            path: "m::Tx".into(),
            origin: Types::origin(),
            kind: ModelTypeKind::Enum {
                tag_levels: 2,
                variants: vec![
                    variant("Idle", 0, TypeFieldsForm::Unit, vec![]),
                    variant("Data", 1, TypeFieldsForm::Named, vec![("n".into(), ValueType::UnsignedInteger(3))]),
                    variant("Stop", 2, TypeFieldsForm::Unit, vec![]),
                ],
            },
            derives: Types::derives(),
            instance: None,
            repr: Default::default(),
        });
        let marker = b.type_data(TypeData { name: "Marker".into(), path: "m::Marker".into(), origin: Types::origin(), kind: ModelTypeKind::Struct { form: TypeFieldsForm::Unit, fields: vec![] }, derives: Types::derives(), instance: None, repr: Default::default() });
        let single = b.type_data(TypeData {
            name: "Only".into(),
            path: "m::Only".into(),
            origin: Types::origin(),
            kind: ModelTypeKind::Enum { tag_levels: 0, variants: vec![variant("One", 0, TypeFieldsForm::Named, vec![("n".into(), ValueType::UnsignedInteger(8))])] },
            derives: Types::derives(),
            instance: None,
            repr: Default::default(),
        });
        Types { pair, tagged_type, marker, single }
    }
}

/// A design holding only the arena of `Types`, under an empty top.
struct Design;

impl Design {
    /// The design and the arena's ids; `extra` adds more entries (constants) before `finish`.
    fn of(extra: impl FnOnce(&mut IrBuilder, &Types)) -> (Ir, Types) {
        let mut b = IrBuilder::new();
        let types = Types::add(&mut b);
        extra(&mut b, &types);
        let top_body = b.body(BodySpec {
            name: "Top".into(),
            origin: Types::origin(),
            params: vec![],
            nodes: vec![],
            branches: vec![],
            limits: vec![],
            stimuli: vec![],
            locals: vec![],
            analog: None,
            children: vec![],
        });
        let top = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body: top_body, parent: None, nodes: vec![], params: vec![], origin: Types::origin() });
        (b.finish(top), types)
    }
}

/// The leaves of a layout as `(name, leaf, offset)`.
struct Leaves;

impl Leaves {
    fn of(ir: &Ir, ty: &ValueType) -> (Vec<(String, u32, u32)>, u32) {
        let layout = CompositeLayout::of(ir, ty).expect("a layout");
        (layout.leaves().iter().map(|l| (l.name.clone(), l.leaf, l.offset)).collect(), layout.width())
    }

    fn named(rows: &[(&str, u32, u32)]) -> Vec<(String, u32, u32)> {
        rows.iter().map(|(n, l, o)| (n.to_string(), *l, *o)).collect()
    }
}

/// The derived two-variant enum `enum Maybe { None, Some(payload) }`, the shape `std` declares `Option<T>` as.
pub(super) struct DerivedOption;

impl DerivedOption {
    /// The arena entry of `enum Maybe<name> { None = 0, Some(payload) = 1 }` with the two tag levels the derive gives it.
    pub(super) fn add(b: &mut IrBuilder, name: &str, payload: ValueType) -> IrTypeId {
        let variants = vec![
            TypeVariantData { name: "None".into(), discriminant: 0, form: TypeFieldsForm::Unit, fields: vec![] },
            TypeVariantData { name: "Some".into(), discriminant: 1, form: TypeFieldsForm::Tuple, fields: vec![("0".into(), payload)] },
        ];
        b.type_data(TypeData {
            name: name.into(),
            path: format!("m::{name}"),
            origin: Types::origin(),
            kind: ModelTypeKind::Enum { tag_levels: 2, variants },
            derives: Types::derives(),
            instance: None,
            repr: Default::default(),
        })
    }

}

#[test]
fn name13_ac2_lay_option_t_out_derived_enum_rule() {
    // NAME-13 AC 2, §2, H.4: `Option<T>` is the enum `std` declares, `enum Option<T> { None, Some(T) }`, laid out by the rule of every
    // derived enum: its one tag byte first, then the payload of `Some` from offset 1, for a scalar, a narrow integer, a tuple, a
    // struct and an option of one; the width is the tag's byte and the payload's
    let mut options = Vec::new();
    let (ir, _) = Design::of(|b, types| {
        let nested = ValueType::Enum(DerivedOption::add(b, "Option_bool", ValueType::Bool));
        let payloads = [ValueType::F64, ValueType::UnsignedInteger(3), ValueType::Tuple(vec![ValueType::F64, ValueType::Bool]), ValueType::Struct(types.pair), nested];
        for (k, payload) in payloads.into_iter().enumerate() {
            options.push((payload.clone(), DerivedOption::add(b, &format!("Option{k}"), payload)));
        }
    });
    for (payload, enumeration) in options {
        let (leaves, width) = Leaves::of(&ir, &ValueType::Enum(enumeration));
        let (tag, rest) = leaves.split_first().expect("a tag leaf");
        assert_eq!(*tag, ("tag".to_string(), leaf::U8, 0), "Option<{payload:?}>: the tag byte first");
        assert_eq!(rest.first().map(|leaf| leaf.2), Some(1), "Option<{payload:?}>: the payload of `Some` starts after the tag");
        assert!(rest.iter().all(|leaf| leaf.0.starts_with("Some.")), "Option<{payload:?}>: every other leaf is of `Some`: {rest:?}");
        let payload_width = width - 1;
        assert!(rest.iter().all(|leaf| leaf.2 < 1 + payload_width), "Option<{payload:?}>: the payload fills the bytes after the tag");
    }
    // `Option<f64>`: the tag at 0 and the real at 1, nine bytes, as every derived enum of one `f64` field is
    let (ir, option) = {
        let mut id = None;
        let (ir, _) = Design::of(|b, _| id = Some(DerivedOption::add(b, "Option_f64", ValueType::F64)));
        (ir, ValueType::Enum(id.expect("the entry")))
    };
    assert_eq!(Leaves::of(&ir, &option), (Leaves::named(&[("tag", leaf::U8, 0), ("Some.0", leaf::F64, 1)]), 9));
}

#[test]
fn composite_layouts_list_their_leaves() {
    // §2: a struct's fields first-lowest, nested fields dotted, a tuple's items numbered, an
    // array's elements indexed, an enum's tag then the widest payload (CV-17 AC 1); an `Option` is such an enum
    // (`name13_ac2_lay_option_t_out_derived_enum_rule`)
    let (ir, t) = Design::of(|_, _| {});
    let pair = ValueType::Struct(t.pair);
    assert_eq!(Leaves::of(&ir, &pair), (Leaves::named(&[("a", leaf::F64, 0), ("b", leaf::BOOL, 8)]), 9), "struct Pair: a at 0, b at 8, nine bytes");
    let nested = ValueType::Tuple(vec![ValueType::UnsignedInteger(12), pair.clone()]);
    assert_eq!(
        Leaves::of(&ir, &nested),
        (Leaves::named(&[("0", leaf::U16, 0), ("1.a", leaf::F64, 2), ("1.b", leaf::BOOL, 10)]), 11),
        "a tuple's item 1 is the nested struct"
    );
    let array = ValueType::Array(Box::new(ValueType::Integer(16)), 3);
    assert_eq!(Leaves::of(&ir, &array), (Leaves::named(&[("[0]", leaf::I16, 0), ("[1]", leaf::I16, 2), ("[2]", leaf::I16, 4)]), 6), "an array has one field per element");
    let tx = ValueType::Enum(t.tagged_type);
    assert_eq!(
        Leaves::of(&ir, &tx),
        (Leaves::named(&[("tag", leaf::U8, 0), ("Data.n", leaf::U8, 1)]), 2),
        "a payload enum is the tag, then the widest payload (Data's u3)"
    );
    let layout = CompositeLayout::of(&ir, &pair).expect("a layout");
    assert_eq!(layout.width(), 9);
    assert!(layout.abi_fields().iter().all(|f| f.count == 1), "every leaf is one scalar");
}

#[test]
fn two_pins_of_a_composite_net_have_equal_layouts() {
    // ABI §10: the layout is a function of the type alone, so the pin of an `out` port and the
    // pin of the `in` port it meets are equal, whatever their names (CV-20 AC 3)
    let (ir, t) = Design::of(|_, _| {});
    let ty = ValueType::Struct(t.pair);
    let (a, b) = (PinLayout::in_ir(&ir, &ty).expect("a layout"), PinLayout::in_ir(&ir, &ty).expect("a layout"));
    let (fa, fb) = (a.fields(), b.fields());
    assert!(ShapeLayout::equals(&a.layout(&fa), &b.layout(&fb)), "equal layouts for one type");
    let other = PinLayout::in_ir(&ir, &ValueType::Tuple(vec![ValueType::F64, ValueType::Bool])).expect("a layout");
    let other_fields = other.fields();
    assert!(ShapeLayout::equals(&a.layout(&fa), &other.layout(&other_fields)), "names do not count: a struct and a tuple of the same leaves are equal");
}

#[test]
fn a_one_variant_enum_lays_out_its_payload_only() {
    // §2 rule 5: one variant needs no tag, so the layout is the payload
    let (ir, t) = Design::of(|_, _| {});
    assert_eq!(Leaves::of(&ir, &ValueType::Enum(t.single)), (Leaves::named(&[("One.n", leaf::U8, 0)]), 1), "no `tag` leaf");
}

#[test]
fn an_empty_struct_is_carried_with_zero_levels() {
    // CV-17 edge: an empty struct and `()` hold no value byte: no leaf, no byte
    let (ir, t) = Design::of(|_, _| {});
    for ty in [ValueType::Struct(t.marker), ValueType::Tuple(vec![])] {
        let layout = CompositeLayout::of(&ir, &ty).expect("a layout");
        assert_eq!((layout.leaves().len(), layout.width()), (0, 0), "{ty}: no leaf, no byte");
    }
}

#[test]
fn a_constant_is_the_bytes_the_layout_names() {
    // the bytes of a default (ABI §4.2): the value bytes at the leaves' offsets, an enum's
    // unused payload zero
    let (ir, t, pair_value, data_value) = {
        let mut ids = None;
        let (ir, t) = Design::of(|b, t| {
            let pair = b.aggregate(AggregateData { value_type: ValueType::Struct(t.pair), variant: None, parts: vec![TypeConstant::Real(IrReal::new(1.5)), TypeConstant::Bool(true)] });
            let data = b.aggregate(AggregateData { value_type: ValueType::Enum(t.tagged_type), variant: Some(1), parts: vec![TypeConstant::Integer(5)] });
            ids = Some((pair, data));
        });
        let (pair, data) = ids.expect("ids");
        (ir, t, TypeConstant::Aggregate(pair), TypeConstant::Aggregate(data))
    };
    let mut expected = 1.5f64.to_le_bytes().to_vec();
    expected.push(1);
    assert_eq!(CompositeLayout::bytes(&ir, &ValueType::Struct(t.pair), pair_value), Some(expected));
    assert_eq!(CompositeLayout::bytes(&ir, &ValueType::Enum(t.tagged_type), data_value), Some(vec![1, 5]), "tag 1 (Data), n = 5");
    assert_eq!(CompositeLayout::bytes(&ir, &ValueType::Enum(t.tagged_type), pair_value), None, "a struct constant is no enum value");
}

/// Types whose `Repr` the author wrote: the layout reads the declared width, never the functions.
struct Written;

impl Written {
    /// `enum OneHot` of four unit variants with `impl Repr` of `width` levels, and
    /// `struct Cell { h: OneHot, n: bool }`; the ids of the two.
    fn design(width: u32) -> (Ir, IrTypeId, IrTypeId) {
        let ids = std::cell::Cell::new((IrTypeId(0), IrTypeId(0)));
        let (ir, _) = Design::of(|b, _| {
            let variants = (0..4).map(|n| TypeVariantData { name: format!("S{n}"), discriminant: n, form: TypeFieldsForm::Unit, fields: vec![] }).collect();
            let one_hot = b.type_data(TypeData {
                name: "OneHot".into(),
                path: "OneHot".into(),
                origin: Types::origin(),
                kind: ModelTypeKind::Enum { tag_levels: 2, variants },
                derives: Types::derives(),
                instance: None,
                repr: ReprForm::Derived,
            });
            let levels = ValueType::Array(Box::new(ValueType::Bool), u64::from(width));
            let body = b.expression(Expression::Bool(false), ValueType::Bool, Types::origin());
            let (x, l) = (Local { name: "x".into(), value_type: ValueType::Enum(one_hot), mutable: false }, Local { name: "l".into(), value_type: levels.clone(), mutable: false });
            let encode = b.function(BuildFunctionSpec { name: "OneHot::encode".into(), origin: Types::origin(), params: vec![x.clone()], return_type: levels.clone(), locals: vec![x], body });
            let decoded = DerivedOption::add(b, "Option_OneHot", ValueType::Enum(one_hot));
            let decode = b.function(BuildFunctionSpec { name: "OneHot::decode".into(), origin: Types::origin(), params: vec![l.clone()], return_type: ValueType::Enum(decoded), locals: vec![l], body });
            b.set_repr(one_hot, ReprForm::HandWritten { width, encode, decode, present: 1 });
            let fields = vec![("h".to_string(), ValueType::Enum(one_hot)), ("n".to_string(), ValueType::Bool)];
            let cell = b.type_data(TypeData { name: "Cell".into(), path: "Cell".into(), origin: Types::origin(), kind: ModelTypeKind::Struct { form: TypeFieldsForm::Named, fields }, derives: Types::derives(), instance: None, repr: ReprForm::Derived });
            ids.set((one_hot, cell));
        });
        let (one_hot, cell) = ids.get();
        (ir, one_hot, cell)
    }
}

#[test]
fn a_hand_written_repr_is_one_leaf_of_its_width() {
    // §2: the encoding is the type's, so a one-hot enum of four variants over 4 levels is one leaf
    // of the narrowest unsigned integer that holds 4 levels, not a tag; 12 levels need two bytes;
    // as a field it sits among the fields of its struct; two pins of one net get equal layouts
    let (ir, one_hot, cell) = Written::design(4);
    assert_eq!(Leaves::of(&ir, &ValueType::Enum(one_hot)), (Leaves::named(&[("", leaf::U8, 0)]), 1), "4 levels: one u8 leaf, the value itself");
    assert_eq!(Leaves::of(&ir, &ValueType::Struct(cell)), (Leaves::named(&[("h", leaf::U8, 0), ("n", leaf::BOOL, 1)]), 2), "a field of a struct");
    let (wide, wide_type, _) = Written::design(12);
    assert_eq!(Leaves::of(&wide, &ValueType::Enum(wide_type)), (Leaves::named(&[("", leaf::U16, 0)]), 2), "12 levels: a u16 leaf");
    let (huge, huge_type, _) = Written::design(65);
    assert!(CompositeLayout::of(&huge, &ValueType::Enum(huge_type)).is_none(), "the ABI's leaves end at 64 bits");
    // a constant of such a type is its levels word (the elaborator ran `encode`): bit `k` is level `k`
    assert_eq!(CompositeLayout::bytes(&ir, &ValueType::Enum(one_hot), TypeConstant::Integer(0b0100)), Some(vec![4]), "the levels word is the value");
    assert_eq!(CompositeLayout::bytes(&ir, &ValueType::Enum(one_hot), TypeConstant::Integer(16)), None, "a word over the 4 levels is no value");
    let ty = ValueType::Enum(one_hot);
    let (a, b) = (PinLayout::in_ir(&ir, &ty).expect("a layout"), PinLayout::in_ir(&ir, &ty).expect("a layout"));
    let (fa, fb) = (a.fields(), b.fields());
    assert!(ShapeLayout::equals(&a.layout(&fa), &b.layout(&fb)), "equal layouts for one hand-written type");
}

#[test]
fn an_enum_without_repr_lays_each_variant_at_its_own_offsets() {
    // ABI §1.7: `enum R { A { n: u8 }, B { x: f64 }, C }` without `Repr` is the tag at the value's own path (empty at the top), then
    // `A.n` at 1 and `B.x` at 2, each at an offset of its own: 1 + 1 + 8 bytes. With `Repr` the two payloads would overlap at 1
    let added = std::cell::Cell::new(None);
    let (ir, _) = Design::of(|b, _| {
        let variant = |name: &str, discriminant, fields: Vec<(String, ValueType)>| TypeVariantData { name: name.into(), discriminant, form: TypeFieldsForm::Named, fields };
        added.set(Some(b.type_data(TypeData {
            name: "R".into(),
            path: "m::R".into(),
            origin: Types::origin(),
            kind: ModelTypeKind::Enum {
                tag_levels: 2,
                variants: vec![variant("A", 0, vec![("n".into(), ValueType::UnsignedInteger(8))]), variant("B", 1, vec![("x".into(), ValueType::F64)]), variant("C", 2, vec![])],
            },
            derives: Derives { repr: false, ..Types::derives() },
            instance: None,
            repr: Default::default(),
        })));
    });
    let ty = ValueType::Enum(added.get().expect("the enum was added"));
    assert_eq!(Leaves::of(&ir, &ty), (Leaves::named(&[("", leaf::U8, 0), ("A.n", leaf::U8, 1), ("B.x", leaf::F64, 2)]), 10));
}

/// Enums over the arena of `Types`, and the constants of their variants.
struct WideTags;

impl WideTags {
    /// A design of one enum of `variants` under `tag_levels` levels, with the derived `Repr` or without one, and its type.
    fn design(tag_levels: u32, repr: bool, variants: Vec<TypeVariantData>, constants: &[(u32, Vec<TypeConstant>)]) -> (Ir, ValueType, Vec<TypeConstant>) {
        let mut added = None;
        let (ir, _) = Design::of(|b, _| {
            let id = b.type_data(TypeData {
                name: "R".into(),
                path: "m::R".into(),
                origin: Types::origin(),
                kind: ModelTypeKind::Enum { tag_levels, variants },
                derives: Derives { repr, ..Types::derives() },
                instance: None,
                repr: Default::default(),
            });
            let ty = ValueType::Enum(id);
            let values = constants.iter().map(|(variant, parts)| TypeConstant::Aggregate(b.aggregate(AggregateData { value_type: ty.clone(), variant: Some(*variant), parts: parts.clone() })));
            added = Some((ty.clone(), values.collect()));
        });
        let (ty, values) = added.expect("the enum was added");
        (ir, ty, values)
    }

    /// A variant with the discriminant `discriminant` and the fields `fields`.
    fn variant(name: &str, discriminant: i128, fields: &[(&str, ValueType)]) -> TypeVariantData {
        TypeVariantData { name: name.into(), discriminant, form: TypeFieldsForm::Named, fields: fields.iter().map(|(field, ty)| (field.to_string(), ty.clone())).collect() }
    }
}

#[test]
fn a_tag_of_more_than_64_levels_is_two_words_with_the_low_one_first() {
    // ABI §1.7: a tag of `#[repr(u100)]` is one field of leaf `U64` and `count` 2, the low word first, which holds the low 100 bits of the
    // discriminant; with `Repr` it is named `tag`, without it stands at the value's own path. Of 2⁷⁰ + 5 the low word is 5 and
    // the high one 2⁶; of −1 the low word is all ones and the high one has the 36 bits left
    for (repr, name) in [(true, "tag"), (false, "")] {
        let variants = vec![WideTags::variant("Low", -1, &[]), WideTags::variant("High", (1 << 70) + 5, &[("n", ValueType::UnsignedInteger(8))])];
        let (ir, ty, values) = WideTags::design(100, repr, variants, &[(0, vec![]), (1, vec![TypeConstant::Integer(7)])]);
        assert_eq!(Leaves::of(&ir, &ty), (Leaves::named(&[(name, leaf::U64, 0), ("High.n", leaf::U8, 16)]), 17), "Repr: {repr}");
        let layout = CompositeLayout::of(&ir, &ty).expect("a layout");
        assert_eq!(layout.abi_fields().iter().map(|field| field.count).collect::<Vec<_>>(), [2, 1], "the words of the tag and the byte of `n`");
        let bytes = |low: u64, high: u64, n: u8| [&low.to_le_bytes()[..], &high.to_le_bytes()[..], &[n]].concat();
        assert_eq!(CompositeLayout::bytes(&ir, &ty, values[1]), Some(bytes(5, 1 << 6, 7)), "the low word comes first");
        assert_eq!(CompositeLayout::bytes(&ir, &ty, values[0]), Some(bytes(u64::MAX, (1 << 36) - 1, 0)), "the low 100 bits of −1");
    }
}

#[test]
fn the_leaves_of_the_variants_a_value_does_not_hold_are_zero() {
    // ABI §1.7: `enum R { A { n: u8 }, B { x: f64 }, C }` without `Repr`: the tag at 0, `A.n` at 1, `B.x` at 2
    let variants = vec![WideTags::variant("A", 0, &[("n", ValueType::UnsignedInteger(8))]), WideTags::variant("B", 1, &[("x", ValueType::F64)]), WideTags::variant("C", 2, &[])];
    let constants = [(0, vec![TypeConstant::Integer(7)]), (1, vec![TypeConstant::Real(IrReal::new(1.5))]), (2, vec![])];
    let (ir, ty, values) = WideTags::design(2, false, variants, &constants);
    let bytes = |tag: u8, n: u8, x: f64| Some([&[tag, n][..], &x.to_le_bytes()[..]].concat());
    assert_eq!(CompositeLayout::bytes(&ir, &ty, values[0]), bytes(0, 7, 0.0), "`A` leaves `B.x` zero");
    assert_eq!(CompositeLayout::bytes(&ir, &ty, values[1]), bytes(1, 0, 1.5), "`B` leaves `A.n` zero");
    assert_eq!(CompositeLayout::bytes(&ir, &ty, values[2]), bytes(2, 0, 0.0), "a variant with no payload has the tag alone");
}
