//! Small-signal assembly (ABI Annex D, design `assemble_ac`): at the
//! operating point, with every limit holding `x̂ = x`, each term adds its
//! partials against continuous pins times its operator's response, 1 for
//! `FLOW`, `jω` for `DDT`, `exp(−jω·td)` for `DELAY`, the kernel's response for `CONVOLUTION`; each partial `g` of a
//! term against a `STIM` input adds `−w·g·(RE + j·IM)` to the right side of
//! `plus` and its negative to `minus`, `w` that term's response (A2: through a
//! `DDT` term it picks up `jω` with no further rule). A source in the input of a limit reaches the terms that read the
//! limit, as `x̂ = x` there.

use num_complex::Complex64;
use piperine_abi::shape::specification::{SmallSignalSourceKind, TermOperator};

use crate::math::linear::Stamp;
use crate::netlist::AnalogReference;

use super::assembly::InstanceState;
use super::dependence::TranscendentalEntry;
use super::limit::Limits;
use super::cell::RealCell;
use super::plan::{DeviceInstancePlan, HeldRead, SourcePlan, TermPlan};

/// A complex stamp list.
pub type ComplexStamps = Vec<Stamp<AnalogReference, Complex64>>;

/// One noise source: a `NOISE` input injected through every term that reads
/// it, so one input on two terms is one fully correlated source (A2).
#[derive(Clone, Debug, PartialEq)]
pub struct NoiseColumn {
    /// `<instance path>.<input name>`.
    pub name: String,
    /// The path of the instance that declares the input.
    pub instance: String,
    /// The source's index in the instance's small-signal source table: what tells apart two sources of one name.
    pub input: usize,
    /// Its density `PSD` at this frequency.
    pub psd: f64,
    /// The injection `b`: per row, the sum over terms of `±w·g`.
    pub rows: Vec<(AnalogReference, Complex64)>,
}

/// One small-signal stimulus: a `STIM` input injected through every term that reads it, at unit
/// magnitude, with the phase of its phasor (the input-referred noise reads the transfer from
/// it, design D11).
#[derive(Clone, Debug, PartialEq)]
pub struct StimulusColumn {
    /// `<instance path>.<input name>`.
    pub name: String,
    /// The phase `atan2(IM, RE)` of the stimulus phasor, radians.
    pub phase: f64,
    /// The injection: per row, the sum over terms of `±w·g`, in the sign convention of
    /// [`NoiseColumn::rows`].
    pub rows: Vec<(AnalogReference, Complex64)>,
}

/// A term at the operating point, linearized against the unknowns and the noise inputs, its
/// operator's response already applied: the small-signal value of a flow output read from the
/// term itself.
#[derive(Clone, Debug, PartialEq)]
pub struct TermLinearization {
    /// `w·∂v/∂x_j` for each unknown the term's value depends on.
    pub unknowns: Vec<(AnalogReference, Complex64)>,
    /// `w·∂v/∂n_k` for each noise source `k` (its index in the instance's small-signal source table) the
    /// term's value moves with, read by its function or in the input of a limit it reads.
    pub noise: Vec<(usize, Complex64)>,
}

/// One instance at the operating point, read at an angular frequency: what the small-signal
/// quantities of its inputs and terms are there.
pub(crate) struct SmallSignal<'a> {
    /// The instance's plan.
    instance: &'a DeviceInstancePlan,
    /// The instance's evaluated state.
    state: &'a InstanceState,
    /// The angular frequency, radians per second.
    omega: f64,
}

