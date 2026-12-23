//! `Held`: the value of a param no device pin holds, printed from the host's table (F4). A param that only placements read (a pass-through of a hierarchy) has no net in the
//! circuit, so a row cannot read it from the solver; the session knows its value at the start of
//! the run and every change a timed `set` makes to it, and each row reads the value in force at
//! its time.
//!
//! A composite param is always read from here, whether a pin holds it or not: the host is its only writer, and the
//! value prints leaf by leaf.

use piperine_ir::ValueType;

use crate::composite::CellShape;
use crate::failure::Failure;
use crate::probe::Probe;
use crate::table::TableCell;

/// One param's value over a run: the value at the start and each change, in time order.
#[derive(Debug, Clone, PartialEq)]
pub struct ApiHeld {
    /// The param's full path, `<instance>.<param>`.
    pub path: String,
    /// The param's type.
    pub value_type: ValueType,
    /// The value before any timed change.
    initial: f64,
    /// `(time, value)` of each change, the time ascending.
    changes: Vec<(f64, f64)>,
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
    /// `(time, value)` of each change, the time ascending.
    changes: Vec<(f64, HeldValue)>,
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

impl ApiHeld {
    /// A param of type `ty` at `path` holding `initial`, then each of `changes` (a time and the
    /// value taken after it), given in time order.
    pub fn new(path: String, value_type: ValueType, initial: f64, changes: Vec<(f64, f64)>) -> ApiHeld {
        ApiHeld { path, value_type, initial, changes, composite: None }
    }

    /// A composite param of type `ty` at `path`, shown as `leaf` of `shape`: it holds `initial`, then the bytes of
    /// each of `changes`, given in time order.
    pub(crate) fn composite(path: String, value_type: ValueType, shape: &CellShape, leaf: Option<&str>, initial: Vec<u8>, changes: Vec<(f64, Vec<u8>)>) -> Result<ApiHeld, Failure> {
        let initial = HeldValue::of(shape, leaf, initial)?;
        let changes = changes.into_iter().map(|(at, bytes)| Ok((at, HeldValue::of(shape, leaf, bytes)?))).collect::<Result<Vec<_>, Failure>>()?;
        let held = HeldComposite { leaf: leaf.map(str::to_string), initial, changes };
        Ok(ApiHeld { path, value_type, initial: f64::NAN, changes: Vec::new(), composite: Some(held) })
    }

    /// Whether this is the value of the entry that names `leaf` of the param at `path`.
    pub(crate) fn shows(&self, path: &str, leaf: Option<&str>) -> bool {
        self.path == path && self.composite.as_ref().is_some_and(|held| held.leaf.as_deref() == leaf)
    }

    /// The value of a composite param in force at `time`.
    fn composite_at(held: &HeldComposite, time: f64) -> &HeldValue {
        held.changes.iter().take_while(|(at, _)| *at < time).last().map_or(&held.initial, |(_, value)| value)
    }

    /// The value in force at `time`: a change at `at` applies after the step to `at`, so the
    /// row at `at` still holds the value before it.
    pub fn value_at(&self, time: f64) -> f64 {
        self.changes.iter().take_while(|(at, _)| *at < time).last().map_or(self.initial, |(_, value)| *value)
    }

    /// The cell a row at `time` shows, of the param's type.
    pub fn cell_at(&self, time: f64) -> TableCell {
        if let Some(held) = &self.composite {
            return Self::composite_at(held, time).cell.clone();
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
            return Self::composite_at(held, time).bytes.clone();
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
        let held = ApiHeld::new("Top.q".into(), ValueType::F64, 1.0, vec![(2e-6, 3.0), (4e-6, 5.0)]);
        let seen: Vec<f64> = [0.0, 2e-6, 3e-6, 4e-6, 5e-6].iter().map(|t| held.value_at(*t)).collect();
        assert_eq!(seen, [1.0, 1.0, 3.0, 3.0, 5.0]);
    }

    #[test]
    fn the_bytes_read_back_as_the_cell_of_the_type() {
        // the op and dc tables read a param by the bytes of its net: the encoding is decode_param's inverse
        for (ty, value, cell) in [(ValueType::F64, 2.5, TableCell::Real(2.5)), (ValueType::Bool, 1.0, TableCell::Bool(true)), (ValueType::UnsignedInteger(8), 7.0, TableCell::Integer(7))] {
            let held = ApiHeld::new("Top.p".into(), ty.clone(), value, Vec::new());
            assert_eq!(TableCell::decode_param(&ty, &held.bytes_at(0.0)).expect("decodes"), cell);
        }
    }
}
