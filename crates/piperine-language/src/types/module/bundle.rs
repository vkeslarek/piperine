//! Bundle connections and the places a bundle is no value (spec part II §7 rules 8, 9 and 14). A bundle port of a placement takes a bundle carrier of the same `struct` (each field joins the
//! field of the same name, §7 rule 14) or a literal `Cell { wl: w, bl: b }` that names every field once. A field of a
//! literal is a carrier or a node of the field's nature (`E0263`), a bundle of another `struct` does not connect
//! (`E0251`), and a bundle read as a value, or a literal written anywhere but a connection, is `E0264`.

use super::ModuleTyping;
use crate::types::carrier::nature_identity::NatureIdentity;
use crate::types::{CheckedType, Nominal};
use crate::msl::ast::Direction;
use crate::msl::Span;
use crate::pom::{BundleLeaf, BundleView, BundlePlace, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, BodyTypeKind, FileId, PomResolution, StructClass};

impl ModuleTyping<'_, '_> {
    /// The argument `arg` of a placement at the bundle port `port`: a bundle carrier of the port's `struct`, or a literal.
    pub(super) fn connect_bundle(&mut self, arg: BodyExpressionId, port: DeclarationId) {
        let (file, span) = (self.file_of_expression(arg), self.state.design.expression_node(arg).span);
        if let BodyExpressionKind::Struct { fields, class: StructClass::BundleLiteral, path } = self.state.design.expression_node(self.state.design.inside_parentheses(arg)).kind.clone() {
            if self.literal_names(path) != self.bundle_struct_of(port) {
                let message = format!("a literal of `{}` is connected to a port of `{}` (§7 rule 8)", self.struct_name(self.literal_names(path)), self.struct_name(self.bundle_struct_of(port)));
                self.coded(file, "E0251", span, message, "bundle of another type");
                return;
            }
            if self.bundle_port_type(port).is_none_or(|expected| self.literal_is_of(arg, &expected)) {
                self.connect_literal(&fields, port, "", file);
            }
            return;
        }
        let Some(sources) = self.connected_bundles(arg, self.drives_a_field(port)) else {
            let message = "a bundle port takes a bundle carrier or a literal of the bundle (§7 rule 8)".to_string();
            self.coded(file, "E0264", span, message, "not a bundle");
            self.expressions().infer(arg);
            return;
        };
        for source in sources {
            self.connect_source(&source, port, arg);
        }
    }

    /// The bundle `source`, which the argument `arg` of a placement names, at the bundle port `port`.
    fn connect_source(&mut self, source: &BundlePlace, port: DeclarationId, arg: BodyExpressionId) {
        let (file, span) = (self.file_of_expression(arg), self.state.design.expression_node(arg).span);
        self.element_indexes(source);
        if self.bundle_struct_of(source.declaration) != self.bundle_struct_of(port) {
            let message = format!("a bundle `{}` is connected to a port of `{}` (§7 rule 14)", self.struct_name(self.bundle_struct_of(source.declaration)), self.struct_name(self.bundle_struct_of(port)));
            self.coded(file, "E0251", span, message, "bundle of another type");
            return;
        }
        // an array of bundles connects to an array of as many levels (§7 rule 11); the lengths agree field by field
        if self.state.design.open_levels(source) != self.state.design.element_levels(port) {
            let message = "an array of bundles is connected to an array of another length, or to a single bundle (§7 rule 11)".to_string();
            self.coded(file, "E0251", span, message, "bundle of another shape");
            return;
        }
        self.connect_fields(source, port, "", arg, file, span);
    }

