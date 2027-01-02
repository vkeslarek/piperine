//! `Params`: the host's table of every instance's param values, and the recomputation of what
//! derives from a param a host sets (X9; LRM 23.1 rule 6). A
//! placement `Child(..) { r: rr }` gives the child a param that is an expression over its
//! parent's; the circuit holds each param as a net, so a `set` of `rr` alone would leave `r` at
//! the value it folded to at elaboration. A param nothing bound holds its default (§8.1.16), which follows the params it
//! reads in the same way until the host gives the param (§8.1.17). `Params::set` walks the design's `DerivePlan` from the
//! changed param down (a parent before its children), asks the compiled device for each value,
//! and hands every changed param to the caller's writer as one, in instance order. A writer that
//! refuses them takes none: the set changes nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use piperine_ir::{BodyId, InstanceHandle, Ir, TypeConstant, ValueType};
use piperine_plan::{DeriveBinding, DeriveParamReads, DeriveSource, CompositeLayout, DerivePlan, PinLayout};
use piperine_solver::prelude::ParamValue;
use piperine_transpile::Compiled;

use crate::composite::CellShape;
use crate::failure::Failure;
use crate::given_part::GivenPart;
use crate::host_value::HostValue;
use crate::leaf_encoding::LeafEncoding;
use crate::number_cell::NumberCell;

/// What recomputes a derived param (§8.1.16, §8.1.19, §8.1.23): the compiled device's generated function `k`, over the pin bytes of the
/// params of the instance its expression reads, one after another in declaration order, each as wide as its pin, giving the `width` pin bytes of the child's param. A param
/// crosses as the typed value it is, never as an `f64`.
pub trait Derive {
    /// The pin bytes of derived param `k`, or why there are none.
    fn derive(&self, k: u32, params: &[u8], width: usize) -> Result<Vec<u8>, String>;
}

impl Derive for Compiled {
    fn derive(&self, k: u32, params: &[u8], width: usize) -> Result<Vec<u8>, String> {
        Compiled::derive(self, k, params, width).ok_or_else(|| format!("the expression of its placement or of its default gives no value for these params: it panics over them, or the compiled design has no derive function {k} for {} bytes of params and a {width}-byte param", params.len()))
    }
}

/// The `Derive` of a design that was not compiled: `Session::describe` holds it when the request sets no param or the design derives
/// nothing, so no derive is asked of it; one that is asked is refused, and `Params` names the derived param in `E0802`.
pub struct Underived;

impl Derive for Underived {
    fn derive(&self, k: u32, _params: &[u8], _width: usize) -> Result<Vec<u8>, String> {
        Err(format!("the design was not compiled, so it has no derive function {k}"))
    }
}

/// The pin bytes of a scalar param and the value they hold: a real, a flag, an integer exactly, an enum's tag.
struct PinBytes;

impl PinBytes {
    /// The pin bytes of a param of type `ty` holding `value` (`exact` when no `f64` holds the integer), `width` bytes wide.
    fn encode(ty: &ValueType, value: f64, exact: Option<i128>, width: usize) -> Vec<u8> {
        match ty {
            ValueType::F64 => value.to_le_bytes().to_vec(),
            ValueType::Bool => vec![u8::from(value != 0.0)],
            // a `str` is the index of its text, an integer of the pin's width
            ValueType::Text => (value as i128).to_le_bytes()[..width.min(16)].to_vec(),
            _ => exact.unwrap_or(value as i128).to_le_bytes()[..width.min(16)].to_vec(),
        }
    }

    /// The value pin bytes hold as the table keeps it, and the integer when no `f64` holds it.
    fn decode(ty: &ValueType, bytes: &[u8]) -> (f64, Option<i128>) {
        match ty {
            ValueType::F64 => (bytes.try_into().map_or(f64::NAN, f64::from_le_bytes), None),
            ValueType::Bool => (f64::from(u8::from(bytes.first().is_some_and(|byte| *byte != 0))), None),
            // the index of a `str` param's text: no `set` writes it, so no number is read back from it
            ValueType::Text => (f64::NAN, None),
            ValueType::Integer(_) => {
                let mut wide = [if bytes.last().is_some_and(|byte| byte & 0x80 != 0) { 0xff } else { 0 }; 16];
                wide[..bytes.len().min(16)].copy_from_slice(&bytes[..bytes.len().min(16)]);
                let value = i128::from_le_bytes(wide);
                (value as f64, (value.unsigned_abs() > 1 << 53).then_some(value))
            }
            _ => {
                let mut wide = [0u8; 16];
                wide[..bytes.len().min(16)].copy_from_slice(&bytes[..bytes.len().min(16)]);
                let value = i128::from_le_bytes(wide);
                (value as f64, (value.unsigned_abs() > 1 << 53).then_some(value))
            }
        }
    }
}

/// One param a `set` changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Changed {
    /// Path of the instance owning the parameter.
    pub instance: String,
    /// Parameter name within the instance.
    pub param: String,
    /// Declared parameter type.
    pub value_type: ValueType,
    /// Previous numeric value.
    pub old: f64,
    /// New numeric value.
    pub value: f64,
    /// Whether the param was recomputed from another (not the one the host set).
    pub derived: bool,
    /// The leaves the host gave, when it gave parts of a composite param and not the whole of it: the rest of the param
    /// keeps following the default it holds (§23.1 rule 6). Empty for a param given whole.
    pub parts: Vec<GivenPart>,
    /// The bytes a composite param holds after the change, when it is one (§8.1.23: a param bound from another follows it); `value` is
    /// then unused.
    pub bytes: Option<Vec<u8>>,
    /// The bytes it held before.
    pub old_bytes: Option<Vec<u8>>,
    /// The value as the host wrote it, when `value` cannot show it (an exact integer, a leaf of a composite): what a refusal names.
    pub text: Option<String>,
}

impl Changed {
    /// The value as a refusal names it: the host's own text, else the number.
    pub fn shown(&self) -> String {
        self.text.clone().unwrap_or_else(|| self.value.to_string())
    }

    /// `<instance>.<param>`.
    pub fn label(&self) -> String {
        format!("{}.{}", self.instance, self.param)
    }

    /// The value as the circuit takes it: what the host gave stays a real, a `bool`'s 0 or 1 is a bool.
    pub fn param_value(&self) -> ParamValue {
        match &self.bytes {
            Some(bytes) => ParamValue::Bytes(bytes.clone()),
            None => self.encoded(self.value),
        }
    }

    /// The value before the `set`, as the circuit takes it.
    pub fn old_value(&self) -> ParamValue {
        match &self.old_bytes {
            Some(bytes) => ParamValue::Bytes(bytes.clone()),
            None => self.encoded(self.old),
        }
    }

    /// Encodes a numeric value for the circuit using the parameter type and origin.
    fn encoded(&self, v: f64) -> ParamValue {
        match (&self.value_type, self.derived) {
            (ValueType::Bool, derived) if derived || Changed::is_flag(v) => ParamValue::Bool(v != 0.0),
            (ty, _) if Changed::holds_integer(ty) => ParamValue::Integer(v as i64),
            _ => ParamValue::Real(v),
        }
    }

    /// Whether `value` is a flag, 0 or 1, the only numbers a host gives a `bool`.
    fn is_flag(value: f64) -> bool {
        value == 0.0 || value == 1.0
    }

    /// Whether a param of `ty` is an integer pin: an integer, or a unit enum held as its tag.
    fn holds_integer(ty: &ValueType) -> bool {
        ty.is_integer() || matches!(ty, ValueType::Enum(_))
    }
}

