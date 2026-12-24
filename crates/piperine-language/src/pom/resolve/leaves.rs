//! Stage 6b: the leaves of bundle ports and signals (spec part II §7 rules 3 to 7 and 14). Each port or
//! signal of a module whose type is a bundle gets one declaration per field, named by its dotted path
//! (`tx.valid`), typed as the field is, with the direction the module's view gives it. They are recorded in
//! [`BundleLeaves`](super::super::bundles::BundleLeaves), never in a module's `children` (the POM mirrors
//! the source). A bundle that is generic (`Stream<u8>`) has the leaves of its instance: each field's type is written
//! again with the struct's parameters replaced by the arguments of the port (`TypeSubstitution`), so a leaf is typed like
//! any port of its module and no later pass substitutes. An array of bundles (`tx: [Lane; N]`) is a struct of arrays: each
//! field is one leaf typed as the array of the field's type with the owner's lengths (`tx.a: [Bit; N]`), so an element
//! `tx[k].a` is the element `k` of the leaf `tx.a` and every rule of arrays of carriers (generic lengths folded per instance,
//! elements judged one by one, connections by window) applies to it unchanged.

use std::collections::BTreeMap;

use super::super::body::{BodyExpressionKind, ExpressionNode, GenericArgumentNode, GenericArgumentsNode, PathNode, BodyTypeKind, TypeNode};
use super::super::bundles::{BundleLeaf, BundleView};
use super::super::declaration::{DeclarationData, DeclarationKind, Direction, GenericParamData, Name, PortData, SignalData};
use super::super::Design;
use super::super::ids::{DeclarationId, BodyExpressionId, BodyTypeId};
use super::super::meta::PomMetadata;
use super::super::resolution::{PortKind, PomResolution};

/// What each generic parameter of a bundle `struct` is given where the bundle is written (`Stream<u8>`: `T` is `u8`).
type ParameterArguments = BTreeMap<DeclarationId, GenericArgumentNode>;

/// A leaf the stage will add: its data and where it sits in its owner's bundle.
struct PlannedLeaf {
    data: DeclarationData,
    path: String,
    nested: bool,
    arguments: Vec<(DeclarationId, GenericArgumentNode)>,
}

/// The generic arguments of a bundle, as its fields read them.
struct GivenArguments {
    /// Those of the bundle itself.
    own: ParameterArguments,
    /// Those of the bundles around it and then its own, a const one as an expression: what an initial value reads.
    read: Vec<(DeclarationId, GenericArgumentNode)>,
}

/// The owner whose leaves are being planned, and the lengths of its element levels (none for a single bundle).
struct LeafSite<'lengths> {
    owner: DeclarationId,
    lengths: &'lengths [BodyExpressionId],
}

/// The leaves to add to every bundle port and signal of a design, and the step that adds them.
pub(super) struct LeafResolution<'design> {
    design: &'design mut Design,
}

impl<'design> LeafResolution<'design> {
    /// The plan over a classified design.
    pub(super) fn new(design: &'design mut Design) -> Self {
        LeafResolution { design }
    }

    /// Adds the leaves of every bundle port and signal to the design.
    pub(super) fn run(&mut self) {
        let plan = self.plan();
        for (owner, planned, levels) in plan {
            let mut leaves = Vec::new();
            for leaf in planned {
                let decl = self.design.push_declaration(leaf.data);
                leaves.push(BundleLeaf { declaration: decl, path: leaf.path, nested: leaf.nested, arguments: leaf.arguments });
            }
            self.design.add_bundle_leaves(owner, leaves, levels);
        }
    }

