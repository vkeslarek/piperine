//! Struct, tuple and array types (§1.2.4 to §1.2.6, §1.3) and the expressions
//! that build and read them: struct expressions, field access, tuple and array expressions,
//! indexing.
//!
//! A `struct` is a nominal value type ([`CheckedType::Struct`]): its fields are typed once, on first use,
//! into [`FieldType`]s kept in `Types::layouts`. A type that contains itself, directly or
//! through structs, enums, tuples, arrays and `Option`, is `E0186` (§1.3.8).

use crate::types::carrier::nature_identity::NatureIdentity;
use crate::refusal::RefusedForm;
use crate::msl::Span;
use crate::pom::{BodyArgument, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, FileId, Name, PomResolution, BodyTypeId};

use super::visibility::MemberVisibility;
use super::ExpressionTyping;
use super::lengths::EvaluatedInteger;
use crate::evaluation::ConstPosition;
use super::call::{CallParameters, PositionalCallee};
use crate::types::generics::constant_reads::ConstantReads;
use crate::types::generics::tables::GenericsTables;
use crate::types::module::template_items::TemplatePart;
use crate::types::{Capture, CheckedType, ConstTerm, Length, Nominal};

/// One typed field of a struct or of an enum variant, in declaration order.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldType {
    /// The field's name; `None` for a positional field.
    pub name: Option<String>,
    /// The field's declaration.
    pub declaration: DeclarationId,
    /// The field's type.
    pub value_type: CheckedType,
}

impl ExpressionTyping<'_, '_> {
    // ---- types as written ------------------------------------------------------------------

    /// The type of the struct `decl` named at `span` of `file`: [`CheckedType::Struct`] once its fields are
    /// typed, else a diagnostic and `None` (a bundle is outside the subset, a duplicate field or a
    /// self-containing type is `E0186`). A generic struct is typed over its own parameters; its uses
    /// carry the arguments (`generic_nominal`).
    pub(in crate::types) fn struct_type(&mut self, decl: DeclarationId, file: FileId, span: Span) -> Option<CheckedType> {
        if self.state.values.broken.contains(&decl) {
            return None;
        }
        if self.state.result.layouts.contains_key(&decl) {
            return Some(CheckedType::structure(decl));
        }
        if self.state.values.declaring.contains(&decl) {
            return self.cyclic_type(decl, file, span);
        }
        self.state.values.declaring.insert(decl);
        let declared = self.declare_struct(decl, file, span) && self.declares_within_parts(decl, CheckedType::structure(decl));
        self.state.values.declaring.remove(&decl);
        if declared {
            Some(CheckedType::structure(decl))
        } else {
            self.state.values.broken.insert(decl);
            None
        }
    }

    /// The struct or the enum `decl` typed where it is declared, whether or not anything uses it: the same typing its first use
    /// gives it, and its diagnostics. A struct that holds carriers is a bundle: its fields are typed as a module that names it types them.
    pub(in crate::types) fn declared_type(&mut self, decl: DeclarationId) {
        let data = self.state.design.declaration_data(decl);
        let (file, span) = (data.file, data.span);
        match &data.kind {
            DeclarationKind::Struct(structure) if structure.bundle == Some(true) || self.holds_carriers(decl) => self.declared_bundle(decl),
            DeclarationKind::Struct(_) => {
                self.struct_type(decl, file, span);
            }
            _ => {
                self.enum_type(decl, file, span);
            }
        }
    }

    /// The bundle `decl` typed where it is declared: the type each field writes, as a module that names the bundle types it, and the
    /// initial value of a field, a position of row 10 used or not. One that reads no parameter, of a field over a parameter of the
    /// bundle, is of the type each use gives it (`Bit<T> = 0`), so it is judged there.
    fn declared_bundle(&mut self, decl: DeclarationId) {
        for child in self.state.design.declaration_data(decl).children.clone() {
            if let DeclarationKind::Field(field) = &self.state.design.declaration_data(child).kind {
                let (written, initial, directed) = (field.value_type, field.initial_value, field.direction.is_some());
                let ty = self.modules().bundle_type(written);
                let is_judged_here = |initial| ty.as_ref().is_some_and(|ty| !ty.has_param() || ConstantReads::of(self.state.design, initial).reads_a_generic_parameter());
                if directed && initial.is_some_and(is_judged_here) {
                    self.modules().field_initial_value(child);
                }
            }
        }
    }

    /// Whether a field of the struct `decl` is a carrier (written with a direction): a bundle.
    pub(in crate::types) fn holds_carriers(&self, decl: DeclarationId) -> bool {
        self.state.design.declaration_data(decl).children.iter().any(|c| matches!(&self.state.design.declaration_data(*c).kind, DeclarationKind::Field(f) if f.direction.is_some()))
    }

