//! `CommitBytes`: the bytes of one commit, held inline when they are few.
//!
//! Most commits carry a pin of a few bytes; holding up to sixteen of them inside the commit spares the queue an
//! allocation per commit. Longer bytes go on the heap, in a buffer `SpareBytes` hands out and takes back, so a run
//! that keeps committing them allocates none once its buffers are made. Two `CommitBytes` are equal when their bytes
//! are, whatever their storage.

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

/// The emptied buffers of the commits held on the heap that left the queue, for the next ones: a commit too long to be
/// held inline takes one, and gives it back when it is applied or dropped. A clone is an empty set: a checkpoint is a
/// copy of the commits, never of the queue's room.
#[derive(Debug, Default)]
pub struct SpareBytes {
    /// The buffers, each emptied.
    buffers: Vec<Vec<u8>>,
}

impl Clone for SpareBytes {
    /// An empty set: the copy holds no buffer.
    fn clone(&self) -> SpareBytes {
        SpareBytes::default()
    }
}

impl SpareBytes {
    /// The most buffers kept: the buffers of what a run keeps pending at once, so that bytes made elsewhere and given
    /// back (a checkpoint's copy) cannot grow the set without bound.
    const KEPT: usize = 64;

    /// A copy of `bytes`: inline when they fit, else in a kept buffer, a new one only when none is left.
    pub fn copy(&mut self, bytes: &[u8]) -> CommitBytes {
        if bytes.len() <= INLINE_BYTES {
            return CommitBytes::copied(bytes);
        }
        let mut buffer = self.buffers.pop().unwrap_or_default();
        buffer.extend_from_slice(bytes);
        CommitBytes { storage: Storage::Heap(buffer) }
    }

    /// Takes back the buffer of `bytes`, emptied, when they were held on the heap.
    pub fn give_back(&mut self, bytes: CommitBytes) {
        if let Storage::Heap(mut buffer) = bytes.storage
            && self.buffers.len() < SpareBytes::KEPT
        {
            buffer.clear();
            self.buffers.push(buffer);
        }
    }

    /// How many buffers are kept (a diagnostic).
    pub fn len(&self) -> usize {
        self.buffers.len()
    }

    /// Whether no buffer is kept.
    pub fn is_empty(&self) -> bool {
        self.buffers.is_empty()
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
    use super::{CommitBytes, SpareBytes};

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

    #[test]
    fn a_buffer_given_back_is_the_next_long_commits() {
        let mut spares = SpareBytes::default();
        let long: Vec<u8> = (0..40).collect();
        let first = spares.copy(&long);
        assert!(!first.is_inline());
        assert_eq!(&*first, &long[..]);
        let room = first.as_ptr();
        spares.give_back(first);
        assert_eq!(spares.len(), 1);
        let second = spares.copy(&long[..20]);
        assert_eq!(&*second, &long[..20]);
        assert_eq!(second.as_ptr(), room, "the kept buffer is reused");
        assert!(spares.is_empty());
        let short = spares.copy(&[1, 2]);
        spares.give_back(short);
        assert!(spares.is_empty(), "inline bytes have no buffer to give back");
    }
}
