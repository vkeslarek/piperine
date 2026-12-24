//! One array net (part II §5.1.8, ABI §4.2, §5.1): `count` elements of one layout whose
//! storage is proportional to the elements written, never to `count`.
//!
//! An element no commit has written reads the array's initial bytes and its `PREVIOUS` is the same bytes; it is
//! `CHANGED` only in the microstep of the initial commit (part IV §13 rule 6), which stamps the array once instead of
//! materializing every element. A written element keeps its value, the value before its last change, and the
//! microstep of that change.

use std::collections::BTreeMap;

use crate::tangent::leaves::RealBytes;

/// What every element of an array holds before it is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArrayInitialValue {
    /// One element's bytes, repeated: `[x; K]`.
    Repeat(Vec<u8>),
    /// Every element's bytes, one after the other: `[a, b, c]`.
    Each(Vec<u8>),
}

impl ArrayInitialValue {
    /// The init a net of `size`-byte elements carries in `bytes`: one element's bytes repeat, `count` elements' bytes
    /// are each given, and nothing is all zero (ABI §4.2).
    pub fn of(bytes: &[u8], size: u32) -> ArrayInitialValue {
        match bytes.len() {
            0 => ArrayInitialValue::Repeat(vec![0; size as usize]),
            n if n == size as usize => ArrayInitialValue::Repeat(bytes.to_vec()),
            _ => ArrayInitialValue::Each(bytes.to_vec()),
        }
    }
}

/// One element that has been written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementState {
    value: Vec<u8>,
    previous: Vec<u8>,
    /// The microstep of the last change.
    changed_at: u64,
}

/// What a write of one element replaced, kept to undo it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ElementUndo {
    /// The net of the array.
    pub(crate) net: u32,
    /// The element written.
    pub(crate) element: u64,
    /// The element before the write; `None` when it had never been written.
    before: Option<ElementState>,
}

/// One array net: its shape, its initial value and the elements written so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SparseArray {
    count: u64,
    size: u32,
    initial_value: ArrayInitialValue,
    written: BTreeMap<u64, ElementState>,
    /// The microstep the initial commit lands in: every element not written since reads as changed there.
    initial_changed_at: u64,
}

impl SparseArray {
    /// An array of `count` elements of `size` bytes, none written.
    pub fn new(count: u64, size: u32, initial_value: ArrayInitialValue) -> SparseArray {
        SparseArray { count, size, initial_value, written: BTreeMap::new(), initial_changed_at: 0 }
    }

    /// The number of elements.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// The bytes of one element.
    pub fn size(&self) -> u32 {
        self.size
    }

    /// How many elements have been written: what the storage is proportional to.
    /// Kept for a host that reads how much of a sparse array a run wrote (`tests/array_nets.rs`).
    pub fn written_len(&self) -> usize {
        self.written.len()
    }

    /// The initial bytes of `element`.
    pub fn initial(&self, element: u64) -> &[u8] {
        match &self.initial_value {
            ArrayInitialValue::Repeat(bytes) => bytes,
            ArrayInitialValue::Each(bytes) => {
                let at = element as usize * self.size as usize;
                &bytes[at..at + self.size as usize]
            }
        }
    }

    /// `VALUE` of `element`: what was written last, else the initial bytes.
    pub fn value(&self, element: u64) -> &[u8] {
        self.written.get(&element).map_or_else(|| self.initial(element), |state| &state.value)
    }

    /// `PREVIOUS` of `element`: the bytes before its last change; an element never written reads its initial bytes.
    pub fn previous(&self, element: u64) -> &[u8] {
        self.written.get(&element).map_or_else(|| self.initial(element), |state| &state.previous)
    }

    /// `CHANGED` of `element` in microstep `step`.
    pub fn changed(&self, element: u64, step: u64) -> bool {
        self.written.get(&element).map_or(self.initial_changed_at == step, |state| state.changed_at == step)
    }

    /// Whether any element changed in microstep `step`, the landing of the initial commit included.
    pub fn any_changed(&self, step: u64) -> bool {
        self.initial_changed_at == step || self.written.values().any(|state| state.changed_at == step)
    }

    /// Records the microstep the initial commit lands in (part IV §13 rule 6).
    pub(crate) fn stamp_initial(&mut self, step: u64) {
        self.initial_changed_at = step;
    }

    /// Writes `bytes` at `offset` of `element` in microstep `step`; returns whether the element's bytes differ
    /// afterwards. A change keeps the old bytes as `PREVIOUS`. Panics when the range leaves the element or the element
    /// is not below `count`.
    pub(crate) fn write(&mut self, net: u32, element: u64, offset: u32, bytes: &[u8], step: u64) -> Option<ElementUndo> {
        assert!(element < self.count, "element {element} of an array of {}", self.count);
        let at = offset as usize;
        let current = self.value(element);
        if current[at..at + bytes.len()] == *bytes {
            return None;
        }
        let mut value = current.to_vec();
        value[at..at + bytes.len()].copy_from_slice(bytes);
        let previous = current.to_vec();
        let before = self.written.insert(element, ElementState { value, previous, changed_at: step });
        Some(ElementUndo { net, element, before })
    }

    /// Moves the real at byte `leaf` of the value of `element`, or of its previous value, by `change`. Its microstep of
    /// change stays: what is read as `CHANGED` is as before.
    pub(crate) fn displace(&mut self, net: u32, element: u64, leaf: u32, previous: bool, change: f64) -> ElementUndo {
        let before = self.written.get(&element).cloned();
        let initial = || ElementState { value: self.initial(element).to_vec(), previous: self.initial(element).to_vec(), changed_at: self.initial_changed_at };
        let mut state = before.clone().unwrap_or_else(initial);
        RealBytes::displace(if previous { &mut state.previous } else { &mut state.value }, leaf, change);
        self.written.insert(element, state);
        ElementUndo { net, element, before }
    }

    /// Puts an element back as `undo` found it.
    pub(crate) fn undo(&mut self, undo: ElementUndo) {
        match undo.before {
            Some(state) => {
                self.written.insert(undo.element, state);
            }
            None => {
                self.written.remove(&undo.element);
            }
        }
    }
}