/// The values of every param of every instance, by instance in the IR's order.
#[derive(Debug, Clone)]
pub struct Params {
    /// What derives from what.
    plan: DerivePlan,
    /// The params of every instance. A table that is a copy of another shares each until one writes it.
    instances: Vec<Arc<Slot>>,
    /// The places of `instances` in the order of their paths, for `Params::place`.
    by_path: Arc<[u32]>,
    /// The integers a host gave that no `f64` holds exactly, by `(instance, param)`: the table's own value is the
    /// nearest `f64`.
    exact: std::collections::BTreeMap<(String, String), i128>,
    /// The params a `set` of the host wrote since elaboration, by `(instance, param)`: their origin is the host (§21 rule 11), and
    /// none of them holds its default any more (§8.1.17).
    host_set: std::collections::BTreeSet<(String, String)>,
    /// The leaves a `set` of the host wrote of a composite param it did not give whole, by `(instance, param)`: a default
    /// recomputed keeps them.
    parts: std::collections::BTreeMap<(String, String), Vec<GivenPart>>,
}

/// The values of one instance's params.
#[derive(Debug, Clone)]
struct Slot {
    /// The instance's path.
    path: String,
    /// What the instances of its body share.
    shape: Arc<SlotShape>,
    /// Each param's value as an `f64` (a unit enum's tag, a flag as 0 or 1), in the order of `shape.params`.
    values: Vec<f64>,
    /// The bytes each composite pin holds (its value bytes), in the order of `shape.composites`.
    composites: Vec<Vec<u8>>,
    /// The bytes each pin of a number width holds, in the order of `shape.exacts`: those params have no `f64` view, so the
    /// exact cell reads these.
    exacts: Vec<Vec<u8>>,
}

impl Slot {
    /// The position of the param `name` in declaration order.
    fn position(&self, name: &str) -> Option<usize> {
        self.shape.params.iter().position(|param| param.name == name)
    }

    /// The type of the param `name`.
    fn type_of(&self, name: &str) -> Option<&ValueType> {
        self.position(name).map(|at| &self.shape.params[at].value_type)
    }

    /// The composite param `name`: its layout and shape, and its bytes.
    fn composite(&self, name: &str) -> Option<(&CompositeParam, &[u8])> {
        let at = self.shape.composites.iter().position(|composite| composite.name == name)?;
        Some((&self.shape.composites[at], &self.composites[at]))
    }

    /// The bytes of the param `name` of a number width.
    fn exact(&self, name: &str) -> Option<&[u8]> {
        let at = self.shape.exacts.iter().position(|exact| exact == name)?;
        Some(&self.exacts[at])
    }
}

/// What every instance of one body shares of its params.
#[derive(Debug)]
struct SlotShape {
    /// Each param, in declaration order.
    params: Vec<SlotParam>,
    /// The composite params.
    composites: Vec<CompositeParam>,
    /// The params of a number width (`f32`, `f16`, `f128`, an integer wider than 64 bits).
    exacts: Vec<String>,
    /// The names of the params that declare a `where`.
    guarded: Vec<String>,
    /// The `where`s the instance's device judges.
    checks: Vec<ParamCheck>,
}

impl SlotShape {
    /// The shape of the body of `instance`, whose composite params are `composites` and whose params of a number width are
    /// `exacts`.
    fn of(ir: &Ir, instance: InstanceHandle<'_>, composites: Vec<CompositeParam>, exacts: Vec<String>) -> SlotShape {
        let declared = instance.body().params();
        let params = declared
            .iter()
            .map(|param| SlotParam { name: param.name.clone(), value_type: param.value_type.clone(), width: PinLayout::in_ir(ir, &param.value_type).map_or(0, |layout| layout.size() as usize) })
            .collect();
        let guarded = declared.iter().filter(|param| param.check.is_some()).map(|param| param.name.clone()).collect();
        let checks = declared
            .iter()
            .enumerate()
            .filter_map(|(at, param)| {
                let condition = param.check?;
                let read = DeriveParamReads::of(ir, condition);
                let reads = declared.iter().enumerate().filter(|(index, _)| read.contains(&(*index as u32))).map(|(_, read)| read.name.clone()).collect();
                Some(ParamCheck { pin: param.check_name(), label: param.check_label.clone().unwrap_or_else(|| param.name.clone()), reads, text: instance.body().param_check_text(at).map(|text| ParamCheck::unwrapped(&text).to_string()).unwrap_or_default() })
            })
            .collect();
        SlotShape { params, composites, exacts, guarded, checks }
    }
}

/// One param as its body declares it.
#[derive(Debug)]
struct SlotParam {
    /// The name.
    name: String,
    /// The type.
    value_type: ValueType,
    /// The width of its pin in bytes.
    width: usize,
}

/// One `where` an instance's device judges: what a refusal of a write is traced back through.
#[derive(Debug)]
struct ParamCheck {
    /// The name of its check pin.
    pin: String,
    /// What it judges, as the pin name says it.
    label: String,
    /// The params of the instance it reads.
    reads: Vec<String>,
    /// The condition, as the module writes it.
    text: String,
}

impl ParamCheck {
    /// `text`, a printed expression, without the parentheses that hold the whole of it, as a module writes a condition.
    fn unwrapped(text: &str) -> &str {
        let Some(inner) = text.strip_prefix('(').and_then(|rest| rest.strip_suffix(')')) else { return text };
        let mut open = 0_i32;
        for character in inner.chars() {
            open += match character {
                '(' => 1,
                ')' => -1,
                _ => 0,
            };
            // the first parenthesis closed before the end: the two at the ends hold two parts, not the whole
            if open < 0 {
                return text;
            }
        }
        inner
    }
}

/// A composite param of a body: its layout and its shape.
#[derive(Debug)]
struct CompositeParam {
    /// The param's name.
    name: String,
    /// The layout of its pin.
    layout: CompositeLayout,
    /// Its shape, which names the type of each scalar leaf (`None` for a type the host's decoder has no shape of).
    shape: Option<CellShape>,
}

/// What the user named and gave, as a refusal of the value quotes it.
pub(crate) struct Stated {
    /// The param, or the leaf, as the user named it.
    pub(crate) label: String,
    /// The value as the refusal writes it.
    pub(crate) shown: String,
}

impl Stated {
    /// The `E0802` that refuses the value for `why`.
    fn refusal(&self, why: &str) -> Failure {
        Failure::Host { code: "E0802", message: format!("`{}` refuses the value {}: {why}", self.label, self.shown) }
    }
}

/// One write of a leaf of a composite param: the whole value before and after, as the pin holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct LeafChange {
    /// The instance whose param it is.
    pub instance: String,
    /// The composite param.
    pub param: String,
    /// The leaf written, as the layout names it (`num[2]`, `p.x`, `0`).
    pub leaf: String,
    /// The bytes of the param before.
    pub old: Vec<u8>,
    /// The bytes of the param after.
    pub bytes: Vec<u8>,
    /// The leaf alone, as the host gave it.
    pub part: GivenPart,
}

impl LeafChange {
    /// `<instance>.<param>.<leaf>`.
    pub fn label(&self) -> String {
        format!("{}.{}.{}", self.instance, self.param, self.leaf)
    }

    /// The whole param as the circuit takes it.
    pub fn param_value(&self) -> ParamValue {
        ParamValue::Bytes(self.bytes.clone())
    }

    /// The whole param before the write, as the circuit takes it.
    pub fn old_value(&self) -> ParamValue {
        ParamValue::Bytes(self.old.clone())
    }
}

impl Params {
    /// The values the design elaborated to, and its derive plan.
    pub fn of(ir: &Ir) -> Params {
        Params::with_plan(ir, DerivePlan::of(ir))
    }

