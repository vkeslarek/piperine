//! The generic parameter list of an item as data (part I §3.8): each parameter's
//! kind, its bounds and its default, read from the POM, and the rules of a list the checker holds
//! it to: defaults come last (§3.8.4), a const parameter is an integer or a `bool` (§3.8.3), a
//! bound names a trait (§3.8.6, `E0161`), and a use writes as many arguments as the list takes
//! (§3.8.7, `E0187`).

use std::collections::BTreeSet;

use crate::msl::Span;
use crate::msl::ast::LiteralKind;
use crate::msl::lexer::NumberLiteral;
use crate::pom::{DeclarationId, NumberFamily, PrimitiveType, DeclarationKind, Design, BodyExpressionId, BodyExpressionKind, BodyTypeKind, FileId, GenericArgumentNode, GenericArgumentsNode, GenericParamData, LanguageItem, PathId, PomResolution, BodyTypeId};
use crate::types::{ConstTerm, GenericValue};
use crate::types::traits::derives::DerivedTrait;

use super::GenericsSolver;
use super::bounds::BoundCheck;

/// What a generic parameter stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParameterKind {
    /// A value type (§3.8.2).
    Type,
    /// A nature: a type parameter bound by `Nature` (§3.8.2, §4 rule 11).
    Nature,
    /// A constant of the integer type or of `bool` that `ConstType` names (§3.8.3).
    Const(ConstType),
}

/// The type of a const parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstType {
    /// An integer type, by its canonical spelling (`u32`, `i8`; `usize` is `u64` and `isize` is `i64`).
    Integer(String),
    /// `bool`.
    Bool,
}

impl ConstType {
    /// The name of the type.
    fn name(&self) -> &str {
        match self {
            ConstType::Integer(name) => name,
            ConstType::Bool => "bool",
        }
    }

    /// Whether the type is `bool`, an integer type otherwise.
    pub(super) fn is_bool(&self) -> bool {
        *self == ConstType::Bool
    }

    /// Whether the type written is one no const parameter has: its declaration is refused (`E0187`), and no argument is judged by it.
    pub(super) fn is_refused(&self) -> bool {
        self.name().is_empty()
    }

    /// Whether the integer type holds `value`; no value of a `bool` is an integer.
    fn holds(&self, value: i128) -> bool {
        let ConstType::Integer(name) = self else { return false };
        let Ok(width) = name[1..].parse::<u32>() else { return false };
        let magnitude = value.unsigned_abs();
        match name.starts_with('u') {
            true => value >= 0 && (width >= 128 || magnitude >> width == 0),
            false if width >= 128 => true,
            false => (if value < 0 { magnitude - 1 } else { magnitude }) >> (width - 1) == 0,
        }
    }

    /// What the const argument `term` is that a parameter of the type does not take (§3.8.3): a value of the other kind, or an integer the
    /// type does not hold. `None` for one it takes, and for one whose value is not known.
    fn refusal_of(&self, term: &ConstTerm) -> Option<String> {
        match term {
            _ if self.is_refused() => None,
            ConstTerm::Bool(_) if !self.is_bool() => Some("a `bool`".to_string()),
            ConstTerm::Value(_) if self.is_bool() => Some("an integer".to_string()),
            ConstTerm::Value(value) if !self.holds(*value) => Some(format!("{value}, which the type does not hold")),
            _ => None,
        }
    }
}

