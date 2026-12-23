//! Scope: the aggregate forms of the IR: the type arena of source
//! structs and enums (`ValueType::{Tuple, Array, Struct, Enum, Option}`, `TypeData`), what
//! `Ir::check` demands of it (§1.3.7, §1.3.8, §2 rule 5, H.8), and how it prints. Each form is
//! built by hand, checked (valid and refused) and printed.

use piperine_ir_fixtures::devices::ExpressionBuilder;
use piperine_ir_fixtures::digital;
use crate::shape;

use digital::ValueAliases;
use piperine_ir::{AggregateData, AggregateId, BinaryOp, TypeConstant, Derives, Expression, ExpressionId, TypeFieldsForm, FunctionId, BuildFunctionSpec, Ir, IrBuilder, Local, IrOrigin, BodyParam, Place, Projection, IrReal, Statement, StatementId, TypeData, IrTypeId, ModelTypeKind, ValueType, TypeVariantData};
use shape::{Entries, FILE, Shape, Written};

/// The builders of the type arena's entries.
struct Types;

impl Types {
    fn origin(line: u32) -> IrOrigin {
        IrOrigin { file: FILE.into(), line, column: 1 }
    }

    /// `struct <name> { <fields> }` at line `line`, deriving `derives`.
    fn named(b: &mut IrBuilder, name: &str, line: u32, fields: &[(&str, ValueType)], derives: Derives) -> IrTypeId {
        let fields = fields.iter().map(|(n, value_type)| (n.to_string(), value_type.clone())).collect();
        b.type_data(TypeData { name: name.into(), path: format!("m::{name}"), origin: Types::origin(line), kind: ModelTypeKind::Struct { form: TypeFieldsForm::Named, fields }, derives, instance: None, repr: Default::default() })
    }

    /// `enum <name> { Idle = 0, Data { n: u3 } = 1, Stop = 2 }` with a `tag_levels`-level tag.
    fn tagged_type(b: &mut IrBuilder, tag_levels: u32, discriminants: [i128; 3]) -> IrTypeId {
        let variant = |name: &str, discriminant, form, fields: Vec<(String, ValueType)>| TypeVariantData { name: name.into(), discriminant, form, fields };
        let variants = vec![
            variant("Idle", discriminants[0], TypeFieldsForm::Unit, vec![]),
            variant("Data", discriminants[1], TypeFieldsForm::Named, vec![("n".into(), ValueType::UnsignedInteger(3))]),
            variant("Stop", discriminants[2], TypeFieldsForm::Unit, vec![]),
        ];
        b.type_data(TypeData { name: "Tx".into(), path: "m::Tx".into(), origin: Types::origin(20), kind: ModelTypeKind::Enum { tag_levels, variants }, derives: Derives { clone: true, copy: true, repr: true, ..Derives::default() }, instance: None, repr: Default::default() })
    }

    fn copyable() -> Derives {
        Derives { clone: true, copy: true, partial_eq: true, partial_ord: true, default: true, ..Derives::default() }
    }

    /// A design whose type arena `write` fills and whose locals have the types it returns.
    fn ir(write: impl FnOnce(&mut IrBuilder) -> Vec<ValueType>) -> Ir {
        Shape::ir(|b| {
            let types = write(b);
            let locals: Vec<Local> = types.into_iter().enumerate().map(|(i, value_type)| Shape::local(&format!("v{i}"), value_type)).collect();
            let value = Shape::digital_expression_builder(b, 30).real(0.0);
            Written { locals, statements: vec![], value }
        })
    }
}