    /// The argument `arg` of a placement through a template at a bundle input `ty` of its `Fn` bound (§8.4.5): a bundle carrier of
    /// that `struct` in the bound's view `view`, or a literal of it whose fields are carriers or nodes of the fields' natures; a field the
    /// template drives is handed over by the view, not by the direction the `struct` writes. A named bundle has the arguments of the
    /// bound's (`Q<u8>`), as one at a port has (§7 rule 14).
    pub(in crate::types) fn connect_bundle_input(&mut self, arg: BodyExpressionId, ty: &CheckedType, view: BundleView, position: usize) {
        let (file, span) = (self.file_of_expression(arg), self.state.design.expression_node(arg).span);
        let CheckedType::Struct(nominal) = ty else { return };
        let wanted = Some(nominal.declaration);
        if let BodyExpressionKind::Struct { fields, class: StructClass::BundleLiteral, path } = self.state.design.expression_node(self.state.design.inside_parentheses(arg)).kind.clone() {
            if self.literal_names(path) != wanted {
                let message = format!("a literal of `{}` is connected to the input {} of `{}` (§7 rule 8)", self.struct_name(self.literal_names(path)), position + 1, self.struct_name(wanted));
                self.coded(file, "E0251", span, message, "bundle of another type");
                return;
            }
            if !self.literal_is_of(arg, ty) {
                return;
            }
            for field in &fields {
                self.connect_input_field(nominal, view, field, file);
            }
            return;
        }
        let drives = self.view_drives_a_field(nominal.declaration, view);
        let Some(sources) = self.connected_bundles(arg, drives) else {
            self.coded(file, "E0264", span, "a bundle input takes a bundle carrier or a literal of the bundle (§7 rule 8)".to_string(), "not a bundle");
            return;
        };
        for source in sources {
            if self.bundle_struct_of(source.declaration) != wanted || self.state.design.open_levels(&source) != 0 {
                let message = format!("a bundle of another type or shape is connected to the input {} of `{}` (§7 rule 14)", position + 1, self.struct_name(wanted));
                self.coded(file, "E0251", span, message, "bundle of another type");
                return;
            }
            let given = self.declared_bundle_type(source.declaration).map(|given| given.innermost().clone());
            if let Some(given) = given.filter(|given| !given.fits(ty)) {
                let message = format!("a bundle `{}` is connected to the input {} of `{}` (§7 rule 14)", given.name(self.state.design), position + 1, ty.name(self.state.design));
                self.coded(file, "E0251", span, message, "bundle of another type");
                return;
            }
            self.element_indexes(&source);
            self.hand_over_fields(&source, nominal.declaration, view, arg, file, span);
        }
    }

    /// Whether `view` makes a field of the bundle `bundle` the template's to drive.
    fn view_drives_a_field(&self, bundle: DeclarationId, view: BundleView) -> bool {
        let design = self.state.design;
        design.declaration_data(bundle).children.iter().any(|child| match (&design.declaration_data(*child).kind, &design.declaration_data(*child).name) {
            (DeclarationKind::Field(field), Some(name)) => match design.bundle_struct_of_type(field.value_type) {
                Some(nested) => self.view_drives_a_field(nested, if matches!(design.type_node(field.value_type).kind, BodyTypeKind::Flip(_)) { view.flipped() } else { view }),
                None => design.direction_at(bundle, view, &name.text) == Some(Direction::Out),
            },
            _ => false,
        })
    }

    /// The fields of the bundle `source` that `view` makes the template's to drive are handed to it, as a placement hands them to
    /// the `out` ports of the module it names.
    fn hand_over_fields(&mut self, source: &BundlePlace, bundle: DeclarationId, view: BundleView, place: BodyExpressionId, file: FileId, span: Span) {
        for leaf in self.state.design.bundle_leaves(source.declaration).to_vec() {
            if leaf.nested || self.state.design.direction_at(bundle, view, &leaf.path) != Some(Direction::Out) {
                continue;
            }
            if !matches!(self.leaf_type(leaf.declaration).as_ref().map(CheckedType::innermost), Some(CheckedType::Carrier { .. })) {
                continue;
            }
            let element = self.carriers().element_of_place(&BundlePlace { declaration: leaf.declaration, ..source.clone() });
            self.hand_over_element(leaf.declaration, element, place, span, file);
        }
    }

    /// One field of a literal given to the input `bundle` of an `Fn` bound: a carrier or a node of the field's nature, under the
    /// arguments of the bundle, else `E0263`.
    fn connect_input_field(&mut self, bundle: &Nominal, view: BundleView, field: &BodyFieldInitializer, file: FileId) {
        let Some((declared, expected)) = self.bundle_field(bundle, &field.name.text) else { return };
        let DeclarationKind::Field(data) = self.state.design.declaration_data(declared).kind.clone() else { return };
        let given = self.carriers().declared_port(field.value);
        if given.is_none() && self.connects_written_array(field.value, &expected, view.field_direction(data.direction)) {
            return;
        }
        if !self.connects_reference(field.value, given.as_ref().map(|(_, found)| found), &expected) {
            self.literal_field_mismatch(file, field, &field.name.text, &format!("a carrier or node of `{}`", expected.name(self.state.design)));
            self.expressions().infer(field.value);
            return;
        }
        self.hand_over_given_field(given, field.value, view.field_direction(data.direction), file);
    }

    /// Every field of the bundle `port` at `prefix` joined to the field of the same name of the bundle (or element of an array of
    /// bundles) `source`.
    fn connect_fields(&mut self, source: &BundlePlace, port: DeclarationId, prefix: &str, place: BodyExpressionId, file: FileId, span: Span) {
        for leaf in self.state.design.bundle_leaves(port).to_vec() {
            if leaf.nested {
                continue;
            }
            let Some(rest) = leaf.path.strip_prefix(prefix) else { continue };
            let Some(from) = self.state.design.leaf_under(source.declaration, rest) else { continue };
            let given = BundlePlace { declaration: from, ..source.clone() };
            self.connect_leaf(&given, &leaf, place, file, span);
        }
    }

