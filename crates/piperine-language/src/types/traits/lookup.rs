//! Method lookup, stated once (part I §3.7.8, P1.9): the candidates of `x.f(..)` for a receiver of type `T`, taken rank
//! by rank, the first rank with a candidate deciding. Rank 1 is the functions of the inherent `impl`s of `T`; rank 2 the
//! functions of the traits implemented for `T` by an `impl` the crate of the call can see, the trait being in scope or
//! not. Every receiver, a value of `std` or of the project, a nature, a carrier or a bundle, is looked up by this one
//! rule; what a reference reads is a further receiver whose two ranks follow the reference's own.

use std::rc::Rc;

use crate::pom::{Crate, CrateId, Declaration, DeclarationId, DeclarationKind, Design, Reflect};

use crate::types::CheckedType;

use super::impl_table::{BoundOracle, ImplEntry, ImplTable};

/// A rank of the lookup of §3.7.8, in the order the ranks are tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MethodRank {
    /// The functions of the inherent `impl`s of the receiver's type.
    Inherent,
    /// The functions of the traits implemented for the receiver's type by an `impl` the calling crate can see.
    Trait,
}

impl MethodRank {
    /// The ranks in the order the lookup tries them.
    pub const ORDER: [MethodRank; 2] = [MethodRank::Inherent, MethodRank::Trait];
}

/// What the lookup of a method name finds on one receiver type: the candidates of the first rank that has any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MethodCandidates {
    /// No rank has a candidate: the name is no method of the type (`E0161`).
    None,
    /// The first rank with a candidate has exactly one: the function the call reaches.
    One(DeclarationId),
    /// The first rank with a candidate has several (`E0164`), in declaration order of their `impl`s.
    Ambiguous(Vec<DeclarationId>),
}

impl MethodCandidates {
    /// The result of one rank's candidates: none, one, or several.
    pub(in crate::types) fn of(mut candidates: Vec<DeclarationId>) -> MethodCandidates {
        match candidates.len() {
            0 => MethodCandidates::None,
            1 => MethodCandidates::One(candidates.remove(0)),
            _ => MethodCandidates::Ambiguous(candidates),
        }
    }
}

/// The crates each crate of a design can see: itself, the crates its `[dependencies]` name, and `std`, which every crate
/// depends on implicitly. A crate reached only through another is no dependency (§3.6.6), and code in `std` sees `std` alone.
#[derive(Debug, Clone)]
struct CrateVisibility {
    /// For each crate by index, whether it sees the crate of each index.
    sees: Vec<Vec<bool>>,
}

impl CrateVisibility {
    /// The visibility of the crates of `design`, by each crate's own dependency edges.
    fn of(design: &Design) -> CrateVisibility {
        let crates = design.crates();
        let std = design.std_crate().id();
        let sees = crates.iter().map(|from| Self::seen_by(&crates, from, std)).collect();
        CrateVisibility { sees }
    }

    /// Whether each of `crates` is seen by `from`: `from` itself, a crate it names as a dependency, and `std`.
    fn seen_by(crates: &[Crate<'_>], from: &Crate<'_>, std: CrateId) -> Vec<bool> {
        let mut seen = vec![false; crates.len()];
        seen[from.id().index()] = true;
        seen[std.index()] = true;
        for (_, dependency) in from.dependencies() {
            seen[dependency.id().index()] = true;
        }
        seen
    }

    /// Whether code written in `calling` can see an `impl` written in `written`.
    fn sees(&self, calling: CrateId, written: CrateId) -> bool {
        self.sees.get(calling.index()).and_then(|row| row.get(written.index())).copied().unwrap_or(false)
    }
}

/// The one rule of method lookup (§3.7.8) over the trait table of a design.
#[derive(Debug, Clone)]
pub struct MethodLookup<'d> {
    /// The design whose crates and declarations the lookup reads.
    design: &'d Design,
    /// The traits and `impl`s of the design.
    table: Rc<ImplTable<'d>>,
    /// Which crate sees which, for rank 2.
    visibility: CrateVisibility,
}