#[test]
fn the_type_arena_builds_checks_and_prints() {
    // §1.3.1 to §1.3.5: a struct with named fields, a tuple struct, a unit struct and an enum with
    // payloads, held by locals of every aggregate type; the printed arena names each shape.
    let ir = Types::ir(|b| {
        let pair = Types::named(b, "Pair", 3, &[("a", ValueType::F64), ("b", ValueType::Bool)], Types::copyable());
        let tuple_struct = b.type_data(TypeData {
            name: "Wrap".into(),
            path: "m::Wrap".into(),
            origin: Types::origin(5),
            kind: ModelTypeKind::Struct { form: TypeFieldsForm::Tuple, fields: vec![("0".into(), ValueType::UnsignedInteger(8)), ("1".into(), ValueType::Struct(pair))] },
            derives: Derives::default(),
            instance: None,
            repr: Default::default(),
        });
        let unit = b.type_data(TypeData { name: "Marker".into(), path: "m::Marker".into(), origin: Types::origin(7), kind: ModelTypeKind::Struct { form: TypeFieldsForm::Unit, fields: vec![] }, derives: Derives::default(), instance: None, repr: Default::default() });
        let tagged_type = Types::tagged_type(b, 2, [0, 1, 2]);
        vec![
            ValueType::Struct(pair),
            ValueType::Struct(tuple_struct),
            ValueType::Struct(unit),
            ValueType::Enum(tagged_type),
            ValueType::Tuple(vec![ValueType::UnsignedInteger(8), ValueType::Bool]),
            ValueType::Array(Box::new(ValueType::F64), 3),
            ValueType::Array(Box::new(ValueType::Tuple(vec![ValueType::Enum(tagged_type), ValueType::F64])), 4),
        ]
    });
    assert_eq!(ir.check(), vec![], "a well-formed arena checks");
    assert_eq!(ir.types().len(), 4);
    assert_eq!(ir.type_data(IrTypeId(0)).name, "Pair");
    let text = ir.to_string();
    for shape in [
        "type t0 = struct Pair { a: f64, b: bool }",
        "type t1 = struct Wrap(u8, t0)",
        "type t2 = struct Marker  path \"m::Marker\"",
        "type t3 = enum Tx [tag 2] { Idle = 0, Data { n: u3 } = 1, Stop = 2 }",
        "derive Clone, Copy, Repr",
        "local v4: (u8, bool)",
        "local v5: [f64; 3]",
        // T250 (C148): the IR has no `Option` type, `Option<T>` is an arena enum like `t3`; the nested array keeps its tuple
        "local v6: [(t3, f64); 4]",
    ] {
        assert!(text.contains(shape), "the printed IR holds `{shape}`:\n{text}");
    }
}

#[test]
fn a_type_that_contains_itself_is_refused() {
    // §1.3.8: directly, through an array and through another struct. (An `Option` is an arena enum since T250, C148: a
    // cycle through it is a cycle through an enum, held indirectly by R-4.)
    let direct = Types::ir(|b| {
        let node = b.type_data(TypeData { name: "Node".into(), path: "m::Node".into(), origin: Types::origin(3), kind: ModelTypeKind::Struct { form: TypeFieldsForm::Named, fields: vec![("next".into(), ValueType::Struct(IrTypeId(0)))] }, derives: Derives::default(), instance: None, repr: Default::default() });
        vec![ValueType::Struct(node)]
    });
    let broken = direct.check();
    assert_eq!(Entries::with(&broken, "contains itself").len(), 1, "{broken:?}");
    let around = Types::ir(|b| {
        let first = b.type_data(TypeData { name: "A".into(), path: "m::A".into(), origin: Types::origin(3), kind: ModelTypeKind::Struct { form: TypeFieldsForm::Named, fields: vec![("b".into(), ValueType::Array(Box::new(ValueType::Struct(IrTypeId(1))), 2))] }, derives: Derives::default(), instance: None, repr: Default::default() });
        Types::named(b, "B", 4, &[("a", ValueType::Tuple(vec![ValueType::Bool, ValueType::Struct(IrTypeId(0))]))], Derives::default());
        vec![ValueType::Struct(first)]
    });
    let broken = around.check();
    assert_eq!(Entries::with(&broken, "contains itself").len(), 2, "both types of the cycle are named: {broken:?}");
}

