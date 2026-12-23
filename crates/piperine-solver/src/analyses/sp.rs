//! N-port scattering-parameter analysis (`.sp`) — per-frequency Thévenin-
//! source-behind-`z0` port excitation over the AC-linearized circuit, with
//! Kurokawa power-wave normalization (`design.md` Algorithm 3).
//! **Ports are analysis-time, not authored.** Each port (a node, a
//! reference impedance `z0`, a 1-based `num`) is an [`SpPort`] value the host
//! gives the analysis — no stdlib device, no `IS_PORT` capability, no
//! attribute in the source. The `.sp` driver itself adds the `z0` termination
//! and the switchable excitation for the duration of the analysis.
//! **Operating point.** The circuit is linearized about the operating point it
//! has with every port terminated: the conductance `1/z0` of each port goes
//! from its node to ground in the operating point too, so a bias current into
//! a port's node flows through that port's termination, and a node only
//! capacitors reach has a defined potential.
//! **Per-frequency algorithm.** For every driven port `j` (all others left
//! matched by their own `z0` termination):
//! 1. Assemble `Y(jω)` from every device's `load_ac` stamp, plus a `1/z0`
//!    conductance stamp at each port's node (the termination). The devices'
//!    `ac_stim` is left out: the port is the only stimulus (§14.3.3).
//! 2. Drive port `j` with a 1V Thévenin source behind `z0_j`. Its Norton
//!    equivalent — a `1/z0_j` current injection at the port's node — needs
//!    no new branch unknown, so this reuses the plain AC complex solve
//!    (`Y·V = I`) unchanged.
//! 3. Power waves (Kurokawa, real `z0`):
//!    `a_i = (V_i + z0_i·I_i) / (2·√z0_i)`,
//!    `b_i = (V_i − z0_i·I_i) / (2·√z0_i)`,
//!    with the current *into* the network at port `i`, `I_i = (E_i − V_i)/z0_i`
//!    (`E_j = 1`, `E_{i≠j} = 0`). With only port `j` driven, `a_j` is the
//!    constant `1/(2√z0_j)` and `a_{i≠j} = 0`, so `S_ij = b_i / a_j` — no fragile current bookkeeping, only node voltages already
//!    solved for.
//! 4. Repeat for every `j`, filling column `j` of `S`.

use piperine_abi::shape::specification::LinkageKind;
use piperine_analog_solver::netlist::{AnalogReference, AnalogVariable, NodeIdentifier};
use crate::analyses::AnalysisContext;
use crate::analyses::adapters::HostHooks;
use crate::analyses::ac::AcSweepAnalysisOptions;
use crate::analyses::dc::{DcSolver, PortTermination};
use crate::circuit::instance::CircuitInstance;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_analog_solver::math::circular_array::CircularArrayBuffer2;
use piperine_analog_solver::math::linear::Stamp;
use piperine_analog_solver::math::newton_raphson::{NewtonRaphsonSolver, NonLinearSystem};
use crate::prelude::DcAnalysisResult;
use crate::circuit::result::SpResult;

use ndarray::{Array1, Array2};
use num_complex::Complex;

// ── request/state ────────────────────────────────────────────────────────

/// One `.sp` port declaration: the node it sits on, its reference impedance,
/// and its 1-based port number. The host builds one per port and passes them to the analysis.
#[derive(Clone, Debug)]
pub struct SpPort {
    /// One-based port number.
    pub number: usize,
    /// Circuit node where the port is connected.
    pub node: NodeIdentifier,
    /// Port termination and power-wave reference impedance in ohms.
    pub reference_impedance: f64,
}

/// `.sp` analysis options: the ports (in the order the `S` matrix indexes
/// them) and the frequency sweep.
#[derive(Clone, Debug)]
pub struct SpOptions {
    /// Ports in scattering matrix index order.
    pub ports: Vec<SpPort>,
    /// Frequencies at which the scattering matrix is solved.
    pub sweep: AcSweepAnalysisOptions,
}

/// One resolved port: its declared spec plus the netlist reference its node
/// maps to.
struct ResolvedPort {
    spec: SpPort,
    reference: AnalogReference,
}

impl ResolvedPort {
    /// The port's termination at the operating point: `1/z0` from its node to ground.
    fn termination(&self) -> PortTermination {
        PortTermination { node: self.reference.clone(), conductance: 1.0 / self.spec.reference_impedance }
    }
}

// ── driver ───────────────────────────────────────────────────────────────

