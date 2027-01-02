//! One point of a batch, run: a session of its design opened, its values written, its analysis run and judged.
//!
//! This is the one place a value of a batch is written: a structural value is a param of the point's request, which its design
//! was built with; every other is written with the request's own params as the session opens, all of them together, so each
//! `where` is judged on the values the point runs with.

use piperine_ir::Ir;

use super::PointResult;
use super::declared_checks::Judging;
use crate::cancel::CancelToken;
use crate::compiled_design::{CompiledDesign, DesignStructure};
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::param_text::{ParamText, ParamTextScalar};
use crate::params::Params;
use crate::record::Record;
use crate::request::RunSpec;
use crate::run_sink::RunSink;
use crate::session::{ParamTarget, Session};

/// One point of a batch, to be run.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BatchPoint {
    /// Its number in the batch.
    pub(crate) index: u32,
    /// The value of each param it sets, by full path, in the order given.
    pub(crate) values: Vec<(String, HostValue)>,
}

/// The sink of a point's run: every record the request's streams show, kept for the batch's sink. The session judges the run.
#[derive(Default)]
struct PointRecords {
    /// The records so far, in the order the solver delivered them.
    records: Vec<Record>,
}

impl RunSink for PointRecords {
    fn record(&mut self, record: &Record) {
        self.records.push(record.clone());
    }
}

/// A point that is done: run, or refused, or failed.
#[derive(Debug)]
pub(crate) struct PointOutcome {
    /// The point's number in the batch.
    pub(crate) index: u32,
    /// The value of each param it set, by full path, in the order given.
    pub(crate) values: Vec<(String, HostValue)>,
    /// What its run gave, or the first refusal or failure.
    pub(crate) result: Result<PointResult, Failure>,
    /// What the design it ran on can judge; `Nothing` for a point that had none.
    pub(crate) judging: Judging,
}

impl BatchPoint {
    /// Opens a session of `design`, writes each value the design does not hold as structure, and runs the request. The session
    /// is made, run and dropped here. `cancel` stops the point; without it the token of `spec` does.
    pub(crate) fn run(self, design: &CompiledDesign, spec: &RunSpec, cancel: Option<&CancelToken>) -> PointOutcome {
        let result = self.simulate(design, spec, cancel);
        PointOutcome { index: self.index, values: self.values, result, judging: design.judging() }
    }

    /// The outcome of this point when `failure` stopped it before it had a session.
    pub(crate) fn failed(self, failure: Failure) -> PointOutcome {
        PointOutcome { index: self.index, values: self.values, result: Err(failure), judging: Judging::Nothing }
    }

    /// [`BatchPoint::run`] up to its first failure.
    fn simulate(&self, design: &CompiledDesign, spec: &RunSpec, cancel: Option<&CancelToken>) -> Result<PointResult, Failure> {
        let mut session = self.session(design, spec, cancel)?;
        let mut kept = PointRecords::default();
        let table = session.run(&mut kept).map_err(BatchPoint::of_the_run)?;
        Ok(PointResult { table, outcome: session.outcome().clone(), verdict: session.verdict(), records: kept.records, yield_share: None, draws_with_no_check: 0 })
    }

    /// The session of this point, its values written and its run not begun.
    pub(crate) fn session(&self, design: &CompiledDesign, spec: &RunSpec, cancel: Option<&CancelToken>) -> Result<Session, Failure> {
        let structural = StructuralValues::of(design.ir(), &self.values)?;
        let mut request = structural.request_on(design, spec)?;
        if let Some(token) = cancel {
            request.options.cancel = Some(token.clone());
        }
        if request.options.cancel.as_ref().is_some_and(CancelToken::is_cancelled) {
            return Err(Failure::Cancelled);
        }
        design.session_at(&request, &self.written(&structural))
    }

    /// The request of the batch made at this point on `design`, the design of its structure: `spec` with no batch key and with
    /// the values of the point among its params. A structural value the design holds already is not named, as in
    /// [`StructuralValues::request_on`], so the design is that of the request.
    pub(crate) fn request_on(&self, design: &CompiledDesign, spec: &RunSpec) -> Result<RunSpec, Failure> {
        let structural = StructuralValues::of(design.ir(), &self.values)?;
        structural.request_on(design, spec)?.with_values_in(design.ir(), &self.written(&structural))
    }

    /// The values of this point that are not in `structural`: what a session writes.
    fn written(&self, structural: &StructuralValues) -> Vec<(String, HostValue)> {
        self.values.iter().filter(|(path, _)| !structural.gives(path)).cloned().collect()
    }

    /// `failure`, of a run that began: a value the run itself gives (a `dc` sweep's) and a `where` refuses is a failure of the
    /// point, which was simulated, and not a refusal of the point's own values.
    fn of_the_run(failure: Failure) -> Failure {
        if failure.is_refused_by_where() {
            return Failure::Backend(format!("the run was refused a value: {failure}"));
        }
        failure
    }
}

impl PointOutcome {
    /// What the batch's sink is handed: a copy of what the run gave, or of the failure.
    pub(crate) fn shown(&self) -> Result<PointResult, Failure> {
        match &self.result {
            Ok(run) => Ok(run.clone()),
            Err(failure) => Err(failure.duplicate()),
        }
    }
}

