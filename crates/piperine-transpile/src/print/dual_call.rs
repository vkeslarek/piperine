//! [`DualCallPrinter`]: a function of the written partials that is evaluated by dual numbers (`Function::dual`). It calls
//! the function it is of once, at a `RealDual` as wide as its lanes, and takes the value and the tangents apart. A struct
//! or an enum is taken to and from the dual numbers by two methods of its own (`seeded_`, `taken_`).

use piperine_ir::{DualCall, FunctionId, Ir, IrTypeId, ModelTypeKind, TypeFieldsForm, ValueEnvironment, ValueType};

use crate::TranspileError;
use crate::print::expression::widths::NumberTypes;
use crate::print::{ExpressionPrinter, PrintFacts, RealLift, Text, TypeItems};
use std::rc::Rc;

/// The widths a dual number of a call is printed with: a call takes the narrowest that holds its lanes, so that one
/// function is compiled for few widths.
const WIDTHS: [u32; 6] = [8, 16, 32, 64, 128, 256];

/// Prints what takes values to the dual numbers of `lanes` derivatives and back.
pub(crate) struct DualCallPrinter<'r, 'ir> {
    ir: &'ir Ir,
    items: &'r TypeItems<'ir>,
}

impl<'r, 'ir> DualCallPrinter<'r, 'ir> {
    /// The printer over the types `items` prints.
    pub(crate) fn new(ir: &'ir Ir, items: &'r TypeItems<'ir>) -> Self {
        DualCallPrinter { ir, items }
    }

    /// The function `function`, evaluated by dual numbers as `dual` says.
    pub(crate) fn function(facts: &Rc<PrintFacts<'ir>>, function: FunctionId, dual: &DualCall) -> Result<String, TranspileError> {
        let ir = facts.ir();
        let f = ir.function(function);
        let printer = ExpressionPrinter::of_function(facts.clone(), function);
        let called = ir.function(dual.function);
        let count = called.params().len();
        let width = WIDTHS.iter().copied().find(|width| *width >= dual.lanes).unwrap_or(dual.lanes);
        let names = printer.local_names();
        let mut params = Vec::new();
        for (local, name) in f.params().iter().zip(names) {
            let ty = printer.rust_type(&local.value_type, &format!("{} param {}", printer.path(), local.name))?;
            params.push(format!("{name}: {ty}"));
        }
        let lifts = DualCallPrinter::new(ir, facts.types());
        let mut arguments = Vec::new();
        for (index, (param, name)) in called.params().iter().zip(names).enumerate() {
            let mut tangents = vec![None; width as usize];
            for (at, (_, lane)) in dual.tangents.iter().enumerate().filter(|(_, (of, _))| *of as usize == index) {
                if let Some(slot) = tangents.get_mut(*lane as usize) {
                    *slot = names.get(count + at).cloned();
                }
            }
            arguments.push(lifts.seeded(&param.value_type, name, &tangents, 0));
        }
        for env in facts.environment_reads(dual.function) {
            let name = ExpressionPrinter::environment_name(*env);
            let flag = matches!(env, ValueEnvironment::Static | ValueEnvironment::Analysis(_) | ValueEnvironment::TemperatureGiven);
            params.push(format!("{name}: {}", if flag { "bool" } else { "R" }));
            arguments.push(if flag { name.to_string() } else { format!("runtime::RealDual::<{width}>::constant({name}.value())") });
        }
        arguments.extend(printer.depth_argument(dual.function));
        let ret = printer.rust_type(f.return_type(), &format!("{} return", printer.path()))?;
        let turbofish = if facts.is_generic(dual.function) { format!("::<runtime::RealDual<{width}>>") } else { String::new() };
        let value_type = called.return_type();
        let mut parts = vec![lifts.taken(value_type, "out_", None, 0)];
        parts.extend(dual.returned.iter().map(|lane| lifts.taken(value_type, "out_", Some(*lane as usize), 0)));
        let parts = match parts.as_slice() {
            [one] => format!("({one},)"),
            _ => format!("({})", parts.join(", ")),
        };
        let mut t = Text::new();
        t.comment(&format!("{} by dual numbers of {} lanes", printer.path(), dual.lanes), f.origin());
        t.line(&format!("fn {}<R: RuntimeReal>({}) -> {ret} {{", Text::identifier(f.name()), params.join(", ")));
        t.indented(|t| {
            t.line(&format!("let out_ = {}{turbofish}({});", Text::identifier(called.name()), arguments.join(", ")));
            t.line(&parts);
        });
        t.line("}");
        Ok(t.finish())
    }

