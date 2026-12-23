//! Limits (ABI §7.1, §6, §6.2; design `LIMIT`). Per limit the
//! assembly holds the iterate `x̂` (`VALUE`), the proposed `x`, `LAST` and
//! `AGE`. In each evaluation the functions writing limits run first, from
//! `LAST` and `AGE`; `x̂` becomes the `LIMITED` they wrote and `x` the
//! `PROPOSED`. The readers of `VALUE` then report plain values at `x̂`, and a
//! reader's term is linearized as `v(x̂) + g·(x − x̂)` with Jacobian `g·p`,
//! `g` its partials against the limit and `p` those of `PROPOSED` against the
//! pins. A limit no function writes is answered `LIMITED = PROPOSED = LAST`
//! (A3). While any limit has `|x̂ − x| > 1e-6 + 1e-4·|x|` the solve is not
//! converged (Appendix C.2). A function flagged `OWNS_CORRECTION` declares no
//! partial against the limits it writes, so its terms are stamped as written
//! and only the veto applies.

use super::assembly::InstanceState;
use super::flow::Linear;
use super::plan::{DeviceInstancePlan, HeldRead, TermPlan};

/// The limiting tolerance: absolute part.
const LIMIT_ABSTOL: f64 = 1e-6;
/// The limiting tolerance: relative part.
const LIMIT_RELTOL: f64 = 1e-4;

/// One limit whose held iterate differs from its proposed value beyond the
/// limiting tolerance: it vetoes convergence.
#[derive(Clone, Debug, PartialEq)]
pub struct LimitState {
    /// The instance's path.
    pub instance: String,
    /// The input's name.
    pub input: String,
    /// `x`, the proposed value.
    pub proposed: f64,
    /// `x̂`, the held iterate.
    pub limited: f64,
}

impl LimitState {
    /// Whether `held` is outside the limiting tolerance of `proposed`.
    pub fn is_active(held: f64, proposed: f64) -> bool {
        (held - proposed).abs() > LIMIT_ABSTOL + LIMIT_RELTOL * proposed.abs()
    }
}

/// The limits of one instance: the part of the plan every limit operation reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits<'a> {
    /// The instance whose limits these are.
    instance: &'a DeviceInstancePlan,
}

impl<'a> Limits<'a> {
    /// The limits of `instance`.
    pub fn new(instance: &'a DeviceInstancePlan) -> Self {
        Self { instance }
    }

    /// Answers each limit no function writes with `LAST` for its `x̂` and its `x` (A3). Runs before the functions of an
    /// iteration.
    pub fn hold_unwritten(&self, st: &mut InstanceState) {
        for (limit, held) in self.instance.limits.iter().zip(st.held.iter_mut()).filter(|(limit, _)| limit.writers().next().is_none()) {
            debug_assert!(limit.columns.is_empty(), "a limit no function writes has no partial");
            held.value = held.last;
            held.proposed = held.last;
            held.distance = 0.0;
        }
    }

    /// Takes the `x̂` and the `x` of each limit that `function`, just called, writes. In a small-signal sweep `x̂ = x`
    /// (ABI §6). Where the input reads other limits, taken before this one, the distance from `x̂` to the unlimited input and
    /// that input's slopes against the unknowns go through theirs: `x` was computed at their `x̂`.
    pub fn take_iterates(&self, function: usize, st: &mut InstanceState, small_signal: bool) {
        for (i, limit) in self.instance.limits.iter().enumerate().filter(|(_, limit)| limit.is_written_by(function)) {
            let last = st.held[i].last;
            let read = |at: Option<(usize, usize)>| at.map_or(last, |(f, w)| st.functions[f].f64(w));
            let (limited, proposed) = (read(limit.limited), read(limit.proposed));
            let value = if small_signal { proposed } else { limited };
            let mut distance = proposed - value;
            let mut slopes = std::mem::take(&mut st.limit_slopes[i]);
            slopes.fill(0.0);
            if let Some((proposer, _)) = limit.proposed {
                let jacobian = &st.functions[proposer].jacobian;
                for (slope, (partial, _)) in slopes.iter_mut().zip(&limit.partial) {
                    *slope = jacobian[*partial];
                }
                for link in &limit.chain {
                    let g = jacobian[link.partial];
                    distance += g * st.held[link.limit].distance;
                    for (position, slope) in link.columns.iter().zip(&st.limit_slopes[link.limit]) {
                        slopes[*position] += g * slope;
                    }
                }
            }
            st.limit_slopes[i] = slopes;
            let held = &mut st.held[i];
            held.value = value;
            held.proposed = proposed;
            held.distance = distance;
        }
    }

    /// Term `t` at the iterate: its value and direct partials, plus, for each
    /// partial `g` against a limit, `g` times the distance from `x̂` to the unlimited input on the value and `g·p_j` on the
    /// columns (read through the [`Linear`] when asked for).
    pub fn linear<'s>(&self, t: &'s TermPlan, st: &'s InstanceState) -> Linear<'s>
    where
        'a: 's,
    {
        let Some((fi, w)) = t.value else { return Linear::none() };
        let mut v = st.functions[fi].f64(w);
        for (p, held) in &t.via {
            let HeldRead::Limit(i) = *held else { continue };
            let g = st.functions[fi].jacobian[*p];
            v += g * st.held[i].distance;
        }
        Linear::of(v, t, self.instance, st)
    }

    /// The limits of the instance that veto convergence.
    pub fn vetoes(&self, st: &InstanceState, out: &mut Vec<LimitState>) {
        for (x, h) in self.instance.limits.iter().zip(&st.held) {
            if LimitState::is_active(h.value, h.proposed) {
                out.push(LimitState {
                    instance: self.instance.path.clone(),
                    input: x.name.clone(),
                    proposed: h.proposed,
                    limited: h.value,
                });
            }
        }
    }

    /// Makes every held value one of the previous iteration (`AGE = 2`), so that an equilibrium solve goes on from it instead
    /// of from the seed.
    pub fn keep(st: &mut InstanceState) {
        for held in st.held.iter_mut().filter(|held| held.age != 0) {
            held.age = 2;
        }
    }

    /// Advances every written limit's `LAST` to its `x̂` with `AGE = age`.
    pub fn advance(&self, st: &mut InstanceState, age: u8) {
        for (x, h) in self.instance.limits.iter().zip(st.held.iter_mut()) {
            if x.limited.is_some() {
                h.last = h.value;
                h.age = age;
            }
        }
    }
}
