//! `PreparedPin`, `PreparedFaults`, `Attempt` and `PreparedStop`: the values a body computes once per change of its params, and
//! the faults computing them raised.
//!
//! The function `prepared:values` computes the values in `f64` and writes them to one pin, one after another. It never
//! faults for a value: a step that panics is caught (`Attempt`), and what needed it holds the same message. The pin ends in one
//! bit a slot, set when the slot holds a fault; a function that reads a value so marked computes the values again, for the
//! message, and raises it there. A fault nothing reads costs a run nothing.

use std::panic::{AssertUnwindSafe, catch_unwind};

use super::control::Panic;
use super::pin::Carried;

/// How a step ended that gave no value.
#[derive(Clone, Debug, PartialEq)]
enum PreparedStepEnd {
    /// It faulted, or a step before it did where the run of the block ends: the message.
    Fault(String),
    /// A test it stands under failed.
    NotRun,
}

impl PreparedStepEnd {
    /// What a read of the value the step did not give says. No function reads that of a step that did not run: it makes the same
    /// tests.
    fn message(&self) -> String {
        match self {
            PreparedStepEnd::Fault(message) => message.clone(),
            PreparedStepEnd::NotRun => "a value of the params was read where a test it stands under fails".to_string(),
        }
    }
}

/// What a step gave: its value, or how it ended without one.
#[derive(Clone, Debug, PartialEq)]
pub struct Attempt<T>(Result<T, PreparedStepEnd>);

impl<T> Attempt<T> {
    /// What `step` gives. A panic of the model's own values (§1 rule 11) carries its text.
    pub fn of(step: impl FnOnce() -> T) -> Attempt<T> {
        Attempt(catch_unwind(AssertUnwindSafe(step)).map_err(|payload| match payload.downcast::<String>() {
            Ok(message) => PreparedStepEnd::Fault(*message),
            Err(payload) => PreparedStepEnd::Fault(payload.downcast_ref::<&str>().map_or_else(|| "a step of the values of the params failed".to_string(), |message| message.to_string())),
        }))
    }

    /// What `step` gives where `tests`, those of the params it stands under, hold; it does not run where they fail.
    pub fn under(tests: impl FnOnce() -> bool, step: impl FnOnce() -> T) -> Attempt<T> {
        match Attempt::of(tests).0 {
            Ok(true) => Attempt::of(step),
            Ok(false) => Attempt(Err(PreparedStepEnd::NotRun)),
            Err(end) => Attempt(Err(end)),
        }
    }

    /// What a read of the value says, if the step gave none.
    pub fn fault(&self) -> Option<String> {
        self.0.as_ref().err().map(PreparedStepEnd::message)
    }
}

impl<T: Clone> Attempt<T> {
    /// The value; a panic with the step's own message when it gave none.
    pub fn value(&self) -> T {
        match &self.0 {
            Ok(value) => value.clone(),
            Err(end) => Panic::raise(end.message()),
        }
    }

    /// The value, if the step gave one.
    pub fn held(&self) -> Option<T> {
        self.0.as_ref().ok().cloned()
    }

    /// What `part` takes from the value, or the same fault.
    pub fn part<U>(&self, part: impl FnOnce(&T) -> U) -> Attempt<U> {
        Attempt(self.0.as_ref().map(part).map_err(PreparedStepEnd::clone))
    }
}

/// The fault the run of the block ends in, as far as the steps so far say: a step that may run long is not run after it.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedStop(Option<String>);

impl PreparedStop {
    /// The start of a computation over params whose `where`s are `checks`: a run refuses params that fail one, so no step that may
    /// run long runs on them.
    pub fn of(checks: impl FnOnce() -> bool) -> PreparedStop {
        match Attempt::of(checks).0 {
            Ok(true) => PreparedStop(None),
            Ok(false) => PreparedStop(Some("the params fail a `where`".to_string())),
            Err(end) => PreparedStop(Some(end.message())),
        }
    }

    /// Notes what the step `attempt` ended in: nothing after its fault runs.
    pub fn after<T>(&mut self, attempt: &Attempt<T>) {
        if let (None, Err(PreparedStepEnd::Fault(message))) = (&self.0, &attempt.0) {
            self.0 = Some(message.clone());
        }
    }

    /// What `step` gives where `tests` hold and no fault stopped the run before it; else that fault, the step not run.
    pub fn attempt<T>(&self, tests: impl FnOnce() -> bool, step: impl FnOnce() -> T) -> Attempt<T> {
        match &self.0 {
            Some(message) => Attempt(Err(PreparedStepEnd::Fault(message.clone()))),
            None => Attempt::under(tests, step),
        }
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

    /// Sets in `marks`, all clear, the bit of each slot that holds a fault.
    pub fn mark(&self, marks: &mut [u8]) {
        let bytes = marks.len();
        for slot in (0..self.0.len()).filter(|slot| self.0[*slot].is_some()) {
            let (byte, bit) = Self::place(bytes, slot);
            marks[byte] |= bit;
        }
    }

    /// Where the mark of `slot` is in a run of `bytes` that ends in the marks: its byte and its bit in it, slot 0 in the lowest
    /// bit of the last byte.
    fn place(bytes: usize, slot: usize) -> (usize, u8) {
        (bytes - 1 - slot / 8, 1 << (slot % 8))
    }

    /// The message of `slot`.
    fn message(&self, slot: usize) -> Option<&String> {
        self.0.get(slot)?.as_ref()
    }
}

/// The bytes of the pin of the prepared values, `N` of them, as a function read them, and how to find the faults computing the
/// values raised.
#[derive(Clone, Copy)]
pub struct PreparedPin<'f, const N: usize> {
    /// The bytes.
    bytes: [u8; N],
    /// The computation that gives the faults, for a pin that may hold one.
    faults: Option<&'f dyn Fn() -> PreparedFaults>,
}

