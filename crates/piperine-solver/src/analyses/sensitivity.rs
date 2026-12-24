//! DC parameter-sensitivity stamp collection: the
//! `∂F/∂param` collector that, at the converged operating point, asks each
//! device instance for its parameter derivative — analytically through the
//! partials its shape declares against the param, by differencing
//! two evaluations otherwise.
//!
//! The fallback differences two assemblies at the **same** operating point
//! (the parameter is perturbed, the voltages are not) — never a re-solve — so
//! the adjoint economy (one transpose solve for every parameter) survives: only
//! `∂F/∂p` becomes approximate, never the solve count. The param moves as it
//! does in a run: every net the discrete functions compute from it moves with
//! it (a drive over params, the prepared values of an `analog` body), so a
//! term that reads the param only through one of them is differenced too.
//!
//! A param another one derives from in the source is a param of its own here, with a net of its own: only the host knows that it
//! moves, and [`ParamStampCollector::collect`] is always told. The derivative is then the chain rule over every one of them.
//!
//! Every derivative carries the engine that produced it, and the collector
//! names each instance that needed the fallback, by path — never a
//! silent accuracy change. The DC adjoint driver wraps this collector with
//! the real transpose solve.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use piperine_abi::raw::leaf;
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, EventPinIndex};
use piperine_digital_solver::pin_tables::{PinPlace, PinTables};
use piperine_abi::shape::specification::{Aspect, DiscretePinFlag, FunctionSpecification};
use piperine_abi::shape::view::ShapeView;
use piperine_analog_solver::device::{Assembly, SolveEnvironment};
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::net::DigitalNetId;
use crate::circuit::bind::{BindBound, BoundNet};
use crate::circuit::bind_pins::BindShapePins;

use crate::analyses::context::AnalysisContext;
use crate::analyses::gradient::ParamTangent;
use crate::analyses::parameter_reach::ParameterReach;
use piperine_analog_solver::netlist::AnalogReference;
use crate::circuit::instance::CircuitInstance;
use crate::circuit::result::Result;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_analog_solver::math::linear::Stamp;

pub use piperine_analog_solver::device::SensitivityEngine;

/// One parameter-derivative request: differentiate element `label`'s residual
/// w.r.t. its parameter `param`, at the converged operating point.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamRequest {
    /// Path of the device instance whose residual is differentiated.
    pub label: String,
    /// Name of the instance parameter to differentiate against.
    pub param: String,
}

/// The collected `∂F/∂param` for one request: residual-shaped stamps plus the
/// engine that produced them. `Stamp::RightHandSide(ref, ∂F_ref/∂param)` per MNA row.
#[derive(Debug, Clone)]
pub struct ParamDerivative {
    /// Path of the differentiated device instance.
    pub label: String,
    /// Name of the parameter used for differentiation.
    pub param: String,
    /// Residual derivative stamps indexed by analog equation.
    pub stamps: Vec<Stamp<AnalogReference, f64>>,
    /// Method used to obtain the derivative.
    pub engine: SensitivityEngine,
}


/// Collects `∂F/∂param` per request, recording which elements used the
/// stamp-perturbation fallback. One collector per operating point;
/// the converged node voltages are passed to [`ParamStampCollector::collect`].
pub struct ParamStampCollector<'a> {
    circuit: &'a mut CircuitInstance,
    context: AnalysisContext,
    /// Labels of elements that used the stamp-perturbation fallback.
    pub fallback_users: HashSet<String>,
    /// Skip the declared partials of a circuit of devices and always difference
    /// by re-evaluation (the oracle of the declared route).
    force_fallback: bool,
}

/// What one param's net gives of a derivative.
struct NetDerivative {
    /// The residual derivative stamps.
    stamps: Vec<Stamp<AnalogReference, f64>>,
    /// The method that gave them.
    engine: SensitivityEngine,
    /// The paths of the instances that needed a difference.
    differenced: Vec<String>,
}

/// A stamp position: a right-side row or a matrix entry.
#[derive(Hash, Eq, PartialEq)]
enum StampPosition {
    /// The right side of a row.
    RightHandSide(usize),
    /// The matrix entry at (row, column).
    Matrix(usize, usize),
}