/// One bound of a type parameter (§3.8.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenericBound {
    /// A trait of the design, with the arguments it is written with (`Convert<f64>`, `A<2, u8>`), as written.
    Trait {
        /// The trait.
        declaration: DeclarationId,
        /// The generic arguments written after its name, types and constants, in the order of the trait's parameters
        /// (§3.8.5).
        arguments: Vec<GenericArgumentNode>,
    },
    /// A trait of Appendix H.8, by its language item (`PartialEq`, `Default`): the core gives it to the built-in types,
    /// a derive or an `impl` to a struct or an enum.
    Library(LanguageItem),
    /// `Repr` (§2).
    Repr,
    /// `Nature` (§4).
    Nature,
    /// `Resolve<X>` or `Resolve<X, V>` (§4 rule 8): the nature the parameter stands for has an `impl Resolve` that takes
    /// drives of `X` and combines them into `V` (`V = X` when written once). A nature parameter with it is a resolved
    /// discrete carrier in the generic body (§22.3).
    Resolve {
        /// The generic arguments written after `Resolve`, as written.
        arguments: Vec<BodyTypeId>,
    },
    /// `Fn(A, B) -> R`: the inputs and the output as written, lowered where a callable is checked.
    Callable {
        /// The argument types.
        inputs: Vec<BodyTypeId>,
        /// The result type; `None` for a callable that returns `()`.
        output: Option<BodyTypeId>,
    },
}

/// The default of a parameter, as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParameterDefault {
    /// `T = bool`.
    Type(BodyTypeId),
    /// `const N: u32 = 4`: a literal or a block.
    Const(BodyExpressionId),
}

/// One parameter of a generic list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericParameter {
    /// The declaration of the parameter, which a `CheckedType::Param` names.
    pub declaration: DeclarationId,
    /// The name as written.
    pub name: String,
    /// What the parameter stands for.
    pub kind: ParameterKind,
    /// The bounds of a type parameter; empty for a const parameter.
    pub bounds: Vec<GenericBound>,
    /// The default, when the parameter has one.
    pub default: Option<ParameterDefault>,
}

/// The generic parameter list of one item, in source order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GenericSignature {
    parameters: Vec<GenericParameter>,
}

impl GenericSignature {
    /// The list of `item` as written; empty for an item with no `<..>`. Reads the POM only: the
    /// rules of the list are held by [`GenericsSolver::generic_signature`].
    pub fn of(design: &Design, item: DeclarationId) -> GenericSignature {
        let parameters = design
            .declaration_data(item)
            .children
            .iter()
            .filter_map(|child| {
                let data = design.declaration_data(*child);
                let DeclarationKind::GenericParam(parameter) = &data.kind else { return None };
                let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
                Some(match parameter {
                    GenericParamData::Type { bounds, default } => {
                        let bounds = Self::written_bounds(design, bounds);
                        let kind = if bounds.contains(&GenericBound::Nature) { ParameterKind::Nature } else { ParameterKind::Type };
                        GenericParameter { declaration: *child, name, kind, bounds, default: default.map(ParameterDefault::Type) }
                    }
                    GenericParamData::Const { value_type: ty, default } => {
                        let kind = Self::const_type(design, *ty).map_or(ParameterKind::Const(ConstType::Integer(String::new())), ParameterKind::Const);
                        GenericParameter { declaration: *child, name, kind, bounds: Vec::new(), default: default.map(ParameterDefault::Const) }
                    }
                })
            })
            .collect();
        GenericSignature { parameters }
    }

    /// The parameters of this list, then those of `later`: what a call of a function with a list of its own, written in a generic
    /// `impl`, finds (§3.8.5).
    pub(in crate::types) fn followed_by(&self, later: &GenericSignature) -> GenericSignature {
        GenericSignature { parameters: self.parameters.iter().chain(&later.parameters).cloned().collect() }
    }

    /// The one parameter `Self` of the trait `trait_declaration`, which a `CheckedType::Param` of the trait names inside it: what
    /// a call of a function the trait declares with no `self` learns from the type its result is expected to have (§1.4.4).
    pub fn trait_self(design: &Design, trait_declaration: DeclarationId) -> GenericSignature {
        let name = design.declaration_data(trait_declaration).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        GenericSignature { parameters: vec![GenericParameter { declaration: trait_declaration, name, kind: ParameterKind::Type, bounds: Vec::new(), default: None }] }
    }

    /// Whether `param`, a generic parameter declaration, is bound by `Nature`: a type that names it is a node of the
    /// nature a use gives.
    pub fn is_nature_parameter(design: &Design, param: DeclarationId) -> bool {
        let Some(owner) = design.declaration_data(param).parent else { return false };
        Self::of(design, owner).parameters().iter().any(|parameter| parameter.declaration == param && parameter.kind == ParameterKind::Nature)
    }

