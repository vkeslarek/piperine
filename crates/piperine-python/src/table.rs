//! The native result table: the Rust `Table` as columns of typed cells. The facade asks for a
//! column's kind and payload, so a homogeneous numeric column is one contiguous buffer and the
//! Python side makes the read-only NumPy snapshot with the matching dtype; every other column is
//! a list of typed facade values. A composite column stays composite until the facade expands it
//! for CSV.

use piperine_api::{Failure, FloatFormat, Table, TableCell};
use pyo3::exceptions::PyIndexError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::failure::FailureMap;
use crate::value::PythonValue;

/// The native result table.
#[pyclass(module = "piperine._piperine", name = "_Table")]
pub(crate) struct NativeTable {
    /// The Rust table this object owns.
    pub(crate) table: Table,
}

impl NativeTable {
    /// Registers the table class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeTable>()
    }

    /// The index error of a column past the table's columns.
    fn no_column(index: usize, columns: usize) -> PyErr {
        PyIndexError::new_err(format!("no column {index}: the table has {columns} columns"))
    }

    /// The kind of `column`; a row without that cell is a `Failure::Backend`.
    fn kind_of(py: Python<'_>, table: &Table, column: usize) -> PyResult<ColumnKind> {
        if column >= table.columns.len() {
            return Err(NativeTable::no_column(column, table.columns.len()));
        }
        if table.rows.is_empty() {
            return Ok(ColumnKind::Object);
        }
        let mut cells = Vec::with_capacity(table.rows.len());
        for (row, values) in table.rows.iter().enumerate() {
            let cell = values.get(column).ok_or_else(|| {
                FailureMap::raised(py, &Failure::Backend(format!("row {row} has no cell for column `{}`", table.columns[column])))
            })?;
            cells.push(cell);
        }
        Ok(ColumnKind::of(&cells))
    }

    /// The little-endian bytes of one homogeneous numeric column.
    fn bytes(py: Python<'_>, table: &Table, column: usize, kind: ColumnKind) -> PyResult<Vec<u8>> {
        let mut bytes = Vec::with_capacity(table.rows.len() * kind.width());
        for (row, values) in table.rows.iter().enumerate() {
            let cell = values.get(column).ok_or_else(|| {
                FailureMap::raised(py, &Failure::Backend(format!("row {row} has no cell for column `{}`", table.columns[column])))
            })?;
            match (cell, kind) {
                (TableCell::Real(value), ColumnKind::F64) => bytes.extend_from_slice(&value.to_le_bytes()),
                (TableCell::Bool(value), ColumnKind::Bool) => bytes.push(u8::from(*value)),
                (TableCell::Float(value), ColumnKind::F16 | ColumnKind::F32) => bytes.extend_from_slice(&value.to_bytes()),
                (TableCell::Integer(value), ColumnKind::I64) => {
                    let narrowed = i64::try_from(*value).map_err(|_| NativeTable::mismatch(py, table, column, kind))?;
                    bytes.extend_from_slice(&narrowed.to_le_bytes());
                }
                (TableCell::Integer(value), ColumnKind::U64) => {
                    let narrowed = u64::try_from(*value).map_err(|_| NativeTable::mismatch(py, table, column, kind))?;
                    bytes.extend_from_slice(&narrowed.to_le_bytes());
                }
                _ => return Err(NativeTable::mismatch(py, table, column, kind)),
            }
        }
        Ok(bytes)
    }

    /// The `Failure::Backend` of a cell that is not the kind its column was classified as.
    fn mismatch(py: Python<'_>, table: &Table, column: usize, kind: ColumnKind) -> PyErr {
        FailureMap::raised(py, &Failure::Backend(format!("column `{}` is no `{}` column", table.columns[column], kind.name())))
    }
}

#[pymethods]
impl NativeTable {
    /// The column names, in order.
    #[getter]
    fn columns(&self) -> Vec<String> {
        self.table.columns.clone()
    }

    /// The fast step of the fast run whose table this is, in seconds; `None` for any other.
    #[getter]
    fn fast_step(&self) -> Option<f64> {
        self.table.fast_step
    }

    /// The number of rows.
    #[getter]
    fn row_count(&self) -> usize {
        self.table.rows.len()
    }

    /// The number of rows, so `len(table)` works.
    fn __len__(&self) -> usize {
        self.table.rows.len()
    }

