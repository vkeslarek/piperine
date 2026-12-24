//! Substitution (part I §3.8.9): what a generic item's parameters are replaced by,
//! and the checker's reading of a written use of a generic type, `Pair<f64>`, `Maybe<T>`,
//! `Delay<u8, 4>`: each argument lowered by the kind of its parameter, an omitted one taken from
//! the parameter's default, and the use recorded as the `Nominal` of its type.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::msl::Span;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, GenericParamData, BodyExpressionKind, FileId, GenericArgumentNode, GenericArgumentsNode, LiteralKind, PathId, PathSegment, PomResolution, BodyStatementKind, BodyTypeId, BodyTypeKind, SyntaxUnaryOperator};

use super::GenericsSolver;
use super::bounds::BoundCheck;
use super::associated_length::AssociatedConstants;
use super::given_expression::GivenExpression;
use super::generics::{GenericBound, GenericParameter, GenericSignature, ParameterDefault, ParameterKind};
use crate::types::{ConstTerm, FoldValues, GenericValue, Length, Nominal, RecordTypeField, RecordType, CheckedType, Types};
use crate::types::value::lengths::{EvaluatedInteger, WrittenNumber};
use crate::types::value::literal_variables::{LiteralVariables, WidthChoice};
use crate::pom::Design;
use crate::evaluation::ConstPosition;

/// What each literal variable of the declarations whose check has ended is: nothing fixes one again, so every substitution made of
/// them shares the one table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::types) struct ClosedLiterals {
    /// The width of each.
    widths: BTreeMap<u32, ConstTerm>,
    /// The type of each integer literal variable.
    integers: BTreeMap<u32, CheckedType>,
}

impl ClosedLiterals {
    /// The variable `variable` ended as the width `width` and, that of an integer literal, as the type `integer`.
    pub(in crate::types) fn hold(&mut self, variable: u32, width: ConstTerm, integer: Option<CheckedType>) {
        self.widths.insert(variable, width);
        self.integers.extend(integer.map(|ty| (variable, ty)));
    }
}

/// The values the parameters of a generic item are replaced by, by parameter declaration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Substitution {
    values: BTreeMap<DeclarationId, GenericValue>,
    /// What each literal variable (§1.4.4) is replaced by as a width: the width it settled to, or the variable it stands for.
    widths: BTreeMap<u32, ConstTerm>,
    /// What each integer literal variable whose sign is open in a type (`{integer}`) is replaced by: the integer type it is
    /// known to be, `Int<_>` or `UInt<_>` once its sign is fixed, or the variable it stands for.
    integers: BTreeMap<u32, CheckedType>,
    /// What a variable neither of them holds is replaced by.
    closed: Option<Rc<RefCell<ClosedLiterals>>>,
}

impl Substitution {
    /// The substitution that replaces the variables `closed` holds.
    pub(in crate::types) fn over_closed(closed: &Rc<RefCell<ClosedLiterals>>) -> Substitution {
        Substitution { closed: Some(Rc::clone(closed)), ..Substitution::default() }
    }

    /// The width the literal variable `variable` is replaced by.
    fn width_of(&self, variable: u32) -> Option<ConstTerm> {
        self.widths.get(&variable).cloned().or_else(|| self.closed.as_ref()?.borrow().widths.get(&variable).cloned())
    }

    /// The type the integer literal variable `variable` is replaced by.
    fn integer_of(&self, variable: u32) -> Option<CheckedType> {
        self.integers.get(&variable).cloned().or_else(|| self.closed.as_ref()?.borrow().integers.get(&variable).cloned())
    }

    /// The empty substitution: every type is itself.
    pub fn new() -> Substitution {
        Substitution::default()
    }

    /// The substitution that gives the parameters of `signature` the `arguments`, in order; a
    /// parameter with no argument is left unbound.
    pub fn of(signature: &GenericSignature, arguments: &[GenericValue]) -> Substitution {
        let mut substitution = Substitution::new();
        for (parameter, argument) in signature.parameters().iter().zip(arguments) {
            substitution.bind(parameter.declaration, argument.clone());
        }
        substitution
    }

    /// Replaces `parameter` by `value`.
    pub fn bind(&mut self, parameter: DeclarationId, value: GenericValue) {
        self.values.insert(parameter, value);
    }

    /// Replaces the literal variable `variable` (§1.4.4), where it is a width, by `term`.
    pub fn bind_width(&mut self, variable: u32, term: ConstTerm) {
        self.widths.insert(variable, term);
    }

    /// Replaces the integer literal variable `variable` (§1.4.4), where it is the whole type `{integer}`, by `ty`.
    pub fn bind_integer(&mut self, variable: u32, ty: CheckedType) {
        self.integers.insert(variable, ty);
    }

    /// What `parameter` is replaced by.
    pub fn get(&self, parameter: DeclarationId) -> Option<&GenericValue> {
        self.values.get(&parameter)
    }

    /// Every parameter and what it is replaced by.
    pub fn entries(&self) -> impl Iterator<Item = (DeclarationId, &GenericValue)> {
        self.values.iter().map(|(parameter, value)| (*parameter, value))
    }

    /// The const parameters this replaces and the terms they are replaced by, in the definition that writes the substitution.
    pub fn const_terms(&self) -> Vec<(DeclarationId, ConstTerm)> {
        self.entries().filter_map(|(parameter, value)| match value {
            GenericValue::Const(term) => Some((parameter, term.clone())),
            _ => None,
        }).collect()
    }