    /// A type met again while its own fields are being typed: `E0186` (§1.3.8).
    pub(super) fn cyclic_type(&mut self, decl: DeclarationId, file: FileId, span: Span) -> Option<CheckedType> {
        let kind = &self.state.design.declaration_data(decl).kind;
        let ty = if matches!(kind, DeclarationKind::Enum(_)) { CheckedType::enumeration(decl) } else { CheckedType::structure(decl) };
        let name = ty.name(self.state.design);
        self.coded(file, "E0186", span, format!("{name} contains itself: a value has a fixed size and there is no indirection (§1.3.8)"), "contains itself");
        None
    }

    /// Types the fields of the struct `decl`: a struct with a carrier field is a bundle, not a
    /// value type (§1.3), and a duplicate field name is `E0186` (§1.3.2).
    fn declare_struct(&mut self, decl: DeclarationId, file: FileId, span: Span) -> bool {
        let data = self.state.design.declaration_data(decl).clone();
        let name = data.name.as_ref().map_or("", |n| n.text.as_str());
        if matches!(&data.kind, DeclarationKind::Struct(s) if s.bundle == Some(true)) || self.holds_carriers(decl) {
            // the type of a handle: a bundle is named, never held (`references.rs`)
            if self.state.modules.naming_bundle() {
                return true;
            }
            let message = format!("the bundle `{name}` is a reference, no value: it is the type of a port, a signal, a parameter or a result, and no value holds it (§7 rule 9)");
            self.coded(file, "E0112", span, message, "a bundle where a value type is");
            return false;
        }
        let Some(fields) = self.fields_of(decl) else { return false };
        self.trait_typing().judge_repr(decl, file, &fields) & self.trait_typing().judge_derives(decl, file, span, &fields)
    }

    /// The typed fields of `owner`, a struct or an enum variant, typed on the first call and kept.
    pub(in crate::types) fn fields_of(&mut self, owner: DeclarationId) -> Option<Vec<FieldType>> {
        if let Some(found) = self.state.result.layouts.get(&owner) {
            return Some(found.clone());
        }
        // the lengths the fields write are over the parameters of `owner`, whichever item names it first
        let scope = GenericsTables::scope_of(self.state.design, owner);
        let outer = self.state.generics.replace_generic_item(scope);
        let fields = self.typed_fields(owner);
        self.state.generics.replace_generic_item(outer);
        fields
    }

    /// The fields `owner` declares, typed and kept in the table of layouts; `None` after a diagnostic.
    fn typed_fields(&mut self, owner: DeclarationId) -> Option<Vec<FieldType>> {
        let mut fields: Vec<FieldType> = Vec::new();
        let mut ok = true;
        for child in self.state.design.declaration_data(owner).children.clone() {
            let field = self.state.design.declaration_data(child).clone();
            let DeclarationKind::Field(data) = &field.kind else { continue };
            let name = field.name.as_ref().map(|n| n.text.clone());
            if let Some(name) = &name
                && fields.iter().any(|f| f.name.as_deref() == Some(name))
            {
                self.coded(field.file, "E0186", field.span, format!("the field `{name}` is declared twice (§1.3.2)"), "declared twice");
                ok = false;
                continue;
            }
            match self.lower_type(data.value_type) {
                Some(ty) if ty.may_be_held() => fields.push(FieldType { name, declaration: child, value_type: ty }),
                Some(ty) => {
                    self.reference_held(field.file, field.span, &ty, "a field of a struct or an enum");
                    ok = false;
                }
                None => ok = false,
            }
        }
        ok.then(|| {
            self.state.result.layouts.insert(owner, fields.clone());
            fields
        })
    }

    /// `E0112`: `holder`, a part of an aggregate, holds a value or a template, and `ty` is a reference (§3.1.5): hardware is
    /// aggregated by a bundle or an array of carriers.
    fn reference_held(&mut self, file: FileId, span: Span, ty: &CheckedType, holder: &str) {
        let name = ty.source_name(self.state.design);
        self.coded(file, "E0112", span, format!("{holder} holds a value, and `{name}` is a reference (§3.1.5)"), "a reference where a value is held");
    }

    /// `(A, B)` and `(A,)` (§1.2.4).
    pub(in crate::types) fn tuple_type(&mut self, items: &[BodyTypeId]) -> Option<CheckedType> {
        let types: Option<Vec<CheckedType>> = items.iter().map(|t| self.lower_type(*t)).collect();
        let types = types?;
        for (ty, node) in types.iter().zip(items) {
            if !ty.may_be_held() {
                let (file, span) = self.type_place(*node);
                self.reference_held(file, span, ty, "a part of a tuple");
                return None;
            }
        }
        Some(CheckedType::Tuple(types))
    }

    /// `[T; N]` (§1.2.5): `N` is a const expression the checker folds, else `E0188`; one that reads a module
    /// param stays an expression the elaborator folds per body variant (§8.1.2, QC2).
    pub(in crate::types) fn array_type(&mut self, file: FileId, span: Span, elem: BodyTypeId, len: BodyExpressionId) -> Option<CheckedType> {
        let element = self.lower_type(elem);
        let length = self.array_length(file, len)?;
        let element = element?;
        // an array of carriers or of nodes (CV-23): `CheckedType::Array` over a `Carrier` or a `Node` element, which no value is
        if element.is_carrier_element() {
            return Some(CheckedType::Array(Box::new(element), length));
        }
        if !element.may_be_held() {
            self.reference_held(file, span, &element, "an element of an array");
            return None;
        }
        Some(CheckedType::Array(Box::new(element), length))
    }