    /// `source`, a value of `ty` at a real, at the dual numbers, its derivative `k` taken from `tangents[k]`, a value of
    /// the same type, `None` for 0. `depth` numbers the closure variables of nested arrays.
    fn seeded(&self, ty: &ValueType, source: &str, tangents: &[Option<String>], depth: usize) -> String {
        if !self.items.holds_real(ty) {
            return format!("({source}).clone()");
        }
        let width = tangents.len();
        match ty {
            ValueType::F64 => {
                let derivatives: Vec<String> = tangents.iter().map(|t| t.as_ref().map_or_else(|| "0.0".to_string(), |t| format!("({t}).value()"))).collect();
                format!("runtime::RealDual {{ value: ({source}).value(), derivatives: [{}] }}", derivatives.join(", "))
            }
            ValueType::F32 | ValueType::F16 | ValueType::F128 => {
                let float = NumberTypes::spelled(ty);
                let plain = |t: &str| format!("runtime::WidthReal::<{float}>::plain({t})");
                let derivatives: Vec<String> = tangents.iter().map(|t| t.as_ref().map_or_else(|| "Default::default()".to_string(), |t| plain(t))).collect();
                format!("runtime::WidthDual {{ value: {}, derivatives: [{}] }}", plain(source), derivatives.join(", "))
            }
            ValueType::Tuple(parts) => {
                let items: Vec<String> = parts.iter().enumerate().map(|(k, part)| {
                    let tangents: Vec<Option<String>> = tangents.iter().map(|t| t.as_ref().map(|t| format!("({t}).{k}"))).collect();
                    self.seeded(part, &format!("({source}).{k}"), &tangents, depth)
                }).collect();
                if items.len() == 1 { format!("({},)", items[0]) } else { format!("({})", items.join(", ")) }
            }
            ValueType::Array(element, _) => {
                let at = format!("at{depth}_");
                let tangents: Vec<Option<String>> = tangents.iter().map(|t| t.as_ref().map(|t| format!("({t})[{at}]"))).collect();
                let inner = self.seeded(element, &format!("({source})[{at}]"), &tangents, depth + 1);
                format!("core::array::from_fn(|{at}| {inner})")
            }
            ValueType::Struct(_) | ValueType::Enum(_) => {
                let tangents: Vec<String> = tangents.iter().map(|t| t.as_ref().map_or_else(|| "None".to_string(), |t| format!("Some(&({t}))"))).collect();
                format!("({source}).seeded_::<{width}>([{}])", tangents.join(", "))
            }
            ValueType::Bool | ValueType::Unit | ValueType::Text | ValueType::UnsignedInteger(_) | ValueType::Integer(_) | ValueType::Fn(..) => format!("({source}).clone()"),
        }
    }

    /// The value of `source`, a value of `ty` at dual numbers, or with `slot` its derivative of that place, at the real
    /// `R` (a generated name inside a method).
    fn taken(&self, ty: &ValueType, source: &str, slot: Option<usize>, depth: usize) -> String {
        let slot_text = slot.map(|k| k.to_string());
        self.taken_at(ty, source, slot_text.as_deref(), "R", depth)
    }

