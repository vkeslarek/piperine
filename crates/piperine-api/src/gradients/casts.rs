//! `DesignCasts`: where the code of a design rounds a real to a float of another width, as the solver is told of it. The planner finds the
//! casts in each body, by its shape; here they become those of every instance of it, by path. With them go the commits that no call
//! delays, which only the code tells too.

use std::collections::BTreeMap;

use piperine_ir::BodyId;
use piperine_plan::{CastPlace, ImmediateCommit, RoundedCast};
use piperine_solver::prelude::{ImmediateSite, RoundedPlace, RoundedRead};
use piperine_transpile::Transpiler;

/// What only the code of a design tells a run with gradients: the casts that take a derivative, and the commits that are never delayed.
#[derive(Debug, Default)]
pub(crate) struct DesignCasts {
    /// Each read a cast rounds, by instance.
    rounded: Vec<RoundedRead>,
    /// The paths of the instances looked through: all but those of a foreign library, whose code is not known.
    described: Vec<String>,
    /// The commits of those that no call delays.
    immediate: Vec<ImmediateSite>,
}

impl DesignCasts {
    /// Those of the design of `transpiler`; none for a build with no gradient, whose bodies are not looked through.
    pub(crate) fn of(transpiler: &Transpiler) -> DesignCasts {
        let mut casts = DesignCasts::default();
        if transpiler.gradient_reads().is_empty() {
            return casts;
        }
        let mut known: BTreeMap<BodyId, Vec<RoundedCast>> = BTreeMap::new();
        for instance in transpiler.given_ir().instances() {
            let body = instance.body();
            let Some(plan) = transpiler.given_plan(body.id()).filter(|_| body.external().is_none()) else { continue };
            let found = known.entry(body.id()).or_insert_with(|| RoundedCast::of(body, plan));
            casts.rounded.extend(found.iter().map(|cast| Self::read(instance.path(), cast)));
            let sites = ImmediateCommit::of(body).into_iter();
            casts.immediate.extend(sites.map(|commit| ImmediateSite { label: instance.path().to_string(), reaction: commit.reaction, write: commit.write }));
            casts.described.push(instance.path().to_string());
        }
        casts
    }

    /// The reads a cast rounds.
    pub(crate) fn rounded(&self) -> &[RoundedRead] {
        &self.rounded
    }

    /// The paths of the instances looked through.
    pub(crate) fn described(&self) -> &[String] {
        &self.described
    }

    /// The commits no call delays, of the instances looked through.
    pub(crate) fn immediate(&self) -> &[ImmediateSite] {
        &self.immediate
    }

    /// `cast` in the instance at `path`.
    fn read(path: &str, cast: &RoundedCast) -> RoundedRead {
        let place = match &cast.place {
            CastPlace::Function { function, read, write } => RoundedPlace::Definition { function: *function, read: *read, write: *write },
            CastPlace::Reaction { reaction, read, write, delay } => RoundedPlace::Reaction { reaction: *reaction, read: *read, write: *write, delay: *delay },
            CastPlace::Pin(pin) => RoundedPlace::Pin(*pin),
            CastPlace::Probes => RoundedPlace::Probes,
            CastPlace::Time => RoundedPlace::Time,
            CastPlace::Variable(name) => RoundedPlace::Variable(name.clone()),
        };
        RoundedRead { label: path.to_string(), place, read: format!("{} of `{path}`", cast.read), written: cast.written.clone() }
    }
}
