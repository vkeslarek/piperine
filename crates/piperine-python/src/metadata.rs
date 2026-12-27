//! The native metadata: what a session's design declares, as the Rust host reads it. A param
//! keeps its path, type, exact value, `where` text and structural flag; the top's ports and every
//! record stream keep their declaration order. The facade `piperine.metadata` is the Python
//! spelling; this module only moves the host's values across the boundary.

use piperine_api::{AliasInfo, ItemInfo, Metadata, ParamInfo, ParamStructure, PortInfo, SiteInfo, StreamInfo};

use pyo3::prelude::*;

use crate::value::PythonValue;

/// The native mirror of `Metadata`.
#[pyclass(module = "piperine._piperine", name = "_Metadata")]
pub(crate) struct NativeMetadata {
    /// The Rust metadata this object owns.
    pub(crate) metadata: Metadata,
}

impl NativeMetadata {
    /// Registers the metadata class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeMetadata>()
    }
}

#[pymethods]
impl NativeMetadata {
    /// The params of every instance, in instance and declaration order.
    #[getter]
    fn params(&self, py: Python<'_>) -> PyResult<Vec<Py<NativeParamInfo>>> {
        self.metadata.params.iter().map(|info| Py::new(py, NativeParamInfo { info: info.clone() })).collect()
    }

    /// The ports of the top, in declaration order.
    #[getter]
    fn ports(&self, py: Python<'_>) -> PyResult<Vec<Py<NativePortInfo>>> {
        self.metadata.ports.iter().map(|info| Py::new(py, NativePortInfo { info: info.clone() })).collect()
    }

    /// Every record stream, in instance and declaration order.
    #[getter]
    fn streams(&self, py: Python<'_>) -> PyResult<Vec<Py<NativeStreamInfo>>> {
        self.metadata.streams.iter().map(|info| Py::new(py, NativeStreamInfo { info: info.clone() })).collect()
    }

    /// Every alias of the design with the instances placed through it.
    #[getter]
    fn aliases(&self, py: Python<'_>) -> PyResult<Vec<Py<NativeAliasInfo>>> {
        self.metadata.aliases.iter().map(|info| Py::new(py, NativeAliasInfo { info: info.clone() })).collect()
    }

    /// The `pub` items of every instance.
    #[getter]
    fn items(&self, py: Python<'_>) -> PyResult<Vec<Py<NativeItemInfo>>> {
        self.metadata.items.iter().map(|info| Py::new(py, NativeItemInfo { info: info.clone() })).collect()
    }

    /// Every `emit` site of every instance.
    #[getter]
    fn sites(&self, py: Python<'_>) -> PyResult<Vec<Py<NativeSiteInfo>>> {
        self.metadata.sites.iter().map(|info| Py::new(py, NativeSiteInfo { info: info.clone() })).collect()
    }

    /// The path, the type and the doc comments of every operating-point variable a `print` reads, in instance and body order.
    #[getter]
    fn operating_point_variables(&self) -> Vec<(String, String, Vec<String>)> {
        self.metadata.operating_point_variables.iter().map(|info| (info.path.clone(), info.value_type.clone(), info.docs.clone())).collect()
    }

    /// The path, the module and the doc comments of every instance.
    #[getter]
    fn instances(&self) -> Vec<(String, String, Vec<String>)> {
        self.metadata.instances.iter().map(|info| (info.path.clone(), info.module.clone(), info.docs.clone())).collect()
    }

    /// The path, the nature and the doc comments of every analog node.
    #[getter]
    fn nodes(&self) -> Vec<(String, String, Vec<String>)> {
        self.metadata.nodes.iter().map(|info| (info.path.clone(), info.nature.clone(), info.docs.clone())).collect()
    }

    /// The path, the type and the doc comments of every discrete carrier.
    #[getter]
    fn carriers(&self) -> Vec<(String, String, Vec<String>)> {
        self.metadata.carriers.iter().map(|info| (info.path.clone(), info.value_type.clone(), info.docs.clone())).collect()
    }

    /// The instance, the two node paths and the kind of every branch.
    #[getter]
    fn branches(&self) -> Vec<(String, String, String, &'static str)> {
        self.metadata.branches.iter().map(|info| (info.instance.clone(), info.plus.clone(), info.minus.clone(), info.kind)).collect()
    }

