//! The typed Rust value as the Python facade spells it: an `f64` is a Python `float`, an exact
//! `f16`/`f32` is its NumPy scalar, an `f128` is the facade's exact value, a wide integer is an
//! exact Python `int`, a struct is a mapping, a tuple or array a Python tuple, a payload variant
//! a one-entry mapping, an `Option` preserves `None`/`Some`, and the absent cell is the distinct
//! `ABSENT` singleton. No value goes through `f64` except a binary64 one.

use piperine_api::{RecordField, CompositeCell, FloatFormat, TableCell, TypeFieldsForm, WideCell};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyTuple};
use pyo3::IntoPyObjectExt;

/// Converts one typed cell or record field into its facade value.
pub(crate) struct PythonValue;

impl PythonValue {
    /// One table cell.
    pub(crate) fn of_cell(py: Python<'_>, cell: &TableCell) -> PyResult<Py<PyAny>> {
        match cell {
            TableCell::Real(value) => value.into_py_any(py),
            TableCell::Bool(value) => value.into_py_any(py),
            TableCell::Integer(value) => value.into_py_any(py),
            TableCell::Float(value) => PythonValue::float(py, value.format, value.bits),
            TableCell::Wide(value) => PythonValue::wide(py, value),
            TableCell::Text(value) | TableCell::Logic(value) => value.into_py_any(py),
            TableCell::Composite(value) => PythonValue::composite(py, value),
            TableCell::Absent => PythonValue::facade(py, "ABSENT").map(|value| value.unbind()),
        }
    }

    /// One record field.
    pub(crate) fn of_field(py: Python<'_>, field: &RecordField) -> PyResult<Py<PyAny>> {
        match field {
            RecordField::Real(value) => value.into_py_any(py),
            RecordField::Bool(value) => value.into_py_any(py),
            RecordField::Integer(value) => value.into_py_any(py),
            RecordField::Float(value) => PythonValue::float(py, value.format, value.bits),
            RecordField::Wide(value) => PythonValue::wide(py, value),
            RecordField::Text(value) | RecordField::Variant(value) => value.into_py_any(py),
            RecordField::Composite(value) => PythonValue::composite(py, value),
        }
    }

    /// An exact binary16 or binary32 value is its NumPy scalar; binary128 is the facade's exact
    /// immutable value carrying its format and bits.
    fn float(py: Python<'_>, format: FloatFormat, bits: u128) -> PyResult<Py<PyAny>> {
        if format == FloatFormat::Quad {
            let values = py.import("piperine.values")?;
            return Ok(values.getattr("ExactFloat")?.call1(("f128", bits))?.unbind());
        }
        let dtype = if format == FloatFormat::Half { "<f2" } else { "<f4" };
        let bytes = PyBytes::new(py, &piperine_api::FloatCell { format, bits }.to_bytes());
        let scalar = py.import("numpy")?.call_method1("frombuffer", (bytes, dtype))?.get_item(0)?;
        Ok(scalar.unbind())
    }

    /// A wide integer is an exact Python `int`, reconstructed from its two's complement bytes
    /// rather than through `f64` or a decimal digit limit.
    fn wide(py: Python<'_>, wide: &WideCell) -> PyResult<Py<PyAny>> {
        let bytes = PyBytes::new(py, &wide.to_bytes());
        let kwargs = PyDict::new(py);
        kwargs.set_item("signed", wide.signed)?;
        let builtins = py.import("builtins")?;
        Ok(builtins.getattr("int")?.call_method("from_bytes", (bytes, "little"), Some(&kwargs))?.unbind())
    }

    /// A composite value as its Python tree.
    fn composite(py: Python<'_>, value: &CompositeCell) -> PyResult<Py<PyAny>> {
        match value {
            CompositeCell::Scalar(cell) => PythonValue::of_cell(py, cell),
            CompositeCell::Text(text) => text.into_py_any(py),
            CompositeCell::Struct { form, fields, .. } => match form {
                TypeFieldsForm::Tuple => PythonValue::tuple(py, fields.iter().map(|(_, part)| part)),
                TypeFieldsForm::Named | TypeFieldsForm::Unit => PythonValue::mapping(py, fields.iter().map(|(name, part)| (name.as_str(), part))),
            },
            CompositeCell::Tuple(parts) | CompositeCell::Array(parts) => PythonValue::tuple(py, parts.iter()),
            // an `Option` is `None` or the facade's `Some` of its payload
            CompositeCell::Variant { fields, optional: true, .. } => match fields.as_slice() {
                [(_, inner)] => {
                    let value = PythonValue::composite(py, inner)?;
                    Ok(PythonValue::facade(py, "Some")?.call1((value,))?.unbind())
                }
                _ => Ok(py.None()),
            },
            CompositeCell::Variant { variant, form, fields, .. } => {
                let payload = match form {
                    TypeFieldsForm::Unit => return variant.into_py_any(py),
                    TypeFieldsForm::Tuple => PythonValue::tuple(py, fields.iter().map(|(_, part)| part))?,
                    TypeFieldsForm::Named => PythonValue::mapping(py, fields.iter().map(|(name, part)| (name.as_str(), part)))?,
                };
                let mapping = PyDict::new(py);
                mapping.set_item(variant, payload)?;
                Ok(mapping.into_any().unbind())
            }
        }
    }

    /// A Python tuple of the converted `parts`, in order.
    fn tuple<'a>(py: Python<'_>, parts: impl Iterator<Item = &'a CompositeCell>) -> PyResult<Py<PyAny>> {
        let values = parts.map(|part| PythonValue::composite(py, part)).collect::<PyResult<Vec<_>>>()?;
        Ok(PyTuple::new(py, values)?.into_any().unbind())
    }

    /// A Python mapping of the converted `fields`, in source order.
    fn mapping<'a>(py: Python<'_>, fields: impl Iterator<Item = (&'a str, &'a CompositeCell)>) -> PyResult<Py<PyAny>> {
        let mapping = PyDict::new(py);
        for (name, part) in fields {
            mapping.set_item(name, PythonValue::composite(py, part)?)?;
        }
        Ok(mapping.into_any().unbind())
    }

    /// A value the facade module owns: the `ABSENT` singleton or the builder of a `Some`.
    fn facade<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        Ok(py.import("piperine.values")?.getattr(name)?)
    }
}