    /// The leaves of every owner, in the order of the arena, each with the number of element levels of its owner.
    fn plan(&mut self) -> Vec<(DeclarationId, Vec<PlannedLeaf>, usize)> {
        let mut out = Vec::new();
        for index in 0..self.design.declaration_count() {
            let owner = DeclarationId(index as u32);
            let data = self.design.declaration_data(owner);
            let (ty, view) = match &data.kind {
                DeclarationKind::Port(port) => (port.value_type, BundleView::of_port(self.design, port.direction, port.value_type)),
                DeclarationKind::Signal(signal) => (signal.value_type, BundleView::Producer),
                _ => continue,
            };
            // a bundle, or an array of them (`[flip Stream<u8>; N]`): each field is one leaf, an array of the field's type when the
            // owner is an array (struct of arrays, design D12), whatever its length is written as
            let (element, lengths) = self.element_levels(ty);
            let Some(bundle) = self.bundle_of(element) else { continue };
            // a port or a signal of a module, one written in generation too (§8.2.23), and not one of a function
            if !self.is_module_item(data) {
                continue;
            }
            let element_view = if matches!(self.design.type_node(element).kind, BodyTypeKind::Flip(_)) && !lengths.is_empty() { view.flipped() } else { view };
            let arguments = self.given_arguments(element, bundle, &[]);
            let mut leaves = Vec::new();
            let site = LeafSite { owner, lengths: &lengths };
            self.expand(&site, bundle, element_view, "", &arguments, &mut leaves, 0);
            out.push((owner, leaves, lengths.len()));
        }
        out
    }

    /// Whether `item` is written in the body of a module, inside the generation of it or outside.
    fn is_module_item(&self, item: &DeclarationData) -> bool {
        let mut at = item.parent;
        while let Some(parent) = at {
            let data = self.design.declaration_data(parent);
            match data.kind {
                DeclarationKind::Module(_) => return true,
                DeclarationKind::Generation(_) => at = data.parent,
                _ => return false,
            }
        }
        false
    }

    /// The element type of `ty` and the lengths of the arrays around it, outermost first, when `ty` is an array of bundles
    /// (`[Lane; N]`, `[[flip Stream<u8>; 2]; 3]`); `ty` itself and no length for any other type.
    fn element_levels(&self, ty: BodyTypeId) -> (BodyTypeId, Vec<BodyExpressionId>) {
        let mut lengths = Vec::new();
        let mut at = ty;
        while let BodyTypeKind::Array { element: elem, len } = &self.design.type_node(at).kind {
            lengths.push(*len);
            at = *elem;
        }
        if self.bundle_of(at).is_some() { (at, lengths) } else { (ty, Vec::new()) }
    }

    /// The type of a leaf whose field is typed `field` under an owner of `lengths` element levels: the field's type, or the array
    /// of it with those lengths, outermost first (`tx.a: [Bit; N]` of `tx: [Lane; N]`).
    fn leaf_type(&mut self, field: BodyTypeId, lengths: &[BodyExpressionId]) -> BodyTypeId {
        let mut ty = field;
        for length in lengths.iter().rev() {
            let span = self.design.type_node(field).span;
            let owner = self.design.type_node(field).owner;
            ty = self.design.push_type(TypeNode { kind: BodyTypeKind::Array { element: ty, len: *length }, span, owner });
        }
        ty
    }

    /// The name of the leaf at `path` under the owner `owner_name`: `tx.valid`, `tx.inner.x`.
    fn leaf_name(owner_name: &str, path: &str) -> String {
        format!("{owner_name}.{path}")
    }

    /// The bundle struct `ty` names, through `flip` only (an array of bundles is taken apart by `element_levels`).
    fn bundle_of(&self, ty: BodyTypeId) -> Option<DeclarationId> {
        self.design.bundle_struct_of_type(ty)
    }

