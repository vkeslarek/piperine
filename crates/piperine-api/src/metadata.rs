//! `Metadata`: what a design declares, read from the IR and the session with no analysis: every param of every instance with its type, value, `where` text and whether it is
//! structural; the top's ports with their direction and type; every record stream with its
//! fields; the `pub` items and the `emit` sites (`metadata/items.rs`). The value of a param is the one the run uses (a `set` of the
//! request is applied). Each item carries the doc comments written on it, as written (`metadata/documentation.rs`), and the
//! elaborated netlist is listed too (`metadata/netlist.rs`).

mod documentation;
mod items;
mod netlist;
mod signals;

use piperine_ir::{CarrierRole, HoistedParam, InstanceHandle, IrOrigin, OperatorHandle, ParamOrigin, TypeConstant, Ir, NodeRole, ValueType};
use piperine_language::pom::{Design, Reflect};
use piperine_plan::{BodyPlan, GradientReach, PinLayout};

pub(crate) use items::DeclaredItems;
pub use documentation::DocumentationInfo;
pub use items::{ItemInfo, SiteInfo};
pub use netlist::{BranchInfo, CarrierInfo, DriveInfo, InstanceInfo, NodeInfo};

use documentation::DeclaredDocs;
use signals::ListedSignal;

use crate::composite::CellShape;
use crate::gradients::{GradientAvailability, NoGradientReason};
use crate::params::Params;
use crate::session::ParamPath;
use crate::table::TableCell;

/// Where the value a param of an instance holds came from (§21 rule 11): the last of these that bound it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamSource {
    /// The module's default.
    Default,
    /// The block of the alias at this path.
    Alias(String),
    /// The placement's own block.
    Placement,
    /// A `set` the host made since elaboration.
    Host,
}

impl std::fmt::Display for ParamSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParamSource::Default => write!(f, "default"),
            ParamSource::Alias(path) => write!(f, "alias {path}"),
            ParamSource::Placement => write!(f, "placement"),
            ParamSource::Host => write!(f, "host"),
        }
    }
}

impl ParamSource {
    /// The source the elaborator recorded.
    fn recorded(origin: &ParamOrigin) -> ParamSource {
        match origin {
            ParamOrigin::Default => ParamSource::Default,
            ParamOrigin::Alias(path) => ParamSource::Alias(path.clone()),
            ParamOrigin::Placement => ParamSource::Placement,
        }
    }
}

/// An alias of the design as its source declares it (§8.6), read from the object model at elaboration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredAlias {
    /// The alias's path: `CMim`, `lib::CMim`.
    pub path: String,
    /// The target as written, generic arguments included.
    pub target: String,
    /// The path of the alias the target names, when it names one; `None` for a target that is a module.
    pub target_alias: Option<String>,
    /// The bindings of the alias's own block, as written: the param's name and the text of its value.
    pub bindings: Vec<(String, String)>,
}

impl DeclaredAlias {
    /// Every alias of `design`, in source order.
    pub(crate) fn of_design(design: &Design) -> Vec<DeclaredAlias> {
        design
            .declarations()
            .into_iter()
            .filter_map(|declaration| declaration.as_alias())
            .map(|alias| DeclaredAlias {
                path: alias.qualified_name(),
                target: alias.target_path().text().to_string(),
                target_alias: alias.target().and_then(|target| target.as_alias()).map(|target| target.qualified_name()),
                bindings: alias.bindings().into_iter().map(|binding| (binding.name().to_string(), binding.value().text().to_string())).collect(),
            })
            .collect()
    }
}

/// An alias listed with the instances placed through it (§21 rule 12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasInfo {
    /// The alias's path.
    pub path: String,
    /// The target as written.
    pub target: String,
    /// The bindings of the alias's own block, as written.
    pub bindings: Vec<(String, String)>,
    /// The paths of the instances placed through it, directly or through an alias whose target it is, in the design's order;
    /// none for an alias nothing places.
    pub instances: Vec<String>,
    /// The doc comments of the alias, as written.
    pub docs: Vec<String>,
}

