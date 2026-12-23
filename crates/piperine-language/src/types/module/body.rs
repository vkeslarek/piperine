//! The pass over one module: its items in three phases, its behaviors, its placements.

use crate::refusal::forms::ValueForm;
use crate::pom::{BehaviorKind, DeclarationId, DeclarationKind, LanguageItem};

use super::ModuleTyping;
use crate::types::check::TypeCheckContext;
use crate::types::CheckedType;

/// The order a module body is checked in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ItemPhase {
    /// Ports, params and signals.
    Declarations,
    /// Named expressions, which read the declarations.
    Lets,
    /// Definitions, which read both.
    Definitions,
}

impl ModuleTyping<'_, '_> {
    /// Whether `decl`, or a declaration above it, is a generation `for`/`if` (a module body item generated per iteration).
    pub(in crate::types) fn inside_generation(&self, decl: DeclarationId) -> bool {
        let mut at = Some(decl);
        while let Some(current) = at {
            if matches!(self.state.design.declaration_data(current).kind, DeclarationKind::Generation(_)) {
                return true;
            }
            at = self.state.design.declaration_data(current).parent;
        }
        false
    }

    /// One item of a module body (or of a generation in it) in `phase`.
    fn module_item(&mut self, child: DeclarationId, phase: ItemPhase) {
        let item = self.state.design.declaration_data(child).clone();
        // a bundle is no value, carrier or node: its fields are the items (`pom/bundles.rs`)
        if self.state.design.is_bundle_owner(child) || self.state.design.is_bundle_group(child) {
            if let (DeclarationKind::Signal(signal), ItemPhase::Declarations) = (&item.kind, phase)
                && let Some(condition) = signal.where_
            {
                self.carriers().where_on_another_signal(condition, "a `where` stands on a signal of one carrier, not on a bundle (§5.1.11)");
            }
            return;
        }
        match (&item.kind, phase) {
            (DeclarationKind::Port(p), ItemPhase::Declarations) => self.modules().port(child, &p.clone(), item.file),
            (DeclarationKind::Param(p), ItemPhase::Declarations) => self.modules().param(child, &p.clone()),
            (DeclarationKind::Signal(s), ItemPhase::Declarations) => self.modules().signal(child, &s.clone()),
            (DeclarationKind::Let(_), ItemPhase::Lets) => self.modules().type_module_let(child),
            (DeclarationKind::Definition(d), ItemPhase::Definitions) => self.carriers().definition(&d.clone()),
            (DeclarationKind::Port(_) | DeclarationKind::Param(_) | DeclarationKind::Signal(_) | DeclarationKind::Let(_) | DeclarationKind::Definition(_), _) => {}
            (DeclarationKind::GenericParam(_) | DeclarationKind::Behavior(_) | DeclarationKind::Error, _) => {}
            // A closure's parameters (`|new, old| ..` of `limexp`, §22.2.4) are children of the
            // module that holds the closure, typed with it, not module items (design D9).
            (DeclarationKind::Binding(_), _) => {}
            (DeclarationKind::Generation(_), _) => self.modules().generation(child, phase == ItemPhase::Declarations, |this, inner| this.module_item(inner, phase)),
            (other, ItemPhase::Declarations) => self.refuse_with(item.file, item.span, ValueForm::InsideModule, [other.label().to_lowercase().to_string()]),
            (_, _) => {}
        }
    }

    /// A module of the reachable set: its params, nodes and placements, then its analog blocks.
    /// The modules it places are reached.
    pub(in crate::types) fn module(&mut self, decl: DeclarationId) {
        let generic_item = self.state.design.declaration_data(decl).generics_span.map(|_| decl);
        let outer = self.state.generics.replace_generic_item(generic_item);
        let (outer_module, outer_given) = (self.state.generics.replace_module(Some(decl)), self.state.generics.replace_given(None));
        self.module_of(decl);
        self.instance_multiplicity(decl);
        self.state.generics.replace_given(outer_given);
        self.state.generics.replace_module(outer_module);
        self.state.generics.replace_generic_item(outer);
    }

