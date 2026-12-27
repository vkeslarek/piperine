//! `TypeItems`: the type arena of the IR as Rust items. Each source struct or enum prints as one
//! Rust type, so the generated text reads like the source (design R3): a `struct` with
//! named fields, a tuple struct, a unit struct, an `enum` with its variants and their fields. The
//! derives are the ones the source states (Appendix H.8, `Repr` aside). A type that holds an `f64`,
//! directly or through another type, is generic over the code's real `R` (D11), so `analog` code
//! differentiates through its fields; a type with none is a plain item.

use crate::print::dual_call::DualCallPrinter;
use std::collections::BTreeSet;
use std::rc::Rc;

use piperine_ir::{Derives, Expression, TagWidth, TypeFieldsForm, FunctionId, Ir, ReprForm, TypeData, IrTypeId, ModelTypeKind, TypeReach, ValueType, TypeVariantData};

use crate::TranspileError;
use crate::print::{RealLift, Text, ExpressionPrinter, PrintFacts};

/// What a walk of a type's parts looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SharedPart {
    /// A function value.
    Function,
    /// Any part held by an `Rc`: a function value, or a payload held indirectly (R-4).
    Any,
}

/// Prints the type arena of one design.
#[derive(Debug)]
pub struct TypeItems<'a> {
    ir: &'a Ir,
    /// The Rust name of each type, by arena index: its source name, made distinct when two share one.
    names: Vec<String>,
    /// The arena entries a composite param, a carrier or a prepared value holds that hold a real: each has a `lift` (`lift.rs`).
    lifted: BTreeSet<usize>,
    /// The arena entries a record of an `analog` block holds that hold a real: each has an `at_f64` (`lift.rs`).
    traced: BTreeSet<usize>,
    /// The arena entries a composite param or a prepared value holds, with or without `Repr`: a param is never carried (§8.1.15) but its pin holds the
    /// value's bytes, so each is printed with `Clone, Copy, PartialEq` and its `Carried` form (a value is copied, §1.4.6).
    pinned: BTreeSet<usize>,
}

