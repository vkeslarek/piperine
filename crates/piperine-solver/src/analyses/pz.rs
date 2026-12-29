//! Pole-zero analysis (`.pz`) — poles and zeros of a circuit's linearized
//! input→output transfer function, via a generalized eigenvalue problem on
//! the `(G, C)` MNA pencil (`design.md` Algorithm 2).
//!
//! **Descriptor system.** The circuit linearized at the DC operating point is
//! `C·(dx/dt) = −G·x + b·u`, `y = lᵀ·x`, with `G` the real DC Jacobian and
//! `C` the reactive (charge/flux) matrix. Its transfer function is
//! `H(s) = lᵀ(sC + G)⁻¹b`.
//!
//! **The pencil.** Every Piperine AC stamp is affine in `jω`: `Y(jω) = G + jω·C`, but those of a `delay` and of a
//! `convolve`, whose responses are no ratio of polynomials (§16.2): one on the way from the input to the output is refused by name,
//! and one that is not is left out. Both matrices are read from the sweep's own system at one probe, and a second probe far from it
//! guards the assumption: a stamp that is *not* affine in `jω` (a value that reads `freq()`) fails the comparison, and the analysis
//! fails loud (`LinearizedCircuit::pencil`).
//!
//! **Poles.** The finite generalized eigenvalues of `(−G, C)`. The roots "at
//! infinity" of a singular `C` (fewer dynamic states than nodes) are taken out
//! before any root is computed ([`DescriptorPencil`]). A circuit with no reactive elements has no finite poles at all,
//! which fails loud rather than returning an empty success.
//!
//! **Zeros.** The finite generalized eigenvalues of the bordered
//! `(n+1)×(n+1)` Rosenbrock system pencil `([−G, b; lᵀ, 0], [C, 0; 0, 0])` —
//! the textbook transmission-zero definition, exact (no root-search
//! heuristic). An empty zero set is a legitimate answer, unlike poles.

use piperine_abi::shape::specification::LinkageKind;
use piperine_analog_solver::netlist::{AnalogVariable, NodeIdentifier};
use crate::analyses::transfer_input::{ResolvedTransferInput, ResolvedTransferOutput, TransferInput};
use crate::analyses::AnalysisContext;
use crate::analyses::adapters::HostHooks;
use crate::analyses::pencil::DescriptorPencil;
use crate::analyses::small_signal::{LinearizedCircuit, SmallSignalPencil, TransferPath};
use std::marker::PhantomData;

use crate::circuit::instance::CircuitInstance;
use piperine_analog_solver::error::{AnalogError, SolverDomain};

use ndarray::Array2;
use num_complex::Complex;

// ── request/state ────────────────────────────────────────────────────────

/// Pole-zero analysis options: the input excitation and the output
/// measurement defining the transfer function whose poles/zeros are wanted.
/// Same shape as [`TransferFunctionAnalysisOptions`](crate::analyses::tf::TransferFunctionAnalysisOptions).
#[derive(Clone, Debug)]
pub struct PoleZeroOptions {
    /// The input source: a voltage source's branch, or a current source's two nodes. The excitation column `b` gets a unit entry on
    /// the branch row, or -1 and +1 on the two node rows.
    pub input: TransferInput,
    /// Output variable: `AnalogVariable::Node` for `V(out)` or
    /// `AnalogVariable::Branch` for a branch current.
    pub output: AnalogVariable,
    /// Reference node for a differential voltage output
    /// (`V(output) − V(output_ref)`); `None` measures single-ended (GND ref).
    pub output_ref: Option<NodeIdentifier>,
}

// ── driver ───────────────────────────────────────────────────────────────

/// Pole-zero solver: extracts the `(G, C)` descriptor-system pencil at the DC
/// operating point, then computes poles ([`Self::poles`]) and zeros
/// ([`Self::zeros`]) as generalized eigenvalues of that pencil.
pub struct PoleZeroSolver<'a> {
    // The exclusive borrow is the point, and nothing reads it: `new` extracts the
    // whole `(G, C)` pencil up front, so holding the borrow here is what stops
    // a caller mutating the circuit out from under a pole/zero computation.
    circuit_borrow: PhantomData<&'a mut CircuitInstance>,
    size: usize,
    conductance_matrix: Array2<f64>,
    capacitance_matrix: Array2<f64>,
    input: ResolvedTransferInput,
    output: ResolvedTransferOutput,
}