    /// The values the design elaborated to, and `plan`, its derive plan as the transpiler computed it: an open
    /// computes the plan once.
    pub fn with_plan(ir: &Ir, plan: DerivePlan) -> Params {
        // one shape for the instances of a body that hold the same params by their bytes
        let mut shapes: BTreeMap<(BodyId, Vec<usize>, Vec<usize>), Arc<SlotShape>> = BTreeMap::new();
        let instances: Vec<Arc<Slot>> = ir
            .instances()
            .map(|instance| {
                let declared = instance.body().params();
                let (mut composite_at, mut composites, mut exact_at, mut exacts) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
                for (at, (param, given)) in declared.iter().zip(instance.params()).enumerate() {
                    if ir.is_composite_value(&param.value_type)
                        && let Some(bytes) = CompositeLayout::bytes(ir, &param.value_type, *given)
                    {
                        composite_at.push(at);
                        composites.push(bytes);
                    }
                    if NumberCell::is_number_width(&param.value_type)
                        && let Some(bytes) = PinLayout::bytes_in(ir, &param.value_type, *given)
                    {
                        exact_at.push(at);
                        exacts.push(bytes);
                    }
                }
                let values = declared.iter().zip(instance.params()).map(|(param, given)| Params::number_of(ir, &param.value_type, *given)).collect();
                let shape = shapes.entry((instance.body().id(), composite_at, exact_at)).or_insert_with_key(|(_, composite_at, exact_at)| {
                    let layouts = composite_at.iter().filter_map(|at| {
                        let param = &declared[*at];
                        let layout = CompositeLayout::of(ir, &param.value_type)?;
                        Some(CompositeParam { name: param.name.clone(), layout, shape: CellShape::of(ir, &param.value_type) })
                    });
                    let named = exact_at.iter().map(|at| declared[*at].name.clone());
                    Arc::new(SlotShape::of(ir, instance, layouts.collect(), named.collect()))
                });
                Arc::new(Slot { path: instance.path().to_string(), shape: Arc::clone(shape), values, composites, exacts })
            })
            .collect();
        let mut by_path: Vec<u32> = (0..instances.len() as u32).collect();
        by_path.sort_by(|a, b| instances[*a as usize].path.cmp(&instances[*b as usize].path));
        Params { plan, instances, by_path: by_path.into(), exact: BTreeMap::new(), host_set: std::collections::BTreeSet::new(), parts: BTreeMap::new() }
    }

    /// The `f64` a param of `value_type` given `given` holds; NaN for one no number stands for.
    fn number_of(ir: &Ir, value_type: &ValueType, given: TypeConstant) -> f64 {
        match given {
            TypeConstant::Real(r) => r.get(),
            TypeConstant::Bool(b) => f64::from(u8::from(b)),
            // the levels of a hand-written `Repr`: of a composite, whose place holds no number
            TypeConstant::Integer(_) if ir.is_composite_value(value_type) => f64::NAN,
            TypeConstant::Integer(v) => v as f64,
            // A unit enum is its tag (PI-02). The scalar table holds no leaf of a composite:
            // its place is kept so the declaration order the derive functions read stays,
            // and `get` reads none.
            TypeConstant::Aggregate(_) => ir.tag_pattern(value_type, given).map_or(f64::NAN, |tag| tag as f64),
            // A float of another width and a wide integer have no `f64` view either: the exact cell reads their bytes.
            TypeConstant::FloatBits(_) | TypeConstant::Wide(_) => f64::NAN,
        }
    }

    /// The value of `param` of `instance`; `None` when the design has no such param, for a param no number stands for (a
    /// composite, a number width, a `str`), and for one the instance binds no value to.
    pub fn get(&self, instance: &str, param: &str) -> Option<f64> {
        let slot = self.slot(instance)?;
        let at = slot.shape.params.iter().position(|held| held.name == param && !held.value_type.is_composite() && held.value_type != ValueType::Text)?;
        slot.values.get(at).copied().filter(|_| self.held_bytes(instance, param).is_none())
    }

    /// The `f64` the leaf `leaf` of the composite param `param` of `instance` holds.
    pub(crate) fn leaf_real(&self, instance: &str, param: &str, leaf: &str) -> Option<f64> {
        let (composite, bytes) = self.slot(instance)?.composite(param)?;
        let offset = composite.layout.leaves().iter().find(|found| found.name == leaf)?.offset as usize;
        bytes.get(offset..offset + 8)?.try_into().ok().map(f64::from_le_bytes)
    }

    /// The bytes of the composite param `param` of `instance`: its value.
    pub fn composite_bytes(&self, instance: &str, param: &str) -> Option<&[u8]> {
        self.slot(instance)?.composite(param).map(|(_, bytes)| bytes)
    }

    /// The bytes of the param `param` of `instance` when its type is a number width: its exact value.
    pub fn exact_bytes(&self, instance: &str, param: &str) -> Option<&[u8]> {
        self.slot(instance)?.exact(param)
    }

    /// The bytes a param holds when no `f64` shows them: a composite's or a number width's.
    fn held_bytes(&self, instance: &str, param: &str) -> Option<&[u8]> {
        self.composite_bytes(instance, param).or_else(|| self.exact_bytes(instance, param))
    }

    /// The param as it stands, as the change that writes it again; `None` when the design has no such param.
    pub(crate) fn standing(&self, instance: &str, param: &str) -> Option<Changed> {
        let held = self.held_bytes(instance, param).map(<[u8]>::to_vec);
        let value = if held.is_some() { f64::NAN } else { self.get(instance, param)? };
        let value_type = self.type_of(instance, param);
        let bytes = held.unwrap_or_else(|| PinBytes::encode(&value_type, value, self.exact_integer(instance, param), self.width_of(instance, param)));
        Some(Changed { instance: instance.to_string(), param: param.to_string(), value_type, old: value, value, derived: true, parts: Vec::new(), bytes: Some(bytes.clone()), old_bytes: Some(bytes), text: None })
    }

    /// The leaves of the composite param `param` of `instance`, as the layout names them; `None`
    /// when the instance has no such composite param.
    pub fn leaves(&self, instance: &str, param: &str) -> Option<Vec<String>> {
        let (composite, _) = self.slot(instance)?.composite(param)?;
        Some(composite.layout.leaves().iter().map(|l| l.name.clone()).collect())
    }

    /// The write of `input` to `leaf` of the composite param `param` of `instance`, with nothing applied: the whole param's new
    /// bytes. `E0801` for a param or a leaf that does not exist (the leaves are named), `E0802` for a value the leaf cannot hold
    /// (a `bool` is 0 or 1, `true` or `false`; an integer a whole number in the range of the leaf's own type, written exactly at any
    /// width).
    pub fn leaf_change(&self, instance: &str, param: &str, leaf: &str, input: &HostValue) -> Result<LeafChange, Failure> {
        self.leaf_change_stated(instance, param, leaf, input, None)
    }