impl<'a> TypeItems<'a> {
    /// The items of `ir`'s type arena, each type under its Rust name.
    pub fn new(ir: &'a Ir) -> TypeItems<'a> {
        let mut names: Vec<String> = Vec::with_capacity(ir.types().len());
        for (index, data) in ir.types().iter().enumerate() {
            let plain = if data.instance.is_some() { Text::instance_type(&data.name) } else { Text::identifier(&data.name) };
            let name = if names.contains(&plain) { Self::distinct(&names, &data.name, index) } else { plain };
            names.push(name);
        }
        let mut lifted = BTreeSet::new();
        for body in ir.bodies() {
            for param in body.params().iter().filter(|param| ir.is_composite_value(&param.value_type)) {
                Self::collect_aggregates(ir, &param.value_type, &mut lifted);
            }
        }
        // the structs an analog function may read from the prepared pin (`PreparedValues`), whichever of them a body has there
        if ir.bodies().any(|body| body.analog().is_some()) {
            let stored = |index: &usize| piperine_plan::PreparedValues::stores(ir, &Self::as_value(ir, IrTypeId(*index as u32)));
            lifted.extend((0..ir.types().len()).filter(stored));
        }
        // every type a param pin holds, a unit enum included, has its `Carried` form (§8.1.15), and every type an
        // operating-point variable holds, whose bytes `operating_point` writes through it (§21 rule 5)
        let mut pinned = lifted.clone();
        for body in ir.bodies() {
            for param in body.params() {
                Self::collect_aggregates(ir, &param.value_type, &mut pinned);
            }
            for k in piperine_plan::BodyPlan::carried_observables(body) {
                Self::collect_aggregates(ir, ir.expression_type(body.observables()[k as usize].expression), &mut pinned);
            }
        }
        // the `Carried` form of a type whose `Repr` the author wrote is printed whether or not a pin holds the type (`text`)
        for (index, _) in ir.types().iter().enumerate().filter(|(_, data)| !data.repr.is_derived()) {
            Self::collect_aggregates(ir, &Self::as_value(ir, IrTypeId(index as u32)), &mut pinned);
        }
        // a carrier read in generic code decodes at `f64` and is lifted to the code's real as well (`analog/carriers.rs`)
        for body in ir.bodies() {
            for carrier in body.carriers().iter().filter(|carrier| ir.is_composite_value(&carrier.value_type)) {
                Self::collect_aggregates(ir, &carrier.value_type, &mut lifted);
            }
        }
        // a record of an `analog` block is written from generic code, each real of it at its value (`record.rs`)
        let mut traced = BTreeSet::new();
        for body in ir.bodies().filter(|body| body.analog().is_some()) {
            for field in body.streams().iter().flat_map(|stream| &stream.fields) {
                Self::collect_aggregates(ir, &field.value_type, &mut traced);
            }
        }
        // every type a record field holds is written through its `Carried` form, one without `Repr` among them (ABI §1.7)
        for body in ir.bodies() {
            for field in body.streams().iter().flat_map(|stream| &stream.fields) {
                Self::collect_aggregates(ir, &field.value_type, &mut pinned);
            }
        }
        let mut items = TypeItems { ir, names, lifted: BTreeSet::new(), traced: BTreeSet::new(), pinned };
        items.lifted = items.with_a_real(lifted);
        items.traced = items.with_a_real(traced);
        items
    }

    /// The arena entries of `held` that hold a real.
    fn with_a_real(&self, held: BTreeSet<usize>) -> BTreeSet<usize> {
        held.into_iter().filter(|index| self.holds_real(&Self::as_value(self.ir, IrTypeId(*index as u32)))).collect()
    }

    /// The name of a type whose own name `taken` already holds: the name and the entry's index in upper camel case (`S1` for the second
    /// `S`, a type name must be camel case), with a `T` added for as long as another type has it.
    fn distinct(taken: &[String], own: &str, index: usize) -> String {
        let mut name = Text::instance_type(&format!("{own}_{index}"));
        while taken.contains(&name) {
            name.push('T');
        }
        name
    }

    /// Adds to `found` every arena entry `ty` holds: itself, and what its fields hold.
    fn collect_aggregates(ir: &Ir, ty: &ValueType, found: &mut BTreeSet<usize>) {
        match ty {
            ValueType::Tuple(parts) => parts.iter().for_each(|part| Self::collect_aggregates(ir, part, found)),
            ValueType::Array(element, _) => Self::collect_aggregates(ir, element, found),
            ValueType::Struct(id) | ValueType::Enum(id) => {
                if found.insert(id.index()) {
                    match &ir.type_data(*id).kind {
                        ModelTypeKind::Struct { fields, .. } => fields.iter().for_each(|(_, field)| Self::collect_aggregates(ir, field, found)),
                        ModelTypeKind::Enum { variants, .. } => variants.iter().flat_map(|v| &v.fields).for_each(|(_, field)| Self::collect_aggregates(ir, field, found)),
                    }
                }
            }
            _ => {}
        }
    }

    /// The Rust name of type `id`.
    pub fn name(&self, id: IrTypeId) -> &str {
        &self.names[id.index()]
    }

    /// Whether a type of the design prints as `name`: the printer's own items step aside from it.
    pub fn takes(&self, name: &str) -> bool {
        self.names.iter().any(|taken| taken == name)
    }

    /// Whether a value of `ty` holds a float, which carries a tangent in the code of a real: an `f64`, that real itself, or a float of
    /// another width in it (`RuntimeReal::In`); directly, in a tuple, an array or an option, or through a struct or an enum.
    pub fn holds_real(&self, ty: &ValueType) -> bool {
        self.holds_visiting_float(ty, &ValueType::is_float, &mut BTreeSet::new())
    }

    /// Whether a value of `ty` holds a float of another width than `f64`, whose type in the code of a real `R` is `R::In<T>`: a type
    /// item over it is declared for a `RuntimeReal`.
    pub fn holds_other_float(&self, ty: &ValueType) -> bool {
        self.holds_visiting_float(ty, &ValueType::is_other_float, &mut BTreeSet::new())
    }

    /// Whether a value of type `ty` gives Rust the real `R` of the call or of the literal it is a part of: an `f64` is `R`, and a struct
    /// or an enum that holds a float is an instance over `R`; a lone float of another width, `R::In<T>`, names no one `R`.
    pub fn fixes_real(&self, ty: &ValueType) -> bool {
        match ty {
            ValueType::F64 => true,
            ValueType::Tuple(parts) => parts.iter().any(|part| self.fixes_real(part)),
            ValueType::Array(element, _) => self.fixes_real(element),
            ValueType::Fn(params, ret) => params.iter().chain(std::iter::once(&**ret)).any(|part| self.fixes_real(part)),
            ValueType::Struct(_) | ValueType::Enum(_) => self.holds_real(ty),
            _ => false,
        }
    }

    /// Whether `ty` holds a float `sought` says; `visited` holds the arena entries being walked, so a type that
    /// contains itself holds one only through its other fields.
    fn holds_visiting_float(&self, ty: &ValueType, sought: &dyn Fn(&ValueType) -> bool, visited: &mut BTreeSet<usize>) -> bool {
        match ty {
            ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128 => sought(ty),
            ValueType::Tuple(parts) => parts.iter().any(|part| self.holds_visiting_float(part, sought, visited)),
            ValueType::Array(element, _) => self.holds_visiting_float(element, sought, visited),
            ValueType::Fn(params, ret) => params.iter().chain(std::iter::once(&**ret)).any(|part| self.holds_visiting_float(part, sought, visited)),
            ValueType::Struct(id) | ValueType::Enum(id) => {
                if !visited.insert(id.index()) {
                    return false;
                }
                match &self.ir.type_data(*id).kind {
                    ModelTypeKind::Struct { fields, .. } => fields.iter().any(|(_, field)| self.holds_visiting_float(field, sought, visited)),
                    ModelTypeKind::Enum { variants, .. } => variants.iter().any(|v| v.fields.iter().any(|(_, field)| self.holds_visiting_float(field, sought, visited))),
                }
            }
            ValueType::Bool | ValueType::Unit | ValueType::Text | ValueType::UnsignedInteger(_) | ValueType::Integer(_) => false,
        }
    }

    /// The type parameter of the item of `ty`, a type that holds a float: `<R>`, or one with the bound that `R::In<T>` needs.
    fn type_parameter(&self, ty: &ValueType) -> &'static str {
        if self.holds_other_float(ty) { "<R: runtime::RuntimeReal>" } else { "<R>" }
    }

    /// One Rust item per entry of the arena, in arena order, then the implementations of the tuples
    /// (`TypeItems::tuple_implementations`).
    pub fn items(&self, facts: &Rc<PrintFacts<'a>>) -> Result<Vec<String>, TranspileError> {
        let mut items = self.arena_items(facts)?;
        items.extend(self.tuple_implementations());
        Ok(items)
    }

    /// `impl runtime::pin::Carried` for the tuples of the design, one per number of parts. A tuple and the trait are both
    /// foreign to the design's crate, so a design is printed with these beside the runtime (`PrintedDesign::tuples`).
    pub fn tuple_implementations(&self) -> Vec<String> {
        // Rust compares no tuple of more parts, so none is carried: those the written partials return stay in the code
        self.tuple_arities().into_iter().filter(|arity| *arity <= Self::COMPARED_PARTS).map(Self::tuple_carried).collect()
    }

    /// The entries that hold a real and pass through a function evaluated by dual numbers.
    fn dual_types(&self) -> BTreeSet<usize> {
        let mut held = BTreeSet::new();
        for dual in self.ir.functions().filter_map(|function| function.dual()) {
            let called = self.ir.function(dual.function);
            for param in called.params() {
                Self::collect_aggregates(self.ir, &param.value_type, &mut held);
            }
            Self::collect_aggregates(self.ir, called.return_type(), &mut held);
        }
        self.with_a_real(held)
    }

    /// The most parts of a tuple Rust implements `PartialEq` for.
    const COMPARED_PARTS: usize = 12;

