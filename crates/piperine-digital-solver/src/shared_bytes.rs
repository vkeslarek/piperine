//! [`SharedBytes`]: the bytes of a net's value, on a 16-byte boundary, that equal holders keep once; [`EqualBytes`] joins
//! the equal ones. The bytes of a param net are such (ABI §5): a holder that writes them gets a whole copy of its own,
//! so what another holds never changes under it.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::{Arc, Weak};

use crate::store::Aligned;

/// Bytes on a 16-byte boundary, shared by every clone until one writes.
#[derive(Clone, Debug)]
pub struct SharedBytes(Arc<Aligned>);

impl SharedBytes {
    /// The bytes, to write: this holder's own from here on, a copy when another held them.
    pub(crate) fn bytes_mut(&mut self) -> &mut [u8] {
        Arc::make_mut(&mut self.0).bytes_mut()
    }

    /// Where the bytes are, which two holders of one copy agree on.
    pub(crate) fn address(&self) -> usize {
        self.0.bytes().as_ptr() as usize
    }
}

impl From<&[u8]> for SharedBytes {
    fn from(bytes: &[u8]) -> SharedBytes {
        let mut held = Aligned::zeroed(bytes.len());
        held.bytes_mut().copy_from_slice(bytes);
        SharedBytes(Arc::new(held))
    }
}

impl From<Vec<u8>> for SharedBytes {
    fn from(bytes: Vec<u8>) -> SharedBytes {
        SharedBytes::from(bytes.as_slice())
    }
}

impl Deref for SharedBytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        self.0.bytes()
    }
}

impl PartialEq for SharedBytes {
    fn eq(&self, other: &SharedBytes) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || **self == **other
    }
}

/// The distinct bytes that are held now, by their content. It keeps none of them alive.
///
/// It is an index of what its holders hold and adds nothing to compare, so any two are equal.
#[derive(Clone, Debug, Default)]
pub struct EqualBytes {
    /// The known bytes, by the hash of their content.
    known: HashMap<u64, Vec<Weak<Aligned>>>,
    /// How many hashes `known` may hold before the ones nothing holds any more are dropped.
    room: usize,
}

impl EqualBytes {
    /// The hashes kept before the first look for unheld ones.
    const LEAST_ROOM: usize = 64;

    /// Makes `bytes` the copy already known of their content, when there is one; else they are known them from here on.
    pub fn join(&mut self, bytes: &mut SharedBytes) {
        let mut hasher = DefaultHasher::new();
        bytes.0.bytes().hash(&mut hasher);
        self.drop_unheld();
        let held = self.known.entry(hasher.finish()).or_default();
        held.retain(|known| known.strong_count() > 0);
        match held.iter().filter_map(Weak::upgrade).find(|known| known.bytes() == bytes.0.bytes()) {
            Some(known) => bytes.0 = known,
            None => held.push(Arc::downgrade(&bytes.0)),
        }
    }

    /// Drops the hashes whose bytes nothing holds any more, once they may be half of those known: a param written a new
    /// value at each point of a sweep leaves one a point.
    fn drop_unheld(&mut self) {
        if self.known.len() <= self.room {
            return;
        }
        self.known.retain(|_, held| held.iter().any(|known| known.strong_count() > 0));
        self.room = (2 * self.known.len()).max(EqualBytes::LEAST_ROOM);
    }
}

impl PartialEq for EqualBytes {
    fn eq(&self, _: &EqualBytes) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_nothing_holds_any_more_are_dropped() {
        // a sweep writes one param a new value at each point, and the holder of a value given twice still shares it
        let mut known = EqualBytes::default();
        let mut kept = SharedBytes::from(vec![7; 8]);
        known.join(&mut kept);
        for value in 0..10_000_u64 {
            known.join(&mut SharedBytes::from(value.to_le_bytes().to_vec()));
        }
        assert!(known.known.len() <= EqualBytes::LEAST_ROOM + 1, "{} values", known.known.len());
        let mut again = SharedBytes::from(vec![7; 8]);
        known.join(&mut again);
        assert_eq!(again.address(), kept.address());
    }
}