    /// [`Self::taken`] with the slot as an expression of the printed code and the real it gives as `real`.
    fn taken_at(&self, ty: &ValueType, source: &str, slot: Option<&str>, real: &str, depth: usize) -> String {
        if !self.items.holds_real(ty) {
            return format!("({source}).clone()");
        }
        let part = match slot {
            None => format!("({source}).value"),
            Some(k) => format!("({source}).derivatives[{k}]"),
        };
        match ty {
            ValueType::F64 => format!("{real}::constant({part})"),
            ValueType::F32 | ValueType::F16 | ValueType::F128 => format!("<{real} as runtime::RuntimeReal>::held::<{}>({part})", NumberTypes::spelled(ty)),
            ValueType::Tuple(parts) => {
                let items: Vec<String> = parts.iter().enumerate().map(|(k, held)| self.taken_at(held, &format!("({source}).{k}"), slot, real, depth)).collect();
                if items.len() == 1 { format!("({},)", items[0]) } else { format!("({})", items.join(", ")) }
            }
            ValueType::Array(element, _) => {
                let at = format!("at{depth}_");
                let inner = self.taken_at(element, &format!("({source})[{at}]"), slot, real, depth + 1);
                format!("core::array::from_fn(|{at}| {inner})")
            }
            ValueType::Struct(_) | ValueType::Enum(_) => match slot {
                None => format!("({source}).taken_::<{real}>(None)"),
                Some(k) => format!("({source}).taken_::<{real}>(Some({k}))"),
            },
            ValueType::Bool | ValueType::Unit | ValueType::Text | ValueType::UnsignedInteger(_) | ValueType::Integer(_) | ValueType::Fn(..) => format!("({source}).clone()"),
        }
    }

    /// The methods `seeded_` and `taken_` of the type `id`, which holds a real.
    pub(crate) fn methods(&self, id: IrTypeId) -> String {
        let (name, data) = (self.items.name(id), self.ir.type_data(id));
        let real = Text::generated("S");
        let mut t = Text::new();
        t.line("#[allow(dead_code, unused_variables, unreachable_patterns, clippy::all)]");
        t.line(&format!("impl<{real}: runtime::RuntimeReal> {name}<{real}> {{"));
        t.indented(|t| {
            t.line(&format!("fn seeded_<const N_: usize>(&self, t_: [Option<&{name}<{real}>>; N_]) -> {name}<runtime::RealDual<N_>> {{"));
            t.indented(|t| self.body(t, id, data, true));
            t.line("}");
        });
        t.line("}");
        t.line("#[allow(dead_code, unused_variables, clippy::all)]");
        t.line(&format!("impl<const N_: usize> {name}<runtime::RealDual<N_>> {{"));
        t.indented(|t| {
            t.line(&format!("fn taken_<{real}: runtime::RuntimeReal>(&self, k_: Option<usize>) -> {name}<{real}> {{"));
            t.indented(|t| self.body(t, id, data, false));
            t.line("}");
        });
        t.line("}");
        t.finish()
    }

    /// The body of `seeded_` (`seed`) or `taken_` of the type `id`.
    fn body(&self, t: &mut Text, id: IrTypeId, data: &piperine_ir::TypeData, seed: bool) {
        let name = self.items.name(id);
        match &data.kind {
            ModelTypeKind::Struct { form, fields } => {
                let values: Vec<String> = fields.iter().map(|(field, ty)| {
                    let label = RealLift::label(field);
                    let source = format!("self.{label}");
                    if seed { self.field(ty, &source, &format!("t_.map(|t| t.map(|t| &t.{label}))")) } else { self.back(ty, &source) }
                }).collect();
                t.line(&RealLift::build(name, *form, fields, &values));
            }
            ModelTypeKind::Enum { variants, .. } => {
                t.line("match self {");
                t.indented(|t| {
                    for variant in variants {
                        let path = format!("{name}::{}", Text::identifier(&variant.name));
                        let bound: Vec<String> = (0..variant.fields.len()).map(|k| format!("field{k}_")).collect();
                        let values: Vec<String> = variant.fields.iter().enumerate().map(|(k, (_, ty))| {
                            if !seed {
                                return self.back(ty, &format!("(*{})", bound[k]));
                            }
                            let other: Vec<String> = (0..variant.fields.len()).map(|j| if j == k { "held".to_string() } else { "_".to_string() }).collect();
                            let pattern = RealLift::build(&path, variant.form, &variant.fields, &other);
                            self.field(ty, &format!("(*{})", bound[k]), &format!("t_.map(|t| t.and_then(|t| match t {{ {pattern} => Some(held), _ => None }}))"))
                        }).collect();
                        let pattern = RealLift::build(&path, variant.form, &variant.fields, &bound);
                        t.line(&format!("{pattern} => {},", RealLift::build(&path, variant.form, &variant.fields, &values)));
                    }
                });
                t.line("}");
            }
        }
        let _ = TypeFieldsForm::Unit;
    }