    /// One Rust item per entry of the arena, in arena order.
    pub fn arena_items(&self, facts: &Rc<PrintFacts<'a>>) -> Result<Vec<String>, TranspileError> {
        let (lifted, traced) = self.moved_by_levels();
        let mut items = (0..self.ir.types().len())
            .map(|index| self.item(facts, IrTypeId(index as u32), self.lifted.contains(&index) || lifted.contains(&index), self.traced.contains(&index) || traced.contains(&index)))
            .collect::<Result<Vec<_>, _>>()?;
        items.extend(self.dual_types().into_iter().map(|index| DualCallPrinter::new(self.ir, self).methods(IrTypeId(index as u32))));
        Ok(items)
    }

    /// The numbers of parts of the tuples the design holds: in the type of a value, of a declared place or of a field.
    fn tuple_arities(&self) -> BTreeSet<usize> {
        let mut open: Vec<&ValueType> = self.ir.expression_types().collect();
        // a cast between levels reads its target's levels whatever the type of the expression that asks
        open.extend(self.ir.expressions().filter_map(|form| match form {
            Expression::LevelCast { to, .. } => Some(to),
            _ => None,
        }));
        for data in self.ir.types() {
            match &data.kind {
                ModelTypeKind::Struct { fields, .. } => open.extend(fields.iter().map(|(_, ty)| ty)),
                ModelTypeKind::Enum { variants, .. } => open.extend(variants.iter().flat_map(|variant| variant.fields.iter().map(|(_, ty)| ty))),
            }
        }
        for body in self.ir.bodies() {
            open.extend(body.params().iter().map(|param| &param.value_type));
            open.extend(body.carriers().iter().map(|carrier| &carrier.value_type));
            open.extend(body.streams().iter().flat_map(|stream| &stream.fields).map(|field| &field.value_type));
        }
        let mut arities = BTreeSet::new();
        while let Some(ty) = open.pop() {
            match ty {
                ValueType::Tuple(parts) => {
                    arities.insert(parts.len());
                    open.extend(parts);
                }
                ValueType::Array(element, _) => open.push(element),
                _ => {}
            }
        }
        arities
    }

    /// `impl runtime::pin::Carried` for the tuples of `arity` parts: the parts concatenated, as the fields of a struct are.
    fn tuple_carried(arity: usize) -> String {
        let types: Vec<String> = (0..arity).map(|k| Text::generated(&format!("T{k}"))).collect();
        let head = Self::tuple(&types);
        let bounds: Vec<String> = types.iter().map(|ty| format!("{ty}: runtime::pin::Carried")).collect();
        let accessors: Vec<String> = (0..arity).map(|k| format!("self.{k}")).collect();
        let mut t = Text::new();
        t.line(&format!("/// A tuple of {arity} parts as a carried value: its bytes and levels follow section 2 of the language."));
        t.line(&format!("impl<{}> runtime::pin::Carried for {head} {{", bounds.join(", ")));
        t.indented(|t| Self::members_carried(t, &head, &types, &accessors, &|values| Self::tuple(values)));
        t.line("}");
        t.finish()
    }

    /// The Rust tuple of `parts`, a type or a value.
    fn tuple(parts: &[String]) -> String {
        match parts {
            [one] => format!("({one},)"),
            _ => format!("({})", parts.join(", ")),
        }
    }

    /// The entries that hold a float and are the target of a cast between levels, which decodes at `f64`, and those that are the operand
    /// of one, whose levels are read at `f64` (`ExpressionPrinter::level_cast`, `levels`).
    fn moved_by_levels(&self) -> (BTreeSet<usize>, BTreeSet<usize>) {
        let (mut lifted, mut traced) = (BTreeSet::new(), BTreeSet::new());
        for form in self.ir.expressions() {
            match form {
                Expression::LevelCast { expression, to, .. } => {
                    Self::collect_aggregates(self.ir, self.ir.expression_type(*expression), &mut traced);
                    Self::collect_aggregates(self.ir, to, &mut lifted);
                }
                _ => {}
            }
        }
        (self.with_a_real(lifted), self.with_a_real(traced))
    }

