//! Stage 8: structural checks over declarations alone, with no types and no
//! const evaluation: the shape of an `extern` module (`E0370`) and its ABI string (`E0371`), the body rule
//! of functions and `extern "intrinsic"` outside `std` (`E0125`), the fields of a nature (`E0201`) and the declaration
//! rules of a bundle (`E0260`, `E0261`, `E0262`, `E0264`, §7). Runs after classification: a value input is
//! a port the classifier made one.

use super::super::body::{GenericArgumentNode, GenericArgumentsNode, BodyTypeKind};
use super::super::declaration::{DeclarationKind, Direction, FieldData, FnData, FnParamData, DeclaredFieldsForm};
use super::super::Design;
use super::super::ids::{DeclarationId, FileId, BodyTypeId};
use super::super::resolution::{NatureKind, PortKind, PomResolution};
use super::privilege::StdPrivilege;
use super::super::language_items::{LanguageItem, PrimitiveType};
use crate::msl::ast::Literal;
use crate::msl::{Diagnostic, Span};

/// The structural checks over declarations alone, for one design.
pub(super) struct DeclarationShapeCheck<'design> {
    design: &'design Design,
}

impl<'design> DeclarationShapeCheck<'design> {
    /// The checks over `design`.
    pub(super) fn new(design: &'design Design) -> Self {
        DeclarationShapeCheck { design }
    }

