//! `BodyPlanBuilder`: plans one body, one method per table of its shape. The pins come first
//! (params, nodes, branch flows, rates, delays, the globals the body reads, the check pins, then
//! the digital pins), then the terms, the inputs and the functions, in the order the shape lists them.

use std::collections::BTreeMap;

use piperine_abi::layout::{BIT, F64};
use piperine_abi::raw::{GROUND, List, ShapeField, ShapeLayout, Str, leaf};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinFlag, DiscretePinSpecification, Linkage, LimitSpecification, SmallSignalSourceKind,
    SmallSignalSourceSpecification, TermEnd, TermOperator, TermSpecification, ToleranceSource,
};
use piperine_ir::{ValueAnalysisKind, Body, BranchKind, TypeConstant, DependencyTarget as Query, ValueType};

use super::{BodyPlan, FunctionPlan, InterfacePort, OutputSites, PlanMode, PlanPins, PlanShape, ReadSet, PlanReceived, PlanSource, PlanTarget, PlanTerm};
use crate::digital::{CarrierLayout, PlanDigital, ReactionPlan};
use crate::error::PlanError;
use crate::gradient::{BodyGradientReads, GradientPartials};
use crate::pin::PinLayout;
use crate::prepared::PreparedValues;

mod outputs;

/// The global pins a body reads: its temperature, whether the run set it, and the analysis kinds.
struct GlobalPins {
    temperature: Option<u32>,
    temperature_given: Option<u32>,
    analysis: Vec<(ValueAnalysisKind, u32)>,
}

/// The plan of one body under construction: the shape being filled, and what each branch receives.
pub(super) struct BodyPlanBuilder<'a> {
    body: Body<'a>,
    shape: PlanShape,
    received: Vec<PlanReceived>,
    prepared: PreparedValues,
    /// The partials against the reads of a gradient request; none in a build without one.
    gradient: GradientPartials<'a>,
}

impl<'a> BodyPlanBuilder<'a> {
    /// A builder of `body`'s plan, with an empty shape, whose functions are differentiated against `reads`.
    pub(super) fn new(body: Body<'a>, reads: &'a BodyGradientReads) -> Result<Self, PlanError> {
        let gradient = GradientPartials::of(body, reads)?;
        Ok(BodyPlanBuilder { body, shape: PlanShape::new(), received: BodyPlan::received(body), prepared: PreparedValues::of(body, &reads.params)?, gradient })
    }

    /// Plans the body, or names what it holds that has no layout.
    pub(super) fn build(mut self) -> Result<BodyPlan, PlanError> {
        let mut pins = self.pins()?;
        let terms = self.terms(&pins)?;
        pins.note_output_terms(&terms);
        self.inputs();
        let functions = self.functions(&pins, &terms);
        let reactions = PlanDigital::reactions(&mut self.shape, &pins, self.body);
        self.finish(functions, reactions, Vec::new())
    }

    /// Plans the interface of an external body: its params, then one `PORT` pin per carrier, with the direction of each
    /// port beside the shape; no terms, inputs, functions or reactions.
    pub(super) fn interface(mut self, ports: Vec<InterfacePort>) -> Result<BodyPlan, PlanError> {
        self.param_pins();
        PlanDigital::carrier_pins(&mut self.shape, self.body)?;
        self.finish(Vec::new(), Vec::new(), ports)
    }

    /// Freezes the shape into the plan, or names what the shape refused.
    fn finish(self, functions: Vec<FunctionPlan>, reactions: Vec<ReactionPlan>, ports: Vec<InterfacePort>) -> Result<BodyPlan, PlanError> {
        if let Some(refused) = self.shape.refusal() {
            return Err(PlanError::new(self.body.name(), refused.to_string()));
        }
        let builder = self.shape.into_builder();
        let shape = builder.freeze().map_err(|refused| PlanError::new(self.body.name(), format!("the shape is refused: {refused}")))?;
        Ok(BodyPlan { shape, builder, functions, reactions, prepared: self.prepared, ports })
    }

    /// The `file:line:col` text of the origin of branch `b`: where it was first written, else the body.
    fn branch_origin(&self, b: usize) -> String {
        BodyPlan::origin_text(self.received[b].origin.as_ref().unwrap_or(self.body.origin()))
    }

