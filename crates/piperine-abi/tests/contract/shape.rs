//! The written shape: a shape frozen from the builder reads back through its raw pointers in the layout of the
//! specification, its lists stay valid until the last clone of its `SharedShape` is dropped, and a `SharedShape` may
//! cross threads.

use piperine_abi::layout;
use piperine_abi::raw::{RawPartial, RawRead, RawShape, RawWrite, ShapeLayout, aspect, linkage_kind, term_operator};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write,
};

#[test]
fn resistor_shape_reads_back_through_raw_pointers() {
    let frozen = ShapeReading::resistor();
    let shape = ShapeReading::through_raw(&frozen);
    assert_eq!(shape.size as usize, size_of::<RawShape>());

    let continuous: Vec<(&str, &str, u32, u32)> = shape
        .continuous_pins
        .iter()
        .map(|p| (p.name.as_str(), p.origin.as_str(), p.linkage.linkage_kind, p.linkage.port_position))
        .collect();
    assert_eq!(continuous, [("p", "resistor.msl:1:17", linkage_kind::PORT, 0), ("n", "resistor.msl:1:20", linkage_kind::PORT, 1)]);
    let discrete: Vec<(&str, &str, u32)> = shape.discrete_pins.iter().map(|p| (p.name.as_str(), p.origin.as_str(), p.linkage.linkage_kind)).collect();
    assert_eq!(discrete, [("r", "resistor.msl:2:5", linkage_kind::PARAMETER)]);
    let r = shape.discrete_pins.get(0).unwrap();
    assert_eq!(r.initial_value.as_slice(), 1e3f64.to_le_bytes());
    assert_eq!(r.present, 1, "the initial value is present");
    assert_eq!(r.unit.as_str(), "Ohm");
    assert!(ShapeLayout::equals(&r.layout, &layout::F64));
    assert_eq!(r.layout.fields.get(0).unwrap().name.as_str(), "v", "the layout's names are copied");

    assert_eq!(shape.terms.len(), 1);
    let t0 = shape.terms.get(0).unwrap();
    assert_eq!((t0.name.as_str(), t0.origin.as_str(), t0.operator, t0.positive, t0.negative), ("i", "resistor.msl:3:5", term_operator::DIRECT, 0, 1));

    assert_eq!(shape.functions.len(), 1);
    let f = shape.functions.get(0).unwrap();
    assert_eq!((f.name.as_str(), f.origin.as_str(), f.flags), ("i", "resistor.msl:3:5", 0));
    let reads: Vec<RawRead> = f.reads.iter().copied().collect();
    let pin = |aspect: u32, index: u32| RawRead { aspect, index, element: 0 };
    assert_eq!(reads, [pin(aspect::CONTINUOUS_PIN_VALUE, 0), pin(aspect::CONTINUOUS_PIN_VALUE, 1), pin(aspect::DISCRETE_PIN_VALUE, 0)]);
    let writes: Vec<RawWrite> = f.writes.iter().copied().collect();
    assert_eq!(writes, [RawWrite { aspect: aspect::TERM_VALUE, index: 0 }]);
    let partials: Vec<RawPartial> = f.partials.iter().copied().collect();
    assert_eq!(partials, (0..3).map(|read| RawPartial { write: 0, write_offset: 0, read, read_offset: 0 }).collect::<Vec<_>>());

    assert!(shape.event_pins.is_empty() && shape.limits.is_empty() && shape.crossings.is_empty() && shape.reactions.is_empty());
    assert!(!shape.limits.as_pointer().is_null() && !shape.reactions.as_pointer().is_null(), "empty lists are non-null");
}

#[test]
fn shape_outlives_its_builder_scope() {
    let (kept, raw) = {
        let first = ShapeReading::resistor();
        let clones: Vec<SharedShape> = (0..4).map(|_| first.clone()).collect();
        let raw = first.as_raw();
        let kept = clones[2].clone();
        drop(clones);
        drop(first);
        (kept, raw)
    };
    assert_eq!(kept.as_raw(), raw, "the shape did not move");
    // SAFETY: one clone (`kept`) still lives, so the pointer taken from a dropped clone still points to the same
    // live shape.
    let shape = unsafe { &*raw };
    let names: Vec<&str> = shape.continuous_pins.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["p", "n"]);
    let f = shape.functions.get(0).unwrap();
    assert_eq!(f.reads.len(), 3);
    assert_eq!(f.partials.get(2).unwrap().read, 2);
}

#[test]
fn shared_shape_is_send_and_sync() {
    ShapeReading::assert_send_sync::<SharedShape>();
    let shape = ShapeReading::resistor();
    let names = std::thread::spawn(move || shape.raw().continuous_pins.iter().map(|p| p.name.as_str().to_string()).collect::<Vec<_>>())
        .join()
        .unwrap();
    assert_eq!(names, ["p", "n"]);
}

/// The shapes the shape tests read back.
pub struct ShapeReading;

impl ShapeReading {
    /// The resistor of ABI Annex E, the parameter declared first: the parameter `r` (F64, default 1e3), the ports
    /// `p`, `n`; the term `i` DIRECT {p, n}; function `i`: reads [p, n, r] writes [i], partials of `i` against each read.
    fn resistor() -> SharedShape {
        static DEFAULT: [u8; 8] = 1e3f64.to_le_bytes();
        let mut builder = ShapeBuilder::new();
        let r = builder.discrete_pin(
            DiscretePinSpecification::new("r", &layout::F64, Linkage::parameter()).origin("resistor.msl:2:5").unit("Ohm").initial_value(&DEFAULT),
        );
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)).origin("resistor.msl:1:17"));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)).origin("resistor.msl:1:20"));
        let i = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)).origin("resistor.msl:3:5"));
        let mut function = FunctionSpecification::new("i").origin("resistor.msl:3:5");
        let reads = [Read::continuous_pin_value(p), Read::continuous_pin_value(n), Read::discrete_pin_value(r)].map(|read| function.read::<f64>(read));
        let current = function.write::<f64>(Write::term_value(i));
        for read in reads {
            function.partial(current, read);
        }
        builder.function(function);
        builder.freeze().expect("the resistor freezes")
    }

    /// Reads a shape through the raw pointer `SharedShape::as_raw` returns.
    fn through_raw(shape: &SharedShape) -> &RawShape<'_> {
        // SAFETY: the property under test: the pointer stays valid while `shape` lives, which outlives the returned
        // borrow.
        unsafe { &*shape.as_raw() }
    }

    /// The assert send sync helper `assert_send_sync`.
    fn assert_send_sync<T: Send + Sync>() {}
}