impl<'a> PoleZeroSolver<'a> {
    /// Builds the solver: solves the DC operating point, resolves the
    /// input/output references, and extracts the dense `(G, C)` pencil (with the linearity guard). Fails loud when the input/output
    /// are not found in the circuit, or when a device's AC stamp is not
    /// affine in `jω`.
    pub fn new(
        circuit: &'a mut CircuitInstance,
        options: PoleZeroOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<Self> {
        Self::observed_by(circuit, options, context, Default::default())
    }

    /// As [`new`](Self::new), the operating point delivered to the host's sink of `host`, as an `ac` run delivers its own.
    pub(crate) fn observed_by(
        circuit: &'a mut CircuitInstance,
        options: PoleZeroOptions,
        context: AnalysisContext,
        host: HostHooks<'_>,
    ) -> crate::circuit::result::Result<Self> {
        // the models see `Ac` (§16.3)
        let small_signal = LinearizedCircuit::around_operating_point(circuit, &context, LinkageKind::AnalysisAc, Vec::new(), host)?;
        let input = options.input.resolve(circuit.netlist(), SolverDomain::Pz)?;
        let output = ResolvedTransferOutput::resolve(circuit.netlist(), &options.output, options.output_ref.as_ref(), SolverDomain::Pz)?;
        let SmallSignalPencil { conductance, capacitance } = small_signal.pencil(circuit, SolverDomain::Pz, &TransferPath::new(&input.rows(), &output.rows()))?;
        Ok(Self { circuit_borrow: PhantomData, size: small_signal.size(), conductance_matrix: conductance, capacitance_matrix: capacitance, input, output })
    }

    /// The real part `G` of the small-signal matrix (n×n), read-only — exposed for testing and
    /// diagnostics.
    pub fn conductance_matrix(&self) -> &Array2<f64> {
        &self.conductance_matrix
    }

    /// The reactive matrix `C` (n×n), read-only.
    pub fn capacitance_matrix(&self) -> &Array2<f64> {
        &self.capacitance_matrix
    }

    /// The system size `n` (number of MNA unknowns).
    pub fn size(&self) -> usize {
        self.size
    }

    /// Poles of `H(s) = lᵀ(sC + G)⁻¹b`: the finite generalized eigenvalues of
    /// `(−G, C)`, infinite eigenvalues filtered (singular `C` — fewer
    /// dynamic states than nodes), real/conjugate-paired. A circuit
    /// with no reactive elements has no finite poles at all — that is a
    /// fail-loud condition, not an empty success.
    pub fn poles(&self) -> crate::circuit::result::Result<Vec<Complex<f64>>> {
        let neg_g = self.conductance_matrix.mapv(|v| -v);
        let roots = Self::finite_generalized_eigenvalues(&neg_g, &self.capacitance_matrix)?;
        if roots.is_empty() {
            return Err(AnalogError::simple(
                SolverDomain::Pz,
                "circuit has no reactive elements (C is structurally zero) — no finite poles exist",
            ));
        }
        Ok(roots)
    }

    /// Transmission zeros of `H(s) = lᵀ(sC + G)⁻¹b`: the finite generalized
    /// eigenvalues of the bordered `(n+1)×(n+1)` Rosenbrock system pencil
    /// ```text
    /// A' = [ −G   b ]      B' = [ C   0 ]
    ///      [  lᵀ  0 ]           [ 0   0 ]
    /// ```
    /// `b` is a unit excitation at the input branch's row; `l` is a unit
    /// selector at the output's row (minus a unit at the differential
    /// reference's row, when one is given). Unlike [`Self::poles`], an empty
    /// zero set is a legitimate answer (e.g. a plain RC low-pass has no
    /// transmission zero) — not a fail-loud condition.
    pub fn zeros(&self) -> crate::circuit::result::Result<Vec<Complex<f64>>> {
        let n = self.size;
        let bordered = n + 1;
        let mut a = Array2::<f64>::zeros((bordered, bordered));
        let mut b = Array2::<f64>::zeros((bordered, bordered));
        for i in 0..n {
            for j in 0..n {
                a[[i, j]] = -self.conductance_matrix[[i, j]];
                b[[i, j]] = self.capacitance_matrix[[i, j]];
            }
        }
        for (row, value) in self.input.rows() {
            a[[row, n]] += value;
        }
        for (row, sign) in self.output.rows() {
            a[[n, row]] += sign;
        }
        Self::finite_generalized_eigenvalues(&a, &b)
    }

    /// The finite roots of `det(s·b − a)`, near-real ones snapped to the real axis, sorted by `(Re, Im)`, which keeps the two of
    /// a conjugate pair adjacent.
    fn finite_generalized_eigenvalues(a: &Array2<f64>, b: &Array2<f64>) -> crate::circuit::result::Result<Vec<Complex<f64>>> {
        const TOL_REAL: f64 = 1e-9;
        if a.iter().chain(b.iter()).any(|entry| !entry.is_finite()) {
            return Err(AnalogError::simple(
                SolverDomain::Pz,
                "the pencil holds an infinite or undefined entry, so its poles and zeros are undefined",
            ));
        }
        let mut roots = DescriptorPencil::new(a, b).finite_roots()?;
        for root in &mut roots {
            if root.im.abs() < TOL_REAL * root.norm().max(1.0) {
                root.im = 0.0;
            }
        }
        roots.sort_by(|x, y| x.re.total_cmp(&y.re).then(x.im.total_cmp(&y.im)));
        Ok(roots)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piperine_analog_solver::netlist::{AnalogReference, BranchIdentifier, NodeIdentifier};
    use crate::analyses::test_devices::AnalysisDevices;
    use crate::circuit::builder::CircuitBuilder;
    use crate::circuit::instance::CircuitInstance;

    

    /// The circuits the pole-zero tests solve.
    struct PoleZeroCircuits;

    impl PoleZeroCircuits {
        /// `v1(in,gnd) --R-- out --C-- gnd`: a source-driven single-pole RC
        /// low-pass — `.pz`'s canonical single-pole worked example. `V(in)` is
        /// pinned by the ideal source, so `H(s) = V(out)/V(in) = 1/(RCs + 1)`,
        /// pole at `s = −1/(RC)`.
        fn rc_circuit_with_source(r: f64, c: f64) -> (CircuitInstance, PoleZeroOptions) {
            let mut b = CircuitBuilder::new("rc");
            let n_in = b.node("n0");
            let n_out = b.node("n1");
            let gnd = b.ground();
            AnalysisDevices::voltage_source(&mut b, "v1", &n_in, &gnd, 1.0);
            AnalysisDevices::resistor(&mut b, "r", &n_in, &n_out, r);
            AnalysisDevices::capacitor(&mut b, "c", &n_out, &gnd, c);
            let circuit = b.build().unwrap();
            let options = PoleZeroOptions {
                input: TransferInput::Voltage(BranchIdentifier::new("v1", "f")),
                output: AnalogVariable::Node(NodeIdentifier::Anonymous(1)),
                output_ref: None,
            };
            (circuit, options)
        }

        /// `v1(in,gnd) --R-- a --L-- b --C-- gnd`: a source-driven series RLC —
        /// `.pz`'s canonical complex-conjugate-pair worked example, poles at
        /// `−R/(2L) ± j·sqrt(1/(LC) − (R/(2L))²)`.
        fn rlc_circuit_with_source(r: f64, l: f64, c: f64) -> (CircuitInstance, PoleZeroOptions) {
            let mut b = CircuitBuilder::new("rlc");
            let n_in = b.node("n0");
            let n_a = b.node("n1");
            let n_b = b.node("n2");
            let gnd = b.ground();
            AnalysisDevices::voltage_source(&mut b, "v1", &n_in, &gnd, 1.0);
            AnalysisDevices::resistor(&mut b, "r", &n_in, &n_a, r);
            AnalysisDevices::inductor(&mut b, "l1", &n_a, &n_b, l);
            AnalysisDevices::capacitor(&mut b, "c", &n_b, &gnd, c);
            let circuit = b.build().unwrap();
            let options = PoleZeroOptions {
                input: TransferInput::Voltage(BranchIdentifier::new("v1", "f")),
                output: AnalogVariable::Node(NodeIdentifier::Anonymous(2)),
                output_ref: None,
            };
            (circuit, options)
        }

        /// `v1(in,gnd) --R-- gnd`: a purely resistive network (no reactive
        /// element anywhere) — `.pz`'s fail-loud worked example.
        fn resistor_only_circuit(r: f64) -> (CircuitInstance, PoleZeroOptions) {
            let mut b = CircuitBuilder::new("ronly");
            let n_in = b.node("n0");
            let gnd = b.ground();
            AnalysisDevices::voltage_source(&mut b, "v1", &n_in, &gnd, 1.0);
            AnalysisDevices::resistor(&mut b, "r", &n_in, &gnd, r);
            let circuit = b.build().unwrap();
            let options = PoleZeroOptions {
                input: TransferInput::Voltage(BranchIdentifier::new("v1", "f")),
                output: AnalogVariable::Node(NodeIdentifier::Anonymous(0)),
                output_ref: None,
            };
            (circuit, options)
        }

        /// `v1(in,gnd) --R1‖C-- out --R2-- gnd`: a lead/lag network — `R1` and
        /// `C` in parallel between `in` and `out`, `R2` from `out` to gnd.
        /// `H(s) = (1/R1 + sC) / (1/R1 + 1/R2 + sC)`: zero at `s = −1/(R1·C)`,
        /// pole at `s = −1/((R1‖R2)·C)` — `.pz`'s canonical worked example with
        /// a known finite zero.
        fn lag_network_circuit(r1: f64, r2: f64, c: f64) -> (CircuitInstance, PoleZeroOptions) {
            let mut b = CircuitBuilder::new("lag");
            let n_in = b.node("n0");
            let n_out = b.node("n1");
            let gnd = b.ground();
            AnalysisDevices::voltage_source(&mut b, "v1", &n_in, &gnd, 1.0);
            AnalysisDevices::resistor(&mut b, "r1", &n_in, &n_out, r1);
            AnalysisDevices::capacitor(&mut b, "c", &n_in, &n_out, c);
            AnalysisDevices::resistor(&mut b, "r2", &n_out, &gnd, r2);
            let circuit = b.build().unwrap();
            let options = PoleZeroOptions {
                input: TransferInput::Voltage(BranchIdentifier::new("v1", "f")),
                output: AnalogVariable::Node(NodeIdentifier::Anonymous(1)),
                output_ref: None,
            };
            (circuit, options)
        }

        /// `in --Rin-- gnd`, `in --R-- out`, `out --C-- gnd`: a 2-unknown RC
        /// network with a well-posed (nonsingular) DC point and a clean,
        /// hand-computable `(G, C)` pencil.
        fn rc_circuit(r_in: f64, r: f64, c: f64) -> (CircuitInstance, AnalogReference, AnalogReference) {
            let mut b = CircuitBuilder::new("rc");
            let n_in = b.node("n0");
            let n_out = b.node("n1");
            let gnd = b.ground();
            AnalysisDevices::resistor(&mut b, "rin", &n_in, &gnd, r_in);
            AnalysisDevices::resistor(&mut b, "r", &n_in, &n_out, r);
            AnalysisDevices::capacitor(&mut b, "c", &n_out, &gnd, c);
            let circuit = b.build().unwrap();
            (circuit, n_in, n_out)
        }
    }





    #[test]
    fn assembles_known_two_by_two_conductance_and_capacitance_matrices_on_an_rc_network() {
        let (mut circuit, n_in, n_out) = PoleZeroCircuits::rc_circuit(2000.0, 1000.0, 1e-6);
        let context = AnalysisContext::default();
        circuit.setup_all(&context).unwrap();
        let small_signal = LinearizedCircuit::around_operating_point(&mut circuit, &context, LinkageKind::AnalysisAc, Vec::new(), HostHooks::default()).unwrap();
        assert_eq!(small_signal.size(), 2);

        let SmallSignalPencil { conductance: g, capacitance: c } = small_signal.pencil(&mut circuit, SolverDomain::Pz, &TransferPath::new(&[], &[])).expect("linear AC stamps");

        let i_in = n_in.index().unwrap();
        let i_out = n_out.index().unwrap();

        let g_in_in = 1.0 / 2000.0 + 1.0 / 1000.0;
        let g_cross = -1.0 / 1000.0;
        let g_out_out = 1.0 / 1000.0;
        assert!((g[[i_in, i_in]] - g_in_in).abs() < 1e-9, "G[in,in] = {}", g[[i_in, i_in]]);
        assert!((g[[i_in, i_out]] - g_cross).abs() < 1e-9);
        assert!((g[[i_out, i_in]] - g_cross).abs() < 1e-9);
        assert!((g[[i_out, i_out]] - g_out_out).abs() < 1e-9, "G[out,out] = {}", g[[i_out, i_out]]);

        assert!((c[[i_out, i_out]] - 1e-6).abs() < 1e-15, "C[out,out] = {}", c[[i_out, i_out]]);
        assert!(c[[i_in, i_in]].abs() < 1e-15, "C[in,in] should be 0 (no reactance there)");
        assert!(c[[i_in, i_out]].abs() < 1e-15);
    }

    #[test]
    fn frequency_nonlinear_ac_stamp_fails_loud_pz06() {
        let mut b = CircuitBuilder::new("bad");
        let n1 = b.node("n0");
        let n2 = b.node("n1");
        let gnd = b.ground();
        AnalysisDevices::resistor(&mut b, "r1", &n1, &gnd, 1000.0);
        AnalysisDevices::resistor(&mut b, "r2", &n2, &gnd, 1000.0);
        AnalysisDevices::frequency_nonlinear(&mut b, "bad", &n1, &n2, 1.0);
        let mut circuit = b.build().unwrap();
        let context = AnalysisContext::default();
        circuit.setup_all(&context).unwrap();
        let small_signal = LinearizedCircuit::around_operating_point(&mut circuit, &context, LinkageKind::AnalysisAc, Vec::new(), HostHooks::default()).unwrap();

        let result = small_signal.pencil(&mut circuit, SolverDomain::Pz, &TransferPath::new(&[], &[]));
        assert!(result.is_err(), "frequency-nonlinear AC stamp must fail loud (PZ-06)");
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("not affine in jω"), "error should name the linearity guard: {msg}");
    }

    // ── poles ────────────────────────────────────────────────

    #[test]
    fn rc_low_pass_has_one_real_pole_at_minus_one_over_rc() {
        let (mut circuit, options) = PoleZeroCircuits::rc_circuit_with_source(1000.0, 1e-6);
        let solver = PoleZeroSolver::new(&mut circuit, options, AnalysisContext::default()).unwrap();
        let poles = solver.poles().expect("RC has one finite pole");

        assert_eq!(poles.len(), 1, "RC low-pass should have exactly one finite pole: {poles:?}");
        let expected = -1.0 / (1000.0 * 1e-6); // -1000 rad/s
        assert!(poles[0].im == 0.0, "pole should be snapped real: {:?}", poles[0]);
        let rel_err = (poles[0].re - expected).abs() / expected.abs();
        assert!(rel_err < 1e-6, "pole = {:?}, expected {expected}, rel_err = {rel_err}", poles[0]);
    }

    #[test]
    fn series_rlc_has_complex_conjugate_pole_pair() {
        let (r, l, c) = (10.0, 1e-3, 1e-6);
        let (mut circuit, options) = PoleZeroCircuits::rlc_circuit_with_source(r, l, c);
        let solver = PoleZeroSolver::new(&mut circuit, options, AnalysisContext::default()).unwrap();
        let poles = solver.poles().expect("series RLC has a conjugate pole pair");

        assert_eq!(poles.len(), 2, "series RLC should have exactly two finite poles: {poles:?}");
        let sigma = -r / (2.0 * l);
        let omega_d = (1.0 / (l * c) - (r / (2.0 * l)).powi(2)).sqrt();

        // Sorted by (Re, Im): the negative-imaginary root comes first.
        let (p_minus, p_plus) = (poles[0], poles[1]);
        assert!(p_minus.im < 0.0 && p_plus.im > 0.0, "expected a conjugate pair: {poles:?}");
        assert!((p_minus.re - sigma).abs() / sigma.abs() < 1e-6, "Re(pole) = {}, expected {sigma}", p_minus.re);
        assert!((p_plus.re - sigma).abs() / sigma.abs() < 1e-6);
        assert!(
            (p_plus.im - omega_d).abs() / omega_d < 1e-6,
            "Im(pole) = {}, expected {omega_d}",
            p_plus.im
        );
        assert!((p_minus.im + omega_d).abs() / omega_d < 1e-6, "conjugate: Im = {}", p_minus.im);
    }

    #[test]
    fn resistor_only_circuit_fails_loud_pz05() {
        let (mut circuit, options) = PoleZeroCircuits::resistor_only_circuit(1000.0);
        let solver = PoleZeroSolver::new(&mut circuit, options, AnalysisContext::default()).unwrap();
        let result = solver.poles();
        assert!(result.is_err(), "a purely resistive network has no finite poles (PZ-05)");
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("no reactive elements") || msg.contains("no finite poles"), "{msg}");
    }