    /// The `Resolve` bound of the nature parameter `param`, when it has one: the arguments it is written with.
    pub fn resolve_bound(design: &Design, param: DeclarationId) -> Option<Vec<BodyTypeId>> {
        let DeclarationKind::GenericParam(GenericParamData::Type { bounds, .. }) = &design.declaration_data(param).kind else { return None };
        bounds.iter().find_map(|path| match Self::bound(design, *path) {
            Some(GenericBound::Resolve { arguments }) => Some(arguments),
            _ => None,
        })
    }

    /// The value type `V` of the `Discrete<V>` bound of the nature parameter `param` (`W: Discrete<u8>`), as written; `None`
    /// when no bound of it is `Discrete`. A carrier of such a parameter holds a `V` (§4 rule 11).
    pub fn discrete_bound(design: &Design, param: DeclarationId) -> Option<BodyTypeId> {
        let DeclarationKind::GenericParam(GenericParamData::Type { bounds, .. }) = &design.declaration_data(param).kind else { return None };
        let discrete = design.language_items().declaration(LanguageItem::DiscreteCapability)?;
        bounds.iter().find_map(|path| match Self::bound(design, *path) {
            Some(GenericBound::Trait { declaration, arguments }) if declaration == discrete => match arguments.first() {
                Some(GenericArgumentNode::Type(value)) => Some(*value),
                _ => None,
            },
            _ => None,
        })
    }

    /// The list with the bounds by the trait `bound` taken from the parameters `parameters`.
    pub(in crate::types) fn without_bound(&self, parameters: &BTreeSet<DeclarationId>, bound: DeclarationId) -> GenericSignature {
        let mut signature = self.clone();
        for parameter in signature.parameters.iter_mut().filter(|parameter| parameters.contains(&parameter.declaration)) {
            parameter.bounds.retain(|written| !matches!(written, GenericBound::Trait { declaration, .. } if *declaration == bound));
        }
        signature
    }

    /// The parameters, in source order.
    pub fn parameters(&self) -> &[GenericParameter] {
        &self.parameters
    }

    /// How many arguments a use must write at least: the parameters without a default.
    pub fn required(&self) -> usize {
        self.parameters.iter().filter(|parameter| parameter.default.is_none()).count()
    }

    /// Whether the type parameter `param` carries an `Fn(..)` bound: its values are callable, a module's template (§8.4.5).
    pub fn is_callable(design: &Design, param: DeclarationId) -> bool {
        let DeclarationKind::GenericParam(GenericParamData::Type { bounds, .. }) = &design.declaration_data(param).kind else { return false };
        bounds.iter().any(|path| matches!(Self::bound(design, *path), Some(GenericBound::Callable { .. })))
    }

    /// The bounds the paths `paths` name, in order, and `Nature` after them when one names a trait that has it among its
    /// supertraits (`N: Continuous` stands for a nature, §3.7.3, §4).
    pub(in crate::types) fn written_bounds(design: &Design, paths: &[PathId]) -> Vec<GenericBound> {
        let mut bounds: Vec<GenericBound> = paths.iter().filter_map(|path| Self::bound(design, *path)).collect();
        if !bounds.contains(&GenericBound::Nature) && paths.iter().any(|path| design.bound_gives_nature(*path)) {
            bounds.push(GenericBound::Nature);
        }
        bounds
    }

