//! `ShapeProjection`: a raw shape read as one line of plain text per entry, every field but the origin.

use piperine_abi::raw::{RawContinuousPin, RawDiscretePin, RawFunction, RawLinkage, RawReaction, RawShape, RawTerm, ShapeLayout};

/// The text of each entry of a shape, in table order.
pub struct ShapeProjection;

impl ShapeProjection {
    /// One line per entry of each of the eleven tables of `shape`: its table, its position and all its fields except the
    /// origin, which is the one thing a twin does not share with its hand-written form.
    pub fn of(shape: &RawShape<'_>) -> Vec<String> {
        let mut lines = Vec::new();
        lines.extend(shape.continuous_pins.iter().enumerate().map(|(at, pin)| format!("continuous pin {at}: {}", Self::continuous_pin(pin))));
        lines.extend(shape.discrete_pins.iter().enumerate().map(|(at, pin)| format!("discrete pin {at}: {}", Self::discrete_pin(pin))));
        lines.extend(shape.event_pins.iter().enumerate().map(|(at, pin)| format!("event pin {at}: {} {}", pin.name.as_str(), Self::linkage(&pin.linkage))));
        lines.extend(shape.terms.iter().enumerate().map(|(at, term)| format!("term {at}: {}", Self::term(term))));
        lines.extend(shape.limits.iter().enumerate().map(|(at, limit)| format!("limit {at}: {}", limit.name.as_str())));
        lines.extend(
            shape
                .small_signal_sources
                .iter()
                .enumerate()
                .map(|(at, source)| format!("small-signal source {at}: {} kind={}", source.name.as_str(), source.small_signal_source_kind)),
        );
        lines.extend(shape.crossings.iter().enumerate().map(|(at, crossing)| {
            format!(
                "crossing {at}: {} event_pin={} time_tolerance={} value_tolerance={}",
                crossing.name.as_str(),
                crossing.event_pin,
                crossing.time_tolerance,
                crossing.value_tolerance
            )
        }));
        lines.extend(
            shape
                .operating_point_variables
                .iter()
                .enumerate()
                .map(|(at, variable)| format!("operating-point variable {at}: {} layout={}", variable.name.as_str(), Self::layout(&variable.layout))),
        );
        lines.extend(shape.traces.iter().enumerate().map(|(at, trace)| format!("trace {at}: {} layout={}", trace.name.as_str(), Self::layout(&trace.layout))));
        lines.extend(shape.functions.iter().enumerate().map(|(at, function)| format!("function {at}: {}", Self::function(function))));
        lines.extend(shape.reactions.iter().enumerate().map(|(at, reaction)| format!("reaction {at}: {}", Self::reaction(reaction))));
        lines
    }

    /// A linkage as its kind, port position and flags.
    fn linkage(linkage: &RawLinkage) -> String {
        format!("linkage={}/{}/{}", linkage.linkage_kind, linkage.port_position, linkage.flags)
    }

    /// A continuous pin without its origin.
    fn continuous_pin(pin: &RawContinuousPin<'_>) -> String {
        format!(
            "{} unit={} {} present={} hold={} potential_tolerance={} flow_tolerance={}",
            pin.name.as_str(),
            pin.unit.as_str(),
            Self::linkage(&pin.linkage),
            pin.present,
            pin.hold_potential,
            pin.potential_tolerance,
            pin.flow_tolerance
        )
    }

    /// A discrete pin without its origin.
    fn discrete_pin(pin: &RawDiscretePin<'_>) -> String {
        format!(
            "{} unit={} layout={} {} present={} flags={} initial={:?} element_count={}",
            pin.name.as_str(),
            pin.unit.as_str(),
            Self::layout(&pin.layout),
            Self::linkage(&pin.linkage),
            pin.present,
            pin.flags,
            pin.initial_value.as_slice(),
            pin.element_count
        )
    }

    /// A term without its origin.
    fn term(term: &RawTerm<'_>) -> String {
        format!(
            "{} operator={} positive={} negative={} state_tolerance={} maximum_delay={}",
            term.name.as_str(),
            term.operator,
            term.positive,
            term.negative,
            term.state_tolerance,
            term.maximum_delay
        )
    }

    /// A function without its origin.
    fn function(function: &RawFunction<'_>) -> String {
        format!(
            "{} flags={} reads={:?} writes={:?} partials={:?}",
            function.name.as_str(),
            function.flags,
            function.reads.iter().collect::<Vec<_>>(),
            function.writes.iter().collect::<Vec<_>>(),
            function.partials.iter().collect::<Vec<_>>()
        )
    }

    /// A reaction without its origin.
    fn reaction(reaction: &RawReaction<'_>) -> String {
        format!(
            "{} flags={} triggering_events={:?} reads={:?} commit_sites={:?}",
            reaction.name.as_str(),
            reaction.flags,
            reaction.triggering_events.iter().collect::<Vec<_>>(),
            reaction.reads.iter().collect::<Vec<_>>(),
            reaction.commit_sites.iter().collect::<Vec<_>>()
        )
    }

    /// A layout as its size, alignment and each field's leaf, offset and count.
    fn layout(layout: &ShapeLayout<'_>) -> String {
        let fields: Vec<String> = layout.fields.iter().map(|field| format!("{}@{}x{}", field.leaf, field.offset, field.count)).collect();
        format!("{}/{}[{}]", layout.size, layout.align, fields.join(","))
    }
}
