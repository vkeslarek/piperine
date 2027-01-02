//! `FusedUnits`: the units of a design, printed once, and the fusion plan they were printed from. A domain whose
//! unit the printer refuses (a form the kernels or the flat state do not hold) is not printed: each of its members is
//! left out of fusion as `FusionExclusion::UnprintedForm` with the refusal's text, the domains are grouped again
//! without them, and the members run on the event engine as their own devices, as before. Each unit's `PlaceIndex` is
//! built from the plan it is printed from, so a unit planned again has an index of its own.

use std::collections::BTreeSet;

use piperine_ir::{InstanceId, Ir};
use piperine_plan::{BodyPlan, FusedUnitPlan, FusionExclusion, FusionPlan};

use crate::TranspileError;
use crate::print::{PrintFacts, ShapePrinter};
use crate::print::fused::{FusedModule, FusedUnitPrinter, PlaceIndex, WorkLayout};

/// The units of a design: the fusion plan, the shape of each unit and its module, by domain.
#[derive(Clone, Debug)]
pub struct FusedUnits {
    /// The fusion plan the units were printed from: each domain has its unit.
    pub plan: FusionPlan,
    /// The shape of each unit, by domain.
    pub shapes: Vec<FusedUnitPlan>,
    /// The module of each unit, by domain.
    pub modules: Vec<FusedModule>,
    /// The paths the modules' text names: what the file imports for them.
    pub uses: BTreeSet<&'static str>,
    /// The members left out because no unit of theirs prints, each with the form: what the cache keeps, so that a
    /// design it holds groups its units without printing one.
    pub left: Vec<(InstanceId, String)>,
    /// How many times the design was grouped and its units printed until every domain printed.
    pub rounds: usize,
}

impl FusedUnits {
    /// The units of `ir`, its bodies planned by `plans`: the design's fusion plan, grouped again without the members of
    /// each domain whose unit is refused until every domain prints. Each round leaves at least one candidate out, so
    /// the grouping ends. What is left is what leaving the refused domains one by one, the first first, would leave.
    /// A round takes many domains unless leaving them brings back an instance a rule had held back: at worst, when each
    /// refused domain brings one back, there is a round each, as one by one.
    pub fn of(ir: &Ir, plans: &[Option<BodyPlan>]) -> FusedUnits {
        let mut left: Vec<(InstanceId, FusionExclusion)> = Vec::new();
        let mut plan = FusionPlan::leaving(ir, plans, &left);
        let mut width = usize::MAX;
        let mut rounds = 0;
        loop {
            rounds += 1;
            let refused = match FusedUnits::printed(ir, plans, &plan) {
                Ok(units) => return FusedUnits { left: Self::forms(&left), rounds, ..units },
                Err(refused) => refused,
            };
            // As many of the first refused domains as leave together without any other domain changing, by halving:
            // a plan that changes another one is where leaving one by one may part from leaving together. One alone is
            // a step of leaving one by one, whatever it changes.
            let mut count = width.min(refused.len());
            loop {
                let (together, next) = FusedUnits::without(ir, plans, &plan, &left, &refused[..count]);
                if count == 1 || plan.only_loses(&next, &refused[..count].iter().map(|(domain, _)| *domain).collect()) {
                    (left, plan) = (together, next);
                    width = count.saturating_mul(2);
                    break;
                }
                count /= 2;
            }
        }
    }

    /// `left` with the members of the domains `refused` of `plan`, and the plan of the design without them.
    fn without(ir: &Ir, plans: &[Option<BodyPlan>], plan: &FusionPlan, left: &[(InstanceId, FusionExclusion)], refused: &[(usize, String)]) -> (Vec<(InstanceId, FusionExclusion)>, FusionPlan) {
        let mut left = left.to_vec();
        for (domain, form) in refused {
            let members = plan.domains.get(*domain).map_or(&[][..], |held| held.domain.members.as_slice());
            left.extend(members.iter().map(|member| (*member, FusionExclusion::UnprintedForm(form.clone()))));
        }
        let next = FusionPlan::leaving(ir, plans, &left);
        (left, next)
    }

    /// The units of `plan`, or each domain whose unit is refused, with the refusal's text: the units that do not
    /// freeze, then the modules that do not print.
    fn printed(ir: &Ir, plans: &[Option<BodyPlan>], plan: &FusionPlan) -> Result<FusedUnits, Vec<(usize, String)>> {
        let mut shapes_printer = ShapePrinter::new();
        let mut uses = BTreeSet::new();
        let mut shapes = Vec::with_capacity(plan.domains.len());
        let mut layouts = Vec::with_capacity(plan.domains.len());
        let mut modules = Vec::with_capacity(plan.domains.len());
        let mut refused = Vec::new();
        let mut units = Vec::with_capacity(plan.domains.len());
        for (index, domain) in plan.domains.iter().enumerate() {
            match plan.unit(ir, plans, index) {
                Ok(unit) => {
                    layouts.push((WorkLayout::of(ir, plans, domain, &unit), PlaceIndex::of(domain)));
                    units.push((index, domain));
                    shapes.push(unit);
                }
                Err(error) => refused.push((index, error.to_string())),
            }
        }
        // the facts borrow the units for as long as they live: they end before the units are handed on
        {
            let facts = PrintFacts::of(ir);
            for (((index, domain), unit), (layout, places)) in units.into_iter().zip(&shapes).zip(&layouts) {
                let printer = FusedUnitPrinter::new(facts.clone(), plans, (index, domain), unit, (layout, places));
                match printer.module(&mut shapes_printer, &mut uses) {
                    Ok(module) => modules.push(module),
                    Err(error) => refused.push((index, TranspileError::to_string(&error))),
                }
            }
        }
        if !refused.is_empty() {
            return Err(refused);
        }
        uses.extend(shapes_printer.uses().iter().copied());
        Ok(FusedUnits { plan: FusionPlan::clone(plan), shapes, modules, uses, left: Vec::new(), rounds: 0 })
    }

    /// The members of `left` with the form each is left for.
    fn forms(left: &[(InstanceId, FusionExclusion)]) -> Vec<(InstanceId, String)> {
        left.iter().filter_map(|(member, why)| match why { FusionExclusion::UnprintedForm(form) => Some((*member, form.clone())), _ => None }).collect()
    }

    /// Whether the design has a unit: its runtime gains `runtime/fused.rs`.
    pub fn any(&self) -> bool {
        !self.modules.is_empty()
    }
}
