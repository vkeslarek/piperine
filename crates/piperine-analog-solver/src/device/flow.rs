//! `FLOW` terms (ABI §6.1, design `FLOW`): a term `{plus, minus}` of value
//! `v` with partials `g_j` against continuous pins `j` adds the Norton form
//! of its linearization at the iterate: `g_j` at (`plus`, `j`), `−g_j` at
//! (`minus`, `j`), `−(v − Σ g_j·x_j)` to the right side of `plus` and its
//! negative to `minus`. A `GROUND` side has no row.

use crate::math::linear::{Stamp, StampList};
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
    pub fn rows(&self, weight: f64, rhs: f64, out: &mut StampList<AnalogReference, f64>) {
        self.matrix_rows(weight, out, |_, _| ());
        self.right_hand_side(rhs, out);
    }

    /// The matrix entries of [`rows`](Self::rows), in one walk over the partials, which `each` is given too: every partial
    /// `g_j` and its column, unweighted.
    fn matrix_rows(&self, weight: f64, out: &mut StampList<AnalogReference, f64>, mut each: impl FnMut(&AnalogReference, f64)) {
        // `for_each`, not a `for` loop: the partials are a chain of iterators, which walks itself faster than it is stepped
        self.linear.cols().for_each(|(c, g)| {
            each(c, g);
            let g = weight * g;
            if let Some(p) = &self.term.plus {
                out.matrix(p, c, g);
            }
            if let Some(m) = &self.term.minus {
                out.matrix(m, c, -g);
            }
        });
    }

    /// Adds `rhs` to the right side of `plus` and its negative to `minus`.
    fn right_hand_side(&self, rhs: f64, out: &mut StampList<AnalogReference, f64>) {
        if let Some(p) = &self.term.plus {
            out.right_hand_side(p, rhs);
        }
        if let Some(m) = &self.term.minus {
            out.right_hand_side(m, -rhs);
        }
    }

    /// The stamps of the linearization at iterate `x`: the partials weighted by `weight`, and on the right side what `rhs`
    /// makes of `Σ g_j·x_j`, summed in the walk that stamps them, in the order of the partials. The compiled affine term
    /// writes a linear row as `c + this fold`; its test `an_affine_term_is_constant_plus_folded_products`
    /// (`piperine-transpile`) fails if the order changes.
    pub fn linearized(&self, weight: f64, x: &[f64], out: &mut StampList<AnalogReference, f64>, rhs: impl FnOnce(f64) -> f64) {
        let mut dot = 0.0;
        self.matrix_rows(weight, out, |c, g| {
            if let Some(unknown) = c.index() {
                dot += g * x[unknown];
            }
        });
        self.right_hand_side(rhs(dot), out);
    }

    /// Zeros at the positions of a `DDT` term, whose value and partials an equilibrium does not read: they may be no number.
    pub fn zeros(&self, out: &mut StampList<AnalogReference, f64>) {
        let first = out.as_slice().len();
        self.rows(0.0, 0.0, out);
        for stamp in &mut out.as_mut_slice()[first..] {
            match stamp {
                Stamp::Matrix(_, _, value) | Stamp::RightHandSide(_, value) => *value = 0.0,
            }
        }
    }

    /// The Norton stamps of a `FLOW` term at iterate `x`.
    pub fn norton(&self, x: &[f64], out: &mut StampList<AnalogReference, f64>) {
        self.linearized(1.0, x, out, |dot| -(self.linear.value - dot));
    }
}
