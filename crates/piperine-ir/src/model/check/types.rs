//! The type check's passes in their order, the checks of every type written in the IR (an integer
//! width in range, a struct or an enum of the arena, a carrier and a stream field a pin can hold, a
//! carrier's initial value of its type, a generic instance named for its arguments, a hand-written
//! `Repr` of the right shape), and the assertions the code walk makes of an expression's type.

use std::collections::BTreeSet;

use super::TypeCheck;
use super::walk::CodeWalk;
use crate::ids::{ExpressionId, IrTypeId};
use crate::model::{BodyData, Carrier, CarrierRole, Expression, FunctionData, IrOrigin, LiveStart, ReprForm, StartItem, TypeData, ModelTypeKind, ValueType};
use crate::typing::Typing;

/// A type written in the IR that is not well formed: the item that wrote it, where, and what is wrong with it.
type MalformedType = (String, IrOrigin, String);

impl TypeCheck<'_> {
    /// Runs the type passes in their order.
    pub(super) fn run(&mut self) {
        self.declared_types();
        self.type_arena();
        self.aggregate_constants();
        self.composite_params();
        self.code();
    }

    // ---- the types written -------------------------------------------------------------------

    /// Every type written in the IR is well formed: an integer width in 1..=2^32 - 1 (Q4 of the number widths, which supersedes the earlier 1..=64: a width past 64 is a `U64` field of `ceil(N/64)` elements).
    fn declared_types(&mut self) {
        let ir = self.reader.ir;
        let mut found: Vec<MalformedType> = Vec::new();
        for body in &ir.bodies {
            self.body_types(body, &mut found);
        }
        for net in &ir.nets {
            self.collect_malformed(&mut found, || format!("net {}", net.path), &net.origin, &net.value_type);
        }
        for function in &ir.functions {
            let item = format!("function {}", function.name);
            for l in &function.locals {
                self.collect_malformed(&mut found, || format!("{item} local {}", l.name), &function.origin, &l.value_type);
            }
            self.collect_malformed(&mut found, || format!("{item} result"), &function.origin, &function.return_type);
        }
        for (i, data) in ir.expressions.iter().enumerate() {
            self.collect_malformed(&mut found, || format!("expr {i}"), &data.origin, &data.value_type);
            if let Expression::Cast { to, .. } = &data.kind {
                self.collect_malformed(&mut found, || format!("expr {i}"), &data.origin, to);
            }
        }
        for (item, origin, what) in found {
            self.findings.report(item, origin, what);
        }
        for (index, data) in ir.types.iter().enumerate() {
            self.type_instance(data);
            self.hand_written_repr(index, data);
        }
    }

    /// Adds `value_type`, written at `origin` by the item `item` names, to `found` when it is not well formed. The item is named only
    /// then: the name of a body lists its key params, and one text for each of its params would be the square of them.
    fn collect_malformed(&self, found: &mut Vec<MalformedType>, item: impl FnOnce() -> String, origin: &IrOrigin, value_type: &ValueType) {
        if let Some(what) = self.malformed(value_type) {
            found.push((item(), origin.clone(), what));
        }
    }

    /// The types `body` writes (its params, locals, stream fields and carriers) that are not well formed, into `found`; a
    /// stream field or a carrier a pin cannot hold, and a carrier's initial value, are checked here.
    fn body_types(&mut self, body: &BodyData, found: &mut Vec<MalformedType>) {
        let item = format!("body {}", body.name);
        for p in &body.params {
            self.collect_malformed(found, || format!("{item} param {}", p.name), &p.origin, &p.value_type);
        }
        for l in body.locals.iter().chain(&body.drive_locals) {
            self.collect_malformed(found, || format!("{item} local {}", l.name), &body.origin, &l.value_type);
        }
        for r in &body.reactions {
            for l in &r.locals {
                self.collect_malformed(found, || format!("{item} reaction local {}", l.name), &r.origin, &l.value_type);
            }
        }
        for stream in &body.streams {
            let mut names: BTreeSet<&str> = BTreeSet::new();
            for f in &stream.fields {
                let at = format!("{item} stream {}", stream.name);
                if !self.record_can_hold(&f.value_type) {
                    self.findings.report(at.clone(), body.origin.clone(), format!("a stream field holds `bool`, `f64` or an integer type, found {} for {}", f.value_type, f.name));
                }
                if !names.insert(f.name.as_str()) {
                    self.findings.report(at.clone(), body.origin.clone(), format!("stream {} has two fields named {}", stream.name, f.name));
                }
                self.collect_malformed(found, || at, &body.origin, &f.value_type);
            }
        }
        for c in &body.carriers {
            self.carrier_type(&item, c);
            self.collect_malformed(found, || format!("{item} carrier {}", c.name), &c.origin, &c.value_type);
        }
        self.kept_initial_values(&item, body);
        for start in &body.live_starts {
            self.live_start_type(&item, body, start);
        }
    }

    /// Each carrier of `body` whose initial value holds whoever drives it is one of its carriers, has one, and has one drive: a
    /// resolved carrier has a first commit for each of its drives (part II §5.2.12).
    fn kept_initial_values(&mut self, item: &str, body: &BodyData) {
        for &index in &body.kept_initial_values {
            let Some(carrier) = body.carriers.get(index as usize) else {
                self.findings.report(item.to_string(), body.origin.clone(), format!("the kept initial value of carrier {index}, out of range ({} carriers)", body.carriers.len()));
                continue;
            };
            if carrier.initial_value.is_none() || matches!(carrier.role, CarrierRole::Resolved { .. }) {
                self.findings.report(format!("{item} carrier {}", carrier.name), carrier.origin.clone(), format!("carrier {} keeps an initial value it does not have, or combines its drives", carrier.name));
            }
        }
    }

    /// The param a carrier or a node of the body named `item` starts at holds a value of the type the item is driven with, or, for an
    /// array of carriers, of every element. An index out of range is reported with the ids.
    fn live_start_type(&mut self, item: &str, body: &BodyData, start: &LiveStart) {
        let Some(param) = body.params.get(start.param as usize) else { return };
        let (name, origin, held, count) = match start.item {
            StartItem::Node(node) => match body.nodes.get(node as usize) {
                Some(node) => (format!("node {}", node.name), &node.origin, Some(&ValueType::F64), None),
                None => return,
            },
            StartItem::Carrier(carrier) => match body.carriers.get(carrier as usize) {
                Some(carrier) => {
                    let held = match &carrier.role {
                        CarrierRole::Resolved { driven, .. } => driven.as_ref(),
                        _ => Some(&carrier.value_type),
                    };
                    (format!("carrier {}", carrier.name), &carrier.origin, held, carrier.count)
                }
                None => return,
            },
        };
        // an initial value is the body's first drive (§5.2.3): a carrier the body does not drive has none
        let Some(held) = held else {
            self.findings.report(format!("{item} {name}"), origin.clone(), format!("{name} starts at param {}, a drive, and the body does not drive it (no driven type)", param.name));
            return;
        };
        let every = count.map(|count| ValueType::Array(Box::new(held.clone()), count));
        if param.value_type != *held && every.as_ref() != Some(&param.value_type) {
            self.findings.report(format!("{item} {name}"), origin.clone(), format!("{name} starts at param {}, of type {}, and is of type {held}", param.name, param.value_type));
        }
    }

    /// A carrier of the body named `item` holds a type a pin can hold, and its initial value is a
    /// value of the type it is driven with.
    fn carrier_type(&mut self, item: &str, c: &Carrier) {
        if !self.pin_can_hold(&c.value_type) {
            self.findings.report(
                format!("{item} carrier {}", c.name),
                c.origin.clone(),
                format!("a carrier holds `bool`, `f64`, an integer type, an enum, or a tuple, array, struct or `Option` of them, found {}", c.value_type),
            );
        } else if let (Some(initial_value), CarrierRole::Resolved { driven: None, .. }) = (c.initial_value, &c.role) {
            // an initial value is the body's first drive (§5.2.3): a carrier the body does not drive has none
            self.findings.report(format!("{item} carrier {}", c.name), c.origin.clone(), format!("the initial value {initial_value} of resolved carrier {} is a drive, and the body does not drive it (no driven type)", c.name));
        } else if let Some(initial_value) = c.initial_value
            // a resolved carrier reads `value_type` and is driven with `driven`: its initial value is its first drive's (§5.2.3)
            && let held = match &c.role {
                CarrierRole::Resolved { driven: Some(driven), .. } => driven,
                _ => &c.value_type,
            }
            && !self.reader.holds(held, initial_value)
            // an array carrier's initial value is one element (`[x; K]`) or every element (`[a, b, c]`)
            && !c.count.is_some_and(|count| self.reader.holds(&ValueType::Array(Box::new(c.value_type.clone()), count), initial_value))
        {
            self.findings.report(
                format!("{item} carrier {}", c.name),
                c.origin.clone(),
                format!("the initial value {initial_value} of carrier {} is not a value of its type {held}", c.name),
            );
        }
    }

    /// Whether a pin can hold a value of `value_type`: a scalar, or a tuple, an array, a struct, an enum's
    /// payload whose parts a pin can hold (§2: every part has a `Repr`).
    fn pin_can_hold(&self, value_type: &ValueType) -> bool {
        !self.reader.ir.holds_text(value_type) && self.record_can_hold(value_type)
    }

    /// Whether a record field can hold a value of `value_type`: what a pin can hold, and a `str` chosen at run time,
    /// alone or in a part (§22.9.1, ABI §1.7).
    fn record_can_hold(&self, value_type: &ValueType) -> bool {
        let mut stack = vec![value_type];
        let mut seen = BTreeSet::new();
        while let Some(t) = stack.pop() {
            match t {
                ValueType::Tuple(items) => stack.extend(items),
                ValueType::Array(element, _) => stack.push(element),
                ValueType::Struct(id) | ValueType::Enum(id) => {
                    let Some(data) = self.reader.ir.types.get(id.index()) else { return false };
                    if !seen.insert(id.index()) {
                        continue;
                    }
                    match &data.kind {
                        ModelTypeKind::Struct { fields, .. } => stack.extend(fields.iter().map(|(_, field)| field)),
                        ModelTypeKind::Enum { variants, .. } => stack.extend(variants.iter().flat_map(|v| v.fields.iter().map(|(_, field)| field))),
                    }
                }
                // `()` is a value of width 0 (§2): a pin holds it, in no byte
                ValueType::Unit | ValueType::Text => {}
                scalar if Typing::scalar(scalar) => {}
                _ => return false,
            }
        }
        true
    }

    /// A type that is a generic instance is named `item<arguments>`.
    fn type_instance(&mut self, data: &TypeData) {
        if let Some(instance) = &data.instance
            && data.name != instance.type_name()
        {
            self.findings.report(format!("type {}", data.name), data.origin.clone(), format!("a generic instance of `{}` is named `{}`, not `{}`", instance.item, instance.type_name(), data.name));
        }
    }

    /// A hand-written `Repr`: `encode` takes the type and returns `[bool; width]`, `decode`
    /// takes `[bool; width]` and returns `Option` of the type, and `width` is at least one level.
    fn hand_written_repr(&mut self, index: usize, data: &TypeData) {
        let ReprForm::HandWritten { width, encode, decode, present } = data.repr else { return };
        let item = format!("type {}", data.name);
        let own = match data.kind {
            ModelTypeKind::Struct { .. } => ValueType::Struct(IrTypeId(index as u32)),
            ModelTypeKind::Enum { .. } => ValueType::Enum(IrTypeId(index as u32)),
        };
        let levels = ValueType::Array(Box::new(ValueType::Bool), u64::from(width));
        if width == 0 {
            self.findings.report(item.clone(), data.origin.clone(), "a hand-written Repr has at least one level".to_string());
        }
        let (Some(encode), Some(decode)) = (self.reader.ir.functions.get(encode.index()), self.reader.ir.functions.get(decode.index())) else {
            self.findings.report(item, data.origin.clone(), "a hand-written Repr names a function outside the arena".to_string());
            return;
        };
        let takes = |function: &FunctionData, value_type: &ValueType| function.params.len() == 1 && function.params[0].value_type == *value_type;
        if !takes(encode, &own) || encode.return_type != levels {
            self.findings.report(item.clone(), data.origin.clone(), format!("the encode of a hand-written Repr takes {own} and returns {levels}, `{}` does not", encode.name));
        }
        if !takes(decode, &levels) || !self.holds_in_variant(&decode.return_type, present, &own) {
            self.findings.report(item, data.origin.clone(), format!("the decode of a hand-written Repr takes {levels} and returns an enum whose variant {present} holds {own}, `{}` does not", decode.name));
        }
    }

    /// Whether `value_type` is an enum whose variant `variant` holds exactly one field, of type `held`.
    fn holds_in_variant(&self, value_type: &ValueType, variant: u32, held: &ValueType) -> bool {
        let ValueType::Enum(id) = value_type else { return false };
        match self.reader.ir.types.get(id.index()).map(|data| &data.kind) {
            Some(ModelTypeKind::Enum { variants, .. }) => variants.get(variant as usize).is_some_and(|variant| matches!(variant.fields.as_slice(), [(_, field)] if field == held)),
            _ => false,
        }
    }

    /// What is wrong with `value_type`, read through function types and aggregate parts.
    pub(super) fn malformed(&self, value_type: &ValueType) -> Option<String> {
        let types = &self.reader.ir.types;
        let mut stack = vec![value_type];
        while let Some(t) = stack.pop() {
            match t {
                ValueType::UnsignedInteger(0) | ValueType::Integer(0) => {
                    return Some(format!("type {t} has a width outside 1..=4294967295"));
                }
                ValueType::Fn(params, return_type) => {
                    stack.extend(params);
                    stack.push(return_type);
                }
                ValueType::Struct(id) | ValueType::Enum(id) if id.index() >= types.len() => {
                    return Some(format!("type {t} names a type outside the arena ({} types)", types.len()));
                }
                ValueType::Struct(id) if !matches!(types[id.index()].kind, ModelTypeKind::Struct { .. }) => {
                    return Some(format!("type {t} names an enum as a struct"));
                }
                ValueType::Enum(id) if !matches!(types[id.index()].kind, ModelTypeKind::Enum { .. }) => {
                    return Some(format!("type {t} names a struct as an enum"));
                }
                ValueType::Tuple(parts) => stack.extend(parts),
                ValueType::Array(element, _) => stack.push(element),
                _ => {}
            }
        }
        None
    }

    // ---- the assertions of the code walk -------------------------------------------------------

    /// Reports `what` at `origin`, against the owner of the code being walked.
    pub(super) fn wrong(&mut self, walk: &CodeWalk, origin: IrOrigin, what: String) {
        self.findings.report(walk.owner.item.clone(), origin, what);
    }

    /// `id`, placed where `want` is required (a `let`, an addend, a `where`, a function body),
    /// must have that type.
    pub(super) fn require_type(&mut self, walk: &CodeWalk, id: ExpressionId, want: &ValueType) {
        if let Some(got) = self.reader.type_of(id) {
            if got != want {
                let origin = self.reader.expression_origin(id);
                self.wrong(walk, origin, format!("expression must be {want}, found {got}"));
            }
        }
    }

    /// `id`, a value written to a carrier of type `want` (or a delay, `want` being `f64`): its type
    /// is `want`.
    pub(super) fn carried(&mut self, walk: &CodeWalk, id: ExpressionId, want: &ValueType, position: &str) {
        self.want(walk, id, want, position);
    }

    /// `id` must have type `want`; an entry at its origin otherwise.
    pub(super) fn want(&mut self, walk: &CodeWalk, id: ExpressionId, want: &ValueType, position: &str) {
        if let Some(got) = self.reader.type_of(id) {
            if got != want {
                let origin = self.reader.expression_origin(id);
                self.wrong(walk, origin, format!("{position} must be {want}, found {got}"));
            }
        }
    }

    /// The recorded type `got` of a digital form must be `want`, the type its form gives its
    /// operands; `None` when the operands fit no rule of `what`.
    pub(super) fn typed(&mut self, walk: &CodeWalk, origin: &IrOrigin, got: &ValueType, want: Option<ValueType>, what: &str) {
        match want {
            Some(want) => self.own(walk, origin, got, &want),
            None => self.wrong(walk, origin.clone(), format!("the operands of {what} do not fit its types")),
        }
    }

    /// The recorded type `got` of an expression must be what its form produces.
    pub(super) fn own(&mut self, walk: &CodeWalk, origin: &IrOrigin, got: &ValueType, want: &ValueType) {
        if got != want {
            self.wrong(walk, origin.clone(), format!("expression is typed {got}, its form gives {want}"));
        }
    }
}