impl<'d> MethodLookup<'d> {
    /// The lookup of `design` over its trait table `table`.
    pub fn new(design: &'d Design, table: Rc<ImplTable<'d>>) -> MethodLookup<'d> {
        MethodLookup { design, table, visibility: CrateVisibility::of(design) }
    }

    /// Whether the project, any crate but `std`, declares a function `name` in an `impl` or a trait: a name some rank of the
    /// lookup could give a receiver, which the language has not simply taken out (`RemovedNames`).
    pub fn project_defines(&self, name: &str) -> bool {
        (0..self.design.declaration_count()).map(|index| DeclarationId(index as u32)).any(|declaration| {
            let data = self.design.declaration_data(declaration);
            let in_owner = data.parent.is_some_and(|parent| matches!(self.design.declaration_data(parent).kind, DeclarationKind::Impl(_) | DeclarationKind::Trait(_)));
            matches!(data.kind, DeclarationKind::Fn(_)) && in_owner && data.name.as_ref().is_some_and(|written| written.text == name) && !self.design.is_declared_in_std(declaration)
        })
    }

    /// The crate the declaration `declaration` is written in: the calling crate of a call in its body.
    pub fn crate_of(&self, declaration: DeclarationId) -> CrateId {
        Declaration::new(self.design, declaration).owning_crate().id()
    }

    /// The candidates of one rank, in declaration order of their `impl`s.
    pub fn rank_candidates(&self, rank: MethodRank, receiver: &CheckedType, name: &str, calling_crate: CrateId, oracle: BoundOracle<'_>) -> Vec<DeclarationId> {
        self.rank_entries(rank, receiver, name, calling_crate, oracle).into_iter().map(|(_, function)| function).collect()
    }

    /// The candidates of one rank with the `impl` that gives each, in declaration order of the `impl`s: what the checker holds
    /// to the receiver's arguments (`impl A<u8> for W<2>` gives `W<3>` nothing) before the first rank with a candidate decides.
    pub fn rank_entries(&self, rank: MethodRank, receiver: &CheckedType, name: &str, calling_crate: CrateId, oracle: BoundOracle<'_>) -> Vec<(DeclarationId, DeclarationId)> {
        match rank {
            MethodRank::Inherent => self.inherent_candidates(receiver, name, calling_crate),
            MethodRank::Trait => self.trait_candidates(receiver, name, calling_crate, oracle),
        }
    }

    /// Rank 1: the function `name` of each inherent `impl` written for `receiver` that the calling crate sees (code of `std`
    /// never reaches a method a project wrote), with its `impl`.
    fn inherent_candidates(&self, receiver: &CheckedType, name: &str, calling_crate: CrateId) -> Vec<(DeclarationId, DeclarationId)> {
        let inherent = self.table.impls().iter().filter(|entry| entry.trait_declaration.is_none() && self.is_seen(entry, calling_crate) && self.table.targets(entry, receiver));
        inherent.filter_map(|entry| self.function(entry.declaration, name).map(|function| (entry.declaration, function))).collect()
    }

    /// Rank 2: for each `impl` of a trait that applies to `receiver` and the calling crate sees, the function `name` that
    /// `impl` gives, its own or the trait's. One candidate per `impl`: two `impl`s of one trait with other arguments
    /// (`impl A<2, u8> for S`, `impl A<3, u8> for S`) are two candidates, `E0164` at the call, even when both take the
    /// trait's default; a call through a bound that writes the arguments is the form that picks one. Each comes with its `impl`.
    fn trait_candidates(&self, receiver: &CheckedType, name: &str, calling_crate: CrateId, oracle: BoundOracle<'_>) -> Vec<(DeclarationId, DeclarationId)> {
        let mut found = Vec::new();
        for entry in self.table.impls() {
            let Some(trait_declaration) = entry.trait_declaration else { continue };
            if !self.is_seen(entry, calling_crate) || !self.table.applies(entry, receiver, oracle) {
                continue;
            }
            if let Some(function) = self.function(entry.declaration, name).or_else(|| self.function(trait_declaration, name)) {
                found.push((entry.declaration, function));
            }
        }
        found
    }

    /// The candidates of the method `name` on a value of a type parameter, which no `impl` is written for: the function of
    /// each trait that bounds it, a bound's supertraits included, one per trait and arguments, in the order the bounds are written. The
    /// trait of each bound comes with the arguments the bound gives it (`C: Convert<f64>`), and each supertrait with what
    /// `supertraits` reads its clause to give it under those. `seeds` are the traits the bounds name, or a trait itself for
    /// its own `Self`.
    pub fn bound_candidates<A: PartialEq + Clone>(&self, seeds: Vec<(DeclarationId, A)>, name: &str, supertraits: &mut dyn FnMut(DeclarationId, &A) -> Vec<(DeclarationId, A)>) -> Vec<(DeclarationId, A)> {
        let mut pending: std::collections::VecDeque<(DeclarationId, A)> = seeds.into();
        let mut seen: Vec<(DeclarationId, A)> = Vec::new();
        let mut found = Vec::new();
        while let Some((trait_declaration, arguments)) = pending.pop_front() {
            // one trait reached twice with the same arguments is one candidate; with other arguments it is two (`E0164`)
            if seen.iter().any(|(reached, given)| *reached == trait_declaration && *given == arguments) {
                continue;
            }
            seen.push((trait_declaration, arguments.clone()));
            pending.extend(supertraits(trait_declaration, &arguments));
            if let Some(function) = self.function(trait_declaration, name) {
                found.push((function, arguments));
            }
        }
        found
    }

    /// The functions `name` that the traits code of `calling_crate` sees declare, whatever type implements them: on a miss,
    /// the trait a call needed an impl of, whose own row of refusals then says why the receiver has none (§3.7.8).
    pub fn declared_by_traits(&self, name: &str, calling_crate: CrateId) -> Vec<DeclarationId> {
        let seen = self.table.traits().iter().filter(|trait_declaration| self.visibility.sees(calling_crate, self.crate_of(**trait_declaration)));
        seen.filter_map(|trait_declaration| self.function(*trait_declaration, name)).collect()
    }

    /// Whether code of `calling_crate` sees the `impl` `entry`: it is written in that crate or in one it depends on.
    fn is_seen(&self, entry: &ImplEntry, calling_crate: CrateId) -> bool {
        self.visibility.sees(calling_crate, self.crate_of(entry.declaration))
    }

    /// The function `name` among the items of `owner`, an `impl` or a trait.
    fn function(&self, owner: DeclarationId, name: &str) -> Option<DeclarationId> {
        self.table.item(owner, name).filter(|item| matches!(self.design.declaration_data(*item).kind, DeclarationKind::Fn(_)))
    }
}
