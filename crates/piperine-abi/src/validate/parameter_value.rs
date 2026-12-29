//! The check of a value given to `create` against the default shape (ABI §2.5, §8.2): it names a parameter, and has the
//! length of one element or of every element. The caller makes it before the call, so that it holds for a library written in
//! any language; the thunk of a Rust device repeats it.

use crate::raw::{RawDiscretePin, RawShape, linkage_kind};

/// One value as `create` receives it: the discrete pin it is for, and how many bytes it has.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ParameterValueCheck {
    /// The index of the discrete pin in the default shape.
    pub discrete_pin: u32,
    /// The number of bytes given.
    pub length: usize,
}

impl ParameterValueCheck {
    /// Why this value is refused, naming the parameter and the sizes it accepts; `Ok` for a value of a length ABI §2.5 allows.
    pub(crate) fn against(self, default_shape: &RawShape<'_>) -> Result<(), String> {
        let pin = default_shape.discrete_pins.get(self.discrete_pin as usize).filter(|pin| pin.linkage.linkage_kind == linkage_kind::PARAMETER);
        match pin {
            Some(pin) => self.check_length(pin),
            None => Err(format!("value for discrete pin {}, which is not a PARAMETER discrete pin of the default shape", self.discrete_pin)),
        }
    }

    /// The value has the size of the layout of `pin`, or, on an array parameter, of every element in turn: the long form
    /// (ABI §2.5).
    fn check_length(self, pin: &RawDiscretePin<'_>) -> Result<(), String> {
        let element = pin.layout.size as usize;
        let every = (pin.present & 2 != 0).then(|| element.saturating_mul(pin.element_count as usize));
        if self.length == element || every == Some(self.length) {
            return Ok(());
        }
        let long = every.map_or_else(String::new, |every| format!(" or, for every element, {every}"));
        Err(format!("value for discrete pin {} ({}) has {} bytes, its layout {element}{long}", self.discrete_pin, pin.name.as_str(), self.length))
    }
}
