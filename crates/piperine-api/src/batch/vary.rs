//! What the `vary` entries of a Monte Carlo run name in a design, and the values of one draw.
//!
//! An entry is the path of one param, or `<Module>::<param>`: that param of every instance of the module. Each param an entry
//! reaches is a [`DrawTarget`]: the column its values fill, the label the generator reads and the mean it is drawn around.

use piperine_ir::{InstanceHandle, Ir};

use super::generator::DrawGenerator;
use super::{Distribution, DrawScope, Spread, Vary};
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::params::Params;
use crate::session::{ParamPath, ParamTrial};

/// One param a run draws.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DrawTarget {
    /// The full path of the param: the column of its values.
    pub label: String,
    /// What the generator reads: the full path, or the entry as written when every instance shares one deviate.
    pub key: String,
    /// The value of the param in the design, after the request's params.
    pub mean: f64,
    /// The distribution of its values.
    pub distribution: Distribution,
}

impl DrawTarget {
    /// The value of this target in draw `draw`.
    pub(crate) fn value(&self, generator: &DrawGenerator, draw: u32) -> f64 {
        match self.distribution {
            Distribution::Normal { spread } => self.mean + self.width(spread) * generator.deviate(draw, &self.key),
            Distribution::Uniform { lo, hi } => lo + (hi - lo) * generator.unit(draw, &self.key),
            Distribution::UniformAround { spread } => self.mean + self.width(spread) * (2.0 * generator.unit(draw, &self.key) - 1.0),
        }
    }

    /// `spread` in the unit of the param.
    fn width(&self, spread: Spread) -> f64 {
        match spread {
            Spread::Absolute(width) => width,
            Spread::Relative(share) => share * self.mean.abs(),
        }
    }
}

/// Every param the `vary` entries of a run reach, in the order of the entries.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct VaryTargets {
    /// The params.
    targets: Vec<DrawTarget>,
    /// The params a `rel` is given around a value of 0, which every draw leaves at 0, by full path.
    not_varied: Vec<String>,
    /// The first entry all of whose params are such, with one of them.
    without_spread: Option<(String, String)>,
}

impl VaryTargets {
    /// Each entry of `vary` resolved on `ir`, whose top is `top`, with the mean of each param read from `params`. `E0801` for no
    /// param or no instance; `P0010` for a param two entries reach, a `global` scope on a path, a negative spread, `lo` over
    /// `hi`, a param that is neither an `f64` nor an `Option` of one and one that is `none`. A `rel` around a value of 0 is
    /// noted ([`VaryTargets::not_varied`], [`VaryTargets::refuse_entry_with_no_spread`]).
    pub(crate) fn of(vary: &[Vary], ir: &Ir, top: &str, params: &Params) -> Result<VaryTargets, Failure> {
        let mut targets: Vec<DrawTarget> = Vec::new();
        let (mut not_varied, mut without_spread) = (Vec::new(), None);
        for entry in vary {
            VaryTargets::refuse_distribution(entry)?;
            let (before, reached) = (not_varied.len(), VaryTargets::reached(entry, ir, top)?);
            let count = reached.len();
            for path in reached {
                let label = path.label();
                if targets.iter().any(|target| target.label == label) {
                    return Err(VaryTargets::refused(format!("`vary` names `{label}` twice, the second time through `{}`", entry.param)));
                }
                let mean = VaryTargets::mean(&path, ir, params)?;
                if VaryTargets::is_share_of_nothing(entry, mean) {
                    not_varied.push(label.clone());
                }
                let key = match entry.per {
                    DrawScope::Global => entry.param.clone(),
                    DrawScope::Instance => label.clone(),
                };
                targets.push(DrawTarget { label, key, mean, distribution: entry.distribution });
            }
            if count > 0 && not_varied.len() - before == count {
                without_spread = without_spread.or_else(|| not_varied.get(before).map(|label| (entry.param.clone(), label.clone())));
            }
        }
        Ok(VaryTargets { targets, not_varied, without_spread })
    }

    /// The params that every draw leaves at 0, their `rel` given around 0.
    pub(crate) fn not_varied(&self) -> &[String] {
        &self.not_varied
    }

    /// `P0010` for an entry that varies nothing: a `rel` around a value of 0 in every param it reaches. Every draw would give
    /// 0, and a yield of draws that never varied says nothing of the spread asked for.
    pub(crate) fn refuse_entry_with_no_spread(&self) -> Result<(), Failure> {
        let Some((entry, label)) = &self.without_spread else { return Ok(()) };
        let instead = "give `sigma`, the spread in the unit of the param, or `lo` and `hi` of a uniform";
        Err(VaryTargets::refused(format!("`vary` entry `{entry}` gives `rel` around the value of `{label}`, which is 0, so every draw would be 0: {instead}")))
    }

    /// The refusal of the first param no draw may set, which no `where` decides (a param a placement gives).
    pub(crate) fn refuse_unwritten(&self, trial: &ParamTrial<'_>) -> Result<(), Failure> {
        self.targets.iter().try_for_each(|target| trial.takes(&target.label, &HostValue::Real(target.mean)))
    }

    /// The values of draw `draw`, one per param, each by the param's full path.
    pub(crate) fn draw(&self, generator: &DrawGenerator, draw: u32) -> Vec<(String, f64)> {
        self.targets.iter().map(|target| (target.label.clone(), target.value(generator, draw))).collect()
    }