/// The linearized `.sp` system: device AC stamps plus every port's `z0`
/// termination, with a `1/z0` current injection at whichever port is
/// currently driven (the Norton equivalent of a 1V Thévenin source behind `z0`, 's "practical stamping").
struct SpSystem<'a> {
    circuit: &'a mut CircuitInstance,
    context: AnalysisContext,
    dc_point: DcAnalysisResult,
    frequency: f64,
    ports: Vec<AnalogReference>,
    reference_impedance: Vec<f64>,
    driven: usize,
}

impl<'a> NonLinearSystem<AnalogReference, Complex<f64>> for SpSystem<'a> {
    fn assemble(
        &mut self,
        _state: &CircularArrayBuffer2<Complex<f64>>,
    ) -> crate::circuit::result::Result<Vec<Stamp<AnalogReference, Complex<f64>>>> {
        let mut stamps = Vec::new();
        let op = crate::analyses::ac::AcSystem::operating_vector(self.circuit, &self.dc_point);
        let amb = piperine_analog_solver::device::SolveEnvironment {
            time: 0.0,
            frequency: self.frequency,
            is_static: false,
            equilibrium: false,
            gmin: self.context.tolerances.gmin,
            source_scale: 1.0,
        };
        let bound = &mut self.circuit.abi;
        // the right-hand side holds the design's own `ac_stim`: the ports are the only stimulus here (§14.3.3, §16.3)
        let (matrix, _) = bound.analog.assemble_ac(&op, amb)?;
        stamps.extend(matrix);
        for (i, reference) in self.ports.iter().enumerate() {
            let g0 = Complex::new(1.0 / self.reference_impedance[i], 0.0);
            stamps.push(Stamp::Matrix(reference.clone(), reference.clone(), g0));
            if i == self.driven {
                stamps.push(Stamp::RightHandSide(reference.clone(), g0));
            }
        }
        Ok(stamps)
    }

    fn netlist(&self) -> &piperine_analog_solver::netlist::AnalogNetlist {
        self.circuit.netlist()
    }
}

/// `.sp` solver: resolves every port to a netlist node, then sweeps the
/// frequency list, driving one port at a time and filling the `S` matrix.
pub struct SpSolver<'a> {
    system: SpSystem<'a>,
    solver: NewtonRaphsonSolver<AnalogReference, Complex<f64>>,
    ports: Vec<ResolvedPort>,
    sweep: AcSweepAnalysisOptions,
    pub(crate) policy: piperine_analog_solver::tolerances::Policy,
}

impl<'a> SpSolver<'a> {
    /// Builds the solver: resolves every port's node to a netlist reference,
    /// solves the DC operating point with every port terminated, and validates the port list: at least one port, every `z0 > 0`, no duplicate `num`, and
    /// no port sitting on ground (a zero-length port — a `z0` termination
    /// to ground of a node that already *is* ground is degenerate).
    pub fn new(
        circuit: &'a mut CircuitInstance,
        options: SpOptions,
        context: AnalysisContext,
    ) -> crate::circuit::result::Result<Self> {
        Self::observed_by(circuit, options, context, Default::default())
    }

    /// As [`new`](Self::new), the operating point delivered to the host's sink of `host`, as an `ac` run delivers its own.
    pub(crate) fn observed_by(
        circuit: &'a mut CircuitInstance,
        options: SpOptions,
        context: AnalysisContext,
        host: HostHooks<'_>,
    ) -> crate::circuit::result::Result<Self> {
        AnalysisContext::initialize_global();
        circuit.setup_all(&context)?;

        if options.ports.is_empty() {
            return Err(AnalogError::simple(SolverDomain::Sp, "`.sp` requires at least one port"));
        }

        Self::validate_ports(&options.ports)?;

        let resolved = Self::resolve_ports(circuit, &options.ports)?;

        let terminations = resolved.iter().map(ResolvedPort::termination).collect();
        // the models see `Ac` in the whole run, at this operating point as in the sweep (§16.3)
        let mut operating_point = DcSolver::terminated(circuit, context.clone(), terminations)?.linked_as(LinkageKind::AnalysisAc);
        operating_point.host = host;
        let dc_point = operating_point.solve()?;

        let size = circuit.netlist().max_index().map(|i| i + 1).unwrap_or(0);
        let mut system = SpSystem {
            circuit,
            context,
            dc_point,
            frequency: 0.0,
            ports: resolved.iter().map(|p| p.reference.clone()).collect(),
            reference_impedance: resolved.iter().map(|p| p.spec.reference_impedance).collect(),
            driven: 0,
        };
        let solver = NewtonRaphsonSolver::new(&mut system, size, 1)?;

        Ok(Self { system, solver, ports: resolved, sweep: options.sweep, policy: piperine_analog_solver::tolerances::Policy::default() })
    }

