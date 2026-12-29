//! The drives of a resolved carrier (part II §5.2.1, §5.2.12, §5.2.15): each module that can name the carrier holds one drive of
//! it, typed by the `impl Resolve` its drives picked with the arguments of the carrier's nature (§4 rule 8), and a module that
//! never writes the carrier holds none and gives it no value. What a body says of each such carrier is its [`ResolvedPlan`]; the
//! drives of one net are combined by `resolvers.rs`.

use piperine_ir::{Carrier, CarrierRole, ValueType};

use super::DigitalLowering;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind};
use crate::types::{CheckedType, ResolveImpl};

/// One resolved carrier of the body being lowered.
#[derive(Debug, Clone)]
pub(in crate::elaboration) struct ResolvedCarrier {
    /// The carrier's index in the body.
    pub(in crate::elaboration) carrier: u32,
    /// The port or signal declaration.
    pub(in crate::elaboration) declaration: DeclarationId,
    /// The resolved nature of the carrier.
    pub(in crate::elaboration) nature: DeclarationId,
    /// The type `V` the carrier holds, which chooses the nature's `impl`s.
    pub(in crate::elaboration) carried: CheckedType,
    /// The `impl Resolve` the module's own drives picked (§5.2.15); `None` when the module drives nothing.
    pub(in crate::elaboration) implementation: Option<ResolveImpl>,
    /// Whether the declaration gives no initial value: the module holds a drive of the carrier only when it writes that very one,
    /// whatever it writes of the other elements of an array and whatever a parent writes through a reach (`release_idle_drives`).
    pub(in crate::elaboration) may_be_idle: bool,
}

/// What the body of a module says about one of its resolved carriers, which placement reads.
#[derive(Debug, Clone)]
pub(in crate::elaboration) struct ResolvedPlan {
    /// The carrier.
    pub(in crate::elaboration) of: ResolvedCarrier,
    /// Whether the module defines or commits the carrier: it holds a drive of the net.
    pub(in crate::elaboration) drives: bool,
    /// Whether the module reads `others()` of the carrier.
    pub(in crate::elaboration) reads_others: bool,
}

