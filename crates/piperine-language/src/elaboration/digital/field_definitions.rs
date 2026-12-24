//! Definitions of a part of a carrier's value (`st.n = x;`, §8.2.20): the definitions of different fields of one carrier, or of
//! one element of an array of them, compose. A drive of the IR writes a whole value, so they are one drive of the whole: each
//! part a definition names is that definition's value, and every other part is what the carrier starts at. A definition with a
//! delay is a carrier of its own (`st$n`), which the drive of the whole reads: the commit after the delay changes that field alone.
//! So is each definition of a value whose fields depend on one another (`st.m = st.n + 1; st.n = x;`, §8.2.3): a definition that
//! reads a field reads what defines that field, not the whole value.

use std::collections::{BTreeMap, BTreeSet};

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

impl PartDefinition {
    /// The definitions of `written` inside the part `at` of the value they are of, each from that part on.
    fn within(written: &[PartDefinition], at: u32) -> Vec<PartDefinition> {
        written.iter().filter(|part| part.steps.first() == Some(&at)).map(|part| PartDefinition { steps: part.steps[1..].to_vec(), value: part.value }).collect()
    }
}

/// A value whose definitions of fields became one drive.
struct ComposedValue {
    /// Its type.
    whole: ValueType,
    /// What it starts at, which a field with no definition keeps.
    base: Option<LoweredExpr>,
    /// The definitions of its parts, each the read of the carrier that holds it.
    written: Vec<PartDefinition>,
}

