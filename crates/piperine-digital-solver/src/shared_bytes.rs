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
pub struct EqualBytes(HashMap<u64, Vec<Weak<Aligned>>>);

impl EqualBytes {
    /// Makes `bytes` the copy already known of their content, when there is one; else they are known them from here on.
    pub fn join(&mut self, bytes: &mut SharedBytes) {
        let mut hasher = DefaultHasher::new();
        bytes.0.bytes().hash(&mut hasher);
        let held = self.0.entry(hasher.finish()).or_default();
        held.retain(|known| known.strong_count() > 0);
        match held.iter().filter_map(Weak::upgrade).find(|known| known.bytes() == bytes.0.bytes()) {
            Some(known) => bytes.0 = known,
            None => held.push(Arc::downgrade(&bytes.0)),
        }
    }
}

impl PartialEq for EqualBytes {
    fn eq(&self, _: &EqualBytes) -> bool {
        true
    }
}
