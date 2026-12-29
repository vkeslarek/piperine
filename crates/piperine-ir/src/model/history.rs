//! The history sites of a body: each `ddt`, `delay`, `convolve` and `last_accepted` whose output is an unknown of its own. The
//! four are one form, an operator over the history of a quantity (ABI §6.1): what tells them apart is the operator and the
//! arguments it takes besides that quantity, and both are data here.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ids::ExpressionId;
use crate::model::{IrOrigin, Local};

/// The operator of a history site. The order of the variants is the order of the sites of a body, so of their pins and terms in
/// its shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HistoryOperator {
    /// `ddt(x)` read anywhere but as a whole addend of an unconditional contribution: 0 in an equilibrium solve, the integrator's
    /// derivative of `x` in a transient step and `jω·x` in a sweep.
    Derivative,
    /// `delay(x, td)` or `delay_within(x, td, max)` (§14.6): `x` in an equilibrium solve, `x(t - td)` read from history in a
    /// transient step and `exp(-jω·td)·x` in a sweep.
    Delay,
    /// `convolve(x, K, steady, response, reltol, abstol)` (§14.14): `steady·x` in an equilibrium solve, the convolution of the
    /// accepted history of `x` with the kernel in a transient step and `response(freq)·x` in a sweep.
    Convolution,
    /// `last_accepted(x)` (§14.15): the value `x` had at the last accepted solution (ABI §6.1.2).
    LastAccepted,
}

impl HistoryOperator {
    /// The operators, in the order of their sites.
    pub const ALL: [HistoryOperator; 4] = [HistoryOperator::Derivative, HistoryOperator::Delay, HistoryOperator::Convolution, HistoryOperator::LastAccepted];

    /// The word that names a site of the operator, before its index.
    pub fn name(self) -> &'static str {
        match self {
            HistoryOperator::Derivative => "derivative",
            HistoryOperator::Delay => "delay",
            HistoryOperator::Convolution => "convolution",
            HistoryOperator::LastAccepted => "last_accepted",
        }
    }

    /// What the operator takes: each role it has, in the order of `HistoryRole`, and whether a site must give it.
    pub fn roles(self) -> &'static [(HistoryRole, bool)] {
        match self {
            HistoryOperator::Derivative => &[(HistoryRole::Input, true), (HistoryRole::AbsoluteTolerance, false)],
            HistoryOperator::Delay => &[(HistoryRole::Input, true), (HistoryRole::Time, true), (HistoryRole::Maximum, false)],
            HistoryOperator::Convolution => &[
                (HistoryRole::Input, true),
                (HistoryRole::SecondIntegral, true),
                (HistoryRole::Steady, true),
                (HistoryRole::Response, true),
                (HistoryRole::RelativeTolerance, false),
                (HistoryRole::AbsoluteTolerance, false),
            ],
            HistoryOperator::LastAccepted => &[(HistoryRole::Input, true)],
        }
    }

    /// The site `index` of the operator in a body.
    pub const fn site(self, index: u32) -> HistorySiteId {
        HistorySiteId { operator: self, index }
    }
}

/// What an argument of a history site is to its operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HistoryRole {
    /// The quantity whose history the operator reads, an `f64`, evaluated at every accepted solution whatever control flow
    /// surrounds the call (§14 rule 9), so it is read where the `analog` block ends.
    Input,
    /// A convolution kernel's second integral: a closure `Fn(f64) -> f64` of the lag.
    SecondIntegral,
    /// A convolution kernel's integral, the gain for a constant signal: an `f64`.
    Steady,
    /// A convolution kernel's frequency response: a closure `Fn(f64) -> (f64, f64)` of the frequency in hertz.
    Response,
    /// The time of a delay, an `f64` in seconds.
    Time,
    /// The longest time of a delay that its history keeps, an `f64`; without one the time itself bounds the history.
    Maximum,
    /// The compaction tolerance of a convolution relative to a sample's magnitude, an `f64`; the run's when absent.
    RelativeTolerance,
    /// The absolute tolerance, an `f64`: of the state of a derivative, of the compaction of a convolution; the run's when absent.
    AbsoluteTolerance,
}