    /// [`Params::leaf_change`] for a leaf that a text the user wrote became: a refusal of the value names what `stated` says
    /// the user named and gave, never the tag or the leaf.
    pub(crate) fn leaf_change_stated(&self, instance: &str, param: &str, leaf: &str, input: &HostValue, stated: Option<&Stated>) -> Result<LeafChange, Failure> {
        let label = format!("{instance}.{param}.{leaf}");
        let (composite, held) = self
            .slot(instance)
            .and_then(|s| s.composite(param))
            .ok_or_else(|| Failure::Host { code: "E0801", message: format!("`{instance}.{param}` is no composite param of the design") })?;
        let refused = |why: &str| match stated {
            Some(stated) => stated.refusal(why),
            None => Stated { label: label.clone(), shown: input.shown() }.refusal(why),
        };
        if matches!(composite.shape, Some(CellShape::Levels(_))) {
            return Err(refused(CellShape::HAND_WRITTEN));
        }
        let found = composite.layout.leaves().iter().find(|l| l.name == leaf).ok_or_else(|| Failure::Host {
            code: "E0801",
            message: format!("`{label}` names no leaf of `{instance}.{param}`: its leaves are {}", composite.layout.leaves().iter().map(|l| format!("`{}`", l.name)).collect::<Vec<_>>().join(", ")),
        })?;
        let encoding = LeafEncoding { leaf: found, value_type: composite.shape.as_ref().and_then(|shape| shape.leaf_type(leaf)) };
        let encoded = encoding.bytes(input).map_err(|why| refused(&why.to_string()))?;
        // a tag holds the discriminant of a variant, never another number
        if let Some(variants) = composite.shape.as_ref().and_then(|shape| shape.tag_variants(leaf))
            && !variants.iter().any(|(discriminant, _)| discriminant.to_le_bytes().starts_with(&encoded))
        {
            let named = variants.iter().map(|(discriminant, name)| format!("{discriminant} (`{name}`)")).collect::<Vec<_>>().join(", ");
            return Err(refused(&format!("it names no variant, whose tags are {named}")));
        }
        let mut bytes = held.to_vec();
        let at = found.offset as usize;
        bytes[at..at + encoded.len()].copy_from_slice(&encoded);
        let part = GivenPart { leaf: leaf.to_string(), offset: at, bytes: encoded };
        Ok(LeafChange { instance: instance.to_string(), param: param.to_string(), leaf: leaf.to_string(), old: held.to_vec(), bytes, part })
    }

    /// Takes `change` into the table.
    pub fn apply_leaf(&mut self, change: &LeafChange) {
        if let Some(slot) = self.place(&change.instance).map(|place| &mut self.instances[place])
            && let Some(at) = slot.shape.composites.iter().position(|c| c.name == change.param)
        {
            Arc::make_mut(slot).composites[at] = change.bytes.clone();
        }
        GivenPart::merge(self.parts.entry((change.instance.clone(), change.param.clone())).or_default(), std::slice::from_ref(&change.part));
    }

    /// Whether the table alone takes a `set` of a param no device pin holds: others derive from it (they are
    /// written), or nothing does and it has no `where` for a pin to check.
    pub fn absorbs(&self, instance: &str, param: &str) -> bool {
        !self.plan.readers(instance, param).is_empty() || !self.slot(instance).is_some_and(|slot| slot.shape.guarded.iter().any(|name| name == param))
    }

    /// The derive plan of the design.
    pub fn plan(&self) -> &DerivePlan {
        &self.plan
    }

    /// Sets `param` of `instance` to `value` and every param derived from it, handing the changed params to `write`
    /// as one (§23.1 rule 6), in instance order (the one set first). A write that is refused leaves the table as it
    /// was. `derive` gives each derived param: the compiled design, or `Underived`, which refuses every one.
    pub fn set(&mut self, instance: &str, param: &str, value: f64, derive: &dyn Derive, write: &mut dyn FnMut(&[Changed]) -> Result<(), Failure>) -> Result<Vec<Changed>, Failure> {
        let changes = self.changes(instance, param, value, derive)?;
        self.write_changes(&changes, write)?;
        Ok(changes)
    }

    /// The `where` whose check pin is `check`: its name as a refusal gives it, the instance that judges it and the
    /// params of the instance it reads; `None` for a pin no param of the table has.
    pub(crate) fn condition(&self, check: &str) -> Option<(String, &str, &[String], &str)> {
        self.instances.iter().find_map(|slot| {
            let found = slot.shape.checks.iter().find(|held| check.strip_prefix(&slot.path).and_then(|rest| rest.strip_prefix('.')) == Some(held.pin.as_str()))?;
            let name = if found.label.starts_with("module ") { format!("{} of `{}`", found.label, slot.path) } else { format!("{}.{}", slot.path, found.label) };
            Some((name, slot.path.as_str(), found.reads.as_slice(), found.text.as_str()))
        })
    }

    /// `E0802` for a number a param of an integer or enum type cannot take: an integer param takes a whole number
    /// in its range, an enum takes a variant name as text, never a number. A real or a flag param takes any number.
    pub fn refuse_unfit(&self, instance: &str, param: &str, value: f64) -> Result<(), Failure> {
        let Some(ty) = self.slot(instance).and_then(|s| s.type_of(param)).cloned() else { return Ok(()) };
        Params::refuse_number(&format!("{instance}.{param}"), &ty, value)
    }

    /// [`Params::refuse_unfit`] for a value of the type `ty`, given to what `label` names.
    pub(crate) fn refuse_number(label: &str, ty: &ValueType, value: f64) -> Result<(), Failure> {
        let refuse = |message: String| Failure::Host { code: "E0802", message };
        if NumberCell::is_number_width(ty) {
            return NumberCell::bytes_of_number(ty, value).map(drop).map_err(|why| refuse(format!("`{label}` refuses the value {value}: {why}")));
        }
        if *ty == ValueType::Bool && !Changed::is_flag(value) {
            return Err(refuse(format!("`{label}` refuses the value {value}: a `bool` is 0 or 1")));
        }
        // compared as integers: the `f64` of a bound of 64 bits is one past it
        if let Some((low, high)) = ty.integer_range()
            && (value.fract() != 0.0 || !(low..=high).contains(&(value as i128)))
        {
            return Err(refuse(format!("`{label}` refuses the value {value}: the param is {ty}, a whole number from {low} to {high}")));
        }
        if *ty == ValueType::Text {
            return Err(Params::fixed_text(label));
        }
        if matches!(ty, ValueType::Enum(_)) {
            return Err(refuse(format!("`{label}` is an enum: give a variant name as text, `--param {label}=<Variant>`")));
        }
        Ok(())
    }

    /// The params a `set` of `param` of `instance` to `value` changes, in instance order, with
    /// nothing written and the table untouched: what a timed `set` schedules. The refusals of
    /// `set` apply.
    pub fn changes(&self, instance: &str, param: &str, value: f64, derive: &dyn Derive) -> Result<Vec<Changed>, Failure> {
        let given = self.given_number(instance, param, value)?;
        self.changes_together(vec![given], derive)
    }

    /// What `value` in the `f64` param `param` of `instance` changes down the plan, the param itself first, with nothing written:
    /// what its derivative is differenced from. A param a placement gives is moved as any other, for the question is asked at it.
    pub(crate) fn moved(&self, instance: &str, param: &str, value: f64, derive: &dyn Derive) -> Result<Vec<Changed>, Failure> {
        let standing = self.standing(instance, param).ok_or_else(|| Failure::Host { code: "E0801", message: format!("`{instance}.{param}` names no param of the design") })?;
        self.changes_together(vec![Changed { value, bytes: Some(value.to_le_bytes().to_vec()), ..standing }], derive)
    }

    /// The change the host's `value` makes to `param` of `instance`, nothing derived from it yet.
    pub(crate) fn given_number(&self, instance: &str, param: &str, value: f64) -> Result<Changed, Failure> {
        self.given_number_stated(instance, param, value, None)
    }