/// A param of an instance of the design.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamInfo {
    /// The instance's full path and the param's name: `Top.r1.r`.
    pub path: String,
    /// Parameter name within the instance.
    pub name: String,
    /// The type as the language writes it: `f64`, `bool`, `u8`.
    pub value_type: String,
    /// The value the run uses: the elaborated one, the one a `set` of the request gave, or the one
    /// a placement derives from it.
    pub value: TableCell,
    /// The `where` clause, as spelled; `None` for a param with none.
    pub check: Option<String>,
    /// What of the param's value selects its body: nothing, which variant it holds (a `set` that keeps the variant is
    /// taken), or the whole value (a write of it re-creates the instance).
    pub structure: piperine_ir::ParamStructure,
    /// Whether a host may `set` the param: not one of an elaboration-value type (§23.1 rule 7), nor one of an instance of a
    /// module with a result, fixed in the code of the body that holds it.
    pub settable: bool,
    /// Where the value came from: the module's default, an alias, the placement, or a `set` of the host.
    pub origin: ParamSource,
    /// Whether a run may ask for derivatives with respect to the param, or why it has none.
    pub gradient: GradientAvailability,
    /// The default the module writes, as spelled; `None` for a param that writes none.
    pub default: Option<String>,
    /// The doc comments of the param, as written.
    pub docs: Vec<String>,
}

/// A port of the top: a discrete `in` or `out` of a type, or a port of a nature, analog or resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct PortInfo {
    /// Port name on the top instance.
    pub name: String,
    /// `in` or `out` for a discrete port, `inout` for a port of an analog or a resolved nature.
    pub direction: &'static str,
    /// The type of a discrete port, the nature of an `inout` one.
    pub value_type: String,
    /// The doc comments of the port, as written.
    pub docs: Vec<String>,
}

/// A record stream of an instance: its path and its value fields with their types.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamInfo {
    /// Full path of the stream: the instance whose code writes it, and its name.
    pub path: String,
    /// The fields of its records and their types: those of every `emit` site of the instance, a text a site writes among
    /// them (§19 rule 12).
    pub fields: Vec<(String, String)>,
}

/// An operating-point variable of the design: a named `let`, or a signal an `analog` block defines, that a run can print (§21 rule 6).
#[derive(Debug, Clone, PartialEq)]
pub struct OperatingPointVariableInfo {
    /// The path a `print` entry names it by: the instance's full path and the name of the `let` or the signal.
    pub path: String,
    /// The type as the language writes it.
    pub value_type: String,
    /// The doc comments of the `let` or of the signal, as written.
    pub docs: Vec<String>,
}

/// What a session's design declares.
#[derive(Debug, Clone, PartialEq)]
pub struct Metadata {
    /// Parameters of all instances.
    pub params: Vec<ParamInfo>,
    /// Ports of the top instance.
    pub ports: Vec<PortInfo>,
    /// Record streams of all instances.
    pub streams: Vec<StreamInfo>,
    /// Every alias of the design with the instances placed through it.
    pub aliases: Vec<AliasInfo>,
    /// Operating-point variables of all instances.
    pub operating_point_variables: Vec<OperatingPointVariableInfo>,
    /// The `pub` items of all instances.
    pub items: Vec<ItemInfo>,
    /// Every `emit` site of all instances.
    pub sites: Vec<SiteInfo>,
    /// Every instance of the design.
    pub instances: Vec<InstanceInfo>,
    /// Every analog node.
    pub nodes: Vec<NodeInfo>,
    /// Every discrete carrier.
    pub carriers: Vec<CarrierInfo>,
    /// Every branch.
    pub branches: Vec<BranchInfo>,
    /// Every definition of a carrier.
    pub drives: Vec<DriveInfo>,
    /// Every documented declaration of the design's own source.
    pub documentation: Vec<DocumentationInfo>,
}

impl Metadata {
    /// The exact cell of a param of a number width: the bytes the table holds for it; `None` for any other type.
    fn exact_cell(held: &Params, instance: &str, param: &piperine_ir::BodyParam) -> Option<TableCell> {
        if !crate::number_cell::NumberCell::is_number_width(&param.value_type) {
            return None;
        }
        held.exact_bytes(instance, &param.name).and_then(|bytes| crate::number_cell::NumberCell::decode(&param.value_type, bytes).ok())
    }

    /// The metadata of `ir`, each param shown with its value in `held`, the table a run starts
    /// from: the elaborated value, a `set`'s, or what a placement derives from a `set` param. `excluded` are the params the
    /// request gives no gradient.
    pub(crate) fn of(ir: &Ir, held: &Params, declared: &DeclaredItems, excluded: &[ParamPath]) -> Metadata {
        let docs = declared.docs();
        let netlist = netlist::Netlist::of(ir, docs);
        let sites = SiteInfo::of(ir);
        Metadata {
            params: Self::params_of(ir, held, docs, excluded),
            ports: Self::ports_of(ir, docs),
            streams: Self::streams_of(ir, &sites),
            aliases: Self::aliases(ir, &declared.aliases, docs),
            operating_point_variables: Self::operating_point_variables(ir, docs),
            items: declared.items(ir),
            sites,
            instances: netlist.instances,
            nodes: netlist.nodes,
            carriers: netlist.carriers,
            branches: netlist.branches,
            drives: netlist.drives,
            documentation: docs.listed(),
        }
    }

