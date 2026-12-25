//! What a host names about a device: a run-time [`IntrospectValue`] (the kind a host
//! writes to a parameter between or during a run). What a model declares about itself —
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