    /// The `file:line:col` text of where the first whole `ddt` of branch `b` was written, the
    /// origin of its `charge` term: the branch's own origin where the IR records none.
    fn charge_origin(&self, b: usize) -> String {
        self.received[b].ddt_origin.as_ref().map_or_else(|| self.branch_origin(b), BodyPlan::origin_text)
    }

    // ---- pins ---------------------------------------------------------------------------------

    /// Every pin of the shape, in the order it lists them.
    fn pins(&mut self) -> Result<PlanPins, PlanError> {
        let body = self.body;
        self.param_pins();
        let nodes = body.params().len() as u32;
        self.node_pins();
        let branches = self.branch_pins();
        let outputs = OutputSites::of(body);
        let derivatives = self.derivative_pins(&outputs);
        let delays = BodyPlan::delay_pins(&mut self.shape, body, &outputs);
        let convolutions = BodyPlan::convolution_pins(&mut self.shape, body, &outputs);
        let last_accepted = BodyPlan::last_accepted_pins(&mut self.shape, body, &outputs);
        let globals = self.global_pins();
        let checks = self.check_pins();
        let s = &mut self.shape;
        let carriers = PlanDigital::carrier_pins(s, body)?;
        let events = PlanDigital::event_pins(s, body);
        let crossed = PlanDigital::crossed_pins(s, body);
        let delayed = PlanDigital::delayed_pins(s, body);
        let timers = PlanDigital::timer_pins(s, body);
        let start = PlanDigital::start_pin(s, body);
        let rearms = PlanDigital::rearm_pins(s, body);
        let records = PlanDigital::record_pins(s, body)?;
        let tolerances = PlanDigital::tolerance_pins(s, body);
        let derivative_abstols = PlanDigital::derivative_abstol_pins(s, body);
        let charge_abstols = self.charge_abstol_pins();
        let s = &mut self.shape;
        let delay_maxima = PlanDigital::delay_maximum_pins(s, body);
        let convolution_tolerances = BodyPlan::convolution_tolerance_pins(s, body);
        let settle = PlanDigital::settle_pin(s, body);
        let element_drives = PlanDigital::element_drive_pins(s, body);
        let resolved = PlanDigital::resolved_pins(s, body)?;
        let session_parameters = BodyPlan::session_parameter_pins(s, body);
        let reached = PlanDigital::reached_pins(s, body);
        let resolution = PlanDigital::resolution_pin(s, body, &reached);
        let prepared = self.prepared_pin();
        let s = &mut self.shape;
        let watches = PlanDigital::watches(s, body, &events, &crossed, &tolerances);
        let caps = PlanDigital::step_bound_watches(s, body);
        let traces = PlanDigital::trace_watches(s, body)?;
        BodyPlan::operating_point_variables(s, body);
        Ok(PlanPins {
            nodes,
            branches,
            derivatives,
            delays,
            convolutions,
            temperature: globals.temperature,
            temperature_given: globals.temperature_given,
            analysis: globals.analysis,
            checks,
            carriers,
            events,
            crossed,
            watches,
            delayed,
            timers,
            start,
            rearms,
            reached,
            resolution,
            records,
            tolerances,
            caps,
            derivative_abstols,
            charge_abstols,
            delay_maxima,
            convolution_tolerances,
            last_accepted,
            settle,
            element_drives,
            resolved,
            traces,
            session_parameters,
            prepared,
            outputs,
            output_terms: BTreeMap::new(),
        })
    }

