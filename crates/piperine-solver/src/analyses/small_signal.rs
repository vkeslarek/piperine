//! The circuit linearized at a solved point: the one system `ac`, `sp`, `noise`, `pz` and `tf` take their numbers from.
//!
//! §11.1.4 says one thing of a small-signal analysis: it linearizes the equations the `analog` blocks execute under the sweep's
//! own flags (`is_static()` false), at the solution it is taken around. So the flags are written here and nowhere else, with what
//! the run's options add to every solve of the circuit (`gmin`, `gshunt`).

use ndarray::Array2;
use num_complex::Complex;
use piperine_abi::shape::specification::LinkageKind;
use piperine_analog_solver::device::{Dependence, SolveEnvironment, TranscendentalEntry};
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_analog_solver::math::linear::Stamp;
use piperine_analog_solver::math::number::NumberScalar;
use piperine_analog_solver::netlist::AnalogReference;

use crate::analyses::adapters::HostHooks;
use crate::analyses::dc::{DcSolver, PortTermination};
use crate::analyses::pencil::ZeroFrequencyPencil;
use crate::analyses::AnalysisContext;
use crate::circuit::instance::CircuitInstance;
use crate::circuit::result::Result;
use crate::prelude::DcAnalysisResult;

/// The stamps of a small-signal system.
pub(crate) type SmallSignalStamps = Vec<Stamp<AnalogReference, Complex<f64>>>;

/// A circuit linearized at a solved point, read at any frequency.
#[derive(Clone, Debug)]
pub(crate) struct LinearizedCircuit {
    /// The solution at the point, by unknown index.
    solution: Vec<f64>,
    /// The `TIME` the devices read: 0 around an operating point, the instant around a transient's last one (§16.2 rule 3).
    time: f64,
    /// The session's `gmin`.
    gmin: f64,
    /// The run's `gshunt`, a conductance from each node of `shunted` to ground.
    gshunt: f64,
    /// The nodes `gshunt` ties to ground: none without one.
    shunted: Vec<AnalogReference>,
    /// Whether the model wrote `finish` at the operating point, which ends the analysis there (§19 rule 5).
    finished: bool,
}

/// The transfer a pencil is asked for. Only a term it goes through can keep it from being a ratio of polynomials.
#[derive(Clone, Debug)]
pub(crate) struct TransferPath {
    /// The equations driven.
    driven: Vec<usize>,
    /// The unknowns measured.
    measured: Vec<usize>,
}

impl TransferPath {
    /// The transfer from the right sides `driven` to the unknowns `measured`, each `(index, factor)`.
    pub(crate) fn new(driven: &[(usize, f64)], measured: &[(usize, f64)]) -> TransferPath {
        let indices = |rows: &[(usize, f64)]| rows.iter().map(|(index, _)| *index).collect();
        TransferPath { driven: indices(driven), measured: indices(measured) }
    }
}

/// The matrices of `(G + sC)·x = b`, dense.
#[derive(Clone, Debug)]
pub(crate) struct SmallSignalPencil {
    /// `G`.
    pub(crate) conductance: Array2<f64>,
    /// `C`.
    pub(crate) capacitance: Array2<f64>,
}

/// The system at zero frequency, `G·x = b`.
pub(crate) enum ZeroFrequencySystem {
    /// `G` determines the solution: its stamps.
    Regular(Vec<Stamp<AnalogReference, f64>>),
    /// `G` alone does not, for the circuit integrates: the solution is the limit of `(G + sC)⁻¹·b`.
    Limit(ZeroFrequencyPencil),
}

impl LinearizedCircuit {
    /// The angular frequencies `C` is read at. They are far apart, so what is not affine in `jω` differs between them:
    /// a pole at 1 MHz is a capacitance to nine digits between 1 and 2 rad/s.
    const PROBES: [f64; 2] = [1.0, 1e12];

    /// How far, relative to the larger one, an entry may differ between the two probes.
    const GUARD_RELATIVE: f64 = 1e-6;

    /// How far, absolutely, an entry may differ between the two probes.
    const GUARD_ABSOLUTE: f64 = 1e-12;

    /// Solves the operating point of an analysis of `linkage`, with the conductances `terminations` in it and observed by `host`,
    /// and linearizes the circuit there.
    pub(crate) fn around_operating_point(
        circuit: &mut CircuitInstance,
        context: &AnalysisContext,
        linkage: LinkageKind,
        terminations: Vec<PortTermination>,
        host: HostHooks<'_>,
    ) -> Result<LinearizedCircuit> {
        AnalysisContext::initialize_global();
        circuit.setup_all(context)?;
        let mut operating_point = DcSolver::terminated(circuit, context.clone(), terminations)?.linked_as(linkage);
        operating_point.host = host;
        let solved = operating_point.solve()?;
        Ok(LinearizedCircuit::at(circuit, context, &solved, 0.0))
    }