    /// Validates the port list: every `z0 > 0`, no port on ground, no duplicate `num`, no two ports on one node.
    fn validate_ports(ports: &[SpPort]) -> crate::circuit::result::Result<()> {
        let mut seen_nums = std::collections::HashSet::new();
        let mut seen_nodes = std::collections::HashSet::new();
        for port in ports {
            if port.reference_impedance <= 0.0 {
                return Err(AnalogError::simple(
                    SolverDomain::Sp,
                    format!("port {} has non-positive z0 = {}", port.number, port.reference_impedance),
                ));
            }
            if port.node.is_ground() {
                return Err(AnalogError::simple(
                    SolverDomain::Sp,
                    format!("port {} sits on ground — a degenerate zero-length port", port.number),
                ));
            }
            if !seen_nums.insert(port.number) {
                return Err(AnalogError::simple(SolverDomain::Sp, format!("duplicate port num {}", port.number)));
            }
            if !seen_nodes.insert(port.node.clone()) {
                return Err(AnalogError::simple(
                    SolverDomain::Sp,
                    format!("port {} coincides with another port's node '{}' — a degenerate zero-length port", port.number, port.node),
                ));
            }
        }
        Ok(())
    }

    /// Each port with the netlist reference of its node, which must exist.
    fn resolve_ports(circuit: &CircuitInstance, ports: &[SpPort]) -> crate::circuit::result::Result<Vec<ResolvedPort>> {
        let mut resolved = Vec::with_capacity(ports.len());
        for spec in ports {
            let reference = circuit
                .netlist()
                .reference_for(&AnalogVariable::Node(spec.node.clone()))
                .ok_or_else(|| {
                    AnalogError::simple(SolverDomain::Sp, format!("port {}: unknown node '{}'", spec.number, spec.node))
                })?
                .clone();
            resolved.push(ResolvedPort { spec: spec.clone(), reference });
        }
        Ok(resolved)
    }

    /// The network's response at the system's frequency with port `driven` (a position in the port list) driven. A
    /// solve that fails is an error naming the frequency, the port and, for a run failure, the unknowns it concerns.
    fn solve_driven(&mut self, driven: usize) -> crate::circuit::result::Result<Array1<Complex<f64>>> {
        self.system.driven = driven;
        let max_iter = self.policy.max_iter;
        self.solver.solve(&mut self.system, max_iter).map_err(|error| AnalogError::Scattering {
            frequency: self.system.frequency,
            port: self.ports[driven].spec.number,
            cause: Box::new(self.system.circuit.name_error(error)),
        })
    }