    /// The default of each param as the bytes its pin holds as `init`.
    fn param_defaults(&self) -> Vec<Vec<u8>> {
        let ir = self.body.ir();
        self.body
            .params()
            .iter()
            .map(|p| match p.default {
                Some(TypeConstant::Real(r)) => BodyPlan::real_bytes(r.get()),
                Some(TypeConstant::Bool(b)) => vec![u8::from(b)],
                // An integer param has a carrier's layout and bytes (`digital.rs`).
                // An integer constant of a struct or an enum is the levels word of its hand-written `Repr`.
                Some(c @ (TypeConstant::Integer(_) | TypeConstant::FloatBits(_))) => PinLayout::bytes_in(ir, &p.value_type, c).unwrap_or_default(),
                // A constant of an integer wider than 64 bits is a `U64` array, laid out as a composite's single leaf.
                Some(c @ TypeConstant::Wide(_)) => PinLayout::bytes_in(ir, &p.value_type, c).unwrap_or_default(),
                // A composite param has the layout and bytes of a composite carrier (`composite.rs`).
                Some(c @ TypeConstant::Aggregate(_)) => PinLayout::bytes_in(ir, &p.value_type, c).unwrap_or_default(),
                None => Vec::new(),
            })
            .collect()
    }

    /// Params, in declaration order (P5), each with its default as its initial value. A param with
    /// a `where` has a check pin, among the last pins of the shape (P6), which `check_pins` adds.
    fn param_pins(&mut self) {
        let body = self.body;
        let ir = body.ir();
        let defaults = self.param_defaults();
        for (p, init) in body.params().iter().zip(&defaults) {
            let composite = match PinLayout::in_ir(ir, &p.value_type) {
                Some(layout @ PinLayout::Composite(_)) => Some(layout),
                _ => None,
            };
            let composite_fields = composite.as_ref().map(PinLayout::fields).unwrap_or_default();
            let composite_layout = composite.as_ref().map(|c| c.layout(&composite_fields));
            let scalar = match &p.value_type {
                ValueType::Bool => &BIT,
                // a `str` param is the `TEXT_INDEX` leaf that indexes its text
                ty @ (ValueType::Text | ValueType::UnsignedInteger(_) | ValueType::Integer(_) | ValueType::F32 | ValueType::F16 | ValueType::F128) => CarrierLayout::of(ty).unwrap_or(&F64),
                // a unit enum is its tag (PI-02)
                ty @ ValueType::Enum(_) => CarrierLayout::in_ir(ir, ty).unwrap_or(&F64),
                // a real; a composite takes its own layout above, and no param holds a unit or a function
                ValueType::F64 | ValueType::Unit | ValueType::Tuple(_) | ValueType::Array(..) | ValueType::Struct(_) | ValueType::Fn(..) => &F64,
            };
            let layout = composite_layout.as_ref().unwrap_or(scalar);
            let at = BodyPlan::origin_text(&p.origin);
            let mut pin = DiscretePinSpecification::new(&p.name, layout, Linkage::parameter()).origin(&at);
            if !init.is_empty() {
                pin = pin.initial_value(init);
            }
            if p.structural {
                pin = pin.flag(DiscretePinFlag::Structural);
            }
            self.shape.discrete_pin(pin);
        }
    }

    /// Body nodes, ports and signals alike, with their nature's tolerances.
    fn node_pins(&mut self) {
        let body = self.body;
        let ir = body.ir();
        let inits: Vec<Vec<u8>> = body.nodes().iter().map(|n| n.initial_value.map_or_else(Vec::new, |r| BodyPlan::real_bytes(r.get()))).collect();
        for (n, init) in body.nodes().iter().zip(&inits) {
            let nature = ir.nature(n.nature);
            let at = BodyPlan::origin_text(&n.origin);
            let linkage = self.shape.next_port();
            let mut pin = ContinuousPinSpecification::new(&n.name, linkage)
                .origin(&at)
                .potential_tolerance(nature.potential().abstol.get())
                .flow_tolerance(nature.flow().map_or(0.0, |q| q.abstol.get()));
            if let Ok(bytes) = <[u8; 8]>::try_from(init.as_slice()) {
                pin = pin.hold_potential(f64::from_le_bytes(bytes));
            }
            self.shape.continuous_pin(pin);
        }
    }