    /// The item of type `id`: its doc comment, derives and definition, with its `lift` when `lifted` and its `at_f64` when `traced`.
    fn item(&self, facts: &Rc<PrintFacts<'a>>, id: IrTypeId, lifted: bool, traced: bool) -> Result<String, TranspileError> {
        let data = self.ir.type_data(id);
        let generic = if self.holds_real(&Self::as_value(self.ir, id)) { self.type_parameter(&Self::as_value(self.ir, id)) } else { "" };
        let fields = ExpressionPrinter::of_type(facts.clone(), data, false);
        let mut t = Text::new();
        let kind = if matches!(data.kind, ModelTypeKind::Struct { .. }) { "a struct" } else { "an enum" };
        t.line(&format!("/// MSL `{}`, {kind}, written at {}:{}:{}.", data.path, data.origin.file, data.origin.line, data.origin.column));
        t.line("#[allow(dead_code)]");
        if let Some(derive) = Self::derive_line(&self.derives_of(id)) {
            t.line(&derive);
        }
        let name = self.name(id);
        match &data.kind {
            ModelTypeKind::Struct { form, fields: list } => {
                let parts = self.fields(&fields, data, list)?;
                match form {
                    TypeFieldsForm::Named => {
                        t.line(&format!("pub struct {name}{generic} {{"));
                        t.indented(|t| parts.iter().for_each(|(field, ty)| t.line(&format!("pub {field}: {ty},"))));
                        t.line("}");
                    }
                    TypeFieldsForm::Tuple => {
                        let types: Vec<String> = parts.iter().map(|(_, ty)| format!("pub {ty}")).collect();
                        t.line(&format!("pub struct {name}{generic}({});", types.join(", ")));
                    }
                    TypeFieldsForm::Unit => t.line(&format!("pub struct {name};")),
                }
            }
            ModelTypeKind::Enum { variants, .. } => {
                // Rust allows a written discriminant only where no variant holds a field.
                let unit_only = variants.iter().all(|v| v.fields.is_empty());
                // one an `isize` does not hold is written under `repr(i128)`: a variant left without its own would count its position
                if unit_only && variants.iter().any(|v| isize::try_from(v.discriminant).is_err()) {
                    t.line("#[repr(i128)]");
                }
                t.line(&format!("pub enum {name}{generic} {{"));
                let mut lines = Vec::new();
                for variant in variants {
                    let parts = self.fields(&fields, data, &variant.fields)?;
                    // a payload that reaches its own enum is held behind an `Rc` (R-4)
                    let reach = TypeReach::new(self.ir.types());
                    let parts: Vec<(String, String)> = parts.into_iter().zip(&variant.fields).map(|((field, ty), (_, held))| if reach.is_indirect(id, held) { (field, format!("std::rc::Rc<{ty}>")) } else { (field, ty) }).collect();
                    let label = Text::identifier(&variant.name);
                    let tail = match variant.form {
                        TypeFieldsForm::Unit if unit_only => format!(" = {}", variant.discriminant),
                        TypeFieldsForm::Unit => String::new(),
                        TypeFieldsForm::Tuple => format!("({})", parts.iter().map(|(_, ty)| ty.clone()).collect::<Vec<_>>().join(", ")),
                        TypeFieldsForm::Named => format!(" {{ {} }}", parts.iter().map(|(field, ty)| format!("{field}: {ty}")).collect::<Vec<_>>().join(", ")),
                    };
                    lines.push(format!("{label}{tail},"));
                }
                t.indented(|t| lines.iter().for_each(|line| t.line(line)));
                t.line("}");
            }
        }
        let mut text = t.finish();
        if lifted {
            text.push('\n');
            text.push_str(&RealLift::new(self.ir, self).item(id)?);
        }
        if traced {
            text.push('\n');
            text.push_str(&RealLift::new(self.ir, self).value_item(id));
        }
        if data.derives.repr || !data.repr.is_derived() || self.pinned.contains(&id.index()) {
            text.push('\n');
            text.push_str(&self.carried_impls(facts, id)?);
        }
        Ok(text)
    }

    /// The derives type `id` is printed with: its own, and `Clone, Copy, PartialEq` when a param pin holds it or its `Repr` is written by hand (a type needs no `Repr`
    /// to be a param, §8.1.15, so the derives its pin needs do not come from the source).
    fn derives_of(&self, id: IrTypeId) -> Derives {
        let mut derives = self.ir.type_data(id).derives;
        if self.pinned.contains(&id.index()) {
            derives.clone = true;
            derives.copy = true;
            derives.partial_eq = true;
        }
        let value = Self::as_value(self.ir, id);
        // a Rust type is `Copy` only when every field is: a function value and an indirect payload are each an `Rc`, cloned where read
        derives.copy &= !Self::holds_shared(self.ir, &value);
        // a function value has `Debug` in the language (H.8 rule 7) and none in Rust, where it is an `Rc<dyn Fn>`; a model calls
        // nothing of `Debug` (H.8 rule 5), so the printed type leaves it out
        derives.debug &= !Self::holds_function(self.ir, &value);
        derives
    }

    /// Whether a value of `ty` holds a shared part, directly or through a part: a function value or a payload held indirectly
    /// (`TypeReach`, R-4), each an `Rc`. Its Rust type is then not `Copy`, and a read of it clones it (`ExpressionPrinter::local_value`).
    pub fn holds_shared(ir: &Ir, ty: &ValueType) -> bool {
        Self::holds_visiting(ir, ty, SharedPart::Any, &mut BTreeSet::new())
    }

    /// Whether a value of `ty` holds a function value, directly or through a part.
    fn holds_function(ir: &Ir, ty: &ValueType) -> bool {
        Self::holds_visiting(ir, ty, SharedPart::Function, &mut BTreeSet::new())
    }

    /// Whether `ty` holds a part `sought`; `visited` holds the arena entries being walked.
    fn holds_visiting(ir: &Ir, ty: &ValueType, sought: SharedPart, visited: &mut BTreeSet<usize>) -> bool {
        match ty {
            ValueType::Fn(..) => true,
            ValueType::Tuple(parts) => parts.iter().any(|part| Self::holds_visiting(ir, part, sought, visited)),
            ValueType::Array(element, _) => Self::holds_visiting(ir, element, sought, visited),
            ValueType::Struct(id) | ValueType::Enum(id) => {
                if !visited.insert(id.index()) {
                    return false;
                }
                match &ir.type_data(*id).kind {
                    ModelTypeKind::Struct { fields, .. } => fields.iter().any(|(_, field)| Self::holds_visiting(ir, field, sought, visited)),
                    ModelTypeKind::Enum { variants, .. } => variants.iter().any(|v| v.fields.iter().any(|(_, field)| (sought == SharedPart::Any && TypeReach::new(ir.types()).is_indirect(*id, field)) || Self::holds_visiting(ir, field, sought, visited))),
                }
            }
            ValueType::F64 | ValueType::Bool | ValueType::Unit | ValueType::Text | ValueType::UnsignedInteger(_) | ValueType::Integer(_) | ValueType::F32 | ValueType::F16 | ValueType::F128 => false,
        }
    }

    /// The printed name and Rust type of each field.
    fn fields(&self, printer: &ExpressionPrinter<'_>, data: &TypeData, list: &[(String, ValueType)]) -> Result<Vec<(String, String)>, TranspileError> {
        list.iter()
            .map(|(name, ty)| {
                let printed = if name.chars().all(|c| c.is_ascii_digit()) { name.clone() } else { Text::identifier(name) };
                Ok((printed, printer.rust_type(ty, &format!("type {} field {name}", data.path))?))
            })
            .collect()
    }