    /// Every structural error of the design, in declaration order.
    pub(super) fn run(&self) -> Vec<(FileId, Diagnostic)> {
        let design = self.design;
        let mut out = Vec::new();
        let bundles = BundleShape::new(design);
        let privilege = StdPrivilege::new(design);
        for i in 0..design.declaration_count() {
            let id = DeclarationId(i as u32);
            let data = design.declaration_data(id);
            bundles.check(id, &mut out);
            if privilege.is_written_outside_std(id) {
                privilege.report(id, &mut out);
                continue;
            }
            match &data.kind {
                DeclarationKind::Module(m) if m.is_intrinsic() => self.intrinsic_module(id, &mut out),
                DeclarationKind::Module(m) if m.abi.is_some() => self.extern_module(id, &mut out),
                DeclarationKind::Struct(s) if s.abi.is_some() => self.extern_struct(id, &mut out),
                DeclarationKind::Fn(f) if self.abi_fault(f, &data.children).is_some() => {
                    if let (Some(message), Some(name)) = (self.abi_fault(f, &data.children), &data.name) {
                        out.push((data.file, Diagnostic::new("E0125", message.to_string(), name.span, "here")));
                    }
                }
                DeclarationKind::Fn(f) => {
                    let in_trait = data.parent.is_some_and(|p| matches!(design.declaration_data(p).kind, DeclarationKind::Trait(_)));
                    let message = match (f.abi.is_some(), f.body.is_some()) {
                        (true, true) => Some("an `extern` function cannot have a body"),
                        (false, false) if !in_trait => Some("this function has no body; only an `extern` function or a trait item may omit it"),
                        _ => None,
                    };
                    if let (Some(message), Some(name)) = (message, &data.name) {
                        out.push((data.file, Diagnostic::new("E0125", message.to_string(), name.span, "here")));
                    }
                }
                DeclarationKind::Nature(_) if design.nature_kind_while_resolving(id) == NatureKind::Invalid => {
                    if let Some(name) = &data.name {
                        let message = format!("nature `{}` implements both `Discrete<V>` and `Potential<Q>`, neither, one of them twice, or `Flow<Q>` without `Potential<Q>`: it implements `Discrete<V>` or `Potential<Q>` once, and `Flow<Q>` at most once and only with `Potential<Q>` (§4 rule 1)", name.text);
                        out.push((data.file, Diagnostic::new("E0201", message, name.span, "invalid nature")));
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Why the ABI of the function `function`, with the parameters among `children`, is not one (§3 rule 10, `E0125`):
    /// a function takes `"C"` or `"intrinsic"`, and an `extern "C" fn` takes and returns `bool`, integer and float
    /// scalars only. `None` for a function with no ABI or an allowed one.
    fn abi_fault(&self, function: &FnData, children: &[DeclarationId]) -> Option<&'static str> {
        let abi = function.abi.as_ref()?;
        if abi.is_intrinsic_abi() {
            return None;
        }
        if !abi.is_c_abi() {
            return Some("a function takes the ABI `\"C\"` or `\"intrinsic\"`");
        }
        let parameters = children.iter().filter_map(|child| match &self.design.declaration_data(*child).kind {
            DeclarationKind::FnParam(FnParamData::Named { value_type }) => Some(Some(*value_type)),
            DeclarationKind::FnParam(_) => Some(None),
            _ => None,
        });
        let scalar = parameters.chain(function.return_type.map(Some)).all(|written| written.is_some_and(|ty| self.is_scalar(ty)));
        (!scalar).then_some("an `extern \"C\" fn` takes and returns `bool`, integer and float scalars only")
    }

    /// Whether the written type `ty` is `bool`, an integer or a float.
    fn is_scalar(&self, ty: BodyTypeId) -> bool {
        let design = self.design;
        let BodyTypeKind::Path(path) = &design.type_node(ty).kind else { return false };
        let Some(segment) = design.path_node(*path).segments.last() else { return false };
        matches!(design.language_items().primitive(segment.resolution), Some(PrimitiveType::Bool | PrimitiveType::Number { .. }))
    }

    /// §8.5.8: an `extern "intrinsic"` module is a core module, declared in `std` only (`E0125`); its ports and result are its
    /// signature and its body is empty (`E0370`), the simulator providing it.
    fn intrinsic_module(&self, module: DeclarationId, out: &mut Vec<(FileId, Diagnostic)>) {
        let design = self.design;
        let data = design.declaration_data(module);
        let DeclarationKind::Module(m) = &data.kind else { return };
        let mut report = |span, message: String, label: &str| out.push((data.file, Diagnostic::new("E0370", message, span, label.to_string())));
        if let Some(result) = m.result {
            report(design.expression_node(result).span, "an `extern \"intrinsic\"` module has no body: the simulator provides its result".to_string(), "result");
        }
        for child in &data.children {
            let item = design.declaration_data(*child);
            match &item.kind {
                DeclarationKind::GenericParam(_) | DeclarationKind::Port(_) | DeclarationKind::Error => {}
                other => report(item.span, format!("an `extern \"intrinsic\"` module has an empty body, not a `{}`", other.label()), "not a port"),
            }
        }
    }

    /// §3 rule 10: a struct takes the ABI `"intrinsic"` alone, in `std` alone, and is written `;` with no field, the core
    /// providing its layout (`E0125`).
    fn extern_struct(&self, structure: DeclarationId, out: &mut Vec<(FileId, Diagnostic)>) {
        let data = self.design.declaration_data(structure);
        let (DeclarationKind::Struct(s), Some(name)) = (&data.kind, &data.name) else { return };
        let message = if !s.is_intrinsic() {
            "a struct accepts the ABI string `\"intrinsic\"` alone"
        } else if s.form != DeclaredFieldsForm::Unit {
            "an `extern \"intrinsic\"` struct has no fields: the core provides its layout"
        } else {
            return;
        };
        out.push((data.file, Diagnostic::new("E0125", message.to_string(), name.span, "here")));
    }

    /// §8.5.7: an extern module lists params only, has no result and no value input; §8.5.8: its ABI string is one of
    /// the closed set (`E0371`).
    fn extern_module(&self, module: DeclarationId, out: &mut Vec<(FileId, Diagnostic)>) {
        let design = self.design;
        let data = design.declaration_data(module);
        let DeclarationKind::Module(m) = &data.kind else { return };
        if let Some(abi) = m.abi.as_ref().filter(|abi| !abi.str_value().is_some_and(|text| Literal::MODULE_ABIS.contains(&text.as_str()))) {
            let message = "an extern module names the ABI `\"osdi\"` or `\"cosim\"` (§8.5.8): the set is closed".to_string();
            out.push((data.file, Diagnostic::new("E0371", message, abi.span.0, "unknown ABI string")));
        }
        let mut report = |span, message: String, label: &str| out.push((data.file, Diagnostic::new("E0370", message, span, label.to_string())));
        if let Some(ret) = m.return_type {
            report(design.type_node(ret).span, "an `extern` module has no result".to_string(), "result type");
        }
        for child in &data.children {
            let item = design.declaration_data(*child);
            match &item.kind {
                DeclarationKind::GenericParam(_) | DeclarationKind::Param(_) | DeclarationKind::Error => {}
                DeclarationKind::Port(p) if p.kind == PortKind::ValueInput => report(item.span, "an `extern` module has no value input".to_string(), "value input"),
                DeclarationKind::Port(_) => {}
                other => report(item.span, format!("an `extern` module lists params only, not a `{}`", other.label()), "not a param"),
            }
        }
    }
}

/// What a declared type is made of, for the bundle rules of §7.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TypeShape {
    /// A carrier: a nature, or a `Nature`-bounded generic, under arrays and `flip`.
    Carrier,
    /// A bundle: a `struct` the classification flagged.
    Bundle,
    /// A value: a builtin, a struct or enum that is no bundle, a tuple, a slice or a reference.
    Value,
    /// Unresolved or not yet known: no rule of §7 applies, an earlier error already speaks.
    Unknown,
}

/// §7 rule 1: the declaration rules of a bundle that need no types and no const evaluation. A
/// `struct` with a carrier field (directly or through a bundle field) is a bundle, and every one
/// of its fields is a carrier, an array of carriers or a bundle.
struct BundleShape<'design> {
    /// The classified design the rules read.
    design: &'design Design,
}

impl<'design> BundleShape<'design> {
    /// The rules over `design`.
    fn new(design: &'design Design) -> Self {
        BundleShape { design }
    }

    /// Every bundle rule that applies to the declaration `decl`.
    fn check(&self, decl: DeclarationId, out: &mut Vec<(FileId, Diagnostic)>) {
        let data = self.design.declaration_data(decl);
        if matches!(data.kind, DeclarationKind::Struct(_)) {
            self.check_field_defaults(decl, out);
        }
        if let DeclarationKind::Struct(s) = &data.kind
            && s.bundle == Some(true)
        {
            self.check_fields_are_carriers(decl, out);
            self.check_field_directions(decl, out);
            self.check_nested_directions(decl, out);
        }
        if let DeclarationKind::Port(port) = &data.kind
            && port.kind == PortKind::Bundle
            && port.direction == Some(Direction::Out)
        {
            self.report_port_out(decl, out);
        }
        if let Some(ty) = self.design.declared_type(decl) {
            self.check_flip(data.file, ty, out);
            self.check_nature_argument(data.file, ty, out);
        }
        self.check_value_position(decl, out);
        self.check_carried_value(decl, out);
    }

    /// §7 rule 9: a bundle has no value, so it is no value type of a discrete nature (`impl Discrete<Stream> for N`).
    fn check_carried_value(&self, decl: DeclarationId, out: &mut Vec<(FileId, Diagnostic)>) {
        let data = self.design.declaration_data(decl);
        let DeclarationKind::Impl(implementation) = &data.kind else { return };
        let Some(last) = implementation.trait_.and_then(|path| self.design.path_node(path).segments.last()) else { return };
        let discrete = self.design.language_items().declaration(LanguageItem::DiscreteCapability);
        if !matches!(last.resolution, PomResolution::Declaration(d) if Some(d) == discrete) {
            return;
        }
        let Some(GenericArgumentsNode::Angle { arguments, .. }) = &last.arguments else { return };
        for argument in arguments {
            let GenericArgumentNode::Type(carried) = argument else { continue };
            if self.shape_of(*carried) == TypeShape::Bundle {
                let message = "a bundle is not a value, so it is no value type of a nature (§7 rule 9)";
                out.push((data.file, Diagnostic::new("E0264", message, self.design.type_node(*carried).span, "a bundle used as a value")));
            }
        }
    }

    /// What `ty` is made of.
    fn shape_of(&self, ty: BodyTypeId) -> TypeShape {
        if self.design.is_carrier_type(ty) {
            return TypeShape::Carrier;
        }
        match self.design.type_resolution(ty) {
            PomResolution::Declaration(d) if matches!(&self.design.declaration_data(d).kind, DeclarationKind::Struct(s) if s.bundle == Some(true)) => TypeShape::Bundle,
            PomResolution::Declaration(d) if self.design.has_unresolved_bound(d) => TypeShape::Unknown,
            PomResolution::Declaration(_) | PomResolution::PreludeFamily { .. } | PomResolution::Ground => TypeShape::Value,
            PomResolution::Unresolved | PomResolution::Deferred(_) => match &self.design.type_node(self.design.peel_type(ty)).kind {
                BodyTypeKind::Tuple(_) => TypeShape::Value,
                _ => TypeShape::Unknown,
            },
        }
    }

    /// The name and the name's span of a field (a tuple field has none: its whole span).
    fn field_name(&self, field: DeclarationId) -> (String, Span) {
        let data = self.design.declaration_data(field);
        match &data.name {
            Some(name) => (name.text.clone(), name.span),
            None => ("(unnamed)".to_string(), data.span),
        }
    }

    /// §7 rule 1: a bundle holds carriers, arrays of carriers and bundles only. A field of a value
    /// type is `E0260`, naming it and a field that is a carrier.
    fn check_fields_are_carriers(&self, bundle: DeclarationId, out: &mut Vec<(FileId, Diagnostic)>) {
        let data = self.design.declaration_data(bundle);
        let typed: Vec<(DeclarationId, TypeShape)> = data
            .children
            .iter()
            .filter(|c| matches!(self.design.declaration_data(**c).kind, DeclarationKind::Field(_)))
            .filter_map(|c| self.design.declared_type(*c).map(|ty| (*c, self.shape_of(ty))))
            .collect();
        let Some(carrier) = typed.iter().find(|(_, shape)| matches!(shape, TypeShape::Carrier | TypeShape::Bundle)) else { return };
        let (carrier_name, _) = self.field_name(carrier.0);
        let bundle_name = data.name.as_ref().map_or("", |n| n.text.as_str());
        for (field, _) in typed.iter().filter(|(_, shape)| *shape == TypeShape::Value) {
            let (name, span) = self.field_name(*field);
            let message = format!("the bundle `{bundle_name}` mixes the carrier field `{carrier_name}` with the value field `{name}` (§7 rule 1)");
            out.push((data.file, Diagnostic::new("E0260", message, span, "a value field in a bundle")));
        }
    }

    /// The fields of a bundle struct: the field declaration and its data.
    fn fields_of(&self, bundle: DeclarationId) -> impl Iterator<Item = (DeclarationId, &'design FieldData)> + use<'design, '_> {
        self.design.declaration_data(bundle).children.iter().filter_map(|c| match &self.design.declaration_data(*c).kind {
            DeclarationKind::Field(f) => Some((*c, f)),
            _ => None,
        })
    }

    /// §7 rule 2: a field of a one-driver nature (a discrete nature with no `impl Resolve`) has `in` or
    /// `out`; a field of any other nature has none. A field of a generic or an invalid nature is
    /// not judged, and the directions of a nested bundle are `E0262`'s concern.
    fn check_field_directions(&self, bundle: DeclarationId, out: &mut Vec<(FileId, Diagnostic)>) {
        let file = self.design.declaration_data(bundle).file;
        for (field, data) in self.fields_of(bundle) {
            if self.shape_of(data.value_type) != TypeShape::Carrier {
                continue;
            }
            let Some(nature) = self.design.nature_of(data.value_type) else { continue };
            let DeclarationKind::Nature(_) = &self.design.declaration_data(nature).kind else { continue };
            let nature_kind = self.design.nature_kind_while_resolving(nature);
            let (name, span) = self.field_name(field);
            let resolved = self.design.is_resolved_nature_while_resolving(nature);
            let message = match (nature_kind, data.direction) {
                (NatureKind::Discrete, None) if !resolved => format!("the field `{name}` is of a one-driver nature and needs `in` or `out` (§7 rule 2)"),
                (NatureKind::Discrete, Some(_)) if resolved => {
                    format!("the field `{name}` is of a resolved nature and takes no direction (§7 rule 2)")
                }
                (NatureKind::Conservative | NatureKind::SignalFlow, Some(_)) => {
                    format!("the field `{name}` is not of a one-driver nature and takes no direction (§7 rule 2)")
                }
                _ => continue,
            };
            out.push((file, Diagnostic::new("E0261", message, span, "a misplaced or missing direction")));
        }
    }

    /// §7 rule 10, stated for the field: the initial value of a carrier is written at its declaration, and a directed field of a
    /// bundle is the declaration of the carrier it becomes on the side that drives it (the producer for `out`, the `flip` consumer
    /// for `in`). So `= value` belongs to an `in` or `out` carrier field of a bundle; on any other field (a field of a value
    /// `struct`, a nested bundle, a field with no direction) it is `E0261`.
    fn check_field_defaults(&self, decl: DeclarationId, out: &mut Vec<(FileId, Diagnostic)>) {
        let data = self.design.declaration_data(decl);
        let bundle = matches!(&data.kind, DeclarationKind::Struct(s) if s.bundle == Some(true));
        for (field, written) in self.fields_of(decl) {
            if written.initial_value.is_none() || (bundle && written.direction.is_some() && self.shape_of(written.value_type) == TypeShape::Carrier) {
                continue;
            }
            let (name, span) = self.field_name(field);
            let message = format!("the field `{name}` has an initial value, which only an `in` or `out` carrier field of a bundle takes: it is the value of the carrier on the side that drives the field (§7 rule 10)");
            out.push((data.file, Diagnostic::new("E0261", message, span, "an initial value on a field that is no directed carrier")));
        }
    }

    /// §7 rule 5: a field whose type is a bundle takes `flip` to reverse it and no `in` or `out`.
    fn check_nested_directions(&self, bundle: DeclarationId, out: &mut Vec<(FileId, Diagnostic)>) {
        let file = self.design.declaration_data(bundle).file;
        for (field, data) in self.fields_of(bundle) {
            if data.direction.is_some() && self.shape_of(data.value_type) == TypeShape::Bundle {
                let (name, span) = self.field_name(field);
                let message = format!("the field `{name}` is a bundle and takes no `in` or `out`; write `flip` to reverse it (§7 rule 5)");
                out.push((file, Diagnostic::new("E0262", message, span, "a direction on a nested bundle")));
            }
        }
    }

    /// §7 rule 6: `out` on a bundle port is an error; the observer view is `in`, the producer none.
    fn report_port_out(&self, port: DeclarationId, out: &mut Vec<(FileId, Diagnostic)>) {
        let data = self.design.declaration_data(port);
        let span = data.name.as_ref().map_or(data.span, |n| n.span);
        let name = data.name.as_ref().map_or("", |n| n.text.as_str());
        let message = format!("the bundle port `{name}` takes no `out`: the producer view has no direction and `in` is the observer view (§7 rule 6)");
        out.push((data.file, Diagnostic::new("E0262", message, span, "`out` on a bundle port")));
    }

    /// §7 rule 6: `flip` applies to a bundle type only. A type under arrays that is flipped and is
    /// neither a bundle nor unknown is `E0262` at the `flip` type.
    fn check_flip(&self, file: FileId, mut ty: BodyTypeId, out: &mut Vec<(FileId, Diagnostic)>) {
        while let BodyTypeKind::Array { element: elem, .. } = &self.design.type_node(ty).kind {
            ty = *elem;
        }
        let BodyTypeKind::Flip(inner) = &self.design.type_node(ty).kind else { return };
        if matches!(self.shape_of(*inner), TypeShape::Bundle | TypeShape::Unknown) {
            return;
        }
        let message = "`flip` applies to a bundle type only (§7 rule 6)";
        out.push((file, Diagnostic::new("E0262", message, self.design.type_node(ty).span, "not a bundle")));
    }

    /// §7 rule 9 and rule 10: a bundle is not a value, so it is no param type (`E0321`) and has no initial value as a signal or a
    /// port (`E0264`). A function takes and returns one as a reference.
    fn check_value_position(&self, decl: DeclarationId, out: &mut Vec<(FileId, Diagnostic)>) {
        let data = self.design.declaration_data(decl);
        let name = data.name.as_ref().map_or("", |n| n.text.as_str());
        let (code, span, message) = match &data.kind {
            // a param of bundle type is a bound param value of T1 row 8, whose content stage must be at most `param` (§7 rule 9)
            DeclarationKind::Param(p) if self.shape_of(p.value_type) == TypeShape::Bundle => {
                ("E0321", data.name.as_ref().map_or(data.span, |n| n.span), format!("the param `{name}` is a bundle, which is no param value: a bundle is passed by a port (§7 rule 9)"))
            }
            DeclarationKind::Signal(s) if s.initial_value.is_some() && self.shape_of(s.value_type) == TypeShape::Bundle => {
                let init = s.initial_value.map_or(data.span, |init| self.design.expression_node(init).span);
                ("E0264", init, format!("the bundle signal `{name}` has no initial value; a field's comes from its driver (§7 rule 10)"))
            }
            DeclarationKind::Port(p) if p.kind == PortKind::Bundle && p.default.is_some() => {
                let default = p.default.map_or(data.span, |default| self.design.expression_node(default).span);
                ("E0264", default, format!("the bundle port `{name}` has no initial value; a field's comes from its driver (§7 rule 10)"))
            }
            _ => return,
        };
        out.push((data.file, Diagnostic::new(code, message, span, "a bundle used as a value")));
    }

    /// §7 rule 9: a bundle is no type argument of a nature (`Bit<Stream>`), at any depth of the
    /// declared type.
    fn check_nature_argument(&self, file: FileId, ty: BodyTypeId, out: &mut Vec<(FileId, Diagnostic)>) {
        let node = self.design.type_node(ty);
        match &node.kind {
            BodyTypeKind::Array { element: elem, .. } | BodyTypeKind::Flip(elem) | BodyTypeKind::Optional(elem) => self.check_nature_argument(file, *elem, out),
            BodyTypeKind::Tuple(items) => items.iter().for_each(|item| self.check_nature_argument(file, *item, out)),
            BodyTypeKind::Path(path) => {
                let Some(last) = self.design.path_node(*path).segments.last() else { return };
                let Some(GenericArgumentsNode::Angle { arguments: args, .. }) = &last.arguments else { return };
                let of_nature = matches!(last.resolution, PomResolution::Declaration(d) if matches!(self.design.declaration_data(d).kind, DeclarationKind::Nature(_)));
                for arg in args {
                    let GenericArgumentNode::Type(arg) = arg else { continue };
                    if of_nature && self.shape_of(*arg) == TypeShape::Bundle {
                        let message = "a bundle is not a value, so it is no type argument of a nature (§7 rule 9)";
                        out.push((file, Diagnostic::new("E0264", message, self.design.type_node(*arg).span, "a bundle used as a value")));
                    }
                    self.check_nature_argument(file, *arg, out);
                }
            }
            BodyTypeKind::FnPointer { .. } | BodyTypeKind::Infer => {}
        }
    }
}