#[test]
fn an_enum_tag_holds_its_discriminants() {
    // §1.3.7 and §2 rule 5: a discriminant outside the tag, a repeated one, and a tag of no levels.
    let too_wide = Types::ir(|b| vec![ValueType::Enum(Types::tagged_type(b, 2, [0, 1, 4]))]);
    assert_eq!(Entries::with(&too_wide.check(), "does not fit a 2-level tag").len(), 1);
    let repeated = Types::ir(|b| vec![ValueType::Enum(Types::tagged_type(b, 2, [0, 1, 1]))]);
    assert_eq!(Entries::with(&repeated.check(), "two variants have the discriminant 1").len(), 1);
    // a negative one is the pattern of its levels, from `-2^(N-1)` (§1.3.7): -3 is below a 2-level tag, -1 is in it and is the
    // pattern of 3
    let negative = Types::ir(|b| vec![ValueType::Enum(Types::tagged_type(b, 2, [-3, 2, 3]))]);
    assert_eq!(Entries::with(&negative.check(), "does not fit a 2-level tag").len(), 1);
    let pattern = Types::ir(|b| vec![ValueType::Enum(Types::tagged_type(b, 2, [-2, -1, 0]))]);
    assert!(pattern.check().is_empty(), "{:?}", pattern.check());
    let same_pattern = Types::ir(|b| vec![ValueType::Enum(Types::tagged_type(b, 2, [-1, 1, 3]))]);
    assert_eq!(Entries::with(&same_pattern.check(), "two variants have the discriminant 3").len(), 1);
    let empty_tag = Types::ir(|b| vec![ValueType::Enum(Types::tagged_type(b, 0, [0, 1, 2]))]);
    assert_eq!(Entries::with(&empty_tag.check(), "outside 1..=128").len(), 1);
    // a tag of 128 levels holds every pattern: -1 is all ones (T715)
    let widest = Types::ir(|b| vec![ValueType::Enum(Types::tagged_type(b, 128, [-1, 0, 1]))]);
    assert!(widest.check().is_empty(), "{:?}", widest.check());
    // §2 rule 5: an enum of one variant has a tag of zero levels
    let one_variant = Types::ir(|b| {
        let only = b.type_data(TypeData {
            name: "One".into(),
            path: "m::One".into(),
            origin: Types::origin(3),
            kind: ModelTypeKind::Enum { tag_levels: 0, variants: vec![TypeVariantData { name: "Only".into(), discriminant: 0, form: TypeFieldsForm::Unit, fields: vec![] }] },
            derives: Derives::default(),
            instance: None,
            repr: Default::default(),
        });
        vec![ValueType::Enum(only)]
    });
    assert_eq!(one_variant.check(), vec![], "a one-variant enum has a zero-level tag");
}

#[test]
fn derives_imply_what_derivable_says() {
    // H.8 rules 1 to 4: `Copy` needs `Clone`, `Ord` needs `Eq` and `PartialOrd`, an enum has no `Default`.
    let ir = Types::ir(|b| {
        let copy_only = Types::named(b, "C", 3, &[("a", ValueType::Bool)], Derives { copy: true, ..Derives::default() });
        let ord_only = Types::named(b, "O", 4, &[("a", ValueType::Bool)], Derives { ord: true, ..Derives::default() });
        vec![ValueType::Struct(copy_only), ValueType::Struct(ord_only)]
    });
    let broken = ir.check();
    assert_eq!(Entries::with(&broken, "derive Copy requires Clone").len(), 1, "{broken:?}");
    assert_eq!(Entries::with(&broken, "derive Ord requires Eq").len(), 1, "{broken:?}");
    assert_eq!(Entries::with(&broken, "derive Ord requires PartialOrd").len(), 1, "{broken:?}");
    let default_enum = Types::ir(|b| {
        let tagged_type = b.type_data(TypeData {
            name: "E".into(),
            path: "m::E".into(),
            origin: Types::origin(3),
            kind: ModelTypeKind::Enum { tag_levels: 1, variants: vec![TypeVariantData { name: "A".into(), discriminant: 0, form: TypeFieldsForm::Unit, fields: vec![] }] },
            derives: Derives { default: true, ..Derives::default() },
            instance: None,
            repr: Default::default(),
        });
        vec![ValueType::Enum(tagged_type)]
    });
    assert_eq!(Entries::with(&default_enum.check(), "an enum does not derive Default").len(), 1);
}

#[test]
fn a_malformed_aggregate_type_is_refused() {
    // A struct id outside the arena, a struct id that names an enum,
    // a field list that disagrees with its form, and two fields of one name.
    let outside = Types::ir(|_| vec![ValueType::Struct(IrTypeId(9))]);
    assert_eq!(Entries::with(&outside.check(), "outside the arena").len(), 1);
    let confused = Types::ir(|b| vec![ValueType::Struct(Types::tagged_type(b, 2, [0, 1, 2]))]);
    assert_eq!(Entries::with(&confused.check(), "names an enum as a struct").len(), 1);
    let unit_with_fields = Types::ir(|b| {
        let id = b.type_data(TypeData { name: "U".into(), path: "m::U".into(), origin: Types::origin(3), kind: ModelTypeKind::Struct { form: TypeFieldsForm::Unit, fields: vec![("x".into(), ValueType::Bool)] }, derives: Derives::default(), instance: None, repr: Default::default() });
        vec![ValueType::Struct(id)]
    });
    assert_eq!(Entries::with(&unit_with_fields.check(), "a unit form has no fields").len(), 1);
    let doubled = Types::ir(|b| vec![ValueType::Struct(Types::named(b, "D", 3, &[("x", ValueType::Bool), ("x", ValueType::F64)], Derives::default()))]);
    assert_eq!(Entries::with(&doubled.check(), "two fields are named x").len(), 1);
}