    /// Every param of every instance, in instance and declaration order.
    fn params_of(ir: &Ir, held: &Params, docs: &DeclaredDocs, excluded: &[ParamPath]) -> Vec<ParamInfo> {
        let mut params = Vec::new();
        let reach = GradientReach::of(ir);
        for instance in ir.instances() {
            for (i, param) in instance.body().params().iter().enumerate().filter(|(_, param)| param.is_declared()) {
                let is_excluded = excluded.iter().any(|path| path.instance == instance.path() && path.param == param.name);
                let gradient = if is_excluded { GradientAvailability::None(NoGradientReason::Excluded) } else { reach.param(instance.id(), i as u32).into() };
                let info = Self::param_info(ir, held, &instance, i, param);
                params.push(ParamInfo { gradient, check: docs.condition_at(&param.origin).or(info.check), default: docs.default_at(&param.origin), docs: docs.at(&param.origin, &["Param"]), ..info });
            }
            for operator in ir.operators_of(instance) {
                params.extend(operator.params().iter().map(|param| {
                    let declared = docs.named("Param", &format!("{}::{}", operator.module(), param.name));
                    ParamInfo { docs: declared, ..Self::operator_param_info(ir, &operator, param) }
                }));
            }
        }
        params
    }

    /// The param `param` of an instance of a module with a result (§8.3), fixed at elaboration in the code of the body that holds it: its
    /// value, or the absent cell for one the placement derives from a param of its placer, which is read by printing its path.
    fn operator_param_info(ir: &Ir, operator: &OperatorHandle<'_>, param: &HoistedParam) -> ParamInfo {
        let value = match (&param.value_type, param.value) {
            (ValueType::Text, Some(TypeConstant::Integer(index))) => u32::try_from(index).ok().and_then(|index| ir.text(index)).map(|text| TableCell::Text(text.to_string())),
            (value_type, Some(constant)) => PinLayout::bytes_in(ir, value_type, constant).and_then(|bytes| match CellShape::of(ir, value_type) {
                Some(shape) => shape.decode(&bytes).ok(),
                None => TableCell::decode(value_type, &bytes).ok(),
            }),
            (_, None) => None,
        };
        ParamInfo {
            path: format!("{}.{}", operator.path(), param.name),
            name: param.name.clone(),
            value_type: ir.written(&param.value_type),
            value: value.unwrap_or(TableCell::Absent),
            check: None,
            structure: piperine_ir::ParamStructure::Whole,
            settable: false,
            origin: ParamSource::recorded(&param.origin),
            gradient: GradientAvailability::None(NoGradientReason::Structural),
            default: None,
            docs: Vec::new(),
        }
    }

    /// The cell of a composite or enum param as the table holds it; `None` for any other type.
    fn structured_cell(ir: &Ir, held: &Params, instance: &InstanceHandle<'_>, i: usize, param: &piperine_ir::BodyParam, current: Option<f64>) -> Option<TableCell> {
        if ir.is_composite_value(&param.value_type) {
            CellShape::of(ir, &param.value_type).zip(held.composite_bytes(instance.path(), &param.name)).and_then(|(shape, bytes)| shape.decode(bytes).ok())
        } else if let (ValueType::Enum(_), Some(tag)) = (&param.value_type, current) {
            // a unit enum param is its tag (PI-02), shown as the variant's name, or the levels of its hand-written `Repr`;
            // a tag an `f64` rounds is the one the host gave, or the elaborated one the value still is
            let elaborated = || instance.param(i).and_then(|given| ir.tag_pattern(&param.value_type, *given)).filter(|elaborated| *elaborated as f64 == tag);
            let tag = held.exact_integer(instance.path(), &param.name).or_else(elaborated).unwrap_or(tag as i128);
            CellShape::of(ir, &param.value_type).and_then(|shape| match &shape {
                CellShape::Enum { .. } | CellShape::Levels(_) => shape.decode(&tag.to_le_bytes()[..shape.width()]).ok(),
                _ => None,
            })
        } else {
            None
        }
    }

