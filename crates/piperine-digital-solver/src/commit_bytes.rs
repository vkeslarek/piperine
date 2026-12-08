//! `CommitBytes`: the bytes of one commit, held inline when they are few.
//!
//! Most commits carry a pin of a few bytes; holding up to sixteen of them inside the commit spares the queue an
//! allocation per commit. Longer bytes go on the heap. Two `CommitBytes` are equal when their bytes are, whatever
//! their storage.

use std::fmt;
use std::ops::Deref;

/// The most bytes held inline.
const INLINE_BYTES: usize = 16;

/// Where the bytes of a commit are held.
#[derive(Clone)]
enum Storage {
    /// The first `length` bytes of `bytes`.
    Inline {
        /// How many bytes are in use.
        length: u8,
        /// The bytes, the unused ones zero.
        bytes: [u8; INLINE_BYTES],
    },
    /// More than sixteen bytes.
    Heap(Vec<u8>),
}

/// The bytes of one commit: up to sixteen inline, more on the heap.
#[derive(Clone)]
pub struct CommitBytes {
    /// Where they are held.
    storage: Storage,
}

impl CommitBytes {
    /// A copy of `bytes`: inline when they fit.
    pub fn copied(bytes: &[u8]) -> CommitBytes {
        if bytes.len() > INLINE_BYTES {
            return CommitBytes { storage: Storage::Heap(bytes.to_vec()) };
        }
        let mut inline = [0; INLINE_BYTES];
        inline[..bytes.len()].copy_from_slice(bytes);
        CommitBytes { storage: Storage::Inline { length: bytes.len() as u8, bytes: inline } }
    }

    /// Whether the bytes are held inline, with no allocation of their own.
    pub fn is_inline(&self) -> bool {
        matches!(self.storage, Storage::Inline { .. })
    }
}

impl Deref for CommitBytes {
    type Target = [u8];

    /// The bytes in use.
    fn deref(&self) -> &[u8] {
        match &self.storage {
            Storage::Inline { length, bytes } => &bytes[..usize::from(*length)],
            Storage::Heap(bytes) => bytes,
        }
    }
}

impl From<&[u8]> for CommitBytes {
    /// A copy of `bytes`.
    fn from(bytes: &[u8]) -> CommitBytes {
        CommitBytes::copied(bytes)
    }
}

impl From<Vec<u8>> for CommitBytes {
    /// The bytes of `bytes`: inline when they fit, else the vector itself.
    fn from(bytes: Vec<u8>) -> CommitBytes {
        if bytes.len() > INLINE_BYTES {
            return CommitBytes { storage: Storage::Heap(bytes) };
        }
        CommitBytes::copied(&bytes)
    }
}

impl PartialEq for CommitBytes {
    /// Equal bytes, whatever their storage.
    fn eq(&self, other: &CommitBytes) -> bool {
        **self == **other
    }
}

impl Eq for CommitBytes {}

impl fmt::Debug for CommitBytes {
    /// The bytes, as a slice prints.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, formatter)
    }
}

#[cfg(test)]
mod tests {
    use super::CommitBytes;

    #[test]
    fn sixteen_bytes_are_inline() {
        let bytes: Vec<u8> = (1..=16).collect();
        let held = CommitBytes::copied(&bytes);
        assert!(held.is_inline());
        assert_eq!(&*held, &bytes[..]);
        assert!(CommitBytes::copied(&[]).is_inline(), "no bytes, as an arming commits, are inline");
    }

    #[test]
    fn seventeen_are_on_the_heap() {
        let bytes: Vec<u8> = (1..=17).collect();
        let held = CommitBytes::from(bytes.clone());
        assert!(!held.is_inline());
        assert_eq!(&*held, &bytes[..]);
    }

    #[test]
    fn equal_bytes_are_equal_whatever_their_storage() {
        let short = [7u8, 8];
        assert_eq!(CommitBytes::copied(&short), CommitBytes::from(short.to_vec()));
        assert_ne!(CommitBytes::copied(&short), CommitBytes::copied(&[7, 9]));
        assert_ne!(CommitBytes::copied(&short), CommitBytes::copied(&[7]));
        let long: Vec<u8> = (0..40).collect();
        assert_eq!(CommitBytes::copied(&long), CommitBytes::from(long.clone()));
        assert_ne!(CommitBytes::copied(&long[..16]), CommitBytes::copied(&long[..17]));
    }
}
