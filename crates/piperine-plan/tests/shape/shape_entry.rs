//! The entries of a shape, found by name.

use piperine_abi::raw::{NO_LEAST_DELAY, RawFunction, RawRead, RawShape, RawWrite, aspect};

/// The least delay a commit site promises, as the assertions read it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Promise {
    /// No least delay.
    Never,
    /// A pin that holds these seconds from the start.
    Held(f64),
    /// A pin a function computes, reading the pins of these names.
    Computed(Vec<String>),
}

/// An entry of a shape found by name: a pin's row in its table, a function's reads, writes and partials, a
/// reaction's triggering events, reads and commit sites.
pub(crate) struct ShapeEntry;

impl ShapeEntry {
    /// The row of the continuous pin `name`.
    pub(crate) fn continuous_pin(shape: &RawShape<'_>, name: &str) -> u32 {
        shape.continuous_pins.iter().position(|p| p.name.as_str() == name).unwrap_or_else(|| panic!("no continuous pin `{name}`")) as u32
    }

    /// The row of the discrete pin `name`.
    pub(crate) fn discrete_pin(shape: &RawShape<'_>, name: &str) -> u32 {
        shape.discrete_pins.iter().position(|p| p.name.as_str() == name).unwrap_or_else(|| panic!("no discrete pin `{name}`")) as u32
    }

    /// The row of the event pin `name`.
    pub(crate) fn event_pin(shape: &RawShape<'_>, name: &str) -> u32 {
        shape.event_pins.iter().position(|p| p.name.as_str() == name).unwrap_or_else(|| panic!("no event pin `{name}`")) as u32
    }

    /// Function `name`: its reads, its writes and its partials as `(write, read)`.
    pub(crate) fn function(shape: &RawShape<'_>, name: &str) -> (Vec<RawRead>, Vec<RawWrite>, Vec<(u32, u32)>) {
        let f = shape.functions.iter().find(|f| f.name.as_str() == name).unwrap_or_else(|| panic!("no function `{name}`"));
        (f.reads.iter().copied().collect(), f.writes.iter().copied().collect(), f.partials.iter().map(|p| (p.write, p.read)).collect())
    }

    /// The least delay a commit site names by `pin`.
    fn least_delay(shape: &RawShape<'_>, pin: u32) -> Promise {
        if pin == NO_LEAST_DELAY {
            return Promise::Never;
        }
        let row = shape.discrete_pins.get(pin as usize).expect("the least delay names a pin");
        if let Ok(bytes) = <[u8; 8]>::try_from(row.initial_value.as_slice()) {
            return Promise::Held(f64::from_le_bytes(bytes));
        }
        let writes = |f: &&RawFunction<'_>| f.writes.iter().any(|w| *w == RawWrite { aspect: aspect::DISCRETE_PIN_VALUE, index: pin });
        let function = shape.functions.iter().find(writes).expect("a function computes the pin that holds nothing");
        Promise::Computed(function.reads.iter().map(|r| shape.discrete_pins.get(r.index as usize).expect("it reads pins").name.as_str().to_string()).collect())
    }

    /// Reaction `name`: its triggering events, its reads and its commit sites as `(target, offset, length, flags,
    /// minimum_delay)`.
    pub(crate) fn reaction(shape: &RawShape<'_>, name: &str) -> (Vec<u32>, Vec<RawRead>, Vec<(RawWrite, u32, u32, u32, Promise)>) {
        let r = shape.reactions.iter().find(|r| r.name.as_str() == name).unwrap_or_else(|| panic!("no reaction `{name}`"));
        (
            r.triggering_events.iter().copied().collect(),
            r.reads.iter().copied().collect(),
            r.commit_sites.iter().map(|c| (c.target, c.offset, c.length, c.flags, ShapeEntry::least_delay(shape, c.minimum_delay))).collect(),
        )
    }

    /// A read of `aspect` at row `index`, element 0.
    pub(crate) fn read(aspect: u32, index: u32) -> RawRead {
        RawRead { aspect, index, element: 0 }
    }

    /// A write of `aspect` at row `index`.
    pub(crate) fn write(aspect: u32, index: u32) -> RawWrite {
        RawWrite { aspect, index }
    }
}