    /// One private flow pin per potential branch.
    fn branch_pins(&mut self) -> Vec<Option<u32>> {
        let body = self.body;
        let mut branches = Vec::with_capacity(body.branches().len());
        for (b, branch) in body.branches().iter().enumerate() {
            branches.push(match branch.kind {
                BranchKind::Flow => None,
                // A switch branch has a potential branch's private flow unknown (§11 rule 2).
                BranchKind::Potential | BranchKind::Switch => {
                    let at = self.branch_origin(b);
                    let [potential, flow] = BodyPlan::branch_abstol(body, branch);
                    let name = format!("b{b}.flow");
                    let pin = ContinuousPinSpecification::new(&name, Linkage::private()).origin(&at);
                    Some(self.shape.continuous_pin(pin.potential_tolerance(potential).flow_tolerance(flow)))
                }
            });
        }
        branches
    }

    /// One private rate pin per derivative site, after the branch flow pins (ABI §6.1); `GROUND` for one of `outputs`.
    fn derivative_pins(&mut self, outputs: &OutputSites) -> Vec<u32> {
        let shape = &mut self.shape;
        self.body
            .derivatives()
            .iter()
            .enumerate()
            .map(|(k, site)| {
                if outputs.holds(PlanSource::Derivative(k as u32)) {
                    return GROUND;
                }
                let at = BodyPlan::origin_text(&site.origin);
                shape.continuous_pin(ContinuousPinSpecification::new(&format!("d{k}.rate"), Linkage::private()).origin(&at))
            })
            .collect()
    }

    /// The private `F64` pin `b<k>.charge.abstol` of each branch whose `ddt` addends give a tolerance (§14.5.2), a constant of the
    /// body: the pin holds it from the start.
    fn charge_abstol_pins(&mut self) -> Vec<Option<u32>> {
        let (shape, received) = (&mut self.shape, &self.received);
        received
            .iter()
            .enumerate()
            .map(|(b, received)| {
                let abstol = received.ddt_abstol?;
                let at = received.ddt_origin.as_ref().map_or_else(String::new, BodyPlan::origin_text);
                let (name, bytes) = (format!("b{b}.charge.abstol"), abstol.get().to_le_bytes());
                Some(shape.discrete_pin(DiscretePinSpecification::new(&name, &F64, Linkage::private()).origin(&at).initial_value(&bytes)))
            })
            .collect()
    }

    /// The `GLOBAL` pins the body reads: `temperature()`, whether the run set it, and one `BIT`
    /// per analysis kind it reads (`analysis(kind)`).
    fn global_pins(&mut self) -> GlobalPins {
        let body = self.body;
        let at = BodyPlan::origin_text(body.origin());
        let shape = &mut self.shape;
        let temperature = BodyPlan::reads_temperature(body).then(|| {
            shape.discrete_pin(DiscretePinSpecification::new("temperature", &F64, Linkage::temperature()).origin(&at))
        });
        // The `GLOBAL` `BIT` pin of whether the run set its temperature (`temperature()`'s given half).
        let temperature_given = BodyPlan::reads_temperature_given(body).then(|| {
            shape.discrete_pin(DiscretePinSpecification::new("temperature_given", &BIT, Linkage::temperature_given()).origin(&at))
        });
        let analysis: Vec<(ValueAnalysisKind, u32)> = BodyPlan::reads_analysis(body)
            .into_iter()
            .map(|kind| {
                let (linkage, name) = BodyPlan::analysis_pin(kind);
                (kind, shape.discrete_pin(DiscretePinSpecification::new(name, &BIT, linkage).origin(&at)))
            })
            .collect();
        GlobalPins { temperature, temperature_given, analysis }
    }

    /// The check pins: a private `BIT` per `where`, written by `check:<p>`: a where condition (ABI `WHERE_CONDITION`).
    fn check_pins(&mut self) -> Vec<Option<u32>> {
        let mut checks = Vec::with_capacity(self.body.params().len());
        for p in self.body.params() {
            checks.push(p.check.map(|_| {
                let at = BodyPlan::origin_text(&p.origin);
                let name = p.check_name();
                let pin = DiscretePinSpecification::new(&name, &BIT, Linkage::private()).origin(&at);
                self.shape.discrete_pin(pin.flag(DiscretePinFlag::WhereCondition))
            }));
        }
        checks
    }