impl DigitalLowering<'_, '_, '_> {
    /// What the body being lowered says of each of its resolved carriers: whether it holds a drive of the net (a definition, a
    /// commit, or the initial value that is the first commit of one, §5.2.3) and whether it reads `others()`.
    pub(in crate::elaboration) fn resolved_plans(&self) -> Vec<ResolvedPlan> {
        let structure = &self.state.digital.structure;
        structure
            .resolved_carriers
            .iter()
            .map(|of| ResolvedPlan {
                of: of.clone(),
                drives: structure.committed.contains(&of.carrier) || structure.drives.iter().any(|drive| drive.carrier == of.carrier) || structure.carriers[of.carrier as usize].initial_value.is_some(),
                reads_others: structure.others_read.contains(&of.carrier),
            })
            .collect()
    }

    /// The nature of the port or signal `decl` when its carriers combine the drives of several modules in this instance (§8.2.10,
    /// decided per instantiation). `Err` after a diagnostic: a generic definition that gave the carrier one driver, since no
    /// `impl` is written for every type its parameter may be, has an instance whose nature does combine drives (`E0187`).
    pub(in crate::elaboration) fn resolved_nature(&mut self, decl: DeclarationId) -> Result<Option<DeclarationId>, ()> {
        let Some(instantiated) = self.state.constants.typed_carrier(decl) else { return Ok(None) };
        let Some(nature) = self.state.types.resolved_nature(&instantiated) else { return Ok(None) };
        let one_driver_as_written = self.state.types.carrier(decl).filter(|written| matches!(written.innermost(), CheckedType::Carrier { nature: named, .. } if *named == nature) && self.state.types.resolved_nature(written).is_none()).map(|written| written.name(self.state.design));
        let Some(written) = one_driver_as_written else { return Ok(Some(nature)) };
        let data = self.state.design.declaration_data(decl);
        let (file, span) = (data.file, data.span);
        let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let message = format!("`{name}` is a `{}` in this instance, a carrier that combines its drives, and its definition gives a `{written}` one driver: no `impl Resolve` is written for every type its parameter may be (§4 rule 8)", instantiated.name(self.state.design));
        self.report(file, Diagnostic::new("E0187", message, span, "one driver in the definition, several here"));
        Err(())
    }

    /// The carrier of the resolved port or signal `decl` of the nature `nature`: it reads the nature's `value` and is driven
    /// with the type `X` of the `impl Resolve` its drives picked (§5.2.15), and with none when the module only reads it. An initial value `= v` is the module's first drive of
    /// it at `(0, 0)`, of type `X` (§5.2.3); a drive with none starts at the `Default` of `X` when it has one (§5.2.12).
    /// A carrier this module does not drive has no initial value. `None` after a diagnostic.
    pub(super) fn lower_resolved_carrier(&mut self, frame: usize, decl: DeclarationId, nature: DeclarationId, init: Option<BodyExpressionId>) -> Option<Carrier> {
        let data = self.state.design.declaration_data(decl).clone();
        let drive = self.drive_type(decl, nature)?;
        let ty = self.carried_type(decl)?;
        let init = match (init, &drive) {
            (Some(expr), Some((_, driven))) => {
                let value = self.carrier_initial_value(expr, frame)?;
                Some(self.values().ir_constant(value, driven))
            }
            // the checker picks an `impl` for every initial value (§5.2.3): one with none is a broken invariant
            (Some(_), None) => {
                self.internal_error("an initial value of a resolved carrier picked no `impl Resolve`");
                return None;
            }
            (None, Some((chosen, driven))) => self.default_constant(&chosen.driven, driven),
            (None, None) => None,
        };
        let driven = drive.map(|(_, driven)| driven);
        let name = format!("{}{}", self.state.structure.frames[frame].prefix, data.name.as_ref().map_or_else(String::new, |n| n.text.clone()));
        Some(Carrier { name, value_type: ty, role: CarrierRole::Resolved { driven, port: matches!(data.kind, DeclarationKind::Port(_)) }, initial_value: init, origin: self.state.locator.declaration(decl), count: None })
    }

    /// The `impl Resolve` the drives of `decl` picked and the type the body drives it with: `Some(None)` when the body writes no
    /// drive of it. `None` after a diagnostic: the drives of one declaration, every element of an array included, hold one type
    /// (`E0225`, §5.2.15).
    pub(super) fn drive_type(&mut self, decl: DeclarationId, nature: DeclarationId) -> Option<Option<(ResolveImpl, ValueType)>> {
        if let Some((first, rest)) = self.state.types.carrier_drive_impls(decl).split_first()
            && rest.iter().any(|picked| picked != first)
        {
            let data = self.state.design.declaration_data(decl);
            let (file, span) = (data.file, data.span);
            let name = data.name.as_ref().map_or("", |name| name.text.as_str());
            let message = format!("two drives of `{name}` hold different types: every drive of a carrier, and of each element of an array of them, holds one type (§5.2.15)");
            self.report(file, Diagnostic::new("E0225", message, span, "drives of two types"));
            return None;
        }
        let Some(chosen) = self.chosen_resolve_implementation(decl, nature) else { return Some(None) };
        if let Some(driven) = self.values().value_type(&chosen.driven) {
            return Some(Some((chosen, driven)));
        }
        let data = self.state.design.declaration_data(decl);
        let (file, span) = (data.file, data.span);
        self.broken_invariant(file, span, "a resolved carrier whose drive type has no value in the IR reached lowering");
        None
    }

    /// Records that the carrier `carrier` of the body is the resolved port or signal `decl` of `nature`, or an element of the
    /// array of them it declares.
    pub(in crate::elaboration) fn record_resolved_carrier(&mut self, carrier: u32, decl: DeclarationId, nature: DeclarationId) {
        let Some(carried) = self.carried_of(decl) else { return };
        let implementation = self.chosen_resolve_implementation(decl, nature);
        let may_be_idle = self.declared_start(decl).is_none();
        self.state.digital.structure.resolved_carriers.push(ResolvedCarrier { carrier, declaration: decl, nature, carried, implementation, may_be_idle });
    }

    /// The type the port or signal `decl` holds in this instance, that of each element for an array of carriers.
    fn carried_of(&self, decl: DeclarationId) -> Option<CheckedType> {
        match self.state.constants.typed_carrier(decl)?.innermost() {
            CheckedType::Carrier { value, .. } => Some((**value).clone()),
            _ => None,
        }
    }

    /// The `impl Resolve` the first drive of the resolved carrier `decl` of `nature` picked (§5.2.15), with the arguments the
    /// carrier's own give it (§4 rule 8): the `X` its module drives it with. A carrier of a nature parameter bound by
    /// `Resolve<X, V>` picked the bound (the checker saw no concrete nature): the instance's nature answers with its `impl` whose
    /// drive type is `X`. `None` when no drive of it picked one: a module that only reads the carrier sees `V` and needs no `X`,
    /// and the net's `X` is its drivers' (`resolvers.rs`).
    pub(in crate::elaboration) fn chosen_resolve_implementation(&self, decl: DeclarationId, nature: DeclarationId) -> Option<ResolveImpl> {
        let picked = self.state.types.carrier_drive_impls(decl).first().copied()?;
        let candidates = self.resolve_implementations(nature, &self.carried_of(decl)?);
        if !matches!(self.state.design.declaration_data(picked).kind, DeclarationKind::GenericParam(_)) {
            return candidates.into_iter().find(|candidate| candidate.implementation == picked);
        }
        let driven = self.state.constants.resolved(&self.state.types.resolve_impls(picked).first()?.driven);
        candidates.into_iter().find(|candidate| candidate.driven == driven)
    }

    /// The `impl Resolve`s of `nature` for a carrier that holds a `carried`, in declaration order.
    pub(super) fn resolve_implementations(&self, nature: DeclarationId, carried: &CheckedType) -> Vec<ResolveImpl> {
        self.state.types.resolve_impls(nature).iter().filter_map(|written| written.at(&self.state.impls, carried)).collect()
    }
}
