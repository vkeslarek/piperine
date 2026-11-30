//! What a host names about a device: a run-time [`IntrospectValue`] (the kind a host
//! writes to a parameter between or during a run) and the [`ProbeSelection`] of
//! the device state a transient records. What a model declares about itself —
//! its parameters, units, defaults, terminals, observables — is its shape
//! (`piperine_abi::shape`), not a descriptor here.

/// A runtime parameter, query, or operating-variable value.
#[derive(Debug, Clone, PartialEq)]
pub enum IntrospectValue {
    /// A real value.
    Real(f64),
    /// An integer value.
    Integer(i64),
    /// A Boolean value.
    Boolean(bool),
    /// A text value.
    Text(String),
    /// The exact bytes of a pin: a composite, or an integer an `f64` cannot hold.
    Bytes(Vec<u8>),
}

impl IntrospectValue {
    /// The kind this value carries.
    pub fn kind(&self) -> ValueKind {
        match self {
            IntrospectValue::Real(_) => ValueKind::Real,
            IntrospectValue::Integer(_) => ValueKind::Integer,
            IntrospectValue::Boolean(_) => ValueKind::Boolean,
            IntrospectValue::Text(_) => ValueKind::Text,
            IntrospectValue::Bytes(_) => ValueKind::Bytes,
        }
    }

    /// The value as `f64` when it is `Real` or `Integer`.
    /// Kept for a host that reads an introspected value as a real (`piperine-parity` `tests/source_generics.rs`).
    pub fn as_real(&self) -> Option<f64> {
        match self {
            IntrospectValue::Real(v) => Some(*v),
            IntrospectValue::Integer(v) => Some(*v as f64),
            _ => None,
        }
    }
}

/// The type a [`IntrospectValue`] takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValueKind {
    /// A real value.
    Real,
    /// An integer value.
    Integer,
    /// A Boolean value.
    Boolean,
    /// A text value.
    Text,
    /// An exact byte representation.
    Bytes,
}

/// Per-device observable requests for transient recording (ABI-33). Each
/// entry is `(device_label, observable_name)`; the analysis driver filters
/// `collect_device_banks` to record only the requested observables. An
/// empty selection records nothing — today's default-off behavior. The
/// global `TransientAnalysisOptions::record_device_state = true` remains
/// the "record every observable on every device" shorthand.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProbeSelection {
    /// `(device_label, observable_name)` pairs.
    pub requests: Vec<(String, String)>,
}

impl ProbeSelection {
    /// An empty selection, recording no device observables.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add one `(device_label, observable_name)` request.
    pub fn request(mut self, device_label: impl Into<String>, observable: impl Into<String>) -> Self {
        self.requests.push((device_label.into(), observable.into()));
        self
    }

    /// Whether `device_label`/`observable_name` was requested.
    pub fn contains(&self, device_label: &str, observable_name: &str) -> bool {
        self.requests
            .iter()
            .any(|(d, o)| d == device_label && o == observable_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_selection_default_empty_and_contains_check_works() {
        // ABI-33: an empty `ProbeSelection` is the default-off recording
        // mode (no device/observable pairs requested). `contains` is the
        // per-(device, observable) lookup the analysis driver uses to
        // filter `collect_device_banks`.
        let sel = ProbeSelection::new();
        assert!(sel.requests.is_empty());
        assert!(!sel.contains("r1", "i"));

        let sel = ProbeSelection::new()
            .request("r1", "i(p,n)")
            .request("c1", "ddt[0]");
        assert_eq!(sel.requests.len(), 2);
        assert!(sel.contains("r1", "i(p,n)"));
        assert!(sel.contains("c1", "ddt[0]"));
        assert!(!sel.contains("r1", "ddt[0]"));
        assert!(!sel.contains("c1", "i(p,n)"));
        assert!(!sel.contains("missing", "i(p,n)"));
    }
}