impl HistoryRole {
    /// The word that names the argument.
    pub fn name(self) -> &'static str {
        match self {
            HistoryRole::Input => "input",
            HistoryRole::SecondIntegral => "second_integral",
            HistoryRole::Steady => "steady",
            HistoryRole::Response => "response",
            HistoryRole::Time => "time",
            HistoryRole::Maximum => "maximum",
            HistoryRole::RelativeTolerance => "reltol",
            HistoryRole::AbsoluteTolerance => "abstol",
        }
    }

    /// Whether the argument is a part of the kernel of a convolution.
    pub fn is_kernel(self) -> bool {
        matches!(self, HistoryRole::SecondIntegral | HistoryRole::Steady | HistoryRole::Response)
    }

    /// Whether the argument is a tolerance: no value of the circuit, but what its solution is held to.
    pub fn is_tolerance(self) -> bool {
        matches!(self, HistoryRole::RelativeTolerance | HistoryRole::AbsoluteTolerance)
    }

    /// Whether the argument is a closure, which the solver calls with a lag or a frequency; every other one is an `f64`.
    pub fn is_function(self) -> bool {
        matches!(self, HistoryRole::SecondIntegral | HistoryRole::Response)
    }
}

/// The identity of a history site in its body: its operator, and its index among the sites of that operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct HistorySiteId {
    /// The operator of the site.
    pub operator: HistoryOperator,
    /// The index of the site among those of its operator.
    pub index: u32,
}

impl std::fmt::Display for HistorySiteId {
    /// The site as the texts of the IR and the generated functions name it: `delay0`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.operator.name(), self.index)
    }
}

/// A history site: its output is a private continuous pin, an unknown of its own that `Expression::History` reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistorySite {
    /// The operator over the history.
    pub operator: HistoryOperator,
    /// Name of the site.
    pub name: String,
    /// The quantity whose history the operator reads (`HistoryRole::Input`).
    pub input: ExpressionId,
    /// What the operator takes besides the input. Each reads no probe, carrier or clock, but the time of a delay with a maximum.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    arguments: BTreeMap<HistoryRole, ExpressionId>,
    /// The locals the arguments bind, their closures' parameters, `let`s and bindings: a `Local` read in them indexes this list
    /// when it is not empty, else the body's, as a reaction's reads its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub locals: Vec<Local>,
    /// How a delay reads its history between accepted points: its `order`, folded at elaboration (§14.6).
    #[serde(default)]
    pub interpolation: HistoryInterpolation,
    /// Source location of the site.
    pub origin: IrOrigin,
}

impl HistorySite {
    /// The site of `operator` over the history of `input`, with no argument besides it.
    pub fn new(operator: HistoryOperator, name: impl Into<String>, input: ExpressionId, origin: IrOrigin) -> HistorySite {
        HistorySite { operator, name: name.into(), input, arguments: BTreeMap::new(), locals: Vec::new(), interpolation: HistoryInterpolation::Linear, origin }
    }

    /// This site with `argument` as its `role`, or without that role for `None`.
    pub fn with(mut self, role: HistoryRole, argument: impl Into<Option<ExpressionId>>) -> HistorySite {
        self.set(role, argument.into());
        self
    }

    /// Gives the site `argument` as its `role`; `None` takes the role away, and leaves an input as it is.
    pub fn set(&mut self, role: HistoryRole, argument: Option<ExpressionId>) {
        match (role, argument) {
            (HistoryRole::Input, given) => self.input = given.unwrap_or(self.input),
            (role, Some(argument)) => {
                self.arguments.insert(role, argument);
            }
            (role, None) => {
                self.arguments.remove(&role);
            }
        }
    }

    /// The argument the site gives as `role`.
    pub fn argument(&self, role: HistoryRole) -> Option<ExpressionId> {
        if role == HistoryRole::Input { Some(self.input) } else { self.arguments.get(&role).copied() }
    }