    /// Checks the `count` of the `impl InstanceMultiplicity` of the module `decl`, when it has one: the simulator calls it at each
    /// placement, with no call written (§8.5.6).
    fn instance_multiplicity(&mut self, decl: DeclarationId) {
        for count in self.state.traits.library_functions(LanguageItem::InstanceMultiplicityCount, &CheckedType::module(decl)) {
            self.reach(count);
            let name = self.state.design.declaration_data(decl).name.as_ref().map_or("", |name| name.text.as_str());
            let head = format!("impl InstanceMultiplicity for {name}");
            self.state.positions.note_count(count, &head);
        }
    }

    /// [`ModuleTyping::module`] with the generic item set: a generic module is typed once at its definition, its type and
    /// nature parameters opaque (`CheckedType::Param`) and its const parameters `ConstTerm::Param` (Q1 (c)).
    fn module_of(&mut self, decl: DeclarationId) {
        let data = self.state.design.declaration_data(decl).clone();
        let DeclarationKind::Module(m) = &data.kind else { return };
        // a core module (§8.5.17): its body is the simulator's, and its ports are bound at each placement (`connections`)
        if m.is_intrinsic() {
            return;
        }
        if data.generics_span.is_some() {
            self.generics().generic_signature(decl);
        }
        if m.abi.is_some() {
            self.refuse(data.file, data.span, ValueForm::ExternModule);
        }
        if let Some(cond) = m.where_ {
            // Part III §8 errors: the `where` after the port list that is not a `bool` const expression.
            self.state.positions.note_clause(cond, 9, "E0304", "the `where` of a module");
            self.within(TypeCheckContext::Const, |this| this.expressions().check_as(cond, &CheckedType::Bool, "E0304"));
        }
        // Ports, params and signals first, then the `let`s in order, then definitions: every
        // name of the body is visible in the whole body (§8.2), and a carrier's type is known
        // before anything reads it.
        self.state.carriers.reset_book();
        // each bundle port or signal is followed by the fields it stands for, typed like ports and signals of their own (§7 rule 14)
        let items = self.state.design.module_items(&data.children);
        for phase in [ItemPhase::Declarations, ItemPhase::Lets, ItemPhase::Definitions] {
            for child in items.iter().copied() {
                self.module_item(child, phase);
            }
        }
        self.carriers().definition_loops();
        self.modules().module_result(decl, m);
        for behavior in m.behaviors.iter().copied() {
            let b = self.state.design.declaration_data(behavior).clone();
            let DeclarationKind::Behavior(bd) = &b.kind else { continue };
            match bd.kind {
                BehaviorKind::Analog => {
                    self.state.values.set_context(TypeCheckContext::Analog);
                    self.expressions().statements(&bd.body, None);
                    self.state.values.set_context(TypeCheckContext::Module);
                }
                BehaviorKind::Digital => self.carriers().digital_block(behavior),
            }
        }
        // A placement no statement above typed (one written where only the module lists it).
        for instance in m.instances.iter().copied() {
            // a placement inside generation is typed with generation itself (T72); until then its loop variable has no type
            let in_generation = self.inside_generation(self.state.design.expression_node(instance).owner);
            if self.state.result.expressions[instance.index()].is_none() && !in_generation {
                self.state.positions.note(instance, 20, "a placement of a module body");
                self.expressions().infer(instance);
            }
        }
        // the carriers declared inside generation are the module's too, one array each (§8.2.23)
        let carriers = self.modules().generated_items(&items);
        self.modules().missing_initial_values(&carriers);
        self.carriers().initial_values_under_element_definitions(&carriers);
        self.carriers().defer_unfolded_overlaps();
        self.modules().handed_drives();
    }
}