impl<'a> ParamStampCollector<'a> {
    /// The finite-difference step for a parameter of `value`.
    fn step(value: f64) -> f64 {
        let base = value.abs().max(1e-12);
        // the one relative step of every difference of a param's derivative (`.sens`'s); absolute when the value is ~0
        (Assembly::RELATIVE_DIFFERENCE_STEP * base).max(1e-12)
    }

    /// Build `node index → AnalogReference` from the netlist's references, so the
    /// fallback can emit `Stamp::RightHandSide` for a computed row index.
    fn index_refs(refs: Vec<&AnalogReference>) -> HashMap<usize, AnalogReference> {
        let mut map = HashMap::new();
        for r in refs {
            if let Some(i) = r.index() {
                map.entry(i).or_insert_with(|| r.clone());
            }
        }
        map
    }

    /// `∂F/∂param = ((A_pert − A_nom)·V_op − (b_pert − b_nom)) / dp` per MNA row,
    /// as `Stamp::RightHandSide` entries. The residual is `A·V − b`; differencing the two
    /// stamp sets at the fixed operating point isolates the parameter's effect
    /// without touching the solution.
    fn diff_residual(
        nominal: &[Stamp<AnalogReference, f64>],
        perturbed: &[Stamp<AnalogReference, f64>],
        op: &[f64],
        dp: f64,
        ref_map: &HashMap<usize, AnalogReference>,
    ) -> Vec<Stamp<AnalogReference, f64>> {
        let nom = Self::tally(nominal);
        let pert = Self::tally(perturbed);
        let contrib = Self::row_contributions(&nom, &pert, op);

        let mut out: Vec<Stamp<AnalogReference, f64>> = Vec::new();
        for (i, c) in contrib {
            let v = c / dp;
            if v != 0.0
                && let Some(r) = ref_map.get(&i)
            {
                out.push(Stamp::RightHandSide(r.clone(), v));
            }
        }
        out
    }

    /// The stamps summed per position, ground entries dropped.
    fn tally(stamps: &[Stamp<AnalogReference, f64>]) -> HashMap<StampPosition, f64> {
        let mut into: HashMap<StampPosition, f64> = HashMap::new();
        for s in stamps {
            match s {
                Stamp::RightHandSide(r, v) => {
                    if let Some(i) = r.index() {
                        *into.entry(StampPosition::RightHandSide(i)).or_default() += *v;
                    }
                }
                Stamp::Matrix(r, c, v) => {
                    if let (Some(ri), Some(ci)) = (r.index(), c.index()) {
                        *into.entry(StampPosition::Matrix(ri, ci)).or_default() += *v;
                    }
                }
            }
        }
        into
    }

    /// The change of each row of the residual `A·V − b` between the `nominal` and `perturbed` stamps at `op`: a changed
    /// right side `Δb` contributes `−Δb` and a changed matrix entry `ΔA` contributes `ΔA·V_op`.
    fn row_contributions(nominal: &HashMap<StampPosition, f64>, perturbed: &HashMap<StampPosition, f64>, op: &[f64]) -> HashMap<usize, f64> {
        let mut contrib: HashMap<usize, f64> = HashMap::new();
        let apply = |key: &StampPosition, delta: f64, contrib: &mut HashMap<usize, f64>| {
            if delta == 0.0 {
                return;
            }
            match key {
                // Residual = A·V − b → −Δb contributes −delta.
                StampPosition::RightHandSide(i) => *contrib.entry(*i).or_default() -= delta,
                // ΔA contributes ΔA·V_op.
                StampPosition::Matrix(ri, ci) => {
                    let vj = op.get(*ci).copied().unwrap_or(0.0);
                    *contrib.entry(*ri).or_default() += delta * vj;
                }
            }
        };
        for (key, pv) in perturbed {
            apply(key, pv - nominal.get(key).copied().unwrap_or(0.0), &mut contrib);
        }
        for (key, nv) in nominal {
            if !perturbed.contains_key(key) {
                apply(key, -nv, &mut contrib);
            }
        }
        contrib
    }