    // ── T5: zeros via Rosenbrock pencil ─────────────────────────────────

    #[test]
    fn lag_network_has_the_known_pole_and_zero() {
        let (r1, r2, c) = (1000.0, 2000.0, 1e-6);
        let (mut circuit, options) = PoleZeroCircuits::lag_network_circuit(r1, r2, c);
        let solver = PoleZeroSolver::new(&mut circuit, options, AnalysisContext::default()).unwrap();

        let poles = solver.poles().expect("lag network has one finite pole");
        let r_parallel = 1.0 / (1.0 / r1 + 1.0 / r2);
        let expected_pole = -1.0 / (r_parallel * c);
        assert_eq!(poles.len(), 1, "expected exactly one finite pole: {poles:?}");
        assert!(poles[0].im == 0.0, "pole should be real: {:?}", poles[0]);
        assert!(
            (poles[0].re - expected_pole).abs() / expected_pole.abs() < 1e-6,
            "pole = {:?}, expected {expected_pole}",
            poles[0]
        );

        let zeros = solver.zeros().expect("Rosenbrock pencil solves");
        let expected_zero = -1.0 / (r1 * c);
        assert_eq!(zeros.len(), 1, "expected exactly one finite zero: {zeros:?}");
        assert!(zeros[0].im == 0.0, "zero should be real: {:?}", zeros[0]);
        assert!(
            (zeros[0].re - expected_zero).abs() / expected_zero.abs() < 1e-6,
            "zero = {:?}, expected {expected_zero}",
            zeros[0]
        );
    }

