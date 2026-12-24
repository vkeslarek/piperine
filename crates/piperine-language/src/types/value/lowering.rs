//! Types as written: the type a type node names, lowered to a [`CheckedType`] (§1, §3.8).

use crate::refusal::RefusedForm;
use crate::msl::lexer::Keyword;
use crate::msl::{Diagnostic, Span};
use crate::pom::{DeclarationId, DeclarationKind, FileId, GenericArgumentNode, GenericArgumentsNode, NumberFamily, PathId, PrimitiveType, PomResolution, BodyTypeId, BodyTypeKind};

use super::ExpressionTyping;
use crate::types::analog::nature_rules::NatureRules;
use crate::evaluation::EvaluationLimits;
use crate::types::{Capture, ConstTerm, CheckedType, Substitution};

impl ExpressionTyping<'_, '_> {
    /// The type a type node writes, or a `P0001` and `None` for one outside the subset.
    pub(in crate::types) fn lower_type(&mut self, ty: BodyTypeId) -> Option<CheckedType> {
        let node = self.state.design.type_node(ty);
        let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
        let lowered = self.lower_type_node(ty).and_then(|lowered| self.within_parts(file, span, lowered));
        if let Some(t) = &lowered {
            self.state.result.written.insert(ty, t.clone());
        }
        lowered
    }

    /// `ty`, made at `span`, when it has no more parts than a type may have (Appendix C.2); `None` after the `E0106` otherwise. Every type a
    /// source writes or an expression has passes here, so no type is built from one past the limit.
    pub(super) fn within_parts(&mut self, file: FileId, span: Span, ty: CheckedType) -> Option<CheckedType> {
        let limits = EvaluationLimits::default();
        if self.state.result.has_more_parts_than(limits.type_parts, &ty, &Substitution::new()) {
            self.coded(file, "E0106", span, limits.type_message(), "a type past the limit");
            return None;
        }
        Some(ty)
    }

    /// [`Self::within_parts`] of the struct or the enum `decl`, whose type is `ty`, said once, at its declaration.
    pub(super) fn declares_within_parts(&mut self, decl: DeclarationId, ty: CheckedType) -> bool {
        let data = self.state.design.declaration_data(decl);
        let (file, span) = (data.file, data.span);
        self.within_parts(file, span, ty).is_some()
    }

    /// [`ExpressionTyping::lower_type`] where a reference may stand, a parameter, a result or the type of a `let`: a bundle there is
    /// the type of a reference to it (§7 rule 9).
    pub(in crate::types) fn lower_reference_type(&mut self, ty: BodyTypeId) -> Option<CheckedType> {
        if self.state.design.bundle_struct_of_type(ty).is_some() {
            return self.modules().bundle_type(ty);
        }
        self.lower_type(ty)
    }

    /// [`ExpressionTyping::lower_reference_type`] for a parameter or a result of a function: a nature parameter bounded by
    /// `Discrete<V>` or `Resolve<X, V>` there is a carrier that holds a `V`, as at a port of a module (§4 rule 11).
    pub(super) fn lower_signature_type(&mut self, ty: BodyTypeId) -> Option<CheckedType> {
        let lowered = self.lower_reference_type(ty)?;
        self.carriers().carrier_of_parameter(lowered)
    }

    /// Whether the path of a struct or enum type writes no generic argument where the declaration `decl`
    /// has no generic parameter: `Pair<4>` over a plain `struct Pair` is `E0187` (§3.8.5). A generic declaration is read by `generic_nominal`.
    fn writes_no_arguments_to_a_plain_type(&mut self, path: PathId, decl: DeclarationId, file: FileId, span: Span) -> bool {
        let written = self.state.design.path_node(path).segments.last().is_some_and(|segment| segment.arguments.is_some());
        if !written || self.state.design.declaration_data(decl).generics_span.is_some() {
            return true;
        }
        let name = self.state.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        self.coded(file, "E0187", span, format!("`{name}` has no generic parameter, so it takes no generic argument (§3.8.5)"), "arguments of no parameter");
        false
    }

