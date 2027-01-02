//! Run tolerances and per-analysis convergence tunables: `Tolerances` (immutable
//! per-run numerics), `UnknownTolerances` (those numerics laid out by unknown,
//! with the convergence tests) and `Policy` (the mutable convergence tunables a
//! driver owns, MD-04).
//!
//! Distinct from `configuration.rs`, which is pure data — the tunable
//! schedule/gain/trace literals with no logic beyond construction.

use crate::configuration::TraceFlags;
use crate::netlist::AnalogNetlist;
use ndarray::ArrayView1;

// ── Tolerances (immutable, Clone) ───────────────────────────────────────────

/// Immutable per-run numerical tolerances. Shared across every analysis
/// through `Context`. Extracted from the old flat `Context` fields (MD-04).
///
/// `Clone`, not `Copy` (§6.5.8's per-node override): `node_vntol_overrides` is an
/// `Arc<HashMap<..>>`, needed for §6.5.8's per-node nature-`abstol`
/// inheritance ("The node shall be treated as having a potential abstol
/// with a value equal to the smallest abstol of all the potential natures
/// of all the disciplines with which it is associated") — a genuinely
/// per-net override the single flat `vntol` scalar cannot express. `Arc`
/// keeps a clone of `Tolerances` (still handed around by value at every
/// call site that used to rely on `Copy`) cheap — one pointer bump, not a
/// map copy.
#[derive(Debug, Clone)]
pub struct Tolerances {
    /// Minimum conductance supplied to devices and used as a homotopy floor.
    pub gmin: f64,
    /// Relative tolerance for convergence updates and residuals.
    pub reltol: f64,
    /// Default absolute tolerance for node potential convergence.
    pub vntol: f64,
    /// Default absolute tolerance for branch flow convergence.
    pub abstol: f64,
    /// Stored minimum-resistance setting; currently not read by the solver.
    pub min_resistance: f64,
    /// Truncation error tolerance for adaptive timestep (default: 7.0)
    pub trtol: f64,
    /// Charge tolerance in Coulombs for truncation error (default: 1e-14)
    pub chgtol: f64,
    /// Run temperature in kelvin, meaningful as an override when explicitly given.
    pub temperature: f64,
    /// Whether the run set its temperature (`temp`): `temperature()` is `Some(temperature)` when it did, `None` otherwise.
    pub temperature_given: bool,
    /// Circuit-wide diagonal conductance to ground on every node (default 0).
    /// Helps convergence on floating/poorly-damped topologies (ngspice gshunt).
    pub gshunt: f64,
    /// Per-node potential-`abstol` override (§6.5.8) — a
    /// node present here uses this value instead of `vntol` in both
    /// the update test and the residual test, which is what makes a tighter nature `abstol` *observably*
    /// tighten convergence rather than merely being carried and ignored.
    /// Empty by default (every node uses the flat `vntol`, unchanged
    /// behavior). A node absent here is unaffected — `None` means "no
    /// declared-nature information reached this node," not "abstol is
    /// zero."
    ///
    /// Flow-nature `abstol` inheritance (§6.5.8's other half, "a flow
    /// abstol... of all the flow natures") is not covered by this field
    /// — a disclosed scope cut, not silently dropped: the potential/node
    /// case alone already shows that a tighter nature `abstol` observably
    /// tightens convergence on the connected net, which is what this field
    /// exists to make true.
    pub node_vntol_overrides: std::sync::Arc<std::collections::HashMap<crate::netlist::NodeIdentifier, f64>>,
    /// Per-branch flow-`abstol` override (§17.1 rules 1 and 2): a branch unknown present here
    /// uses the smaller of its nature's flow `abstol` and `abstol`, in the update test and in the
    /// residual test of its row. Empty by default; a branch absent here is unaffected.
    pub branch_abstol_overrides: std::sync::Arc<std::collections::HashMap<crate::netlist::BranchIdentifier, f64>>,
    /// The unknowns the solver defines by their own equation (§17.1 rule 1), by index: the update test leaves them out,
    /// since each follows from what it is defined from, which the test reads, and the residual test holds the row that
    /// gives it. Empty by default.
    pub defined_unknowns: std::sync::Arc<std::collections::BTreeSet<usize>>,
}

impl Default for Tolerances {
    fn default() -> Self {
        Self {
            gmin: 1e-12,
            reltol: Self::DEFAULT_RELTOL,
            vntol: Self::DEFAULT_VNTOL,
            abstol: Self::DEFAULT_ABSTOL,
            min_resistance: 1e-12,
            trtol: Self::DEFAULT_TRTOL,
            chgtol: 1e-14,
            temperature: 300.15,
            temperature_given: false,
            gshunt: 0.0,
            node_vntol_overrides: std::sync::Arc::new(std::collections::HashMap::new()),
            branch_abstol_overrides: std::sync::Arc::new(std::collections::HashMap::new()),
            defined_unknowns: std::sync::Arc::new(std::collections::BTreeSet::new()),
        }
    }
}