    /// The private pin `prepared:values`: the bytes of the prepared values one after another, then the byte that says whether a
    /// fault is held when computing them can fault.
    fn prepared_pin(&mut self) -> Option<u32> {
        if self.prepared.is_empty() {
            return None;
        }
        let at = BodyPlan::origin_text(self.body.origin());
        let fields = [ShapeField { name: Str::from_static("values"), leaf: leaf::U8, offset: 0, count: self.prepared.size() }];
        let layout = ShapeLayout { size: self.prepared.size(), align: 1, fields: List::from_slice(&fields) };
        Some(self.shape.discrete_pin(DiscretePinSpecification::new("prepared:values", &layout, Linkage::private()).origin(&at)))
    }

    // ---- terms and inputs ---------------------------------------------------------------------

    /// Every term, in the order the shape lists them: the branch terms, the derivative sites'
    /// rate and state terms, then the delay sites', then the convolution sites', then the last-accepted sites', then
    /// the readouts of the explicit nodes the host reads.
    fn terms(&mut self, pins: &PlanPins) -> Result<Vec<PlanTerm>, PlanError> {
        let mut terms = Vec::new();
        self.branch_terms(pins, &mut terms)?;
        self.derivative_terms(pins, &mut terms);
        BodyPlan::delay_terms(&mut self.shape, self.body, pins, &mut terms);
        BodyPlan::convolution_terms(&mut self.shape, self.body, pins, &mut terms);
        BodyPlan::last_accepted_terms(&mut self.shape, self.body, pins, &mut terms);
        BodyPlan::signal_terms(&mut self.shape, self.body, &mut terms);
        Ok(terms)
    }

    /// The terms of each branch: a flow branch has a `FLOW` term for its direct addends and a `DDT`
    /// term for its `ddt` addends; a potential branch has the two `FLOW` terms of ABI §6.1.
    fn branch_terms(&mut self, pins: &PlanPins, terms: &mut Vec<PlanTerm>) -> Result<(), PlanError> {
        let body = self.body;
        for (b, branch) in body.branches().iter().enumerate() {
            let (at, charge_at) = (self.branch_origin(b), self.charge_origin(b));
            let (plus, minus) = (pins.terminal(body, branch.plus)?, pins.terminal(body, branch.minus)?);
            let charge_tolerance = self.shape.tolerance(pins.charge_abstol(b as u32));
            let shape = &mut self.shape;
            let mut term = |name: String, operator: TermOperator, plus: u32, minus: u32, what: PlanTerm| {
                let (plus, minus) = (shape.term_end(plus), shape.term_end(minus));
                let at = if operator == TermOperator::TimeDerivative { &charge_at } else { &at };
                let tolerance = if operator == TermOperator::TimeDerivative { charge_tolerance } else { ToleranceSource::SessionDefault };
                shape.term(TermSpecification::new(&name, operator, plus, minus).origin(at).state_tolerance(tolerance));
                terms.push(what);
            };
            let received = &self.received[b];
            let b32 = b as u32;
            match (branch.kind, pins.branches[b]) {
                (BranchKind::Potential | BranchKind::Switch, Some(f)) => {
                    term(format!("b{b}.flow"), TermOperator::Direct, plus, minus, PlanTerm::Current(b32));
                    term(format!("b{b}.eq"), TermOperator::Direct, f, GROUND, PlanTerm::Eq(b32));
                    if received.ddt {
                        term(format!("b{b}.charge"), TermOperator::TimeDerivative, f, GROUND, PlanTerm::Charge(b32));
                    }
                }
                _ => {
                    if received.direct {
                        term(format!("b{b}.flow"), TermOperator::Direct, plus, minus, PlanTerm::Flow(b32));
                    }
                    if received.ddt {
                        term(format!("b{b}.charge"), TermOperator::TimeDerivative, plus, minus, PlanTerm::Charge(b32));
                    }
                }
            }
        }
        Ok(())
    }

