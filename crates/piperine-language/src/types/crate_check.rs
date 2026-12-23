//! The check of a crate (S3): every declaration of every crate, `std` included, is driven, reached from a top or
//! not, so a library with no `[run]` and an item nothing places are checked as a run would check them: a module, a function,
//! an alias, a `const`, an `impl`, a struct, an enum, and the functions and constants a trait declares.
//!
//! [`Types::check`](super::Types::check) stays the reach of one top: it builds the table the
//! elaborator reads. This check builds none; it keeps the diagnostics of one [`Checker`] seeded
//! with every item, in source order, each with the code the item has when reached. `std` is seeded
//! like any crate: no library item waits for an instantiation to be typed. A generic function, and a method of a
//! generic `impl`, are checked once at their definition (Q1 (c), design D19). A generic module is
//! checked the same way; a generic struct or enum, and what sits inside one, is left out.

use crate::pom::{DeclarationId, DeclarationKind, Design, DesignDiagnostic};

use super::check::Checker;

/// One pass over every declaration of a design that no top need reach.
pub(super) struct CrateCheck<'d> {
    design: &'d Design,
}

impl<'d> CrateCheck<'d> {
    /// A check over every item of `design`.
    pub(super) fn new(design: &'d Design) -> Self {
        CrateCheck { design }
    }

    /// Every seeded item checked: the warnings when no item has an error, else the errors and the warnings in source order.
    pub(super) fn run(self) -> Result<Vec<DesignDiagnostic>, Vec<DesignDiagnostic>> {
        let items = self.items();
        let (mut errors, mut warnings) = Checker::new(self.design).run_model(&items);
        if errors.is_empty() {
            return Ok(warnings);
        }
        errors.append(&mut warnings);
        errors.sort_by_key(|d| (d.file, d.diagnostic.span().start));
        Err(errors)
    }

    /// The items the check starts from, in declaration order.
    fn items(&self) -> Vec<DeclarationId> {
        (0..self.design.declaration_count()).map(|i| DeclarationId(i as u32)).filter(|decl| self.is_seed(*decl)).collect()
    }

    /// Whether `decl` is a module, an alias, a function, a `const`, a struct or an enum of any crate, `std` too, a trait's function and
    /// constant included (a trait function without a body has its signature checked; the default body a trait gives is
    /// checked once, in the trait). A generic function, a method of
    /// a generic `impl`, a generic struct and a generic enum are checked once at their definition (Q1 (c)).
    fn is_seed(&self, decl: DeclarationId) -> bool {
        let data = self.design.declaration_data(decl);
        // an `impl` is held to the declaration rules of §3.1 whatever its generics
        if matches!(data.kind, DeclarationKind::Impl(_)) {
            return true;
        }
        matches!(data.kind, DeclarationKind::Module(_) | DeclarationKind::Alias(_) | DeclarationKind::Fn(_) | DeclarationKind::Const(_) | DeclarationKind::Struct(_) | DeclarationKind::Enum(_))
    }
}