/// The values of a point that choose the structure of its design.
pub(crate) struct StructuralValues {
    /// Each value, with the param it is given to and the path as the point writes it.
    given: Vec<StructuralValue>,
}

/// One value given to a structural param.
struct StructuralValue {
    /// The path as the point writes it.
    path: String,
    /// The param, or the leaf of a composite one.
    target: ParamTarget,
    /// The value.
    value: HostValue,
}

impl StructuralValues {
    /// The ones among `values` whose param the elaboration of `ir` took; `E0801` for a path that names no param.
    pub(crate) fn of(ir: &Ir, values: &[(String, HostValue)]) -> Result<StructuralValues, Failure> {
        let mut given = Vec::new();
        for (path, value) in values {
            let target = StructuralValue::target_of(ir, path, value)?;
            if target.param.fixes_design(ir) && !target.keeps_the_variant(ir, value) {
                given.push(StructuralValue { path: path.clone(), target, value: value.clone() });
            }
        }
        Ok(StructuralValues { given })
    }

    /// Whether the point sets no structural param.
    pub(crate) fn is_empty(&self) -> bool {
        self.given.is_empty()
    }

    /// Whether the value at `path`, as the point writes it, is one of these.
    fn gives(&self, path: &str) -> bool {
        self.given.iter().any(|one| one.path == path)
    }

    /// Each value as text by the full path of its param, sorted by path: what tells one structure from another.
    pub(crate) fn key(&self) -> Vec<(String, String)> {
        let mut key: Vec<(String, String)> = self.given.iter().map(|one| (one.target.label(), one.value.shown().trim().to_string())).collect();
        key.sort();
        key
    }

    /// The request of a point on `design`: `spec` with no batch key and with these values among its params. A design that holds
    /// them already, its request naming none of them, is asked for `spec` alone. `CompiledDesign::session` refuses the request
    /// of any other design.
    fn request_on(&self, design: &CompiledDesign, spec: &RunSpec) -> Result<RunSpec, Failure> {
        let point = spec.point();
        if self.is_empty() {
            return Ok(point);
        }
        let asked = self.request(design.ir(), spec)?;
        if design.structure() == &DesignStructure::of(design.ir(), &asked)? || !self.held_by(design) {
            return Ok(asked);
        }
        Ok(point)
    }

    /// `spec` with no batch key and with these values among its params, each in the place of what `spec` gives the same param of
    /// `ir`.
    pub(crate) fn request(&self, ir: &Ir, spec: &RunSpec) -> Result<RunSpec, Failure> {
        let values: Vec<(String, HostValue)> = self.given.iter().map(|one| (one.path.clone(), one.value.clone())).collect();
        spec.point().with_values_in(ir, &values)
    }

    /// Whether `design` was elaborated with every one of these values, given by its request or by its source. A value that
    /// cannot be compared is not held: its design is then built, which gives the same structure at the cost of the front end.
    pub(crate) fn held_by(&self, design: &CompiledDesign) -> bool {
        let elaborated = Params::of(design.ir());
        self.given.iter().all(|one| one.is_held(design.ir(), &elaborated))
    }
}

impl StructuralValue {
    /// The param, or the leaf of a composite one, that `path` names in `ir` for `value`.
    fn target_of(ir: &Ir, path: &str, value: &HostValue) -> Result<ParamTarget, Failure> {
        ParamTarget::resolve(ir, ir.top().path(), path, Some(value))
    }

    /// Whether `elaborated`, the params of `ir`, has this value for its param.
    fn is_held(&self, ir: &Ir, elaborated: &Params) -> bool {
        if self.target.leaf.is_some() {
            return false;
        }
        let (instance, param) = (self.target.param.instance.as_str(), self.target.param.param.as_str());
        match ParamText::read(ir, &self.target.param, &self.value.shown()) {
            Ok(ParamText::Whole(ParamTextScalar::Real(value))) => elaborated.get(instance, param).is_some_and(|held| held.to_bits() == value.to_bits()),
            // from 2^53 on, two integers may have one `f64`
            Ok(ParamText::Whole(ParamTextScalar::Integer(value))) => value.unsigned_abs() < 1 << 53 && elaborated.get(instance, param) == Some(value as f64),
            Ok(ParamText::Exact { bytes }) => elaborated.exact_bytes(instance, param) == Some(bytes.as_slice()),
            Ok(ParamText::Pattern { bytes }) => elaborated.composite_bytes(instance, param) == Some(bytes.as_slice()),
            Ok(leaves @ ParamText::Leaves { .. }) => self.is_held_by_leaves(&leaves, elaborated),
            Err(_) => false,
        }
    }

    /// Whether `elaborated` has `text` for this param: writing its leaves leaves the param's bytes as they are.
    fn is_held_by_leaves(&self, text: &ParamText, elaborated: &Params) -> bool {
        let (instance, param) = (self.target.param.instance.as_str(), self.target.param.param.as_str());
        let Some(leaves) = text.leaf_inputs() else { return false };
        leaves.iter().all(|(leaf, input)| elaborated.leaf_change(instance, param, leaf, input).is_ok_and(|change| change.bytes == change.old))
    }
}