    /// The type a primitive written as a type stands for (§1, `Event` §13): a family's own name takes its width argument
    /// (`UInt<8>`), every other primitive is its type.
    fn lower_primitive_type(&mut self, primitive: PrimitiveType, path: PathId, file: FileId, span: Span) -> Option<CheckedType> {
        match primitive {
            PrimitiveType::Number { family, width: None } => self.sized_type(file, span, path, family),
            other => CheckedType::primitive(other),
        }
    }

    /// The type node `Self` stands for when `ty` is written `Self` inside an `impl` (§1.2.13, §3.7.2): the `impl`'s own
    /// self type, with the `impl`'s generic arguments (`Maybe<T>` in `impl<T> Maybe<T>`), not the bare name it resolves to.
    fn type_the_impl_gives_self(&self, ty: BodyTypeId) -> Option<BodyTypeId> {
        let design = self.state.design;
        let node = design.type_node(ty);
        let BodyTypeKind::Path(path) = &node.kind else { return None };
        let segments = &design.path_node(*path).segments;
        if segments.len() != 1 || segments[0].name.text != Keyword::SelfUpper.as_str() || segments[0].arguments.is_some() {
            return None;
        }
        let nearest = std::iter::successors(Some(node.owner), |at| design.declaration_data(*at).parent)
            .find_map(|at| matches!(design.declaration_data(at).kind, DeclarationKind::Impl(_) | DeclarationKind::Trait(_)).then_some(at))?;
        match &design.declaration_data(nearest).kind {
            DeclarationKind::Impl(data) => Some(data.self_value_type),
            _ => None,
        }
    }

    /// The type of `T?` written over the type node `inner`: the enum `std` declares for it, applied to the type of `inner`.
    fn optional_type(&mut self, inner: BodyTypeId) -> Option<CheckedType> {
        let held = self.lower_type(inner)?;
        // `T?` names the enum as the path `Option<T>` does: the enum is declared and its tag settled, whatever else reads it
        let declaration = self.state.design.language_items().optional_type_declaration()?;
        self.settled_tag_levels(declaration);
        CheckedType::optional(self.state.design, held)
    }

    /// The type of a function pointer written with the types of its `params` and `result`, a unit when it writes none.
    fn pointer_type(&mut self, params: &[BodyTypeId], result: Option<BodyTypeId>) -> Option<CheckedType> {
        let params: Option<Vec<CheckedType>> = params.iter().map(|p| self.lower_type(*p)).collect();
        let result = match result {
            Some(result) => self.lower_type(result),
            None => Some(CheckedType::Unit),
        };
        Some(CheckedType::Fn(params?, Box::new(result?), Capture::Pointer))
    }