    /// The length `len` of an array type or an array repeat: a number, a length over const
    /// parameters, one that reads a module param, or the value the evaluator gives it in demand order (P3.2). `Some(None)`
    /// when it has none and no diagnostic said so yet, `None` when one did.
    fn constant_length(&mut self, file: FileId, len: BodyExpressionId) -> Option<Option<Length>> {
        if let Some(count) = self.fold_length(len) {
            return self.length_within_limit(file, len, u128::from(count)).map(Some);
        }
        if let Some(parameter) = self.generics().generic_parameter_of(len) {
            return Some(Some(Length::Generic(ConstTerm::Param(parameter))));
        }
        // `[bool; T::WIDTH]`: the level count of the type argument, known at the instantiation (§2)
        if let Some(parameter) = self.generics().width_parameter_of(len) {
            return Some(Some(Length::Generic(ConstTerm::Width(Box::new(CheckedType::Param(parameter))))));
        }
        if ConstantReads::of(self.state.design, len).waits_for_the_elaborator() {
            return self.deferred_length(len);
        }
        match self.evaluated_integer(file, len, ConstPosition::ArrayLength) {
            EvaluatedInteger::Value(count) => self.length_within_limit(file, len, count).map(Some),
            EvaluatedInteger::NotOne | EvaluatedInteger::Truth(_) | EvaluatedInteger::Beyond | EvaluatedInteger::Negative(_) => Some(None),
            EvaluatedInteger::Reported => None,
        }
    }

    /// The length `count` that `len` gives; `None` after `E0104` when it is past the limit of Appendix C.2.1.
    fn length_within_limit(&mut self, file: FileId, len: BodyExpressionId, count: u128) -> Option<Length> {
        if let Some(message) = Length::past_limit(count) {
            let span = self.state.design.expression_node(len).span;
            self.coded(file, "E0104", span, message, "too many elements");
            return None;
        }
        u64::try_from(count).ok().map(Length::Fixed)
    }

    /// The length `len` of an array type: a number the checker folds, a length over const parameters, or one that reads a
    /// module param; else `E0188` naming it (§1.2.5).
    pub(in crate::types) fn array_length(&mut self, file: FileId, len: BodyExpressionId) -> Option<Length> {
        // the position is noted first, so a length that is later than `const` is judged whether or not it types (`E0188` beside the type's own fault)
        self.state.positions.note(len, 1, "the length of an array type");
        let Some(length) = self.constant_length(file, len)? else {
            let what = self.expression_name(len);
            self.checker.does_not_fold(file, "E0188", len, format!("the length of an array type is a constant, and {what} is not one the checker folds (§1.2.5)"), "not a constant");
            return None;
        };
        Some(length)
    }

    /// The length `len` that the elaborator folds, left as the expression: over const parameters (`[T; N + 1]`, §3.8.3, D14) when the
    /// item is instantiated, over a module param (`[T; n + 1]`) per body variant (§8.1.2, QC2). The checker types it, so that the
    /// evaluator reads it. `Some(None)` for one that is no integer, which counts nothing; `None` when a diagnostic said why it has no
    /// type.
    fn deferred_length(&mut self, len: BodyExpressionId) -> Option<Option<Length>> {
        let file = self.file_of_expression(len);
        self.type_deferred(file, len);
        // an item of an instance placed through a template has the type its module gives it (§8.4.8): elaboration, which folds the length,
        // knows the module
        let counted = self.state.design.same_value(len);
        let is_template_read = self.modules().template_read_of(counted).is_some();
        let typed = self.state.result.value_type(len);
        if !is_template_read && typed.is_some_and(|ty| !ty.is_integer()) {
            return Some(None);
        }
        let is_typed = typed.is_some();
        if ConstantReads::of(self.state.design, len).reads_a_generic_parameter() {
            self.generics().defer_constant(len);
        } else if !is_typed {
            return None;
        }
        Some(Some(Length::Generic(ConstTerm::Expression(self.generics().canonical_length(len)))))
    }

    /// The file and span of a type node.
    fn type_place(&self, ty: BodyTypeId) -> (FileId, Span) {
        let node = self.state.design.type_node(ty);
        (self.state.design.declaration_data(node.owner).file, node.span)
    }

    // ---- struct expressions ----------------------------------------------------------------