    /// The cell of a `str` param: the text its constant indexes in the design's table, fixed at elaboration; `None` for any
    /// other type.
    fn text_cell(ir: &Ir, instance: &InstanceHandle<'_>, i: usize, param: &piperine_ir::BodyParam) -> Option<TableCell> {
        if param.value_type != ValueType::Text {
            return None;
        }
        let text = match instance.param(i) {
            Some(TypeConstant::Integer(index)) => usize::try_from(*index).ok().and_then(|index| ir.texts().get(index)),
            _ => None,
        };
        // a param with no value, or an index outside the table: the absent cell, never another text
        Some(text.map_or(TableCell::Absent, |text| TableCell::Text(text.clone())))
    }

    /// Param `i` of `instance`: its type, its value as the run uses it, its `where` text and its origin. Its gradient is the
    /// caller's, which walks the design once.
    fn param_info(ir: &Ir, held: &Params, instance: &InstanceHandle<'_>, i: usize, param: &piperine_ir::BodyParam) -> ParamInfo {
        let current = held.get(instance.path(), &param.name);
        let composite = Self::structured_cell(ir, held, instance, i, param, current);
        let exact = Self::exact_cell(held, instance.path(), param).or_else(|| Self::text_cell(ir, instance, i, param));
        let value = match (composite, exact, instance.param(i), current) {
            (Some(value), _, _, _) | (None, Some(value), _, _) => value,
            (None, None, Some(TypeConstant::Bool(_)), Some(now)) => TableCell::Bool(now != 0.0),
            (None, None, Some(TypeConstant::Integer(_)), Some(now)) => TableCell::Integer(held.exact_integer(instance.path(), &param.name).unwrap_or(now as i128)),
            (None, None, Some(_), Some(now)) => TableCell::Real(now),
            // a param with no default holds no value until a placement gives it one: the absent cell
            (None, None, _, _) => TableCell::Absent,
        };
        let origin = match (held.is_host_set(instance.path(), &param.name), instance.param_origins().get(i)) {
            (true, _) => ParamSource::Host,
            (false, Some(recorded)) => ParamSource::recorded(recorded),
            (false, None) => ParamSource::Default,
        };
        ParamInfo { path: format!("{}.{}", instance.path(), param.name), name: param.name.clone(), value_type: ir.written(&param.value_type), value, check: instance.body().param_check_text(i), structure: param.structure, settable: param.value_type != ValueType::Text, origin, default: None, docs: Vec::new(), gradient: GradientAvailability::None(NoGradientReason::DiscreteOnly) }
    }

    /// The top's ports in source order.
    fn ports_of(ir: &Ir, docs: &DeclaredDocs) -> Vec<PortInfo> {
        let body = ir.top().body();
        let mut declared: Vec<(&piperine_ir::IrOrigin, PortInfo)> = Vec::new();
        for node in body.nodes().iter().filter(|n| n.role == NodeRole::Port) {
            declared.push((&node.origin, PortInfo { name: node.name.clone(), direction: "inout", value_type: ir.nature(node.nature).name().to_string(), docs: docs.at(&node.origin, &["Port"]) }));
        }
        for carrier in body.carriers() {
            // a port of a resolved nature is written with no direction and both reads and drives its net
            let direction = match carrier.role {
                CarrierRole::In => "in",
                CarrierRole::Out => "out",
                CarrierRole::Resolved { port: true, .. } => "inout",
                _ => continue,
            };
            // the type as the source writes it (`Bit`, `Bit<u8>`); a port of an array of carriers shows its length: `[Bit; 4]`
            let element = docs.carrier_type(&carrier.origin, &carrier.name, ir.written(&carrier.value_type));
            let ty = carrier.count.map_or_else(|| element.clone(), |count| format!("[{element}; {count}]"));
            declared.push((&carrier.origin, PortInfo { name: carrier.name.clone(), direction, value_type: ty, docs: docs.at(&carrier.origin, &["Port"]) }));
        }
        declared.sort_by_key(|(origin, _)| (origin.file.clone(), origin.line, origin.column));
        declared.into_iter().map(|(_, port)| port).collect()
    }

