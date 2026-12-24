//! The gradients of a run as Python values: the entries of `RunOutcome::gradients` and the word for whether a param has a
//! gradient. The facade `piperine.gradients` builds the classes; a derivative that does not exist crosses as its reason, never
//! as a number.

use piperine_api::{GradientAvailability, GradientEntry, Gradients, NoGradient, NoGradientReason};

/// Why an entry has no number: the code, the text the Rust host prints, and the `cross` and time, the event or the value it names.
pub(crate) type ReasonSections = (String, String, Option<String>, Option<f64>, Option<String>, Option<String>);

/// One entry: stream, instance, time, field, param, and the derivative or the reason it has none.
pub(crate) type EntrySections = (String, String, f64, String, String, Option<f64>, Option<ReasonSections>);

/// The gradients of a run: its entries in the Rust host's order and the names of its derivative columns.
pub(crate) type GradientSections = (Vec<EntrySections>, Vec<String>);

/// The copy of the Rust host's gradient values that crosses to Python.
pub(crate) struct GradientSnapshot;

impl GradientSnapshot {
    /// The sections of `gradients`.
    pub(crate) fn sections(gradients: &Gradients) -> GradientSections {
        let entries = gradients.entries.iter().map(GradientSnapshot::entry).collect();
        (entries, gradients.signal_columns.clone())
    }

    /// The word for whether a param has a gradient: `available`, or why it has none.
    pub(crate) fn availability(availability: GradientAvailability) -> &'static str {
        match availability {
            GradientAvailability::Available => "available",
            GradientAvailability::None(reason) => match reason {
                NoGradientReason::Selects => "selects",
                NoGradientReason::DiscreteOnly => "discrete only",
                NoGradientReason::Structural => "structural",
                NoGradientReason::NotFloat => "not f64",
                NoGradientReason::Excluded => "excluded",
                NoGradientReason::Foreign => "foreign",
            },
        }
    }

    /// The sections of one entry.
    fn entry(entry: &GradientEntry) -> EntrySections {
        let (value, reason) = match &entry.value {
            Ok(value) => (Some(*value), None),
            Err(missing) => (None, Some(GradientSnapshot::reason(missing))),
        };
        (entry.stream.clone(), entry.instance.clone(), entry.time, entry.field.clone(), entry.param.clone(), value, reason)
    }

    /// The sections of the reason an entry has no number.
    fn reason(missing: &NoGradient) -> ReasonSections {
        let (cross, time, event, what) = match missing {
            NoGradient::Grazing { cross, time } => (Some(cross.clone()), Some(*time), None, None),
            NoGradient::EventAppears { event } => (None, None, Some(event.clone()), None),
            NoGradient::NotCarried { what } => (None, None, None, Some(what.clone())),
        };
        (missing.code().to_string(), missing.to_string(), cross, time, event, what)
    }
}
