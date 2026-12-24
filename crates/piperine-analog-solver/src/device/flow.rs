//! `FLOW` terms (ABI §6.1, design `FLOW`): a term `{plus, minus}` of value
//! `v` with partials `g_j` against continuous pins `j` adds the Norton form
//! of its linearization at the iterate: `g_j` at (`plus`, `j`), `−g_j` at
//! (`minus`, `j`), `−(v − Σ g_j·x_j)` to the right side of `plus` and its
//! negative to `minus`. A `GROUND` side has no row.

use crate::math::linear::Stamp;
use crate::netlist::AnalogReference;

use super::assembly::InstanceState;
use super::plan::{DeviceInstancePlan, HeldRead, TermPlan};

/// A term at the iterate: its value, and a view over its partials against continuous pins (one
/// per declared partial, zeros included, so the positions are the same in every solve). The
/// partials are read from the writer's last call when asked for, so a term costs no allocation.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Linear<'a> {
    pub value: f64,
    /// The plan and state the partials are read from; `None` for a term nothing writes.
    source: Option<FlowSource<'a>>,
    /// The factor every partial is scaled by (1 unless the term is a `DELAY`'s).
    weight: f64,
}

/// Where a [`Linear`]'s partials live.
#[derive(Clone, Copy, Debug)]
struct FlowSource<'a> {
    term: &'a TermPlan,
    instance: &'a DeviceInstancePlan,
    state: &'a InstanceState,
}

impl<'a> Linear<'a> {
    /// A term with no value: no partials.
    pub fn none() -> Self {
        Self { value: 0.0, source: None, weight: 1.0 }
    }

    /// Term `term` of `instance` with value `v`, its partials read from `state`.
    pub fn of(value: f64, term: &'a TermPlan, instance: &'a DeviceInstancePlan, state: &'a InstanceState) -> Self {
        Self { value, source: Some(FlowSource { term, instance, state }), weight: 1.0 }
    }

    /// This term with value `v` and every partial multiplied by `weight`.
    pub fn scaled(&self, v: f64, weight: f64) -> Self {
        Self { value: v, source: self.source, weight: self.weight * weight }
    }

    /// The partials as `(column, g)`: the direct ones in declaration order, then, for each
    /// limit the value reads, the slopes of its unlimited input against the unknowns scaled by the
    /// value's partial against the limit.
    pub fn cols(&self) -> impl Iterator<Item = (&'a AnalogReference, f64)> + use<'a> {
        let weight = self.weight;
        let written = self.source.into_iter().filter_map(|source| source.term.value.map(|(writer, _)| (source, writer)));
        written.flat_map(move |(FlowSource { term, instance, state }, writer)| {
            let jac = &state.functions[writer].jacobian;
            let direct = term.direct.iter().map(move |(p, column)| (column, weight * jac[*p]));
            let through = term.via.iter().flat_map(move |(p, held)| {
                let limit = match held {
                    HeldRead::Limit(limit) => Some(*limit),
                    HeldRead::Source(_) | HeldRead::Output(_) => None,
                };
                limit.into_iter().flat_map(move |limit| {
                    let g = jac[*p];
                    instance.limits[limit].columns.iter().zip(&state.limit_slopes[limit]).map(move |(column, slope)| (column, weight * (g * slope)))
                })
            });
            direct.chain(through)
        })
    }

    /// `Σ g_j·x_j` over the iterate. The compiled affine term writes a linear row as `c + this fold`; its test `an_affine_term_is_constant_plus_folded_products` (`piperine-transpile`) fails if the fold order changes.
    pub fn dot(&self, x: &[f64]) -> f64 {
        self.cols().fold(0.0, |s, (c, g)| c.index().map_or(s, |unknown| s + g * x[unknown]))
    }
}

/// The Norton stamps of one term at its linearization: the part of the assembly `FLOW`, `DDT` and
/// `DELAY` stamping reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FlowStamp<'a> {
    /// The term whose rows are stamped.
    term: &'a TermPlan,
    /// The term at the iterate.
    linear: Linear<'a>,
}

impl<'a> FlowStamp<'a> {
    /// The stamps of `term` at `linear`.
    pub fn new(term: &'a TermPlan, linear: Linear<'a>) -> Self {
        Self { term, linear }
    }

    /// Adds `weight·g_j` at (`plus`, `j`) and its negative at (`minus`, `j`),
    /// and `rhs` to the right side of `plus` and its negative to `minus`.
    pub fn rows(&self, weight: f64, rhs: f64, out: &mut Vec<Stamp<AnalogReference, f64>>) {
        for (c, g) in self.linear.cols() {
            let g = weight * g;
            if let Some(p) = &self.term.plus {
                out.push(Stamp::Matrix(p.clone(), c.clone(), g));
            }
            if let Some(m) = &self.term.minus {
                out.push(Stamp::Matrix(m.clone(), c.clone(), -g));
            }
        }
        if let Some(p) = &self.term.plus {
            out.push(Stamp::RightHandSide(p.clone(), rhs));
        }
        if let Some(m) = &self.term.minus {
            out.push(Stamp::RightHandSide(m.clone(), -rhs));
        }
    }

    /// Zeros at the positions of a `DDT` term, whose value and partials an equilibrium does not read: they may be no number.
    pub fn zeros(&self, out: &mut Vec<Stamp<AnalogReference, f64>>) {
        let first = out.len();
        self.rows(0.0, 0.0, out);
        for stamp in &mut out[first..] {
            match stamp {
                Stamp::Matrix(_, _, value) | Stamp::RightHandSide(_, value) => *value = 0.0,
            }
        }
    }

    /// The Norton stamps of a `FLOW` term at iterate `x`.
    pub fn norton(&self, x: &[f64], out: &mut Vec<Stamp<AnalogReference, f64>>) {
        self.rows(1.0, -(self.linear.value - self.linear.dot(x)), out);
    }
}
