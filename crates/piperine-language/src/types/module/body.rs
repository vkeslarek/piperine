//! The pass over one module: its items in three phases, its behaviors, its placements.

use crate::msl::Span;
use crate::msl::ast::Literal;
use crate::refusal::forms::ValueForm;
use crate::pom::{BehaviorKind, BodyExpressionId, DeclarationData, DeclarationId, DeclarationKind, FileId, GenericArgumentNode, GenericParamData, LanguageItem, PortKind};
use crate::types::analog::nature_rules::NatureRules;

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
            if phase == ItemPhase::Declarations {
                self.bundle_item(child);
            }
            return;
        }
        // nothing more is said of the fields of a bundle whose own type is refused
        if self.state.design.leaf_owner(child).is_some_and(|owner| self.state.modules.refused_bundles.contains(&owner)) {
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
            (other, ItemPhase::Declarations) => self.broken_invariant(item.file, item.span, &format!("a {} inside a module passed the parser", other.label().to_lowercase())),
            (_, _) => {}
        }
    }

    /// The type the bundle port or signal `bundle` is declared with (§3.8.7), and the arguments the initial values of its fields read.
    fn bundle_item(&mut self, bundle: DeclarationId) {
        if self.state.design.is_bundle_owner(bundle) {
            let Some(declared) = self.declared_bundle_type(bundle) else {
                self.state.modules.refused_bundles.insert(bundle);
                return;
            };
            if let DeclarationKind::Signal(signal) = &self.state.design.declaration_data(bundle).kind {
                self.refuse_type_over_an_index(bundle, signal.value_type, &declared);
            }
        }
        self.arguments_of_initial_values(bundle);
    }

    /// The arguments of the bundle port or signal `bundle` that the initial values of its fields read (§7 rule 10): a const one is a
    /// const generic argument where it is written, so a param it reads fixes structure (§8.1.2).
    fn arguments_of_initial_values(&mut self, bundle: DeclarationId) {
        let mut typed = Vec::new();
        for (parameter, argument) in self.state.design.bundle_leaves(bundle).iter().flat_map(|leaf| leaf.arguments.iter()) {
            if typed.contains(&argument) {
                continue;
            }
            typed.push(argument);
            // a refusal is reported where the argument is written
            match argument {
                GenericArgumentNode::Const(expression) => {
                    let file = self.state.design.declaration_data(self.state.design.expression_node(*expression).owner).file;
                    if self.generics().const_term(*expression, file).is_some() {
                        self.type_of_argument(*parameter, *expression);
                    }
                }
                GenericArgumentNode::Type(ty) => {
                    let _ = self.expressions().lower_type(*ty);
                }
            }
        }
    }

    /// Types `argument`, given to the const parameter `parameter`, at the type of the parameter, where the fold of it read no type of it
    /// (`P<2>`): the elaborator evaluates it for the initial values that read the parameter.
    fn type_of_argument(&mut self, parameter: DeclarationId, argument: BodyExpressionId) {
        let DeclarationKind::GenericParam(GenericParamData::Const { value_type, .. }) = self.state.design.declaration_data(parameter).kind else { return };
        if self.state.result.value_type(argument).is_none()
            && let Some(ty) = self.expressions().lower_type(value_type)
        {
            self.within(TypeCheckContext::Const, |this| this.expressions().check(argument, &ty));
        }
    }

    /// Every item of `items` in the declarations phase, then the `let`s phase, then the definitions phase.
    fn module_items_in_phases(&mut self, items: &[DeclarationId]) {
        for phase in [ItemPhase::Declarations, ItemPhase::Lets, ItemPhase::Definitions] {
            for child in items.iter().copied() {
                self.module_item(child, phase);
            }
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
        let cosim = self.extern_abi(&data);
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
        self.module_items_in_phases(&items);
        if cosim {
            self.cosim_ports(&data.children);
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
                    // judged once what the block calls is typed too
                    self.state.analog.note_block(behavior);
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

/// Why one carrier of a `"cosim"` port is outside §8.5.11.
enum CosimPortFault {
    /// A node, a value or anything that is no carrier.
    NotACarrier,
    /// An array of arrays of carriers.
    NestedArray,
    /// A carrier of a resolved or signal-flow nature, which more than one module may drive.
    NotOneDriver,
}

impl CosimPortFault {
    /// What the port is, as the message says it.
    fn text(&self) -> &'static str {
        match self {
            CosimPortFault::NotACarrier => "is no carrier",
            CosimPortFault::NestedArray => "is an array of arrays",
            CosimPortFault::NotOneDriver => "is a carrier of a nature that is not one-driver discrete",
        }
    }
}

impl ModuleTyping<'_, '_> {
    /// Whether the module `data` is an `extern "cosim"` module, which runs (§8.5.11, its ports checked after they are typed);
    /// every other extern module is refused by its ABI string (`P0001`).
    fn extern_abi(&mut self, data: &DeclarationData) -> bool {
        let DeclarationKind::Module(m) = &data.kind else { return false };
        let cosim = m.abi.as_ref().is_some_and(Literal::is_cosim_abi);
        if let Some(abi) = m.abi.as_ref().filter(|_| !cosim) {
            self.refuse_with(data.file, data.span, ValueForm::ExternModule, [format!("{:?}", abi.str_value().unwrap_or_default())]);
        }
        cosim
    }

    /// §8.5.11: each port of a `"cosim"` module is a carrier of a one-driver discrete nature, or an array of them, `in` or
    /// `out`; a bundle port stands for its leaves in field order, each held to the same rule (D9). One `E0374` per port, at
    /// its type, naming the first leaf outside the rule; a direction is checked by §8.1.5 and §7 rule 2, as in every module. A value input is `E0370`'s, not this rule's.
    fn cosim_ports(&mut self, children: &[DeclarationId]) {
        for port in children.iter().copied() {
            let data = self.state.design.declaration_data(port).clone();
            let DeclarationKind::Port(written) = &data.kind else { continue };
            if written.kind == PortKind::ValueInput {
                continue;
            }
            let leaves: Vec<(DeclarationId, Option<String>)> = if self.state.design.is_bundle_owner(port) {
                self.state.design.bundle_leaves(port).iter().filter(|leaf| !leaf.nested).map(|leaf| (leaf.declaration, Some(leaf.path.clone()))).collect()
            } else {
                vec![(port, None)]
            };
            let fault = leaves.into_iter().find_map(|(leaf, path)| self.cosim_carrier_fault(leaf).map(|fault| (fault, path)));
            if let Some((fault, path)) = fault {
                let span = self.state.design.type_node(written.value_type).span;
                self.cosim_port_error(data.file, span, data.name.as_ref().map_or("?", |name| name.text.as_str()), path, &fault);
            }
        }
    }

    /// Why the port or leaf `leaf` is outside §8.5.11, `None` when it is a carrier of a one-driver discrete nature or an array
    /// of them. A missing direction is not this rule's: an undirected port is `E0310` (§8.1.5) at the same span, an undirected
    /// field `E0261` (§7 rule 2).
    fn cosim_carrier_fault(&self, leaf: DeclarationId) -> Option<CosimPortFault> {
        let element = match self.state.result.carriers.get(&leaf) {
            Some(CheckedType::Array(element, _)) => element.as_ref(),
            Some(carrier) => carrier,
            None => return Some(CosimPortFault::NotACarrier),
        };
        match element {
            CheckedType::Carrier { nature, value } if !NatureRules::of_carrier(&self.state.traits, *nature, value).one_driver => Some(CosimPortFault::NotOneDriver),
            CheckedType::Carrier { .. } => None,
            CheckedType::Array(..) => Some(CosimPortFault::NestedArray),
            _ => Some(CosimPortFault::NotACarrier),
        }
    }

    /// The `E0374` of the port `name`, or of its leaf at `path`.
    fn cosim_port_error(&mut self, file: FileId, span: Span, name: &str, path: Option<String>, fault: &CosimPortFault) {
        let subject = match path {
            Some(path) => format!("the field `{path}` of the bundle port `{name}`"),
            None => format!("the port `{name}`"),
        };
        let message = format!(
            "{subject} {}: a port of an `extern \"cosim\"` module is a carrier of a one-driver discrete nature, an array of them, or a bundle of them, each `in` or `out` (§8.5.11)",
            fault.text()
        );
        self.coded(file, "E0374", span, message, "a port kind the ABI does not allow");
    }
}
