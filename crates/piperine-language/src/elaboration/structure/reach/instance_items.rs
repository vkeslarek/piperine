//! The items a module reads of the instances it places where a constant is needed (`g.n` in a length, in the value of a param; §8.2.8),
//! folded before its body is lowered: a param is what its placement gives it, a `let` is computed over the params of its instance.
//!
//! The value of one may be written over another (`let h = H(s) { m: g.n };`), in any order of the source, so each that waits is read again
//! until a pass finds no more. No read is followed into another, and one that never gets a value has the reason of its last read.

use std::collections::BTreeMap;

use crate::elaboration::constants::{Bindings, ConstFault, HeldConstant, InstanceItem, InstanceValue};
use crate::elaboration::structure::StructureLowering;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, PomResolution};
use crate::types::{CheckedType, Substitution};

use super::placed_lengths::PlacedInstanceReading;

impl StructureLowering<'_, '_, '_> {
    /// Folds the items `module`, the module of the frame `frame`, whose keys and generation are the active ones, reads of its instances:
    /// the bindings of the frame hold them.
    pub(in crate::elaboration::structure) fn hold_instance_items(&mut self, frame: usize, module: DeclarationId) {
        // the paths are those of the body being lowered
        self.state.structure.settled_instances.clear();
        if self.state.types.instance_reads(module).is_empty() {
            return;
        }
        let prefix = self.state.structure.frames[frame].prefix.clone();
        self.settle_instance_items(module, &prefix);
        self.state.structure.frames[frame].instance_items = Bindings::new().reading_the_instances_of(&self.state.structure.body_keys);
    }

    /// Finds the value of each item `module`, whose instances are named under `prefix`, reads of them: the active bindings hold it.
    fn settle_instance_items(&mut self, module: DeclarationId, prefix: &str) {
        let mut waiting: Vec<BodyExpressionId> = self.state.types.instance_reads(module).iter().copied().filter(|read| self.reads_a_value(*read)).collect();
        for read in &waiting {
            self.hold_item(*read, InstanceItem::Waiting);
        }
        let mut faults = BTreeMap::new();
        let mut endless = None;
        while endless.is_none() {
            let before = waiting.len();
            faults.clear();
            waiting.retain(|read| {
                // the chain of instances is as long through every other read
                let found = if endless.is_some() { None } else { self.read_quietly(*read, prefix) };
                match found {
                    Some(Ok(values)) => {
                        self.hold_item(*read, InstanceItem::Values(values));
                        return false;
                    }
                    Some(Err(fault)) if fault.is_endless_placement() => endless = Some(fault),
                    Some(Err(fault)) => {
                        faults.insert(*read, fault);
                    }
                    None => {}
                }
                true
            });
            if waiting.is_empty() || waiting.len() == before {
                break;
            }
        }
        if let Some(fault) = endless {
            return waiting.into_iter().for_each(|read| self.hold_item(read, InstanceItem::Refused(fault.clone())));
        }
        self.refuse_items(&waiting, &faults);
    }

    /// The reads `waiting` have no value: each has its reason of `faults`, the last of each.
    fn refuse_items(&mut self, waiting: &[BodyExpressionId], faults: &BTreeMap<BodyExpressionId, ConstFault>) {
        for read in waiting.iter().copied() {
            match faults.get(&read) {
                Some(_) => self.hold_item(read, InstanceItem::Refused(self.reason_of(read, faults))),
                // the read names no instance of this body: it says so where it is lowered
                None => {
                    self.state.structure.body_keys.forget_instance_item(read);
                    self.state.constants.forget_instance_item(read);
                }
            }
        }
    }

    /// Why the read `read` has no value, `faults` that of each read left: the fault at the end of the reads that wait for one another.
    fn reason_of(&self, read: BodyExpressionId, faults: &BTreeMap<BodyExpressionId, ConstFault>) -> ConstFault {
        let design = self.state.design;
        let mut chain = vec![read];
        let mut at = read;
        while let Some(ConstFault::Waiting { expression: next }) = faults.get(&at) {
            if let Some(start) = chain.iter().position(|met| met == next) {
                return self.reads_itself(&chain[start..]);
            }
            chain.push(*next);
            at = *next;
        }
        match faults.get(&at) {
            Some(ConstFault::UnboundParam { expression, param }) => {
                let name = design.declaration_data(*param).name.as_ref().map_or("", |name| name.text.as_str());
                ConstFault::Dynamic { expression: *expression, what: format!("the param `{name}`, which has no value at elaboration") }
            }
            Some(fault) => fault.clone(),
            None => ConstFault::Dynamic { expression: at, what: format!("`{}`, an item of no instance of this body", design.written_text(at)) },
        }
    }

    /// The fault of the reads `cycle`, each of which waits for the next and the last for the first: `E0332`, at the first of the source,
    /// so that each of them has the same one.
    fn reads_itself(&self, cycle: &[BodyExpressionId]) -> ConstFault {
        let first = cycle.iter().enumerate().min_by_key(|(_, read)| **read).map_or(0, |(place, _)| place);
        let turned: Vec<BodyExpressionId> = cycle[first..].iter().chain(&cycle[..=first]).copied().collect();
        let names: Vec<String> = turned.iter().map(|read| format!("`{}`", self.state.design.written_text(*read))).collect();
        let message = format!("the value of {} depends on itself: {} (§8.2.16)", names[0], names.join(" -> "));
        ConstFault::Coded { expression: turned[0], code: "E0332", message, label: "a value that reads itself" }
    }

    /// The read `read` is `item` for the active bindings.
    fn hold_item(&mut self, read: BodyExpressionId, item: InstanceItem) {
        self.state.structure.body_keys.hold_instance_item(read, item.clone());
        self.state.constants.hold_instance_item(read, item);
    }

    /// Whether the read `read` is of a value a const expression computes with: a text, a template and a function value have forms of their
    /// own.
    fn reads_a_value(&self, read: BodyExpressionId) -> bool {
        !matches!(self.typed(read), None | Some(CheckedType::Str | CheckedType::Fn(..) | CheckedType::Module(_)))
    }

    /// [`values_of_the_item`](Self::values_of_the_item), reporting nothing: what is wrong with a placement is the placement's own
    /// diagnostic.
    fn read_quietly(&mut self, read: BodyExpressionId, prefix: &str) -> Option<Result<Vec<InstanceValue>, ConstFault>> {
        let reported = self.state.diagnostics.len();
        let found = self.values_of_the_item(read, prefix);
        self.state.diagnostics.truncate(reported);
        found
    }

    /// The value of the item `read` reads in each instance it may name; `None` when it names none.
    fn values_of_the_item(&mut self, read: BodyExpressionId, prefix: &str) -> Option<Result<Vec<InstanceValue>, ConstFault>> {
        let BodyExpressionKind::Field { expression: receiver, name, resolution } = self.state.design.expression_node(read).kind.clone() else { return None };
        let instances = self.named_instances(receiver, prefix);
        let mut values = Vec::new();
        for instance in &instances {
            let item = match resolution {
                PomResolution::Declaration(item) => item,
                _ => self.visible_item(instance.module, &name.text)?,
            };
            match self.value_of_the_item(read, item, instance) {
                Ok(value) => values.push(InstanceValue { ordinals: instance.ordinals.clone(), value }),
                Err(fault) => return Some(Err(fault)),
            }
        }
        (!values.is_empty()).then_some(Ok(values))
    }

    /// The value of the item `item` of `instance`, read at `read`.
    fn value_of_the_item(&mut self, read: BodyExpressionId, item: DeclarationId, instance: &PlacedInstanceReading) -> Result<HeldConstant, ConstFault> {
        let value = match self.state.design.declaration_data(item).kind {
            DeclarationKind::Param(_) => match (instance.params.tree(item), instance.params.get(item)) {
                (Some(tree), _) => HeldConstant::Composite(tree.clone()),
                (None, Some(constant)) => HeldConstant::Known(constant),
                (None, None) => return Err(instance.fault_of(item).unwrap_or(ConstFault::Dynamic { expression: read, what: "a param its placement leaves unbound".to_string() })),
            },
            DeclarationKind::Binding(_) => {
                let params = self.params_with_instances(instance);
                let outer = (self.state.constants.set_frame_params(params.clone()), self.state.constants.set_substitution(instance.substitution.clone()));
                let value = self.state.constants.item_value(read, item, &params);
                self.state.constants.set_frame_params(outer.0);
                self.state.constants.set_substitution(outer.1);
                value?
            }
            _ => return Err(ConstFault::Dynamic { expression: read, what: "a node or a carrier of an instance".to_string() }),
        };
        // whether the read stays live, which freezes nothing, is known once the body is lowered
        let frozen = std::mem::take(&mut self.state.digital.structure.frozen_params);
        self.freeze_params_of_the_instance(instance, item);
        let found = std::mem::replace(&mut self.state.digital.structure.frozen_params, frozen);
        self.state.digital.structure.live_siblings.defer(read, found);
        Ok(value)
    }

    /// The params of `instance` with what its module reads of the instances it places itself, found once for the body being lowered.
    pub(super) fn params_with_instances(&mut self, instance: &PlacedInstanceReading) -> Bindings {
        if self.state.types.instance_reads(instance.module).is_empty() {
            return instance.params.clone();
        }
        if let Some(known) = self.state.structure.settled_instances.get(&instance.path).filter(|known| known.is_of(instance)) {
            return known.bindings.clone();
        }
        let bindings = if self.state.constants.limits().passed_by_instance_depth(instance.path.matches('.').count()) {
            self.refused_as_endless(instance)
        } else {
            crate::stack::Stack::wide(|| {
                self.with_generation_under(&instance.params, &instance.substitution, instance.module, |this| {
                    this.settle_instance_items(instance.module, &format!("{}.", instance.path));
                    this.state.structure.body_keys.clone()
                })
            })
        };
        self.state.structure.settled_instances.insert(instance.path.clone(), SettledInstance::new(instance, bindings.clone()));
        bindings
    }

    /// The params of `instance`, placed past the instance depth: each read its module makes of an instance is `E0341` (Appendix C.2).
    fn refused_as_endless(&self, instance: &PlacedInstanceReading) -> Bindings {
        let mut bindings = instance.params.clone();
        for read in self.state.types.instance_reads(instance.module) {
            bindings.hold_instance_item(*read, InstanceItem::Refused(ConstFault::endless_placement(*read, self.state.constants.limits().instance_depth)));
        }
        bindings
    }
}

/// What the module of an instance reads of the instances it places, as found for the params and the generic arguments of the instance.
pub(in crate::elaboration) struct SettledInstance {
    /// The module placed.
    module: DeclarationId,
    /// The params they were found for.
    params: Bindings,
    /// The generic arguments they were found for.
    substitution: Substitution,
    /// The params with what was found.
    bindings: Bindings,
}

impl SettledInstance {
    /// What was found for `instance`: `bindings`.
    fn new(instance: &PlacedInstanceReading, bindings: Bindings) -> SettledInstance {
        SettledInstance { module: instance.module, params: instance.params.clone(), substitution: instance.substitution.clone(), bindings }
    }

    /// Whether it was found for `instance` as it is now: its params change while the reads they are made of wait.
    fn is_of(&self, instance: &PlacedInstanceReading) -> bool {
        self.module == instance.module && self.params == instance.params && self.substitution == instance.substitution
    }
}