    /// The net of the parameter `req` names, refusing what a sensitivity is not defined for: an unknown instance or
    /// parameter, a `STRUCTURAL` one, one with no `f64` at byte `real`.
    fn requested_net(bound: &BindBound, req: &ParamRequest, real: u32) -> Result<DigitalNetId> {
        let sens = |detail: String| AnalogError::simple(SolverDomain::Sensitivity, detail);
        let Some(inst) = bound.names.instances.iter().position(|p| *p == req.label) else {
            return Err(sens(format!("no instance `{}`", req.label)));
        };
        let facts = BindShapePins::of(bound.analog.plan().shape(inst)).map_err(|e| sens(format!("`{}`: {e}", req.label)))?;
        let params = facts.parameter_names();
        let Some((_, pin)) = facts.parameter(&req.param) else {
            return Err(sens(format!(
                "`{}` declares no parameter `{}`; available: {}",
                req.label,
                req.param,
                if params.is_empty() { "(none)".to_string() } else { params.join(", ") }
            )));
        };
        if pin.has(DiscretePinFlag::Structural) {
            return Err(sens(format!(
                "`{}.{}` is STRUCTURAL — sensitivities are only defined for params a host may write during a run",
                req.label, req.param
            )));
        }
        let holds = |offset: u32, count: u32| real.checked_sub(offset).is_some_and(|within| within % 8 == 0 && within / 8 < count);
        if !pin.layout.fields.iter().any(|field| field.leaf == leaf::F64 && holds(field.offset, field.count)) {
            return Err(sens(format!("`{}.{}` is not Real-typed — only Real parameters are differentiable", req.label, req.param)));
        }
        let net = bound.names.params[&(req.label.clone(), req.param.clone())];
        Ok(net)
    }

    /// The analytic derivative: the declared partials chained from the param's net to every pin it reaches, handed to
    /// each instance's `param_stamps`; empty when no declared path reaches a term. With it, the paths of the instances
    /// whose steady gain of a `CONVOLUTION` term was differenced (`Assembly::differences_steady_gain`).
    fn analytic_stamps(bound: &mut BindBound, net: DigitalNetId, op: &[f64], amb: SolveEnvironment) -> Result<(Vec<Stamp<AnalogReference, f64>>, Vec<String>)> {
        let derivs = Self::net_derivatives(bound, net)?;
        let mut stamps = Vec::new();
        let mut differenced = Vec::new();
        for j in 0..bound.names.instances.len() {
            let wrt: Vec<(DiscretePinIndex, f64)> = bound.names.pins[j]
                .discrete
                .iter()
                .enumerate()
                .filter_map(|(row, site)| match site {
                    BoundNet::Net(n) => derivs.get(n).map(|d| (DiscretePinIndex::at(row as u32), *d)),
                    _ => None,
                })
                .collect();
            if !wrt.is_empty() {
                stamps.extend(bound.analog.param_stamps(j, &wrt, op, amb)?);
                if bound.analog.differences_steady_gain(j, &wrt) {
                    differenced.push(bound.names.instances[j].clone());
                }
            }
        }
        Ok((stamps, differenced))
    }

    /// The derivative of every net's bytes with respect to the param on `net`: 1 on the
    /// param's own net, and across each discrete function the sum over its declared
    /// partials (read net derivative times the partial), evaluated at the engine's
    /// present net values.
    fn net_derivatives(bound: &BindBound, net: DigitalNetId) -> Result<HashMap<DigitalNetId, f64>> {
        let plan = bound.digital.plan();
        let mut edges: Vec<(DigitalNetId, DigitalNetId, f64)> = Vec::new();
        for node in plan.analysis().functions() {
            edges.extend(Self::function_edges(bound, node.instance as usize, node.function_index)?);
        }
        let mut derivs: HashMap<DigitalNetId, f64> = HashMap::from([(net, 1.0)]);
        for _ in 0..=edges.len() {
            let mut next: HashMap<DigitalNetId, f64> = HashMap::from([(net, 1.0)]);
            for (rn, wn, g) in &edges {
                if let Some(d) = derivs.get(rn) {
                    *next.entry(*wn).or_default() += g * d;
                }
            }
            if next == derivs {
                break;
            }
            derivs = next;
        }
        Ok(derivs)
    }