    /// Derivative sites: the rate term `u` and the state term `-x`, after the branch terms. A site only the host reads has the state
    /// term alone, of value `x`, which names no pin.
    fn derivative_terms(&mut self, pins: &PlanPins, terms: &mut Vec<PlanTerm>) {
        for (k, site) in self.body.derivatives().iter().enumerate() {
            let (k, at) = (k as u32, BodyPlan::origin_text(&site.origin));
            let rate = self.shape.term_end(pins.derivative(k));
            let tolerance = self.shape.tolerance(pins.derivative_abstol(k));
            let shape = &mut self.shape;
            let mut term = |name: &str, operator: TermOperator, tolerance: ToleranceSource, what: PlanTerm| {
                shape.term(TermSpecification::new(name, operator, rate, TermEnd::Ground).origin(&at).state_tolerance(tolerance));
                terms.push(what);
            };
            if !pins.is_output(PlanTerm::DerivativeState(k)) {
                term(&format!("d{k}.rate"), TermOperator::Direct, ToleranceSource::SessionDefault, PlanTerm::DerivativeRate(k));
            }
            term(&format!("d{k}.state"), TermOperator::TimeDerivative, tolerance, PlanTerm::DerivativeState(k));
        }
    }

    /// Inputs: limits, then stimuli, each named after its site, then the noise sources.
    fn inputs(&mut self) {
        let body = self.body;
        for site in body.limits() {
            let at = BodyPlan::origin_text(&site.origin);
            self.shape.limit(LimitSpecification::new(&site.name).origin(&at));
        }
        for site in body.stimuli() {
            let at = BodyPlan::origin_text(&site.origin);
            self.shape.small_signal_source(SmallSignalSourceSpecification::new(&site.name, SmallSignalSourceKind::Stimulus).origin(&at));
        }
        BodyPlan::noise_inputs(&mut self.shape, body);
    }

    // ---- functions ----------------------------------------------------------------------------

    /// Functions: one per site, then the terms, the outputs only the host reads, the operating-point variables and the readouts, then one per check, bound step and derivative
    /// tolerance, then the digital ones and the delay bounds, last the one that computes the prepared values.
    fn functions(&mut self, pins: &PlanPins, terms: &[PlanTerm]) -> Vec<FunctionPlan> {
        let body = self.body;
        let mut functions = Vec::new();
        self.limit_functions(pins, terms, &mut functions);
        self.stimulus_functions(pins, terms, &mut functions);
        BodyPlan::noise_functions(&mut self.shape, pins, terms, body, &self.prepared, &mut functions);
        BodyPlan::terms_function(&mut self.shape, pins, terms, body, &self.prepared, &self.gradient, &mut functions);
        self.output_functions(pins, terms, &mut functions);
        BodyPlan::operating_point_functions(&mut self.shape, pins, terms, body, &self.prepared, &mut functions);
        BodyPlan::signals_function(&mut self.shape, pins, terms, body, &self.prepared, &mut functions);
        self.check_functions(pins, terms, &mut functions);
        self.cap_functions(pins, terms, &mut functions);
        functions.extend(PlanDigital::functions(&mut self.shape, pins, body, &self.gradient));
        self.derivative_abstol_functions(pins, terms, &mut functions);
        BodyPlan::delay_functions(&mut self.shape, pins, terms, body, &mut functions);
        BodyPlan::convolution_functions(&mut self.shape, pins, terms, body, &self.prepared, &mut functions);
        self.prepared_function(pins, terms, &mut functions);
        functions
    }

    /// `limit:<site>` per `limit` site.
    fn limit_functions(&mut self, pins: &PlanPins, terms: &[PlanTerm], functions: &mut Vec<FunctionPlan>) {
        let body = self.body;
        for (k, site) in body.limits().iter().enumerate() {
            let k = k as u32;
            // the proposal takes partials against what flows into it, and the function reads all it runs
            let (set, flowing) = (ReadSet::target(body, Query::Limit(k)), ReadSet::partials(body, Query::Limit(k)));
            let mut plan = BodyPlan::function(PlanMode::Limit(k), &self.prepared.read_by(PlanMode::Limit(k), set), vec![(PlanTarget::Proposed(k), Some(&flowing)), (PlanTarget::Limited(k), None)]);
            plan.reads.extend([PlanSource::LimitLast(k), PlanSource::LimitAge(k)]);
            // a site that reads `static()` itself already has the ambient among its reads
            if !plan.reads.contains(&PlanSource::Static) {
                plan.reads.push(PlanSource::Static);
            }
            self.gradient.declare(&mut plan);
            let name = format!("limit:{}", site.name);
            BodyPlan::declare(&mut self.shape, pins, terms, body, &name, &BodyPlan::origin_text(&site.origin), &plan);
            functions.push(plan);
        }
    }