impl DigitalLowering<'_, '_, '_> {
    /// Replaces the drives of the body that name a part of a value by one drive of the whole value for each carrier, or element
    /// of an array of carriers. Run once every definition of the instance `instance` is lowered and judged. Each definition of a
    /// field of one of the values `separate`, a carrier and its element, is a carrier of its own.
    pub(in crate::elaboration) fn compose_field_definitions(&mut self, instance: &str, separate: &BTreeSet<(u32, Option<u64>)>) {
        let (parts, whole): (Vec<Drive>, Vec<Drive>) = std::mem::take(&mut self.state.digital.structure.drives).into_iter().partition(|drive| !drive.path.is_empty());
        self.state.digital.structure.drives = whole;
        let mut by_place: BTreeMap<(u32, Option<u64>), Vec<Drive>> = BTreeMap::new();
        for drive in parts {
            by_place.entry((drive.carrier, drive.element)).or_default().push(drive);
        }
        let mut replaced: BTreeMap<u32, bool> = BTreeMap::new();
        let mut told_apart = BTreeMap::new();
        for (place, drives) in by_place {
            let (carrier, _) = place;
            let Some((kept, value)) = self.compose_place(place, drives, separate.contains(&place)) else { continue };
            if separate.contains(&place) {
                told_apart.insert(place, value);
            }
            *replaced.entry(carrier).or_insert(true) &= !kept;
        }
        if !told_apart.is_empty() {
            self.read_defined_parts(&told_apart);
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

    /// Gives each undelayed drive that reads a part of a value of `values` what defines that part. A read of the whole value stays.
    fn read_defined_parts(&mut self, values: &BTreeMap<(u32, Option<u64>), ComposedValue>) {
        let one_driver = self.one_driver_carriers();
        let mut stack: Vec<LoweredExpr> = self.state.digital.structure.drives.iter().filter(|drive| drive.after.is_none()).map(|drive| drive.value).collect();
        let mut met = BTreeSet::new();
        while let Some(at) = stack.pop() {
            if !met.insert(at) {
                continue;
            }
            let part = self.part_named(at, &one_driver).filter(|part| !part.levels.is_empty());
            let Some((value, part)) = part.and_then(|part| Some((values.get(&(part.carrier, part.element))?, part))) else {
                stack.extend(self.operands_of(at));
                continue;
            };
            let Some(origin) = self.state.builder.expression_origin(at).cloned() else { continue };
            // a part with no value was refused where the whole was composed
            let defined = self.defined_part(value, &part.levels, &origin).and_then(|defined| self.state.builder.expression_kind(defined).cloned());
            if let Some(kind) = defined {
                self.state.builder.replace_expression(at, kind);
            }
        }
    }

    /// The part `levels` of `value` by the definitions it is made of: the one that names it, or is around it, else the composition of
    /// those inside it with what the value starts at.
    fn defined_part(&mut self, value: &ComposedValue, levels: &[u32], origin: &IrOrigin) -> Option<LoweredExpr> {
        let (mut ty, mut base) = (value.whole.clone(), value.base);
        // the drive of the whole holds the reads themselves
        let mut written: Vec<PartDefinition> = value.written.iter().map(|part| PartDefinition { steps: part.steps.clone(), value: self.another(part.value) }).collect();
        for level in levels {
            if let Some(around) = written.iter().find(|part| part.steps.is_empty()) {
                base = Some(around.value);
                written.clear();
            }
            let part = self.part_types(&ty)?.get(*level as usize)?.clone();
            base = base.map(|base| self.kept_part(&ty, base, (&part, *level), origin));
            written = PartDefinition::within(&written, *level);
            ty = part;
        }
        self.composed(&ty, base, &written, origin, &mut false)
    }

    /// Makes the one drive of the place `(carrier, element)`, an element of a carrier, that `drives`, each of a part of it, are:
    /// whether a level keeps what the carrier starts at, and what the drive is made of. With `separate` each definition is a carrier
    /// of its own. `None` after a diagnostic.
    fn compose_place(&mut self, (carrier, element): (u32, Option<u64>), drives: Vec<Drive>, separate: bool) -> Option<(bool, ComposedValue)> {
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
                None if !separate => drive.value,
                None => self.part_carrier((&held, element), None, &steps, drive),
                Some(_) => self.part_carrier((&held, element), start, &steps, drive),
            };
            written.push(PartDefinition { steps, value });
        }
        let base = start.map(|start| self.values().constant_expression(start, whole.clone(), origin.clone()));
        let Some(value) = self.composed(&whole, base, &written, &origin, &mut kept) else {
            self.field_without_value(carrier, &held.name);
            return None;
        };
        self.state.digital.structure.drives.push(Drive { carrier, value, after: None, origin, element, path: Vec::new() });
        Some((kept, ComposedValue { whole, base, written }))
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

    /// The read of the carrier that holds the part `steps` of the place `(held, element)`, which `drive` defines, after its delay when
    /// it has one: a carrier of the elaborator's that starts at that part of `start`.
    fn part_carrier(&mut self, (held, element): (&Carrier, Option<u64>), start: Option<TypeConstant>, steps: &[u32], drive: Drive) -> LoweredExpr {
        let mut initial_value = start;
        for step in steps {
            initial_value = initial_value.and_then(|part| self.constant_part(part, *step));
        }
        let place = element.iter().map(|at| format!("[{at}]")).chain(steps.iter().map(|step| format!("${step}"))).collect::<String>();
        let value_type = self.type_of(drive.value);
        let origin = drive.origin.clone();
        let way = if drive.after.is_some() { "delayed" } else { "defined" };
        let carrier = self.add_carrier(Carrier { name: format!("{}{place}${way}", held.name), value_type, role: CarrierRole::Internal, initial_value, origin: origin.clone(), count: None });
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
        let parts = self.part_types(ty)?;
        let mut values = Vec::with_capacity(parts.len());
        for (part, at) in parts.iter().zip(0u32..) {
            let within = PartDefinition::within(written, at);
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

    /// The types of the fields or the elements of a value of type `ty`. `None` for a type with none.
    fn part_types(&self, ty: &ValueType) -> Option<Vec<ValueType>> {
        Some(match ty {
            ValueType::Tuple(parts) => parts.clone(),
            ValueType::Struct(id) => self.state.values.type_arena.field_types(*id).to_vec(),
            ValueType::Array(element, length) => vec![(**element).clone(); usize::try_from(*length).ok()?],
            _ => return None,
        })
    }

    /// Another expression of the value `read`, a constant, a read of a carrier or a part of one: an expression stands in one place.
    fn another(&mut self, read: LoweredExpr) -> LoweredExpr {
        let (Some(kind), Some(origin)) = (self.state.builder.expression_kind(read).cloned(), self.state.builder.expression_origin(read).cloned()) else { return read };
        let kind = match kind {
            Expression::Field { expression, index } => Expression::Field { expression: self.another(expression), index },
            Expression::Index { expression, index } => Expression::Index { expression: self.another(expression), index: self.another(index) },
            leaf => leaf,
        };
        let ty = self.type_of(read);
        self.emit(kind, ty, origin)
    }

    /// The part `at` of the value `base` of type `ty`, itself of type `part`.
    fn kept_part(&mut self, ty: &ValueType, base: LoweredExpr, (part, at): (&ValueType, u32), origin: &IrOrigin) -> LoweredExpr {
        let base = self.another(base);
        let read = match ty {
            ValueType::Array(..) => Expression::Index { expression: base, index: self.wide_integer(u64::from(at), origin) },
            _ => Expression::Field { expression: base, index: at },
        };
        self.emit(read, part.clone(), origin.clone())
    }
}