// ---- T31: aggregate expressions and indexed places (CV-20) ------------------------------------------------------

/// The aggregate expressions of one small design, built over a shared arena.
struct Forms;

impl Forms {
    fn expression(b: &mut IrBuilder, kind: Expression, value_type: ValueType, line: u32) -> ExpressionId {
        Shape::expression(b, kind, value_type, line)
    }

    fn pair(b: &mut IrBuilder) -> IrTypeId {
        Types::named(b, "Pair", 3, &[("a", ValueType::F64), ("b", ValueType::Bool)], Types::copyable())
    }

    /// A design whose body evaluates `statements` and holds `locals`.
    fn design(locals: Vec<Local>, write: impl FnOnce(&mut IrBuilder) -> Vec<StatementId>) -> Ir {
        Shape::ir(|b| {
            let statements = write(b);
            let value = Shape::digital_expression_builder(b, 40).real(0.0);
            Written { locals, statements, value }
        })
    }

    /// `xs.len()` as the function `total(xs: [f64; 3]) -> u64`.
    fn total(b: &mut IrBuilder) -> FunctionId {
        let array = ValueType::Array(Box::new(ValueType::F64), 3);
        let xs = Shape::local("xs", array.clone());
        let read = Forms::expression(b, Expression::Local(0), array, 9);
        let body = Forms::expression(b, Expression::Length(read), ValueType::UnsignedInteger(64), 9);
        b.function(BuildFunctionSpec { name: "total".into(), origin: Types::origin(9), params: vec![xs.clone()], return_type: ValueType::UnsignedInteger(64), locals: vec![xs], body })
    }
}

#[test]
fn a_local_is_assignable_exactly_when_its_body_assigns_it() {
    // §1.5.12 (VS-03): `Local::mutable` says the body assigns the local, whatever its `let` wrote. `a` is
    // assigned through an element and is `mutable`; `b` is only read and is not. The same body with `a` not
    // `mutable` is refused, so no local is assigned that the flag does not name.
    let array_type = ValueType::Array(Box::new(ValueType::F64), 3);
    let design = |assigned: Local| {
        Forms::design(vec![assigned, Shape::local("b", ValueType::F64)], |b| {
            let one = Shape::digital_expression_builder(b, 2).real(1.0);
            let element = ExpressionBuilder::copy(b, one);
            let array = Forms::expression(b, Expression::ArrayRepeat { element, count: 3 }, array_type.clone(), 3);
            let declare = Shape::digital_expression_builder(b, 3).let_(0, array);
            let index = Shape::digital_expression_builder(b, 4).integer(1, ValueAliases::unsigned(8));
            let set = b.statement(Statement::Assign { place: Place { local: 0, path: vec![Projection::Index(index)] }, operator: None, value: one });
            let again = ExpressionBuilder::copy(b, one);
            let other = Shape::digital_expression_builder(b, 5).let_(1, again);
            vec![declare, set, other]
        })
    };
    let assignable = design(Shape::mutable("a", array_type.clone()));
    assert_eq!(assignable.check(), vec![], "an assigned local is `mutable`");
    let text = assignable.to_string();
    assert!(text.contains("local mut a") && !text.contains("local mut b"), "the table says `mut` for `a` only:\n{text}");
    let broken = design(Shape::local("a", array_type.clone())).check();
    assert_eq!(Entries::with(&broken, "not `mutable`").len(), 1, "{broken:?}");
}

