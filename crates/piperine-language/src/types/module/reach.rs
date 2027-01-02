//! `inst.name` (part III §8.2.8): a read of a `pub` item of a placed child, typed as the item
//! itself: a node is a node, a carrier gives its value, a param its type, a `let` the type of its
//! value. An item that is not `pub` is `E0343` (the name resolver reports it); a commit or a
//! definition of a child's carrier is `E0222` (`definition.rs`). A field of anything else keeps
//! the `field access` refusal.

use crate::pom::{CallClass, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution};

use super::ModuleTyping;
use crate::types::carrier::element_target::{DriveTarget, Element};
use crate::types::checked_type::Nominal;
use crate::types::CheckedType;

impl ModuleTyping<'_, '_> {
    /// The type of the field read `expr`: the type of the child's item it names, or `None` after
    /// a diagnostic (`E0343` was reported at resolution for an item that is not `pub`).
    pub(in crate::types) fn field_read(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let BodyExpressionKind::Field { expression: receiver, name, resolution: res } = &node.kind else { return None };
        // a field of a bundle port or signal is the carrier or node its leaf stands for (§7 rule 12); the bundle is no value to read
        if let Some(place) = self.state.design.bundle_place(expr).filter(|place| self.state.design.leaf_owner(place.declaration).is_some()) {
            if self.state.design.is_bundle_group(place.declaration) {
                return self.bundle_read(expr);
            }
            // at an element of an array of bundles (`rx[k].valid`) the read is the element of the leaf's array (struct of arrays); inside
            // the generation that declares the bundle it is the iteration's (§8.2.23)
            self.element_indexes(&place);
            return self.item_type(place.declaration, file, node.span).and_then(|read| read.element_at(place.inside + place.elements.len()));
        }
        // a field of a `pub` bundle of a placed child (`c.bus.valid`): the leaf, reached through the child
        if let Some((bundle, place)) = self.state.design.child_bundle_place(expr).filter(|(_, place)| self.state.design.leaf_owner(place.declaration).is_some()) {
            let BodyExpressionKind::Field { expression: instance, .. } = self.state.design.expression_node(bundle).kind.clone() else { return None };
            self.infer_receiver(instance)?;
            if self.state.design.is_bundle_group(place.declaration) {
                return self.bundle_as_value(expr);
            }
            self.element_indexes(&place);
            return self.item_type(place.declaration, file, node.span).and_then(|read| read.element_at(place.elements.len()));
        }
        // a field of a bundle handle (`self.p`): read through the handle (`references.rs`)
        if let Some((_, ty)) = self.bundle_handle_field(expr) {
            return if self.is_bundle_type(&ty) && !self.state.design.is_method_receiver(expr) && !self.state.design.is_field_base(expr) { self.bundle_read(expr) } else { Some(Self::handle_read_type(&ty)) };
        }
        // the `analog` `let` of a child, at the host's path `inst.analog.name` (§8.2.8): typed as the `let` of its block
        if let Some(read) = self.state.design.analog_let_read(expr) {
            self.infer_receiver(read.instance)?;
            return self.item_type_of(read.instance, read.binding, file, node.span);
        }
        // an `analog` `let` of one placed through a template is an item only the folded module names, as any other is
        let receiver = &self.instance_read_through_template(*receiver);
        match res {
            // a node of an instance whose `let` is being typed (`let p = D2(q.sn); let q = D2(p.sn);`, `let p = D2(p.sn);`): a
            // connection is hardware, not a value (§8.2.14), so the cycle it closes holds an unknown, the node (§8.3.5)
            PomResolution::Declaration(item) if self.is_node_item(*item) && self.names_an_open_instance(*receiver) => {
                self.open_instance(*receiver)?;
                self.item_type_of(*receiver, *item, file, node.span)
            }
            PomResolution::Declaration(item) if self.is_child_item(*item) => {
                let held = self.infer_receiver(*receiver)?;
                // a member the result has, of the type a generic parameter stands for, is read before the item (§8.2.14)
                if self.expressions().has_field(&held, &name.text) {
                    return self.expressions().field_of_value(expr, *receiver, name);
                }
                self.item_type_of(*receiver, *item, file, node.span)
            }
            // A field of a value (§1.3.4): the type says whether it exists. A missing or private
            // item of a placed child already has its `E0343`.
            // `bank.c0.sn` where `c0` is placed through a callable param (`cell: C`, `C: Fn(..)`): the module is the
            // template's, known at elaboration, which resolves the item (`E0343` for a missing or private one, §8.4.8); a node
            // until a context wants a value of it (`template_items.rs`)
            _ if self.placed_through_a_value(*receiver) => {
                // through an instance whose `let` is being typed (`let p = Bank::<_>(p.c0.sn) { .. };`) the read is a node, a
                // connection; a context that wants a value of it reads the open `let` itself (`template_items.rs`, `E0332`)
                if let Some(binding) = self.open_head(*receiver) {
                    self.open_instance(*receiver)?;
                    self.state.modules.open_template_reads.insert(expr, binding);
                } else {
                    self.infer_receiver(*receiver)?;
                }
                self.state.modules.template_reads.insert(expr);
                Some(CheckedType::AnyNode)
            }
            _ => self.expressions().field_of_value(expr, *receiver, name),
        }
    }