    /// This substitution with what each parameter is replaced by settled by `widths`: its literal variables replaced
    /// (§1.4.4).
    pub fn settled_by(&self, widths: &Substitution) -> Substitution {
        Substitution { values: self.values.iter().map(|(parameter, value)| (*parameter, widths.apply_value(value))).collect(), widths: self.widths.clone(), integers: self.integers.clone(), closed: self.closed.clone() }
    }

    /// Whether nothing is replaced.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// `ty` with every bound parameter replaced, through every part of the type (a generic
    /// argument and an array length included).
    pub fn apply(&self, ty: &CheckedType) -> CheckedType {
        match ty {
            CheckedType::Param(parameter) => match self.get(*parameter) {
                Some(GenericValue::Type(replacement)) => replacement.clone(),
                _ => ty.clone(),
            },
            CheckedType::Fn(params, ret, capture) => CheckedType::Fn(params.iter().map(|p| self.apply(p)).collect(), Box::new(self.apply(ret)), capture.clone()),
            CheckedType::Tuple(items) => CheckedType::Tuple(items.iter().map(|item| self.apply(item)).collect()),
            CheckedType::Carrier { nature, value } => CheckedType::Carrier { nature: self.replaced_nature(*nature), value: Box::new(self.apply(value)) },
            CheckedType::Struct(nominal) => CheckedType::Struct(self.apply_nominal(nominal)),
            CheckedType::Enum(nominal) => CheckedType::Enum(self.apply_nominal(nominal)),
            CheckedType::Module(nominal) => CheckedType::Module(self.apply_nominal(nominal)),
            CheckedType::Array(element, length) => CheckedType::Array(Box::new(self.apply(element)), self.apply_length(length)),
            CheckedType::Range { element, iterable } => CheckedType::Range { element: Box::new(self.apply(element)), iterable: *iterable },
            CheckedType::Iterator { element, reversible } => CheckedType::Iterator { element: Box::new(self.apply(element)), reversible: *reversible },
            CheckedType::GenericInteger { signed, width } => match self.apply_term(width) {
                ConstTerm::Value(n @ 1..=4_294_967_295) if *signed => CheckedType::Integer(n as u32),
                ConstTerm::Value(n @ 1..=4_294_967_295) => CheckedType::UnsignedInteger(n as u32),
                replaced => CheckedType::GenericInteger { signed: *signed, width: replaced },
            },
            CheckedType::OpenInteger(variable) => self.integer_of(*variable).unwrap_or_else(|| ty.clone()),
            CheckedType::GenericFloat { width } => match self.apply_term(width) {
                ConstTerm::Value(n) => u32::try_from(n).ok().and_then(CheckedType::float).unwrap_or(CheckedType::GenericFloat { width: ConstTerm::Value(n) }),
                replaced => CheckedType::GenericFloat { width: replaced },
            },
            // the node of a nature parameter an enclosing generic passed on (`Tran::<W>` inside `Tgate<W>`) follows the parameter
            CheckedType::Node(nature) => CheckedType::Node(self.replaced_nature(*nature)),
            CheckedType::Record(record) => CheckedType::Record(self.apply_record(record)),
            CheckedType::F64 | CheckedType::F32 | CheckedType::F16 | CheckedType::F128 | CheckedType::Bool | CheckedType::Unit | CheckedType::AnyNode | CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) | CheckedType::Event | CheckedType::Str | CheckedType::Never => ty.clone(),
        }
    }

    /// The record type `record` with its fields' types replaced and, when the named variadic it forwards is given a record
    /// type, that record's fields appended after its own (§3.2.15): an instantiation's record has every field it writes.
    fn apply_record(&self, record: &RecordType) -> RecordType {
        let mut fields: Vec<RecordTypeField> = record.fields.iter().map(|field| RecordTypeField { name: field.name.clone(), value_type: self.apply(&field.value_type) }).collect();
        let forward = match record.forward.map(|parameter| (parameter, self.get(parameter))) {
            Some((_, Some(GenericValue::Type(CheckedType::Record(given))))) => {
                fields.extend(given.fields.iter().cloned());
                given.forward
            }
            Some((_, Some(GenericValue::Type(CheckedType::Param(outer))))) => Some(*outer),
            Some((parameter, _)) => Some(parameter),
            None => None,
        };
        RecordType { fields, forward }
    }

    /// The nature a carrier of the nature parameter `nature` is a carrier of once the parameter is replaced: the nature of the
    /// node or carrier it was given, or the parameter of an enclosing generic that stands for it.
    fn replaced_nature(&self, nature: DeclarationId) -> DeclarationId {
        match self.get(nature) {
            Some(GenericValue::Type(CheckedType::Node(given) | CheckedType::Carrier { nature: given, .. } | CheckedType::Param(given))) => *given,
            _ => nature,
        }
    }

    /// `value` with every bound parameter replaced.
    pub fn apply_value(&self, value: &GenericValue) -> GenericValue {
        match value {
            GenericValue::Type(ty) => GenericValue::Type(self.apply(ty)),
            GenericValue::Const(term) => GenericValue::Const(self.apply_term(term)),
            GenericValue::Function(_) | GenericValue::Closure(_) => value.clone(),
        }
    }

    /// The const argument `term` with a const parameter replaced by the const it is given.
    pub fn apply_term(&self, term: &ConstTerm) -> ConstTerm {
        match term {
            ConstTerm::Param(parameter) => match self.get(*parameter) {
                Some(GenericValue::Const(replacement)) => replacement.clone(),
                _ => term.clone(),
            },
            // `T::WIDTH` follows `T` to the parameter it is replaced by; a concrete type's width is read
            // where the instantiation is made (`CheckedType::levels`)
            ConstTerm::Width(parameter) => match self.get(*parameter) {
                Some(GenericValue::Type(CheckedType::Param(replacement))) => ConstTerm::Width(*replacement),
                _ => term.clone(),
            },
            ConstTerm::Inferred(variable) => self.width_of(*variable).unwrap_or_else(|| term.clone()),
            ConstTerm::Given(given) => ConstTerm::Given(Box::new(given.with_arguments(&|argument| self.apply_value(argument)))),
            ConstTerm::Placed(placed) => ConstTerm::Placed(Box::new(placed.with_term(self.apply_term(placed.term())))),
            ConstTerm::Value(_) | ConstTerm::Bool(_) | ConstTerm::Expression(_) => term.clone(),
        }
    }

    /// The const argument `term` with a const parameter replaced by the const it is given, and an expression over const
    /// parameters folded to its value once every parameter it reads is given a value (`{ M + 1 }` with `M = 2` is `3`, §3.8.5,
    /// §3.8.9); an expression that reads a parameter given no value stays symbolic.
    pub fn folded_term(&self, types: &Types<'_>, term: &ConstTerm) -> ConstTerm {
        match self.apply_term(term) {
            written @ (ConstTerm::Expression(_) | ConstTerm::Given(_)) => self.number_of(types, &written).map_or(written, ConstTerm::Value),
            replaced => replaced,
        }
    }

    /// The integer `term` is once the const parameters it reads have the numbers this gives them, `None` while one has none or
    /// when the term does not fold. An expression given its arguments is folded over what they are, not over what this gives
    /// the parameters of its item.
    fn number_of(&self, types: &Types<'_>, term: &ConstTerm) -> Option<i128> {
        let fold = |expression, values| types.fold_with(expression, values).and_then(|value| i128::try_from(value).ok());
        match term {
            ConstTerm::Value(number) => Some(*number),
            ConstTerm::Param(parameter) => self.fold_values().number(*parameter).and_then(|number| i128::try_from(number).ok()),
            ConstTerm::Expression(expression) => fold(*expression, self.fold_values()),
            ConstTerm::Given(given) => fold(given.expression(), given.values(&|argument| self.number_of(types, argument), &|ty| (ty.clone(), None))),
            // the body that places the module knows it
            ConstTerm::Placed(_) | ConstTerm::Bool(_) | ConstTerm::Width(_) | ConstTerm::Inferred(_) => None,
        }
    }

    /// The const term `term` of a generic item with each parameter its expression reads standing for itself
    /// ([`GivenExpression::standing`]), so that [`Substitution::apply`] replaces them; `None` for a term that reads no parameter
    /// this replaces.
    fn opened_term(&self, design: &Design, term: &ConstTerm) -> Option<ConstTerm> {
        match term {
            ConstTerm::Expression(expression) => GivenExpression::standing(design, *expression).filter(|given| given.is_changed_by(self)).map(|given| ConstTerm::Given(Box::new(given))),
            ConstTerm::Given(given) => Some(ConstTerm::Given(Box::new(given.with_arguments(&|argument| argument.replacing_terms(&|held| self.opened_term(design, held)))))),
            ConstTerm::Placed(placed) => self.opened_term(design, placed.term()).map(|opened| ConstTerm::Placed(Box::new(placed.with_term(opened)))),
            _ => None,
        }
    }

    /// The level count `T::WIDTH` is where this gives `T` a type with a layout (§2); `None` for any other term.
    fn counted_width(&self, types: &Types<'_>, term: &ConstTerm) -> Option<ConstTerm> {
        let ConstTerm::Width(parameter) = term else { return None };
        match self.get(*parameter)? {
            GenericValue::Type(given) if !given.has_param() => types.repr_levels(given).map(|levels| ConstTerm::Value(i128::from(levels))),
            _ => None,
        }
    }

    /// `ty` with every bound parameter replaced, and each const term it holds that is an expression over const parameters (the
    /// length of `[f64; N + 1]`, the argument of `Inner<{ N + 1 }>`) folded once every parameter it reads is given a value; one
    /// given a parameter of another item keeps the expression with what it is given ([`GivenExpression`]).
    pub fn instantiate(&self, types: &Types<'_>, ty: &CheckedType) -> CheckedType {
        let replaced = self.apply(&ty.replacing_terms(&|term| self.counted_width(types, term).or_else(|| self.opened_term(types.design, term))));
        // what is left to fold is written with its arguments: nothing this replaces is read a second time
        let settled = Substitution::new();
        replaced.reading_terms(&|term| match term {
            ConstTerm::Given(_) => settled.number_of(types, term),
            _ => None,
        })
    }

    /// `value` with every bound parameter replaced, a constant folded as [`Substitution::folded_term`] folds it.
    pub fn folded_value(&self, types: &Types<'_>, value: &GenericValue) -> GenericValue {
        match value {
            GenericValue::Const(term) => GenericValue::Const(self.folded_term(types, term)),
            other => self.apply_value(other),
        }
    }

    /// The const parameters given a non-negative integer and the type parameters, with what they are given: what an expression over
    /// them folds with.
    pub fn fold_values(&self) -> FoldValues {
        let mut values = FoldValues::default();
        for (parameter, value) in self.entries() {
            match value {
                GenericValue::Const(ConstTerm::Value(number)) => u128::try_from(*number).into_iter().for_each(|number| values.bind_number(parameter, number)),
                GenericValue::Type(given) => values.bind_type(parameter, given.clone(), None),
                _ => {}
            }
        }
        values
    }

    /// `length` with its const parameter replaced; a generic length that becomes a number is fixed.
    pub fn apply_length(&self, length: &Length) -> Length {
        match length {
            Length::Fixed(_) => length.clone(),
            Length::Generic(term) => match self.apply_term(term) {
                ConstTerm::Value(n) => u64::try_from(n).map_or_else(|_| length.clone(), Length::Fixed),
                replaced => Length::Generic(replaced),
            },
        }
    }

    /// The substitution that replaces first as `self` does and then as `outer` does: a parameter
    /// `self` gives a type that names an outer parameter ends as what `outer` gives that one.
    pub fn compose(&self, outer: &Substitution) -> Substitution {
        let mut composed = Substitution::new();
        for (parameter, value) in &self.values {
            composed.bind(*parameter, outer.apply_value(value));
        }
        for (parameter, value) in &outer.values {
            composed.values.entry(*parameter).or_insert_with(|| value.clone());
        }
        composed
    }

    /// The type and the arguments of a nominal type with every bound parameter replaced.
    fn apply_nominal(&self, nominal: &Nominal) -> Nominal {
        Nominal { declaration: nominal.declaration, arguments: nominal.arguments.iter().map(|argument| self.apply_value(argument)).collect() }
    }
}