    /// `#[derive(..)]` for the traits the source states and Rust can derive, `None` for none.
    fn derive_line(derives: &Derives) -> Option<String> {
        let all = [
            ("Clone", derives.clone),
            ("Copy", derives.copy),
            ("PartialEq", derives.partial_eq),
            ("Eq", derives.eq),
            ("PartialOrd", derives.partial_ord),
            ("Ord", derives.ord),
            ("Default", derives.default),
            ("Debug", derives.debug),
            ("Hash", derives.hash),
        ];
        let names: Vec<&str> = all.iter().filter(|(_, on)| *on).map(|(name, _)| *name).collect();
        (!names.is_empty()).then(|| format!("#[derive({})]", names.join(", ")))
    }

    /// The value type of arena entry `id`.
    fn as_value(ir: &Ir, id: IrTypeId) -> ValueType {
        match ir.type_data(id).kind {
            ModelTypeKind::Struct { .. } => ValueType::Struct(id),
            ModelTypeKind::Enum { .. } => ValueType::Enum(id),
        }
    }
}

// ---- the carried form of a type that derives `Repr` (§2) ----------------------------------------------------------

/// What one variant (or the one struct) contributes to the carried impl: the printed constructor
/// pieces over its fields.
struct PrintedTypeShape {
    /// The Rust type of each field, at `f64`.
    types: Vec<String>,
    /// The pattern binding each field to `field<k>_`, `None` for a form without fields.
    pattern: String,
    /// The expression building the value from the fields read as `read`.
    build: Box<dyn Fn(&[String]) -> String>,
}

impl<'a> TypeItems<'a> {
    /// The most elements of an array the Rust standard library implements `Default` for.
    const LONGEST_DEFAULT_ARRAY: usize = 32;

    /// The head of an impl for type `id`: the name, at `f64` where the type holds a real.
    fn head(&self, id: IrTypeId) -> String {
        if self.holds_real(&Self::as_value(self.ir, id)) { format!("{}<f64>", self.name(id)) } else { self.name(id).to_string() }
    }

    /// `impl runtime::pin::Carried` for type `id` (a struct concatenates its fields, first lowest; an
    /// enum lays out its tag, then the widest payload, padded with false levels, §2), and a
    /// `Default` unless the source derives one (a pin whose tag names no variant decodes as the default; `try_from_levels` is `None`).
    fn carried_impls(&self, facts: &Rc<PrintFacts<'a>>, id: IrTypeId) -> Result<String, TranspileError> {
        let data = self.ir.type_data(id);
        let derives = &self.derives_of(id);
        if !(derives.clone && derives.copy && derives.partial_eq) {
            return Err(TranspileError::Unsupported { form: format!("the type {}, which derives Repr without Clone, Copy and PartialEq", data.path), path: format!("type {}", data.path), origin: data.origin.clone() });
        }
        let printer = ExpressionPrinter::of_type(facts.clone(), data, true);
        let head = self.head(id);
        let mut t = Text::new();
        t.line(&format!("/// MSL `{}` as a carried value: its bytes and levels follow section 2 of the language.", data.path));
        t.line("#[allow(dead_code)]");
        t.line(&format!("impl runtime::pin::Carried for {head} {{"));
        let mut written = Ok(());
        t.indented(|t| {
            written = match (&data.repr, &data.kind) {
                (ReprForm::HandWritten { .. }, _) => self.hand_written_carried(t, &printer, id),
                (ReprForm::Derived, ModelTypeKind::Struct { form, fields }) => self.struct_carried(t, &printer, id, *form, fields),
                (ReprForm::Derived, ModelTypeKind::Enum { tag_levels, variants }) => self.enum_carried(t, &printer, id, *tag_levels, variants),
            };
        });
        written?;
        t.line("}");
        let derived_default = derives.default && matches!(data.kind, ModelTypeKind::Struct { .. });
        if !derived_default {
            t.line("");
            t.line(&self.default_impl(id, &printer)?);
        }
        Ok(t.finish())
    }

    /// The constructor of fields at `f64`: pieces of `Name { a: x, b: y }`, `Name(x, y)` or `Name`.
    fn shape(&self, printer: &ExpressionPrinter<'_>, data: &TypeData, name: String, form: TypeFieldsForm, fields: &[(String, ValueType)]) -> Result<PrintedTypeShape, TranspileError> {
        let types = fields.iter().map(|(field, ty)| printer.rust_type(ty, &format!("type {} field {field}", data.path))).collect::<Result<Vec<_>, _>>()?;
        let labels: Vec<String> = fields.iter().map(|(field, _)| Self::label(field)).collect();
        let bound: Vec<String> = (0..fields.len()).map(|k| Text::generated(&format!("field{k}"))).collect();
        let pattern = match form {
            TypeFieldsForm::Unit => name.clone(),
            TypeFieldsForm::Tuple => format!("{name}({})", bound.join(", ")),
            TypeFieldsForm::Named => format!("{name} {{ {} }}", labels.iter().zip(&bound).map(|(label, b)| format!("{label}: {b}")).collect::<Vec<_>>().join(", ")),
        };
        let build = move |values: &[String]| match form {
            TypeFieldsForm::Unit => name.clone(),
            TypeFieldsForm::Tuple => format!("{name}({})", values.join(", ")),
            TypeFieldsForm::Named => format!("{name} {{ {} }}", labels.iter().zip(values).map(|(label, value)| format!("{label}: {value}")).collect::<Vec<_>>().join(", ")),
        };
        Ok(PrintedTypeShape { types, pattern, build: Box::new(build) })
    }

    /// A field label as it prints: a number as it is, a name as `Text::identifier`.
    fn label(name: &str) -> String {
        if name.chars().all(|c| c.is_ascii_digit()) { name.to_string() } else { Text::identifier(name) }
    }

    /// `<ty as runtime::pin::Carried>::<what>` summed over `types`, `0` for none.
    fn sum(types: &[String], what: &str) -> String {
        if types.is_empty() { "0".to_string() } else { types.iter().map(|ty| format!("<{ty} as runtime::pin::Carried>::{what}")).collect::<Vec<_>>().join(" + ") }
    }

