//! Definitions of a part of a carrier's value (`st.n = x;`, §8.2.20): the definitions of different fields of one carrier, or of
//! one element of an array of them, compose. A drive of the IR writes a whole value, so they are one drive of the whole: each
//! part a definition names is that definition's value, and every other part is what the carrier starts at. A definition with a
//! delay is a carrier of its own (`st$n`), which the drive of the whole reads: the commit after the delay changes that field alone.

use std::collections::BTreeMap;

use piperine_ir::{Carrier, CarrierRole, Drive, Expression, ExpressionId as LoweredExpr, IrOrigin, Projection, TypeConstant, ValueType};

use super::DigitalLowering;
use crate::msl::Diagnostic;

/// One definition of a part of a value.
#[derive(Clone, Debug)]
struct PartDefinition {
    /// The fields and the constant element indexes from the whole value to the part.
    steps: Vec<u32>,
    /// The value the part takes.
    value: LoweredExpr,
}

impl DigitalLowering<'_, '_, '_> {
    /// Replaces the drives of the body that name a part of a value by one drive of the whole value for each carrier, or element
    /// of an array of carriers. Run once every definition of the instance `instance` is lowered and judged.
    pub(in crate::elaboration) fn compose_field_definitions(&mut self, instance: &str) {
        let (parts, whole): (Vec<Drive>, Vec<Drive>) = std::mem::take(&mut self.state.digital.structure.drives).into_iter().partition(|drive| !drive.path.is_empty());
        self.state.digital.structure.drives = whole;
        let mut by_place: BTreeMap<(u32, Option<u64>), Vec<Drive>> = BTreeMap::new();
        for drive in parts {
            by_place.entry((drive.carrier, drive.element)).or_default().push(drive);
        }
        let mut replaced: BTreeMap<u32, bool> = BTreeMap::new();
        for ((carrier, element), drives) in by_place {
            let Some(kept) = self.compose_place(carrier, element, drives) else { continue };
            *replaced.entry(carrier).or_insert(true) &= !kept;
        }
        for (carrier, _) in replaced.into_iter().filter(|(_, replaced)| *replaced) {
            self.judge_replaced_initial_value(carrier, instance);
        }
    }

    /// `E0338` for the initial value of the carrier `carrier` when the definitions of its fields name every level of the elements
    /// they reach, and undelayed definitions reach every element (§8.2.21).
    fn judge_replaced_initial_value(&mut self, carrier: u32, instance: &str) {
        let structure = &self.state.digital.structure;
        let defined = structure.drives.iter().filter(|drive| drive.carrier == carrier && drive.after.is_none()).count() as u64;
        let elements = structure.carriers[carrier as usize].count.unwrap_or(1);
        let Some(decl) = self.state.structure.frames.iter().find_map(|frame| frame.carriers.iter().find(|(_, held)| **held == carrier).map(|(decl, _)| *decl)) else { return };
        if defined >= elements && self.declared_start(decl).is_some() {
            self.initial_value_under_definitions(decl, instance);
        }
    }

    /// Makes the one drive of the element `element` of the carrier `carrier` that `drives`, each of a part of it, are: whether a
    /// level keeps what the carrier starts at. `None` after a diagnostic.
    fn compose_place(&mut self, carrier: u32, element: Option<u64>, drives: Vec<Drive>) -> Option<bool> {
        let origin = drives.first()?.origin.clone();
        let held = self.state.digital.structure.carriers[carrier as usize].clone();
        let whole = match &held.role {
            CarrierRole::Resolved { driven: Some(driven), .. } => driven.clone(),
            _ => held.value_type.clone(),
        };
        let start = match element {
            Some(at) => held.initial_value.and_then(|start| self.element_start(&held, start, at)),
            None => held.initial_value,
        };
        // a delayed definition leaves its field at the start until the delay passes
        let mut kept = drives.iter().any(|drive| drive.after.is_some());
        let mut written = Vec::with_capacity(drives.len());
        for drive in drives {
            let steps = self.constant_steps(&drive)?;
            let value = match drive.after {
                None => drive.value,
                Some(_) => self.delayed_part((&held, element), start, &steps, drive),
            };
            written.push(PartDefinition { steps, value });
        }
        let base = start.map(|start| self.values().constant_expression(start, whole.clone(), origin.clone()));
        let Some(value) = self.composed(&whole, base, &written, &origin, &mut kept) else {
            self.field_without_value(carrier, &held.name);
            return None;
        };
        self.state.digital.structure.drives.push(Drive { carrier, value, after: None, origin, element, path: Vec::new() });
        Some(kept)
    }

    /// `E0187` for the carrier `carrier`, named `name`, when its definitions leave a field that starts at nothing.
    fn field_without_value(&mut self, carrier: u32, name: &str) {
        let Some((file, span)) = self.state.digital.structure.drive_sites.iter().find(|site| site.carrier == carrier).map(|site| (site.file, site.span)) else {
            return self.internal_error("a definition of a field with no place in the source");
        };
        let message = format!("`{name}` has a field no definition gives a value, no initial value, and a type that does not implement `Default` (§3.3.4)");
        self.report(file, Diagnostic::new("E0187", message, span, "the other fields have no value"));
    }

    /// The steps of the place of `drive`, whose indexes fold (`lower_definitions`). `None` after a diagnostic.
    fn constant_steps(&mut self, drive: &Drive) -> Option<Vec<u32>> {
        let steps = drive
            .path
            .iter()
            .map(|step| match step {
                Projection::Field(field) => Some(*field),
                Projection::Index(index) => self.constant_index(*index).and_then(|at| u32::try_from(at).ok()),
            })
            .collect::<Option<Vec<u32>>>();
        if steps.is_none() {
            self.internal_error("the place of a definition holds an index that does not fold");
        }
        steps
    }

    /// The read of the carrier that holds the part `steps` of the place `(held, element)`, which `drive` defines after its delay:
    /// a carrier of the elaborator's that starts at that part of `start`.
    fn delayed_part(&mut self, (held, element): (&Carrier, Option<u64>), start: Option<TypeConstant>, steps: &[u32], drive: Drive) -> LoweredExpr {
        let mut initial_value = start;
        for step in steps {
            initial_value = initial_value.and_then(|part| self.constant_part(part, *step));
        }
        let place = element.iter().map(|at| format!("[{at}]")).chain(steps.iter().map(|step| format!("${step}"))).collect::<String>();
        let value_type = self.type_of(drive.value);
        let origin = drive.origin.clone();
        let carrier = self.add_carrier(Carrier { name: format!("{}{place}$delayed", held.name), value_type, role: CarrierRole::Internal, initial_value, origin: origin.clone(), count: None });
        self.state.digital.structure.drives.push(Drive { carrier, element: None, path: Vec::new(), ..drive });
        self.carrier_read(carrier, origin)
    }

    /// What the element `at` of the array of carriers `held` starts at: its part of `start` when `start` is one value per
    /// element (an array of `held.count` of the carrier's type), else `start`, which every element starts at.
    pub(super) fn element_start(&self, held: &Carrier, start: TypeConstant, at: u64) -> Option<TypeConstant> {
        if self.has_a_start_for_each(held, start) { self.constant_part(start, at as u32) } else { Some(start) }
    }

    /// Whether `start`, what the array of carriers `held` starts at, is one value for each element and not one they all share.
    pub(super) fn has_a_start_for_each(&self, held: &Carrier, start: TypeConstant) -> bool {
        let TypeConstant::Aggregate(id) = start else { return false };
        held.count.is_some_and(|count| self.state.builder.aggregate_at(id).value_type == ValueType::Array(Box::new(held.value_type.clone()), count))
    }

    /// The field or the element `at` of the constant `whole`; `None` for a constant with no parts.
    fn constant_part(&self, whole: TypeConstant, at: u32) -> Option<TypeConstant> {
        match whole {
            TypeConstant::Aggregate(id) => self.state.builder.aggregate_at(id).parts.get(at as usize).copied(),
            _ => None,
        }
    }

    /// The value of type `ty` whose parts `written` name are the definitions', every other the part of `base`, which sets
    /// `kept`. `None` when a part is in neither.
    fn composed(&mut self, ty: &ValueType, base: Option<LoweredExpr>, written: &[PartDefinition], origin: &IrOrigin, kept: &mut bool) -> Option<LoweredExpr> {
        if written.is_empty() {
            *kept = true;
            return base;
        }
        // two definitions of one part, or of a part and of a part inside it, are refused where they are judged (`E0335`)
        if let Some(whole) = written.iter().find(|part| part.steps.is_empty()) {
            return Some(whole.value);
        }
        let parts: Vec<ValueType> = match ty {
            ValueType::Tuple(parts) => parts.clone(),
            ValueType::Struct(id) => self.state.values.type_arena.field_types(*id).to_vec(),
            ValueType::Array(element, length) => vec![(**element).clone(); usize::try_from(*length).ok()?],
            _ => return None,
        };
        let mut values = Vec::with_capacity(parts.len());
        for (part, at) in parts.iter().zip(0u32..) {
            let within: Vec<PartDefinition> = written.iter().filter(|part| part.steps.first() == Some(&at)).map(|part| PartDefinition { steps: part.steps[1..].to_vec(), value: part.value }).collect();
            let start = base.map(|base| self.kept_part(ty, base, (part, at), origin));
            values.push(self.composed(part, start, &within, origin, kept)?);
        }
        let whole = match ty {
            ValueType::Struct(id) => Expression::StructOf { value_type: *id, fields: values },
            ValueType::Tuple(_) => Expression::Tuple(values),
            _ => Expression::Array(values),
        };
        Some(self.emit(whole, ty.clone(), origin.clone()))
    }

    /// The part `at` of the value `base` of type `ty`, itself of type `part`.
    fn kept_part(&mut self, ty: &ValueType, base: LoweredExpr, (part, at): (&ValueType, u32), origin: &IrOrigin) -> LoweredExpr {
        let read = match ty {
            ValueType::Array(..) => Expression::Index { expression: base, index: self.wide_integer(u64::from(at), origin) },
            _ => Expression::Field { expression: base, index: at },
        };
        self.emit(read, part.clone(), origin.clone())
    }
}