    /// `circuit` linearized at `solved`, a point already solved at `time`.
    pub(crate) fn at(circuit: &CircuitInstance, context: &AnalysisContext, solved: &DcAnalysisResult, time: f64) -> LinearizedCircuit {
        let netlist = circuit.netlist();
        let mut solution = vec![0.0; netlist.max_index().map_or(0, |index| index + 1)];
        for reference in netlist.all_references() {
            if let (Some(index), Some(value)) = (reference.index(), solved.values().get(reference.variable())) {
                solution[index] = *value;
            }
        }
        let gshunt = context.tolerances.gshunt;
        let nodes = netlist.all_references().into_iter().filter(|reference| gshunt > 0.0 && reference.variable().is_node() && !reference.variable().is_ground());
        let shunted = nodes.cloned().collect();
        LinearizedCircuit { solution, time, gmin: context.tolerances.gmin, gshunt, shunted, finished: solved.is_finished() }
    }

    /// The number of unknowns.
    pub(crate) fn size(&self) -> usize {
        self.solution.len()
    }

    /// The time of the point.
    pub(crate) fn time(&self) -> f64 {
        self.time
    }

    /// Whether the model wrote `finish` at the operating point.
    pub(crate) fn is_finished(&self) -> bool {
        self.finished
    }

    /// What the devices are evaluated at, for a system at `frequency` hertz: the solution and the coordinates of the solve
    /// (ABI §7.1).
    pub(crate) fn evaluated_at(&self, frequency: f64) -> (&[f64], SolveEnvironment) {
        let ambient = SolveEnvironment { time: self.time, frequency, is_static: false, equilibrium: false, gmin: self.gmin, source_scale: 1.0 };
        (&self.solution, ambient)
    }

    /// The matrix at `frequency` hertz and the right side of the design's own `ac_stim`.
    pub(crate) fn system(&self, circuit: &mut CircuitInstance, frequency: f64) -> Result<(SmallSignalStamps, SmallSignalStamps)> {
        let (solution, ambient) = self.evaluated_at(frequency);
        let (mut matrix, stimulus) = circuit.abi.analog.assemble_ac(solution, ambient)?;
        self.add_shunts(&mut matrix);
        Ok((matrix, stimulus))
    }

    /// Adds the run's `gshunt` to `matrix`.
    fn add_shunts<E: NumberScalar + From<f64>>(&self, matrix: &mut Vec<Stamp<AnalogReference, E>>) {
        matrix.extend(self.shunted.iter().map(|node| Stamp::Matrix(node.clone(), node.clone(), E::from(self.gshunt))));
    }

    /// The matrix at zero frequency, where a `ddt` is 0, a `delay` its operand and a `convolve` its steady gain.
    fn zero_frequency_matrix(&self, circuit: &mut CircuitInstance, ambient: SolveEnvironment) -> Result<Vec<Stamp<AnalogReference, f64>>> {
        let mut stamps = circuit.abi.analog.linearize_dc(&self.solution, ambient)?;
        stamps.retain(|stamp| matches!(stamp, Stamp::Matrix(..)));
        self.add_shunts(&mut stamps);
        Ok(stamps)
    }

    /// The system at zero frequency. The operating point was solved with the matrix of the equilibrium, so a circuit that has the
    /// same one here has a solution. Any other (an `idt` its `ic` held, a branch another arm of `is_static()` drives) is judged by
    /// its own rank.
    pub(crate) fn zero_frequency(&self, circuit: &mut CircuitInstance, domain: SolverDomain, path: &TransferPath) -> Result<ZeroFrequencySystem> {
        let (_, sweep) = self.evaluated_at(0.0);
        let equilibrium = self.zero_frequency_matrix(circuit, SolveEnvironment { is_static: true, equilibrium: true, ..sweep })?;
        let stamps = self.zero_frequency_matrix(circuit, sweep)?;
        if Self::entries(&stamps).eq(Self::entries(&equilibrium)) || ZeroFrequencyPencil::is_regular(&self.dense(&stamps)) {
            return Ok(ZeroFrequencySystem::Regular(stamps));
        }
        let SmallSignalPencil { conductance, capacitance } = self.pencil(circuit, domain, path)?;
        Ok(ZeroFrequencySystem::Limit(ZeroFrequencyPencil::new(&conductance, &capacitance)))
    }

