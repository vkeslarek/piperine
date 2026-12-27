//! A table by declaration or expression whose copies share their entries: [`SharedTable`].
//!
//! Elaboration copies the bindings at each step that adds a name to them (a param folded over the ones before it, a frame, a loop
//! variable), so what a copy costs is paid once for each name. A table is a tree over the bits of its keys that no change writes: a
//! changed table is new along the path to the entry and shares every other part with the one it came from. A copy costs nothing, one
//! entry costs the depth of the tree, and a join costs the parts in which the two tables differ. The shape follows from the keys
//! alone, whatever the order they came in, and the entries are read in the order of the keys.

use std::rc::Rc;

use crate::pom::{BodyExpressionId, DeclarationId};

/// What a table is by: an identifier that is a number.
pub(super) trait TableKey: Copy + PartialEq {
    /// The number of the identifier; two identifiers have one order, that of their numbers.
    fn number(self) -> u32;
}

impl TableKey for DeclarationId {
    fn number(self) -> u32 {
        self.0
    }
}

impl TableKey for BodyExpressionId {
    fn number(self) -> u32 {
        self.0
    }
}

/// A part of a table.
#[derive(Debug, PartialEq)]
enum KeyedPart<K, V> {
    /// One entry.
    Entry {
        /// What it is by.
        key: K,
        /// What it holds.
        value: V,
    },
    /// The entries whose keys are equal above the bit `bit`, as those of `prefix` are, and differ in it.
    Fork {
        /// The common bits of the keys, zero from `bit` down.
        prefix: u32,
        /// The highest bit the keys differ in, alone in its word.
        bit: u32,
        /// The entries without the bit.
        low: Rc<KeyedPart<K, V>>,
        /// The entries with the bit.
        high: Rc<KeyedPart<K, V>>,
    },
}

impl<K: TableKey, V: Clone> KeyedPart<K, V> {
    /// One entry.
    fn entry(key: K, value: V) -> Rc<Self> {
        Rc::new(KeyedPart::Entry { key, value })
    }

    /// The key bits that name the part: those of its entry, or those common to its entries.
    fn prefix(&self) -> u32 {
        match self {
            KeyedPart::Entry { key, .. } => key.number(),
            KeyedPart::Fork { prefix, .. } => *prefix,
        }
    }

    /// The bits of `number` above `bit`.
    fn above(number: u32, bit: u32) -> u32 {
        number & !(bit | (bit - 1))
    }

    /// Two parts with no common key prefix, as one.
    fn fork(one: Rc<Self>, other: Rc<Self>) -> Rc<Self> {
        let (first, second) = (one.prefix(), other.prefix());
        let bit = 1u32 << (first ^ second).ilog2();
        let (low, high) = if first & bit == 0 { (one, other) } else { (other, one) };
        Rc::new(KeyedPart::Fork { prefix: Self::above(first, bit), bit, low, high })
    }

    /// `part` with `value` at `key`, in place of what it held there.
    fn with(part: &Rc<Self>, key: K, value: V) -> Rc<Self> {
        match &**part {
            KeyedPart::Entry { key: held, .. } if *held == key => Self::entry(key, value),
            KeyedPart::Fork { prefix, bit, low, high } if Self::above(key.number(), *bit) == *prefix => {
                let (low, high) = if key.number() & bit == 0 { (Self::with(low, key, value), Rc::clone(high)) } else { (Rc::clone(low), Self::with(high, key, value)) };
                Rc::new(KeyedPart::Fork { prefix: *prefix, bit: *bit, low, high })
            }
            _ => Self::fork(Rc::clone(part), Self::entry(key, value)),
        }
    }

    /// `part` without the entry at `key`; `None` when it held no other.
    fn without(part: &Rc<Self>, key: K) -> Option<Rc<Self>> {
        match &**part {
            KeyedPart::Entry { key: held, .. } => (*held != key).then(|| Rc::clone(part)),
            KeyedPart::Fork { prefix, bit, low, high } => {
                let (kept, changed, is_low) = if key.number() & bit == 0 { (high, low, true) } else { (low, high, false) };
                let Some(changed) = Self::without(changed, key) else { return Some(Rc::clone(kept)) };
                let (low, high) = if is_low { (changed, Rc::clone(kept)) } else { (Rc::clone(kept), changed) };
                Some(Rc::new(KeyedPart::Fork { prefix: *prefix, bit: *bit, low, high }))
            }
        }
    }

    /// The value at `key`.
    fn get(&self, key: K) -> Option<&V> {
        let mut at = self;
        loop {
            match at {
                KeyedPart::Entry { key: held, value } => return (*held == key).then_some(value),
                KeyedPart::Fork { bit, low, high, .. } => at = if key.number() & bit == 0 { low } else { high },
            }
        }
    }