    /// The type a type node writes, by what its path resolves to: a built-in, a nature, a struct, an enum, a type parameter or a
    /// module; or by its shape, a tuple, an array or a function pointer.
    fn lower_type_node(&mut self, ty: BodyTypeId) -> Option<CheckedType> {
        let node = self.state.design.type_node(ty).clone();
        let file = self.state.design.declaration_data(node.owner).file;
        if let Some(self_type) = self.type_the_impl_gives_self(ty) {
            return self.lower_type(self_type);
        }
        match &node.kind {
            // an alias stands in a type position only as the head of an `impl` (§8.6.11): the type it names, with the generic
            // arguments it fixes
            BodyTypeKind::Path(path) if let Some(alias) = self.state.design.alias_at(*path) => self.generics().alias_module_type(alias, *path, file, node.span),
            BodyTypeKind::Path(path) => match self.state.design.type_resolution(ty) {
                resolution if let Some(primitive) = self.state.design.language_items().primitive(resolution) => self.lower_primitive_type(primitive, *path, file, node.span),
                // H.9: `Range<T>` and `Iterator<T>`, the two types of `std/sequences.msl`
                PomResolution::Declaration(d) if let Some(item) = self.state.design.language_items().item(d).filter(|item| item.is_sequence_type()) => self.sequence_type(item, *path, file, node.span),
                PomResolution::Declaration(d) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Nature(_)) && NatureRules::of(self.state.design, d).carries_values => self.carriers().discrete_carrier_type(d, file, node.span, *path),
                PomResolution::Declaration(d) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Nature(_)) => Some(CheckedType::Node(d)),
                // §3.8.5: a generic struct or enum is written with its arguments; its fields are typed where it is used
                PomResolution::Declaration(d) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Enum(_) | DeclarationKind::Struct(_)) && self.state.design.declaration_data(d).generics_span.is_some() => self.generics().generic_nominal(*path, d, file, node.span),
                PomResolution::Declaration(d) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Enum(_) | DeclarationKind::Struct(_)) && !self.writes_no_arguments_to_a_plain_type(*path, d, file, node.span) => None,
                // §3.8.2: a type or nature parameter is a type of the generic body, opaque
                PomResolution::Declaration(d) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::GenericParam(crate::pom::GenericParamData::Type { .. })) => Some(CheckedType::Param(d)),
                PomResolution::Declaration(d) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Enum(_)) => self.enum_type(d, file, node.span),
                PomResolution::Declaration(d) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Struct(_)) => self.struct_type(d, file, node.span),
                // A module named as a type is the type of a param (§8.1.1, PI-04): a template of it; a generic one's names its
                // arguments, `G<2>` (§8.4.3)
                PomResolution::Declaration(d) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Module(_)) && self.state.design.declaration_data(d).generics_span.is_some() => self.generics().generic_module_type(*path, d, file, node.span),
                PomResolution::Declaration(d) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Module(_)) => self.writes_no_arguments_to_a_plain_type(*path, d, file, node.span).then(|| CheckedType::module(d)),
                // §3.7.1: inside a trait, `Self` is the type the trait is implemented for, a parameter of its items and of
                // its generic defaults (`trait BitAnd<Rhs = Self>`); an `impl` substitutes it
                PomResolution::Declaration(d) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Trait(_)) && self.state.design.is_declared_within(node.owner, d) => Some(CheckedType::Param(d)),
                resolution => {
                    self.refuse_name_of_no_type(resolution, *path, file, node.span);
                    None
                }
            },
            // §1.2.15: `T?` is the enum `std` declares for it, applied to `T`
            BodyTypeKind::Optional(inner) => self.optional_type(*inner),
            BodyTypeKind::Tuple(items) if items.is_empty() => Some(CheckedType::Unit),
            BodyTypeKind::Tuple(items) => self.tuple_type(items),
            BodyTypeKind::Array { element: elem, len } => self.array_type(file, node.span, *elem, *len),
            // a `_` paired with the type found where it is written (`placeholders.rs`)
            BodyTypeKind::Infer if self.state.values.fills.contains_key(&ty) => self.state.values.fills.get(&ty).cloned(),
            BodyTypeKind::Flip(_) | BodyTypeKind::Infer => {
                self.refuse_type(file, ty);
                None
            }
            BodyTypeKind::FnPointer { params, return_type } => self.pointer_type(params, *return_type),
        }
    }

    /// Refuses the path `path`, written where a type stands, whose resolution is no type.
    fn refuse_name_of_no_type(&mut self, resolution: PomResolution, path: crate::pom::PathId, file: FileId, span: Span) {
        match resolution {
            PomResolution::Declaration(d) => {
                let name = self.state.design.declaration_data(d).name.as_ref().map_or_else(String::new, |name| name.text.clone());
                // §3.7.10: a trait is not a type
                if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Trait(_)) {
                    self.coded(file, "E0189", span, format!("`{name}` is a trait, not a type (§3.7.10): bound a generic parameter by it, `<T: {name}>`"), "a trait used as a type");
                } else {
                    let what = RefusedForm::declaration_name(&self.state.design.declaration_data(d).kind);
                    self.coded(file, "E0161", span, format!("`{name}` names no type: it is a {what} (§3.4.1)"), "names no type");
                }
            }
            PomResolution::Unresolved => self.broken_invariant(file, span, "a type the resolver left unresolved reached the checker with no diagnostic"),
            PomResolution::Ground | PomResolution::PreludeFamily { .. } | PomResolution::Deferred(_) => {
                let written = self.state.design.path_node(path).segments.iter().map(|segment| segment.name.text.as_str()).collect::<Vec<_>>().join("::");
                self.coded(file, "E0161", span, format!("`{written}` names no type (§3.4.1)"), "names no type");
            }
        }
    }

    /// Type node `ty`, a `flip` or a `_`, has no type here: `_` in the signature of an item is `E0181` (§1.2.12), so is a `_`
    /// no initializer, closure call or position gives a type (§1.4.4), and a `flip`, which is the view of a bundle port, is `E0180` here (§7 rule 3).
    fn refuse_type(&mut self, file: FileId, ty: BodyTypeId) {
        let node = self.state.design.type_node(ty).clone();
        if matches!(node.kind, BodyTypeKind::Infer) && self.stands_in_item_signature(ty) {
            self.coded(file, "E0181", node.span, "`_` in the signature of an item: an item's types are written (§1.2.12)".to_string(), "type of the item unknown");
        } else if matches!(node.kind, BodyTypeKind::Infer) {
            self.coded(file, "E0181", node.span, "`_` stands where nothing gives it a type: an initializer or a position that has the type fills it (§1.2.12, §1.4.4)".to_string(), "type unknown");
        } else {
            self.mismatch_text(file, node.span, "a type", "`flip`, the view of a bundle port");
        }
    }

    /// Whether type node `ty` is written in the signature of the item that owns it (§1.2.12): the result of a `fn`, the type of
    /// a parameter, of a field or of a `const`, or a type inside one of these.
    fn stands_in_item_signature(&self, ty: BodyTypeId) -> bool {
        let design = self.state.design;
        let root = match &design.declaration_data(design.type_node(ty).owner).kind {
            DeclarationKind::Fn(data) => data.return_type,
            DeclarationKind::FnParam(crate::pom::FnParamData::Named { value_type } | crate::pom::FnParamData::Variadic { value_type }) => Some(*value_type),
            DeclarationKind::Field(data) => Some(data.value_type),
            DeclarationKind::Const(data) => Some(data.value_type),
            _ => None,
        };
        let mut pending: Vec<BodyTypeId> = root.into_iter().collect();
        while let Some(at) = pending.pop() {
            if at == ty {
                return true;
            }
            pending.extend(self.types_inside(at));
        }
        false
    }

    /// The type nodes written directly inside type node `ty`: the elements of a tuple, the element of an array, the type
    /// under `flip`, the parameters and result of a function pointer, and the type arguments of a path.
    pub(super) fn types_inside(&self, ty: BodyTypeId) -> Vec<BodyTypeId> {
        let design = self.state.design;
        match &design.type_node(ty).kind {
            BodyTypeKind::Tuple(items) => items.clone(),
            BodyTypeKind::Array { element, .. } | BodyTypeKind::Flip(element) | BodyTypeKind::Optional(element) => vec![*element],
            BodyTypeKind::FnPointer { params, return_type } => params.iter().chain(return_type).copied().collect(),
            BodyTypeKind::Path(path) => design.path_node(*path).segments.iter().filter_map(|segment| segment.arguments.as_ref()).flat_map(|arguments| match arguments {
                GenericArgumentsNode::Angle { arguments, .. } => arguments.iter().filter_map(|argument| match argument {
                    GenericArgumentNode::Type(inner) => Some(*inner),
                    GenericArgumentNode::Const(_) => None,
                }).collect::<Vec<_>>(),
                GenericArgumentsNode::Parenthesized { inputs, output, .. } => inputs.iter().chain(output).copied().collect(),
            }).collect(),
            BodyTypeKind::Infer => Vec::new(),
        }
    }

    /// `UInt<N>`, `Int<N>` or `Float<N>` written with its width argument. The width is an integer
    /// literal; a width computed from a const expression is outside the subset (`P0001`).
    fn sized_type(&mut self, file: FileId, span: Span, path: PathId, family: NumberFamily) -> Option<CheckedType> {
        let args = self.state.design.path_node(path).segments.last().and_then(|s| s.arguments.clone());
        self.sized_number(file, span, family, args)
    }

    /// The number of `family` whose width the generic arguments `args` write, as a type or as the owner of a path
    /// (`UInt::<N>::MAX`): a literal width, or the width a const parameter gives the instance. `None` after a diagnostic.
    pub(in crate::types) fn sized_number(&mut self, file: FileId, span: Span, family: NumberFamily, args: Option<GenericArgumentsNode>) -> Option<CheckedType> {
        // a width that names const parameters is an integer of the instantiation's width (`UInt<N>`, `Int<{ N + 1 }>`)
        let mark = self.state.diagnostics.count();
        let term = match &args {
            Some(GenericArgumentsNode::Angle { arguments: args, .. }) if args.len() == 1 => match &args[0] {
                GenericArgumentNode::Const(expr) => {
                    self.state.positions.note(*expr, 2, "the width of a number type");
                    self.generics().width_term(*expr, file)
                }
                GenericArgumentNode::Type(ty) => self.generics().const_parameter_named_by(*ty).map(ConstTerm::Param),
            },
            _ => None,
        };
        let width = match term {
            Some(ConstTerm::Value(value)) => u128::try_from(value).ok(),
            Some(generic @ (ConstTerm::Param(_) | ConstTerm::Expression(_))) => {
                if let ConstTerm::Expression(expr) = &generic {
                    self.generics().defer_constant(*expr);
                }
                return Some(Self::generic_number(family, generic));
            }
            _ => None,
        };
        let Some(width) = width else {
            // a width the fold already refused (`E0103`) is that one fault, said once
            if self.state.diagnostics.count() == mark {
                self.coded(file, "E0103", span, format!("the width of `{}` is an integer const expression `>= 1` (§1.1)", family.name()), "not a width");
            }
            return None;
        };
        let written = format!("{}<{width}>", family.name());
        match family {
            NumberFamily::Unsigned => self.integer_type(file, span, CheckedType::UnsignedInteger, width, &written),
            NumberFamily::Signed => self.integer_type(file, span, CheckedType::Integer, width, &written),
            NumberFamily::Float => match u32::try_from(width).ok().and_then(CheckedType::float) {
                Some(float) => Some(float),
                None => {
                    let message = format!("`{written}`: a float width is one of 16, 32, 64 and 128");
                    self.report(file, Diagnostic::new("E0103", message, span, "float width outside {16, 32, 64, 128}"));
                    None
                }
            },
        }
    }

    /// The type of the family `family` whose width `width` names const parameters: an integer or a float of the width the
    /// instantiation gives (`UInt<N>` in `impl<const N: usize> Logic<N>`, `Float<N>` in `impl<const N: usize> Float<N>`).
    fn generic_number(family: NumberFamily, width: ConstTerm) -> CheckedType {
        match family {
            NumberFamily::Unsigned => CheckedType::GenericInteger { signed: false, width },
            NumberFamily::Signed => CheckedType::GenericInteger { signed: true, width },
            NumberFamily::Float => CheckedType::GenericFloat { width },
        }
    }

    /// An integer type of width `width`, written `written`: any width from 1 to 2^32 - 1 (§1 rule 5; the
    /// limit is an implementation limit, Appendix C.2). A width below 1 or past the limit is `E0103`.
    pub(in crate::types) fn integer_type(&mut self, file: FileId, span: Span, make: fn(u32) -> CheckedType, width: u128, written: &str) -> Option<CheckedType> {
        match width {
            0 => {
                let message = format!("`{written}`: an integer width is a const expression `>= 1`");
                self.report(file, Diagnostic::new("E0103", message, span, "integer width below 1"));
                None
            }
            1..=0xFFFF_FFFF => Some(make(width as u32)),
            _ => {
                let message = format!("`{written}`: an integer width is at most 2^32 - 1 (Appendix C.2)");
                self.report(file, Diagnostic::new("E0103", message, span, "integer width past the implementation limit"));
                None
            }
        }
    }
}
