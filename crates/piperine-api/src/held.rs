//! `Held`: the value of a param no device pin holds, printed from the host's table (F4). A param that only placements read (a pass-through of a hierarchy) has no net in the
//! circuit, so a row cannot read it from the solver; the session knows its value at the start of
//! the run and every change a timed `set` makes to it, and each row reads the value in force at
//! its time. A `set` of a suspended transient changes what the rows after it show (`Held::revise`): the columns of the run
//! hold clones, and every clone reads the same changes.
//!
//! A composite param is always read from here, whether a pin holds it or not: the host is its only writer, and the
//! value prints leaf by leaf.

use std::sync::{Arc, Mutex, PoisonError};

use piperine_ir::ValueType;

use crate::composite::CellShape;
use crate::failure::Failure;
use crate::probe::Probe;
use crate::table::TableCell;

/// The changes of a param's value over a run, `(time, value)` with the time ascending. A clone is another handle on them.
#[derive(Debug, Clone)]
struct HeldChanges<T>(Arc<Mutex<Vec<(f64, T)>>>);

impl<T: Clone + PartialEq> HeldChanges<T> {
    /// The changes `changes`, given in time order.
    fn of(changes: Vec<(f64, T)>) -> HeldChanges<T> {
        HeldChanges(Arc::new(Mutex::new(changes)))
    }

    /// The changes as they are now.
    fn now(&self) -> Vec<(f64, T)> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The value in force at `time`, `initial` before the first change: a change at `at` applies after the step to `at`.
    fn at(&self, initial: &T, time: f64) -> T {
        let changes = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let before = changes.partition_point(|(at, _)| *at < time);
        before.checked_sub(1).map_or_else(|| initial.clone(), |last| changes[last].1.clone())
    }

    /// From the time `from` on the param holds `value`, then what `later` changes; what it held before `from` stays.
    fn revise(&self, initial: &T, from: f64, value: &T, later: &[(f64, T)]) {
        let mut changes = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let before = changes.partition_point(|(at, _)| *at < from);
        changes.truncate(before);
        if changes.last().map_or(initial, |(_, held)| held) != value {
            changes.push((from, value.clone()));
        }
        changes.extend_from_slice(later);
    }
}

impl<T: Clone + PartialEq> PartialEq for HeldChanges<T> {
    fn eq(&self, other: &HeldChanges<T>) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.now() == other.now()
    }
}

/// One param's value over a run: the value at the start and each change, in time order.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    /// The param's full path, `<instance>.<param>`.
    pub path: String,
    /// The param's type.
    pub value_type: ValueType,
    /// The value before any timed change.
    initial: f64,
    /// Each change of it.
    changes: HeldChanges<f64>,
    /// The values of a composite param; `None` for a scalar one.
    composite: Option<HeldComposite>,
}

/// A composite param's value over a run, as one `print` entry shows it.
#[derive(Debug, Clone, PartialEq)]
struct HeldComposite {
    /// The leaf the entry names; `None` for the whole value.
    leaf: Option<String>,
    /// The value before any timed change.
    initial: HeldValue,
    /// Each change of it.
    changes: HeldChanges<HeldValue>,
}

/// One value of a composite param: the bytes a pin holds and the cell a row shows of them.
#[derive(Debug, Clone, PartialEq)]
struct HeldValue {
    /// The value bytes.
    bytes: Vec<u8>,
    /// What the entry shows of them: the whole value, or its leaf.
    cell: TableCell,
}

impl HeldValue {
    /// The value `bytes` hold, shown as `leaf` of `shape` (the whole value for no leaf).
    fn of(shape: &CellShape, leaf: Option<&str>, bytes: Vec<u8>) -> Result<HeldValue, Failure> {
        let cell = Probe::shown(shape, leaf, &bytes)?;
        Ok(HeldValue { bytes, cell })
    }
}

impl Held {
    /// A param of type `ty` at `path` holding `initial`, then each of `changes` (a time and the
    /// value taken after it), given in time order.
    pub fn new(path: String, value_type: ValueType, initial: f64, changes: Vec<(f64, f64)>) -> Held {
        Held { path, value_type, initial, changes: HeldChanges::of(changes), composite: None }
    }

    /// A composite param of type `ty` at `path`, shown as `leaf` of `shape`: it holds `initial`, then the bytes of
    /// each of `changes`, given in time order.
    pub(crate) fn composite(path: String, value_type: ValueType, shape: &CellShape, leaf: Option<&str>, initial: Vec<u8>, changes: Vec<(f64, Vec<u8>)>) -> Result<Held, Failure> {
        let initial = HeldValue::of(shape, leaf, initial)?;
        let changes = changes.into_iter().map(|(at, bytes)| Ok((at, HeldValue::of(shape, leaf, bytes)?))).collect::<Result<Vec<_>, Failure>>()?;
        let held = HeldComposite { leaf: leaf.map(str::to_string), initial, changes: HeldChanges::of(changes) };
        Ok(Held { path, value_type, initial: f64::NAN, changes: HeldChanges::of(Vec::new()), composite: Some(held) })
    }

