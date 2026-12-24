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

    /// The bytes of `element`, of `size` bytes.
    pub fn element(&self, element: u64, size: u32) -> &[u8] {
        match self {
            ArrayInitialValue::Repeat(bytes) => bytes,
            ArrayInitialValue::Each(bytes) => {
                let at = element as usize * size as usize;
                &bytes[at..at + size as usize]
            }
        }
    }
}

/// What a run of elements of an array net starts at when a pin on those elements alone gives it (ABI §4.2): it comes before
/// what the array itself starts at. What it holds follows the pin, not the length of the run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementRunInitialValue {
    /// How many elements the run holds.
    pub length: u64,
    /// The bytes of the run, by its own elements.
    pub initial_value: ArrayInitialValue,
}

impl ElementRunInitialValue {
    /// The `length` elements, of `size` bytes, from the element `from` of this run on.
    fn part(&self, from: u64, length: u64, size: u32) -> ElementRunInitialValue {
        let initial_value = match &self.initial_value {
            ArrayInitialValue::Repeat(bytes) => ArrayInitialValue::Repeat(bytes.clone()),
            ArrayInitialValue::Each(bytes) => ArrayInitialValue::Each(bytes[from as usize * size as usize..(from + length) as usize * size as usize].to_vec()),
        };
        ElementRunInitialValue { length, initial_value }
    }
}

/// The runs of an array net that start at bytes of their own, by the first element of each. No two hold one element.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ElementRuns {
    /// The runs, by first element.
    runs: BTreeMap<u64, ElementRunInitialValue>,
}

impl ElementRuns {
    /// Whether no element starts at bytes of its own.
    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    /// Gives the run at `first`, of elements of `size` bytes, what it starts at, in place of what an earlier pin gave those
    /// elements: an instance that hands some elements of a port of its own to a child comes before that child, which holds
    /// their drive.
    pub fn give(&mut self, first: u64, run: ElementRunInitialValue, size: u32) {
        let end = first + run.length;
        let covered: Vec<u64> = self.runs.range(..end).rev().take_while(|(at, held)| **at + held.length > first).map(|(at, _)| *at).collect();
        for at in covered {
            let Some(held) = self.runs.remove(&at) else { continue };
            let held_end = at + held.length;
            if at < first {
                self.runs.insert(at, held.part(0, first - at, size));
            }
            if held_end > end {
                self.runs.insert(end, held.part(end - at, held_end - end, size));
            }
        }
        self.runs.insert(first, run);
    }

    /// The bytes `element`, of `size` bytes, starts at; `None` for one that no run holds.
    pub fn initial(&self, element: u64, size: u32) -> Option<&[u8]> {
        let (first, run) = self.runs.range(..=element).next_back()?;
        (element - first < run.length).then(|| run.initial_value.element(element - first, size))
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
    /// The elements that start at bytes of their own.
    own: ElementRuns,
    written: BTreeMap<u64, ElementState>,
    /// The microstep the initial commit lands in: every element not written since reads as changed there.
    initial_changed_at: u64,
}

impl SparseArray {
    /// An array of `count` elements of `size` bytes, none written: each starts at what `own` holds for it, else at
    /// `initial_value`.
    pub fn new(count: u64, size: u32, initial_value: ArrayInitialValue, own: ElementRuns) -> SparseArray {
        SparseArray { count, size, initial_value, own, written: BTreeMap::new(), initial_changed_at: 0 }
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
        self.own.initial(element, self.size).unwrap_or_else(|| self.initial_value.element(element, self.size))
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
