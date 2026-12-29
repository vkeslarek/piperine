//! A bundle at a placement (spec part II §7 rules 8 and 14): a bundle port of the
//! placed module is given a bundle carrier of the parent (each field joins the field of the same name) or a literal
//! `Cell { wl: w, bl: b }` (each named field joins the carrier or node it is given). Each field of the port is one
//! carrier or terminal of the child, in the order of the port's leaves, the order `Design::module_items` gives the
//! child's own body.

use super::StructureLowering;
use super::bundle_references::BundleStart;
use piperine_ir::{CarrierWindow, ExpressionId as LoweredExpr, IrOrigin, Terminal};

use crate::elaboration::digital::drive_overlaps::{DriveSite, DriveWay, ElementReach};
use crate::elaboration::digital::elements::ElementLookup;
use crate::elaboration::digital::separate_elements::SeparateRun;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Span;
use crate::pom::{BundlePlace, DeclarationId, DeclarationKind, Direction, BodyExpressionId, BodyExpressionKind, PomResolution, StructClass};
use crate::types::{CheckedType, Substitution};

/// The module a placement places, as its ports are bound: the name of the instance and the generic arguments its ports' types are read
/// under, which are not those of the body that places it.
#[derive(Clone, Copy)]
pub(in crate::elaboration) struct PlacedModule<'a> {
    /// The name of the instance.
    pub(in crate::elaboration) name: &'a str,
    /// Its generic arguments; those of the body around it for a module that is not generic.
    pub(in crate::elaboration) substitution: &'a Substitution,
}

/// What a placement binds at the ports of the child so far: the terminals of its node ports, the carriers of its carrier ports
/// and the window of an array of them each is given, each in port order.
pub(super) struct PortBindings {
    /// The terminal each node port is given.
    pub(in crate::elaboration) terminals: Vec<Terminal>,
    /// The carrier of the parent each carrier port is given.
    pub(in crate::elaboration) carriers: Vec<Option<u32>>,
    /// The part of an array of carriers each carrier port is given.
    pub(in crate::elaboration) windows: Vec<Option<CarrierWindow>>,
}

/// What one field of a bundle port is given.
#[derive(Clone)]
pub(super) enum LeafSource {
    /// A carrier or node written at the field in a literal.
    Expression(BodyExpressionId),
    /// The leaf of a bundle carrier of the parent that has the field's name, at the element of an array of bundles the
    /// argument names (`lanes[k]` gives the element `k` of the leaf `lanes.a`).
    Leaf(BundlePlace),
}

impl LeafSource {
    /// The carrier or node a literal writes at the field, when one does.
    pub(super) fn written(&self) -> Option<BodyExpressionId> {
        match self {
            LeafSource::Expression(expression) => Some(*expression),
            LeafSource::Leaf(_) => None,
        }
    }
}

