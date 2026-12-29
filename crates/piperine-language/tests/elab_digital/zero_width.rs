//! Scope: a type whose `Repr` has width 0 (`()`, a unit struct, a single-variant enum, `[T; 0]`) restricts nothing:
//! it is a carried type, a record field and a field of a `#[derive(Repr)]` struct, alone and inside a tuple, an array, an `Option`
//! and a generic argument. Expected values are read off `docs/spec/` (part I §2), never off the elaborator.

use piperine_ir::{Ir, ValueType};
use piperine_language_fixtures::elaboration::SourceElaboration;

/// The items every case shares: the types of width 0, and a struct with a `()` field.
const ITEMS: &str = "#[derive(Repr, PartialEq)] struct W { a: u8, u: (), b: u8 }\n\
                     #[derive(Repr, PartialEq)] struct G<X> { a: u8, x: X }\n\
                     #[derive(Repr, PartialEq)] struct Z;\n\
                     #[derive(Repr, PartialEq)] enum One { Only }\n";

/// Reading the carriers of an elaborated `Top`.
struct Carriers<'a> {
    ir: &'a Ir,
}

impl Carriers<'_> {
    /// The type the carrier `name` of `Top` holds.
    fn type_of(&self, name: &str) -> ValueType {
        let top = self.ir.bodies().find(|b| b.name() == "Top").expect("the body of `Top`");
        top.carriers().iter().find(|c| c.name == name).unwrap_or_else(|| panic!("no carrier `{name}`")).value_type.clone()
    }
}

#[test]
fn name08_ac3_type_whose_repr_has_width_0_unit() {
    // NAME-08 AC 3 (T195): `()`, a unit struct, a single-variant enum and `[T; 0]` are carried types, alone and as a part of a
    // tuple, an array, an `Option`, a struct field and a generic argument; none is refused, and each carrier holds its type.
    let carried = [
        ("u", "()", "()"),
        ("z", "Z", "Z"),
        ("o", "One", "One::Only"),
        ("e", "[u8; 0]", "[]"),
        ("t", "(u8, ())", "(1, ())"),
        ("a", "[(); 2]", "[(), ()]"),
        ("q", "Option<()>", "None"),
        ("w", "W", "W { a: 1, u: (), b: 2 }"),
        ("g", "G<()>", "G { a: 1, x: () }"),
        ("n", "((), [(); 2])", "((), [(), ()])"),
    ];
    let signals: String = carried.iter().map(|(name, ty, first)| format!("signal {name}: Bit<{ty}> = {first}; ")).collect();
    let src = format!("{ITEMS}module Top() {{ {signals} }}");
    let ir = SourceElaboration::ir(&src, "Top");
    let read = Carriers { ir: &ir };
    assert_eq!(read.type_of("u"), ValueType::Unit);
    assert_eq!(read.type_of("t"), ValueType::Tuple(vec![ValueType::UnsignedInteger(8), ValueType::Unit]));
    assert_eq!(read.type_of("a"), ValueType::Array(Box::new(ValueType::Unit), 2));
    // re-pinned by T250 (C148): `Option<()>` is the arena enum `std` declares, whose `Some` holds the `()`
    let ValueType::Enum(option) = read.type_of("q") else { panic!("`Option<()>` is an enum: {:?}", read.type_of("q")) };
    let piperine_ir::ModelTypeKind::Enum { variants, .. } = &ir.type_data(option).kind else { panic!("an enum entry") };
    assert_eq!(variants.iter().map(|variant| variant.fields.iter().map(|(_, ty)| ty.clone()).collect::<Vec<_>>()).collect::<Vec<_>>(), vec![vec![], vec![ValueType::Unit]]);
    assert_eq!(read.type_of("e"), ValueType::Array(Box::new(ValueType::UnsignedInteger(8)), 0));
    for name in ["z", "o", "w", "g"] {
        assert!(matches!(read.type_of(name), ValueType::Struct(_) | ValueType::Enum(_)), "{name}");
    }
}

#[test]
fn name08_ac3_a_carrier_of_width_0_starts_at_its_written_value() {
    // the initial value of a carrier of width 0 and of a struct with a `()` field folds like any other value
    let src = format!("{ITEMS}module Top() {{ signal u: Bit<()> = (); signal w: Bit<W> = W {{ a: 1, u: (), b: 2 }}; signal d: Bit<(u8, ())> = (3, ()); }}");
    let ir = SourceElaboration::ir(&src, "Top");
    let top = ir.bodies().find(|b| b.name() == "Top").expect("the body of `Top`");
    assert!(top.carriers().iter().all(|c| c.initial_value.is_some()), "every carrier starts at a value: {:?}", top.carriers().iter().map(|c| (&c.name, c.initial_value)).collect::<Vec<_>>());
}

#[test]
fn name08_ac3_a_unit_field_is_a_record_field() {
    // a `()` is a field of a record, and so is a struct holding one
    let src = format!("{ITEMS}module Top(in clk: Bit) {{}}\ndigital for Top {{ on clk.rise() {{ emit(\"r\", u: (), w: W {{ a: 1, u: (), b: 2 }}); }} }}");
    SourceElaboration::ir(&src, "Top");
}

#[test]
fn name08_ac3_a_unit_field_of_a_derived_struct_is_not_refused_by_the_checker() {
    // the field `u: ()` of a `#[derive(Repr)]` struct is accepted where the struct is a param value, a local and a function result
    let src = format!("{ITEMS}fn mk() -> W {{ W {{ a: 3, u: (), b: 4 }} }}\nfn total() -> u8 {{ mk().a + mk().b }}\nmodule Top() {{ k: u8 = total(); }}");
    SourceElaboration::ir(&src, "Top");
}