impl<'f, const N: usize> PreparedPin<'f, N> {
    /// The pin of the bytes `pin`.
    pub fn of(pin: &[u8]) -> PreparedPin<'f, N> {
        let mut bytes = [0u8; N];
        bytes.copy_from_slice(&pin[..N]);
        PreparedPin { bytes, faults: None }
    }

    /// This pin, whose faults `compute` gives: asked only where a value whose fault is held is read.
    pub fn with_faults(self, compute: &'f dyn Fn() -> PreparedFaults) -> PreparedPin<'f, N> {
        PreparedPin { faults: Some(compute), ..self }
    }

    /// The value of type `T` at byte `offset`.
    pub fn at<T: Carried>(&self, offset: usize) -> T {
        T::from_pin(&self.bytes[offset..])
    }

    /// This pin, for the read of a value whose fault is held in `slot`: a panic with its message when it holds one.
    pub fn sound(&self, slot: usize) -> &PreparedPin<'f, N> {
        self.raise(slot);
        self
    }

    /// Panics with the fault of `slot` when it holds one: where a statement that can fault stood.
    pub fn raise(&self, slot: usize) {
        let (byte, bit) = PreparedFaults::place(N, slot);
        if self.bytes[byte] & bit != 0 {
            let message = self.faults.and_then(|compute| compute().message(slot).cloned());
            Panic::raise(message.unwrap_or_else(|| "a value of the params faulted when it was computed and not when it was computed again".to_string()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Attempt, Panic, PreparedFaults, PreparedPin, PreparedStop};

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
    fn a_step_runs_where_its_tests_hold_and_no_fault_stopped_the_run_before_it() {
        let runs = std::cell::Cell::new(0);
        let step = || {
            runs.set(runs.get() + 1);
            2.0
        };
        let mut stop = PreparedStop::of(|| true);
        assert_eq!((Attempt::under(|| true, step).held(), stop.attempt(|| true, step).held(), runs.get()), (Some(2.0), Some(2.0), 2));
        let skipped = Attempt::under(|| false, step);
        assert_eq!((skipped.held(), skipped.fault().is_some()), (None, true), "a read of what did not run faults");
        stop.after(&skipped);
        assert_eq!(stop, PreparedStop(None), "a step that did not run stops nothing");
        let faulted: Attempt<bool> = Attempt::of(|| Panic::raise("n is too large".to_string()));
        assert_eq!(Attempt::under(|| faulted.value(), step).fault().as_deref(), Some("n is too large"), "a test that faulted");
        stop.after(&faulted);
        stop.after(&Attempt::<f64>::of(|| Panic::raise("a later fault".to_string())));
        assert_eq!(stop.attempt(|| true, step).fault().as_deref(), Some("n is too large"), "the first fault is the one of the run");
        assert_eq!(PreparedStop::of(|| false).attempt(|| true, step).held(), None, "params a run refuses");
        assert_eq!(runs.get(), 2, "none of these ran the step");
    }

    #[test]
    fn a_value_is_read_from_its_bytes_and_a_fault_raised_where_its_slot_is_read() {
        // two values of 8 bytes, 1 byte and the marks of ten slots in two; slots 1 and 9 hold a fault
        let mut bytes = [0u8; 11];
        bytes[..8].copy_from_slice(&2.5f64.to_le_bytes());
        bytes[8] = 1;
        let mut messages = vec![None; 10];
        messages[1] = Some("the loop ran too long".to_string());
        messages[9] = Some("the index is out of range".to_string());
        let faults = PreparedFaults::of(messages);
        faults.mark(&mut bytes[9..]);
        assert_eq!(bytes[9..], [0b10, 0b10]);
        let asked = std::cell::Cell::new(0);
        let compute = || {
            asked.set(asked.get() + 1);
            faults.clone()
        };
        let pin = PreparedPin::<11>::of(&bytes).with_faults(&compute);
        assert_eq!((pin.at::<f64>(0), pin.sound(0).at::<f64>(0), pin.sound(8).at::<bool>(8)), (2.5, 2.5, true));
        assert_eq!(asked.get(), 0, "a read of a sound value computes nothing again, though the pin holds two faults");
        assert_eq!(Raised::message(|| pin.raise(1)), "the loop ran too long");
        assert_eq!(Raised::message(|| assert!(pin.sound(9).at::<bool>(8))), "the index is out of range");
        assert_eq!(asked.get(), 2, "the read of a value that faulted does, once each");
    }
}
