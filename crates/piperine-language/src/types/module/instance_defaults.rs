//! The `Default`s the instances of generic modules start their carriers at (§3.3.4). A generic module's own check knows a carried
//! type by its parameters' names, so the written `impl Default` of what an instance holds is reached from the instance: each
//! carrier of the module under the arguments the instance is given, and so on into what it places.

use std::collections::{BTreeMap, BTreeSet};

use super::ModuleTyping;
use crate::pom::{DeclarationId, DeclarationKind};
use crate::types::{CheckedType, GenericValue, Substitution};

/// A generic module as one placement or template writes it.
#[derive(Clone)]
pub(in crate::types) struct PlacedInstance {
    /// The declaration whose check wrote it, whose parameters its arguments may name.
    owner: Option<DeclarationId>,
    /// The module placed.
    module: DeclarationId,
    /// What its parameters are given.
    substitution: Substitution,
}

impl PlacedInstance {
    /// The types the module's parameters are given.
    fn types(&self) -> Vec<(DeclarationId, CheckedType)> {
        self.substitution.entries().filter_map(|(parameter, value)| match value {
            GenericValue::Type(ty) => Some((parameter, ty.clone())),
            _ => None,
        }).collect()
    }

    /// Whether no given type names a parameter of the item that wrote the placement.
    fn is_given(&self) -> bool {
        !self.types().iter().any(|(_, ty)| ty.has_param())
    }
}

/// An instance still to read, with the placements written that led to it.
struct ReachedInstance {
    /// The instance, its arguments those of the whole path.
    instance: PlacedInstance,
    /// The written placements already taken on the way: each is taken once, so a module that places itself ends.
    path: BTreeSet<usize>,
}

impl ModuleTyping<'_, '_> {
    /// Keeps the instance of the generic `module` under `substitution` that the declaration being checked writes.
    pub(in crate::types) fn note_instance(&mut self, module: DeclarationId, substitution: Substitution) {
        let owner = self.checker.innermost_open();
        self.state.modules.instances.push(PlacedInstance { owner, module, substitution });
    }

    /// Brings into the check the written `impl Default` of every carried type an instance of a generic module holds, and says
    /// whether one was not there yet. Read once every module reached is checked, so their carriers are typed.
    pub(in crate::types) fn reach_instance_defaults(&mut self) -> bool {
        let written = self.state.modules.instances.clone();
        if written.is_empty() {
            return false;
        }
        let carried = self.generic_carriers();
        let before = self.state.result.reached.len();
        let mut pending: Vec<ReachedInstance> = written.iter().filter(|instance| instance.is_given()).map(|instance| ReachedInstance { instance: instance.clone(), path: BTreeSet::new() }).collect();
        let mut read: Vec<(DeclarationId, Vec<(DeclarationId, CheckedType)>)> = Vec::new();
        while let Some(ReachedInstance { instance, path }) = pending.pop() {
            let key = (instance.module, instance.types());
            if read.contains(&key) {
                continue;
            }
            read.push(key);
            for value in carried.get(&instance.module).into_iter().flatten() {
                let held = self.generics().substitute(&instance.substitution, value);
                self.reach_written_defaults(&held);
            }
            for (place, inner) in written.iter().enumerate().filter(|(place, inner)| inner.owner == Some(instance.module) && !path.contains(place)) {
                let substitution = inner.substitution.compose(&instance.substitution);
                let mut path = path.clone();
                path.insert(place);
                pending.push(ReachedInstance { instance: PlacedInstance { owner: inner.owner, module: inner.module, substitution }, path });
            }
        }
        self.state.result.reached.len() > before
    }

    /// The carried types that name a parameter, by the module that declares the carrier.
    fn generic_carriers(&self) -> BTreeMap<DeclarationId, Vec<CheckedType>> {
        let mut carried: BTreeMap<DeclarationId, Vec<CheckedType>> = BTreeMap::new();
        for (carrier, ty) in &self.state.result.carriers {
            let CheckedType::Carrier { value, .. } = ty.innermost() else { continue };
            if !value.has_param() {
                continue;
            }
            let mut at = self.state.design.declaration_data(*carrier).parent;
            while let Some(parent) = at {
                let data = self.state.design.declaration_data(parent);
                if matches!(data.kind, DeclarationKind::Module(_)) {
                    carried.entry(parent).or_default().push(value.as_ref().clone());
                    break;
                }
                at = data.parent;
            }
        }
        carried
    }
}