    /// The bound a path names, `None` for a name that is no trait (`GenericsSolver::generic_signature`
    /// reports it). A library trait of `std` whose implementations the core gives (`Repr`, `Resolve`, the traits of
    /// H.8) is the bound of its language item; any other trait, the operator traits among them, is a trait bound.
    pub(in crate::types) fn bound(design: &Design, path: PathId) -> Option<GenericBound> {
        let segment = design.path_node(path).segments.last()?;
        let all = || match &segment.arguments {
            Some(GenericArgumentsNode::Angle { arguments: args, .. }) => args.clone(),
            _ => Vec::new(),
        };
        let written = || all().into_iter().filter_map(|arg| if let GenericArgumentNode::Type(ty) = arg { Some(ty) } else { None }).collect();
        match segment.resolution {
            PomResolution::Declaration(decl) if matches!(design.declaration_data(decl).kind, DeclarationKind::Trait(_)) => match design.language_items().item(decl) {
                Some(LanguageItem::NatureBound) => Some(GenericBound::Nature),
                Some(LanguageItem::FnBound) => match &segment.arguments {
                    Some(GenericArgumentsNode::Parenthesized { inputs, output, .. }) => Some(GenericBound::Callable { inputs: inputs.clone(), output: *output }),
                    _ => Some(GenericBound::Callable { inputs: Vec::new(), output: None }),
                },
                Some(LanguageItem::Repr) => Some(GenericBound::Repr),
                Some(LanguageItem::Resolve) => Some(GenericBound::Resolve { arguments: written() }),
                // a trait of H.8 written bare is the core's (`T: PartialEq`); with arguments (`T: PartialEq<f64>`) it is read
                // as any trait is, its arguments picking the impl
                Some(item) if DerivedTrait::of_item(item).is_some() && all().is_empty() => Some(GenericBound::Library(item)),
                _ => Some(GenericBound::Trait { declaration: decl, arguments: all() }),
            },
            _ => None,
        }
    }

    /// The type of a const parameter, `None` when it is neither an integer type nor `bool`. A width written as an argument
    /// (`UInt<8>`) is a number of 1 to 128, as the widths of the names (`u8`) are, or a `const` of one.
    fn const_type(design: &Design, ty: BodyTypeId) -> Option<ConstType> {
        let (family, width) = match design.language_items().primitive(design.type_resolution(ty))? {
            PrimitiveType::Bool => return Some(ConstType::Bool),
            PrimitiveType::Number { family, width: Some(width) } => (family, u128::from(width)),
            PrimitiveType::Number { family, width: None } => (family, Self::written_width(design, ty)?),
            _ => return None,
        };
        let letter = match family {
            NumberFamily::Unsigned => 'u',
            NumberFamily::Signed => 'i',
            NumberFamily::Float => return None,
        };
        (1..=128).contains(&width).then(|| ConstType::Integer(format!("{letter}{width}")))
    }

    /// The width the one argument of the number type `ty` writes: an integer literal, or the `const` whose value is one.
    fn written_width(design: &Design, ty: BodyTypeId) -> Option<u128> {
        let BodyTypeKind::Path(path) = design.type_node(ty).kind else { return None };
        let Some(GenericArgumentsNode::Angle { arguments, .. }) = &design.path_node(path).segments.last()?.arguments else { return None };
        let [argument] = arguments.as_slice() else { return None };
        let written = design.same_value(design.constant_argument(argument)?);
        let value = match design.resolution_named_by(written) {
            PomResolution::Declaration(named) => match &design.declaration_data(named).kind {
                DeclarationKind::Const(constant) => design.same_value(constant.value?),
                _ => return None,
            },
            _ => written,
        };
        match &design.expression_node(value).kind {
            BodyExpressionKind::Literal(literal) => match &literal.kind {
                LiteralKind::Integer(text) => NumberLiteral::new(text).integer_value(),
                _ => None,
            },
            _ => None,
        }
    }
}

impl GenericParameter {
    /// The message of a const argument of the parameter that is `found`, which its type does not take (§3.8.3).
    pub(super) fn mistyped(&self, found: &str) -> String {
        let wanted = if let ParameterKind::Const(wanted) = &self.kind { wanted.name() } else { "type" };
        format!("mismatched types: the const parameter `{}` is a `{wanted}`, and its argument is {found} (§3.8.3)", self.name)
    }

    /// The message of `value` as an argument of the parameter, when it is a constant its type does not take.
    pub(super) fn refused_constant(&self, value: &GenericValue) -> Option<String> {
        let (ParameterKind::Const(wanted), GenericValue::Const(term)) = (&self.kind, value) else { return None };
        wanted.refusal_of(term).map(|found| self.mistyped(&found))
    }
}