    /// A field of type `ty` at `source` seeded, `tangents` being the array of its tangents, each an `Option` of a borrow.
    fn field(&self, ty: &ValueType, source: &str, tangents: &str) -> String {
        if !self.items.holds_real(ty) {
            return format!("{source}.clone()");
        }
        match ty {
            ValueType::F64 => format!("{{ let t_ = {tangents}; runtime::RealDual {{ value: {source}.value(), derivatives: core::array::from_fn(|k_| t_[k_].map_or(0.0, |t| t.value())) }} }}"),
            ValueType::Struct(_) | ValueType::Enum(_) => format!("{source}.seeded_::<N_>({tangents})"),
            ValueType::F32 | ValueType::F16 | ValueType::F128 => {
                let float = NumberTypes::spelled(ty);
                format!("{{ let t_ = {tangents}; runtime::WidthDual {{ value: runtime::WidthReal::<{float}>::plain({source}), derivatives: core::array::from_fn(|k_| t_[k_].map_or(Default::default(), |t| runtime::WidthReal::<{float}>::plain(*t))) }} }}")
            }
            ValueType::Tuple(parts) => {
                let items: Vec<String> = parts.iter().enumerate().map(|(k, part)| self.field(part, &format!("{source}.{k}"), &format!("{{ let t_ = {tangents}; t_.map(|t| t.map(|t| &t.{k})) }}"))).collect();
                if items.len() == 1 { format!("({},)", items[0]) } else { format!("({})", items.join(", ")) }
            }
            ValueType::Array(element, _) => {
                let inner = self.field(element, &format!("{source}[at_]"), &format!("{{ let t_ = {tangents}; t_.map(|t| t.map(|t| &t[at_])) }}"));
                format!("core::array::from_fn(|at_| {inner})")
            }
            ValueType::Bool | ValueType::Unit | ValueType::Text | ValueType::UnsignedInteger(_) | ValueType::Integer(_) | ValueType::Fn(..) => format!("{source}.clone()"),
        }
    }

    /// A field of type `ty` at `source` taken back from the dual numbers, at `k_`.
    fn back(&self, ty: &ValueType, source: &str) -> String {
        if !self.items.holds_real(ty) {
            return format!("{source}.clone()");
        }
        let real = Text::generated("S");
        match ty {
            ValueType::F64 => format!("{real}::constant(k_.map_or({source}.value, |k| {source}.derivatives[k]))"),
            ValueType::Struct(_) | ValueType::Enum(_) => format!("{source}.taken_::<{real}>(k_)"),
            ValueType::F32 | ValueType::F16 | ValueType::F128 => format!("<{real} as runtime::RuntimeReal>::held::<{}>(k_.map_or({source}.value, |k| {source}.derivatives[k]))", NumberTypes::spelled(ty)),
            ValueType::Tuple(parts) => {
                let items: Vec<String> = parts.iter().enumerate().map(|(k, part)| self.back(part, &format!("{source}.{k}"))).collect();
                if items.len() == 1 { format!("({},)", items[0]) } else { format!("({})", items.join(", ")) }
            }
            ValueType::Array(element, _) => format!("core::array::from_fn(|at_| {})", self.back(element, &format!("{source}[at_]"))),
            ValueType::Bool | ValueType::Unit | ValueType::Text | ValueType::UnsignedInteger(_) | ValueType::Integer(_) | ValueType::Fn(..) => format!("{source}.clone()"),
        }
    }
}
