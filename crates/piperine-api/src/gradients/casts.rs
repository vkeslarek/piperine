//! `DesignCasts`: where the code of a design rounds a real to a float of another width, as the solver is told of it. The planner finds the
//! casts in each body, by its shape; here they become those of every instance of it, by path.

use std::collections::BTreeMap;

use piperine_ir::BodyId;
use piperine_plan::{CastPlace, RoundedCast};
use piperine_solver::prelude::{RoundedPlace, RoundedRead};
use piperine_transpile::Transpiler;

/// The casts of a design that take a derivative.
#[derive(Debug, Default)]
pub(crate) struct DesignCasts {
    /// Each read a cast rounds, by instance.
    rounded: Vec<RoundedRead>,
    /// The paths of the instances looked through: all but those of a foreign library, whose code is not known.
    described: Vec<String>,
}

impl DesignCasts {
    /// Those of the design of `transpiler`; none for a build with no gradient, whose bodies are not looked through.
    pub(crate) fn of(transpiler: &Transpiler) -> DesignCasts {
        let mut casts = DesignCasts::default();
        if transpiler.gradient_reads().is_empty() {
            return casts;
        }
        let mut known: BTreeMap<BodyId, Vec<RoundedCast>> = BTreeMap::new();
        for instance in transpiler.ir().instances() {
            let body = instance.body();
            let Some(plan) = transpiler.plan(body.id()).filter(|_| body.external().is_none()) else { continue };
            let found = known.entry(body.id()).or_insert_with(|| RoundedCast::of(body, plan));
            casts.rounded.extend(found.iter().map(|cast| Self::read(instance.path(), cast)));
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