    /// The fork of `low` and `high` at `prefix` and `bit`: `part` when those are its halves.
    fn same_or_fork(part: &Rc<Self>, (prefix, bit): (u32, u32), low: Rc<Self>, high: Rc<Self>) -> Rc<Self> {
        match &**part {
            KeyedPart::Fork { low: held_low, high: held_high, .. } if Rc::ptr_eq(&low, held_low) && Rc::ptr_eq(&high, held_high) => Rc::clone(part),
            _ => Rc::new(KeyedPart::Fork { prefix, bit, low, high }),
        }
    }

    /// The entries of `one` and of `other`, `other` winning where both have a key: `other` itself when it has every key of `one`,
    /// so tables joined again and again go on sharing. A part the two share is not entered. `steps` counts the pairs of parts compared.
    fn joined(one: &Rc<Self>, other: &Rc<Self>, steps: &mut usize) -> Rc<Self> {
        *steps += 1;
        if Rc::ptr_eq(one, other) {
            return Rc::clone(other);
        }
        match (&**one, &**other) {
            (KeyedPart::Entry { key, value }, _) => if other.get(*key).is_some() { Rc::clone(other) } else { Self::with(other, *key, value.clone()) },
            (_, KeyedPart::Entry { key, value }) => Self::with(one, *key, value.clone()),
            (KeyedPart::Fork { prefix: first, bit: upper, low, high }, KeyedPart::Fork { prefix: second, bit: lower, low: other_low, high: other_high }) => {
                if first == second && upper == lower {
                    let (low, high) = (Self::joined(low, other_low, steps), Self::joined(high, other_high, steps));
                    return Self::same_or_fork(other, (*first, *upper), low, high);
                }
                if upper > lower && Self::above(*second, *upper) == *first {
                    let (low, high) = if second & upper == 0 { (Self::joined(low, other, steps), Rc::clone(high)) } else { (Rc::clone(low), Self::joined(high, other, steps)) };
                    return Rc::new(KeyedPart::Fork { prefix: *first, bit: *upper, low, high });
                }
                if lower > upper && Self::above(*first, *lower) == *second {
                    let (low, high) = if first & lower == 0 { (Self::joined(one, other_low, steps), Rc::clone(other_high)) } else { (Rc::clone(other_low), Self::joined(one, other_high, steps)) };
                    return Self::same_or_fork(other, (*second, *lower), low, high);
                }
                Self::fork(Rc::clone(one), Rc::clone(other))
            }
        }
    }
}

/// A value for each of some keys; a copy shares the entries (see the module documentation).
#[derive(Debug, PartialEq)]
pub(super) struct SharedTable<K, V> {
    /// Every entry; `None` when there is none.
    root: Option<Rc<KeyedPart<K, V>>>,
}

impl<K, V> Clone for SharedTable<K, V> {
    fn clone(&self) -> Self {
        SharedTable { root: self.root.clone() }
    }
}

impl<K, V> Default for SharedTable<K, V> {
    fn default() -> Self {
        SharedTable { root: None }
    }
}

impl<K: TableKey, V: Clone> SharedTable<K, V> {
    /// Whether `self` and `other` hold the very same entries: one is a copy of the other and neither changed.
    pub(super) fn is(&self, other: &SharedTable<K, V>) -> bool {
        match (&self.root, &other.root) {
            (Some(one), Some(other)) => Rc::ptr_eq(one, other),
            (one, other) => one.is_none() && other.is_none(),
        }
    }

    /// Whether it has no entry.
    pub(super) fn is_empty(&self) -> bool {
        self.root.is_none()
    }

    /// The value at `key`.
    pub(super) fn get(&self, key: K) -> Option<&V> {
        self.root.as_ref()?.get(key)
    }

    /// Puts `value` at `key`, in place of the one there.
    pub(super) fn insert(&mut self, key: K, value: V) {
        self.root = Some(match &self.root {
            Some(root) => KeyedPart::with(root, key, value),
            None => KeyedPart::entry(key, value),
        });
    }

    /// Takes the entry at `key` out; what it held.
    pub(super) fn remove(&mut self, key: K) -> Option<V> {
        let root = self.root.as_ref()?;
        let held = root.get(key)?.clone();
        self.root = KeyedPart::without(root, key);
        Some(held)
    }

    /// Adds the entries of `other`, which win where both have a key; how many pairs of parts were compared.
    pub(super) fn extend(&mut self, other: &SharedTable<K, V>) -> usize {
        let mut steps = 0;
        self.root = match (&self.root, &other.root) {
            (Some(one), Some(other)) => Some(KeyedPart::joined(one, other, &mut steps)),
            (one, other) => other.clone().or_else(|| one.clone()),
        };
        steps
    }

    /// The entries, in the order of their keys.
    pub(super) fn iter(&self) -> SharedTableEntries<'_, K, V> {
        SharedTableEntries { pending: self.root.as_deref().into_iter().collect() }
    }
}

/// The entries of a [`SharedTable`], in the order of their keys.
pub(super) struct SharedTableEntries<'t, K, V> {
    /// The parts not read yet, the next one last.
    pending: Vec<&'t KeyedPart<K, V>>,
}