impl GenericSignature {
    /// The first of `arguments`, in the order of the parameters, that is a constant the type of its parameter does not take: its place and
    /// the message (`E0180`). What a check cannot tell of an argument only elaboration knows is told here.
    pub fn refused_constant(&self, arguments: &[GenericValue]) -> Option<(usize, String)> {
        self.parameters.iter().zip(arguments).enumerate().find_map(|(index, (parameter, value))| Some((index, parameter.refused_constant(value)?)))
    }
}

impl GenericsSolver<'_, '_> {
    /// The generic parameter list of `item`, held to the rules of §3.8: a parameter with a default
    /// is never followed by one without (§3.8.4), a const parameter is an integer or a `bool`
    /// (§3.8.3), and a bound names a trait (§3.8.6, `E0161`); a list that breaks one is `E0187`. A list that repeats a name
    /// is `E0162` at the second.
    pub(in crate::types) fn generic_signature(&mut self, item: DeclarationId) -> GenericSignature {
        let signature = GenericSignature::of(self.state.design, item);
        let mut defaulted: Option<&GenericParameter> = None;
        self.repeated_names(&signature);
        for parameter in &signature.parameters {
            let data = self.state.design.declaration_data(parameter.declaration);
            let (file, span) = (data.file, data.span);
            match (&defaulted, &parameter.default) {
                (Some(earlier), None) => {
                    let message = format!("the generic parameter `{}` has no default but follows `{}`, which has one (§3.8.4)", parameter.name, earlier.name);
                    self.coded(file, "E0187", span, message, "a parameter without a default after one with");
                }
                (None, Some(_)) => defaulted = Some(parameter),
                _ => {}
            }
            self.parameter_rules(parameter, file);
        }
        signature
    }

    /// `E0162` at each parameter of the list of `item` that repeats the name of an earlier one (§3.8.1: one name per list), for
    /// every kind of item that has a list: a function, a module, a struct, an enum, a trait and an `impl`.
    pub(in crate::types) fn generic_names_are_distinct(&mut self, item: DeclarationId) {
        let signature = GenericSignature::of(self.state.design, item);
        self.repeated_names(&signature);
    }

    /// `E0162` at each parameter of `signature` that repeats the name of an earlier one.
    fn repeated_names(&mut self, signature: &GenericSignature) {
        for (position, parameter) in signature.parameters.iter().enumerate() {
            let Some(first) = signature.parameters[..position].iter().find(|earlier| earlier.name == parameter.name) else { continue };
            let (data, earlier) = (self.state.design.declaration_data(parameter.declaration), self.state.design.declaration_data(first.declaration));
            let (file, span, first_span) = (data.file, data.span, earlier.span);
            let diagnostic = crate::msl::Diagnostic::new("E0162", format!("the generic parameter `{}` is declared twice in one list", parameter.name), span, "defined again here").with_label(first_span, "first defined here");
            self.report(file, diagnostic);
        }
    }

    /// The per-parameter rules: a const parameter's type (§3.8.3) and the names of the bounds.
    fn parameter_rules(&mut self, parameter: &GenericParameter, file: FileId) {
        let DeclarationKind::GenericParam(written) = &self.state.design.declaration_data(parameter.declaration).kind else { return };
        match written.clone() {
            GenericParamData::Const { value_type: ty, .. } => {
                if GenericSignature::const_type(self.state.design, ty).is_none() {
                    let type_span = self.state.design.type_node(ty).span;
                    let message = format!("the const parameter `{}` has a type that is neither an integer nor `bool` (§3.8.3)", parameter.name);
                    self.coded(file, "E0187", type_span, message, "an integer type or `bool`");
                }
            }
            GenericParamData::Type { bounds, default } => {
                if default.is_some() {
                    self.default_satisfies_bounds(parameter, file);
                }
                for path in bounds {
                    match GenericSignature::bound(self.state.design, path) {
                        Some(GenericBound::Resolve { arguments }) => self.resolve_bound_rules(parameter, &arguments, file),
                        // a bound is no expression: an argument it leaves out takes its default, and one with none is missing (§3.8.7)
                        Some(GenericBound::Trait { declaration, arguments }) => {
                            let at = self.state.design.path_node(path).span;
                            if self.generic_argument_count(declaration, arguments.len(), file, at) {
                                super::bounds::BoundCheck::new(self).record_bound(parameter.declaration, declaration, &arguments);
                            }
                        }
                        _ => {}
                    }
                    if GenericSignature::bound(self.state.design, path).is_none() {
                        let node = self.state.design.path_node(path);
                        let (named, at) = (node.segments.last().map_or_else(String::new, |s| s.name.text.clone()), node.span);
                        self.coded(file, "E0161", at, format!("`{named}` is not a trait, so it cannot bound `{}` (§3.8.6)", parameter.name), "a trait");
                    }
                }
            }
        }
    }