    /// Sweeps every frequency, driving one port at a time, filling the `S`
    /// matrix column by column. A `finish` at the operating point leaves no frequency to sweep (§19 rule 5).
    pub fn solve_sweep(&mut self) -> crate::circuit::result::Result<SpResult> {
        let n_ports = self.ports.len();
        let frequencies = if self.system.dc_point.is_finished() { Vec::new() } else { self.sweep.generate_frequencies() };

        let mut s_list = Vec::with_capacity(frequencies.len());
        for &f_hz in &frequencies {
            self.system.context.refuse_cancelled(0.0)?;
            self.system.frequency = f_hz;
            let mut s = Array2::<Complex<f64>>::zeros((n_ports, n_ports));
            for j in 0..n_ports {
                let solution = self.solve_driven(j)?;
                let z0_j = self.ports[j].spec.reference_impedance;
                let a_j = Complex::new(1.0 / (2.0 * z0_j.sqrt()), 0.0);
                for i in 0..n_ports {
                    let idx = self.ports[i].reference.index().ok_or_else(|| {
                        AnalogError::simple(SolverDomain::Sp, format!("port {} has no MNA index", self.ports[i].spec.number))
                    })?;
                    let v_i = solution[idx];
                    let e_i = if i == j { Complex::new(1.0, 0.0) } else { Complex::new(0.0, 0.0) };
                    let z0_i = self.ports[i].spec.reference_impedance;
                    let i_i = (e_i - v_i) / z0_i;
                    let b_i = (v_i - z0_i * i_i) / (2.0 * z0_i.sqrt());
                    s[[i, j]] = b_i / a_j;
                }
            }
            s_list.push(s);
        }

        Ok(SpResult {
            frequencies,
            scattering: s_list,
            reference_impedance: self.ports.iter().map(|p| p.spec.reference_impedance).collect(),
            port_count: n_ports,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piperine_analog_solver::netlist::NodeIdentifier;
    use crate::analyses::test_devices::AnalysisDevices;
    use crate::circuit::builder::CircuitBuilder;
    use num_complex::Complex64;

    

    /// The networks the scattering tests solve.
    struct SpCircuits;

    impl SpCircuits {
        /// Series-`R` attenuator: `port1 --Rs-- port2`, both ports referenced to
        /// ground. A textbook 2-port with a known closed-form `S` at any `z0`.
        fn series_resistor_attenuator(rs: f64, z0: f64) -> (CircuitInstance, SpOptions) {
            let mut b = CircuitBuilder::new("atten");
            let n1 = b.node("n0");
            let n2 = b.node("n1");
            AnalysisDevices::resistor(&mut b, "r", &n1, &n2, rs);
            AnalysisDevices::dc_bias(&mut b, "bias1", &n1);
            AnalysisDevices::dc_bias(&mut b, "bias2", &n2);
            let circuit = b.build().unwrap();
            let options = SpOptions {
                ports: vec![
                    SpPort { number: 1, node: NodeIdentifier::Anonymous(0), reference_impedance: z0 },
                    SpPort { number: 2, node: NodeIdentifier::Anonymous(1), reference_impedance: z0 },
                ],
                sweep: AcSweepAnalysisOptions { start_frequency: 1e6, stop_frequency: 1e6, steps: 1, logarithmic: false },
            };
            (circuit, options)
        }

        /// `port1 --wire-- n --wire-- port2`, shunt `C` from `n` to gnd: a
        /// T-junction 2-port (port1/port2 tied to the same electrical point via ideal wires on *distinct* port nodes — not the coincident-node case) — a first-order low-pass in the port impedance.
        fn shunt_capacitor_lowpass(cap: f64, z0: f64) -> (CircuitInstance, SpOptions) {
            let mut b = CircuitBuilder::new("lp");
            let n1 = b.node("n0");
            let n2 = b.node("n1");
            let n_mid = b.node("n2");
            let gnd = b.ground();
            AnalysisDevices::wire(&mut b, "w1", &n1, &n_mid);
            AnalysisDevices::wire(&mut b, "w2", &n2, &n_mid);
            AnalysisDevices::capacitor(&mut b, "c", &n_mid, &gnd, cap);
            AnalysisDevices::dc_bias(&mut b, "bias", &n_mid);
            let circuit = b.build().unwrap();
            let options = SpOptions {
                ports: vec![
                    SpPort { number: 1, node: NodeIdentifier::Anonymous(0), reference_impedance: z0 },
                    SpPort { number: 2, node: NodeIdentifier::Anonymous(1), reference_impedance: z0 },
                ],
                sweep: AcSweepAnalysisOptions {
                    start_frequency: 1e3,
                    stop_frequency: 1e9,
                    steps: 5,
                    logarithmic: true,
                },
            };
            (circuit, options)
        }

        /// A reciprocal L-C matching section: `port1 -- L -- n -- C to gnd -- port2`
        /// is out of reach without a branch-unknown inductor test double; instead
        /// use a symmetric shunt-C pi-like network: two equal shunt capacitors at
        /// each port node plus a series resistor between them — reciprocal,
        /// passive, and buildable from the existing test doubles.
        fn reciprocal_rc_network(rs: f64, cap: f64, z0: f64) -> (CircuitInstance, SpOptions) {
            let mut b = CircuitBuilder::new("pi");
            let n1 = b.node("n0");
            let n2 = b.node("n1");
            let gnd = b.ground();
            AnalysisDevices::resistor(&mut b, "r", &n1, &n2, rs);
            AnalysisDevices::capacitor(&mut b, "c1", &n1, &gnd, cap);
            AnalysisDevices::capacitor(&mut b, "c2", &n2, &gnd, cap);
            AnalysisDevices::dc_bias(&mut b, "bias1", &n1);
            AnalysisDevices::dc_bias(&mut b, "bias2", &n2);
            let circuit = b.build().unwrap();
            let options = SpOptions {
                ports: vec![
                    SpPort { number: 1, node: NodeIdentifier::Anonymous(0), reference_impedance: z0 },
                    SpPort { number: 2, node: NodeIdentifier::Anonymous(1), reference_impedance: z0 },
                ],
                sweep: AcSweepAnalysisOptions { start_frequency: 1e6, stop_frequency: 1e6, steps: 1, logarithmic: false },
            };
            (circuit, options)
        }
    }



    // ── SP-02/SP-03: matched series-R attenuator ────────────────────────

    #[test]
    fn series_resistance_attenuator_matches_analytic_scattering_11_scattering_21() {
        // A series resistor Rs between two z0-referenced ports has the
        // textbook closed form (matched attenuator when Rs is chosen so
        // S11=0 is not required here — general Rs):
        //   S11 = S22 = Rs / (Rs + 2*z0)
        //   S21 = S12 = 2*z0 / (Rs + 2*z0)
        let (z0, rs) = (50.0, 50.0);
        let (mut circuit, options) = SpCircuits::series_resistor_attenuator(rs, z0);
        let mut solver = SpSolver::new(&mut circuit, options, AnalysisContext::default()).unwrap();
        let result = solver.solve_sweep().unwrap();

        assert_eq!(result.frequencies.len(), 1);
        let s = &result.scattering[0];
        let expected_s11 = rs / (rs + 2.0 * z0);
        let expected_s21 = 2.0 * z0 / (rs + 2.0 * z0);

        assert!((s[[0, 0]].re - expected_s11).abs() < 1e-6, "S11 = {:?}, expected {expected_s11}", s[[0, 0]]);
        assert!(s[[0, 0]].im.abs() < 1e-9, "S11 should be real: {:?}", s[[0, 0]]);
        assert!((s[[1, 1]].re - expected_s11).abs() < 1e-6, "S22 = {:?}, expected {expected_s11}", s[[1, 1]]);
        assert!((s[[1, 0]].re - expected_s21).abs() < 1e-6, "S21 = {:?}, expected {expected_s21}", s[[1, 0]]);
        assert!((s[[0, 1]].re - expected_s21).abs() < 1e-6, "S12 = {:?}, expected {expected_s21}", s[[0, 1]]);
    }

    #[test]
    fn reciprocal_network_has_scattering_12_eq_scattering_21_and_passive_sii() {
        let (mut circuit, options) = SpCircuits::reciprocal_rc_network(200.0, 1e-9, 50.0);
        let mut solver = SpSolver::new(&mut circuit, options, AnalysisContext::default()).unwrap();
        let result = solver.solve_sweep().unwrap();

        let s = &result.scattering[0];
        let diff = (s[[0, 1]] - s[[1, 0]]).norm();
        assert!(diff < 1e-9, "reciprocity: S12={:?} S21={:?} diff={diff}", s[[0, 1]], s[[1, 0]]);
        assert!(s[[0, 0]].norm() <= 1.0 + 1e-9, "passive: |S11| = {}", s[[0, 0]].norm());
        assert!(s[[1, 1]].norm() <= 1.0 + 1e-9, "passive: |S22| = {}", s[[1, 1]].norm());
    }

    // ── The operating point ─────────────────────────────────────────────

    #[test]
    fn port_terminations_enter_the_operating_point() {
        // 1 mA into `a`, whose only path to ground at DC is its port's 50 ohm: v(a) = 1e-3 · 50.
        let mut b = CircuitBuilder::new("biased");
        let a = b.node("a");
        let gnd = b.ground();
        AnalysisDevices::current_source(&mut b, "i1", &gnd, &a, 1.0e-3);
        AnalysisDevices::capacitor(&mut b, "c1", &a, &gnd, 1.0e-9);
        let mut circuit = b.build().unwrap();
        let options = SpOptions {
            ports: vec![SpPort { number: 1, node: NodeIdentifier::Anonymous(0), reference_impedance: 50.0 }],
            sweep: AcSweepAnalysisOptions { start_frequency: 1e6, stop_frequency: 1e6, steps: 1, logarithmic: false },
        };
        let solver = SpSolver::new(&mut circuit, options, AnalysisContext::default()).unwrap();
        let potential = solver.system.dc_point.get_node(&NodeIdentifier::Anonymous(0)).expect("the port's node is solved");
        assert!((potential - 0.05).abs() < 1e-9, "v(a) = {potential}, expected 0.05");
    }

    // ── SP-04: shunt-C low-pass roll-off ────────────────────────────────

    #[test]
    fn shunt_capacitance_lowpass_scattering_21_rolls_off_with_frequency() {
        let (mut circuit, options) = SpCircuits::shunt_capacitor_lowpass(1e-9, 50.0);
        let mut solver = SpSolver::new(&mut circuit, options.clone(), AnalysisContext::default()).unwrap();
        let result = solver.solve_sweep().unwrap();

        assert_eq!(result.frequencies.len(), 5);
        let mags: Vec<f64> = result.scattering.iter().map(|s| s[[1, 0]].norm()).collect();
        for w in mags.windows(2) {
            assert!(w[1] <= w[0] + 1e-9, "|S21| should be non-increasing with frequency: {mags:?}");
        }
        // Closed form (ABCD -> S for a shunt admittance Y, A=1,B=0,C=Y,D=1,
        // equal z0 both ports): S21 = 2 / (2 + z0*Y).
        for (k, &f) in options.sweep.generate_frequencies().iter().enumerate() {
            let omega = 2.0 * std::f64::consts::PI * f;
            let y = Complex64::new(0.0, omega * 1e-9);
            let expected = Complex64::new(2.0, 0.0) / (Complex64::new(2.0, 0.0) + 50.0 * y);
            let got = result.scattering[k][[1, 0]];
            assert!((got - expected).norm() < 1e-6, "S21 at f={f}: got {got:?}, expected {expected:?}");
        }
    }

    // ── SP-05: fail-loud paths ───────────────────────────────────────────

    #[test]
    fn zero_ports_fails_loud() {
        let mut circuit = crate::circuit::builder::CircuitBuilder::new("empty").build().expect("an empty circuit builds");
        let options = SpOptions {
            ports: vec![],
            sweep: AcSweepAnalysisOptions { start_frequency: 1e6, stop_frequency: 1e6, steps: 1, logarithmic: false },
        };
        let result = SpSolver::new(&mut circuit, options, AnalysisContext::default());
        assert!(result.is_err(), "zero ports must fail loud (SP-05)");
        assert!(result.err().unwrap().to_string().contains("at least one port"));
    }

    #[test]
    fn non_positive_reference_impedance_fails_loud() {
        let (mut circuit, mut options) = SpCircuits::series_resistor_attenuator(50.0, 50.0);
        options.ports[0].reference_impedance = 0.0;
        let result = SpSolver::new(&mut circuit, options, AnalysisContext::default());
        assert!(result.is_err(), "non-positive z0 must fail loud (SP-05)");
        assert!(result.err().unwrap().to_string().contains("non-positive z0"));
    }

    #[test]
    fn degenerate_ground_port_fails_loud() {
        let (mut circuit, mut options) = SpCircuits::series_resistor_attenuator(50.0, 50.0);
        options.ports[0].node = NodeIdentifier::Gnd;
        let result = SpSolver::new(&mut circuit, options, AnalysisContext::default());
        assert!(result.is_err(), "a port on ground must fail loud (SP-05)");
        assert!(result.err().unwrap().to_string().contains("ground"));
    }

    #[test]
    fn duplicate_port_number_fails_loud() {
        let (mut circuit, mut options) = SpCircuits::series_resistor_attenuator(50.0, 50.0);
        options.ports[1].number = options.ports[0].number;
        let result = SpSolver::new(&mut circuit, options, AnalysisContext::default());
        assert!(result.is_err(), "duplicate port num must fail loud (SP-05)");
        assert!(result.err().unwrap().to_string().contains("duplicate"));
    }

    #[test]
    fn coincident_port_nodes_fail_loud() {
        // Edge case (spec.md): "WHEN .sp port nodes coincide (degenerate
        // zero-length port) -> fail loud." Two *different* port numbers
        // declared on the same node is a distinct failure from duplicate
        // num (which reuses the same `num`, not the same node).
        let (mut circuit, mut options) = SpCircuits::series_resistor_attenuator(50.0, 50.0);
        options.ports[1].node = options.ports[0].node.clone();
        let result = SpSolver::new(&mut circuit, options, AnalysisContext::default());
        assert!(result.is_err(), "coincident port nodes must fail loud (SP-05)");
        assert!(result.err().unwrap().to_string().contains("coincides"));
    }

    #[test]
    fn unknown_port_node_fails_loud() {
        let (mut circuit, mut options) = SpCircuits::series_resistor_attenuator(50.0, 50.0);
        options.ports[0].node = NodeIdentifier::Anonymous(99);
        let result = SpSolver::new(&mut circuit, options, AnalysisContext::default());
        assert!(result.is_err(), "a port on a node not in the circuit must fail loud (SP-05)");
        assert!(result.err().unwrap().to_string().contains("unknown node"));
    }
}

