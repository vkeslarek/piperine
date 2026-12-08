//! `View`: an ABI shape read as plain values a test compares.

use piperine_abi::raw::{GROUND, RawPartial, RawRead, RawShape, RawWrite};

/// A shape read as plain values.
pub struct View<'s> {
    /// The shape read.
    pub shape: &'s RawShape<'s>,
}

impl<'s> View<'s> {
    /// The names of the continuous pins, in table order.
    pub fn continuous_pin_names(&self) -> Vec<&str> {
        self.shape.continuous_pins.iter().map(|pin| pin.name.as_str()).collect()
    }

    /// The names of the discrete pins, in table order.
    pub fn discrete_pin_names(&self) -> Vec<&str> {
        self.shape.discrete_pins.iter().map(|pin| pin.name.as_str()).collect()
    }

    /// The names of the event pins, in table order.
    pub fn event_pin_names(&self) -> Vec<&str> {
        self.shape.event_pins.iter().map(|pin| pin.name.as_str()).collect()
    }

    /// The index of the continuous pin `name`.
    pub fn continuous_pin_index(&self, name: &str) -> u32 {
        self.shape.continuous_pins.iter().position(|pin| pin.name.as_str() == name).unwrap_or_else(|| panic!("no continuous pin `{name}`")) as u32
    }

    /// The index of the discrete pin `name`.
    pub fn discrete_pin_index(&self, name: &str) -> u32 {
        self.shape.discrete_pins.iter().position(|pin| pin.name.as_str() == name).unwrap_or_else(|| panic!("no discrete pin `{name}`")) as u32
    }

    /// `(name, operator, positive, negative)` of each term, ends by pin name (`GROUND` as "GROUND").
    pub fn terms(&self) -> Vec<(String, u32, String, String)> {
        let end = |i: u32| match self.shape.continuous_pins.get(i as usize) {
            Some(pin) if i != GROUND => pin.name.as_str().to_string(),
            _ => "GROUND".to_string(),
        };
        self.shape.terms.iter().map(|term| (term.name.as_str().to_string(), term.operator, end(term.positive), end(term.negative))).collect()
    }

    /// The names of the limits.
    pub fn limit_names(&self) -> Vec<&str> {
        self.shape.limits.iter().map(|limit| limit.name.as_str()).collect()
    }

    /// `(name, kind)` of each small-signal source.
    pub fn small_signal_sources(&self) -> Vec<(String, u32)> {
        self.shape.small_signal_sources.iter().map(|source| (source.name.as_str().to_string(), source.small_signal_source_kind)).collect()
    }

    /// The names of the shape's functions.
    pub fn function_names(&self) -> Vec<&str> {
        self.shape.functions.iter().map(|function| function.name.as_str()).collect()
    }

    /// The `(reads, writes, partials)` of the function `name`.
    pub fn function(&self, name: &str) -> (Vec<RawRead>, Vec<RawWrite>, Vec<RawPartial>) {
        let function = self.shape.functions.iter().find(|function| function.name.as_str() == name).unwrap_or_else(|| panic!("no function `{name}`"));
        (function.reads.iter().copied().collect(), function.writes.iter().copied().collect(), function.partials.iter().copied().collect())
    }
}