    /// The associated items of the `Carried` of a type whose `Repr` the author wrote (§2):
    /// the value is `width` levels, written by the IR function `encode` (the value to `[bool; width]`)
    /// and read by `decode` (`[bool; width]` to the source's `Option`, its variant `present` holding the value). The pin
    /// holds the levels as an unsigned integer, level `k` being bit `k`. A `decode` result of another variant is `None` to
    /// the caller: it is `try_from_levels`'s result, and `decode` and `from_levels`, which cannot fail, give the
    /// type's default as an enum does for a tag that names no variant. No flag moves with the levels.
    fn hand_written_carried(&self, t: &mut Text, printer: &ExpressionPrinter<'_>, id: IrTypeId) -> Result<(), TranspileError> {
        let data = self.ir.type_data(id);
        let ReprForm::HandWritten { width, encode, decode, present } = data.repr else { return Ok(()) };
        let unsupported = |form: String| TranspileError::Unsupported { form, path: format!("type {}", data.path), origin: data.origin.clone() };
        if !(1..=64).contains(&width) {
            return Err(unsupported(format!("the type {}, whose hand-written Repr has {width} levels outside 1..=64", data.path)));
        }
        let head = self.head(id);
        let bytes = TagWidth::of(width);
        let call = |function: FunctionId, argument: &str| -> Result<String, TranspileError> {
            let callee = self.ir.function(function);
            if !printer.facts.environment_reads(function).is_empty() {
                return Err(unsupported(format!("the function {}, which reads the environment, in the hand-written Repr of {}", callee.name(), data.path)));
            }
            let generic = if printer.facts.is_generic(function) { "::<f64>" } else { "" };
            Ok(format!("{}{generic}({argument})", Text::identifier(callee.name())))
        };
        let (encoded, decoded) = (call(encode, "self")?, self.present_value(printer, decode, &call(decode, "levels")?, present)?);
        t.line(&format!("const WIDTH: usize = {bytes};"));
        t.line(&format!("const LEVELS: u32 = {width};"));
        t.line("fn encode(self, out: &mut [u8]) {");
        t.indented(|t| {
            t.line("let word = runtime::pin::Carried::to_levels(self).low();");
            t.line(&format!("out[..{bytes}].copy_from_slice(&word.to_le_bytes()[..{bytes}]);"));
        });
        t.line("}");
        t.line(&format!("fn decode(bytes: &[u8]) -> {head} {{"));
        t.indented(|t| {
            t.line("let mut raw = [0u8; 8];");
            t.line(&format!("raw[..{bytes}].copy_from_slice(&bytes[..{bytes}]);"));
            t.line(&format!("runtime::pin::Carried::from_levels(&runtime::pin::LevelWords::of(u64::from_le_bytes(raw), {width}))"));
        });
        t.line("}");
        t.line("fn to_levels(self) -> runtime::pin::LevelWords {");
        t.indented(|t| {
            t.line(&format!("let levels = {encoded};"));
            t.line("let mut word = 0u64;");
            t.line("for (k, level) in levels.iter().enumerate() {");
            t.indented(|t| t.line("word |= u64::from(*level) << k;"));
            t.line("}");
            t.line(&format!("runtime::pin::LevelWords::of(word, {width})"));
        });
        t.line("}");
        t.line(&format!("fn from_levels(words: &runtime::pin::LevelWords) -> {head} {{"));
        t.indented(|t| t.line("runtime::pin::Carried::try_from_levels(words).unwrap_or_default()"));
        t.line("}");
        t.line(&format!("fn try_from_levels(words: &runtime::pin::LevelWords) -> Option<{head}> {{"));
        t.indented(|t| {
            t.line(&format!("let mut levels = [false; {width}];"));
            t.line("for (k, level) in levels.iter_mut().enumerate() {");
            t.indented(|t| t.line("*level = words.get(k as u32);"));
            t.line("}");
            t.line(&decoded);
        });
        t.line("}");
        Ok(())
    }

    /// `decoded`, a call of the function `decode`, as a Rust `Option`: `Some` of the one field of its variant `present`, `None`
    /// for any other variant.
    fn present_value(&self, printer: &ExpressionPrinter<'_>, decode: FunctionId, decoded: &str, present: u32) -> Result<String, TranspileError> {
        let callee = self.ir.function(decode);
        let unsupported = || TranspileError::Unsupported { form: format!("the decode {}, whose result has no variant {present} of one field", callee.name()), path: format!("fn {}", callee.name()), origin: callee.origin().clone() };
        let ValueType::Enum(result_id) = callee.return_type().clone() else { return Err(unsupported()) };
        let data = self.ir.type_data(result_id);
        let ModelTypeKind::Enum { variants, .. } = &data.kind else { return Err(unsupported()) };
        let variant = variants.get(present as usize).filter(|variant| variant.fields.len() == 1).ok_or_else(unsupported)?;
        let shape = self.shape(printer, data, format!("{}::{}", self.name(result_id), Text::identifier(&variant.name)), variant.form, &variant.fields)?;
        Ok(format!("match {decoded} {{ {} => Some({}), _ => None }}", shape.pattern, Text::generated("field0")))
    }

    /// The associated items of a struct's `Carried`: the fields concatenated, the first lowest.
    fn struct_carried(&self, t: &mut Text, printer: &ExpressionPrinter<'_>, id: IrTypeId, form: TypeFieldsForm, fields: &[(String, ValueType)]) -> Result<(), TranspileError> {
        let data = self.ir.type_data(id);
        let head = self.head(id);
        let shape = self.shape(printer, data, self.name(id).to_string(), form, fields)?;
        let accessors: Vec<String> = fields.iter().map(|(field, _)| format!("self.{}", Self::label(field))).collect();
        Self::members_carried(t, &head, &shape.types, &accessors, &shape.build);
        Ok(())
    }