    /// The path of the carrier and the doc comments of every definition.
    #[getter]
    fn drives(&self) -> Vec<(String, Vec<String>)> {
        self.metadata.drives.iter().map(|info| (info.path.clone(), info.docs.clone())).collect()
    }

    /// The kind, name, file, line and doc comments of every documented declaration.
    #[getter]
    fn documentation(&self) -> Vec<(&'static str, String, String, u32, Vec<String>)> {
        self.metadata.documentation.iter().map(|info| (info.kind, info.name.clone(), info.file.clone(), info.line, info.docs.clone())).collect()
    }

    /// A readable summary of the declared surface.
    fn __repr__(&self) -> String {
        let held = &self.metadata;
        format!("Metadata(params={}, ports={}, streams={}, aliases={}, items={}, sites={})", held.params.len(), held.ports.len(), held.streams.len(), held.aliases.len(), held.items.len(), held.sites.len())
    }
}

/// The native mirror of one declared param.
#[pyclass(module = "piperine._piperine", name = "_ParamInfo")]
pub(crate) struct NativeParamInfo {
    /// The Rust param information this object owns.
    info: ParamInfo,
}

impl NativeParamInfo {
    /// Registers the param class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeParamInfo>()
    }
}

#[pymethods]
impl NativeParamInfo {
    /// The instance's full path and the param's name.
    #[getter]
    fn path(&self) -> &str {
        &self.info.path
    }

    /// The parameter name within its instance.
    #[getter]
    fn name(&self) -> &str {
        &self.info.name
    }

    /// The type as the language writes it.
    #[getter]
    fn value_type(&self) -> &str {
        &self.info.value_type
    }

    /// The value the run uses, as its exact typed value.
    #[getter]
    fn value(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        PythonValue::of_cell(py, &self.info.value)
    }

    /// The text of the `where` clause; `None` for a param with none.
    #[getter]
    fn check(&self) -> Option<&str> {
        self.info.check.as_deref()
    }

    /// What of the param's value selects its body: `free`, `variant` (which variant it holds) or `whole`.
    #[getter]
    fn structure(&self) -> &'static str {
        match self.info.structure {
            ParamStructure::Free => "free",
            ParamStructure::Variant => "variant",
            ParamStructure::Whole => "whole",
        }
    }

    /// Whether a host may `set` the param.
    #[getter]
    fn settable(&self) -> bool {
        self.info.settable
    }

    /// Where the value came from: `default`, `alias <path>`, `placement` or `host`.
    #[getter]
    fn origin(&self) -> String {
        self.info.origin.to_string()
    }

    /// `yes`, or why the param has no gradient.
    #[getter]
    fn gradient(&self) -> String {
        self.info.gradient.to_string()
    }

    /// The default the module writes, as spelled; `None` for a param that writes none.
    #[getter]
    fn default(&self) -> Option<&str> {
        self.info.default.as_deref()
    }

    /// The doc comments of the param, as written.
    #[getter]
    fn docs(&self) -> Vec<String> {
        self.info.docs.clone()
    }

    /// A readable summary of the param.
    fn __repr__(&self) -> String {
        format!("ParamInfo(path={:?}, value_type={:?}, structure={})", self.info.path, self.info.value_type, self.structure())
    }
}

/// The native mirror of one top port.
#[pyclass(module = "piperine._piperine", name = "_PortInfo")]
pub(crate) struct NativePortInfo {
    /// The Rust port information this object owns.
    info: PortInfo,
}

impl NativePortInfo {
    /// Registers the port class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativePortInfo>()
    }
}

#[pymethods]
impl NativePortInfo {
    /// The port name on the top instance.
    #[getter]
    fn name(&self) -> &str {
        &self.info.name
    }

    /// `in`, `out` or `inout`.
    #[getter]
    fn direction(&self) -> &'static str {
        self.info.direction
    }

    /// The type of a discrete port, the nature of an analog one.
    #[getter]
    fn value_type(&self) -> &str {
        &self.info.value_type
    }

    /// The doc comments of the port, as written.
    #[getter]
    fn docs(&self) -> Vec<String> {
        self.info.docs.clone()
    }

    /// A readable summary of the port.
    fn __repr__(&self) -> String {
        format!("PortInfo(name={:?}, direction={:?}, value_type={:?})", self.info.name, self.info.direction, self.info.value_type)
    }
}