    /// One field: the leaf `target` of a port joined to `given`, the leaf of a bundle carrier at the element of an array of
    /// bundles it names; `place` the expression that names the bundle.
    fn connect_leaf(&mut self, given: &BundlePlace, target: &BundleLeaf, place: BodyExpressionId, file: FileId, span: Span) {
        let (Some(expected), Some(found)) = (self.placed_leaf_type(target.declaration), self.placed_type(given)) else { return };
        let same = match (expected.innermost(), found.innermost()) {
            (CheckedType::Node(wanted), CheckedType::Node(found_nature)) => NatureIdentity::compatible(self.state.design, *wanted, *found_nature) && Self::same_levels(&found, &expected),
            _ => found.fits(&expected),
        };
        if !same {
            let message = format!("the field `{}` of a bundle is `{}` and the port takes `{}` (§7 rule 14)", target.path, found.name(self.state.design), expected.name(self.state.design));
            self.coded(file, "E0251", span, message, "field of another type");
            return;
        }
        if matches!(&self.state.design.declaration_data(target.declaration).kind, DeclarationKind::Port(p) if p.direction == Some(Direction::Out)) && matches!(found.innermost(), CheckedType::Carrier { .. }) {
            let element = self.carriers().element_of_place(given);
            self.hand_over_element(given.declaration, element, place, span, file);
        }
    }

    /// Whether two types have the same array levels, each of a length that fits the other's (a node field compares its natures
    /// apart).
    fn same_levels(found: &CheckedType, expected: &CheckedType) -> bool {
        match (found, expected) {
            (CheckedType::Array(found, found_length), CheckedType::Array(wanted, wanted_length)) => found_length.fits(wanted_length) && Self::same_levels(found, wanted),
            (CheckedType::Array(..), _) | (_, CheckedType::Array(..)) => false,
            _ => true,
        }
    }

    /// The leaf a field of a bundle port or signal stands for and the type of what the chain names of it: the leaf's own
    /// carrier, node or array of them, or, at an element of an array of bundles (`rx[k].valid`), the element of the leaf's
    /// array (struct of arrays, design D12). The element indexes are typed as integers.
    pub(in crate::types) fn bundle_field_type(&mut self, place: &BundlePlace) -> Option<(DeclarationId, CheckedType)> {
        self.element_indexes(place);
        Some((place.declaration, self.placed_type(place)?))
    }

    /// The type of the leaf `place` at the elements its indexes name. A bundle written in generation is the array of its elements to
    /// a name outside its loops (§8.2.23), and so is each of its fields.
    fn placed_type(&mut self, place: &BundlePlace) -> Option<CheckedType> {
        let declared = self.leaf_type(place.declaration)?;
        self.generated_below(place.declaration, place.inside, declared).element_at(place.elements.len())
    }

    /// Types each element index of `place` as an integer, once (§1.5.9).
    pub(in crate::types) fn element_indexes(&mut self, place: &BundlePlace) {
        for index in &place.elements {
            if self.state.result.expressions[index.index()].is_none() {
                self.expressions().integer_index(*index);
            }
        }
    }

    /// The fields a literal names at `prefix`, each given to the leaf of the port of the same name: a carrier or a node of the
    /// field's nature, or a nested literal (§7 rule 8).
    fn connect_literal(&mut self, fields: &[BodyFieldInitializer], port: DeclarationId, prefix: &str, file: FileId) {
        for field in fields {
            let path = if prefix.is_empty() { field.name.text.clone() } else { format!("{prefix}.{}", field.name.text) };
            let Some(leaf) = self.state.design.bundle_leaves(port).iter().find(|leaf| leaf.path == path).cloned() else { continue };
            let value = self.state.design.inside_parentheses(field.value);
            match (self.state.design.expression_node(value).kind.clone(), leaf.nested) {
                (BodyExpressionKind::Struct { fields: inner, class: StructClass::BundleLiteral, .. }, true) => self.connect_literal(&inner, port, &path, file),
                (_, true) => {
                    let Some(sources) = self.connected_bundles(value, self.drives_a_field(port)) else {
                        self.literal_field_mismatch(file, field, &path, "a bundle of the field's type or a nested literal");
                        continue;
                    };
                    for source in sources {
                        self.element_indexes(&source);
                        self.connect_fields(&source, port, &format!("{path}."), value, file, field.span);
                    }
                }
                (_, false) => self.connect_literal_leaf(field, &leaf, file),
            }
        }
    }