    /// [`Params::given_number`] for the number a text the user wrote became, which `stated` names in a refusal.
    pub(crate) fn given_number_stated(&self, instance: &str, param: &str, value: f64, stated: Option<&Stated>) -> Result<Changed, Failure> {
        self.refuse_derived(instance, param)?;
        let ty = self.type_of(instance, param);
        // a number width is held as its bytes alone, and a 64-bit integer past `i64` is no `f64` the circuit takes: each is
        // written, and read back, from the same bytes
        if NumberCell::is_number_width(&ty) {
            let shown = HostValue::Real(value).shown();
            let bytes = NumberCell::bytes_of_number(&ty, value).map_err(|why| match stated {
                Some(stated) => stated.refusal(&why.to_string()),
                None => Stated { label: format!("{instance}.{param}"), shown: shown.clone() }.refusal(&why.to_string()),
            })?;
            return self.given_exact(instance, param, bytes, &shown);
        }
        if ty.is_integer() && value.fract() == 0.0 && value >= i64::MAX as f64 {
            return self.given_integer(instance, param, value as i128);
        }
        let old = self.get(instance, param).ok_or_else(|| Failure::Host { code: "E0801", message: format!("`{instance}.{param}` names no param of the design") })?;
        Ok(Changed { instance: instance.to_string(), param: param.to_string(), value_type: ty, old, value, derived: false, parts: Vec::new(), bytes: None, old_bytes: None, text: None })
    }

    /// [`Params::given_number`] for an integer, held exactly: the pin gets its own bytes and what a placement derives from it is
    /// recomputed from them, not from an `f64`.
    pub(crate) fn given_integer(&self, instance: &str, param: &str, value: i128) -> Result<Changed, Failure> {
        self.refuse_derived(instance, param)?;
        let old = self.get(instance, param).ok_or_else(|| Failure::Host { code: "E0801", message: format!("`{instance}.{param}` names no param of the design") })?;
        let ty = self.type_of(instance, param);
        let width = self.width_of(instance, param);
        Ok(Changed { instance: instance.to_string(), param: param.to_string(), value_type: ty, old, value: value as f64, derived: false, parts: Vec::new(), bytes: Some(value.to_le_bytes()[..width].to_vec()), old_bytes: None, text: Some(value.to_string()) })
    }

    /// The change of writing `bytes` to the composite param `param` of `instance`.
    /// Bytes of another length than the param's are `E0802`: they are no value of its type.
    pub(crate) fn given_composite(&self, instance: &str, param: &str, bytes: Vec<u8>, shown: &str) -> Result<Changed, Failure> {
        self.refuse_derived(instance, param)?;
        let old = self.composite_bytes(instance, param).map(<[u8]>::to_vec);
        if let Some(held) = old.as_ref().filter(|held| held.len() != bytes.len()) {
            return Err(Failure::Host { code: "E0802", message: format!("`{instance}.{param}` refuses the value {shown}: it is {} bytes, and the param holds {}", bytes.len(), held.len()) });
        }
        let ty = self.type_of(instance, param);
        Ok(Changed { instance: instance.to_string(), param: param.to_string(), value_type: ty, old: f64::NAN, value: f64::NAN, derived: false, parts: Vec::new(), bytes: Some(bytes), old_bytes: old, text: Some(shown.to_string()) })
    }

    /// The change writing the exact `bytes` of a param of a number width (`shown` is the text the host gave).
    pub(crate) fn given_exact(&self, instance: &str, param: &str, bytes: Vec<u8>, shown: &str) -> Result<Changed, Failure> {
        self.refuse_derived(instance, param)?;
        let old = self.exact_bytes(instance, param).map(<[u8]>::to_vec);
        let ty = self.type_of(instance, param);
        Ok(Changed { instance: instance.to_string(), param: param.to_string(), value_type: ty, old: f64::NAN, value: f64::NAN, derived: false, parts: Vec::new(), bytes: Some(bytes), old_bytes: old, text: Some(shown.to_string()) })
    }

    /// The refusal of a write of the `str` param `label`: a param of an elaboration-value type is fixed at elaboration (§23.1
    /// rule 7), `E0803`.
    pub(crate) fn fixed_text(label: &str) -> Failure {
        Failure::Host { code: "E0803", message: format!("`{label}` is a `str` param: a param of an elaboration-value type is fixed at elaboration, so a host cannot set it") }
    }

    /// `E0803` for a `str` param, and `E0802` for a param a placement gives: a host sets the param it derives from instead. A
    /// param that holds its default is set like any other: the default is what stands when nothing else was given (§8.1.17).
    fn refuse_derived(&self, instance: &str, param: &str) -> Result<(), Failure> {
        if self.slot(instance).is_some_and(|s| s.type_of(param) == Some(&ValueType::Text)) {
            return Err(Params::fixed_text(&format!("{instance}.{param}")));
        }
        match self.plan.giving(instance, param) {
            Some(giving) => Err(Failure::Host {
                code: "E0802",
                message: format!("`{instance}.{param}` is derived from `{}` by its placement: set that param instead", giving.inputs().map(|(holder, read)| format!("{holder}.{read}")).collect::<Vec<_>>().join("`, `")),
            }),
            None => Ok(()),
        }
    }

    /// `given`, the params the host writes together, and every param recomputed from them down the plan, a parent
    /// before its children and a param before the later ones of its instance: every value is in place before anything is
    /// derived from it. A default follows what it reads only while its param holds it: one the host gave, in this write or
    /// before it, stays as given.
    pub(crate) fn changes_together(&self, given: Vec<Changed>, derive: &dyn Derive) -> Result<Vec<Changed>, Failure> {
        let mut changes = given;
        // a param that holds its default and is given a part is composed again: a part given earlier may stand again
        let held: Vec<usize> = changes.iter().filter(|change| !change.parts.is_empty()).filter_map(|change| self.plan.default_position(&change.instance, &change.param)).collect();
        if held.is_empty() && changes.iter().all(|change| self.plan.readers(&change.instance, &change.param).is_empty()) {
            return Ok(changes);
        }
        let labels = changes.iter().map(Changed::label).collect::<Vec<_>>().join("`, `");
        let mut working = self.clone();
        working.apply(&changes);
        // only what reads a changed param is visited, in plan order: a binding that a recomputed param makes due stands
        // after the one that gave it, and one nothing makes due costs nothing
        let mut due: BTreeSet<usize> = changes.iter().flat_map(|change| self.plan.readers(&change.instance, &change.param)).copied().collect();
        due.extend(held);
        while let Some(position) = due.pop_first() {
            let Some(binding) = self.plan.bindings().get(position) else { continue };
            // `working` took what this write gives, so its host-given params are those of the session and of the write
            if binding.source == DeriveSource::Default && working.is_given_whole(&binding.child, &binding.param) {
                continue;
            }
            let inputs = working.input_bytes(binding)?;
            let derived = derive.derive(binding.function_index, &inputs, working.width_of(&binding.child, &binding.param)).map_err(|reason| Failure::Host { code: "E0802", message: format!("`{}.{}` cannot be recomputed after `{labels}`: {reason}", binding.child, binding.param) })?;
            let change = working.derived(binding, working.with_parts(binding, derived));
            if change.bytes != change.old_bytes {
                working.apply(std::slice::from_ref(&change));
                due.extend(self.plan.readers(&change.instance, &change.param));
                // a param the write gave parts of is written once, as the default and the parts make it
                match changes.iter_mut().find(|given| !given.derived && given.instance == change.instance && given.param == change.param) {
                    Some(given) => given.bytes = change.bytes,
                    None => changes.push(change),
                }
            }
        }
        Ok(changes)
    }