    /// Every record stream of every instance, `sites` being those of the design.
    fn streams_of(ir: &Ir, sites: &[SiteInfo]) -> Vec<StreamInfo> {
        let mut streams = Vec::new();
        for instance in ir.instances() {
            for stream in instance.body().streams() {
                let path = stream.path(instance.path());
                // a stream with no site, as one of an extern device, has the fields it is declared with
                let written = sites.iter().filter(|site| site.stream == path).flat_map(|site| site.fields.iter().cloned());
                let declared = stream.fields.iter().map(|f| (f.name.clone(), ir.written(&f.value_type)));
                let mut fields: Vec<(String, String)> = Vec::new();
                for field in written.chain(declared) {
                    if fields.iter().all(|(name, _)| *name != field.0) {
                        fields.push(field);
                    }
                }
                streams.push(StreamInfo { path, fields });
            }
        }
        streams
    }

    /// The variables a `print` reads, in instance order: the `let`s of the instance in the order the body lists them, then the signals its
    /// `analog` block defines in the order of the source. A `let` the device library does not carry is left out: a `print` of its path is
    /// refused (`ObservablePath::resolve`).
    fn operating_point_variables(ir: &Ir, docs: &DeclaredDocs) -> Vec<OperatingPointVariableInfo> {
        let mut variables = Vec::new();
        for instance in ir.instances() {
            let body = instance.body();
            let named = |name: &str, value_type: &ValueType, origin: &IrOrigin| OperatingPointVariableInfo {
                path: format!("{}.{name}", instance.path()),
                value_type: ir.written(value_type),
                docs: docs.at(origin, &["Let", "Signal", "Port"]),
            };
            let lets = body.observables().iter().enumerate().filter(|(k, observable)| observable.signal_nature().is_none() && BodyPlan::can_carry_observable(body, *k));
            variables.extend(lets.map(|(_, observable)| named(&observable.host_name(), ir.expression_type(observable.expression), &observable.origin)));
            variables.extend(ListedSignal::defined(ir, body).into_iter().map(|signal| named(signal.name, &ValueType::F64, signal.origin)));
        }
        variables
    }

    /// Each declared alias with the instances placed through it: through its own name, or through an alias whose chain reaches it.
    fn aliases(ir: &Ir, declared: &[DeclaredAlias], docs: &DeclaredDocs) -> Vec<AliasInfo> {
        declared
            .iter()
            .map(|alias| AliasInfo {
                path: alias.path.clone(),
                target: alias.target.clone(),
                bindings: alias.bindings.clone(),
                docs: docs.named("Alias", &alias.path),
                instances: ir.instances().filter(|instance| instance.alias().is_some_and(|head| Self::chain(declared, head).contains(&alias.path.as_str()))).map(|instance| instance.path().to_string()).collect(),
            })
            .collect()
    }

    /// The paths from the alias `head` to the end of its chain, `head` first; stops before a path met twice.
    fn chain<'a>(declared: &'a [DeclaredAlias], head: &'a str) -> Vec<&'a str> {
        let mut chain = vec![head];
        while let Some(next) = declared.iter().find(|a| Some(a.path.as_str()) == chain.last().copied()).and_then(|a| a.target_alias.as_deref()) {
            if chain.contains(&next) {
                break;
            }
            chain.push(next);
        }
        chain
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piperine_ir::{BodySpec, InstanceSpec, IrBuilder, IrOrigin, BodyParam, ValueType};

    #[test]
    fn a_param_no_placement_gave_a_value_is_the_absent_cell() {
        // part VIII: a param with no value shows the absent cell (an empty field, `null` in JSON), never an empty text
        // standing in for a value; a param that has one shows it
        let origin = IrOrigin { file: "top.msl".into(), line: 1, column: 1 };
        let mut b = IrBuilder::new();
        let param = |name: &str| BodyParam { name: name.into(), value_type: ValueType::F64, default: None, check: None, check_label: None, structure: Default::default(), source: Default::default(), origin: origin.clone() };
        let body = b.body(BodySpec { name: "Top".into(), origin: origin.clone(), params: vec![param("given"), param("missing")], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
        let top = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body, parent: None, nodes: vec![], params: vec![TypeConstant::Real(piperine_ir::IrReal::new(2.0))], origin });
        let ir = b.finish(top);
        let metadata = Metadata::of(&ir, &Params::of(&ir), &DeclaredItems::default(), &[]);
        let values: Vec<(&str, &TableCell)> = metadata.params.iter().map(|p| (p.name.as_str(), &p.value)).collect();
        assert_eq!(values.len(), 2, "{values:?}");
        assert!(values.iter().any(|(name, value)| *name == "missing" && **value == TableCell::Absent), "{values:?}");
        assert!(values.iter().all(|(_, value)| **value != TableCell::Text(String::new())), "no empty text stands for a value: {values:?}");
    }
}
