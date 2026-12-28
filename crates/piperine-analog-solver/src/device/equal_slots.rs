//! [`EqualSlots`]: the distinct bytes of the slots that hold a param net, by their content. Instances whose params hold
//! the same values read one copy of them; a slot that is written gets a whole copy of its own first, or the one another
//! slot already holds with the same bytes.

use std::collections::HashMap;
use std::fmt;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Weak};

/// The distinct bytes held now. It keeps none of them alive.
#[derive(Default)]
pub(crate) struct EqualSlots(HashMap<u64, Vec<Weak<[u8]>>>);

/// It is an index of what the slots hold, and no state of the assembly: its text says none of it.
impl fmt::Debug for EqualSlots {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("EqualSlots")
    }
}

impl EqualSlots {
    /// Makes `bytes` the copy already known of their content, when there is one; else they are known them from here on.
    pub(crate) fn join(&mut self, bytes: &mut Arc<[u8]>) {
        let mut hasher = DefaultHasher::new();
        bytes.hash(&mut hasher);
        let held = self.0.entry(hasher.finish()).or_default();
        held.retain(|known| known.strong_count() > 0);
        match held.iter().filter_map(Weak::upgrade).find(|known| **known == **bytes) {
            Some(known) => *bytes = known,
            None => held.push(Arc::downgrade(bytes)),
        }
    }
}