    /// `value`, what the default `binding` holds gives, with the parts of the param the host gave in their places.
    fn with_parts(&self, binding: &DeriveBinding, mut value: Vec<u8>) -> Vec<u8> {
        if binding.source == DeriveSource::Default
            && let Some(parts) = self.parts.get(&(binding.child.clone(), binding.param.clone()))
            && let Some((composite, _)) = self.slot(&binding.child).and_then(|slot| slot.composite(&binding.param))
        {
            GivenPart::keep(parts, &mut value, composite.layout.leaves(), composite.shape.as_ref());
        }
        value
    }

    /// The type of `param` of `instance`.
    fn type_of(&self, instance: &str, param: &str) -> ValueType {
        self.slot(instance).and_then(|s| s.type_of(param)).cloned().unwrap_or(ValueType::F64)
    }

    /// The width in bytes of the pin of `param` of `instance`.
    fn width_of(&self, instance: &str, param: &str) -> usize {
        self.slot(instance).and_then(|s| s.position(param).map(|at| s.shape.params[at].width)).unwrap_or(8)
    }

    /// What the derive function of `binding` reads: the pin bytes of every param of its parent, one after another in
    /// declaration order, then those of each sibling param it reads.
    fn input_bytes(&self, binding: &DeriveBinding) -> Result<Vec<u8>, Failure> {
        let mut bytes = Vec::new();
        let parent = self.planned_slot(&binding.parent)?;
        for at in 0..parent.shape.params.len() {
            self.push_pin_bytes(&mut bytes, parent, at);
        }
        for sibling in &binding.sibling_reads {
            let holder = self.planned_slot(&sibling.instance)?;
            let at = holder.position(&sibling.param).ok_or_else(|| Failure::Backend(format!("the derive plan names `{}.{}`, which is no param", sibling.instance, sibling.param)))?;
            self.push_pin_bytes(&mut bytes, holder, at);
        }
        Ok(bytes)
    }

    /// The slot of `instance`, which the derive plan names.
    fn planned_slot(&self, instance: &str) -> Result<&Slot, Failure> {
        self.slot(instance).ok_or_else(|| Failure::Backend(format!("the derive plan names `{instance}`, which is no instance")))
    }

    /// Adds to `bytes` the pin bytes of the param at `at` of `slot`.
    fn push_pin_bytes(&self, bytes: &mut Vec<u8>, slot: &Slot, at: usize) {
        let (param, value) = (&slot.shape.params[at], slot.values[at]);
        match self.held_bytes(&slot.path, &param.name) {
            Some(held) => bytes.extend(held.iter().copied().chain(std::iter::repeat(0)).take(param.width)),
            None => bytes.extend(PinBytes::encode(&param.value_type, value, self.exact_integer(&slot.path, &param.name), param.width)),
        }
    }

    /// The change `binding` makes when its expression gives the pin bytes `bytes`.
    fn derived(&self, binding: &DeriveBinding, bytes: Vec<u8>) -> Changed {
        let old_bytes = match self.held_bytes(&binding.child, &binding.param) {
            Some(held) => Some(held.to_vec()),
            None => self.slot(&binding.child).and_then(|s| {
                let at = s.position(&binding.param)?;
                let param = &s.shape.params[at];
                Some(PinBytes::encode(&param.value_type, s.values[at], self.exact_integer(&binding.child, &param.name), param.width))
            }),
        };
        let value = PinBytes::decode(&binding.value_type, &bytes).0;
        let old = self.get(&binding.child, &binding.param).unwrap_or(f64::NAN);
        Changed { instance: binding.child.clone(), param: binding.param.clone(), value_type: binding.value_type.clone(), old, value, derived: true, parts: Vec::new(), bytes: Some(bytes), old_bytes, text: None }
    }

    /// Hands `changes` to `write` as one, then takes them into the table; a refused write takes none.
    pub(crate) fn write_changes(&mut self, changes: &[Changed], write: &mut dyn FnMut(&[Changed]) -> Result<(), Failure>) -> Result<(), Failure> {
        write(changes)?;
        self.apply(changes);
        Ok(())
    }

    /// Takes `changes` into the table: a composite param its bytes, any other its value (and the exact integer when no `f64` holds it).
    pub fn apply(&mut self, changes: &[Changed]) {
        for change in changes {
            if !change.derived {
                let param = (change.instance.clone(), change.param.clone());
                if change.parts.is_empty() {
                    self.parts.remove(&param);
                    self.host_set.insert(param);
                } else {
                    GivenPart::merge(self.parts.entry(param).or_default(), &change.parts);
                }
            }
            self.exact.remove(&(change.instance.clone(), change.param.clone()));
            let Some(slot) = self.place(&change.instance).map(|place| &mut self.instances[place]) else { continue };
            let slot = Arc::make_mut(slot);
            if let Some(bytes) = &change.bytes
                && let Some(at) = slot.shape.composites.iter().position(|c| c.name == change.param)
            {
                slot.composites[at] = bytes.clone();
                continue;
            }
            if let Some(bytes) = &change.bytes
                && let Some(at) = slot.shape.exacts.iter().position(|name| *name == change.param)
            {
                slot.exacts[at] = bytes.clone();
                continue;
            }
            let held = match &change.bytes {
                Some(bytes) => PinBytes::decode(&change.value_type, bytes),
                None => (change.value, None),
            };
            if let Some(at) = slot.position(&change.param) {
                slot.values[at] = held.0;
            }
            if let Some(exact) = held.1 {
                self.exact.insert((change.instance.clone(), change.param.clone()), exact);
            }
        }
    }

    /// Whether a `set` of the host wrote the param, or a part of it, since elaboration.
    pub fn is_host_set(&self, instance: &str, param: &str) -> bool {
        self.is_given_whole(instance, param) || self.parts.contains_key(&(instance.to_string(), param.to_string()))
    }

    /// Whether a `set` of the host wrote the whole param since elaboration.
    pub(crate) fn is_given_whole(&self, instance: &str, param: &str) -> bool {
        self.host_set.contains(&(instance.to_string(), param.to_string()))
    }

    /// Whether the param holds a default that follows the params it reads (§8.1.16): nothing bound it at elaboration, and the
    /// host has not given it since.
    pub fn holds_default(&self, instance: &str, param: &str) -> bool {
        self.plan.holding_default(instance, param).is_some() && !self.is_given_whole(instance, param)
    }

    /// The exact integer a host gave the param, when no `f64` holds it.
    pub fn exact_integer(&self, instance: &str, param: &str) -> Option<i128> {
        self.exact.get(&(instance.to_string(), param.to_string())).copied()
    }

    /// Finds the parameter slot for an instance path.
    fn slot(&self, instance: &str) -> Option<&Slot> {
        self.place(instance).map(|place| self.instances[place].as_ref())
    }

    /// Where `instances` holds the instance at the path `instance`.
    fn place(&self, instance: &str) -> Option<usize> {
        let found = self.by_path.binary_search_by(|place| self.instances[*place as usize].path.as_str().cmp(instance));
        found.ok().map(|at| self.by_path[at] as usize)
    }
}

#[cfg(test)]
mod tests {
    use piperine_ir::{BinaryOp, BodyId, BodySpec, Child, ChildValue, Expression, InstanceSpec, IrBuilder, IrOrigin, BodyParam, IrReal};
    use piperine_ir_fixtures::live_defaults::LiveDefaults;

    use super::*;

    /// An IR of a parent whose param scales its child's, and the pieces it is built from.
    struct ScaleChain;

    impl ScaleChain {
        fn origin() -> IrOrigin {
            IrOrigin { file: "params.rs".into(), line: 1, column: 1 }
        }