impl Tolerances {
    /// The `vntol` of a run that sets none.
    pub const DEFAULT_VNTOL: f64 = 1e-6;
    /// The `trtol` of a run that sets none.
    pub const DEFAULT_TRTOL: f64 = 7.0;

    /// The relative tolerance of a run that sets none.
    pub const DEFAULT_RELTOL: f64 = 1e-3;
    /// The flow `abstol` of a run that sets none.
    pub const DEFAULT_ABSTOL: f64 = 1e-12;

    /// The run's temperature in kelvin, set by the run: `temperature()` reads `Some(kelvin)`.
    pub fn set_temperature(&mut self, kelvin: f64) {
        self.temperature = kelvin;
        self.temperature_given = true;
    }

    /// The absolute tolerance of a node: the smaller of the session's `vntol` and its nature's
    /// potential `abstol` (in `node_vntol_overrides`, §6.5.8); a nature can only tighten the
    /// session value (§17.1), and `self.vntol` stands for a node absent from the overrides.
    fn vntol_for(&self, variable: &crate::netlist::AnalogVariable) -> f64 {
        match variable {
            crate::netlist::AnalogVariable::Node(id) => {
                self.node_vntol_overrides.get(id).map_or(self.vntol, |nature| nature.min(self.vntol))
            }
            _ => self.vntol,
        }
    }

    /// The absolute tolerance of a branch unknown and of its row: the smaller of the session's
    /// `abstol` and its nature's flow `abstol` (in `branch_abstol_overrides`); a nature can only
    /// tighten the session value (§17.1).
    fn abstol_for(&self, variable: &crate::netlist::AnalogVariable) -> f64 {
        match variable {
            crate::netlist::AnalogVariable::Branch(id) => self.branch_abstol_overrides.get(id).map_or(self.abstol, |nature| nature.min(self.abstol)),
            _ => self.abstol,
        }
    }

    /// The absolute part of the update test of one unknown.
    fn absolute_of(&self, reference: &crate::netlist::AnalogReference) -> f64 {
        if reference.is_branch() { self.abstol_for(reference.variable()) } else { self.vntol_for(reference.variable()) }
    }

    /// The absolute part of the update test of each unknown of `netlist`, by index.
    pub fn absolute(&self, netlist: &crate::netlist::AnalogNetlist) -> Vec<f64> {
        let mut absolute = vec![0.0; netlist.max_index().map_or(0, |last| last + 1)];
        for reference in netlist.all_references() {
            if let Some(index) = reference.index() {
                absolute[index] = self.absolute_of(reference);
            }
        }
        absolute
    }

    /// These tolerances laid out for the unknowns of `netlist`: what an analysis makes once and every iteration of it reads.
    pub fn of_unknowns(&self, netlist: &AnalogNetlist) -> UnknownTolerances {
        let size = netlist.max_index().map_or(0, |last| last + 1);
        let mut unknowns = UnknownTolerances { relative: self.reltol, update: vec![None; size], residual: vec![f64::INFINITY; size], flow: vec![false; size] };
        for reference in netlist.all_references() {
            let Some(index) = reference.index() else { continue };
            unknowns.residual[index] = self.absolute_of(reference);
            unknowns.flow[index] = reference.is_branch();
            if !self.defined_unknowns.contains(&index) {
                unknowns.update[index] = Some(unknowns.residual[index]);
            }
        }
        unknowns
    }
}

/// The tolerances of each unknown of a circuit, by index.
#[derive(Debug, Clone)]
pub struct UnknownTolerances {
    /// The relative tolerance, the same for all.
    relative: f64,
    /// The absolute part of the update test; `None` for an unknown that is not tested: one the solver defines by its own
    /// equation (§17.1 rule 1).
    update: Vec<Option<f64>>,
    /// The absolute part of the residual test of the unknown's row; infinite for a row of no unknown.
    residual: Vec<f64>,
    /// Whether the unknown is a flow: the only kind the rounding of the defined quantities excuses.
    flow: Vec<bool>,
}

impl UnknownTolerances {
    /// The update test of one unknown: `|new − old| ≤ reltol·max(|old|, |new|) + abs`.
    fn update_within(&self, absolute: Option<f64>, old: f64, new: f64) -> bool {
        absolute.is_none_or(|absolute| (new - old).abs() <= self.relative * old.abs().max(new.abs()) + absolute)
    }

    /// The residual test of one row: `|residual| ≤ abs + reltol·scale`, and one last digit of the `magnitude` of what was
    /// added up for it, which no iteration would hold closer.
    fn residual_within(&self, absolute: f64, residual: f64, scale: f64, magnitude: f64) -> bool {
        !(residual.abs() > absolute + self.relative * scale + f64::EPSILON * magnitude)
    }

    /// The update test of every unknown, which moved from `old_values` to `new_values`.
    pub fn has_converged(&self, old_values: ArrayView1<f64>, new_values: &ArrayView1<f64>) -> bool {
        self.update.iter().zip(old_values).zip(new_values).all(|((absolute, old), new)| self.update_within(*absolute, *old, *new))
    }