    /// `P { x: 1.0, y }`, `Tx::Data { n: 3 }` (§1.3.3): every field named once, in any order, each
    /// checked against the field's type. A field left out, named twice or not in the type is
    /// `E0186` naming it.
    pub(super) fn struct_expression(&mut self, expr: BodyExpressionId, path: crate::pom::PathId, fields: &[BodyFieldInitializer]) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let Some(PomResolution::Declaration(target)) = self.state.design.path_node(path).segments.last().map(|s| s.resolution) else {
            self.coded(file, "E0186", node.span, "a struct expression names a struct or a variant, and this name is neither (§1.3.3)".to_string(), "not a struct");
            return None;
        };
        let (open, owner) = self.constructed_type(target, file, node.span)?;
        let declared = self.fields_of(owner)?;
        let mut seen: Vec<&str> = Vec::new();
        let mut values: Vec<(usize, BodyExpressionId)> = Vec::new();
        for init in fields {
            let name = init.name.text.as_str();
            let Some(position) = declared.iter().position(|f| f.name.as_deref() == Some(name)) else {
                let of = open.name(self.state.design);
                let mark = self.state.diagnostics.count();
                self.coded(file, "E0186", init.span, format!("{of} has no field `{name}` (§1.3.3)"), "no such field");
                self.help_with_fields(mark, &declared);
                self.infer(init.value);
                continue;
            };
            if seen.contains(&name) {
                self.coded(file, "E0186", init.span, format!("the field `{name}` is named twice in one struct expression (§1.3.3)"), "named twice");
                self.infer(init.value);
                continue;
            }
            seen.push(name);
            MemberVisibility::require(self, declared[position].declaration, node.owner, file, init.span);
            values.push((position, init.value));
        }
        let (ty, layout) = self.generics().close_constructor(expr, open, declared, &values, file, node.span)?;
        for (position, value) in &values {
            self.check(*value, &layout[*position].value_type);
        }
        let left_out: Vec<String> = layout.iter().filter_map(|f| f.name.as_deref()).filter(|n| !seen.contains(n)).map(|n| format!("`{n}`")).collect();
        if !left_out.is_empty() {
            let of = ty.name(self.state.design);
            self.coded(file, "E0186", node.span, format!("this struct expression for {of} leaves out the field {} (§1.3.3)", left_out.join(", ")), "field left out");
        }
        Some(ty)
    }

    /// The type a struct, a tuple struct or a variant constructs, with the declaration that owns
    /// its fields.
    pub(in crate::types) fn constructed_type(&mut self, target: DeclarationId, file: FileId, span: Span) -> Option<(CheckedType, DeclarationId)> {
        match &self.state.design.declaration_data(target).kind {
            DeclarationKind::Struct(structure) if structure.is_intrinsic() => {
                let name = self.state.design.declaration_data(target).name.as_ref().map_or_else(String::new, |name| name.text.clone());
                self.coded(file, "E0186", span, format!("`{name}` is an `extern \"intrinsic\"` struct: the core makes its values and no struct expression does (§3 rule 10)"), "no struct expression");
                None
            }
            DeclarationKind::Struct(_) => self.struct_type(target, file, span).map(|_| (self.generics().open_type(target), target)),
            DeclarationKind::Variant(_) => {
                let parent = self.state.design.declaration_data(target).parent?;
                self.enum_type(parent, file, span).map(|_| (self.generics().open_type(parent), target))
            }
            other => {
                let what = RefusedForm::declaration_name(other);
                self.coded(file, "E0186", span, format!("a struct expression names a struct or a variant, and this name is a {what} (§1.3.3)"), "not a struct");
                None
            }
        }
    }

    /// `P(1.0, 2.0)`, `Tx::Data(3)` (§1.3.3, §1.3.6): a tuple struct or a variant with positional
    /// fields built by a call; each argument is checked against its field.
    pub(super) fn constructor_call(&mut self, expr: BodyExpressionId, target: DeclarationId, args: &[BodyArgument]) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let (open, owner) = self.constructed_type(target, file, node.span)?;
        let declared = self.fields_of(owner)?;
        if declared.iter().any(|f| f.name.is_some()) {
            let name = open.name(self.state.design);
            self.coded(file, "E0186", node.span, format!("the fields of {name} have names: it is built by a struct expression, `{{ name: value }}`, and not by a call (§1.3.3, §1.3.6)"), "fields with names");
            return None;
        }
        let positional: Vec<(usize, BodyExpressionId)> = args.iter().enumerate().filter(|(_, arg)| arg.name.is_none()).map(|(position, arg)| (position, arg.value)).collect();
        let (ty, layout) = if declared.len() == args.len() { self.generics().close_constructor(expr, open, declared, &positional, file, node.span)? } else { (open, declared) };
        // the fields are the constructor's parameters, bound by the one binder and named by no argument (§3.2.4)
        // named in the diagnostics as written: the struct's or the variant's own name
        let callee = self.state.design.declaration_data(target).name.as_ref().map_or_else(|| ty.name(self.state.design), |name| name.text.clone());
        let parameters = CallParameters::positional(callee, layout.len(), PositionalCallee::Constructor);
        for (arg, field) in args.iter().zip(&layout) {
            MemberVisibility::require(self, field.declaration, node.owner, file, arg.span);
        }
        let binding = self.bind_arguments(expr, &parameters, args);
        for (value, slot) in &binding.bound {
            self.check(*value, &layout[*slot].value_type);
        }
        self.record_binding(expr, binding, None);
        // the callee is the constructor, a function value over the fields, as the callee of a declared function is
        if let BodyExpressionKind::Call { callee, .. } = node.kind {
            let fields = layout.iter().map(|field| field.value_type.clone()).collect();
            self.state.result.expressions[callee.index()] = Some(CheckedType::Fn(fields, Box::new(ty.clone()), Capture::nothing()));
        }
        Some(ty)
    }

    /// A struct or a variant named as a value: a unit one is its value, any other is a
    /// constructor that only a call or a struct expression uses.
    pub(super) fn constructor_value(&mut self, expr: BodyExpressionId, target: DeclarationId, file: FileId, span: Span) -> Option<CheckedType> {
        let (open, owner) = self.constructed_type(target, file, span)?;
        let declared = self.fields_of(owner)?;
        let (ty, layout) = self.generics().close_constructor(expr, open, declared, &[], file, span)?;
        if !layout.is_empty() {
            let name = ty.name(self.state.design);
            self.coded(file, "E0186", span, format!("the name of {name}, which has fields, is no value: it is built with its fields, by a call or a struct expression (§1.3.3, §1.3.6)"), "fields left out");
            return None;
        }
        Some(ty)
    }

    // ---- field access ----------------------------------------------------------------------

    /// `s.x` and `t.0` (§1.3.4): the type of the field, or `E0186`
    /// naming the field a type does not have.
    pub(in crate::types) fn field_of_value(&mut self, expr: BodyExpressionId, receiver: BodyExpressionId, name: &Name) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let found = self.infer(receiver)?;
        match &found {
            CheckedType::Struct(Nominal { declaration: decl, .. }) => {
                let layout = self.generics().instance_layout(*decl, &found)?;
                let named = match name.text.parse::<usize>() {
                    Ok(position) => layout.get(position).filter(|f| f.name.is_none()),
                    Err(_) => layout.iter().find(|f| f.name.as_deref() == Some(name.text.as_str())),
                };
                match named {
                    // a private field is reported and still has its type, so what follows the access is typed as written
                    Some(field) => {
                        MemberVisibility::require(self, field.declaration, node.owner, file, node.span);
                        Some(field.value_type.clone())
                    }
                    None => self.no_field(file, node.span, &found, name),
                }
            }
            CheckedType::Tuple(items) => match name.text.parse::<usize>().ok().and_then(|i| items.get(i)) {
                Some(ty) => Some(ty.clone()),
                None => self.no_field(file, node.span, &found, name),
            },
            CheckedType::Module(module) => self.modules().module_value_item(module, &name.text, file, node.span),
            other => self.no_field(file, node.span, other, name),
        }
    }

    /// Whether a value of the type `held` has the field `name`.
    pub(in crate::types) fn has_field(&mut self, held: &CheckedType, name: &str) -> bool {
        let position = name.parse::<usize>().ok();
        match held {
            CheckedType::Struct(Nominal { declaration, .. }) => self.generics().instance_layout(*declaration, held).is_some_and(|layout| match position {
                Some(position) => layout.get(position).is_some_and(|field| field.name.is_none()),
                None => layout.iter().any(|field| field.name.as_deref() == Some(name)),
            }),
            CheckedType::Tuple(items) => position.is_some_and(|position| position < items.len()),
            _ => false,
        }
    }

    /// `E0186`: a field access or tuple index the type does not have (§1.3.4).
    fn no_field(&mut self, file: FileId, span: Span, ty: &CheckedType, name: &Name) -> Option<CheckedType> {
        let of = ty.name(self.state.design);
        let mark = self.state.diagnostics.count();
        self.coded(file, "E0186", span, format!("{of} has no field `{}` (§1.3.4)", name.text), "no such field");
        if let CheckedType::Struct(Nominal { declaration, .. }) = ty
            && let Some(layout) = self.generics().instance_layout(*declaration, ty)
        {
            self.help_with_fields(mark, &layout);
        }
        None
    }

    /// Says the fields a type has under the `E0186` reported since `mark`: the set is closed.
    fn help_with_fields(&mut self, mark: usize, fields: &[FieldType]) {
        let names: Vec<String> = fields.iter().filter_map(|field| field.name.as_deref()).map(|name| format!("`{name}`")).collect();
        if !names.is_empty() {
            self.state.diagnostics.help_since(mark, "E0186", &format!("its fields are {}", names.join(", ")));
        }
    }

    // ---- tuples ----------------------------------------------------------------------------

    /// `(a, b)`, `(a,)` and `()` (§1.2.4): a tuple of the items' types, each item checked against
    /// the matching field of `expected` when the position gives a tuple.
    pub(super) fn tuple_expression(&mut self, items: &[BodyExpressionId], expected: Option<&CheckedType>) -> Option<CheckedType> {
        if items.is_empty() {
            return Some(CheckedType::Unit);
        }
        let wanted: Option<&Vec<CheckedType>> = match expected {
            Some(CheckedType::Tuple(types)) if types.len() == items.len() => Some(types),
            _ => None,
        };
        let mut types = Vec::new();
        let (mut typed, mut ends) = (true, false);
        for (i, item) in items.iter().enumerate() {
            let ty = match wanted.and_then(|w| w.get(i)) {
                Some(want) => {
                    self.check(*item, want);
                    Some(want.clone())
                }
                None => self.infer(*item),
            };
            match ty {
                Some(ty) if ty.may_be_held() => types.push(ty),
                // a part that never gives a value leaves no tuple to give (§1.5.16)
                Some(CheckedType::Never) => ends = true,
                Some(ty) => match self.modules().template_part(*item) {
                    TemplatePart::Waits => types.push(ty),
                    TemplatePart::Untyped => typed = false,
                    TemplatePart::None => {
                        let file = self.file_of_expression(*item);
                        let span = self.state.design.expression_node(*item).span;
                        self.reference_held(file, span, &ty, "a part of a tuple");
                        typed = false;
                    }
                },
                None => typed = false,
            }
        }
        typed.then(|| if ends { CheckedType::Never } else { CheckedType::Tuple(types) })
    }

    // ---- arrays ----------------------------------------------------------------------------

    /// `[a, b, c]` (§1.2.5): one element type, taken from `expected` or from the first item that
    /// does not wait for another's type. An empty array has no element type of its own (`E0181`).
    pub(super) fn array_expression(&mut self, expr: BodyExpressionId, items: &[BodyExpressionId], expected: Option<&CheckedType>) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let element = match expected {
            Some(CheckedType::Array(element, _)) => Some((**element).clone()),
            _ => None,
        };
        let element = match (element, items) {
            (Some(element), _) => element,
            (None, []) => {
                self.coded(file, "E0181", span, "an empty array has no element type: write the type where it is used (§1.4.4)".to_string(), "element type unknown");
                return None;
            }
            (None, _) => {
                // an integer literal and `gnd`, a node of every continuous nature, wait for another's type
                let first = items.iter().copied().find(|i| !self.integer_literal_waits(*i) && !self.is_ground(*i)).unwrap_or(items[0]);
                // the elements meet in the element type (§1.2.11)
                let ty = self.infer(first).map(|found| self.opened(&found))?;
                // an array of templates is a value of the elaboration (§8.4.1, GAPS L88); an array of nodes is a connection (§8.1.10)
                // an array of arrays of nodes is a connection too (`[[a, b], [c, d]]`, §8.1.10)
                let nodes = ty.is_carrier_element() && matches!(ty.innermost(), CheckedType::Node(_));
                if !ty.may_be_held() && !nodes && !matches!(ty, CheckedType::Node(_)) {
                    let span = self.state.design.expression_node(first).span;
                    self.reference_held(file, span, &ty, "an element of an array");
                    return None;
                }
                for item in items.iter().filter(|i| **i != first) {
                    self.check(*item, &ty);
                }
                return Some(CheckedType::array(ty, items.len() as u64));
            }
        };
        let connects = self.state.values.connected_arrays.contains(&expr);
        for item in items {
            if connects { self.element_meets(*item, &element) } else { self.check(*item, &element) }
        }
        Some(CheckedType::array(element, items.len() as u64))
    }

    /// The element `item` of an array written at a port of nodes meets the element `element` of the port: a node of a
    /// compatible nature as it connects to a port of that nature (§4 rule 13, §8.1.10), an array of such nodes named there
    /// likewise. Every other element has the element type itself, as every element of an array written anywhere else has:
    /// an array keeps what each of its elements is.
    fn element_meets(&mut self, item: BodyExpressionId, element: &CheckedType) {
        if let Some((_, found)) = self.carriers().declared_port(item)
            && self.nodes_meet(element, &found)
        {
            self.infer(item);
            return;
        }
        self.check(item, element);
    }

    /// Whether `value` is `gnd` written, through parentheses.
    fn is_ground(&self, value: BodyExpressionId) -> bool {
        let design = self.state.design;
        let BodyExpressionKind::Path(path) = &design.expression_node(design.inside_parentheses(value)).kind else { return false };
        design.path_node(*path).segments.last().is_some_and(|segment| matches!(segment.resolution, PomResolution::Ground))
    }

    /// Whether `found` is nodes of the shape of `wanted`, each of a nature compatible with its.
    fn nodes_meet(&self, wanted: &CheckedType, found: &CheckedType) -> bool {
        match (wanted, found) {
            (CheckedType::Node(wanted), CheckedType::Node(found)) => NatureIdentity::compatible(self.state.design, *wanted, *found),
            (CheckedType::Array(wanted, length), CheckedType::Array(found, given)) => length == given && self.nodes_meet(wanted, found),
            _ => false,
        }
    }

    /// The type of `value`, connected to a port of `port`. In `[a, b]` written at a port of nodes each element meets the
    /// element of the port, whichever is written first, `gnd` included, and the array is of the port's type; every other
    /// value has its own type, one of another number of elements too, which the connection refuses by the shape.
    pub(in crate::types) fn found_at_port(&mut self, value: BodyExpressionId, port: &CheckedType) -> Option<CheckedType> {
        match self.written_at_node_port(value, port) {
            Some(found) => Some(found),
            None => self.infer(value),
        }
    }

    /// `value` checked as `[a, b]` written at a port of nodes, giving an array of the port's element type, of as many
    /// elements as are written, so that a port of another length refuses it by the shape and a port of a const length takes
    /// that length from it; `None`, with nothing done, for any other expression or port, and for an array that is wrong as a
    /// whole (of another shape inside, or every node of one nature the port does not take): it has its own type, as the same
    /// nodes named have, and the connection refuses it once.
    fn written_at_node_port(&mut self, value: BodyExpressionId, port: &CheckedType) -> Option<CheckedType> {
        let CheckedType::Array(element, _) = port else { return None };
        let written = self.state.design.inside_parentheses(value);
        let CheckedType::Node(nature) = port.innermost() else { return None };
        let nature = *nature;
        let (items, length) = self.written_elements(written)?;
        if length == Length::Fixed(0) {
            return None;
        }
        let mut natures = Vec::new();
        let shaped = items.iter().all(|item| self.written_in_shape(*item, element, &mut natures));
        let other = natures.first().is_some_and(|first| {
            natures.iter().all(|found| !NatureIdentity::compatible(self.state.design, nature, *found) && NatureIdentity::compatible(self.state.design, *first, *found))
        });
        if !shaped || other {
            return None;
        }
        let ty = self.type_as_written(written, port)?;
        self.mark_connected(written);
        self.check(value, &ty);
        Some(ty)
    }

    /// The type `wanted` with the lengths that `value` writes, or that the nodes it names have, in the place of its own: a port
    /// of const lengths takes each of them from it. `None` where nothing written says a length the port leaves open.
    fn type_as_written(&mut self, value: BodyExpressionId, wanted: &CheckedType) -> Option<CheckedType> {
        if let Some((_, found)) = self.carriers().declared_port(value) {
            return Some(Self::with_lengths_of(wanted, &found));
        }
        let (items, length) = self.written_elements(value)?;
        let CheckedType::Array(element, _) = wanted else { return None };
        let row = items.iter().find_map(|item| self.type_as_written(*item, element));
        let row = row.or_else(|| Self::has_fixed_lengths(element).then(|| (**element).clone()))?;
        Some(CheckedType::Array(Box::new(row), length))
    }

    /// Whether every length of `ty` is a number already.
    fn has_fixed_lengths(ty: &CheckedType) -> bool {
        match ty {
            CheckedType::Array(element, length) => matches!(length, Length::Fixed(_)) && Self::has_fixed_lengths(element),
            _ => true,
        }
    }

    /// `wanted` with the lengths of `found`, an array of the same depth.
    fn with_lengths_of(wanted: &CheckedType, found: &CheckedType) -> CheckedType {
        match (wanted, found) {
            (CheckedType::Array(wanted, _), CheckedType::Array(found, length)) => CheckedType::Array(Box::new(Self::with_lengths_of(wanted, found)), length.clone()),
            _ => wanted.clone(),
        }
    }

    /// Whether the nodes `value` writes or names have the shape of `wanted`, each node's nature collected into `natures`. A
    /// value that is no node (`gnd`, a number) says nothing of the shape: the element check judges it.
    fn written_in_shape(&mut self, value: BodyExpressionId, wanted: &CheckedType, natures: &mut Vec<DeclarationId>) -> bool {
        if let Some((_, found)) = self.carriers().declared_port(value) {
            return Self::nodes_in_shape(wanted, &found, natures);
        }
        let Some((items, written)) = self.written_elements(value) else { return true };
        let CheckedType::Array(element, length) = wanted else { return false };
        let other_length = matches!((length, &written), (Length::Fixed(wanted), Length::Fixed(given)) if wanted != given);
        !other_length && items.iter().all(|item| self.written_in_shape(*item, element, natures))
    }

    /// The elements `value` writes, through parentheses, and how many the array of them has: each of `[a, b]`, the one that
    /// `[x; N]` repeats, so that a repeat is judged as the same elements written out. `None` for any other expression, and
    /// for a repeat whose count is none (the check of the repeat says so).
    fn written_elements(&mut self, value: BodyExpressionId) -> Option<(Vec<BodyExpressionId>, Length)> {
        let written = self.state.design.inside_parentheses(value);
        match &self.state.design.expression_node(written).kind {
            BodyExpressionKind::Array(items) => Some((items.clone(), Length::Fixed(items.len() as u64))),
            BodyExpressionKind::ArrayRepeat { element, len } => {
                let (element, len) = (*element, *len);
                let file = self.file_of_expression(written);
                let length = self.constant_length(file, len).flatten()?;
                Some((vec![element], length))
            }
            _ => None,
        }
    }

    /// `written_in_shape` for the type `found` of a named value.
    fn nodes_in_shape(wanted: &CheckedType, found: &CheckedType, natures: &mut Vec<DeclarationId>) -> bool {
        match (wanted, found) {
            (CheckedType::Node(_), CheckedType::Node(found)) => {
                natures.push(*found);
                true
            }
            (CheckedType::Array(wanted, length), CheckedType::Array(found, given)) => (length == given || !matches!(length, Length::Fixed(_))) && Self::nodes_in_shape(wanted, found, natures),
            (CheckedType::Node(_), CheckedType::Array(..)) | (CheckedType::Array(..), CheckedType::Node(_)) => false,
            _ => true,
        }
    }

    /// Records that the array written `array`, and every array written in it, connects its elements.
    fn mark_connected(&mut self, array: BodyExpressionId) {
        let items = match &self.state.design.expression_node(array).kind {
            BodyExpressionKind::Array(items) => items.clone(),
            BodyExpressionKind::ArrayRepeat { element, .. } => vec![*element],
            _ => return,
        };
        self.state.values.connected_arrays.insert(array);
        for item in items {
            let written = self.state.design.inside_parentheses(item);
            self.mark_connected(written);
        }
    }

    /// `[x; N]` (§1.2.5): `x` is `Copy`; `N` a const expression the checker folds or evaluates, else `E0188`
    /// naming it, an array length being of row 1 of T1, and `E0180` for what is no integer.
    pub(super) fn array_repeat(&mut self, expr: BodyExpressionId, element: BodyExpressionId, len: BodyExpressionId, expected: Option<&CheckedType>) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let ty = match expected {
            Some(CheckedType::Array(want, _)) => {
                if self.state.values.connected_arrays.contains(&expr) {
                    self.element_meets(element, want);
                } else {
                    self.check(element, want);
                }
                Some((**want).clone())
            }
            _ => self.infer(element),
        };
        // `[x; N + 1]`: a length over const parameters is generic, folded at an instantiation (§3.8.3)
        let Some(length) = self.constant_length(file, len)? else {
            self.repeat_not_folded(file, len);
            return None;
        };
        // the elaborator evaluates the count, a lone `N` or `T::WIDTH` too, and reads the type the check gave it
        if matches!(length, Length::Generic(ConstTerm::Param(_) | ConstTerm::Width(_))) {
            self.type_deferred(file, len);
        }
        // the count of a repeat is an array length, so a param it reads is structural (Appendix B.2.1, row 1 †)
        self.state.positions.note_structural_read(len);
        if matches!(length, Length::Generic(ConstTerm::Expression(_))) {
            // a `let` of the module it names may read a value of the run: the judge of the row says so (`E0188`)
            self.state.positions.note(len, 1, "the length of an array");
        }
        let ty = ty?;
        Some(CheckedType::Array(Box::new(ty), length))
    }

    /// The count `count` of an array repeat gives no length: `E0188` for an integer (Appendix B.2.1, row 1), `E0180` for what is no
    /// integer.
    fn repeat_not_folded(&mut self, file: FileId, count: BodyExpressionId) {
        let what = self.expression_name(count);
        if self.infer(count).is_some_and(|found| found.is_integer()) {
            self.state.positions.note(count, 1, "the length of an array");
            let message = format!("the length of an array is a constant, and {what} is not one the checker folds (§1.2.5)");
            self.checker.does_not_fold(file, "E0188", count, message, "not a constant");
        } else {
            let span = self.state.design.expression_node(count).span;
            self.mismatch_text(file, span, "a constant array length", &what);
        }
    }

    /// `e[i]` reads an element of an array (§1.5.9); an index is
    /// any integer type.
    pub(super) fn index_expression(&mut self, expr: BodyExpressionId, base: BodyExpressionId, index: BodyExpressionId) -> Option<CheckedType> {
        if matches!(self.state.design.expression_node(index).kind, BodyExpressionKind::Range { .. }) {
            return self.range_index(expr, base, index);
        }
        let file = self.file_of_expression(expr);
        let found = self.infer(base);
        self.integer_index(index);
        let found = found?;
        let element = match &found {
            CheckedType::Array(element, _) => (**element).clone(),
            other => {
                let span = self.state.design.expression_node(base).span;
                self.checker.mismatch_text(file, span, "an array", &other.name(self.checker.state.design));
                return None;
            }
        };
        // a node is hardware, named at elaboration wherever it is read (Appendix B.2.1, row 4)
        if matches!(element.innermost(), CheckedType::Node(_)) {
            self.state.positions.note_chosen_index(index, "the index of an array of nodes");
        }
        Some(element)
    }

    /// An index or a bound of a range: any integer type (§1.5.9).
    pub(in crate::types) fn integer_index(&mut self, index: BodyExpressionId) {
        match self.infer(index) {
            Some(ty) if ty.is_integer() => {}
            Some(other) => {
                let file = self.file_of_expression(index);
                let span = self.state.design.expression_node(index).span;
                self.checker.mismatch_text(file, span, "an integer type", &other.name(self.checker.state.design));
            }
            None => {}
        }
    }

    /// The name of a const expression for a message: a path as written, else a plain word.
    pub(in crate::types) fn expression_name(&self, expr: BodyExpressionId) -> String {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Path(path) => {
                let segments: Vec<&str> = self.state.design.path_node(*path).segments.iter().map(|s| s.name.text.as_str()).collect();
                format!("`{}`", segments.join("::"))
            }
            BodyExpressionKind::Parenthesized(inner) => self.expression_name(*inner),
            _ => "this expression".to_string(),
        }
    }
}