#[test]
fn ir_check_types_every_aggregate_expression() {
    // §1.5.25: tuples, arrays, struct and variant expressions, field and element reads, a view of
    // an array passed to a function, `len`, and an assignment through an element and a field.
    let array_type = ValueType::Array(Box::new(ValueType::F64), 3);
    let ir = Forms::design(vec![Shape::mutable("a", array_type.clone())], |b| {
        let pair = Forms::pair(b);
        let tagged_type = Types::tagged_type(b, 2, [0, 1, 2]);
        let (one, yes) = (Shape::digital_expression_builder(b, 2).real(1.0), Shape::digital_expression_builder(b, 2).boolean(true));
        let tuple = Forms::expression(b, Expression::Tuple(vec![one, yes]), ValueType::Tuple(vec![ValueType::F64, ValueType::Bool]), 3);
        let first = Forms::expression(b, Expression::Field { expression: tuple, index: 0 }, ValueType::F64, 3);
        let [low, high, each, value, added] = [(); 5].map(|()| ExpressionBuilder::copy(b, one));
        let array = Forms::expression(b, Expression::Array(vec![low, first, high]), array_type.clone(), 4);
        let declare = Shape::digital_expression_builder(b, 4).let_(0, array);
        let repeated = Forms::expression(b, Expression::ArrayRepeat { element: each, count: 3 }, array_type.clone(), 5);
        let index = Shape::digital_expression_builder(b, 5).integer(1, ValueAliases::unsigned(8));
        let element = Forms::expression(b, Expression::Index { expression: repeated, index }, ValueType::F64, 5);
        let [set_at, add_at] = [(); 2].map(|()| ExpressionBuilder::copy(b, index));
        let read = Forms::expression(b, Expression::Local(0), array_type.clone(), 6);
        let total = Forms::total(b);
        let call = Forms::expression(b, Expression::Call { function: total, arguments: vec![read] }, ValueType::UnsignedInteger(64), 6);
        let held = ExpressionBuilder::copy(b, yes);
        let built = Forms::expression(b, Expression::StructOf { value_type: pair, fields: vec![element, held] }, ValueType::Struct(pair), 7);
        let flag = Forms::expression(b, Expression::Field { expression: built, index: 1 }, ValueType::Bool, 7);
        let three = Shape::digital_expression_builder(b, 8).integer(3, ValueAliases::unsigned(3));
        let variant = Forms::expression(b, Expression::VariantOf { value_type: tagged_type, variant: 1, fields: vec![three] }, ValueType::Enum(tagged_type), 8);
        let set = b.statement(Statement::Assign { place: Place { local: 0, path: vec![Projection::Index(set_at)] }, operator: None, value });
        let add = b.statement(Statement::Assign { place: Place { local: 0, path: vec![Projection::Index(add_at)] }, operator: Some(BinaryOp::Add), value: added });
        let mut statements = vec![declare, set, add];
        statements.extend([call, flag, variant].map(|e| b.statement(Statement::Expression(e))));
        statements
    });
    assert_eq!(ir.check(), vec![], "well-typed aggregate expressions check");
    let text = ir.to_string();
    for form in ["array_repeat", "struct_of t0", "variant_of t1 v1", "length e", "index e", "field e", "tuple (e"] {
        assert!(text.contains(form), "the arena lines name `{form}`:\n{text}");
    }
    for form in ["Pair(", "Tx::Data(", ".len()", "total(a)", "a[1u8] = 1.0", "a[1u8] += 1.0"] {
        assert!(text.contains(form), "the tree text writes `{form}`:\n{text}");
    }
}