    /// The net a pin is bound to through `sites`: the pin the read or write of `aspect` at table row `index`
    /// names, when it names one on a net.
    fn site_net(sites: &PinTables<BoundNet>, aspect: Aspect, index: u32) -> Option<DigitalNetId> {
        let place = match aspect {
            Aspect::DiscretePinValue | Aspect::DiscretePinPrevious | Aspect::DiscretePinChanged => PinPlace::Discrete(DiscretePinIndex::at(index)),
            Aspect::EventPinFired => PinPlace::Event(EventPinIndex::at(index)),
            Aspect::ContinuousPinValue => PinPlace::Continuous(ContinuousPinIndex::at(index)),
            _ => return None,
        };
        match sites.get(place) {
            Some(BoundNet::Net(n)) => Some(*n),
            _ => None,
        }
    }

    /// The input bytes of function `f`: each `DiscretePinValue` read the engine's present bytes of its net, zero for any other.
    fn function_inputs(bound: &BindBound, sites: &PinTables<BoundNet>, f: &FunctionSpecification<'_>) -> Vec<Vec<u8>> {
        f.reads
            .iter()
            .map(|typed| {
                let len = typed.byte_length as usize;
                let (aspect, index) = (typed.read.aspect(), typed.read.index());
                match Self::site_net(sites, aspect, index).filter(|_| aspect == Aspect::DiscretePinValue) {
                    Some(n) => {
                        let mut bytes = bound.digital.read(n).to_vec();
                        bytes.resize(len, 0);
                        bytes
                    }
                    None => vec![0; len],
                }
            })
            .collect()
    }

    /// The edges of function `function_index` of instance `instance`: `(read net, written net, partial)` for each declared
    /// partial between two nets, the function evaluated at the engine's present net values with every partial seeded.
    /// The frame is indexed by position: one buffer per read and per write, and a partial's value at its own
    /// position.
    fn function_edges(bound: &BindBound, instance: usize, function_index: u32) -> Result<Vec<(DigitalNetId, DigitalNetId, f64)>> {
        let sens = |detail: String| AnalogError::simple(SolverDomain::Sensitivity, detail);
        let inst = &bound.digital.plan().instances[instance];
        let shape = inst.handle.shape();
        let view = ShapeView::of(shape).map_err(|e| sens(format!("{}: {e}", inst.path)))?;
        let (_, f) = view.functions().nth(function_index as usize).ok_or_else(|| sens(format!("{}: an analyzed function is gone", inst.path)))?;
        if f.partials.is_empty() {
            return Ok(Vec::new());
        }
        let sites = &bound.names.pins[instance];
        let inputs = Self::function_inputs(bound, sites, f);
        let input: Vec<&[u8]> = inputs.iter().map(Vec::as_slice).collect();
        let mut out: Vec<Vec<u8>> = f.writes.iter().map(|typed| vec![0; typed.byte_length as usize]).collect();
        let mut output: Vec<&mut [u8]> = out.iter_mut().map(Vec::as_mut_slice).collect();
        let mut jac = vec![0.0; f.partials.len()];
        let seed = vec![1u8; f.partials.len()];
        bound
            .digital
            .plan()
            .evaluate(instance, function_index, &input, &mut output, &seed, &mut jac)
            .map_err(|e| sens(format!("instance `{}`: function `{}`: {e}", inst.path, f.name)))?;
        let mut edges = Vec::new();
        for (position, p) in f.partials.iter().enumerate() {
            let (Some(r), Some(w)) = (f.reads.get(p.read.position() as usize), f.writes.get(p.write.position() as usize)) else { continue };
            let reads = Self::site_net(sites, r.read.aspect(), r.read.index());
            let writes = Self::site_net(sites, w.write.aspect(), w.write.index());
            if let (Some(rn), Some(wn)) = (reads, writes) {
                edges.push((rn, wn, jac[position]));
            }
        }
        Ok(edges)
    }