    /// What computes the value of `role`: the argument the site gives as it, or the time of a delay for the maximum it does not give
    /// (§14.6). `None` for a role left to the run.
    pub fn computed(&self, role: HistoryRole) -> Option<(HistoryRole, ExpressionId)> {
        let given = |role: HistoryRole| self.argument(role).map(|argument| (role, argument));
        given(role).or_else(|| given(HistoryRole::Time).filter(|_| role == HistoryRole::Maximum))
    }

    /// Every argument the site gives, the input first, in the order of the roles.
    pub fn arguments(&self) -> impl Iterator<Item = (HistoryRole, ExpressionId)> + '_ {
        std::iter::once((HistoryRole::Input, self.input)).chain(self.arguments.iter().map(|(role, argument)| (*role, *argument)))
    }

    /// Every argument the site gives, to replace, in the order of `arguments`.
    pub fn arguments_mut(&mut self) -> impl Iterator<Item = &mut ExpressionId> {
        std::iter::once(&mut self.input).chain(self.arguments.values_mut())
    }

    /// The arguments fixed once per analysis, which read no input (§14.5, §14.6.2, §14.14): all but the input, and but the time of
    /// a delay its maximum bounds.
    pub fn fixed_arguments(&self) -> impl Iterator<Item = (HistoryRole, ExpressionId)> + '_ {
        let is_bounded = self.arguments.contains_key(&HistoryRole::Maximum);
        self.arguments().filter(move |(role, _)| *role != HistoryRole::Input && !(*role == HistoryRole::Time && is_bounded))
    }
}

/// The history sites of a body, the sites of each operator numbered apart from 0.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HistorySites {
    /// The sites of each operator the body has one of, by index.
    sites: BTreeMap<HistoryOperator, Vec<HistorySite>>,
}

impl HistorySites {
    /// Adds `site`: returns its identity, by which `Expression::History` reads it.
    pub fn add(&mut self, site: HistorySite) -> HistorySiteId {
        let operator = site.operator;
        let sites = self.sites.entry(operator).or_default();
        sites.push(site);
        operator.site(sites.len() as u32 - 1)
    }

    /// The identity the next site of `operator` takes.
    pub fn next(&self, operator: HistoryOperator) -> HistorySiteId {
        operator.site(self.of(operator).len() as u32)
    }

    /// The sites of `operator`, by index.
    pub fn of(&self, operator: HistoryOperator) -> &[HistorySite] {
        self.sites.get(&operator).map_or(&[], Vec::as_slice)
    }

    /// The site `id`; `None` when the body has none.
    pub fn get(&self, id: HistorySiteId) -> Option<&HistorySite> {
        self.of(id.operator).get(id.index as usize)
    }

    /// The site `id`, to change; `None` when the body has none.
    pub fn get_mut(&mut self, id: HistorySiteId) -> Option<&mut HistorySite> {
        self.sites.get_mut(&id.operator)?.get_mut(id.index as usize)
    }

    /// Every site with its identity, in the order of the identities.
    pub fn iter(&self) -> impl Iterator<Item = (HistorySiteId, &HistorySite)> {
        self.sites.iter().flat_map(|(operator, sites)| (0..).zip(sites).map(|(index, site)| (operator.site(index), site)))
    }

    /// Every site, in the order of `iter`.
    pub fn into_sites(self) -> impl Iterator<Item = HistorySite> {
        self.sites.into_values().flatten()
    }

    /// Every expression the sites hold.
    pub fn expressions(&self) -> impl Iterator<Item = ExpressionId> + '_ {
        self.iter().flat_map(|(_, site)| site.arguments().map(|(_, argument)| argument))
    }

    /// Whether there is no site.
    pub fn is_empty(&self) -> bool {
        self.sites.is_empty()
    }
}

/// How a `delay` reads its history between two accepted points: the variant of `std::core::DelayInterpolation` its `order`
/// names (§14.6).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HistoryInterpolation {
    /// The line through the two neighbouring points.
    #[default]
    Linear,
    /// The quadratic through the two neighbouring points and the point before them.
    Quadratic,
    /// The quadratic, or the line where the quadratic value leaves the range of the three points.
    Mixed,
}
