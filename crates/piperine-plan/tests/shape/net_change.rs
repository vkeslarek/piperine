//! How the change of a net is measured by its type (`docs/spec` part V §15 S3), where its ABI layout does not tell the type.

use piperine_ir::ValueType;
use piperine_numbers::half::Float16;
use piperine_numbers::quad::Float128;
use piperine_plan::NetChange;

use crate::number_widths::NumberDesign;

/// The change of a value of one type, by the measure the circuit declares.
struct TypedChange;

impl TypedChange {
    /// The change from `held` to `next`, two values of `ty`.
    fn of(ty: &ValueType, held: &[u8], next: &[u8]) -> Option<f64> {
        NetChange::measure(&NumberDesign::empty(), ty).expect("the layout does not tell this type").change(held, next)
    }

    /// The bytes of an `f16`.
    fn half(value: f32) -> [u8; 2] {
        Float16::from_f32(value).to_bits().to_le_bytes()
    }
}

#[test]
fn an_f16_changes_by_the_difference_of_its_values() {
    let change = |held, next| TypedChange::of(&ValueType::F16, &TypedChange::half(held), &TypedChange::half(next));
    assert_eq!(change(1.0, 1024.0), Some(1023.0));
    assert_eq!(change(0.5, -0.5), Some(1.0), "through zero, where the pattern changes by its sign bit");
    assert_eq!(change(1.0, f32::INFINITY), None, "no finite change");
}

#[test]
fn an_f128_changes_by_the_difference_of_its_values() {
    let change = |held: Float128, next: Float128| TypedChange::of(&ValueType::F128, &held.to_bits().to_le_bytes(), &next.to_bits().to_le_bytes());
    let two = Float128::ONE + Float128::ONE;
    assert_eq!(change(Float128::ONE, -two), Some(3.0));
    // the next number after 1: an f64 of each would give a difference of 0
    let after_one = Float128::from_bits(Float128::ONE.to_bits() + 1);
    assert_eq!(change(Float128::ONE, after_one), Some(2.0_f64.powi(-112)));
}

#[test]
fn a_wide_integer_changes_by_its_sign() {
    let change = |ty| TypedChange::of(&ty, &[0; 16], &[0xff; 16]);
    assert_eq!(change(ValueType::UnsignedInteger(128)), Some(2.0_f64.powi(128)));
    assert_eq!(change(ValueType::Integer(128)), Some(1.0));
}

#[test]
fn a_composite_measures_an_f16_part_at_its_bytes() {
    let ty = ValueType::Tuple(vec![ValueType::Bool, ValueType::Array(Box::new(ValueType::F16), 2)]);
    let value = |second: f32| [&[0][..], &TypedChange::half(1.0), &TypedChange::half(second)].concat();
    assert_eq!(TypedChange::of(&ty, &value(2.0), &value(-6.0)), Some(8.0));
}

#[test]
fn a_type_its_layout_tells_is_not_declared() {
    let ir = NumberDesign::empty();
    for ty in [ValueType::Bool, ValueType::F64, ValueType::F32, ValueType::UnsignedInteger(64), ValueType::Integer(7), ValueType::Text] {
        assert!(NetChange::measure(&ir, &ty).is_none(), "{ty:?}");
    }
}