impl StructureLowering<'_, '_, '_> {
    /// What the chain `expr` names of a bundle in `scope` (`tx.valid`, `rx[k]`, `self.valid` of a handle an inlined function was
    /// given, which is the place the call named, §7 rule 13; `bundle_references.rs`): a leaf, a group or a bundle, with the element
    /// indexes of the array of bundles it is in, left for the array machinery to fold over the iteration `scope` is in.
    fn bundle_place_in(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<BundlePlace> {
        if !matches!(self.state.design.expression_node(expr).kind, BodyExpressionKind::Field { .. } | BodyExpressionKind::Index { .. }) {
            return None;
        }
        self.place_named(scope, expr)
    }

    /// The one place `expr` stands for in `scope`, when it stands for one.
    fn place_named(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<BundlePlace> {
        match self.bundle_start(scope, expr) {
            BundleStart::Place(place) => Some(place),
            BundleStart::Chosen(_) | BundleStart::NoBundle => None,
        }
    }

    /// The leaf the field access `expr` stands for in `scope` (`tx.valid`, `self.valid`, `rx[k].valid` at its element): the place
    /// of a carrier, a node or a group, never of a bundle port or signal itself.
    pub(in crate::elaboration) fn bundle_leaf(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<BundlePlace> {
        self.bundle_place_in(scope, expr).filter(|place| self.state.design.leaf_owner(place.declaration).is_some())
    }

    /// Whether `expr` is a field of an element of an array of bundles, of this module (`ps[k].b`, or `p.b` for a `p` the generation
    /// around the code makes one of in each iteration) or of a placed child (`c.ps[k].b`): one element of the array of its leaf.
    pub(in crate::elaboration) fn is_bundle_element_field(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> bool {
        let own = self.bundle_leaf(scope, expr);
        own.is_some_and(|place| !place.elements.is_empty() || !self.digital().iteration_levels(scope, place.declaration).is_empty()) || self.state.design.child_bundle_place(expr).is_some_and(|(_, place)| !place.elements.is_empty())
    }

    /// The read of a field of an element of an array of bundles (`ps[k].b`): the element `k` of the leaf `ps.b`. `None` after a
    /// diagnostic.
    pub(in crate::elaboration) fn lower_bundle_element(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        match self.digital().element_lookup(scope, expr) {
            ElementLookup::Found(element) => Some(self.digital().carrier_element_read(scope, element, origin)),
            ElementLookup::Part(run) => Some(self.digital().run_read(scope, &run, &origin)),
            ElementLookup::Failed => None,
            ElementLookup::No => {
                self.unexplained("a field of an element of an array of bundles names no carrier");
                None
            }
        }
    }

    /// The bundle port, signal, group or element of an array of bundles the expression `expr` names in `scope` (`s`, `o.inner`,
    /// `rx[k]`, a name bound to one, a choice or a call that folds to one).
    pub(super) fn named_bundle(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<BundlePlace> {
        self.place_named(scope, expr).filter(|place| self.state.design.is_bundle_owner(place.declaration) || self.state.design.is_bundle_group(place.declaration))
    }

    /// Each carrier and node field of the bundle port `port`, in the order of the port, with what `arg` gives it; a field that was
    /// refused is left out. `None` after a diagnostic for the bundle as a whole.
    pub(super) fn bundle_sources(&mut self, scope: &ElaboratorScope, port: DeclarationId, arg: BodyExpressionId) -> Option<Vec<(DeclarationId, LeafSource)>> {
        let mut sources = Vec::new();
        self.leaf_sources(scope, arg, port, "", &mut sources);
        // the bundle of an arm that was not elaborated is no bundle (§8.2.24): one diagnostic for its fields
        for (_, source) in &sources {
            if let LeafSource::Leaf(from) = source
                && self.elaborated_item(scope.values.frame, from.declaration, scope.values.file, self.state.design.expression_node(arg).span).is_none()
            {
                return None;
            }
        }
        // a field the argument leaves out was refused (`E0263`) before: nothing is bound for it
        let given = |path: &str| sources.iter().find(|(given, _)| given == path).map(|(_, source)| source.clone());
        Some(self.state.design.bundle_leaves(port).iter().filter(|leaf| !leaf.nested).filter_map(|leaf| Some((leaf.declaration, given(&leaf.path)?))).collect())
    }

    /// The fields of the bundle port `port` given by `arg`, joined to what `arg` gives them. `false` after a diagnostic.
    pub(super) fn bind_bundle_port(&mut self, scope: &mut ElaboratorScope, placed: PlacedModule<'_>, port: DeclarationId, arg: BodyExpressionId, bound: &mut PortBindings) -> bool {
        let Some(sources) = self.bundle_sources(scope, port, arg) else { return false };
        let mut ok = true;
        for (field, source) in sources {
            ok &= self.bind_leaf(scope, placed, field, source, arg, bound);
        }
        ok
    }

    /// The nodes the leaf `from` of a bundle of the frame gives at the element its place names: its node, every node of an
    /// array-of-nodes field, or those of the element of an array of bundles (`lanes[k]` of `lanes.p: [Electrical; N]`), one
    /// terminal each, in order. `None` after a diagnostic.
    pub(super) fn leaf_node_run(&mut self, scope: &ElaboratorScope, from: &BundlePlace, span: Span) -> Option<Vec<Terminal>> {
        let frame = scope.values.frame;
        if self.state.structure.frames.get(frame)?.is_reached() && self.state.types.node_array(from.declaration).is_some() && !self.reach_node_array(frame, from.declaration) {
            return None;
        }
        let Some(shape) = self.state.structure.frames.get(frame)?.node_shapes.get(&from.declaration).cloned() else { return self.frame_node(frame, from.declaration).map(|terminal| vec![terminal]) };
        let generated = self.digital().iteration_levels(scope, from.declaration);
        let (offset, length) = self.digital().element_run(scope, &shape, (&generated, &from.elements), span)?;
        if let Some(elements) = self.state.structure.frames[frame].node_elements.get(&from.declaration) {
            return elements.get(offset as usize..(offset + length) as usize).map(<[Terminal]>::to_vec);
        }
        let Terminal::Node(first) = self.frame_node(frame, from.declaration)? else { return None };
        Some((0..length as u32).map(|k| Terminal::Node(first + offset as u32 + k)).collect())
    }

    /// The terminals `source` gives the node leaf `port` of a bundle port, written at `span`: the nodes of an array of nodes in order,
    /// from the leaf of the placer or the nodes a literal names, else the one node of the field. `None` after a diagnostic.
    pub(super) fn leaf_terminals(&mut self, scope: &ElaboratorScope, port: DeclarationId, source: &LeafSource, span: Span) -> Option<Vec<Terminal>> {
        match source {
            LeafSource::Leaf(from) => self.leaf_node_run(scope, from, span),
            LeafSource::Expression(expr) if self.state.types.node_array(port).is_some() => self.array_port_terminals(scope, *expr),
            LeafSource::Expression(expr) => self.analog().lower_terminal(scope, *expr).map(|terminal| vec![terminal]),
        }
    }

    /// The terminals the argument `argument` at the bundle port `port` gives the node leaf `leaf` of it. `None` after a diagnostic.
    pub(super) fn bundle_leaf_terminals(&mut self, scope: &ElaboratorScope, (port, leaf): (DeclarationId, DeclarationId), argument: BodyExpressionId) -> Option<Vec<Terminal>> {
        let mut sources = Vec::new();
        self.leaf_sources(scope, argument, port, "", &mut sources);
        let path = self.state.design.bundle_leaves(port).iter().find(|held| held.declaration == leaf)?.path.clone();
        let (_, source) = sources.into_iter().find(|(given, _)| *given == path)?;
        let span = self.state.design.expression_node(argument).span;
        self.leaf_terminals(scope, leaf, &source, span)
    }

    /// The window of the array carrier of the leaf `from` its element indexes name: the whole leaf with none, one element when
    /// they name every level, the run below them otherwise. `None` after a diagnostic.
    fn leaf_window(&mut self, scope: &ElaboratorScope, from: &BundlePlace, span: Span) -> Option<Option<CarrierWindow>> {
        // a bundle declared inside generation, named inside its loops, is the iteration's (§8.2.23)
        let generated = self.digital().iteration_levels(scope, from.declaration);
        let named = generated.len() + from.elements.len();
        if named == 0 {
            return self.digital().whole_array(scope.values.frame, from.declaration, scope.values.file, span).map(|()| None);
        }
        let (shape, _) = self.digital().carrier_array_shape(from.declaration, scope.values.frame)?;
        let (first, length) = self.digital().element_run(scope, &shape, (&generated, &from.elements), span)?;
        Some(Some(CarrierWindow { first, length: (named < shape.dims.len()).then_some(length) }))
    }

    /// The source of every field under `prefix` of the bundle port `port` that `arg` gives, by path.
    fn leaf_sources(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId, port: DeclarationId, prefix: &str, out: &mut Vec<(String, LeafSource)>) {
        if let Some(source) = self.named_bundle(scope, arg) {
            for leaf in self.state.design.bundle_leaves(port).iter().filter(|leaf| !leaf.nested) {
                let Some(rest) = leaf.path.strip_prefix(prefix) else { continue };
                if let Some(from) = self.state.design.leaf_under(source.declaration, rest) {
                    out.push((leaf.path.clone(), LeafSource::Leaf(BundlePlace { declaration: from, ..source.clone() })));
                }
            }
            return;
        }
        let written = self.state.design.inside_parentheses(arg);
        let BodyExpressionKind::Struct { fields, class: StructClass::BundleLiteral, .. } = &self.state.design.expression_node(written).kind else {
            // a connection is structure: the run chooses none, and what names no bundle connects nothing
            match self.run_chosen_bundle(scope, written) {
                Some(_) => self.refuse_run_chosen_bundle(scope, written),
                None => self.unexplained("the argument of a bundle port names no bundle"),
            }
            return;
        };
        for field in fields {
            let path = if prefix.is_empty() { field.name.text.clone() } else { format!("{prefix}{}", field.name.text) };
            let nested = self.state.design.bundle_leaves(port).iter().any(|leaf| leaf.nested && leaf.path == path);
            if nested {
                self.leaf_sources(scope, field.value, port, &format!("{path}."), out);
            } else {
                out.push((path, LeafSource::Expression(field.value)));
            }
        }
    }

    /// The carriers of their own that `source`, written at `span`, gives an array field of resolved carriers or a field of one. The outer
    /// `None` when it names no array of them, `Some(None)` after a diagnostic.
    pub(super) fn leaf_run(&mut self, scope: &ElaboratorScope, source: &LeafSource, span: Span) -> Option<Option<SeparateRun>> {
        match source {
            LeafSource::Expression(expr) => self.digital().separate_argument(scope, *expr),
            LeafSource::Leaf(from) => self.digital().separate_run(scope, from.declaration, &from.elements, span),
        }
    }

    /// The carrier of this body the carrier field `from` of a bundle of it is, with the window of it the element of an array of
    /// bundles names (struct of arrays). `None` when it is none, or after a diagnostic.
    pub(super) fn named_leaf_carrier(&mut self, scope: &ElaboratorScope, from: &BundlePlace, span: Span) -> Option<(u32, Option<CarrierWindow>)> {
        let carrier = self.state.structure.frames.get(scope.values.frame)?.carriers.get(&from.declaration).copied()?;
        self.leaf_window(scope, from, span).map(|window| (carrier, window))
    }

    /// The carrier of this body, and the window of it, that `source`, written at `span`, gives the carrier field `port` of the module
    /// `placed`. `None` after a diagnostic.
    pub(super) fn leaf_carrier(&mut self, scope: &mut ElaboratorScope, placed: PlacedModule<'_>, port: DeclarationId, source: &LeafSource, span: Span) -> Option<(u32, Option<CarrierWindow>)> {
        let found = match source {
            LeafSource::Expression(expr) => self.lower_carrier_argument(scope, placed, port, *expr),
            LeafSource::Leaf(from) => self.named_leaf_carrier(scope, from, span),
        };
        if found.is_none() {
            self.unexplained("a carrier port or field was given no carrier");
        }
        found
    }

    /// Whether what `source` gives is an array of carriers of no element, which has no carrier (§1.2.3): one whose length is zero as
    /// written, or an array of this body whose length folded to it.
    pub(super) fn gives_no_element(&mut self, scope: &ElaboratorScope, source: &LeafSource) -> bool {
        let named = match source {
            LeafSource::Leaf(from) => Some(from.declaration),
            LeafSource::Expression(expr) if self.typed(*expr).is_some_and(|ty| ty.has_fixed_zero_length()) => return true,
            LeafSource::Expression(expr) => {
                let expr = self.state.design.inside_parentheses(*expr);
                match &self.state.design.expression_node(expr).kind {
                    BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                        Some(PomResolution::Declaration(named)) => Some(named),
                        _ => None,
                    },
                    _ => self.bundle_leaf(scope, expr).map(|place| place.declaration),
                }
            }
        };
        let frame = self.state.structure.frames.get(scope.values.frame);
        named.is_some_and(|named| frame.is_some_and(|frame| frame.empty_arrays.contains(&named)))
    }

    /// One field of a bundle port: the carrier or terminal `source` gives the leaf `port`.
    fn bind_leaf(&mut self, scope: &mut ElaboratorScope, placed: PlacedModule<'_>, port: DeclarationId, source: LeafSource, arg: BodyExpressionId, bound: &mut PortBindings) -> bool {
        let span = self.state.design.expression_node(arg).span;
        if self.state.types.node_array(port).is_some() {
            let Some(nodes) = self.leaf_terminals(scope, port, &source, span) else { return false };
            bound.terminals.extend(nodes);
            return true;
        }
        // a field that is an array of length 0 has no carrier in the child, so it binds nothing (§1.2.3)
        if self.state.types.carrier_array(port).is_some_and(CheckedType::has_fixed_zero_length) || self.gives_no_element(scope, &source) {
            return true;
        }
        if self.state.types.carrier(port).is_none() {
            let Some(terminal) = self.leaf_terminals(scope, port, &source, span).and_then(|nodes| nodes.first().copied()) else {
                self.unexplained("a node field of a bundle was given no node");
                return false;
            };
            bound.terminals.push(terminal);
            return true;
        }
        if let Some(run) = self.leaf_run(scope, &source, span) {
            let Some(run) = run else { return false };
            bound.windows.extend(run.carriers().map(|_| None));
            bound.carriers.extend(run.carriers().map(Some));
            return true;
        }
        let Some((carrier, window)) = self.leaf_carrier(scope, placed, port, &source, span) else { return false };
        if matches!(&self.state.design.declaration_data(port).kind, DeclarationKind::Port(data) if data.direction == Some(Direction::Out)) {
            self.state.digital.structure.handed.push((carrier, window));
            let reach = ElementReach::of_window(window);
            self.state.digital.structure.drive_sites.push(DriveSite { carrier, reach, fields: Vec::new(), way: DriveWay::Handed, file: scope.values.file, span });
        }
        bound.carriers.push(Some(carrier));
        bound.windows.push(window);
        true
    }
}