    /// Whether this is the value of the entry that names `leaf` of the param at `path`.
    pub(crate) fn shows(&self, path: &str, leaf: Option<&str>) -> bool {
        self.path == path && self.composite.as_ref().is_some_and(|held| held.leaf.as_deref() == leaf)
    }

    /// The value of a composite param in force at `time`.
    fn composite_at(held: &HeldComposite, time: f64) -> HeldValue {
        held.changes.at(&held.initial, time)
    }

    /// Takes what `now`, the same entry read again at the time `from` of a suspended run, says of the param: its value from
    /// `from` on and its later changes. What the param held before stays, for the rows still to be made of it.
    pub(crate) fn revise(&self, now: &Held, from: f64) {
        match (&self.composite, &now.composite) {
            (Some(held), Some(now)) => held.changes.revise(&held.initial, from, &now.initial, &now.changes.now()),
            _ => self.changes.revise(&self.initial, from, &now.initial, &now.changes.now()),
        }
    }

    /// The value in force at `time`: a change at `at` applies after the step to `at`, so the
    /// row at `at` still holds the value before it.
    pub fn value_at(&self, time: f64) -> f64 {
        self.changes.at(&self.initial, time)
    }

    /// The cell a row at `time` shows, of the param's type.
    pub fn cell_at(&self, time: f64) -> TableCell {
        if let Some(held) = &self.composite {
            return Self::composite_at(held, time).cell;
        }
        let value = self.value_at(time);
        match &self.value_type {
            ValueType::Bool => TableCell::Bool(value != 0.0),
            ValueType::UnsignedInteger(_) | ValueType::Integer(_) => TableCell::Integer(value as i128),
            // a `str` param is never held: its text is a constant of the design (`Probe::Constant`)
            ValueType::Text => TableCell::Absent,
            _ => TableCell::Real(value),
        }
    }

    /// The bytes of the value at `time` as a param's net holds them (what `TableCell::decode_param`
    /// reads back): the value itself in the type's width, little endian.
    pub fn bytes_at(&self, time: f64) -> Vec<u8> {
        if let Some(held) = &self.composite {
            return Self::composite_at(held, time).bytes;
        }
        let value = self.value_at(time);
        match &self.value_type {
            ValueType::Bool => vec![u8::from(value != 0.0)],
            ValueType::UnsignedInteger(n) | ValueType::Integer(n) => {
                let width = (*n as usize).div_ceil(8).next_power_of_two();
                (value as i64).to_le_bytes()[..width].to_vec()
            }
            // never held (`cell_at`): no bytes, which no decode accepts
            ValueType::Text => Vec::new(),
            _ => value.to_le_bytes().to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_applies_after_the_step_to_its_time() {
        // HII-13 AC 2: the row at the time of the change holds the old value, the next holds the new
        let held = Held::new("Top.q".into(), ValueType::F64, 1.0, vec![(2e-6, 3.0), (4e-6, 5.0)]);
        let seen: Vec<f64> = [0.0, 2e-6, 3e-6, 4e-6, 5e-6].iter().map(|t| held.value_at(*t)).collect();
        assert_eq!(seen, [1.0, 1.0, 3.0, 3.0, 5.0]);
    }

    #[test]
    fn a_revised_value_reaches_every_clone_and_leaves_the_past() {
        // §23.1 rule 11: a run suspended at 3 us where the host set the param to 7, its change of 5 us still to come
        let held = Held::new("Top.q".into(), ValueType::F64, 1.0, vec![(2e-6, 3.0), (5e-6, 5.0)]);
        let column = held.clone();
        held.revise(&Held::new("Top.q".into(), ValueType::F64, 7.0, vec![(5e-6, 5.0)]), 3e-6);
        let seen: Vec<f64> = [1e-6, 3e-6, 4e-6, 6e-6].iter().map(|t| column.value_at(*t)).collect();
        assert_eq!(seen, [1.0, 3.0, 7.0, 5.0]);
        // read again with nothing said, nothing changes
        held.revise(&Held::new("Top.q".into(), ValueType::F64, 7.0, vec![(5e-6, 5.0)]), 4e-6);
        assert_eq!([3.5e-6, 4.5e-6, 6e-6].map(|t| column.value_at(t)), [7.0, 7.0, 5.0]);
    }

    #[test]
    fn the_bytes_read_back_as_the_cell_of_the_type() {
        // the op and dc tables read a param by the bytes of its net: the encoding is decode_param's inverse
        for (ty, value, cell) in [(ValueType::F64, 2.5, TableCell::Real(2.5)), (ValueType::Bool, 1.0, TableCell::Bool(true)), (ValueType::UnsignedInteger(8), 7.0, TableCell::Integer(7))] {
            let held = Held::new("Top.p".into(), ty.clone(), value, Vec::new());
            assert_eq!(TableCell::decode_param(&ty, &held.bytes_at(0.0)).expect("decodes"), cell);
        }
    }
}
