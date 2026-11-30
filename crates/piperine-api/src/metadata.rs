//! `Metadata`: what a design declares, read from the IR and the session with no analysis
//! (HII-10): every param of every instance with its type, value, `where` text and whether it is
//! structural; the top's ports with their direction and type; every record stream with its
//! fields. The value of a param is the one the run uses (a `set` of the request is applied).

use piperine_ir::{CarrierRole, TypeConstant, Ir, NodeRole, ValueType};

use crate::composite::CellShape;
use crate::params::Params;
use crate::table::TableCell;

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
    /// The text of the `where` clause; `None` for a param with none.
    pub check: Option<String>,
    /// Whether a write of the param re-creates the instance (a structural param).
    pub structural: bool,
}

/// A port of the top: a discrete `in` or `out` of a type, or an analog port of a nature.
#[derive(Debug, Clone, PartialEq)]
pub struct PortInfo {
    /// Port name on the top instance.
    pub name: String,
    /// `in` or `out` for a discrete port, `inout` for an analog one.
    pub direction: &'static str,
    /// The type of a discrete port, the nature of an analog one.
    pub value_type: String,
}

/// A record stream of an instance: its pin path and its value fields with their types.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamInfo {
    /// Full pin path of the stream.
    pub path: String,
    /// Value field names and their types.
    pub fields: Vec<(String, String)>,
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
    /// from: the elaborated value, a `set`'s, or what a placement derives from a `set` param.
    pub(crate) fn of(ir: &Ir, held: &Params) -> Metadata {
        let mut params = Vec::new();
        for instance in ir.instances() {
            let body = instance.body();
            for (i, param) in body.params().iter().enumerate() {
                let path = format!("{}.{}", instance.path(), param.name);
                let current = held.get(instance.path(), &param.name);
                let composite = if ir.is_composite_value(&param.value_type) {
                    CellShape::of(ir, &param.value_type).zip(held.composite_bytes(instance.path(), &param.name)).and_then(|(shape, bytes)| shape.decode(bytes).ok())
                } else if let (ValueType::Enum(_), Some(tag)) = (&param.value_type, current) {
                    // a unit enum param is its tag (PI-02), shown as the variant's name
                    CellShape::of(ir, &param.value_type).and_then(|shape| match &shape {
                        CellShape::Enum { tag_width, .. } => shape.decode(&(tag as i128).to_le_bytes()[..*tag_width]).ok(),
                        _ => None,
                    })
                } else {
                    None
                };
                let exact = Self::exact_cell(held, instance.path(), param);
                let value = match (composite, exact, instance.param(i), current) {
                    (Some(value), _, _, _) | (None, Some(value), _, _) => value,
                    (None, None, Some(TypeConstant::Bool(_)), Some(now)) => TableCell::Bool(now != 0.0),
                    (None, None, Some(TypeConstant::Integer(_)), Some(now)) => TableCell::Integer(held.exact_integer(instance.path(), &param.name).unwrap_or(now as i128)),
                    (None, None, Some(_), Some(now)) => TableCell::Real(now),
                    // a param with no default holds no value until a placement gives it one: the absent cell
                    (None, None, _, _) => TableCell::Absent,
                };
                params.push(ParamInfo {
                    name: param.name.clone(),
                    value_type: ir.written(&param.value_type),
                    value,
                    check: body.param_check_text(i),
                    structural: param.structural,
                    path,
                });
            }
        }
        let top = ir.top();
        let body = top.body();
        let mut declared: Vec<(&piperine_ir::IrOrigin, PortInfo)> = Vec::new();
        for node in body.nodes().iter().filter(|n| n.role == NodeRole::Port) {
            declared.push((&node.origin, PortInfo { name: node.name.clone(), direction: "inout", value_type: ir.nature(node.nature).name().to_string() }));
        }
        for carrier in body.carriers().iter().filter(|c| matches!(c.role, CarrierRole::In | CarrierRole::Out | CarrierRole::Reached)) {
            let direction = if carrier.role == CarrierRole::In { "in" } else { "out" };
            // a port of an array of carriers shows its length: `[bool; 4]`
            let ty = carrier.count.map_or_else(|| carrier.value_type.to_string(), |count| format!("[{}; {count}]", carrier.value_type));
            declared.push((&carrier.origin, PortInfo { name: carrier.name.clone(), direction, value_type: ty }));
        }
        declared.sort_by_key(|(origin, _)| (origin.file.clone(), origin.line, origin.column));
        let ports = declared.into_iter().map(|(_, port)| port).collect();
        let mut streams = Vec::new();
        for instance in ir.instances() {
            for stream in instance.body().streams() {
                let fields = stream.fields.iter().map(|f| (f.name.clone(), ir.written(&f.value_type))).collect();
                streams.push(StreamInfo { path: format!("{}.{}", instance.path(), stream.name), fields });
            }
        }
        Metadata { params, ports, streams }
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
        let param = |name: &str| BodyParam { name: name.into(), value_type: ValueType::F64, default: None, check: None, structural: false, origin: origin.clone() };
        let body = b.body(BodySpec { name: "Top".into(), origin: origin.clone(), params: vec![param("given"), param("missing")], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
        let top = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body, parent: None, nodes: vec![], params: vec![TypeConstant::Real(piperine_ir::IrReal::new(2.0))], origin });
        let ir = b.finish(top);
        let metadata = Metadata::of(&ir, &Params::of(&ir));
        let values: Vec<(&str, &TableCell)> = metadata.params.iter().map(|p| (p.name.as_str(), &p.value)).collect();
        assert_eq!(values.len(), 2, "{values:?}");
        assert!(values.iter().any(|(name, value)| *name == "missing" && **value == TableCell::Absent), "{values:?}");
        assert!(values.iter().all(|(_, value)| **value != TableCell::Text(String::new())), "no empty text stands for a value: {values:?}");
    }
}
