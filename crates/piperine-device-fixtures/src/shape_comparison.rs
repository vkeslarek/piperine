//! Two raw shapes held to one another, entry by entry: pins (layouts, init bytes), terms, inputs, watches,
//! functions (cells and partials) and reactions, names and origins included. The same rule as the transpiler's
//! comparison of a loaded prototype with its plan, written here because this crate does not depend on it.

use piperine_abi::raw::{Bytes, List, RawShape, ShapeLayout};

/// A comparison of two shapes.
#[derive(Debug)]
pub struct ShapeComparison;

impl ShapeComparison {
    /// `None` when `found` equals `expected` entry by entry; otherwise the first entry that differs, naming the
    /// table, the position and what each side holds.
    pub fn first_difference(expected: &RawShape<'_>, found: &RawShape<'_>) -> Option<String> {
        let (left, right) = (Self::entries(expected), Self::entries(found));
        for ((kind, wanted), (_, given)) in left.iter().zip(&right) {
            if wanted.len() != given.len() {
                return Some(format!("{kind} count: expected {}, found {}", wanted.len(), given.len()));
            }
            for (position, (want, got)) in wanted.iter().zip(given).enumerate() {
                if want != got {
                    return Some(format!("{kind} {position}: expected {want}, found {got}"));
                }
            }
        }
        None
    }

    /// Each list of the shape as one rendered line per entry.
    fn entries(shape: &RawShape<'_>) -> Vec<(&'static str, Vec<String>)> {
        vec![
            ("pin", shape.pins.iter().map(|pin| {
                format!(
                    "`{}` @ {} kind {} role {} global {} flags {} layout {} unit `{}` init {:?} check {} abstol {:?} count {}",
                    pin.name.as_str(), pin.origin.as_str(), pin.kind, pin.role, pin.global, pin.flags, Self::layout(&pin.layout),
                    pin.unit.as_str(), Self::bytes(&pin.initial_value), pin.check, pin.abstol, pin.count
                )
            }).collect()),
            ("term", shape.terms.iter().map(|term| {
                format!(
                    "`{}` @ {} op {} plus {} minus {} abstol {} max {}",
                    term.name.as_str(), term.origin.as_str(), term.op, term.plus, term.minus, term.abstol, term.max
                )
            }).collect()),
            ("input", shape.inputs.iter().map(|input| format!("`{}` @ {} kind {}", input.name.as_str(), input.origin.as_str(), input.kind)).collect()),
            ("watch", shape.watches.iter().map(|watch| {
                format!(
                    "`{}` @ {} kind {} layout {} event {} ttol {} etol {}",
                    watch.name.as_str(), watch.origin.as_str(), watch.kind, Self::layout(&watch.layout), watch.event, watch.ttol, watch.etol
                )
            }).collect()),
            ("function", shape.functions.iter().map(|function| {
                format!(
                    "`{}` @ {} flags {} reads {:?} writes {:?} partials {:?} elements {:?}",
                    function.name.as_str(), function.origin.as_str(), function.flags, Self::list(&function.reads),
                    Self::list(&function.writes), Self::list(&function.partials), Self::list(&function.elements)
                )
            }).collect()),
            ("reaction", shape.reactions.iter().map(|reaction| {
                format!(
                    "`{}` @ {} flags {} on {:?} reads {:?} writes {:?} elements {:?}",
                    reaction.name.as_str(), reaction.origin.as_str(), reaction.flags, Self::list(&reaction.on),
                    Self::list(&reaction.reads), Self::list(&reaction.writes), Self::list(&reaction.elements)
                )
            }).collect()),
        ]
    }

    /// Renders a layout's size, alignment and fields.
    fn layout(layout: &ShapeLayout<'_>) -> String {
        let fields: Vec<String> =
            layout.fields.iter().map(|field| format!("`{}` leaf {} at {} x{}", field.name.as_str(), field.leaf, field.offset, field.count)).collect();
        format!("{}/{} {fields:?}", layout.size, layout.align)
    }

    /// Copies ABI bytes into an owned value.
    fn bytes(bytes: &Bytes<'_>) -> Vec<u8> {
        bytes.as_slice().to_vec()
    }

    /// Renders each entry of an ABI list.
    fn list<T: std::fmt::Debug>(list: &List<'_, T>) -> Vec<String> {
        list.iter().map(|entry| format!("{entry:?}")).collect()
    }
}