impl GenericsSolver<'_, '_> {
    /// The type a written use of the generic struct or enum `decl` is (`Pair<f64>`, `Maybe<T>`):
    /// its list held to §3.8, the arguments counted (`E0187`), each lowered by the kind of its
    /// parameter, an omitted one taken from the default (§3.8.7). `None` when one is refused.
    pub(in crate::types) fn generic_nominal(&mut self, path: PathId, decl: DeclarationId, file: FileId, span: Span) -> Option<CheckedType> {
        let arguments = self.written_arguments(path, decl, file, span)?;
        // the declaration is typed over its own parameters once, for every use (fields, derives, E0186)
        let declared = if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Enum(_)) { self.expressions().enum_type(decl, file, span) } else { self.expressions().struct_type(decl, file, span) };
        declared?;
        let nominal = Nominal { declaration: decl, arguments };
        Some(if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Enum(_)) { CheckedType::Enum(nominal) } else { CheckedType::Struct(nominal) })
    }

    /// The type `G<2>` of a template of the generic module `decl` written at `path` (§8.4.3): its arguments, a left-out one its
    /// default, each satisfying its bounds. `None` after a diagnostic (`E0187` for the wrong number of arguments).
    pub(in crate::types) fn generic_module_type(&mut self, path: PathId, decl: DeclarationId, file: FileId, span: Span) -> Option<CheckedType> {
        let arguments = self.written_arguments(path, decl, file, span)?;
        Some(CheckedType::Module(Nominal { declaration: decl, arguments }))
    }

    /// The generic arguments of the generic item `decl` written at `path`, a left-out one its default, each satisfying its bounds
    /// (§3.8.7). `None` after a diagnostic (`E0187` for the wrong number of arguments).
    fn written_arguments(&mut self, path: PathId, decl: DeclarationId, file: FileId, span: Span) -> Option<Vec<GenericValue>> {
        let nodes = Self::angle_arguments_of(self.state.design.path_node(path).segments.last().and_then(|segment| segment.arguments.clone()));
        self.arguments_written(nodes, decl, file, span)
    }

    /// The arguments of an angle-bracketed list, none for a missing list or a parenthesized one.
    fn angle_arguments_of(written: Option<GenericArgumentsNode>) -> Vec<GenericArgumentNode> {
        match written {
            Some(GenericArgumentsNode::Angle { arguments: args, .. }) => args,
            _ => Vec::new(),
        }
    }

    /// The type a path's owner segment writes, `W::<3>` of `W::<3>::z()` (§3.7.8): the generic struct or enum `decl` with the
    /// arguments that segment gives, a left-out one its default. `None` after a diagnostic.
    pub(in crate::types) fn owner_nominal(&mut self, owner: &PathSegment, decl: DeclarationId, file: FileId, span: Span) -> Option<CheckedType> {
        let nodes = Self::angle_arguments_of(owner.arguments.clone());
        let arguments = self.arguments_written(nodes, decl, file, span)?;
        let declared = if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Enum(_)) { self.expressions().enum_type(decl, file, span) } else { self.expressions().struct_type(decl, file, span) };
        declared?;
        let nominal = Nominal { declaration: decl, arguments };
        Some(if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Enum(_)) { CheckedType::Enum(nominal) } else { CheckedType::Struct(nominal) })
    }

    /// The arguments `nodes` give the generic item `decl`, completed by its defaults and held to its bounds.
    fn arguments_written(&mut self, nodes: Vec<GenericArgumentNode>, decl: DeclarationId, file: FileId, span: Span) -> Option<Vec<GenericValue>> {
        let signature = self.generic_signature(decl);
        if !self.generic_argument_count(decl, nodes.len(), file, span) {
            return None;
        }
        let mut arguments: Vec<GenericValue> = Vec::new();
        let mut substitution = Substitution::new();
        for (index, parameter) in signature.parameters().iter().enumerate() {
            let value = match nodes.get(index) {
                Some(node) => self.generic_argument(parameter, node, file)?,
                None => self.default_argument(parameter, &substitution, file)?,
            };
            substitution.bind(parameter.declaration, value.clone());
            arguments.push(value);
        }
        self.arguments_satisfy_bounds(&signature, &arguments, (decl, &Substitution::new()), file, span)?;
        Some(arguments)
    }

    /// `ty`, an argument for a parameter with `bounds`, as the bounds judge it, by the one choice of a float width
    /// (`LiteralVariables::choose`): a width a `let` defaulted is `f64` (§1.4.2). For each trait bound the alternatives are its
    /// `impl`s: the one that takes `ty` settles the widths it fixes and leaves those it keeps generic open, and the bounds of
    /// its own parameters then choose the same way (`impl<T: Wd> Bx for T`); two that take it are `E0181` at the call naming
    /// them (§1.4.4), never the first or the default; none leaves the default `f64` for `E0187`.
    fn open_floats_for_bounds(&mut self, ty: &CheckedType, bounds: (&[GenericBound], &Substitution), parameter: &str, at: (FileId, Span)) -> CheckedType {
        self.bound_choice(ty, bounds, parameter, at).unwrap_or_else(|several| several)
    }

    /// `open_floats_for_bounds`, with `Err` after the `E0181` that two `impl`s taking `ty` are, holding the first.
    fn bound_choice(&mut self, ty: &CheckedType, (bounds, device): (&[GenericBound], &Substitution), parameter: &str, (file, span): (FileId, Span)) -> Result<CheckedType, CheckedType> {
        let mut ty = self.state.literals.read_for_choice(ty);
        for bound in bounds {
            let Some(readings) = self.state.literals.lookup_readings(&ty) else {
                self.bound_arguments_choice(&ty, bound, device, parameter, (file, span)).map_err(|()| ty.clone())?;
                continue;
            };
            let entries = BoundCheck::under(self, device.clone()).trait_impls(&readings, bound);
            if entries.is_empty() {
                // a type that derives the trait has it through its parts: the parts choose by the same bound (`Option<G<_>>`
                // with `PartialEq` written for `G<f32>` and `G<f64>` chooses as `G<_>` does)
                for part in self.derived_parts(&ty, bound) {
                    if self.state.literals.lookups(&part).is_some() {
                        self.bound_choice(&part, (std::slice::from_ref(bound), device), parameter, (file, span)).map_err(|_| ty.clone())?;
                    }
                }
                ty = self.state.literals.read_for_choice(&ty);
                continue;
            }
            let taking = LiteralVariables::weighed_by_type_when_untaken(self, std::slice::from_ref(&ty), |this| this.impls_taking(&ty, bound, device), |taking| !taking.is_empty());
            let chosen = (taking.len() == 1).then(|| (taking[0].0, taking[0].2.clone()));
            match self.state.literals.choose(&ty, taking.into_iter().map(|(_, own, _)| own).collect()) {
                WidthChoice::Chosen(read) => ty = read,
                WidthChoice::Untaken(read) => return Ok(read),
                WidthChoice::Several(several) => {
                    let message = format!("the bounds of `{parameter}` take a float literal whose width nothing fixes as each of {}: its type is ambiguous (§1.4.4)", WidthChoice::names(&several, self.state.design));
                    self.coded(file, "E0181", span, message, "more than one impl meets the bounds");
                    return Err(several[0].clone());
                }
            }
            if let Some((entry, arguments_of)) = chosen {
                self.open_floats_for_impl_bounds(entry, &arguments_of, (file, span)).map_err(|()| ty.clone())?;
                ty = self.state.literals.read_for_choice(&ty);
            }
        }
        Ok(self.state.literals.read_for_choice(&ty))
    }

    /// The `impl`s of `bound` that take `ty`, which holds an open literal, each with the self type it reads `ty` as and its
    /// parameters' values: the candidates of every reading of the literal (`LiteralVariables::lookup_readings`), each weighed.
    fn impls_taking(&mut self, ty: &CheckedType, bound: &GenericBound, device: &Substitution) -> Vec<(DeclarationId, CheckedType, Substitution)> {
        let Some(readings) = self.state.literals.lookup_readings(ty) else { return Vec::new() };
        let entries = BoundCheck::under(self, device.clone()).trait_impls(&readings, bound);
        entries.into_iter().filter_map(|entry| BoundCheck::new(self).impl_takes(entry, ty).map(|(own, arguments_of)| (entry, own, arguments_of))).collect()
    }

    /// The choice among the `impl`s of `bound` for `ty`, which holds no open literal, that the literals of the bound's arguments
    /// make (`T: Tk<N>` with `N` an unsuffixed literal argument, §1.4.2, §1.4.9): the one write of a choice, so the literal is the
    /// type of the `impl` that takes it; `E0181` naming them when two or more are left. `Err` after it.
    fn bound_arguments_choice(&mut self, ty: &CheckedType, bound: &GenericBound, device: &Substitution, parameter: &str, (file, span): (FileId, Span)) -> Result<(), ()> {
        let Some((asked, taking)) = BoundCheck::under(self, device.clone()).arguments_choice(ty, bound) else { return Ok(()) };
        let WidthChoice::Several(several) = self.state.literals.choose(&asked, taking) else { return Ok(()) };
        let design = self.state.design;
        let named: Vec<String> = several.iter().map(|own| match own {
            CheckedType::Tuple(items) => format!("`{}<{}>`", self.bound_name(bound), items.iter().map(|item| item.source_name(design)).collect::<Vec<_>>().join(", ")),
            other => format!("`{}`", other.source_name(design)),
        }).collect();
        let message = format!("the bound of `{parameter}` is met by `{}` through each of {}: the literal its arguments hold has no one type (§1.4.4)", ty.source_name(design), named.join(" and "));
        self.coded(file, "E0181", span, message, "more than one impl meets the bound");
        Err(())
    }

    /// The type arguments of `ty` when it is a struct or an enum that derives the trait `bound` names, the parts a derived impl
    /// reads the trait of (H.8); none for any other type or bound.
    fn derived_parts(&mut self, ty: &CheckedType, bound: &GenericBound) -> Vec<CheckedType> {
        let item = match bound {
            GenericBound::Library(item) => Some(*item),
            GenericBound::Trait { declaration, .. } => self.state.design.language_items().item(*declaration),
            _ => None,
        };
        let (Some(item), CheckedType::Struct(nominal) | CheckedType::Enum(nominal)) = (item, ty) else { return Vec::new() };
        if !self.expressions().derives(nominal.declaration, item) {
            return Vec::new();
        }
        nominal.arguments.iter().filter_map(|argument| match argument {
            GenericValue::Type(part) => Some(part.clone()),
            _ => None,
        }).collect()
    }

    /// The bounds of the parameters of the `impl` `entry` a choice took, each parameter's value learned from the type it
    /// took: a value that still holds an open float width chooses by them as every bound does (`open_floats_for_bounds`), so
    /// `impl<T: Wd> Bx for T` given a literal chooses among the `impl`s of `Wd`. `Err` after an `E0181` of theirs.
    pub(in crate::types) fn open_floats_for_impl_bounds(&mut self, entry: DeclarationId, arguments_of: &Substitution, (file, span): (FileId, Span)) -> Result<(), ()> {
        let signature = GenericSignature::of(self.state.design, entry);
        for own in signature.parameters() {
            let Some(GenericValue::Type(value)) = arguments_of.get(own.declaration) else { continue };
            if !own.bounds.is_empty() && self.state.literals.lookups(value).is_some() {
                self.bound_choice(value, (&own.bounds, arguments_of), &own.name, (file, span)).map_err(|_| ())?;
            }
        }
        Ok(())
    }

    /// Every argument satisfies every bound of its parameter (§3.8.7); one that does not is `E0187`
    /// naming the argument and the bound. A template parameter (`C: Fn(..)`, phase D) takes a template of a module whose ports fit
    /// (§8.4.5) or a generic parameter of the caller bounded by the same `Fn` (the caller's template, forwarded); any other argument
    /// of it is `P0001` naming it. The arguments a bound writes are read under `outer` (the `impl` around a method) and the
    /// arguments themselves (`B: Tr<A>`). `None` after a refusal.
    pub(in crate::types) fn arguments_satisfy_bounds(&mut self, signature: &GenericSignature, arguments: &[GenericValue], (item, outer): (DeclarationId, &Substitution), file: FileId, span: Span) -> Option<()> {
        let item_name = self.state.design.declaration_data(item).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let mut satisfied = true;
        let mut device = outer.clone();
        for (parameter, argument) in signature.parameters().iter().zip(arguments) {
            device.bind(parameter.declaration, argument.clone());
        }
        for (parameter, argument) in signature.parameters().iter().zip(arguments) {
            let GenericValue::Type(ty) = argument else { continue };
            let ty = &self.open_floats_for_bounds(ty, (&parameter.bounds, &device), &parameter.name, (file, span));
            for bound in &parameter.bounds {
                if let (GenericBound::Callable { inputs, .. }, CheckedType::Module(module)) = (bound, ty) {
                    // §8.4.5: a template of a module whose ports have the types of `P`
                    satisfied &= self.module_fits_callable(module, &parameter.name, inputs, &device, file, span);
                } else if !BoundCheck::under(self, device.clone()).satisfies(ty, bound) {
                    let message = format!("`{}` does not satisfy the bound `{}` of `{}` in `{item_name}` (§3.8.7)", ty.source_name(self.state.design), self.bound_name(bound), parameter.name);
                    self.coded(file, "E0187", span, message, "an argument that does not satisfy its bound");
                    satisfied = false;
                }
            }
        }
        satisfied.then_some(())
    }

    /// The argument `node` for `parameter`: a type for a type or nature parameter, a const for a
    /// const parameter, which a lone name may also spell (`Delay<u8, N>`, §3.8.5).
    pub(in crate::types) fn generic_argument(&mut self, parameter: &GenericParameter, node: &GenericArgumentNode, file: FileId) -> Option<GenericValue> {
        match (&parameter.kind, node) {
            // a single name of a const parameter or a `const` item is a constant, never a type (§3.8.5)
            (ParameterKind::Type | ParameterKind::Nature, GenericArgumentNode::Type(ty)) if let Some(named) = GenericSignature::constant_named_by(self.state.design, *ty) => {
                let constant = self.state.design.declaration_data(named).name.as_ref().map_or_else(String::new, |name| name.text.clone());
                let at = self.state.design.type_node(*ty).span;
                self.coded(file, "E0187", at, format!("`{}` takes a type here, found the constant `{constant}` (§3.8.5)", parameter.name), "a type");
                None
            }
            (ParameterKind::Type | ParameterKind::Nature, GenericArgumentNode::Type(ty)) => self.expressions().lower_type(*ty).map(GenericValue::Type),
            (ParameterKind::Const(_), GenericArgumentNode::Const(expr)) => self.const_term(*expr, file).map(GenericValue::Const),
            (ParameterKind::Const(_), GenericArgumentNode::Type(ty)) => match self.constant_term_named_by(*ty) {
                Some(named) => Some(GenericValue::Const(named)),
                None => {
                    self.checker.coded(file, "E0187", self.checker.state.design.type_node(*ty).span, format!("`{}` takes a constant here, found a type (§3.8.5)", parameter.name), "a constant");
                    None
                }
            },
            (ParameterKind::Type | ParameterKind::Nature, GenericArgumentNode::Const(expr)) => {
                let at = self.state.design.expression_node(*expr).span;
                self.coded(file, "E0187", at, format!("`{}` takes a type here, found a constant (§3.8.5)", parameter.name), "a type");
                None
            }
        }
    }

    /// The argument an omitted `parameter` takes from its default, with the earlier parameters
    /// already replaced (`struct Pair<T, U = T>`); a parameter with no default is not omitted
    /// here, the count was checked.
    pub(in crate::types) fn default_argument(&mut self, parameter: &GenericParameter, earlier: &Substitution, file: FileId) -> Option<GenericValue> {
        match parameter.default.as_ref()? {
            ParameterDefault::Type(ty) => {
                let lowered = self.expressions().lower_type(*ty)?;
                Some(GenericValue::Type(earlier.apply(&lowered)))
            }
            ParameterDefault::Const(expr) => {
                self.const_term(*expr, file).map(|term| GenericValue::Const(earlier.apply_term(&term)))
            }
        }
    }

    /// The default type of the type parameter `parameter` (`no_waveform` for `W = no_waveform`), `None` when it has none or the
    /// default does not lower (reported where it is written).
    pub(in crate::types) fn type_default_of(&mut self, parameter: DeclarationId) -> Option<CheckedType> {
        let DeclarationKind::GenericParam(crate::pom::GenericParamData::Type { default: Some(default), .. }) = &self.state.design.declaration_data(parameter).kind else { return None };
        let default = *default;
        self.expressions().lower_type_quietly(default)
    }

    /// The constant a type node that is a single name spells (§3.8.5): a const parameter is itself (`N` in `Delay<u8, N>`), a
    /// `const` item its value, folded where the checker folds it. `None` for a name of anything else.
    pub(in crate::types) fn constant_term_named_by(&mut self, ty: BodyTypeId) -> Option<ConstTerm> {
        let named = GenericSignature::constant_named_by(self.state.design, ty)?;
        let data = self.state.design.declaration_data(named);
        match &data.kind {
            DeclarationKind::Const(item) => {
                let (value, file) = (item.value?, data.file);
                self.const_term(value, file)
            }
            _ => Some(ConstTerm::Param(named)),
        }
    }

    /// The const parameter a type node spells: `N` in `Delay<u8, N>` reads as a type name.
    pub(in crate::types) fn const_parameter_named_by(&self, ty: BodyTypeId) -> Option<DeclarationId> {
        let BodyTypeKind::Path(path) = &self.state.design.type_node(ty).kind else { return None };
        match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
            Some(PomResolution::Declaration(decl)) if self.is_const_parameter(decl) => Some(decl),
            _ => None,
        }
    }

    /// Whether `decl` is a const generic parameter.
    fn is_const_parameter(&self, decl: DeclarationId) -> bool {
        matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::GenericParam(crate::pom::GenericParamData::Const { .. }))
    }

    /// A const generic argument as the checker knows it (§3.8.5): an integer or `bool` literal, a
    /// literal with `-`, the name of a const parameter, or an expression over const parameters
    /// (`{ N + 1 }`) which the elaborator folds per instantiation; a constant expression with no
    /// parameter is folded now. Anything else is `E0188`.
    pub(in crate::types) fn const_term(&mut self, expr: BodyExpressionId, file: FileId) -> Option<ConstTerm> {
        self.state.positions.note(expr, 1, "a const generic argument");
        self.const_term_refused_with(expr, file, ConstPosition::ConstArgument)
    }

    /// The width of a number type as the checker knows it, folded as a const generic argument is; what it does not fold is
    /// refused with the code of its row of the position table, row 2, `E0103` (Appendix B.2.1 row 2). The position is noted
    /// by the caller.
    pub(in crate::types) fn width_term(&mut self, expr: BodyExpressionId, file: FileId) -> Option<ConstTerm> {
        self.const_term_refused_with(expr, file, ConstPosition::Width)
    }

    /// The fold of `const_term` at the const `position`, refusing with the code of its row what it does not fold.
    fn const_term_refused_with(&mut self, expr: BodyExpressionId, file: FileId, position: ConstPosition) -> Option<ConstTerm> {
        let node = self.state.design.expression_node(expr).clone();
        match &node.kind {
            BodyExpressionKind::Literal(lit) => match &lit.kind {
                LiteralKind::Bool(value) => return Some(ConstTerm::Bool(*value)),
                LiteralKind::Integer(_) => {
                    if let Some(value) = WrittenNumber::of(self.state.design, expr) {
                        return i128::try_from(value).ok().map(ConstTerm::Value);
                    }
                }
                _ => {}
            },
            BodyExpressionKind::Unary { op: SyntaxUnaryOperator::Neg, expression: inner } => {
                if let Some(ConstTerm::Value(value)) = self.const_term_refused_with(*inner, file, position) {
                    return Some(ConstTerm::Value(-value));
                }
            }
            BodyExpressionKind::Parenthesized(inner) => return self.const_term_refused_with(*inner, file, position),
            // `{ N + 1 }`: a block of one expression is that expression (§3.8.5)
            BodyExpressionKind::Block(block) if let [only] = block.statements.as_slice() && let BodyStatementKind::Expression { expression: inner, semi: false } = &self.state.design.statement_node(*only).kind => return self.const_term_refused_with(*inner, file, position),
            BodyExpressionKind::Path(_) => {
                if let Some(parameter) = self.generic_parameter_of(expr) {
                    return Some(ConstTerm::Param(parameter));
                }
                if self.reads_an_open_constant(expr) {
                    return self.deferred_term(expr, file);
                }
            }
            _ if self.mentions_generic_parameter(expr) => return self.deferred_term(expr, file),
            _ => {}
        }
        // `{ count }` over a param of the module: the elaborator folds it per body variant, which makes the param structural
        if self.reads_module_param(expr) {
            self.expressions().type_deferred(file, expr);
            return Some(ConstTerm::Expression(self.canonical_length(expr)));
        }
        // a constant is typed and evaluated in demand order (P3.2)
        match self.expressions().evaluated_integer(file, expr, position) {
            EvaluatedInteger::Value(value) => return i128::try_from(value).ok().map(ConstTerm::Value),
            EvaluatedInteger::Reported => return None,
            // a negative width was folded: the caller says a width is `>= 1`, not that the checker cannot fold it
            EvaluatedInteger::Negative(value) if matches!(position, ConstPosition::Width) => return Some(ConstTerm::Value(value)),
            EvaluatedInteger::NotOne | EvaluatedInteger::Beyond | EvaluatedInteger::Negative(_) => {}
        }
        let what = self.expressions().expression_name(expr);
        if let Some(code) = position.row().code() {
            let message = match position {
                ConstPosition::Width => format!("the width of a number type must be a constant the checker folds, and {what} is not (Appendix B.2.1 row 2)"),
                _ => format!("a generic argument that is a constant must be one the checker folds, and {what} is not (§3.8.5)"),
            };
            self.coded(file, code, node.span, message, "not a constant");
        }
        None
    }

    /// The const expression `expr` over generic parameters, typed and kept for the instantiation to fold.
    fn deferred_term(&mut self, expr: BodyExpressionId, file: FileId) -> Option<ConstTerm> {
        self.expressions().type_deferred(file, expr);
        Some(ConstTerm::Expression(self.canonical_length(expr)))
    }

    /// Whether the const expression `expr` is a constant read through a type the item leaves open (`T::COUNT`, `Self::COUNT`,
    /// §3.7.1).
    pub(in crate::types) fn reads_an_open_constant(&self, expr: BodyExpressionId) -> bool {
        AssociatedConstants::of(self.state.design).owner(expr).is_some()
    }

    /// The generic parameter the const expression `expr` is the bare name of, if it is one.
    pub(in crate::types) fn generic_parameter_of(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(decl)) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::GenericParam(_)) => Some(decl),
                _ => None,
            },
            BodyExpressionKind::Parenthesized(inner) => self.generic_parameter_of(*inner),
            _ => None,
        }
    }

    /// The type parameter `T` the const expression `expr` is `T::WIDTH` of (§2), if it is.
    pub(in crate::types) fn width_parameter_of(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind else { return None };
        let [owner, member] = self.state.design.path_node(*path).segments.as_slice() else { return None };
        let PomResolution::Declaration(parameter) = owner.resolution else { return None };
        (self.state.design.language_items().names(member.resolution, crate::pom::LanguageItem::ReprWidth) && matches!(self.state.design.declaration_data(parameter).kind, DeclarationKind::GenericParam(GenericParamData::Type { .. }) | DeclarationKind::Trait(_))).then_some(parameter)
    }

    /// Whether the const expression `expr` names a generic parameter anywhere in it, or a constant of an open type.
    pub(in crate::types) fn mentions_generic_parameter(&self, expr: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Path(_) => self.generic_parameter_of(expr).is_some() || self.width_parameter_of(expr).is_some() || self.reads_an_open_constant(expr),
            BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Unary { expression: inner, .. } | BodyExpressionKind::Cast { expression: inner, .. } => self.mentions_generic_parameter(*inner),
            BodyExpressionKind::Binary { left: lhs, right: rhs, .. } => self.mentions_generic_parameter(*lhs) || self.mentions_generic_parameter(*rhs),
            BodyExpressionKind::Call { callee, arguments, .. } => self.turbofish_mentions_generic_parameter(*callee) || arguments.iter().any(|argument| self.mentions_generic_parameter(argument.value)),
            BodyExpressionKind::MethodCall { receiver, arguments, .. } => self.mentions_generic_parameter(*receiver) || arguments.iter().any(|argument| self.mentions_generic_parameter(argument.value)),
            BodyExpressionKind::Block(block) => block.statements.iter().any(|stmt| match &self.state.design.statement_node(*stmt).kind {
                BodyStatementKind::Expression { expression: expr, .. } => self.mentions_generic_parameter(*expr),
                _ => false,
            }),
            _ => false,
        }
    }

    /// Whether an argument written after the name of the called path `callee` (`f::<{N}>`, `f::<N>`) names a generic parameter.
    fn turbofish_mentions_generic_parameter(&self, callee: BodyExpressionId) -> bool {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(callee).kind else { return false };
        let segment = self.state.design.path_node(*path).segments.last();
        GenericsSolver::angle_arguments(segment.and_then(|segment| segment.arguments.clone())).iter().any(|argument| match argument {
            GenericArgumentNode::Const(expr) => self.mentions_generic_parameter(*expr),
            GenericArgumentNode::Type(ty) => self.const_parameter_named_by(*ty).is_some(),
        })
    }

    /// Whether the const expression `expr` reads a param of a module anywhere in it (`[Bit; n]`, `[Bit; n + 1]`): an
    /// array length the elaborator folds per body variant, which makes the param structural (§8.1.2).
    pub(in crate::types) fn reads_module_param(&self, expr: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Path(path) => matches!(
                self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution),
                Some(PomResolution::Declaration(decl)) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Param(_))
            ),
            BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Unary { expression: inner, .. } | BodyExpressionKind::Cast { expression: inner, .. } => self.reads_module_param(*inner),
            BodyExpressionKind::Binary { left: lhs, right: rhs, .. } => self.reads_module_param(*lhs) || self.reads_module_param(*rhs),
            _ => false,
        }
    }
}