    /// Writes to `rounding`, per row, one last digit of the `magnitude` of the rows of the quantities the solver defines by
    /// their own equation, 0 for every other row; whether any is not 0.
    pub fn defined_rounding(&self, magnitude: &[f64], rounding: &mut [f64]) -> bool {
        let mut any = false;
        for ((rounding, magnitude), absolute) in rounding.iter_mut().zip(magnitude).zip(&self.update) {
            *rounding = if absolute.is_none() { f64::EPSILON * magnitude } else { 0.0 };
            any |= *rounding != 0.0;
        }
        any
    }

    /// Whether some unknown of `sums` holds more rounding than its row allows: a sum is exact to one last digit of the
    /// term `before` it was added to, which the row of the unknown, of diagonal 1, holds to its residual test.
    pub fn lost_in_rounding(&self, sums: &[f64], before: &[f64]) -> bool {
        let rows = self.residual.iter().zip(sums).zip(before);
        rows.into_iter().any(|((absolute, sum), term)| !self.residual_within(*absolute, f64::EPSILON * term, sum.abs(), 0.0))
    }

    /// The update test where a flow may move by `rounding` more than its tolerance, one value per unknown; a potential is held
    /// to its own tolerance.
    pub fn has_converged_beyond(&self, old_values: ArrayView1<f64>, new_values: &ArrayView1<f64>, rounding: &[f64]) -> bool {
        let unknowns = self.update.iter().zip(&self.flow).zip(old_values).zip(new_values).zip(rounding);
        unknowns.into_iter().all(|((((absolute, flow), old), new), rounding)| {
            let excused = if *flow { rounding.abs() } else { 0.0 };
            self.update_within(absolute.map(|absolute| absolute + excused), *old, *new)
        })
    }

    /// ngspice `NIconvTest`: every node's current imbalance (and every branch
    /// row's equation residual) must be within tolerance.
    pub fn residual_test(&self, residual: &[f64], scale: &[f64], magnitude: &[f64]) -> bool {
        let rows = self.residual.iter().zip(residual).zip(scale).zip(magnitude);
        rows.into_iter().all(|(((absolute, residual), scale), magnitude)| self.residual_within(*absolute, *residual, *scale, *magnitude))
    }

    /// Whether a Newton iteration has converged, moving from `previous` to `guess`: the update test and the current
    /// residual test (ngspice `NIconvTest`), both. Device limiting is judged apart, by the loop.
    pub fn newton_converged(&self, previous: ArrayView1<f64>, guess: &ArrayView1<f64>, residual: &[f64], scale: &[f64], magnitude: &[f64]) -> bool {
        self.has_converged(previous, guess) && self.residual_test(residual, scale, magnitude)
    }

    /// The unknowns that fail the update test of [`has_converged`](Self::has_converged)
    /// or the residual test of [`residual_test`](Self::residual_test), in index
    /// order: what a Newton exhaustion names (§17.1).
    pub fn failing(&self, old_values: ArrayView1<f64>, new_values: &ArrayView1<f64>, residual: &[f64], scale: &[f64], magnitude: &[f64]) -> Vec<usize> {
        let updates = self.update.iter().zip(old_values).zip(new_values).map(|((absolute, old), new)| self.update_within(*absolute, *old, *new));
        let rows = self.residual.iter().zip(residual).zip(scale).zip(magnitude).map(|(((absolute, residual), scale), magnitude)| self.residual_within(*absolute, *residual, *scale, *magnitude));
        updates.zip(rows).enumerate().filter(|(_, (update, row))| !(*update && *row)).map(|(index, _)| index).collect()
    }
}

/// What the `scale` of a row in the residual test is read from (docs/spec §17.1 rule 2): a property of the solve, set where
/// it is requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowScale {
    /// The largest magnitude among the flows summed in the row: what rule 2 states.
    Flows,
    /// The sum of the magnitudes of the linearized stamps of the row, which lies far above its flows where a slope is steep:
    /// for a solve that starts beside an accepted point.
    Stamps,
}

// ── Policy (mutable, owned by drivers/plan) ────────────────────────────────

/// Convergence tunables the Newton loop consults each solve. Owned by the
/// driver (each analysis solver carries its own), never by the shared
/// immutable `Context` (MD-04). Hosts configure it per analysis.
#[derive(Debug, Clone)]
pub struct Policy {
    /// Maximum Newton iterations per solve.
    pub max_iter: usize,
    /// What the residual test reads the scale of a row from.
    pub row_scale: RowScale,
    /// Diagnostic trace toggles. `Default` seeds them from the
    /// `PIPERINE_TRACE_{GMIN,SRC,TRAN}` env vars — the single env read left;
    /// every trace site reads these typed fields.
    pub trace: TraceFlags,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            max_iter: 500,
            row_scale: RowScale::Flows,
            trace: TraceFlags::from_environment(),
        }
    }
}