    /// The params `entry` reaches: the one of a path, or one for each instance of a module, in the order of the instance table.
    fn reached(entry: &Vary, ir: &Ir, top: &str) -> Result<Vec<ParamPath>, Failure> {
        let Some((module, param)) = entry.param.rsplit_once("::").filter(|_| !entry.param.contains('.')) else {
            if entry.per == DrawScope::Global {
                return Err(VaryTargets::refused(format!("`vary` entry `{}`: `per = \"global\"` goes with `Module::param`, not with the path of one param", entry.param)));
            }
            return Ok(vec![ParamPath::resolve(ir, top, &entry.param)?]);
        };
        let reached: Vec<ParamPath> = ir
            .instances()
            .filter(|instance| VaryTargets::module_of(instance) == module && instance.body().params().iter().any(|declared| declared.name == param))
            .map(|instance| ParamPath { instance: instance.path().to_string(), param: param.to_string() })
            .collect();
        if reached.is_empty() {
            let message = format!("`{}` names no param of the design: no instance of a module `{module}` has a param `{param}`", entry.param);
            return Err(Failure::Host { code: "E0801", message });
        }
        Ok(reached)
    }

    /// The name `instance`'s module is declared with: a generic module's own name, and a body per structure without the values
    /// that tell it from the others.
    fn module_of<'ir>(instance: &InstanceHandle<'ir>) -> &'ir str {
        let body = instance.body();
        match body.instance() {
            Some(generic) => &generic.item,
            None => body.name().split_once('~').map_or(body.name(), |(module, _)| module),
        }
    }

    /// The value of the param `path`, which must be an `f64`, or an `Option` of one, that holds one.
    fn mean(path: &ParamPath, ir: &Ir, params: &Params) -> Result<f64, Failure> {
        if !path.is_real(ir) {
            return Err(VaryTargets::refused(format!("`vary` draws an `f64`, and `{}` is not one", path.label())));
        }
        if path.is_none(ir, params) {
            return Err(VaryTargets::refused(format!("`{}` is `none` and has no value to draw around", path.label())));
        }
        path.real_in(ir, params).ok_or_else(|| VaryTargets::refused(format!("`{}` holds no value to draw around", path.label())))
    }

    /// Whether `entry` gives a share of `mean` that is no spread at all, `mean` being 0.
    fn is_share_of_nothing(entry: &Vary, mean: f64) -> bool {
        let (Distribution::Normal { spread: Spread::Relative(share) } | Distribution::UniformAround { spread: Spread::Relative(share) }) = entry.distribution else {
            return false;
        };
        mean == 0.0 && share != 0.0
    }

    /// `P0010` for the numbers of `entry`'s distribution that draw nothing.
    fn refuse_distribution(entry: &Vary) -> Result<(), Failure> {
        let fault = match entry.distribution {
            Distribution::Normal { spread } | Distribution::UniformAround { spread } => {
                let (Spread::Absolute(width) | Spread::Relative(width)) = spread;
                (width.is_nan() || width < 0.0).then(|| format!("a spread of {width}: it is at least 0"))
            }
            Distribution::Uniform { lo, hi } => (lo.is_nan() || hi.is_nan() || lo > hi).then(|| format!("`lo` {lo} and `hi` {hi}: `lo` is at most `hi`")),
        };
        match fault {
            Some(fault) => Err(VaryTargets::refused(format!("`vary` entry `{}` gives {fault}", entry.param))),
            None => Ok(()),
        }
    }

    /// A `P0010`.
    fn refused(message: String) -> Failure {
        Failure::Host { code: "P0010", message }
    }
}

#[cfg(test)]
mod tests {
    use super::super::generator::DrawGenerator;
    use super::super::{Distribution, Spread};
    use super::DrawTarget;

    /// The target the oracle pins: `Top.r1.r` around 1000.
    struct FirstResistor;

    impl FirstResistor {
        /// The value of draw 0 of seed 7 from `distribution`.
        fn drawn(distribution: Distribution) -> u64 {
            let target = DrawTarget { label: "Top.r1.r".into(), key: "Top.r1.r".into(), mean: 1000.0, distribution };
            target.value(&DrawGenerator::new(7), 0).to_bits()
        }
    }

    #[test]
    fn smo04_ac2_a_normal_draw_is_mean_plus_sigma_times_the_deviate() {
        // `reference/draws.py`, draw 0 r1: 1012.0420312799197
        for spread in [Spread::Relative(0.01), Spread::Absolute(10.0)] {
            assert_eq!(FirstResistor::drawn(Distribution::Normal { spread }), 0x408fa056147ee550, "{spread:?}");
        }
    }

    #[test]
    fn smo04_ac3_a_uniform_draw_is_inside_its_bounds() {
        // `reference/draws.py`'s unit of draw 0, 0.8857444613560512, over [900, 1100]: 1077.1488922712103
        for distribution in [Distribution::Uniform { lo: 900.0, hi: 1100.0 }, Distribution::UniformAround { spread: Spread::Relative(0.1) }] {
            assert_eq!(FirstResistor::drawn(distribution), 0x4090d49877372de7, "{distribution:?}");
        }
    }
}