    /// The entries of the matrix `stamps` fill, `(row, column, value)`: those of ground, which has no row, left out.
    fn entries<E: NumberScalar>(stamps: &[Stamp<AnalogReference, E>]) -> impl Iterator<Item = (usize, usize, E)> + '_ {
        stamps.iter().filter_map(|stamp| match stamp {
            Stamp::Matrix(row, column, value) => Some((row.index()?, column.index()?, *value)),
            Stamp::RightHandSide(..) => None,
        })
    }

    /// The dense matrix `stamps` fill.
    fn dense<E: NumberScalar>(&self, stamps: &[Stamp<AnalogReference, E>]) -> Array2<E> {
        let mut matrix = Array2::from_elem((self.size(), self.size()), num_traits::zero::<E>());
        for (row, column, value) in Self::entries(stamps) {
            matrix[[row, column]] += value;
        }
        matrix
    }

    /// `G` and `C` of `Y(jω) = G + jω·C`, both read from the sweep's own matrix, for the transfer `path`. A `delay` or a `convolve`
    /// on the path is refused in `domain` by name: its response is no ratio of polynomials in `s` (§16.2). What is left that is not
    /// affine in `jω` (a value that reads `freq()`) is refused too, naming the first entry that differs between the two probes.
    pub(crate) fn pencil(&self, circuit: &mut CircuitInstance, domain: SolverDomain, path: &TransferPath) -> Result<SmallSignalPencil> {
        let [near, far] = Self::PROBES;
        let mut probe = |omega: f64| Ok::<_, AnalogError>(self.dense(&self.system(circuit, omega / (2.0 * std::f64::consts::PI))?.0));
        let (mut low, mut high) = (probe(near)?, probe(far)?);
        let (solution, ambient) = self.evaluated_at(near / (2.0 * std::f64::consts::PI));
        let transcendental = circuit.abi.analog.transcendental_entries(solution, ambient)?;
        Self::separate(&transcendental, path, domain, [&mut low, &mut high])?;
        for ((place, one), other) in low.indexed_iter().zip(high.iter()) {
            Self::require_affine(domain, place, "Im(Y)/ω", one.im / near, other.im / far)?;
            Self::require_affine(domain, place, "Re(Y)", one.re, other.re)?;
        }
        Ok(SmallSignalPencil { conductance: low.mapv(|value| value.re), capacitance: low.mapv(|value| value.im / near) })
    }

    /// Takes the `entries` that are off `path` out of `matrices`, and refuses the first that is on it.
    ///
    /// An entry off the path is in no product of the transfer. One that feeds forward is in no term of the determinant either, so it
    /// is dropped. One that closes a loop is: the loop's equations are replaced by `x = 0`, for its natural frequencies, infinitely
    /// many, are neither excited by the input nor seen at the output.
    fn separate(entries: &[TranscendentalEntry], path: &TransferPath, domain: SolverDomain, matrices: [&mut Array2<Complex<f64>>; 2]) -> Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        let is_entry = |row: usize, column: usize| matrices.iter().any(|matrix| matrix[[row, column]] != num_traits::zero::<Complex<f64>>());
        let size = matrices[0].nrows();
        let adjacency: Vec<Vec<usize>> = (0..size).map(|row| (0..size).filter(|column| is_entry(row, *column)).collect()).collect();
        let dependence = Dependence::of(&adjacency);
        let on_path = dependence.as_ref().map(|found| found.between(&path.driven, &path.measured));
        let mut loops = vec![false; size];
        for entry in entries {
            let Some((dependence, on_path)) = dependence.as_ref().zip(on_path.as_ref()).filter(|(found, on_path)| !found.is_on(on_path, entry.row, entry.column)) else {
                return Err(Self::transcendental(domain, entry));
            };
            let around = dependence.between(&[entry.row], &[entry.column]);
            loops.iter_mut().zip(around).for_each(|(marked, around)| *marked |= around);
            debug_assert!(!loops.iter().zip(on_path).any(|(looped, on_path)| *looped && *on_path), "a loop that shares an equation with the path is on it");
        }
        let Some(dependence) = dependence else { return Ok(()) };
        for matrix in matrices {
            for entry in entries {
                matrix[[entry.row, entry.column]] = num_traits::zero();
            }
            for equation in (0..size).filter(|equation| loops[*equation]) {
                matrix.row_mut(equation).fill(num_traits::zero());
                matrix[[equation, dependence.unknown_of(equation)]] = Complex::new(1.0, 0.0);
            }
        }
        Ok(())
    }

    /// The refusal of `entry`, which stands between the input and the output.
    fn transcendental(domain: SolverDomain, entry: &TranscendentalEntry) -> AnalogError {
        let message = format!(
            "`{}` is {}, and stands between the input and the output: that is no ratio of polynomials in s, so the circuit has no \
             pencil G + sC to take poles, zeros or a limit at zero frequency from",
            entry.term, entry.response
        );
        AnalogError::simple(domain, message)
    }

    /// Refuses `part` of the entry at `place` when its values `one` and `other` at the two probes differ.
    fn require_affine(domain: SolverDomain, place: (usize, usize), part: &str, one: f64, other: f64) -> Result<()> {
        if (one - other).abs() > Self::GUARD_RELATIVE * one.abs().max(other.abs()) + Self::GUARD_ABSOLUTE {
            let (row, column) = place;
            let message = format!(
                "AC stamp at MNA entry ({row},{column}) is not affine in jω ({part} differs between probe frequencies): the circuit \
                 has no pencil G + sC to take poles, zeros or a limit at zero frequency from"
            );
            return Err(AnalogError::simple(domain, message));
        }
        Ok(())
    }
}
