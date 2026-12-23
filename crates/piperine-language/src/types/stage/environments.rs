//! The instances a generic body is read under by the stage inference: what each type parameter in scope stands for. A call
//! through a bound (`x.note()` of `x: T`) reaches the `impl` the instance resolves it to (§3.8.7), so the stage, the effect
//! and the function values of a generic function are those of the instance the call makes.

use crate::types::Substitution;

/// The name of one instance environment; [`EnvironmentId::GENERIC`] is the body as written, with no parameter bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(in crate::types) struct EnvironmentId(u32);

impl EnvironmentId {
    /// The body as written: no type parameter is bound.
    pub(in crate::types) const GENERIC: EnvironmentId = EnvironmentId(0);
}

/// Every instance environment the inference met, each named once.
#[derive(Debug, Clone)]
pub(in crate::types) struct InstanceEnvironments {
    /// The bindings of each environment, by its number.
    bindings: Vec<Substitution>,
}

impl Default for InstanceEnvironments {
    fn default() -> Self {
        InstanceEnvironments { bindings: vec![Substitution::new()] }
    }
}

impl InstanceEnvironments {
    /// The name of the environment that binds `bindings`.
    pub(in crate::types) fn named(&mut self, bindings: Substitution) -> EnvironmentId {
        if let Some(at) = self.bindings.iter().position(|known| *known == bindings) {
            return EnvironmentId(at as u32);
        }
        self.bindings.push(bindings);
        EnvironmentId((self.bindings.len() - 1) as u32)
    }

    /// What the environment `id` binds.
    pub(in crate::types) fn bindings(&self, id: EnvironmentId) -> &Substitution {
        &self.bindings[id.0 as usize]
    }
}
