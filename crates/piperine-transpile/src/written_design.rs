//! `WrittenDesign`: a design with the partials of its `analog` blocks written, the plans narrowed to them and the fused
//! units: what the printer reads. It is made once, when a design is printed or a caller asks for it, and never for a
//! design the cache holds.

use std::sync::Arc;

use piperine_ir::{Ir, IrBuilder};
use piperine_plan::{BodyPlan, GradientReads};

use crate::error::TranspileError;
use crate::print::PrintOptions;
use crate::print::fused::FusedUnits;

/// A design as the printer takes it.
#[derive(Debug)]
pub(crate) struct WrittenDesign {
    /// The design with the written partials of each body.
    pub(crate) ir: Arc<Ir>,
    /// One plan per body, by body index.
    pub(crate) plans: Vec<Option<BodyPlan>>,
    /// The fused units and the fusion plan they were printed from.
    pub(crate) units: FusedUnits,
    /// A body that could not be planned once its partials were written: the print refuses with it.
    pub(crate) refused: Option<TranspileError>,
}

impl WrittenDesign {
    /// The partials of `given` written and each body of `planned` planned again against them. With
    /// `options.dual_partials` every partial is declared: the oracle then shows one the narrowed shape lacks and should
    /// not.
    pub(crate) fn of(given: &Arc<Ir>, planned: &[Option<BodyPlan>], reads: &GradientReads, options: PrintOptions) -> WrittenDesign {
        let ir = Arc::new(IrBuilder::with_partials((**given).clone()));
        let mut refused = None;
        let plans = ir
            .bodies()
            .map(|body| {
                planned.get(body.id().index()).and_then(Option::as_ref)?;
                let again = match body.external() {
                    Some(_) => BodyPlan::interface(body),
                    None if options.dual_partials => BodyPlan::every_partial(body, &reads.body(body.id())),
                    None => BodyPlan::differentiated(body, &reads.body(body.id())),
                };
                // the body was planned before its partials were written: a refusal now is a defect, and the print says it
                again.map_err(|error| refused.get_or_insert(TranspileError::Digest(format!("body {} is not planned with its partials: {error}", body.name())))).ok()
            })
            .collect::<Vec<_>>();
        let units = FusedUnits::of(&ir, &plans);
        WrittenDesign { ir, plans, units, refused }
    }
}