    /// The default type of `parameter` satisfies its bounds (§3.8.7), else `E0187` naming the default and the bound. A bound by `Fn`
    /// is read by the module's ports alone (§8.4.5), the one of the placement that takes the default.
    fn default_satisfies_bounds(&mut self, parameter: &GenericParameter, file: FileId) {
        let Some(default) = self.type_default_of(parameter.declaration) else { return };
        if default.has_param() {
            return;
        }
        let at = self.state.design.declaration_data(parameter.declaration).span;
        for bound in &parameter.bounds {
            if matches!(bound, GenericBound::Callable { .. }) || BoundCheck::new(self).satisfies(&default, bound) {
                continue;
            }
            let message = format!("the default `{}` of `{}` does not satisfy the bound `{}` (§3.8.7)", default.source_name(self.state.design), parameter.name, self.bound_name(bound));
            self.coded(file, "E0187", at, message, "a default that does not satisfy its bound");
        }
    }

    /// A `Resolve` bound takes `<X>` or `<X, V>` (§4 rule 8): anything else is `E0187`. Its parameter is a nature by the
    /// supertraits of `Resolve` (`Discrete<V>: Nature`).
    fn resolve_bound_rules(&mut self, parameter: &GenericParameter, arguments: &[BodyTypeId], file: FileId) {
        let at = self.state.design.declaration_data(parameter.declaration).span;
        if !(1..=2).contains(&arguments.len()) {
            let message = format!("the bound `Resolve` of `{}` takes `<X>` or `<X, V>`: the type of a drive and the value (§4 rule 8)", parameter.name);
            self.coded(file, "E0187", at, message, "the arguments of `Resolve`");
        }
    }

    /// Whether a call of `item` that writes `written` generic arguments after its name gives the list room for them: a
    /// callee with no list takes none, one with a list at most its length (§3.5, §3.8.7). More is `E0187` at `span` and `false`.
    /// The one rule of every call kind: functions, project, `std` and bound methods, and sequence methods.
    pub(in crate::types) fn written_arguments_fit(&mut self, item: DeclarationId, written: usize, file: FileId, span: Span) -> bool {
        let high = GenericSignature::of(self.state.design, item).parameters.len();
        if written <= high {
            return true;
        }
        let name = self.state.design.declaration_data(item).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let takes = if high == 0 { "no generic arguments".to_string() } else { format!("at most {high} generic arguments") };
        self.coded(file, "E0187", span, format!("`{name}` takes {takes}, found {written} (§3.8.7)"), "the wrong number of generic arguments");
        false
    }

    /// Whether a use of `item` writes `written` generic arguments where its list takes
    /// `required..=all` (§3.8.7); a wrong number is `E0187` at `span`, naming the item.
    pub(in crate::types) fn generic_argument_count(&mut self, item: DeclarationId, written: usize, file: FileId, span: Span) -> bool {
        let signature = GenericSignature::of(self.state.design, item);
        let (low, high) = (signature.required(), signature.parameters.len());
        if (low..=high).contains(&written) {
            return true;
        }
        let name = self.state.design.declaration_data(item).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let takes = if low == high { format!("{high}") } else { format!("{low} to {high}") };
        self.coded(file, "E0187", span, format!("`{name}` takes {takes} generic arguments, found {written} (§3.8.7)"), "the wrong number of generic arguments");
        false
    }
}