    /// `stim:<k>` per `ac_stim` site.
    fn stimulus_functions(&mut self, pins: &PlanPins, terms: &[PlanTerm], functions: &mut Vec<FunctionPlan>) {
        let body = self.body;
        for (k, site) in body.stimuli().iter().enumerate() {
            let k = k as u32;
            let set = ReadSet::target(body, Query::Stimulus(k));
            let plan = BodyPlan::function(PlanMode::Stimulus(k), &self.prepared.read_by(PlanMode::Stimulus(k), set), vec![(PlanTarget::StimulusReal(k), None), (PlanTarget::StimulusImaginary(k), None)]);
            BodyPlan::declare(&mut self.shape, pins, terms, body, &format!("stim:{k}"), &BodyPlan::origin_text(&site.origin), &plan);
            functions.push(plan);
        }
    }

    /// `prepared:values`, which computes the prepared values: it reads params and `GLOBAL` pins alone, so it is a function of the
    /// parameter cone (ABI §9.3) and runs when one of them changes.
    fn prepared_function(&mut self, pins: &PlanPins, terms: &[PlanTerm], functions: &mut Vec<FunctionPlan>) {
        if self.prepared.is_empty() {
            return;
        }
        let body = self.body;
        let plan = BodyPlan::function(PlanMode::Prepared, &ReadSet(self.prepared.reads().clone()), vec![(PlanTarget::Prepared, None)]);
        BodyPlan::declare(&mut self.shape, pins, terms, body, "prepared:values", &BodyPlan::origin_text(body.origin()), &plan);
        functions.push(plan);
    }

    /// `check:<p>` per param with a `where`: it reads what the condition reads and writes the check pin.
    fn check_functions(&mut self, pins: &PlanPins, terms: &[PlanTerm], functions: &mut Vec<FunctionPlan>) {
        let body = self.body;
        for (p, param) in body.params().iter().enumerate() {
            if param.check.is_none() {
                continue;
            }
            let p = p as u32;
            let set = ReadSet::target(body, Query::Check(p));
            let plan = BodyPlan::function(PlanMode::Check(p), &set, vec![(PlanTarget::Check(p), None)]);
            BodyPlan::declare(&mut self.shape, pins, terms, body, &param.check_name(), &BodyPlan::origin_text(&param.origin), &plan);
            functions.push(plan);
        }
    }

    /// `cap:<site>` per `bound_step` site.
    fn cap_functions(&mut self, pins: &PlanPins, terms: &[PlanTerm], functions: &mut Vec<FunctionPlan>) {
        let body = self.body;
        for (site, _) in &pins.caps {
            let set = ReadSet::target(body, Query::BoundStep(*site));
            let plan = BodyPlan::function(PlanMode::Cap(*site), &self.prepared.read_by(PlanMode::Cap(*site), set), vec![(PlanTarget::Cap(*site), None)]);
            let at = BodyPlan::origin_text(body.origin());
            BodyPlan::declare(&mut self.shape, pins, terms, body, &format!("cap:{site}"), &at, &plan);
            functions.push(plan);
        }
    }

    /// `d<k>.abstol` per derivative site that gives an absolute tolerance.
    fn derivative_abstol_functions(&mut self, pins: &PlanPins, terms: &[PlanTerm], functions: &mut Vec<FunctionPlan>) {
        let body = self.body;
        for (k, site) in body.derivatives().iter().enumerate().filter(|(_, site)| site.abstol.is_some()) {
            let k = k as u32;
            let set = ReadSet::target(body, Query::DerivativeAbstol(k));
            let plan = BodyPlan::function(PlanMode::DerivativeAbstol(k), &set, vec![(PlanTarget::DerivativeAbstol(k), None)]);
            BodyPlan::declare(&mut self.shape, pins, terms, body, &format!("d{k}.abstol"), &BodyPlan::origin_text(&site.origin), &plan);
            functions.push(plan);
        }
    }
}
