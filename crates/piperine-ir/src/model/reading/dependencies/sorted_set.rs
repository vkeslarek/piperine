//! A set held as its sorted elements: what the dependency walk reads of a value is cloned, hashed, compared and tested for
//! containment at every expression, each one pass over one slice here.

/// A set of small values, iterated in ascending order.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct SortedSet<T> {
    /// The elements, ascending, each once.
    elements: Vec<T>,
}

impl<T> Default for SortedSet<T> {
    fn default() -> Self {
        SortedSet::new()
    }
}

impl<T> SortedSet<T> {
    /// The empty set, which allocates nothing.
    pub(super) const fn new() -> Self {
        SortedSet { elements: Vec::new() }
    }

    /// The elements, ascending.
    pub(super) fn iter(&self) -> std::slice::Iter<'_, T> {
        self.elements.iter()
    }

}

impl<T: Ord + Copy> SortedSet<T> {
    /// Add `element`; whether it was not held.
    pub(super) fn insert(&mut self, element: T) -> bool {
        match self.elements.binary_search(&element) {
            Ok(_) => false,
            Err(at) => {
                self.elements.insert(at, element);
                true
            }
        }
    }

    /// Whether every element of this set is one of `other`.
    pub(super) fn is_subset(&self, other: &SortedSet<T>) -> bool {
        if self.elements.len() > other.elements.len() {
            return false;
        }
        if self.elements == other.elements {
            return true;
        }
        let mut rest = other.elements.as_slice();
        self.elements.iter().all(|element| match rest.binary_search(element) {
            Ok(at) => {
                rest = &rest[at + 1..];
                true
            }
            Err(_) => false,
        })
    }

    /// Add every element of `other`.
    pub(super) fn merge(&mut self, other: &SortedSet<T>) {
        self.merge_slice(&other.elements);
    }

    /// Add every element of `other`, ascending and each once.
    fn merge_slice(&mut self, other: &[T]) {
        let (Some(first), Some(last)) = (other.first(), self.elements.last()) else {
            self.elements.extend_from_slice(other);
            return;
        };
        if last < first {
            self.elements.extend_from_slice(other);
            return;
        }
        let mine = std::mem::take(&mut self.elements);
        self.elements.reserve(mine.len() + other.len());
        let (mut left, mut right) = (mine.as_slice(), other);
        while let (Some(here), Some(there)) = (left.first(), right.first()) {
            let next = *here.min(there);
            if *here == next {
                left = &left[1..];
            }
            if *there == next {
                right = &right[1..];
            }
            self.elements.push(next);
        }
        self.elements.extend_from_slice(left);
        self.elements.extend_from_slice(right);
    }
}

impl<'a, T: Ord + Copy + 'a> Extend<&'a T> for SortedSet<T> {
    fn extend<I: IntoIterator<Item = &'a T>>(&mut self, elements: I) {
        self.extend(elements.into_iter().copied());
    }
}

impl<T: Ord + Copy> Extend<T> for SortedSet<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, elements: I) {
        let mut added: Vec<T> = elements.into_iter().collect();
        added.sort_unstable();
        added.dedup();
        self.merge_slice(&added);
    }
}

impl<T: Ord + Copy> FromIterator<T> for SortedSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(elements: I) -> Self {
        let mut set = SortedSet::new();
        set.extend(elements);
        set
    }
}

impl<T> IntoIterator for SortedSet<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.elements.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a SortedSet<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.elements.iter()
    }
}