#[test]
fn ill_typed_aggregate_expressions_are_refused() {
    // Each mistake of §1.5.25 and §1.3: a part of the wrong type or count, a variant out of range,
    // a field out of range, an index that is not an integer, `len` of a scalar, an assignment through a field of an array.
    let array_type = ValueType::Array(Box::new(ValueType::F64), 2);
    let ir = Forms::design(vec![Shape::mutable("a", array_type.clone())], |b| {
        let pair = Forms::pair(b);
        let tagged_type = Types::tagged_type(b, 2, [0, 1, 2]);
        let (one, yes) = (Shape::digital_expression_builder(b, 2).real(1.0), Shape::digital_expression_builder(b, 2).boolean(true));
        let wrong_tuple = Forms::expression(b, Expression::Tuple(vec![one, yes]), ValueType::Tuple(vec![ValueType::F64, ValueType::F64]), 3);
        let short_array = Forms::expression(b, Expression::Array(vec![one]), array_type.clone(), 4);
        let mixed_array = Forms::expression(b, Expression::Array(vec![one, yes]), array_type.clone(), 5);
        let swapped = Forms::expression(b, Expression::StructOf { value_type: pair, fields: vec![yes, one] }, ValueType::Struct(pair), 6);
        let missing = Forms::expression(b, Expression::StructOf { value_type: pair, fields: vec![one] }, ValueType::Struct(pair), 7);
        let nowhere = Forms::expression(b, Expression::VariantOf { value_type: tagged_type, variant: 7, fields: vec![] }, ValueType::Enum(tagged_type), 8);
        let tuple = Forms::expression(b, Expression::Tuple(vec![one, yes]), ValueType::Tuple(vec![ValueType::F64, ValueType::Bool]), 9);
        let beyond = Forms::expression(b, Expression::Field { expression: tuple, index: 5 }, ValueType::F64, 9);
        let read = Forms::expression(b, Expression::Local(0), array_type.clone(), 10);
        let real_index = Forms::expression(b, Expression::Index { expression: read, index: one }, ValueType::F64, 10);
        let length_of_scalar = Forms::expression(b, Expression::Length(one), ValueType::UnsignedInteger(64), 11);
        let index = Shape::digital_expression_builder(b, 13).integer(0, ValueAliases::unsigned(8));
        let through_field = b.statement(Statement::Assign { place: Place { local: 0, path: vec![Projection::Field(0)] }, operator: None, value: one });
        let wrong_value = b.statement(Statement::Assign { place: Place { local: 0, path: vec![Projection::Index(index)] }, operator: None, value: yes });
        let mut statements = vec![through_field, wrong_value];
        statements.extend([wrong_tuple, short_array, mixed_array, swapped, missing, nowhere, beyond, real_index, length_of_scalar].map(|e| b.statement(Statement::Expression(e))));
        statements
    });
    let broken = ir.check();
    for (phrase, count) in [
        ("expression is typed (f64, f64), its form gives (f64, bool)", 1),
        ("an array of 2 elements is written with 1", 1),
        ("an element of an array must be f64, found bool", 1),
        ("a field of a struct expression must be f64, found bool", 1),
        ("a field of a struct expression takes 2 parts, found 1", 1),
        ("variant 7 out of range", 1),
        ("field 5 of a value of type (f64, bool), which has no such field", 1),
        ("an index must have an integer type, found f64", 1),
        ("`len` of a value of type f64", 1),
        ("a projection of local 0 reaches into a value of type [f64; 2]", 1),
        ("the value of an assignment must be f64, found bool", 1),
    ] {
        assert_eq!(Entries::with(&broken, phrase).len(), count, "`{phrase}` in {broken:#?}");
    }
}

// ---- T32: variant tests, `Option` packing and defaults (CV-11, CV-12, CV-20) -------------------------------------

#[test]
fn variant_tests_option_packs_and_comparisons_check() {
    // §1.3.4 to §1.3.10, H.8: a variant test, a variant field read, the `unwrap` of a variant's field (what `Option::unwrap`
    // lowers to, C148), `default`, and `==` and `<` on aggregates the derives allow.
    let ir = Forms::design(vec![], |b| {
        let pair = Forms::pair(b);
        let tagged_type = Types::tagged_type(b, 2, [0, 1, 2]);
        let (one, yes) = (Shape::digital_expression_builder(b, 2).real(1.0), Shape::digital_expression_builder(b, 2).boolean(true));
        let three = Shape::digital_expression_builder(b, 3).integer(3, ValueAliases::unsigned(3));
        let data = Forms::expression(b, Expression::VariantOf { value_type: tagged_type, variant: 1, fields: vec![three] }, ValueType::Enum(tagged_type), 3);
        let [read, taken] = [(); 2].map(|()| ExpressionBuilder::copy(b, data));
        let is_data = Forms::expression(b, Expression::IsVariant { expression: data, variant: 1 }, ValueType::Bool, 4);
        let payload = Forms::expression(b, Expression::VariantField { expression: read, variant: 1, field: 0 }, ValueType::UnsignedInteger(3), 4);
        let unwrapped = Forms::expression(b, Expression::Unwrap { expression: taken, variant: 1, field: 0, message: "no data".into() }, ValueType::UnsignedInteger(3), 5);
        let fresh = Forms::expression(b, Expression::Default(ValueType::Struct(pair)), ValueType::Struct(pair), 6);
        let built = Forms::expression(b, Expression::StructOf { value_type: pair, fields: vec![one, yes] }, ValueType::Struct(pair), 6);
        let equal = Forms::expression(b, Expression::Binary { operator: BinaryOp::Eq, left: fresh, right: built }, ValueType::Bool, 7);
        let [fresh, built, one, yes] = [fresh, built, one, yes].map(|value| ExpressionBuilder::copy(b, value));
        let ordered = Forms::expression(b, Expression::Binary { operator: BinaryOp::LessThan, left: fresh, right: built }, ValueType::Bool, 7);
        let tuple = Forms::expression(b, Expression::Tuple(vec![one, yes]), ValueType::Tuple(vec![ValueType::F64, ValueType::Bool]), 8);
        let other = ExpressionBuilder::copy(b, tuple);
        let same_tuple = Forms::expression(b, Expression::Binary { operator: BinaryOp::Ne, left: tuple, right: other }, ValueType::Bool, 8);
        [is_data, payload, unwrapped, equal, ordered, same_tuple].map(|e| b.statement(Statement::Expression(e))).to_vec()
    });
    assert_eq!(ir.check(), vec![], "well-typed variant, option and comparison forms check");
    let text = ir.to_string();
    for form in ["is_variant e", "variant_field e", "unwrap e", "default t0"] {
        assert!(text.contains(form), "the arena lines name `{form}`:\n{text}");
    }
    assert!(text.contains("matches!(Tx::Data(3u3), Tx::Data)"), "the tree text writes the variant test:\n{text}");
}