    /// The DC stamps at `op` with the param on `moved.0` holding the bytes `moved.1`: each analog slot whose net moves with
    /// the param, its own among them, takes the moved bytes for the evaluation and its present ones back after it.
    fn stamps_with(bound: &mut BindBound, moved: (DigitalNetId, &[u8]), op: &[f64], amb: SolveEnvironment) -> Result<Vec<Stamp<AnalogReference, f64>>> {
        let digital = |error: DigitalError| AnalogError::simple(SolverDomain::Sensitivity, error.to_string());
        let mut present = Vec::new();
        for (net, bytes) in bound.digital.definitions_at(moved.0, moved.1).map_err(digital)? {
            let now = bound.digital.read_analog(net);
            for (slot, range) in Self::slots_of(bound, net) {
                let (Some(from), Some(to)) = (Self::part(&now, &range), Self::part(&bytes, &range)) else {
                    return Err(AnalogError::simple(SolverDomain::Sensitivity, format!("internal error: slot {slot} of `{}` lies outside its bytes", bound.digital.net_name(net))));
                };
                present.push((slot, from.to_vec()));
                bound.analog.set_discrete(slot, to);
            }
        }
        let stamps = bound.analog.linearize_dc(op, amb);
        for (slot, bytes) in &present {
            bound.analog.set_discrete(*slot, bytes);
        }
        stamps
    }