    /// The arguments the bundle type `ty` of the struct `bundle` is written with, one per generic parameter of the struct: the
    /// ones written, then the defaults of the parameters it leaves out.
    fn arguments_of(&self, ty: BodyTypeId, bundle: DeclarationId) -> ParameterArguments {
        let mut at = ty;
        while let BodyTypeKind::Flip(inner) = &self.design.type_node(at).kind {
            at = *inner;
        }
        let written = match &self.design.type_node(at).kind {
            BodyTypeKind::Path(path) => match self.design.path_node(*path).segments.last().and_then(|segment| segment.arguments.clone()) {
                Some(GenericArgumentsNode::Angle { arguments: args, .. }) => args,
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        let mut arguments = ParameterArguments::new();
        let parameters = self.design.declaration_data(bundle).children.iter().copied().filter(|child| matches!(self.design.declaration_data(*child).kind, DeclarationKind::GenericParam(_)));
        for (index, parameter) in parameters.enumerate() {
            let given = written.get(index).cloned().or_else(|| match &self.design.declaration_data(parameter).kind {
                DeclarationKind::GenericParam(GenericParamData::Type { default: Some(default), .. }) => Some(GenericArgumentNode::Type(*default)),
                DeclarationKind::GenericParam(GenericParamData::Const { default: Some(default), .. }) => Some(GenericArgumentNode::Const(*default)),
                _ => None,
            });
            if let Some(given) = given {
                arguments.insert(parameter, given);
            }
        }
        arguments
    }

    /// The arguments of the bundle type `ty` of the struct `bundle`, a field of bundles whose initial values read `around`. A const
    /// parameter given by a lone name, which the parser reads as a type (`P<n>`), is given the expression of that name.
    fn given_arguments(&mut self, ty: BodyTypeId, bundle: DeclarationId, around: &[(DeclarationId, GenericArgumentNode)]) -> GivenArguments {
        let own = self.arguments_of(ty, bundle);
        let mut read = around.to_vec();
        for (parameter, given) in &own {
            let named = match given {
                GenericArgumentNode::Type(named) if matches!(self.design.declaration_data(*parameter).kind, DeclarationKind::GenericParam(GenericParamData::Const { .. })) => self.design.type_node(*named).clone(),
                _ => {
                    read.push((*parameter, given.clone()));
                    continue;
                }
            };
            if let BodyTypeKind::Path(path) = named.kind {
                let expression = self.design.push_expression(ExpressionNode { kind: BodyExpressionKind::Path(path), span: named.span, owner: named.owner });
                read.push((*parameter, GenericArgumentNode::Const(expression)));
            }
        }
        GivenArguments { own, read }
    }

    /// Appends the leaves of `bundle` seen with `view` under the prefix `prefix` of the owner's name, its generic parameters given
    /// by `arguments`; a nested bundle is a leaf of its own followed by its fields (a bundle that contains itself stops at a
    /// fixed depth: the checker reports it).
    fn expand(&mut self, site: &LeafSite, bundle: DeclarationId, view: BundleView, prefix: &str, arguments: &GivenArguments, out: &mut Vec<PlannedLeaf>, depth: usize) {
        if depth > 8 {
            return;
        }
        let owner_data = self.design.declaration_data(site.owner).clone();
        let owner_name = owner_data.name.as_ref().map_or("", |name| name.text.as_str());
        for field in self.design.declaration_data(bundle).children.clone() {
            let field_data = self.design.declaration_data(field).clone();
            let DeclarationKind::Field(written) = &field_data.kind else { continue };
            let Some(name) = field_data.name.as_ref() else { continue };
            let path = if prefix.is_empty() { name.text.clone() } else { format!("{prefix}.{}", name.text) };
            let field_ty = TypeSubstitution::new(self.design, &arguments.own).of_type(written.value_type);
            let nested = self.bundle_of(field_ty);
            let ty = self.leaf_type(field_ty, site.lengths);
            let direction = if nested.is_some() { None } else { view.field_direction(written.direction) };
            // the field's initial value is the carrier's on the side that drives the field (§7 rule 10): a port leaf the view makes `out`
            // (an `out` field at a producer, an `in` field at a `flip` consumer), and every directed leaf of a signal, which carries the
            // field whichever side drives it
            let drives = match owner_data.kind {
                DeclarationKind::Port(_) => direction == Some(Direction::Out),
                _ => direction.is_some(),
            };
            let initial = written.initial_value.filter(|_| nested.is_none() && drives);
            let kind = match (&owner_data.kind, nested) {
                (DeclarationKind::Port(_), nested) => DeclarationKind::Port(PortData { direction: direction, value_type: ty, default: initial, kind: if nested.is_some() { PortKind::Bundle } else { PortKind::Carrier } }),
                // a `where` stands on a signal of one carrier: the check refuses it on the bundle (§5.1.11)
                _ => DeclarationKind::Signal(SignalData { value_type: ty, initial_value: initial, where_: None }),
            };
            let data = DeclarationData {
                kind,
                name: Some(Name { text: Self::leaf_name(owner_name, &path), raw: false, span: name.span }),
                parent: owner_data.parent,
                children: Vec::new(),
                file: owner_data.file,
                // at the port or signal that has the field, where a diagnostic about a leaf and the host's declaration order point
                span: owner_data.span,
                generics_span: None,
                public: owner_data.public,
                meta: PomMetadata::default(),
            };
            let read = if initial.is_some() { arguments.read.clone() } else { Vec::new() };
            out.push(PlannedLeaf { data, path: path.clone(), nested: nested.is_some(), arguments: read });
            if let Some(inner) = nested {
                let inner_view = if matches!(self.design.type_node(written.value_type).kind, BodyTypeKind::Flip(_)) { view.flipped() } else { view };
                let inner_arguments = self.given_arguments(field_ty, inner, &arguments.read);
                self.expand(site, inner, inner_view, &path, &inner_arguments, out, depth + 1);
            }
        }
    }
}

/// A type written again with the generic parameters of a bundle `struct` replaced by the arguments it is instantiated with.
/// Only the nodes that change are written: a type that names no parameter is the field's own.
struct TypeSubstitution<'design> {
    design: &'design mut Design,
    arguments: &'design ParameterArguments,
}

impl<'design> TypeSubstitution<'design> {
    /// The substitution of `arguments` over `design`.
    fn new(design: &'design mut Design, arguments: &'design ParameterArguments) -> Self {
        TypeSubstitution { design, arguments }
    }