impl<'a> SmallSignal<'a> {
    /// The instance `instance` in `state`, read at `omega`.
    pub(crate) fn new(instance: &'a DeviceInstancePlan, state: &'a InstanceState, omega: f64) -> SmallSignal<'a> {
        SmallSignal { instance, state, omega }
    }

    /// The response of term `t`'s operator at the angular frequency.
    pub(crate) fn response(&self, t: &TermPlan) -> Complex64 {
        match t.operator {
            TermOperator::TimeDerivative => Complex64::new(0.0, self.omega),
            TermOperator::Delay => {
                let td = t.delay.map_or(0.0, |(f, w)| self.state.functions[f].f64(w));
                Complex64::from_polar(1.0, -self.omega * td)
            }
            TermOperator::Direct => Complex64::new(1.0, 0.0),
            // a constant of the solve, with no small-signal part (ABI §6.1.2)
            TermOperator::LastAccepted => Complex64::new(0.0, 0.0),
            TermOperator::Convolution => self.state.response(t).map_or(Complex64::new(f64::NAN, f64::NAN), |(real, imaginary)| Complex64::new(real, imaginary)),
        }
    }

    /// Adds, for term `t`, its matrix part (`w·g` at (`plus`, `j`) and its negative at (`minus`, `j`)
    /// for each partial) to `matrix` and its stimulus right side to `rhs`, `w` the term's response.
    pub(crate) fn stamp_term(&self, t: &TermPlan, matrix: &mut ComplexStamps, rhs: &mut ComplexStamps) {
        let w = self.response(t);
        self.stamp_matrix(t, w, matrix);
        self.stimulus(t, w, rhs);
    }

    /// The response of an operator that is no ratio of polynomials in `s`, as §16.2 writes it; `None` for the others: a flow, a
    /// `ddt` and an accepted value, which has none.
    fn transcendental_response(operator: TermOperator) -> Option<&'static str> {
        match operator {
            TermOperator::Delay => Some("a `delay`, whose response is exp(-jω·td)"),
            TermOperator::Convolution => Some("a `convolve`, whose response is the function response(f) it is given"),
            TermOperator::Direct | TermOperator::TimeDerivative | TermOperator::LastAccepted => None,
        }
    }

    /// Appends the entries of the matrix whose response is no ratio of polynomials in `s`. A term in an arm that is not taken reads
    /// nothing, and has none.
    pub(crate) fn transcendental_entries(&self, out: &mut Vec<TranscendentalEntry>) {
        for term in &self.instance.terms {
            let Some(response) = Self::transcendental_response(term.operator) else { continue };
            for (column, _) in Limits::new(self.instance).linear(term, self.state).cols().filter(|(_, partial)| *partial != 0.0) {
                for (row, column) in [&term.plus, &term.minus].into_iter().flatten().filter_map(|end| Some((end.index()?, column.index()?))) {
                    out.push(TranscendentalEntry { term: format!("{}.{} ({})", self.instance.path, term.name, term.origin), response, row, column });
                }
            }
        }
    }

    /// Adds `w·g` at (`plus`, `j`) and its negative at (`minus`, `j`) for each
    /// partial of term `t`.
    fn stamp_matrix(&self, t: &TermPlan, w: Complex64, out: &mut ComplexStamps) {
        for (c, g) in Limits::new(self.instance).linear(t, self.state).cols() {
            let v = w * g;
            if let Some(p) = &t.plus {
                out.push(Stamp::Matrix(p.clone(), c.clone(), v));
            }
            if let Some(m) = &t.minus {
                out.push(Stamp::Matrix(m.clone(), c.clone(), -v));
            }
        }
    }

    /// The small-signal value of term `t` at `solution`, the phasors by unknown index: `w·(Σ g·x_j + Σ g·(RE + j·IM))`
    /// over its partials against the unknowns and against `STIM` inputs, `w` the term's response. It is what the
    /// matrix and the right side of the term's row sum to.
    pub(crate) fn term_phasor(&self, t: &TermPlan, solution: &[Complex64]) -> Complex64 {
        let columns = Limits::new(self.instance).linear(t, self.state);
        let moved: Complex64 = columns.cols().filter_map(|(column, partial)| column.index().map(|unknown| partial * solution[unknown])).sum();
        let outputs: Complex64 = self.output_partials(t).map(|(output, partial)| partial * self.term_phasor(output, solution)).sum();
        self.response(t) * (moved + self.driven(t) + outputs)
    }

    /// `(term, g)` for each term whose output the value of term `t` reads, `g` its partial against it. No term reads its own output
    /// through others (bind refuses it), so a walk over them ends.
    fn output_partials(&self, t: &TermPlan) -> impl Iterator<Item = (&'a TermPlan, f64)> {
        let writer = t.value.map(|(function, _)| &self.state.functions[function].jacobian);
        let terms = &self.instance.terms;
        let read = t.via.iter().filter_map(|(partial, held)| match *held {
            HeldRead::Output(output) => Some((*partial, output)),
            HeldRead::Limit(_) | HeldRead::Source(_) => None,
        });
        read.filter_map(|(partial, output)| writer.map(|jacobian| (&terms[output], jacobian[partial]))).collect::<Vec<_>>().into_iter()
    }

    /// `Σ g·(RE + j·IM)` over the partials `g` of term `t` against `STIM` inputs.
    fn driven(&self, t: &TermPlan) -> Complex64 {
        let Some((function, _)) = t.value else { return Complex64::new(0.0, 0.0) };
        t.via
            .iter()
            .filter_map(|(partial, held)| match *held {
                HeldRead::Source(source) => Some((*partial, &self.instance.sources[source])),
                HeldRead::Limit(_) | HeldRead::Output(_) => None,
            })
            .filter(|(_, source)| source.kind == SmallSignalSourceKind::Stimulus)
            .map(|(partial, source)| self.state.functions[function].jacobian[partial] * self.phasor(source))
            .sum()
    }

    /// Adds `s` to the right side of `plus` and `−s` to that of `minus`.
    fn stamp_source(t: &TermPlan, s: Complex64, out: &mut ComplexStamps) {
        if let Some(p) = &t.plus {
            out.push(Stamp::RightHandSide(p.clone(), s));
        }
        if let Some(m) = &t.minus {
            out.push(Stamp::RightHandSide(m.clone(), -s));
        }
    }

    /// `(source, g)` for each small-signal source the value of term `t` moves with: its partial against the source, plus the
    /// paths through the limits it reads. Each source stands once.
    fn source_partials(&self, t: &TermPlan) -> Vec<(usize, f64)> {
        let mut partials = Vec::new();
        if let Some((function, _)) = t.value {
            for (partial, read) in &t.via {
                self.add_source_partials(read, self.state.functions[function].jacobian[*partial], &mut partials);
            }
        }
        partials
    }

    /// Adds to `partials` what a value whose partial against `read` is `g` moves with: `g` for a source, and for a limit `g`
    /// times what its input moves with. No limit reads itself through others (bind refuses it), so the walk ends. The output of a term
    /// has a response of its own, which [`output_partials`](Self::output_partials) goes through.
    fn add_source_partials(&self, read: &HeldRead, g: f64, partials: &mut Vec<(usize, f64)>) {
        match read {
            HeldRead::Source(source) => match partials.iter_mut().find(|(known, _)| known == source) {
                Some((_, sum)) => *sum += g,
                None => partials.push((*source, g)),
            },
            HeldRead::Output(_) => {}
            HeldRead::Limit(limit) => {
                let limit = &self.instance.limits[*limit];
                let Some((proposer, _)) = limit.proposed else { return };
                let jacobian = &self.state.functions[proposer].jacobian;
                for (partial, source) in &limit.sources {
                    self.add_source_partials(&HeldRead::Source(*source), g * jacobian[*partial], partials);
                }
                for link in &limit.chain {
                    self.add_source_partials(&HeldRead::Limit(link.limit), g * jacobian[link.partial], partials);
                }
            }
        }
    }

    /// The right side term `t` adds through its partials against `STIM` inputs, `w` its response.
    fn stimulus(&self, t: &TermPlan, w: Complex64, out: &mut ComplexStamps) {
        for (source, g) in self.source_partials(t) {
            let x = &self.instance.sources[source];
            if x.kind == SmallSignalSourceKind::Stimulus {
                Self::stamp_source(t, -(w * g * self.phasor(x)), out);
            }
        }
    }

    /// The `F64` at byte `offset` of a source's strength, 0 when no function writes it.
    fn strength(&self, x: &SourcePlan, offset: usize) -> f64 {
        x.strength.map_or(0.0, |(f, w)| RealCell::read(self.state.functions[f].out[w].get(offset..).unwrap_or_default()))
    }

    /// The phasor `RE + j·IM` of a stimulus: its strength's real part at byte 0, its imaginary part at byte 8.
    fn phasor(&self, x: &SourcePlan) -> Complex64 {
        Complex64::new(self.strength(x, 0), self.strength(x, RealCell::WIDTH))
    }

    /// The injection of small-signal source `source`: per row, the sum over the terms that read it of `±w·g`,
    /// `w` the term's response at the frequency.
    fn injection_rows(&self, source: usize) -> Vec<(AnalogReference, Complex64)> {
        let mut rows: Vec<(AnalogReference, Complex64)> = Vec::new();
        let mut add = |row: &Option<AnalogReference>, value: Complex64| {
            let Some(row) = row else { return };
            match rows.iter_mut().find(|(known, _)| known.index() == row.index()) {
                Some((_, sum)) => *sum += value,
                None => rows.push((row.clone(), value)),
            }
        };
        for term in &self.instance.terms {
            let response = self.response(term);
            for (_, g) in self.source_partials(term).into_iter().filter(|(read, _)| *read == source) {
                let value = response * g;
                add(&term.plus, value);
                add(&term.minus, -value);
            }
        }
        rows
    }

    /// Appends one column per noise source of the instance.
    pub(crate) fn noise_columns(&self, out: &mut Vec<NoiseColumn>) {
        for (position, input) in self.instance.sources.iter().enumerate().filter(|(_, input)| input.kind == SmallSignalSourceKind::Noise) {
            out.push(NoiseColumn {
                name: format!("{}.{}", self.instance.path, input.name),
                instance: self.instance.path.clone(),
                input: position,
                psd: self.strength(input, 0),
                rows: self.injection_rows(position),
            });
        }
    }

    /// Appends one column per stimulus of the instance.
    pub(crate) fn stimulus_columns(&self, out: &mut Vec<StimulusColumn>) {
        for (position, input) in self.instance.sources.iter().enumerate().filter(|(_, input)| input.kind == SmallSignalSourceKind::Stimulus) {
            let phasor = self.phasor(input);
            out.push(StimulusColumn {
                name: format!("{}.{}", self.instance.path, input.name),
                phase: phasor.im.atan2(phasor.re),
                rows: self.injection_rows(position),
            });
        }
    }

    /// The linearization of `term`, with the response of its operator at the frequency.
    pub(crate) fn term_linearization(&self, term: &TermPlan) -> TermLinearization {
        let response = self.response(term);
        let mut unknowns: Vec<_> = Limits::new(self.instance).linear(term, self.state).cols().map(|(column, partial)| (column.clone(), response * partial)).collect();
        let sources = self.source_partials(term).into_iter();
        let mut noise: Vec<_> = sources.filter(|(source, _)| self.instance.sources[*source].kind == SmallSignalSourceKind::Noise).map(|(source, g)| (source, response * g)).collect();
        for (output, partial) in self.output_partials(term) {
            let inner = self.term_linearization(output);
            unknowns.extend(inner.unknowns.into_iter().map(|(column, value)| (column, response * partial * value)));
            for (source, value) in inner.noise {
                let moved = response * partial * value;
                match noise.iter_mut().find(|(known, _)| *known == source) {
                    Some((_, sum)) => *sum += moved,
                    None => noise.push((source, moved)),
                }
            }
        }
        TermLinearization { unknowns, noise }
    }
}
