//! The prelude names of the number families (exception 7): `u8`, `i16`, `f32`, `usize`, `isize`.

use crate::pom::{Design, NumberFamily, PomResolution};

/// What a prelude name of a family resolves to, read by the declaration identity of `UInt`, `Int` and `Float` in `std`.
pub(super) struct PreludeFamilyAnswer<'design> {
    /// The design whose `std` declares the families.
    design: &'design Design,
}

impl<'design> PreludeFamilyAnswer<'design> {
    /// The answer over `design`.
    pub(super) fn new(design: &'design Design) -> Self {
        Self { design }
    }

    /// What `name` resolves to as a prelude family (`u8` is the declaration of `UInt` with the width 8; `usize` is
    /// `UInt<64>`), as a resolution link: the POM keeps the name as written. `None` when `name` is no such name or `std`
    /// does not declare the family.
    pub(super) fn of(&self, name: &str) -> Option<PomResolution> {
        let (family, width) = NumberFamily::of_name(name)?;
        let items = self.design.language_items();
        Some(PomResolution::PreludeFamily { declaration: items.declaration(family.item())?, width })
    }
}