    /// The type `ty` with the parameters replaced; `ty` itself when it names none.
    fn of_type(&mut self, ty: BodyTypeId) -> BodyTypeId {
        if self.arguments.is_empty() {
            return ty;
        }
        let node = self.design.type_node(ty).clone();
        let kind = match &node.kind {
            BodyTypeKind::Path(path) => {
                if let Some(GenericArgumentNode::Type(given)) = self.parameter_named_by_type(ty) {
                    return given;
                }
                match self.of_path(*path) {
                    Some(replaced) => BodyTypeKind::Path(replaced),
                    None => return ty,
                }
            }
            BodyTypeKind::Array { element: elem, len } => {
                let replaced = self.of_type(*elem);
                let length = self.of_length(*len);
                if replaced == *elem && length == *len {
                    return ty;
                }
                BodyTypeKind::Array { element: replaced, len: length }
            }
            BodyTypeKind::Tuple(items) => {
                let replaced: Vec<BodyTypeId> = items.iter().map(|item| self.of_type(*item)).collect();
                if replaced == *items {
                    return ty;
                }
                BodyTypeKind::Tuple(replaced)
            }
            BodyTypeKind::Flip(inner) => {
                let replaced = self.of_type(*inner);
                if replaced == *inner {
                    return ty;
                }
                BodyTypeKind::Flip(replaced)
            }
            BodyTypeKind::Optional(inner) => {
                let replaced = self.of_type(*inner);
                if replaced == *inner {
                    return ty;
                }
                BodyTypeKind::Optional(replaced)
            }
            BodyTypeKind::FnPointer { .. } | BodyTypeKind::Infer => return ty,
        };
        self.design.push_type(TypeNode { kind, span: node.span, owner: node.owner })
    }