    /// One field of a literal given to the leaf `leaf`: a carrier or a node of the leaf's nature, else `E0263`.
    fn connect_literal_leaf(&mut self, field: &BodyFieldInitializer, leaf: &BundleLeaf, file: FileId) {
        let Some(expected) = self.placed_leaf_type(leaf.declaration) else { return };
        let given = self.carriers().declared_port(field.value);
        let direction = match &self.state.design.declaration_data(leaf.declaration).kind {
            DeclarationKind::Port(port) => port.direction,
            _ => None,
        };
        if given.is_none() && self.connects_written_array(field.value, &expected, direction) {
            return;
        }
        if !self.connects_reference(field.value, given.as_ref().map(|(_, found)| found), &expected) {
            self.literal_field_mismatch(file, field, &leaf.path, &format!("a carrier or node of `{}`", expected.name(self.state.design)));
            self.expressions().infer(field.value);
            return;
        }
        self.hand_over_given_field(given, field.value, direction, file);
    }

    /// Hands `given`, the carrier or the whole array of carriers that `value` names for a field of a literal, to the module placed when
    /// that field is one it drives (§8.1.11).
    fn hand_over_given_field(&mut self, given: Option<(DeclarationId, CheckedType)>, value: BodyExpressionId, direction: Option<Direction>, file: FileId) {
        if let Some((decl, held)) = given
            && direction == Some(Direction::Out)
            && matches!(held.innermost(), CheckedType::Carrier { .. })
        {
            self.hand_over(decl, value, self.state.design.expression_node(value).span, file);
        }
    }

    /// `E0263`: the field `path` of a literal is not `what` (§7 rule 8).
    fn literal_field_mismatch(&mut self, file: FileId, field: &BodyFieldInitializer, path: &str, what: &str) {
        let message = format!("the field `{path}` of the bundle literal is not {what} (§7 rule 8)");
        self.coded(file, "E0263", field.span, message, "not a carrier of the field's nature");
    }

    /// The type of the bundle port `port` of the module being placed, under the arguments the placement gives.
    fn bundle_port_type(&mut self, port: DeclarationId) -> Option<CheckedType> {
        match &self.state.design.declaration_data(port).kind {
            DeclarationKind::Port(written) => self.generics().bundle_type_under_placement(written.value_type),
            _ => None,
        }
    }

    /// The type of the port leaf `leaf` of the module being placed, under the arguments the placement gives its generic parameters.
    fn placed_leaf_type(&mut self, leaf: DeclarationId) -> Option<CheckedType> {
        match &self.state.design.declaration_data(leaf).kind {
            DeclarationKind::Port(p) => self.generics().port_type_under_placement(p.value_type),
            _ => None,
        }
    }

    /// The type of the port or signal of a leaf: a node, a carrier or an array of them.
    fn leaf_type(&mut self, leaf: DeclarationId) -> Option<CheckedType> {
        match &self.state.design.declaration_data(leaf).kind {
            DeclarationKind::Port(p) => self.carriers().port_type(p.value_type),
            DeclarationKind::Signal(s) => self.carriers().port_type(s.value_type),
            _ => None,
        }
    }

    /// The `struct` a bundle port, signal or group is of.
    fn bundle_struct_of(&self, decl: DeclarationId) -> Option<DeclarationId> {
        let ty = match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Port(p) => p.value_type,
            DeclarationKind::Signal(s) => s.value_type,
            _ => return None,
        };
        match self.state.design.type_resolution(ty) {
            PomResolution::Declaration(decl) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Struct(_)) => Some(decl),
            _ => None,
        }
    }

    /// The `struct` a literal's path names.
    pub(in crate::types) fn literal_names(&self, path: crate::pom::PathId) -> Option<DeclarationId> {
        match self.state.design.path_node(path).segments.last().map(|s| s.resolution) {
            Some(PomResolution::Declaration(decl)) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Struct(_)) => Some(decl),
            _ => None,
        }
    }

    /// The name of the `struct` `decl`.
    pub(super) fn struct_name(&self, decl: Option<DeclarationId>) -> String {
        decl.and_then(|d| self.state.design.declaration_data(d).name.as_ref().map(|n| n.text.clone())).unwrap_or_default()
    }

    /// `E0264`: the bundle `what` is read as a value (§7 rule 9).
    pub(in crate::types) fn bundle_as_value(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        let message = "a bundle is not a value: it is named as a reference, by a `let`, a parameter, a result or a connection, is no operand and has no `Repr` (§7 rule 9)".to_string();
        self.coded(file, "E0264", span, message, "a bundle is not a value");
        None
    }

    /// `E0264`: a bundle literal written anywhere but a connection (§7 rule 8).
    pub(in crate::types) fn literal_outside_connection(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        let message = "a bundle literal is written only as a connection: it is no value (§7 rules 8 and 9)".to_string();
        self.coded(file, "E0264", span, message, "a literal outside a connection");
        None
    }
}