    /// The bytes of `whole` in `range`, or all of them with none.
    fn part<'b>(whole: &'b [u8], range: &Option<Range<usize>>) -> Option<&'b [u8]> {
        match range {
            Some(range) => whole.get(range.clone()),
            None => Some(whole),
        }
    }

    /// The analog slots that hold `net`, each with its range in the bytes the engine hands the analog side for the net: none for
    /// a net that is no array, whose one slot holds them all.
    fn slots_of(bound: &BindBound, net: DigitalNetId) -> Vec<(u32, Option<Range<usize>>)> {
        let spec = &bound.digital.plan().nets[net.0 as usize];
        if spec.count == 0 {
            return bound.names.slots.get(&net).map(|slot| (*slot, None)).into_iter().collect();
        }
        let mut base = 0;
        let mut slots = Vec::new();
        for (slot, _, length) in bound.names.array_slots(net, spec.count) {
            let bytes = length as usize * spec.size as usize;
            slots.push((slot.position() as u32, Some(base..base + bytes)));
            base += bytes;
        }
        slots
    }

    /// Prepares a collector over the circuit and its analysis context.
    pub fn new(circuit: &'a mut CircuitInstance, context: AnalysisContext) -> Self {
        Self { circuit, context, fallback_users: HashSet::new(), force_fallback: false }
    }

    /// For a circuit of devices: difference by re-evaluation only, ignoring the
    /// declared partials against params.
    pub fn finite_difference_only(mut self) -> Self {
        self.force_fallback = true;
        self
    }

    /// Collect `∂F/∂param` for `req` at the converged operating point `op`
    /// (node voltages indexed by [`AnalogReference::index`]). No re-solve: the
    /// analytic path reads the cached kernel; the fallback re-stamps at the
    /// same voltages. Fails loud (reusing `.sens`'s rule) for an unknown
    /// element/parameter, a rebuild-class parameter, or a non-Real parameter.
    ///
    /// Every param of `moves` moves with it by its own derivative: those the source derives from the requested one, which are params of
    /// their own in the circuit; none when it moves alone. The requested one itself, by 1, may be among them or not.
    pub fn collect(&mut self, req: &ParamRequest, moves: &[ParamTangent], op: &[f64]) -> Result<ParamDerivative> {
        let own = ParamTangent { label: req.label.clone(), param: req.param.clone(), leaf: 0, value: 1.0 };
        let derived = moves.iter().filter(|moved| (&moved.label, &moved.param, moved.leaf) != (&own.label, &own.param, own.leaf));
        let mut parts = Vec::new();
        for moved in std::iter::once(&own).chain(derived) {
            let part = self.collect_device(moved, op)?;
            parts.push((moved.value, part));
        }
        // a param nothing reads gives nothing of the sum, and its method is none of the result's
        if parts.iter().any(|(_, part)| !part.stamps.is_empty()) {
            parts.retain(|(_, part)| !part.stamps.is_empty());
        }
        let mut derivative = ParamDerivative { label: own.label, param: own.param, stamps: Vec::new(), engine: SensitivityEngine::Analytic };
        for (value, part) in parts {
            self.fallback_users.extend(part.differenced);
            if derivative.engine == SensitivityEngine::Analytic || part.engine == SensitivityEngine::StampPerturbation {
                derivative.engine = part.engine;
            }
            derivative.stamps.extend(part.stamps.into_iter().map(|stamp| Self::scaled(stamp, value)));
        }
        Ok(derivative)
    }

    /// `stamp` times `factor`.
    fn scaled(stamp: Stamp<AnalogReference, f64>, factor: f64) -> Stamp<AnalogReference, f64> {
        match stamp {
            Stamp::RightHandSide(row, value) => Stamp::RightHandSide(row, factor * value),
            Stamp::Matrix(row, column, value) => Stamp::Matrix(row, column, factor * value),
        }
    }

    /// `∂F/∂param` of a circuit of devices, for the real of a param `moved` names. The param is addressed by instance
    /// path and `PARAM` pin name. The declared route seeds the partials against
    /// the param's pin and, chained through the declared partials of the
    /// discrete functions between it and the terms, against every pin the
    /// param reaches (ABI Annex D); where no declared path
    /// reaches a term, or a function on the way declares no partial, the
    /// derivative is a finite difference by re-evaluation at
    /// the same operating point (F5), every net computed from the param moved with it. A `STRUCTURAL` param fails loud: a
    /// derivative across a rebuild is not a sensitivity.
    fn collect_device(&mut self, moved: &ParamTangent, op: &[f64]) -> Result<NetDerivative> {
        let tolerances = self.context.tolerances.clone();
        let ref_map = Self::index_refs(self.circuit.netlist().all_references());
        let bound = &mut self.circuit.abi;
        let req = ParamRequest { label: moved.label.clone(), param: moved.param.clone() };
        let net = Self::requested_net(bound, &req, moved.leaf)?;
        let amb = SolveEnvironment { time: 0.0, frequency: 0.0, is_static: true, equilibrium: true, gmin: tolerances.gmin, source_scale: 1.0 };

        // the declared partials are the derivative only where no function on the way from the param is silent about it
        // (they are chained from the real at byte 0 of a net)
        if !self.force_fallback && moved.leaf == 0 && ParameterReach::of(bound, net)?.is_declared(bound)? {
            // the declared partials are read at each limit's `x̂`, which the last evaluation left: a difference over another param
            // leaves it at the moved param and not at the solution
            bound.analog.linearize_dc(op, amb)?;
            let (stamps, differenced) = Self::analytic_stamps(bound, net, op, amb)?;
            if !stamps.is_empty() {
                // an instance whose steady gain was differenced is named as a fallback user, never reported analytic
                let engine = if differenced.is_empty() { SensitivityEngine::Analytic } else { SensitivityEngine::SteadyGainDifference };
                return Ok(NetDerivative { stamps, engine, differenced });
            }
        }

        // No declared path (or forced): difference two evaluations at the same iterate.
        // The param's present value: the host's last write, else the net's `init`.
        let init = bound
            .host_writes
            .iter()
            .rev()
            .find(|(n, _)| *n == net)
            .map(|(_, b)| b.clone())
            .unwrap_or_else(|| bound.digital.plan().nets[net.0 as usize].initial_value.clone());
        let real = moved.leaf as usize..moved.leaf as usize + 8;
        let Some(value) = init.get(real.clone()).and_then(|bytes| bytes.try_into().ok()).map(f64::from_le_bytes) else {
            return Err(AnalogError::simple(SolverDomain::Sensitivity, format!("internal error: `{}.{}` holds no value at byte {}", req.label, req.param, moved.leaf)));
        };
        let dp = Self::step(value);
        // Central difference: the same iterate, the param moved by `±dp`.
        let mut at = |v: f64| -> Result<Vec<Stamp<AnalogReference, f64>>> {
            let mut bytes = init.clone();
            bytes[real.clone()].copy_from_slice(&v.to_le_bytes());
            Self::stamps_with(bound, (net, &bytes), op, amb)
        };
        let (plus, minus) = (at(value + dp), at(value - dp));
        let stamps = Self::diff_residual(&minus?, &plus?, op, 2.0 * dp, &ref_map);
        Ok(NetDerivative { stamps, engine: SensitivityEngine::StampPerturbation, differenced: vec![req.label] })
    }

}