    #[test]
    fn rc_low_pass_has_no_transmission_zero() {
        // A plain RC low-pass has one pole and no finite zero — zeros() must
        // return an empty (not an error) result, unlike poles().
        let (mut circuit, options) = PoleZeroCircuits::rc_circuit_with_source(1000.0, 1e-6);
        let solver = PoleZeroSolver::new(&mut circuit, options, AnalysisContext::default()).unwrap();
        let zeros = solver.zeros().expect("empty zero set is a legitimate answer, not an error");
        assert!(zeros.is_empty(), "RC low-pass should have no finite transmission zero: {zeros:?}");
    }

    #[test]
    fn finite_generalized_eigenvalues_pairs_conjugates() {
        // Shared by both poles() and zeros() (PZ-03): a hand-built pencil
        // with B = I reduces to a plain eigenvalue problem. Char. poly of
        // [[0,1],[-1,-1]] is λ² + λ + 1 = 0 -> λ = -1/2 ± j·√3/2, the
        // textbook complex-conjugate pair, beside a decoupled real root.
        AnalysisContext::initialize_global();
        let a = ndarray::arr2(&[[0.0, 1.0, 0.0], [-1.0, -1.0, 0.0], [0.0, 0.0, -5.0]]);
        let b = ndarray::arr2(&[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        let roots = PoleZeroSolver::finite_generalized_eigenvalues(&a, &b).unwrap();

        // Sorted by (Re, Im): the decoupled real root (-5) comes first, then
        // the conjugate pair (negative-imaginary member first).
        assert_eq!(roots.len(), 3, "{roots:?}");
        assert!((roots[0].re - (-5.0)).abs() < 1e-9 && roots[0].im == 0.0, "real root: {:?}", roots[0]);

        let (p_minus, p_plus) = (roots[1], roots[2]);
        assert!(p_minus.im < 0.0 && p_plus.im > 0.0, "expected a sorted conjugate pair: {roots:?}");
        let (expected_re, expected_im) = (-0.5, (3.0_f64).sqrt() / 2.0);
        assert!((p_minus.re - expected_re).abs() < 1e-9, "Re(root) = {}, expected {expected_re}", p_minus.re);
        assert!((p_plus.re - expected_re).abs() < 1e-9, "Re(root) = {}, expected {expected_re}", p_plus.re);
        assert!((p_plus.im - expected_im).abs() < 1e-9);
        assert!((p_minus.im + expected_im).abs() < 1e-9, "not a conjugate pair: {roots:?}");
    }

    #[test]
    fn finite_generalized_eigenvalues_snaps_real_roots() {
        // Shared by both poles() and zeros() (PZ-03): a real diagonal
        // pencil's roots must land exactly on the real axis (im == 0.0),
        // not with the solver's floating-point noise in the imaginary part.
        AnalysisContext::initialize_global();
        let a = ndarray::arr2(&[[-2.0, 0.0], [0.0, -3.0]]);
        let b = ndarray::arr2(&[[1.0, 0.0], [0.0, 1.0]]);
        let roots = PoleZeroSolver::finite_generalized_eigenvalues(&a, &b).unwrap();

        assert_eq!(roots.len(), 2, "{roots:?}");
        for r in &roots {
            assert_eq!(r.im, 0.0, "expected exact real snap: {r:?}");
        }
        let mut re: Vec<f64> = roots.iter().map(|r| r.re).collect();
        re.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!((re[0] - (-3.0)).abs() < 1e-9);
        assert!((re[1] - (-2.0)).abs() < 1e-9);
    }

    #[test]
    fn a_pencil_of_one_or_two_rows_has_its_roots() {
        // one unknown (`-g/c` of one node), and the two of `λ² + λ + 1`, a conjugate pair, with no row beside them
        AnalysisContext::initialize_global();
        let one = PoleZeroSolver::finite_generalized_eigenvalues(&ndarray::arr2(&[[-1e-3]]), &ndarray::arr2(&[[1e-6]])).unwrap();
        assert!(one.len() == 1 && (one[0].re + 1e3).abs() < 1e-9 && one[0].im == 0.0, "{one:?}");
        let pair = PoleZeroSolver::finite_generalized_eigenvalues(&ndarray::arr2(&[[0.0, 1.0], [-1.0, -1.0]]), &ndarray::arr2(&[[1.0, 0.0], [0.0, 1.0]])).unwrap();
        assert_eq!(pair.len(), 2, "{pair:?}");
        for (root, imaginary) in pair.iter().zip([-0.75f64.sqrt(), 0.75f64.sqrt()]) {
            assert!((root.re + 0.5).abs() < 1e-9 && (root.im - imaginary).abs() < 1e-9, "{pair:?}");
        }
    }

    #[test]
    fn a_matrix_with_an_infinite_entry_is_refused() {
        AnalysisContext::initialize_global();
        let a = ndarray::arr2(&[[-2.0, 0.0], [0.0, f64::INFINITY]]);
        let b = ndarray::arr2(&[[1.0, 0.0], [0.0, 1.0]]);
        match PoleZeroSolver::finite_generalized_eigenvalues(&a, &b) {
            Err(AnalogError::Simple { domain: SolverDomain::Pz, detail }) => assert!(detail.contains("infinite"), "{detail}"),
            other => panic!("an infinite entry is refused in the Pz domain: {other:?}"),
        }
    }
}