        fn param(name: &str) -> BodyParam {
            BodyParam { name: name.into(), value_type: ValueType::F64, default: Some(TypeConstant::Real(IrReal::new(1.0))), check: None, check_label: None, structure: Default::default(), source: Default::default(), origin: ScaleChain::origin() }
        }

        fn body(b: &mut IrBuilder, name: &str, params: Vec<BodyParam>, children: Vec<Child>) -> BodyId {
            b.body(BodySpec { name: name.into(), origin: ScaleChain::origin(), params, nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children })
        }

        fn placed(name: &str, body: BodyId) -> Child {
            Child { name: name.into(), body, nodes: vec![], params: vec![], origin: ScaleChain::origin() }
        }

        fn scaled(b: &mut IrBuilder, owner: BodyId, scale: f64) {
            let k = b.expression(Expression::Real(IrReal::new(scale)), ValueType::F64, ScaleChain::origin());
            let p = b.expression(Expression::Param(0), ValueType::F64, ScaleChain::origin());
            let product = b.expression(Expression::Binary { operator: BinaryOp::Mul, left: p, right: k }, ValueType::F64, ScaleChain::origin());
            b.child_param(owner, 0, 0, ChildValue::Expression(product)).expect("a body this builder handed out");
        }

        /// `Top { t }` places `Mid { rr: t * 3.0 }`, which places `Leaf { r: rr * 2.0 }`; the
        /// elaborated values are those of `t = 1`.
        fn chain() -> Ir {
            let mut b = IrBuilder::new();
            let leaf = ScaleChain::body(&mut b, "Leaf", vec![ScaleChain::param("r")], vec![]);
            let mid = ScaleChain::body(&mut b, "Mid", vec![ScaleChain::param("rr")], vec![ScaleChain::placed("l", leaf)]);
            let top = ScaleChain::body(&mut b, "Top", vec![ScaleChain::param("t")], vec![ScaleChain::placed("m", mid)]);
            ScaleChain::scaled(&mut b, mid, 2.0);
            ScaleChain::scaled(&mut b, top, 3.0);
            let instance = |b: &mut IrBuilder, path: &str, name: &str, body, parent, v: f64| {
                b.instance(InstanceSpec { path: path.into(), name: name.into(), body, parent, nodes: vec![], params: vec![TypeConstant::Real(IrReal::new(v))], origin: ScaleChain::origin() })
            };
            let t = instance(&mut b, "Top", "Top", top, None, 1.0);
            let m = instance(&mut b, "Top.m", "m", mid, Some(t), 3.0);
            instance(&mut b, "Top.m.l", "l", leaf, Some(m), 6.0);
            b.finish(t)
        }
    }

    /// The callback that accepts every change of a param edit and records what was written.
    struct ChangeSink;

