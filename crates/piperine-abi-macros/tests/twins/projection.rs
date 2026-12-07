//! `ShapeProjection`: a raw shape read as one line of plain text per entry, every field but the origin.

use piperine_abi::raw::{Pin, RawShape, ShapeCell, ShapeLayout, ShapeReaction, ShapeTerm};

/// The text of each entry of a shape, in table order.
pub struct ShapeProjection;

impl ShapeProjection {
    /// One line per pin, term, input, watch, function and reaction of `shape`: its position and all its fields except the
    /// origin, which is the one thing a twin does not share with its hand-written form.
    pub fn of(shape: &RawShape<'_>) -> Vec<String> {
        let mut lines = Vec::new();
        lines.extend(shape.pins.iter().enumerate().map(|(at, pin)| format!("pin {at}: {}", Self::pin(pin))));
        lines.extend(shape.terms.iter().enumerate().map(|(at, term)| format!("term {at}: {}", Self::term(term))));
        lines.extend(shape.inputs.iter().enumerate().map(|(at, input)| format!("input {at}: {} kind={}", input.name.as_str(), input.kind)));
        lines.extend(shape.watches.iter().enumerate().map(|(at, watch)| {
            format!(
                "watch {at}: {} kind={} layout={} event={} ttol={} etol={}",
                watch.name.as_str(),
                watch.kind,
                Self::layout(&watch.layout),
                watch.event,
                watch.ttol,
                watch.etol
            )
        }));
        lines.extend(shape.functions.iter().enumerate().map(|(at, function)| {
            format!(
                "function {at}: {} flags={} reads={} writes={} partials={:?} elements={:?}",
                function.name.as_str(),
                function.flags,
                Self::cells(function.reads.iter()),
                Self::cells(function.writes.iter()),
                function.partials.iter().collect::<Vec<_>>(),
                function.elements.iter().collect::<Vec<_>>()
            )
        }));
        lines.extend(shape.reactions.iter().enumerate().map(|(at, reaction)| format!("reaction {at}: {}", Self::reaction(reaction))));
        lines
    }

    /// A pin without its origin.
    fn pin(pin: &Pin<'_>) -> String {
        format!(
            "{} kind={} role={} global={} flags={} layout={} unit={} initial={:?} check={} abstol={:?} count={}",
            pin.name.as_str(),
            pin.kind,
            pin.role,
            pin.global,
            pin.flags,
            Self::layout(&pin.layout),
            pin.unit.as_str(),
            pin.initial_value.as_slice(),
            pin.check,
            pin.abstol,
            pin.count
        )
    }

    /// A term without its origin.
    fn term(term: &ShapeTerm<'_>) -> String {
        format!("{} op={} plus={} minus={} abstol={} max={}", term.name.as_str(), term.op, term.plus, term.minus, term.abstol, term.max)
    }

    /// A reaction without its origin.
    fn reaction(reaction: &ShapeReaction<'_>) -> String {
        let writes: Vec<String> = reaction
            .writes
            .iter()
            .map(|site| format!("pin={} offset={} len={} flags={} min_after={}", site.pin, site.offset, site.len, site.flags, site.min_after))
            .collect();
        format!(
            "{} flags={} on={:?} reads={} writes=[{}] elements={:?}",
            reaction.name.as_str(),
            reaction.flags,
            reaction.on.iter().collect::<Vec<_>>(),
            Self::cells(reaction.reads.iter()),
            writes.join("; "),
            reaction.elements.iter().collect::<Vec<_>>()
        )
    }

    /// A layout as its size, alignment and each field's leaf, offset and count.
    fn layout(layout: &ShapeLayout<'_>) -> String {
        let fields: Vec<String> = layout.fields.iter().map(|field| format!("{}@{}x{}", field.leaf, field.offset, field.count)).collect();
        format!("{}/{}[{}]", layout.size, layout.align, fields.join(","))
    }

    /// Cells as `kind:index:part` triples.
    fn cells<'a>(cells: impl Iterator<Item = &'a ShapeCell>) -> String {
        cells.map(|cell| format!("{}:{}:{}", cell.kind, cell.index, cell.part)).collect::<Vec<_>>().join(",")
    }
}
