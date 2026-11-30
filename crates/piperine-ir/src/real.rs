//! `IrReal`: an `f64` that is stored, compared and serialized by its bit pattern.
//!
//! `NaN` and the infinities are values of the IR (`inf` is a prelude constant);
//! JSON cannot write them as numbers, and `==` on `f64` would make `-0.0` equal
//! `0.0` and `NaN` unequal to itself. Bits make equality and the round trip exact.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An IR real whose equality, hash and serialization preserve the exact `f64` bit pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IrReal(u64);

impl IrReal {
    /// Stores a real value without changing its bit pattern.
    pub fn new(value: f64) -> Self {
        IrReal(value.to_bits())
    }

    /// Recovers the real value from its stored bit pattern.
    pub fn get(self) -> f64 {
        f64::from_bits(self.0)
    }

    /// The bit pattern, as serialized.
    pub fn bits(self) -> u64 {
        self.0
    }
}

impl From<f64> for IrReal {
    /// Stores the input real with its original bit pattern.
    fn from(value: f64) -> Self {
        IrReal::new(value)
    }
}

impl Serialize for IrReal {
    /// Serializes the stored bit pattern as an unsigned integer.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u64(self.0)
    }
}

impl<'de> Deserialize<'de> for IrReal {
    /// Deserializes an unsigned integer as the stored bit pattern.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        u64::deserialize(deserializer).map(IrReal)
    }
}