#[test]
fn aggregate_forms_the_derives_do_not_allow_are_refused() {
    // §1.3.10 and H.8: `==` on a type without `PartialEq`, `<` without `PartialOrd`, two types
    // compared, arithmetic on aggregates, `default` of an enum and of a type without `Default`,
    // a variant test of a non-enum, and a derive whose fields lack the trait (rule 6).
    let ir = Forms::design(vec![], |b| {
        let pair = Forms::pair(b);
        let tagged_type = Types::tagged_type(b, 2, [0, 1, 2]);
        let bare = Types::named(b, "Bare", 5, &[("a", ValueType::Bool)], Derives::default());
        Types::named(b, "Holder", 6, &[("t", ValueType::Enum(tagged_type))], Derives { partial_eq: true, ..Derives::default() });
        let (one, yes) = (Shape::digital_expression_builder(b, 2).real(1.0), Shape::digital_expression_builder(b, 2).boolean(true));
        let tuple = Forms::expression(b, Expression::Tuple(vec![one, yes]), ValueType::Tuple(vec![ValueType::F64, ValueType::Bool]), 8);
        let made = Forms::expression(b, Expression::StructOf { value_type: bare, fields: vec![yes] }, ValueType::Struct(bare), 9);
        let no_eq = Forms::expression(b, Expression::Binary { operator: BinaryOp::Eq, left: made, right: made }, ValueType::Bool, 9);
        let no_ord = Forms::expression(b, Expression::Binary { operator: BinaryOp::LessThan, left: made, right: made }, ValueType::Bool, 10);
        let built = Forms::expression(b, Expression::StructOf { value_type: pair, fields: vec![one, yes] }, ValueType::Struct(pair), 11);
        let mixed = Forms::expression(b, Expression::Binary { operator: BinaryOp::Eq, left: built, right: tuple }, ValueType::Bool, 11);
        let sum = Forms::expression(b, Expression::Binary { operator: BinaryOp::Add, left: built, right: built }, ValueType::Struct(pair), 12);
        let enum_default = Forms::expression(b, Expression::Default(ValueType::Enum(tagged_type)), ValueType::Enum(tagged_type), 13);
        let bare_default = Forms::expression(b, Expression::Default(ValueType::Struct(bare)), ValueType::Struct(bare), 14);
        let scalar_variant = Forms::expression(b, Expression::IsVariant { expression: one, variant: 0 }, ValueType::Bool, 15);
        let missing = Forms::expression(b, Expression::Unwrap { expression: one, variant: 0, field: 0, message: "none".into() }, ValueType::F64, 16);
        [no_eq, no_ord, mixed, sum, enum_default, bare_default, scalar_variant, missing].map(|e| b.statement(Statement::Expression(e))).to_vec()
    });
    let broken = ir.check();
    for (phrase, count) in [
        ("on t2, which does not implement PartialEq", 1),
        ("on t2, which does not implement PartialOrd", 1),
        ("compares t0 with (f64, bool)", 1),
        ("`Add` does not apply to aggregates", 1),
        ("`default` of type t1, which does not implement Default", 1),
        ("`default` of type t2, which does not implement Default", 1),
        // T250 (C148): the `unwrap` of a scalar is the second variant form on a value that is not an enum (the option part
        // it replaced is gone with the pair)
        ("a variant of a value of type f64, which is not an enum", 2),
        ("derive PartialEq requires every field to implement it (H.8 rule 6)", 1),
    ] {
        assert_eq!(Entries::with(&broken, phrase).len(), count, "`{phrase}` in {broken:#?}");
    }
}

