//! Run tolerances and per-analysis convergence tunables: `Tolerances` (immutable
//! per-run numerics plus the convergence tests that read only them) and
//! `Policy` (the mutable convergence tunables a driver owns, MD-04).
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
    /// `has_converged`'s update test and `residual_test`'s residual
    /// check, which is what makes a tighter nature `abstol` *observably*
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
    /// The unknowns that are the rate of a `ddt` state (§17.1 rule 1), by index: the update test leaves them out, since the
    /// rate follows from the state, which it tests, and the residual test holds the row that gives the rate. Empty by default.
    pub rates: std::sync::Arc<std::collections::BTreeSet<usize>>,
}

impl Default for Tolerances {
    fn default() -> Self {
        Self {
            gmin: 1e-12,
            reltol: Self::DEFAULT_RELTOL,
            vntol: 1e-6,
            abstol: Self::DEFAULT_ABSTOL,
            min_resistance: 1e-12,
            trtol: 7.0,
            chgtol: 1e-14,
            temperature: 300.15,
            temperature_given: false,
            gshunt: 0.0,
            node_vntol_overrides: std::sync::Arc::new(std::collections::HashMap::new()),
            branch_abstol_overrides: std::sync::Arc::new(std::collections::HashMap::new()),
            rates: std::sync::Arc::new(std::collections::BTreeSet::new()),
        }
    }
}

impl Tolerances {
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

    /// The update test of one unknown: `|new − old| ≤ reltol·max(|old|, |new|) + abs`; the rate of a `ddt` state is not tested.
    fn update_within(&self, reference: &crate::netlist::AnalogReference, old_v: f64, new_v: f64) -> bool {
        if reference.index().is_some_and(|index| self.rates.contains(&index)) {
            return true;
        }
        let abs_limit = self.absolute_of(reference);
        let magnitude = old_v.abs().max(new_v.abs());
        let allowed_error = self.reltol * magnitude + abs_limit;
        (new_v - old_v).abs() <= allowed_error
    }

    /// The residual test of one row: `|residual| ≤ abs + reltol·scale`.
    fn residual_within(&self, reference: &crate::netlist::AnalogReference, residual: f64, scale: f64) -> bool {
        let abs_limit = if reference.variable().is_branch() {
            self.abstol_for(reference.variable())
        } else {
            self.vntol_for(reference.variable())
        };
        !(residual.abs() > abs_limit + self.reltol * scale)
    }

    /// The convergence test that used to be `Context::has_converged` — moved
    /// here because it only reads tolerance fields. Same logic, same output.
    pub fn has_converged(
        &self,
        old_values_opt: Option<ArrayView1<f64>>,
        new_values: &ArrayView1<f64>,
        netlist: &AnalogNetlist,
    ) -> bool {
        let Some(old_values) = old_values_opt else { return false; };

        netlist
            .all_references()
            .iter()
            .filter_map(|reference| reference.index().map(|index| (reference, index)))
            .all(|(reference, index)| {
                if index >= old_values.len() || index >= new_values.len() {
                    return true;
                }

                self.update_within(reference, old_values[index], new_values[index])
            })
    }

    /// ngspice `NIconvTest`: every node's current imbalance (and every branch
    /// row's equation residual) must be within tolerance.
    pub fn residual_test(
        &self,
        netlist: &AnalogNetlist,
        residual: &[f64],
        scale: &[f64],
    ) -> bool {
        use crate::math::linear::AsIndex;
        for r in netlist.all_references() {
            let Some(i) = r.as_index() else { continue };
            if i >= residual.len() {
                continue;
            }
            if !self.residual_within(r, residual[i], scale[i]) {
                return false;
            }
        }
        true
    }

    /// Whether a Newton iteration has converged, moving from `previous` to `guess`: the update test and the current
    /// residual test (ngspice `NIconvTest`), both. Device limiting is judged apart, by the loop.
    pub fn newton_converged(
        &self,
        previous: Option<ArrayView1<f64>>,
        guess: &ArrayView1<f64>,
        netlist: &AnalogNetlist,
        residual: &[f64],
        scale: &[f64],
    ) -> bool {
        self.has_converged(previous, guess, netlist) && self.residual_test(netlist, residual, scale)
    }

    /// The unknowns that fail the update test of [`has_converged`](Self::has_converged)
    /// or the residual test of [`residual_test`](Self::residual_test), in index
    /// order: what a Newton exhaustion names (§17.1).
    pub fn failing(
        &self,
        old_values: ArrayView1<f64>,
        new_values: &ArrayView1<f64>,
        netlist: &AnalogNetlist,
        residual: &[f64],
        scale: &[f64],
    ) -> Vec<usize> {
        use crate::math::linear::AsIndex;
        let mut failing: Vec<usize> = netlist
            .all_references()
            .into_iter()
            .filter_map(|reference| {
                let i = reference.as_index()?;
                let update_fails = i < old_values.len()
                    && i < new_values.len()
                    && !self.update_within(reference, old_values[i], new_values[i]);
                let residual_fails = i < residual.len()
                    && i < scale.len()
                    && !self.residual_within(reference, residual[i], scale[i]);
                (update_fails || residual_fails).then_some(i)
            })
            .collect();
        failing.sort_unstable();
        failing
    }
}

// ── Policy (mutable, owned by drivers/plan) ────────────────────────────────

/// Convergence tunables the Newton loop consults each solve. Owned by the
/// driver (each analysis solver carries its own), never by the shared
/// immutable `Context` (MD-04). Hosts configure it per analysis.
#[derive(Debug, Clone)]
pub struct Policy {
    /// Maximum Newton iterations per solve.
    pub max_iter: usize,
    /// Diagnostic trace toggles. `Default` seeds them from the
    /// `PIPERINE_TRACE_{GMIN,SRC,TRAN}` env vars — the single env read left;
    /// every trace site reads these typed fields.
    pub trace: TraceFlags,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            max_iter: 500,
            trace: TraceFlags::from_environment(),
        }
    }
}
