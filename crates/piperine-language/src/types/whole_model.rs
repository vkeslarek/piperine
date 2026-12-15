//! The whole-model check (S3): every module, function, `const` and `impl` function of every
//! crate, `std` included, is typed, reached from a top or not, so a library with no `[run]` and an item
//! nothing places are checked as a run would check them.
//!
//! [`Types::check`](super::Types::check) stays the reach of one top: it builds the table the
//! elaborator reads. This check builds none; it keeps the diagnostics of one [`Checker`] seeded
//! with every item, in source order, each with the code the item has when reached. `std` is seeded
//! like any crate: no library item waits for an instantiation to be typed. A generic function, and a method of a
//! generic `impl`, are checked once at their definition (Q1 (c), design D19). A generic module is
//! checked the same way; a generic struct or enum, and what sits inside one, is left out.

use crate::pom::{DeclarationId, DeclarationKind, Design, DesignDiagnostic};

use super::check::Checker;

/// One pass over the items of a design that no top need reach.
pub(super) struct ModelCheck<'d> {
    design: &'d Design,
}

impl<'d> ModelCheck<'d> {
    /// A check over every item of `design`.
    pub(super) fn new(design: &'d Design) -> Self {
        ModelCheck { design }
    }

    /// Every seeded item checked: `Ok` when none has a diagnostic.
    pub(super) fn run(self) -> Result<(), Vec<DesignDiagnostic>> {
        let items = self.items();
        let diagnostics = Checker::new(self.design).run_model(&items);
        if diagnostics.is_empty() { Ok(()) } else { Err(diagnostics) }
    }

    /// The items the check starts from, in declaration order.
    fn items(&self) -> Vec<DeclarationId> {
        (0..self.design.declaration_count()).map(|i| DeclarationId(i as u32)).filter(|decl| self.is_seed(*decl)).collect()
    }

    /// Whether `decl` is a module, a function or a `const` of any crate, `std` too, outside a trait
    /// (a trait function is seeded only for the default body it gives), outside every generic item other than itself (a
    /// generic function or a method of a generic `impl` is checked once at its definition, Q1 (c); a generic
    /// struct or enum is not).
    fn is_seed(&self, decl: DeclarationId) -> bool {
        let data = self.design.declaration_data(decl);
        // an `impl` is held to the declaration rules of §3.1 whatever its generics
        if matches!(data.kind, DeclarationKind::Impl(_)) {
            return true;
        }
        let is_item = matches!(data.kind, DeclarationKind::Module(_) | DeclarationKind::Fn(_) | DeclarationKind::Const(_));
        is_item && !self.is_generic_beyond_a_module(decl) && (!self.in_trait(decl) || Self::has_body(data))
    }

    /// Whether `decl` is declared directly in a trait.
    fn in_trait(&self, decl: DeclarationId) -> bool {
        self.design.declaration_data(decl).parent.is_some_and(|parent| matches!(self.design.declaration_data(parent).kind, DeclarationKind::Trait(_)))
    }

    /// Whether the declaration is a function with a body: the default a trait gives, which is checked once, in the trait.
    fn has_body(data: &crate::pom::DeclarationData) -> bool {
        matches!(&data.kind, DeclarationKind::Fn(function) if function.body.is_some())
    }

    /// Whether `decl` is a generic struct or enum, or sits inside one: those wait for their own phase. A generic function,
    /// a generic module and a method of a generic `impl` are checked once at the definition (Q1 (c)).
    fn is_generic_beyond_a_module(&self, decl: DeclarationId) -> bool {
        let mut at = Some(decl);
        while let Some(current) = at {
            let data = self.design.declaration_data(current);
            let waits = matches!(data.kind, DeclarationKind::Struct(_) | DeclarationKind::Enum(_));
            if data.generics_span.is_some() && waits {
                return true;
            }
            at = data.parent;
        }
        false
    }
}