impl<'t, K: Copy, V> Iterator for SharedTableEntries<'t, K, V> {
    type Item = (K, &'t V);

    fn next(&mut self) -> Option<(K, &'t V)> {
        loop {
            match self.pending.pop()? {
                KeyedPart::Entry { key, value } => return Some((*key, value)),
                KeyedPart::Fork { low, high, .. } => self.pending.extend([&**high, &**low]),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// How many entries the tables of the counted tests have.
    const ENTRIES: u32 = 10_000;

    /// A table beside the ordered map it must agree with.
    #[derive(Clone, Default)]
    struct Compared {
        table: SharedTable<DeclarationId, u32>,
        map: BTreeMap<DeclarationId, u32>,
    }

    impl Compared {
        /// The entries at each of `keys`, with the value `value`.
        fn of(keys: impl Iterator<Item = u32>, value: u32) -> Compared {
            let mut compared = Compared::default();
            for key in keys {
                compared.insert(key, value);
            }
            compared
        }

        /// The keys a table is made with: near and far apart, the ends of the range among them, in no order.
        fn unordered_keys() -> impl Iterator<Item = u32> {
            (0..400u32).map(|step| step.wrapping_mul(2_654_435_761) >> (step % 23)).chain([0, 1, u32::MAX, 1 << 31, (1 << 31) - 1])
        }

        /// Puts `value` at `key` in both.
        fn insert(&mut self, key: u32, value: u32) {
            self.table.insert(DeclarationId(key), value);
            self.map.insert(DeclarationId(key), value);
        }

        /// Asserts that both hold the same entries in the same order.
        fn agrees(&self) {
            let held: Vec<(DeclarationId, u32)> = self.table.iter().map(|(key, value)| (key, *value)).collect();
            let expected: Vec<(DeclarationId, u32)> = self.map.iter().map(|(key, value)| (*key, *value)).collect();
            assert_eq!(held, expected);
        }
    }

    /// A table holds what an ordered map holds after the same insertions, replacements and removals, and reads it in the same order.
    #[test]
    fn a_shared_table_holds_what_an_ordered_map_holds() {
        let mut compared = Compared::of(Compared::unordered_keys(), 1);
        for key in Compared::unordered_keys().step_by(3) {
            compared.insert(key, 2);
        }
        compared.agrees();
        for key in Compared::unordered_keys().step_by(2).chain([77]) {
            assert_eq!(compared.table.remove(DeclarationId(key)), compared.map.remove(&DeclarationId(key)));
            assert_eq!(compared.table.get(DeclarationId(key)), None);
        }
        compared.agrees();
        for key in Compared::unordered_keys() {
            assert_eq!(compared.table.get(DeclarationId(key)), compared.map.get(&DeclarationId(key)));
            compared.table.remove(DeclarationId(key));
        }
        assert!(compared.table.is_empty());
    }

    /// Two tables with the same entries are equal, whatever the order they came in, and a change of a copy leaves the table it was
    /// copied from as it was.
    #[test]
    fn a_copy_changes_alone_and_equal_entries_make_equal_tables() {
        let forward = Compared::of(0..300, 1);
        let backward = Compared::of((0..300).rev(), 1);
        assert_eq!(forward.table, backward.table);
        let mut copy = forward.clone();
        copy.insert(7, 9);
        assert_ne!(forward.table, copy.table);
        forward.agrees();
        copy.agrees();
    }

    /// A join has the entries of both tables, and the second one's value where both have a key, for tables that are apart, one inside
    /// the other, and interleaved.
    #[test]
    fn a_join_has_both_tables_and_the_second_one_wins() {
        let tables = [Compared::default(), Compared::of(0..100, 1), Compared::of(50..60, 2), Compared::of((0..500).step_by(7), 3), Compared::of(1_000..1_100, 4), Compared::of(Compared::unordered_keys(), 5), Compared::of([64].into_iter(), 6)];
        for one in &tables {
            for other in &tables {
                let mut joined = one.clone();
                joined.table.extend(&other.table);
                joined.map.extend(other.map.iter().map(|(key, value)| (*key, *value)));
                joined.agrees();
            }
        }
    }

    /// A join of a long table with a copy of it that has one more entry compares the parts on the path to that entry, not every entry:
    /// what makes a chain of params, each folded over the ones before it, cost its length.
    #[test]
    fn a_join_with_a_changed_copy_costs_the_change() {
        let before = Compared::of(0..ENTRIES, 1);
        let mut after = before.clone();
        after.insert(ENTRIES, 1);
        let mut joined = before.table.clone();
        let steps = joined.extend(&after.table);
        assert!(steps <= 2 * u32::BITS as usize, "{steps} steps for one entry of difference");
        assert_eq!(joined, after.table);
        assert_eq!(joined.extend(&after.table), 1, "a table joined with itself is not entered");
    }
}
