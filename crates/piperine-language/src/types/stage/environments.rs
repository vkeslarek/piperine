//! The instances a generic body is read under by the stage inference: what each type parameter in scope stands for. A call
//! through a bound (`x.note()` of `x: T`) reaches the `impl` the instance resolves it to (§3.8.7), so the stage, the effect
//! and the function values of a generic function are those of the instance the call makes.
//!
//! An environment also says how the body is read: as it runs, or for its content (P2.6), where a probe or a carrier read whose
//! handle is a parameter has the stage of that parameter, `const` (`parameter_reads.rs`).

use std::collections::BTreeSet;

use crate::pom::DeclarationId;
use crate::types::Substitution;

/// The name of one instance environment; [`EnvironmentId::GENERIC`] is the body as written, with no parameter bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(in crate::types) struct EnvironmentId(u32);

impl EnvironmentId {
    /// The body as written: no type parameter is bound.
    pub(in crate::types) const GENERIC: EnvironmentId = EnvironmentId(0);
}

/// What one environment is: what its type parameters stand for, and how the body is read.
#[derive(Debug, Clone, PartialEq)]
struct ReadingEnvironment {
    /// What each type parameter in scope stands for.
    bindings: Substitution,
    /// Read for its content, the parameters that are not its own: the handles the value judged captured from the function or the
    /// closure around it, a read through one of which is content (P2.6). `None` for a body read as a call of it runs.
    captured: Option<BTreeSet<DeclarationId>>,
}

/// Every instance environment the inference met, each named once.
#[derive(Debug, Clone)]
pub(in crate::types) struct InstanceEnvironments {
    /// Each environment, by its number.
    environments: Vec<ReadingEnvironment>,
}

impl Default for InstanceEnvironments {
    fn default() -> Self {
        InstanceEnvironments { environments: vec![ReadingEnvironment { bindings: Substitution::new(), captured: None }] }
    }
}

impl InstanceEnvironments {
    /// The name of the environment that binds `bindings`, read for its content where `captured` names the parameters that are not its
    /// own.
    pub(in crate::types) fn named(&mut self, bindings: Substitution, captured: Option<BTreeSet<DeclarationId>>) -> EnvironmentId {
        let wanted = ReadingEnvironment { bindings, captured };
        if let Some(at) = self.environments.iter().position(|known| *known == wanted) {
            return EnvironmentId(at as u32);
        }
        self.environments.push(wanted);
        EnvironmentId((self.environments.len() - 1) as u32)
    }

    /// What the environment `id` binds.
    pub(in crate::types) fn bindings(&self, id: EnvironmentId) -> &Substitution {
        &self.environments[id.0 as usize].bindings
    }

    /// The parameters that are not its own where the environment `id` reads a body for its content; `None` where it reads it as a
    /// call runs.
    pub(in crate::types) fn captured(&self, id: EnvironmentId) -> Option<&BTreeSet<DeclarationId>> {
        self.environments[id.0 as usize].captured.as_ref()
    }

    /// The environment of the bindings of `id` that reads a body as a call of it runs.
    pub(in crate::types) fn as_run(&mut self, id: EnvironmentId) -> EnvironmentId {
        let bindings = self.bindings(id).clone();
        self.named(bindings, None)
    }
}
