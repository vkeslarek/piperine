//! The values of module-body `let`s already computed for an instance: a `let` is one value of its instance (§8.1.19), so the
//! setup a module writes in one is evaluated once however many reads name it (each operand of each placement of an unrolled
//! loop is a read of its own). A value is served again only where everything the `let` may read of its instance is what it
//! was: the generic arguments, the params, ports and signals bound, and what is known of the instances it places. One
//! instance is remembered per read, the last, so the memo is as large as the design.
//!
//! A `let` whose evaluation panics is remembered as its panic: the setup runs once for its refusal too.

use std::collections::BTreeMap;

use piperine_ir::TypeConstant;

use crate::pom::DeclarationId;
use crate::types::Substitution;

use super::generated::LetRead;
use super::{Bindings, ConstEval, ConstFault};

/// What a module-body `let` may read of the instance it is evaluated for.
struct LetContext {
    /// The generic arguments of the instance.
    substitution: Substitution,
    /// The level counts of the type parameters known by them alone.
    given_levels: BTreeMap<DeclarationId, u32>,
    /// The bindings the `let` is evaluated over.
    bindings: Bindings,
    /// The params of the frame, which the lengths of types fold over.
    frame_params: Bindings,
}

/// The values (or panics) of the module-body `let`s computed so far, each with the instance it was computed for.
#[derive(Default)]
pub(super) struct LetMemo {
    /// The last value of each read, kept for the whole run.
    values: BTreeMap<LetRead, (LetContext, Result<TypeConstant, ConstFault>)>,
}

impl ConstEval<'_, '_> {
    /// The value of the read `read` over `bindings`, when it was computed for this instance. None under a presence probe,
    /// which reads the params again to learn which decide.
    pub(super) fn remembered_let(&self, read: &LetRead, bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        if self.probing() {
            return None;
        }
        let (context, value) = self.let_memo.values.get(read)?;
        let same = context.substitution == self.substitution
            && context.given_levels == self.given_levels
            && context.bindings.binds_the_instance_of(bindings, self.design)
            && context.frame_params.binds_the_instance_of(&self.frame_params, self.design);
        same.then(|| value.clone())
    }

    /// Remembers `value` as the read `read` over `bindings`; the value that stands for it, which no scope releases.
    pub(super) fn remember_let(&mut self, read: LetRead, bindings: &Bindings, value: TypeConstant) -> TypeConstant {
        if self.probing() {
            return value;
        }
        let value = self.kept_value(value);
        self.remember_outcome(read, bindings, Ok(value));
        value
    }

    /// Remembers `fault` as the outcome of the read `read` over `bindings` when it is a panic, which every later read of
    /// the same instance would raise again. The other faults depend on what is known so far, so they are not kept.
    pub(super) fn remember_let_panic(&mut self, read: LetRead, bindings: &Bindings, fault: &ConstFault) {
        if !self.probing() && matches!(fault, ConstFault::Panic { .. }) {
            self.remember_outcome(read, bindings, Err(fault.clone()));
        }
    }

    /// Records `outcome` with the instance it was computed for.
    fn remember_outcome(&mut self, read: LetRead, bindings: &Bindings, outcome: Result<TypeConstant, ConstFault>) {
        let context = LetContext { substitution: self.substitution.clone(), given_levels: self.given_levels.clone(), bindings: bindings.clone(), frame_params: self.frame_params.clone() };
        self.let_memo.values.insert(read, (context, outcome));
    }
}
