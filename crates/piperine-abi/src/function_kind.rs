//! The kind of a function (ABI §7.2), defined once for every consumer. The kind
//! is not stored: it is what the function writes.

use crate::shape::specification::{Aspect, FunctionSpecification};

/// Whether a function is analog, digital, or neither (ABI §7.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FunctionKind {
    /// Writes an analog table or the step bound; the analog solver calls it.
    Analog,
    /// Writes a pin; the digital solver calls it.
    Digital,
    /// Writes nothing; no solver calls it.
    Neither,
}

impl FunctionKind {
    /// The kind of a function by what it writes. A function that writes both
    /// sorts is refused when the shape is frozen (rule V8); here the analog
    /// writes decide, so the answer never depends on the order of the writes.
    pub fn of(function: &FunctionSpecification) -> FunctionKind {
        Self::of_aspect_list(function.writes.iter().map(|typed| typed.write.aspect()))
    }

    /// Whether a solve ever calls the function (ABI §7.2): an analog function that writes something other than a
    /// trace. A function that writes nothing is neither kind, and one whose only writes are traces is analog but
    /// never called, because a trace never causes a call (ABI §6.6).
    pub fn is_called(function: &FunctionSpecification) -> bool {
        Self::of(function) == FunctionKind::Analog && function.writes.iter().any(|typed| typed.write.aspect() != Aspect::TraceRecord)
    }

    /// The kind of a function that writes exactly these aspects.
    pub fn of_aspect_list(written: impl IntoIterator<Item = Aspect>) -> FunctionKind {
        let mut kind = FunctionKind::Neither;
        for aspect in written {
            match Self::of_aspect(aspect) {
                FunctionKind::Analog => return FunctionKind::Analog,
                FunctionKind::Digital => kind = FunctionKind::Digital,
                FunctionKind::Neither => {}
            }
        }
        kind
    }

    /// The kind a write of this aspect gives: analog for the analog tables and
    /// `STEP_BOUND`, digital for a pin, neither for an aspect no function writes.
    pub const fn of_aspect(aspect: Aspect) -> FunctionKind {
        match aspect {
            Aspect::TermValue
            | Aspect::TermDelay
            | Aspect::TermKernelValue
            | Aspect::TermSteadyGain
            | Aspect::TermResponse
            | Aspect::LimitValue
            | Aspect::LimitProposed
            | Aspect::SmallSignalSourceStrength
            | Aspect::CrossingValue
            | Aspect::OperatingPointVariableValue
            | Aspect::TraceRecord
            | Aspect::StepBound => FunctionKind::Analog,
            Aspect::DiscretePinValue | Aspect::EventPinFired => FunctionKind::Digital,
            _ => FunctionKind::Neither,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::index::{DiscretePinIndex, EventPinIndex, LimitIndex, TermIndex, TraceIndex};
    use crate::shape::specification::Write;

    /// A function that writes one `f64` of each given write.
    struct WritingFunction;

    impl WritingFunction {
        fn function(writes: &[Write]) -> FunctionSpecification<'static> {
            let mut function = FunctionSpecification::new("f");
            for write in writes {
                function.write::<f64>(*write);
            }
            function
        }

        fn kind(writes: &[Write]) -> FunctionKind {
            let mut function = FunctionSpecification::new("f");
            for write in writes {
                function.write::<f64>(*write);
            }
            FunctionKind::of(&function)
        }
    }

    #[test]
    fn a_function_is_analog_digital_or_neither_by_what_it_writes() {
        let analog = [
            Write::term_value(TermIndex::at(0)),
            Write::term_delay(TermIndex::at(0)),
            Write::limit_value(LimitIndex::at(0)),
            Write::limit_proposed(LimitIndex::at(0)),
            Write::small_signal_source_strength(crate::shape::index::SmallSignalSourceIndex::at(0)),
            Write::crossing_value(crate::shape::index::CrossingIndex::at(0)),
            Write::operating_point_variable_value(crate::shape::index::OperatingPointVariableIndex::at(0)),
            Write::trace_record(TraceIndex::at(0)),
            Write::step_bound(),
        ];
        for write in analog {
            assert_eq!(WritingFunction::kind(&[write]), FunctionKind::Analog, "{:?}", write.aspect());
        }
        let digital = [Write::discrete_pin_value(DiscretePinIndex::at(0)), Write::event_pin_fired(EventPinIndex::at(0))];
        for write in digital {
            assert_eq!(WritingFunction::kind(&[write]), FunctionKind::Digital, "{:?}", write.aspect());
        }
        assert_eq!(WritingFunction::kind(&[]), FunctionKind::Neither);
    }

    #[test]
    fn a_function_whose_only_write_is_a_trace_is_analog() {
        assert_eq!(WritingFunction::kind(&[Write::trace_record(TraceIndex::at(1))]), FunctionKind::Analog);
    }

    #[test]
    fn a_function_is_called_unless_it_writes_nothing_or_only_traces() {
        assert!(!FunctionKind::is_called(&FunctionSpecification::new("f")));
        assert!(!FunctionKind::is_called(&WritingFunction::function(&[Write::trace_record(TraceIndex::at(0))])));
        assert!(FunctionKind::is_called(&WritingFunction::function(&[Write::trace_record(TraceIndex::at(0)), Write::step_bound()])));
        assert!(FunctionKind::is_called(&WritingFunction::function(&[Write::term_value(TermIndex::at(0))])));
        assert!(!FunctionKind::is_called(&WritingFunction::function(&[Write::discrete_pin_value(DiscretePinIndex::at(0))])));
    }

    #[test]
    fn a_function_that_only_reads_is_neither() {
        let mut function = FunctionSpecification::new("f");
        function.read::<f64>(crate::shape::specification::Read::time());
        assert_eq!(FunctionKind::of(&function), FunctionKind::Neither);
    }

    #[test]
    fn the_analog_writes_decide_when_both_sorts_are_written() {
        let both = [Write::discrete_pin_value(DiscretePinIndex::at(0)), Write::term_value(TermIndex::at(0))];
        assert_eq!(WritingFunction::kind(&both), FunctionKind::Analog);
        assert_eq!(WritingFunction::kind(&[both[1], both[0]]), FunctionKind::Analog);
    }
}