/// The native mirror of one record stream.
#[pyclass(module = "piperine._piperine", name = "_StreamInfo")]
pub(crate) struct NativeStreamInfo {
    /// The Rust stream information this object owns.
    info: StreamInfo,
}

impl NativeStreamInfo {
    /// Registers the stream class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeStreamInfo>()
    }
}

#[pymethods]
impl NativeStreamInfo {
    /// The full pin path of the stream.
    #[getter]
    fn path(&self) -> &str {
        &self.info.path
    }

    /// The value field names and their types, in source order.
    #[getter]
    fn fields(&self) -> Vec<(String, String)> {
        self.info.fields.clone()
    }

    /// A readable summary of the stream.
    fn __repr__(&self) -> String {
        format!("StreamInfo(path={:?}, fields={})", self.info.path, self.info.fields.len())
    }
}

/// The native mirror of one alias with its instances.
#[pyclass(module = "piperine._piperine", name = "_AliasInfo")]
pub(crate) struct NativeAliasInfo {
    /// The Rust alias information this object owns.
    info: AliasInfo,
}

impl NativeAliasInfo {
    /// Registers the alias class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeAliasInfo>()
    }
}

#[pymethods]
impl NativeAliasInfo {
    /// The alias's path.
    #[getter]
    fn path(&self) -> &str {
        &self.info.path
    }

    /// The target as written.
    #[getter]
    fn target(&self) -> &str {
        &self.info.target
    }

    /// The bindings of the alias's own block, as written: the param's name and the text of its value.
    #[getter]
    fn bindings(&self) -> Vec<(String, String)> {
        self.info.bindings.clone()
    }

    /// The paths of the instances placed through the alias, in the design's order.
    #[getter]
    fn instances(&self) -> Vec<String> {
        self.info.instances.clone()
    }

    /// The doc comments of the alias, as written.
    #[getter]
    fn docs(&self) -> Vec<String> {
        self.info.docs.clone()
    }

    /// A readable summary of the alias.
    fn __repr__(&self) -> String {
        format!("AliasInfo(path={:?}, target={:?}, instances={})", self.info.path, self.info.target, self.info.instances.len())
    }
}

/// The native mirror of one `pub` item.
#[pyclass(module = "piperine._piperine", name = "_ItemInfo")]
pub(crate) struct NativeItemInfo {
    /// The Rust item information this object owns.
    info: ItemInfo,
}

impl NativeItemInfo {
    /// Registers the item class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeItemInfo>()
    }
}

#[pymethods]
impl NativeItemInfo {
    /// The full path of the item.
    #[getter]
    fn path(&self) -> &str {
        &self.info.path
    }

    /// `node`, `carrier`, `let` or `instance`.
    #[getter]
    fn kind(&self) -> &'static str {
        self.info.kind
    }

    /// The nature of a node, the type of a carrier or a `let`, the module of an instance; `None` for a `let` that places one.
    #[getter]
    fn value_type(&self) -> Option<&str> {
        self.info.value_type.as_deref()
    }

    /// The doc comments of the item, as written.
    #[getter]
    fn docs(&self) -> Vec<String> {
        self.info.docs.clone()
    }

    /// A readable summary of the item.
    fn __repr__(&self) -> String {
        format!("ItemInfo(path={:?}, kind={:?}, value_type={:?})", self.info.path, self.info.kind, self.info.value_type)
    }
}

/// The native mirror of one `emit` site.
#[pyclass(module = "piperine._piperine", name = "_SiteInfo")]
pub(crate) struct NativeSiteInfo {
    /// The Rust site information this object owns.
    info: SiteInfo,
}

impl NativeSiteInfo {
    /// Registers the site class on the extension module.
    pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
        module.add_class::<NativeSiteInfo>()
    }
}

#[pymethods]
impl NativeSiteInfo {
    /// The full pin path of the stream the site writes.
    #[getter]
    fn stream(&self) -> &str {
        &self.info.stream
    }

    /// The fields the site gives and their types, in source order.
    #[getter]
    fn fields(&self) -> Vec<(String, String)> {
        self.info.fields.clone()
    }

    /// A readable summary of the site.
    fn __repr__(&self) -> String {
        format!("SiteInfo(stream={:?}, fields={})", self.info.stream, self.info.fields.len())
    }
}