    /// The kind of the column at `index`: `f64`, `f32`, `f16`, `bool`, `i64`, `u64` or `object`.
    fn kind(&self, py: Python<'_>, index: usize) -> PyResult<&'static str> {
        Ok(NativeTable::kind_of(py, &self.table, index)?.name())
    }

    /// The column at `index` as `(kind, payload)`: little-endian bytes for a homogeneous numeric
    /// column, a list of typed values otherwise.
    fn column(&self, py: Python<'_>, index: usize) -> PyResult<(String, Py<PyAny>)> {
        let kind = NativeTable::kind_of(py, &self.table, index)?;
        if kind.is_numeric() {
            let bytes = PyBytes::new(py, &NativeTable::bytes(py, &self.table, index, kind)?);
            return Ok((kind.name().to_string(), bytes.into_any().unbind()));
        }
        let mut values = Vec::with_capacity(self.table.rows.len());
        for row in &self.table.rows {
            let cell = row.get(index).ok_or_else(|| {
                FailureMap::raised(py, &Failure::Backend(format!("a row has no cell for column `{}`", self.table.columns[index])))
            })?;
            values.push(PythonValue::of_cell(py, cell)?);
        }
        Ok((kind.name().to_string(), pyo3::types::PyList::new(py, values)?.into_any().unbind()))
    }

    /// The cell at `row`, `column`, as its facade value.
    fn cell(&self, py: Python<'_>, row: usize, column: usize) -> PyResult<Py<PyAny>> {
        let values = self.table.rows.get(row).ok_or_else(|| PyIndexError::new_err(format!("no row {row}: the table has {} rows", self.table.rows.len())))?;
        let cell = values.get(column).ok_or_else(|| NativeTable::no_column(column, self.table.columns.len()))?;
        PythonValue::of_cell(py, cell)
    }

    /// The table with each composite column replaced by one column per leaf.
    fn expanded(&self, py: Python<'_>, with_text: bool) -> PyResult<NativeTable> {
        self.table.expanded(with_text).map(|table| NativeTable { table }).map_err(|failure| FailureMap::raised(py, &failure))
    }
}

/// The kind of one column of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColumnKind {
    /// Binary64, as Python `float`.
    F64,
    /// Binary32, as `numpy.float32`.
    F32,
    /// Binary16, as `numpy.float16`.
    F16,
    /// A boolean.
    Bool,
    /// A whole number that fits an `i64`.
    I64,
    /// A non-negative whole number that fits a `u64`.
    U64,
    /// Anything else: a typed Python object.
    Object,
}

impl ColumnKind {
    /// The kind of a column of `cells`: numeric only when every present cell has the same numeric
    /// kind, `object` for a mixed, exact, composite or empty column.
    fn of(cells: &[&TableCell]) -> ColumnKind {
        let all = |wanted: ColumnKind| {
            cells.iter().all(|cell| match (cell, wanted) {
                (TableCell::Real(_), ColumnKind::F64) | (TableCell::Bool(_), ColumnKind::Bool) => true,
                (TableCell::Float(value), ColumnKind::F16) => value.format == FloatFormat::Half,
                (TableCell::Float(value), ColumnKind::F32) => value.format == FloatFormat::Single,
                (TableCell::Integer(_), ColumnKind::I64 | ColumnKind::U64) => false,
                _ => false,
            })
        };
        if cells.is_empty() {
            return ColumnKind::Object;
        }
        if all(ColumnKind::F64) {
            return ColumnKind::F64;
        }
        if all(ColumnKind::Bool) {
            return ColumnKind::Bool;
        }
        if all(ColumnKind::F16) {
            return ColumnKind::F16;
        }
        if all(ColumnKind::F32) {
            return ColumnKind::F32;
        }
        let integers: Vec<i128> = cells.iter().filter_map(|cell| match cell {
            TableCell::Integer(value) => Some(*value),
            _ => None,
        }).collect();
        if integers.len() == cells.len() {
            if integers.iter().all(|value| i64::try_from(*value).is_ok()) {
                return ColumnKind::I64;
            }
            if integers.iter().all(|value| u64::try_from(*value).is_ok()) {
                return ColumnKind::U64;
            }
        }
        ColumnKind::Object
    }

    /// Whether the kind is one contiguous NumPy buffer.
    fn is_numeric(self) -> bool {
        !matches!(self, ColumnKind::Object)
    }

    /// The dtype name the facade maps to a NumPy dtype.
    fn name(self) -> &'static str {
        match self {
            ColumnKind::F64 => "f64",
            ColumnKind::F32 => "f32",
            ColumnKind::F16 => "f16",
            ColumnKind::Bool => "bool",
            ColumnKind::I64 => "i64",
            ColumnKind::U64 => "u64",
            ColumnKind::Object => "object",
        }
    }

    /// How many bytes one cell of the kind takes.
    fn width(self) -> usize {
        match self {
            ColumnKind::F64 | ColumnKind::I64 | ColumnKind::U64 => 8,
            ColumnKind::F32 => 4,
            ColumnKind::F16 => 2,
            ColumnKind::Bool => 1,
            ColumnKind::Object => 0,
        }
    }
}
