//! `PreparedPin`, `PreparedFaults` and `Attempt`: the values a body computes once per change of its params, and the faults
//! computing them raised.
//!
//! The function `prepared:values` computes the values in `f64` and writes them to one pin, one after another. It never
//! faults for a value: a step that panics is caught (`Attempt`), and what needed it holds the same message. When a value holds
//! a fault, the last byte of the pin is 1; a function that finds it so computes the values again for the messages, and raises
//! each where its value is read.

use std::panic::{AssertUnwindSafe, catch_unwind};

use super::control::Panic;
use super::pin::Carried;

/// What a step gave: its value, or the message of the panic it ended in.
#[derive(Clone, Debug, PartialEq)]
pub struct Attempt<T>(Result<T, String>);

impl<T> Attempt<T> {
    /// What `step` gives. A panic of the model's own values (§1 rule 11) carries its text.
    pub fn of(step: impl FnOnce() -> T) -> Attempt<T> {
        Attempt(catch_unwind(AssertUnwindSafe(step)).map_err(|payload| match payload.downcast::<String>() {
            Ok(message) => *message,
            Err(payload) => payload.downcast_ref::<&str>().map_or_else(|| "a step of the values of the params failed".to_string(), |message| message.to_string()),
        }))
    }

    /// The message of the fault, if the step ended in one.
    pub fn fault(&self) -> Option<String> {
        self.0.as_ref().err().cloned()
    }
}

impl<T: Clone> Attempt<T> {
    /// The value; a panic with the step's own message when it gave none.
    pub fn value(&self) -> T {
        match &self.0 {
            Ok(value) => value.clone(),
            Err(message) => Panic::raise(message.clone()),
        }
    }

    /// The value, if the step gave one.
    pub fn held(&self) -> Option<T> {
        self.0.as_ref().ok().cloned()
    }

    /// What `part` takes from the value, or the same fault.
    pub fn part<U>(&self, part: impl FnOnce(&T) -> U) -> Attempt<U> {
        Attempt(self.0.as_ref().map(part).map_err(String::clone))
    }
}

/// The faults the steps of the computation hold, by slot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PreparedFaults(Vec<Option<String>>);

impl PreparedFaults {
    /// The faults `messages`, one per slot.
    pub fn of(messages: Vec<Option<String>>) -> PreparedFaults {
        PreparedFaults(messages)
    }

    /// Whether some slot holds a fault.
    pub fn any(&self) -> bool {
        self.0.iter().any(Option::is_some)
    }

    /// Panics with the message of `slot` when it holds a fault.
    fn raise(&self, slot: usize) {
        if let Some(Some(message)) = self.0.get(slot) {
            Panic::raise(message.clone());
        }
    }
}

/// The bytes of the pin of the prepared values, `N` of them, as a function read them, and the faults computing the values
/// raised.
#[derive(Clone, Debug)]
pub struct PreparedPin<const N: usize> {
    /// The bytes.
    bytes: [u8; N],
    /// The faults; none but in a function that found one held.
    faults: PreparedFaults,
}

impl<const N: usize> PreparedPin<N> {
    /// The pin of the bytes `pin`.
    pub fn of(pin: &[u8]) -> PreparedPin<N> {
        let mut bytes = [0u8; N];
        bytes.copy_from_slice(&pin[..N]);
        PreparedPin { bytes, faults: PreparedFaults::default() }
    }

    /// This pin with the faults `compute` finds, asked only when the last byte says that a fault is held.
    pub fn with_faults(self, compute: impl FnOnce() -> PreparedFaults) -> PreparedPin<N> {
        if self.bytes.last().is_some_and(|held| *held != 0) { PreparedPin { faults: compute(), ..self } } else { self }
    }

    /// The value of type `T` at byte `offset`.
    pub fn at<T: Carried>(&self, offset: usize) -> T {
        T::from_pin(&self.bytes[offset..])
    }

    /// This pin, for the read of a value whose fault is held in `slot`: a panic with its message when it holds one.
    pub fn sound(&self, slot: usize) -> &PreparedPin<N> {
        self.faults.raise(slot);
        self
    }

    /// Panics with the fault of `slot` when it holds one: where a statement that can fault stood.
    pub fn raise(&self, slot: usize) {
        self.faults.raise(slot);
    }
}

#[cfg(test)]
mod tests {
    use super::{Attempt, Panic, PreparedFaults, PreparedPin};

    /// The text a caught panic carries.
    struct Raised;

    impl Raised {
        /// What `read` panics with.
        fn message(read: impl FnOnce()) -> String {
            let payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)).expect_err("the read panics");
            payload.downcast_ref::<String>().cloned().expect("a text payload")
        }
    }

    #[test]
    fn a_fault_goes_from_the_step_to_what_reads_it_with_its_message() {
        let step: Attempt<(f64, u8)> = Attempt::of(|| Panic::raise("a.msl:1:2: the param is negative".to_string()));
        let part = step.part(|given| given.0);
        let reader = Attempt::of(|| part.value() * 2.0);
        assert_eq!(reader.fault().as_deref(), Some("a.msl:1:2: the param is negative"));
        assert_eq!(reader.held(), None);
        assert_eq!(Attempt::of(|| 2.0).part(|value| value * 2.0).held(), Some(4.0));
    }

    #[test]
    fn a_value_is_read_from_its_bytes_and_a_fault_raised_where_its_slot_is_read() {
        let mut bytes = [0u8; 10];
        bytes[..8].copy_from_slice(&2.5f64.to_le_bytes());
        bytes[8] = 1;
        let faults = || PreparedFaults::of(vec![None, Some("the loop ran too long".to_string())]);
        let sound = PreparedPin::<10>::of(&bytes).with_faults(|| panic!("asked with no fault held"));
        assert_eq!((sound.at::<f64>(0), sound.sound(1).at::<bool>(8)), (2.5, true));
        bytes[9] = 1;
        let held = PreparedPin::<10>::of(&bytes).with_faults(faults);
        assert_eq!(held.sound(0).at::<f64>(0), 2.5);
        assert_eq!(Raised::message(|| held.raise(1)), "the loop ran too long");
        assert!(faults().any());
        assert!(!PreparedFaults::of(vec![None]).any());
    }
}