    /// The associated items of the `Carried` of `head`, whose parts have the types `types` and are read by `accessors`: the
    /// parts concatenated, the first lowest. `build` writes the value of `head` from the texts of its parts.
    fn members_carried(t: &mut Text, head: &str, types: &[String], accessors: &[String], build: &dyn Fn(&[String]) -> String) {
        t.line(&format!("const WIDTH: usize = {};", Self::sum(types, "WIDTH")));
        t.line(&format!("const LEVELS: u32 = {};", Self::sum(types, "LEVELS")));
        t.line("fn encode(self, out: &mut [u8]) {");
        t.indented(|t| {
            t.line("let mut at = 0;");
            accessors.iter().for_each(|field| t.line(&format!("runtime::pin::PinField::write({field}, out, &mut at);")));
        });
        t.line("}");
        let reads: Vec<String> = types.iter().map(|_| "runtime::pin::PinField::read(bytes, &mut at)".to_string()).collect();
        t.line(&format!("fn decode(bytes: &[u8]) -> {head} {{"));
        t.indented(|t| {
            t.line("let mut at = 0;");
            t.line(&build(&reads));
        });
        t.line("}");
        t.line("fn to_levels(self) -> runtime::pin::LevelWords {");
        t.indented(|t| t.line(&format!("runtime::pin::LevelWords::concatenate::<{}>([{}])", types.len(), accessors.iter().map(|field| format!("runtime::pin::Carried::to_levels({field})")).collect::<Vec<_>>().join(", "))));
        t.line("}");
        let levels: Vec<String> = types.iter().map(|_| "runtime::pin::PinField::levels(words, &mut at)".to_string()).collect();
        t.line(&format!("fn from_levels(words: &runtime::pin::LevelWords) -> {head} {{"));
        t.indented(|t| {
            t.line("let mut at = 0;");
            t.line(&build(&levels));
        });
        t.line("}");
        let tried: Vec<String> = types.iter().map(|_| "runtime::pin::PinField::try_levels(words, &mut at)?".to_string()).collect();
        t.line(&format!("fn try_from_levels(words: &runtime::pin::LevelWords) -> Option<{head}> {{"));
        t.indented(|t| {
            t.line("let mut at = 0;");
            t.line(&format!("Some({})", build(&tried)));
        });
        t.line("}");
    }

    /// The associated items of an enum's `Carried`: the tag, then the widest payload. An enum without `Repr` writes each
    /// variant's fields at offsets of their own instead (ABI §1.7).
    fn enum_carried(&self, t: &mut Text, printer: &ExpressionPrinter<'_>, id: IrTypeId, tag_levels: u32, variants: &[TypeVariantData]) -> Result<(), TranspileError> {
        let data = self.ir.type_data(id);
        let head = self.head(id);
        let tag_bytes = TagWidth::of(tag_levels);
        // a tag is the pattern of its levels (§1.3.7), a `u128` over 64 levels and a `u64` below
        let wide = tag_levels > 64;
        let tag_of = |discriminant: i128| format!("{}{}", TypeVariantData::pattern_of(discriminant, tag_levels), if wide { "u128" } else { "" });
        let mut shapes = Vec::new();
        for variant in variants {
            let name = format!("{}::{}", self.name(id), Text::identifier(&variant.name));
            shapes.push((variant, self.shape(printer, data, name, variant.form, &variant.fields)?));
        }
        let widths: Vec<String> = shapes.iter().map(|(_, shape)| Self::sum(&shape.types, "WIDTH")).collect();
        // where the fields of each variant start: after the tag, or for an enum without `Repr` after the variants before
        let disjoint = self.ir.lays_variants_apart(id);
        let starts: Vec<String> = (0..shapes.len())
            .map(|k| {
                if !disjoint {
                    return tag_bytes.to_string();
                }
                std::iter::once(tag_bytes.to_string()).chain(widths[..k].iter().cloned()).collect::<Vec<_>>().join(" + ")
            })
            .collect();
        let levels: Vec<String> = shapes.iter().map(|(_, shape)| format!("({}) as usize", Self::sum(&shape.types, "LEVELS"))).collect();
        if disjoint {
            t.line(&format!("const WIDTH: usize = {tag_bytes} + {};", widths.join(" + ")));
        } else {
            t.line(&format!("const WIDTH: usize = {tag_bytes} + runtime::pin::PinTag::widest(&[{}]);", widths.join(", ")));
        }
        t.line(&format!("const LEVELS: u32 = {tag_levels} + runtime::pin::PinTag::widest(&[{}]) as u32;", levels.join(", ")));
        t.line("fn encode(self, out: &mut [u8]) {");
        t.indented(|t| {
            t.line("out[..Self::WIDTH].fill(0);");
            t.line("match self {");
            t.indented(|t| {
                for ((variant, shape), start) in shapes.iter().zip(&starts) {
                    let writes: Vec<String> = (0..variant.fields.len()).map(|k| format!("runtime::pin::PinField::write({}, out, &mut at);", Text::generated(&format!("field{k}")))).collect();
                    let at = if writes.is_empty() { String::new() } else { format!(" let mut at = {start}; {}", writes.join(" ")) };
                    let tag = tag_of(variant.discriminant);
                    let put = if wide { format!("runtime::pin::PinTag::put_wide({tag}, out)") } else { format!("runtime::pin::PinTag::put({tag}, out, {tag_bytes})") };
                    t.line(&format!("{} => {{ {put};{at} }}", shape.pattern));
                }
            });
            t.line("}");
        });
        t.line("}");
        t.line(&format!("fn decode(bytes: &[u8]) -> {head} {{"));
        t.indented(|t| {
            let get = if wide { "runtime::pin::PinTag::get_wide(bytes)".to_string() } else { format!("runtime::pin::PinTag::get(bytes, {tag_bytes})") };
            t.line(&format!("match {get} {{"));
            t.indented(|t| {
                for ((variant, shape), start) in shapes.iter().zip(&starts) {
                    let reads: Vec<String> = variant.fields.iter().map(|_| "runtime::pin::PinField::read(bytes, &mut at)".to_string()).collect();
                    let built = (shape.build)(&reads);
                    let at = if reads.is_empty() { String::new() } else { format!("let mut at = {start}; ") };
                    t.line(&format!("{} => {{ {at}{built} }}", tag_of(variant.discriminant)));
                }
                t.line(&format!("_ => <{head} as std::default::Default>::default(),"));
            });
            t.line("}");
        });
        t.line("}");
        t.line("fn to_levels(self) -> runtime::pin::LevelWords {");
        t.indented(|t| {
            t.line("let (tag, payload) = match self {");
            t.indented(|t| {
                for (variant, shape) in &shapes {
                    let parts: Vec<String> = (0..variant.fields.len()).map(|k| format!("runtime::pin::Carried::to_levels({})", Text::generated(&format!("field{k}")))).collect();
                    let tag = format!("{}{}", tag_of(variant.discriminant), if wide { "" } else { "u64" });
                    t.line(&format!("{} => ({tag}, runtime::pin::LevelWords::concatenate::<{}>([{}])),", shape.pattern, parts.len(), parts.join(", ")));
                }
            });
            t.line("};");
            let of = if wide { "of_wide" } else { "of" };
            t.line(&format!("runtime::pin::LevelWords::concatenate([runtime::pin::LevelWords::{of}(tag, {tag_levels}), payload.padded(Self::LEVELS - {tag_levels})])"));
        });
        t.line("}");
        t.line(&format!("fn from_levels(words: &runtime::pin::LevelWords) -> {head} {{"));
        t.indented(|t| {
            // an enum whose variants have no fields has no payload to read
            if shapes.iter().any(|(variant, _)| !variant.fields.is_empty()) {
                t.line(&format!("let payload = words.slice({tag_levels}, Self::LEVELS - {tag_levels});"));
            }
            let low = if wide { "low_wide" } else { "low" };
            t.line(&format!("match words.slice(0, {tag_levels}).{low}() {{"));
            t.indented(|t| {
                for (variant, shape) in &shapes {
                    let reads: Vec<String> = variant.fields.iter().map(|_| "runtime::pin::PinField::levels(&payload, &mut at)".to_string()).collect();
                    let built = (shape.build)(&reads);
                    let at = if reads.is_empty() { String::new() } else { "let mut at = 0; ".to_string() };
                    t.line(&format!("{} => {{ {at}{built} }}", tag_of(variant.discriminant)));
                }
                t.line(&format!("_ => <{head} as std::default::Default>::default(),"));
            });
            t.line("}");
        });
        t.line("}");
        t.line(&format!("fn try_from_levels(words: &runtime::pin::LevelWords) -> Option<{head}> {{"));
        t.indented(|t| {
            if shapes.iter().any(|(variant, _)| !variant.fields.is_empty()) {
                t.line(&format!("let payload = words.slice({tag_levels}, Self::LEVELS - {tag_levels});"));
            }
            let low = if wide { "low_wide" } else { "low" };
            t.line(&format!("match words.slice(0, {tag_levels}).{low}() {{"));
            t.indented(|t| {
                for (variant, shape) in &shapes {
                    let reads: Vec<String> = variant.fields.iter().map(|_| "runtime::pin::PinField::try_levels(&payload, &mut at)?".to_string()).collect();
                    let built = (shape.build)(&reads);
                    let at = if reads.is_empty() { String::new() } else { "let mut at = 0; ".to_string() };
                    t.line(&format!("{} => {{ {at}Some({built}) }}", tag_of(variant.discriminant)));
                }
                t.line("_ => None,");
            });
            t.line("}");
        });
        t.line("}");
        Ok(())
    }

