//! What the held locals of a frame hold at the point being written (§14.2.3, the refusal of a call).
//!
//! A local written more than once is *held*: its tangent lives in a local from its first binding, and a read of it is bound
//! before a statement written after it may change it. Where the code runs straight on from its last binding, though, what it
//! holds there is known: the function value that binding gave it, and whether the tangent it gave is 0. A call of a function
//! value reads both at the call, as it reads a local bound once: a binding's tangent at the call is that of its value at that
//! point. Where the code does not run straight on (the head of a loop, after it, after an arm that may have written the local)
//! nothing is known.

use std::collections::{BTreeMap, BTreeSet};

use crate::ids::ExpressionId;

/// What the held locals hold at the point being written, as far as the code runs straight on from their bindings.
#[derive(Debug, Clone, Default)]
pub(crate) struct HeldAtPoint {
    /// The held locals whose last binding gave them the tangent 0.
    zero_tangent: BTreeSet<u32>,
    /// The function value each held local's last binding gave it, when the differentiator can name its leaves.
    function_values: BTreeMap<u32, ExpressionId>,
    /// The held locals written since the innermost arm being written began.
    written: BTreeSet<u32>,
}

impl HeldAtPoint {
    /// Notes that `local` was written here: it holds `function`, the function value it was bound to (`None` for another
    /// value or one whose leaves are not named), and its tangent is 0 exactly when `zero`.
    pub(crate) fn note(&mut self, local: u32, function: Option<ExpressionId>, zero: bool) {
        match function {
            Some(value) => self.function_values.insert(local, value),
            None => self.function_values.remove(&local),
        };
        if zero {
            self.zero_tangent.insert(local);
        } else {
            self.zero_tangent.remove(&local);
        }
        self.written.insert(local);
    }

    /// Whether the tangent `local` holds here is 0.
    pub(crate) fn zero_tangent(&self, local: u32) -> bool {
        self.zero_tangent.contains(&local)
    }

    /// The function value `local` holds here, when it is known.
    pub(crate) fn function_value(&self, local: u32) -> Option<ExpressionId> {
        self.function_values.get(&local).copied()
    }

    /// Forgets what the held locals in `written` hold: the code does not run straight on here (the head of a loop, or after
    /// it), and these are the locals the loop writes; what the others hold is what they held before it.
    pub(crate) fn forget(&mut self, written: &BTreeSet<u32>) {
        self.zero_tangent.retain(|local| !written.contains(local));
        self.function_values.retain(|local, _| !written.contains(local));
    }

    /// Begins an arm, code that may or may not run: what is known now holds inside it. The result is what to give
    /// [`Self::leave_arm`] when it ends.
    pub(crate) fn enter_arm(&mut self) -> HeldAtPoint {
        let saved = self.clone();
        self.written.clear();
        saved
    }

    /// Ends the arm [`Self::enter_arm`] began, which returned `saved`: what was known before it is known after it, but for
    /// the locals the arm wrote, which it may or may not have.
    pub(crate) fn leave_arm(&mut self, saved: HeldAtPoint) {
        let written = std::mem::replace(self, saved).written;
        for local in &written {
            self.zero_tangent.remove(local);
            self.function_values.remove(local);
        }
        self.written.extend(written);
    }
}