    /// The type of the item `name` of a value of the module `module` (`c.up`, `c` a loop variable or a closure parameter over
    /// an array of instances): that of the `pub` item, `None` for a name that is none. A run holds no value of a module, which
    /// elaboration says where the value is read (`E0112`), so the read has its type as any other and what follows it is typed.
    pub(in crate::types) fn module_value_item(&mut self, module: &Nominal, name: &str, file: crate::pom::FileId, span: crate::msl::Span) -> Option<CheckedType> {
        let item = self.state.design.public_member(module.declaration, name)?;
        let declared = self.item_type(item, file, span)?;
        Some(self.generics().nominal_substitution(module).apply(&declared))
    }

    /// The instance the field read of `receiver` names an item of: that of `inst.analog` when only the folded template names its module
    /// (its `analog` `let`s are not known while the reader is typed), else `receiver`.
    pub(super) fn instance_read_through_template(&mut self, receiver: BodyExpressionId) -> BodyExpressionId {
        match self.state.design.analog_component_of(receiver) {
            Some(instance) if self.placed_through_a_value(instance) => instance,
            _ => receiver,
        }
    }

    /// Whether `receiver` (a name, possibly reached through a child: `c0`, `bank.c0`) is bound by a `let` to a placement through a
    /// value whose module the POM does not name, a call of a callable param of a module or of a head only its type tells the module
    /// of: the items of that instance are linked to nothing, and only the folded template names them (§8.4.8).
    pub(super) fn placed_through_a_value(&mut self, receiver: BodyExpressionId) -> bool {
        let mut at = receiver;
        loop {
            match &self.state.design.expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Index { expression: inner, .. } => at = *inner,
                _ => break,
            }
        }
        let binding = match &self.state.design.expression_node(at).kind {
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) => decl,
                _ => return false,
            },
            BodyExpressionKind::Field { resolution: PomResolution::Declaration(decl), .. } => *decl,
            _ => return false,
        };
        let Some(parent) = self.state.design.declaration_data(binding).parent else { return false };
        let DeclarationKind::Let(data) = &self.state.design.declaration_data(parent).kind else { return false };
        let value = self.state.design.inside_parentheses(data.value);
        let BodyExpressionKind::Call { callee, class, .. } = &self.state.design.expression_node(value).kind else { return false };
        // whether the type of the head decides the placement is known once the `let` is typed, whatever the order it is read in
        if matches!(class, CallClass::Function) {
            self.type_module_let_read(binding);
            if self.state.result.is_typed_placement(value) {
                return true;
            }
        }
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(*callee).kind else { return false };
        match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
            Some(PomResolution::Declaration(param)) => matches!(self.state.design.declaration_data(param).kind, DeclarationKind::Param(_)) && self.generics().module_param_callable(param).is_some(),
            _ => false,
        }
    }

    /// Whether `item` is a node of a module: a port or a signal whose type is a nature.
    fn is_node_item(&self, item: DeclarationId) -> bool {
        let ty = match &self.state.design.declaration_data(item).kind {
            DeclarationKind::Port(p) => p.value_type,
            DeclarationKind::Signal(s) => s.value_type,
            _ => return false,
        };
        self.state.design.nature_of(ty).is_some()
    }

    /// Whether `receiver` names an instance whose `let` is being typed, directly (`p`) or as the head of a chain of children
    /// (`b.c0`, `p.cells[1]`): its placement records the module before it types its arguments (`ModuleTyping::placement`).
    fn names_an_open_instance(&self, receiver: BodyExpressionId) -> bool {
        self.open_head(receiver).is_some()
    }

    /// The `let` being typed that `receiver` names as the head of a chain of children, through any depth of reach and the
    /// iterations of a generation (`p`, `b.c0`, `p.cells[1]`, `p.c0.c1`), when its placement records its module already.
    fn open_head(&self, receiver: BodyExpressionId) -> Option<DeclarationId> {
        match &self.state.design.expression_node(receiver).kind {
            BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Index { expression: inner, .. } => self.open_head(*inner),
            BodyExpressionKind::Path(path) => {
                self.open_placement(receiver)?;
                match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                    Some(PomResolution::Declaration(binding)) => Some(binding),
                    _ => None,
                }
            }
            BodyExpressionKind::Field { expression: inner, resolution: PomResolution::Declaration(item), .. } if self.is_child_item(*item) && !self.is_node_item(*item) => self.open_head(*inner),
            _ => None,
        }
    }

    /// The type of `receiver`, an instance [`ModuleTyping::names_an_open_instance`] accepts, recorded on each step of the chain: the
    /// module its open `let` places, then each child's own type. `None` after a diagnostic.
    fn open_instance(&mut self, receiver: BodyExpressionId) -> Option<CheckedType> {
        let node = self.state.design.expression_node(receiver).clone();
        let ty = match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => self.open_instance(*inner)?,
            // an iteration of a placement in generation: the element of the array of its instances (§8.2.23)
            BodyExpressionKind::Index { expression: inner, index } => {
                let whole = self.open_instance(*inner)?;
                self.expressions().infer(*index);
                match whole {
                    CheckedType::Array(element, _) => *element,
                    other => other,
                }
            }
            BodyExpressionKind::Path(_) => CheckedType::module(self.open_placement(receiver)?),
            BodyExpressionKind::Field { expression: inner, resolution: PomResolution::Declaration(item), .. } => {
                self.open_instance(*inner)?;
                let file = self.file_of_expression(receiver);
                self.item_type(*item, file, node.span)?
            }
            _ => return None,
        };
        self.state.result.expressions[receiver.index()] = Some(ty.clone());
        Some(ty)
    }

    /// The module placed by the `let` the path `receiver` names while that `let` is being typed. `None` for any other path.
    fn open_placement(&self, receiver: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(receiver).kind else { return None };
        let Some(PomResolution::Declaration(binding)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else { return None };
        let value = self.state.design.inside_parentheses(*self.state.modules.lets_open.get(&binding)?);
        match self.state.result.callees.get(&value) {
            Some(crate::types::Callee::Module(module)) => Some(*module),
            _ => None,
        }
    }

    /// The target `inst.name` of a definition or a commit when `item` is a resolved carrier of the child that this module may
    /// drive (§5.2.2: any module that sees a `pub` signal drives it, §22.3): the nature has an `impl Resolve`, the item is no
    /// `in` port; an array of them is driven element by element. `None` leaves the field to `E0222`: a carrier with one driver is written by its own module.
    pub(in crate::types) fn reached_drive_target(&mut self, place: BodyExpressionId, item: DeclarationId) -> Option<DriveTarget> {
        let (declared, direction) = match self.state.design.declaration_data(item).kind.clone() {
            DeclarationKind::Port(p) => (p.value_type, p.direction),
            DeclarationKind::Signal(s) => (s.value_type, None),
            _ => return None,
        };
        let ty = self.carriers().port_type(declared)?;
        let CheckedType::Carrier { nature, value } = ty.innermost().clone() else { return None };
        if direction == Some(crate::msl::ast::Direction::In) || !crate::types::analog::nature_rules::NatureRules::of_carrier(&self.state.traits, nature, &value).resolved {
            return None;
        }
        let BodyExpressionKind::Field { expression: receiver, .. } = self.state.design.expression_node(place).kind.clone() else { return None };
        self.infer_receiver(receiver)?;
        let written = self.carriers().read_type(item, declared)?;
        // one written in generation is the array of its elements, seen from outside its loops (§8.2.23)
        let (owner, own) = (self.state.design.leaf_owner(item).unwrap_or(item), written.array_levels());
        let held = self.generated_type(owner, written);
        let levels = ty.array_levels() + held.array_levels() - own;
        self.state.result.expressions[place.index()] = Some(held.clone());
        Some(DriveTarget { carrier: item, held, element: Element::Whole, levels: Some(levels), reached: true })
    }

    /// The receiver of `inst.name`: an instance named there is the place a member is read from, not
    /// a value read (§8.2.14, so no `E0333`); any other receiver is inferred as usual.
    pub(super) fn infer_receiver(&mut self, receiver: BodyExpressionId) -> Option<CheckedType> {
        if let BodyExpressionKind::Path(path) = &self.state.design.expression_node(receiver).kind {
            if let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                // a placement in generation is the array of its instances; inside its loops the name is the iteration's (§8.2.23)
                let local = self.binding_type(decl).map(|whole| self.generated_local(receiver, decl, whole));
                if let Some(instance @ CheckedType::Module(_)) = local {
                    // a template held by a function parameter (`self` of an `impl` on a module type, §3.1.4) is a value read
                    if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::FnParam(_)) {
                        self.state.result.expressions[receiver.index()] = Some(instance.clone());
                    }
                    return Some(instance);
                }
            }
        }
        self.expressions().infer(receiver)
    }

    /// The param `recv` names (through parentheses) and its type: a param of the module being
    /// checked, `f64` or `bool`.
    pub(in crate::types) fn param_receiver(&mut self, recv: BodyExpressionId) -> Option<(DeclarationId, CheckedType)> {
        match &self.state.design.expression_node(recv).kind {
            BodyExpressionKind::Parenthesized(inner) => self.param_receiver(*inner),
            BodyExpressionKind::Path(path) => {
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else { return None };
                let DeclarationKind::Param(p) = self.state.design.declaration_data(decl).kind.clone() else { return None };
                self.expressions().lower_type(p.value_type).map(|ty| (decl, ty))
            }
            _ => None,
        }
    }

    /// The type of the params that `value` names, one of them at `levels` 0 and an array written in place of them at each level above
    /// (`[x, y]`, `[x; 2]`), when they are of one type (§3.1.6). `None` when a part of it names no param.
    pub(in crate::types) fn params_named(&mut self, value: BodyExpressionId, levels: usize) -> Option<CheckedType> {
        let Some(below) = levels.checked_sub(1) else { return self.param_receiver(value).map(|(_, held)| held) };
        let design = self.state.design;
        match &design.expression_node(design.inside_parentheses(value)).kind {
            BodyExpressionKind::Array(items) => {
                let (first, rest) = items.split_first()?;
                let held = self.params_named(*first, below)?;
                rest.iter().all(|item| self.params_named(*item, below).as_ref() == Some(&held)).then_some(held)
            }
            BodyExpressionKind::ArrayRepeat { element, .. } => self.params_named(*element, below),
            _ => None,
        }
    }

    /// Records `value`, an array written in place of the names of params, and the arrays in it, as ones of references (§3.1.6).
    pub(in crate::types) fn note_param_arrays(&mut self, value: BodyExpressionId) {
        let written = self.state.design.inside_parentheses(value);
        let elements = match &self.state.design.expression_node(written).kind {
            BodyExpressionKind::Array(items) => items.clone(),
            BodyExpressionKind::ArrayRepeat { element, .. } => vec![*element],
            _ => return,
        };
        self.state.result.handles.insert_param_array(written);
        elements.into_iter().for_each(|element| self.note_param_arrays(element));
    }

    /// `r.changed()` (an `Event`: the param changed by a host `set`) or `r.prev()` (the param's value
    /// before its latest `set`, its own value before any) on the param `recv` (§5.3.1). A param is
    /// known, so `prev()` has the param's type and is not flagged.
    pub(in crate::types) fn param_history(&mut self, expr: BodyExpressionId, changed: bool, recv: BodyExpressionId, args: &[crate::pom::BodyArgument]) -> Option<CheckedType> {
        let (_, ty) = self.param_receiver(recv)?;
        self.expressions().apply(expr, &[], args)?;
        self.expressions().infer(recv);
        self.state.result.builtins.insert(expr, if changed { crate::types::Builtin::Changed } else { crate::types::Builtin::Prev });
        Some(if changed { CheckedType::Event } else { ty })
    }

    /// Whether `item` is a port, a signal, a param or a `let` name of a module: what `inst.name`
    /// may name.
    pub(super) fn is_child_item(&self, item: DeclarationId) -> bool {
        match &self.state.design.declaration_data(item).kind {
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) | DeclarationKind::Param(_) => true,
            DeclarationKind::Binding(_) => self.state.design.declaration_data(item).parent.is_some_and(|l| matches!(self.state.design.declaration_data(l).kind, DeclarationKind::Let(_))),
            _ => false,
        }
    }

    /// The type a read of the `item` of the instance `receiver` names has: a length over the params and the generic arguments of its
    /// module is the one that instance has, noted for the bodies of the module that reads it.
    fn item_type_of(&mut self, receiver: BodyExpressionId, item: DeclarationId, file: crate::pom::FileId, span: crate::msl::Span) -> Option<CheckedType> {
        let declared = self.item_type(item, file, span)?;
        // two reads of one instance are one length, as two lengths written alike are (§1.2.3)
        let instance = self.generics().canonical_length(receiver);
        let read = declared.read_through(instance);
        if let Some(module) = self.state.generics.module() {
            let known = self.state.result.placed_terms.entry(module).or_default();
            for placed in read.placed_terms() {
                if !known.contains(&placed) {
                    known.push(placed);
                }
            }
        }
        Some(read)
    }

    /// The type the child's module gives its `item`.
    fn item_type(&mut self, item: DeclarationId, file: crate::pom::FileId, span: crate::msl::Span) -> Option<CheckedType> {
        match self.state.design.declaration_data(item).kind.clone() {
            DeclarationKind::Port(p) => self.carriers().read_type(item, p.value_type),
            // one written in generation is the array of its elements, seen from outside its loops (§8.2.23)
            DeclarationKind::Signal(s) => {
                let read = self.carriers().read_type(item, s.value_type)?;
                Some(self.generated_type(self.state.design.leaf_owner(item).unwrap_or(item), read))
            }
            DeclarationKind::Param(p) => self.expressions().lower_type(p.value_type),
            _ => {
                let module = self.module_of_let(item)?;
                self.check_ahead(module);
                let found = self.state.result.locals.get(&item).cloned();
                if found.is_none() && !self.state.values.is_poisoned(item) {
                    // the `let` is being typed: the read of it closes a cycle through a child of the same module
                    let name = self.state.design.declaration_data(item).name.as_ref().map_or("", |name| name.text.as_str()).to_string();
                    self.coded(file, "E0332", span, format!("the `let` `{name}` reads itself through a child of its own module (§8.2.16)"), "a `let` that reads itself");
                    self.state.values.poison(item);
                }
                found
            }
        }
    }

    /// The module whose body holds the `let` that binds `binding`.
    fn module_of_let(&self, binding: DeclarationId) -> Option<DeclarationId> {
        let mut at = self.state.design.declaration_data(binding).parent;
        while let Some(decl) = at {
            match &self.state.design.declaration_data(decl).kind {
                DeclarationKind::Module(_) => return Some(decl),
                // an `analog` `let` is in its behavior block, which names its module
                DeclarationKind::Behavior(behavior) => return behavior.module,
                _ => {}
            }
            at = self.state.design.declaration_data(decl).parent;
        }
        None
    }
}