    /// The default of a field of type `ty`. Rust gives an array a default up to [`Self::LONGEST_DEFAULT_ARRAY`] elements; a longer one is
    /// made of the defaults of its elements.
    fn default_value(ty: &ValueType) -> String {
        match ty {
            ValueType::Array(element, _) if Self::holds_long_array(ty) => format!("std::array::from_fn(|_| {})", Self::default_value(element)),
            ValueType::Tuple(parts) if Self::holds_long_array(ty) => format!("({},)", parts.iter().map(Self::default_value).collect::<Vec<_>>().join(", ")),
            _ => "std::default::Default::default()".to_string(),
        }
    }

    /// Whether `ty` is an array Rust gives no default, or an array or a tuple of one.
    fn holds_long_array(ty: &ValueType) -> bool {
        match ty {
            ValueType::Array(element, length) => *length as usize > Self::LONGEST_DEFAULT_ARRAY || Self::holds_long_array(element),
            ValueType::Tuple(parts) => parts.iter().any(Self::holds_long_array),
            _ => false,
        }
    }

    /// `impl Default` for a type that does not derive one: every field its default; an enum is its
    /// first variant (an unknown value is the default, and an enum has none of its own, H.8 rule 4).
    fn default_impl(&self, id: IrTypeId, printer: &ExpressionPrinter<'_>) -> Result<String, TranspileError> {
        let data = self.ir.type_data(id);
        let generic = self.holds_real(&Self::as_value(self.ir, id));
        let bound = if self.holds_other_float(&Self::as_value(self.ir, id)) { "runtime::RuntimeReal" } else { "std::default::Default" };
        let (impl_head, ty) = if generic { (format!("impl<R: {bound}> std::default::Default"), format!("{}<R>", self.name(id))) } else { ("impl std::default::Default".to_string(), self.name(id).to_string()) };
        let defaults = |fields: &[(String, ValueType)]| fields.iter().map(|(_, field)| Self::default_value(field)).collect::<Vec<_>>();
        let built = match &data.kind {
            ModelTypeKind::Struct { form, fields } => (self.shape(printer, data, self.name(id).to_string(), *form, fields)?.build)(&defaults(fields)),
            ModelTypeKind::Enum { variants, .. } => {
                let first = variants.first().ok_or_else(|| TranspileError::Unsupported { form: format!("the enum {} without a variant", data.path), path: format!("type {}", data.path), origin: data.origin.clone() })?;
                let name = format!("{}::{}", self.name(id), Text::identifier(&first.name));
                (self.shape(printer, data, name, first.form, &first.fields)?.build)(&defaults(&first.fields))
            }
        };
        let mut t = Text::new();
        t.line("#[allow(dead_code)]");
        t.line(&format!("{impl_head} for {ty} {{"));
        t.indented(|t| {
            t.line(&format!("fn default() -> {ty} {{"));
            t.indented(|t| t.line(&built));
            t.line("}");
        });
        t.line("}");
        Ok(t.finish())
    }
}