    impl ChangeSink {
        fn accept(written: &mut Vec<String>) -> impl FnMut(&[Changed]) -> Result<(), Failure> + '_ {
            move |changes| {
                written.extend(changes.iter().map(|change| format!("{}={}", change.label(), change.value)));
                Ok(())
            }
        }
    }

    /// The generated functions the fixture's expressions print as.
    struct Scales;

    impl Derive for Scales {
        fn derive(&self, k: u32, params: &[u8], _width: usize) -> Result<Vec<u8>, String> {
            let first = f64::from_le_bytes(params.get(..8).and_then(|head| head.try_into().ok()).ok_or("no params")?);
            match k {
                0 => Ok((first * 3.0).to_le_bytes().to_vec()),
                1 => Ok((first * 2.0).to_le_bytes().to_vec()),
                _ => Err("no such k".to_string()),
            }
        }
    }

    #[test]
    fn a_set_derives_its_children() {
        // HII-18 AC 1: `t = 5` gives `Top.m.rr = 15` and `Top.m.l.r = 30` (a chain derives top
        // down), written in instance order, the set param first
        let mut params = Params::of(&ScaleChain::chain());
        let mut written = Vec::new();
        let changes = params.set("Top", "t", 5.0, &Scales, &mut ChangeSink::accept(&mut written)).expect("set");
        assert_eq!(written, ["Top.t=5", "Top.m.rr=15", "Top.m.l.r=30"]);
        assert_eq!(changes.iter().map(|c| c.derived).collect::<Vec<_>>(), [false, true, true]);
        assert_eq!(params.get("Top.m", "rr"), Some(15.0));
        assert_eq!(params.get("Top.m.l", "r"), Some(30.0));
    }

    #[test]
    fn a_refused_child_restores_every_param() {
        // HII-18 AC 4: the writer is handed every changed param at once; when it refuses them, the table keeps
        // what it had
        let mut params = Params::of(&ScaleChain::chain());
        let mut written = Vec::new();
        let mut refuse_all = |changes: &[Changed]| {
            written.extend(changes.iter().map(|change| format!("{}={}", change.label(), change.value)));
            Err(Failure::Host { code: "E0802", message: "`Top.m.l.r` is refused".to_string() })
        };
        let failure = params.set("Top", "t", 5.0, &Scales, &mut refuse_all).expect_err("refused");
        match failure {
            Failure::Host { code, message } => assert!(code == "E0802" && message.contains("Top.m.l.r"), "{code}: {message}"),
            other => panic!("a host failure, found {other}"),
        }
        assert_eq!(written, ["Top.t=5", "Top.m.rr=15", "Top.m.l.r=30"]);
        assert_eq!((params.get("Top", "t"), params.get("Top.m", "rr"), params.get("Top.m.l", "r")), (Some(1.0), Some(3.0), Some(6.0)));
    }

    #[test]
    fn a_param_is_moved_down_the_whole_chain_and_nothing_is_written() {
        // `rr = 3 t` and `r = 2 rr`; `rr` itself, which a placement gives, is moved alike
        let params = Params::of(&ScaleChain::chain());
        let shown = |changes: Vec<Changed>| changes.iter().map(|change| format!("{}={}", change.label(), change.value)).collect::<Vec<_>>();
        assert_eq!(shown(params.moved("Top", "t", 5.0, &Scales).expect("moved")), ["Top.t=5", "Top.m.rr=15", "Top.m.l.r=30"]);
        assert_eq!(shown(params.moved("Top.m", "rr", 7.0, &Scales).expect("moved")), ["Top.m.rr=7", "Top.m.l.r=14"]);
        assert_eq!((params.get("Top", "t"), params.get("Top.m", "rr"), params.get("Top.m.l", "r")), (Some(1.0), Some(3.0), Some(6.0)));
    }

    #[test]
    fn a_derived_param_cannot_be_set_directly() {
        // HII-20 AC 1: `Top.m.rr` derives from `t` of `Top`; the refusal names it
        let mut params = Params::of(&ScaleChain::chain());
        let mut written = Vec::new();
        let failure = params.set("Top.m", "rr", 7.0, &Scales, &mut ChangeSink::accept(&mut written)).expect_err("refused");
        match failure {
            Failure::Host { code, message } => assert!(code == "E0802" && message.contains("`t`") && message.contains("`Top`"), "{code}: {message}"),
            other => panic!("a host failure, found {other}"),
        }
        assert!(written.is_empty());
    }

    #[test]
    fn a_derive_of_a_design_that_was_not_compiled_is_e0802() {
        // IR-P3 AC 4: with no compiled design a set of `t` is refused naming the derived param
        // and that the design was not compiled; nothing is written
        let mut params = Params::of(&ScaleChain::chain());
        let mut written = Vec::new();
        let failure = params.set("Top", "t", 5.0, &Underived, &mut ChangeSink::accept(&mut written)).expect_err("refused");
        match failure {
            Failure::Host { code, message } => assert!(code == "E0802" && message.contains("Top.m.rr") && message.contains("was not compiled") && !message.contains("backend") && !message.contains("interpreter"), "{code}: {message}"),
            other => panic!("a host failure, found {other}"),
        }
        assert!(written.is_empty());
        assert_eq!(params.get("Top", "t"), Some(1.0));
    }

    #[test]
    fn no_set_gives_the_folded_constants() {
        // HII-20 AC 3: the table is what the instance table holds, so a run with no `set` gives
        // the values it always did
        let ir = ScaleChain::chain();
        let params = Params::of(&ir);
        for instance in ir.instances() {
            for (param, given) in instance.body().params().iter().zip(instance.params()) {
                let TypeConstant::Real(r) = given else { panic!("a real") };
                assert_eq!(params.get(instance.path(), &param.name), Some(r.get()), "{}.{}", instance.path(), param.name);
            }
        }
    }

    /// The generated functions of `LiveDefaults::placed()`: `Top.m.r = 4.0 * t`, and over the params `r, g, g2` of a `Mid`
    /// `g = 1.0 / r`, `g2 = 2.0 * g` and `l.x = 3.0 * g`.
    struct PlacedDefaults;

    impl Derive for PlacedDefaults {
        fn derive(&self, k: u32, params: &[u8], _width: usize) -> Result<Vec<u8>, String> {
            let read = |index: usize| params.get(index * 8..index * 8 + 8).and_then(|bytes| bytes.try_into().ok()).map(f64::from_le_bytes).ok_or("no such param");
            let value = match k {
                0 => 4.0 * read(0)?,
                1 => 1.0 / read(0)?,
                2 => 2.0 * read(1)?,
                3 => 3.0 * read(1)?,
                _ => return Err(format!("no function {k}")),
            };
            Ok(value.to_le_bytes().to_vec())
        }
    }

    impl PlacedDefaults {
        /// The table of the design, nothing given yet.
        fn table() -> Params {
            Params::of(&LiveDefaults::placed())
        }

        /// What a `set` of `param` of `instance` writes, in order.
        fn set(params: &mut Params, instance: &str, param: &str, value: f64) -> Vec<String> {
            let mut written = Vec::new();
            params.set(instance, param, value, &PlacedDefaults, &mut ChangeSink::accept(&mut written)).expect("set");
            written
        }

        /// The values of `r`, `g` and `g2` of `Top.n` and of `x` of its leaf.
        fn held(params: &Params) -> [Option<f64>; 4] {
            [params.get("Top.n", "r"), params.get("Top.n", "g"), params.get("Top.n", "g2"), params.get("Top.n.l", "x")]
        }
    }

    #[test]
    fn a_set_recomputes_a_chain_of_defaults() {
        // LPD-03: `g2` reads `g`, which reads `r`, and the placement of the leaf reads `g`: each from the values already recomputed
        let mut params = PlacedDefaults::table();
        assert_eq!(PlacedDefaults::set(&mut params, "Top.n", "r", 4.0), ["Top.n.r=4", "Top.n.g=0.25", "Top.n.g2=0.5", "Top.n.l.x=0.75"]);
        assert_eq!(PlacedDefaults::held(&params), [Some(4.0), Some(0.25), Some(0.5), Some(0.75)]);
        assert_eq!(params.get("Top.m", "g"), Some(0.25), "the other instance of the body keeps its own");
        assert!(params.holds_default("Top.n", "g") && params.holds_default("Top.n", "g2"));
        assert!(!params.holds_default("Top.n", "r"), "the default of `r` follows nothing");
    }

    #[test]
    fn a_set_reaches_a_default_through_a_placement() {
        // LPD-03: `Top.m.r` is `4.0 * t` by its placement, and the defaults of `Top.m` read it
        let mut params = PlacedDefaults::table();
        assert_eq!(PlacedDefaults::set(&mut params, "Top", "t", 2.0), ["Top.t=2", "Top.m.r=8", "Top.m.g=0.125", "Top.m.g2=0.25", "Top.m.l.x=0.375"]);
        assert_eq!(PlacedDefaults::held(&params), [Some(2.0), Some(0.5), Some(1.0), Some(1.5)], "`Top.n` reads nothing of `Top`");
    }

    #[test]
    fn a_default_the_host_gave_is_not_recomputed() {
        // LPD-07, LPD-08: the write of `g` is taken, and what reads `g` follows it; the later write of `r` leaves `g` as given
        let mut params = PlacedDefaults::table();
        assert_eq!(PlacedDefaults::set(&mut params, "Top.n", "g", 1.0), ["Top.n.g=1", "Top.n.g2=2", "Top.n.l.x=3"]);
        assert!(params.is_host_set("Top.n", "g") && !params.holds_default("Top.n", "g"));
        assert!(params.holds_default("Top.n", "g2"), "nothing gave `g2`");
        assert_eq!(PlacedDefaults::set(&mut params, "Top.n", "r", 4.0), ["Top.n.r=4"]);
        assert_eq!(PlacedDefaults::held(&params), [Some(4.0), Some(1.0), Some(2.0), Some(3.0)]);
        assert_eq!(PlacedDefaults::set(&mut params, "Top.n", "g", 0.5), ["Top.n.g=0.5", "Top.n.g2=1", "Top.n.l.x=1.5"]);
    }

    #[test]
    fn a_default_given_with_what_it_reads_stays_as_given() {
        // LPD-07: params given in one write are judged as one, in either order
        let params = PlacedDefaults::table();
        for given in [[("r", 4.0), ("g", 1.0)], [("g", 1.0), ("r", 4.0)]] {
            let given = given.map(|(param, value)| params.given_number("Top.n", param, value).expect("a param of the design")).to_vec();
            let changes = params.changes_together(given, &PlacedDefaults).expect("derived");
            let mut after = params.clone();
            after.apply(&changes);
            assert_eq!(PlacedDefaults::held(&after), [Some(4.0), Some(1.0), Some(2.0), Some(3.0)]);
            assert_eq!(changes.iter().filter(|change| change.param == "g").count(), 1, "`g` is written once: {changes:?}");
        }
    }

    #[test]
    fn a_refused_write_leaves_the_defaults_and_who_gave_them() {
        // LPD-09: the writer refuses the write of `g`, so `g` still holds its default and follows the next write of `r`
        let mut params = PlacedDefaults::table();
        let before = PlacedDefaults::held(&params);
        let mut refuse_all = |_: &[Changed]| Err(Failure::Host { code: "E0802", message: "refused".to_string() });
        params.set("Top.n", "g", 20.0, &PlacedDefaults, &mut refuse_all).expect_err("refused");
        assert_eq!(PlacedDefaults::held(&params), before);
        assert!(!params.is_host_set("Top.n", "g") && params.holds_default("Top.n", "g"));
        assert_eq!(PlacedDefaults::set(&mut params, "Top.n", "r", 4.0)[1], "Top.n.g=0.25");
    }

    #[test]
    fn a_default_of_a_design_that_was_not_compiled_is_e0802() {
        // LPD-13: with no compiled design the default that reads the param is named, and nothing is written
        let mut params = PlacedDefaults::table();
        let mut written = Vec::new();
        let failure = params.set("Top.n", "r", 4.0, &Underived, &mut ChangeSink::accept(&mut written)).expect_err("refused");
        match failure {
            Failure::Host { code, message } => assert!(code == "E0802" && message.contains("Top.n.g") && message.contains("Top.n.r") && message.contains("was not compiled"), "{code}: {message}"),
            other => panic!("a host failure, found {other}"),
        }
        assert!(written.is_empty());
        assert!(!params.is_host_set("Top.n", "r"));
    }
}