// ---- T33: composite constants (CV-18, CV-20) -------------------------------------------------------------------

/// Composite constants of one design: a param whose default is a struct that holds a struct and an array.
struct Constants;

impl Constants {
    /// `Pair { a: 1.5, b: true }` (agg0), `[1, 2, 3]` (agg1) and `Line { pair, taps }` (agg2) as the
    /// default of the param `line`; `mutate` changes the last one before it is added.
    fn ir(mutate: impl FnOnce(&mut AggregateData)) -> Ir {
        Shape::ir_with_params(|b| {
            let pair = Forms::pair(b);
            let taps = ValueType::Array(Box::new(ValueType::UnsignedInteger(8)), 3);
            let line = Types::named(b, "Line", 4, &[("pair", ValueType::Struct(pair)), ("taps", taps.clone())], Derives::default());
            let made_pair = b.aggregate(AggregateData { value_type: ValueType::Struct(pair), variant: None, parts: vec![TypeConstant::Real(IrReal::new(1.5)), TypeConstant::Bool(true)] });
            let made_taps = b.aggregate(AggregateData { value_type: taps, variant: None, parts: vec![TypeConstant::Integer(1), TypeConstant::Integer(2), TypeConstant::Integer(3)] });
            let mut data = AggregateData { value_type: ValueType::Struct(line), variant: None, parts: vec![TypeConstant::Aggregate(made_pair), TypeConstant::Aggregate(made_taps)] };
            mutate(&mut data);
            let made_line = b.aggregate(data);
            let param = BodyParam { name: "line".into(), value_type: ValueType::Struct(line), default: Some(TypeConstant::Aggregate(made_line)), check: None, check_label: None, structural: false, origin: Types::origin(6) };
            let value = Shape::digital_expression_builder(b, 40).real(0.0);
            (Written { locals: vec![], statements: vec![], value }, vec![param])
        })
    }
}

#[test]
fn composite_constants_check_print_and_round_trip() {
    // §1.5.25: a struct constant holding another and an array, as a param default; it checks, prints
    // spelled out, survives a JSON round trip, and each way of breaking it is named.
    let ir = Constants::ir(|_| {});
    assert_eq!(ir.check(), vec![], "a well-formed composite constant checks");
    assert_eq!(ir.aggregates().len(), 3);
    let text = ir.to_string();
    for line in ["aggregate agg0: t0 = Pair(1.5, true)", "aggregate agg1: [u8; 3] = [1, 2, 3]", "aggregate agg2: t1 = Line(Pair(1.5, true), [1, 2, 3])"] {
        assert!(text.contains(line), "the printed IR holds `{line}`:\n{text}");
    }
    let json = serde_json::to_string(&ir).expect("serialize");
    let back: Ir = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back, ir, "a JSON round trip gives an equal IR");
    assert_eq!(back.to_string(), text);

    let cases: Vec<(Ir, &str)> = vec![
        (Constants::ir(|data| data.parts.truncate(1)), "the constant of type t1 has 2 parts, found 1"),
        (Constants::ir(|data| data.parts[1] = TypeConstant::Bool(true)), "part 1 of a composite constant is true, not a value of [u8; 3]"),
        (Constants::ir(|data| data.variant = Some(0)), "only an enum constant names a variant"),
        (Constants::ir(|data| data.parts[0] = TypeConstant::Aggregate(AggregateId(2))), "a composite constant contains itself"),
        (Constants::ir(|data| data.value_type = ValueType::Struct(IrTypeId(0))), "the default of param line"),
    ];
    for (broken, phrase) in cases {
        let found = broken.check();
        assert!(!Entries::with(&found, phrase).is_empty(), "`{phrase}` in {found:#?}");
    }
}

#[test]
fn the_ir_holds_no_slice() {
    // VS-12 AC 1 (§1.2, G.71): no value type and no expression of the IR is a slice, so none can be
    // built, printed or checked. The definition names none, and the printer of an array type writes none.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for file in ["model.rs", "model/print.rs", "model/check/aggregates.rs", "build.rs", "model/reading/dependencies.rs"] {
        let text = std::fs::read_to_string(root.join(file)).expect("the source file is UTF-8");
        for removed in ["SliceOf", "ValueType::Slice", "slice_of", "Slice(Box"] {
            assert!(!text.contains(removed), "{file} still names `{removed}`");
        }
    }
    assert_eq!(ValueType::Array(Box::new(ValueType::F64), 2).to_string(), "[f64; 2]");
}