    /// The length expression `expr` of an array type written again with the constant parameters replaced: a name of a parameter is
    /// the constant it is given, and the operators over such names (`W + 1`, `(W)`, `-W`) are written again over what they are
    /// given; any other expression is its own.
    fn of_length(&mut self, expr: BodyExpressionId) -> BodyExpressionId {
        let node = self.design.expression_node(expr).clone();
        let kind = match &node.kind {
            BodyExpressionKind::Path(path) => return self.length_named_by_path(*path, &node).unwrap_or(expr),
            BodyExpressionKind::Parenthesized(inner) => match self.of_length(*inner) {
                replaced if replaced == *inner => return expr,
                replaced => BodyExpressionKind::Parenthesized(replaced),
            },
            BodyExpressionKind::Unary { op, expression: operand } => match self.of_length(*operand) {
                replaced if replaced == *operand => return expr,
                replaced => BodyExpressionKind::Unary { op: *op, expression: replaced },
            },
            BodyExpressionKind::Binary { op, left: lhs, right: rhs } => {
                let (left, right) = (self.of_length(*lhs), self.of_length(*rhs));
                if (left, right) == (*lhs, *rhs) {
                    return expr;
                }
                BodyExpressionKind::Binary { op: *op, left: left, right: right }
            }
            // `{ N + 1 }`, a const argument (§3.8.5): the value of the block
            BodyExpressionKind::Block(_) => {
                let value = self.design.same_value(expr);
                let replaced = if value == expr { expr } else { self.of_length(value) };
                return if replaced == value { expr } else { replaced };
            }
            _ => return expr,
        };
        self.design.push_expression(ExpressionNode { kind, span: node.span, owner: node.owner })
    }

    /// What the parameter a one-segment path `path` names is given, as an expression: the constant written, or the name written
    /// as a type (`Word<W>` where `W` is a parameter of the module) read as the name of a constant. `None` for any other path.
    fn length_named_by_path(&mut self, path: crate::pom::PathId, written: &ExpressionNode) -> Option<BodyExpressionId> {
        match self.parameter_named_by_path(self.design.path_node(path))? {
            GenericArgumentNode::Const(given) => Some(given),
            GenericArgumentNode::Type(given) => match self.design.type_node(given).kind.clone() {
                BodyTypeKind::Path(named) => Some(self.design.push_expression(ExpressionNode { kind: BodyExpressionKind::Path(named), span: written.span, owner: written.owner })),
                _ => None,
            },
        }
    }

    /// The argument of the generic parameter a lone name `ty` is, if it is one.
    fn parameter_named_by_type(&self, ty: BodyTypeId) -> Option<GenericArgumentNode> {
        let BodyTypeKind::Path(path) = &self.design.type_node(ty).kind else { return None };
        self.parameter_named_by_path(self.design.path_node(*path))
    }

    /// The argument of the generic parameter a one-segment path is the name of, if it is one.
    fn parameter_named_by_path(&self, path: &PathNode) -> Option<GenericArgumentNode> {
        let [segment] = path.segments.as_slice() else { return None };
        let PomResolution::Declaration(parameter) = segment.resolution else { return None };
        self.arguments.get(&parameter).cloned()
    }

    /// The path `path` with the arguments of its last segment replaced; `None` when none of them names a parameter.
    fn of_path(&mut self, path: crate::pom::PathId) -> Option<crate::pom::PathId> {
        let node = self.design.path_node(path).clone();
        let last = node.segments.last()?;
        let Some(GenericArgumentsNode::Angle { arguments: args, after_double_colon: turbofish, span }) = &last.arguments else { return None };
        let replaced: Vec<GenericArgumentNode> = args.iter().map(|argument| self.of_argument(argument)).collect();
        if replaced == *args {
            return None;
        }
        let mut segments = node.segments.clone();
        let index = segments.len() - 1;
        segments[index].arguments = Some(GenericArgumentsNode::Angle { arguments: replaced, after_double_colon: *turbofish, span: *span });
        Some(self.design.push_path(PathNode { segments, span: node.span, owner: node.owner }))
    }

    /// One generic argument with the parameters replaced: a name of a parameter (spelled as a type or as a constant) is
    /// what the parameter is given, any other type is replaced inside.
    fn of_argument(&mut self, argument: &GenericArgumentNode) -> GenericArgumentNode {
        match argument {
            GenericArgumentNode::Type(ty) => self.parameter_named_by_type(*ty).unwrap_or_else(|| GenericArgumentNode::Type(self.of_type(*ty))),
            GenericArgumentNode::Const(expr) => match &self.design.expression_node(*expr).kind {
                BodyExpressionKind::Path(path) => self.parameter_named_by_path(self.design.path_node(*path)).unwrap_or_else(|| argument.clone()),
                _ => GenericArgumentNode::Const(self.of_length(*expr)),
            },
        }
    }
}
