//! `JointParams`: the params a session opens with, written together. The entries of a request, and the values of a point of a
//! batch after them, each go into the param table in the order given; the device pins take the outcome in one write, and every
//! `where` of the design is judged once, on the values as they are then (Part VIII §23.1 rule 6). No order of the entries is
//! refused for a state it only passes through.

use piperine_ir::Ir;
use piperine_solver::prelude::{CircuitInstance, HostParamWrite, HostParamsSet};
use piperine_transpile::Compiled;

use super::{ParamPath, ParamTarget, ResolvedRequest, Session};
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::leaf_input::LeafInput;
use crate::params::Params;
use crate::pins::GatheredPins;

/// The params of a request as they are read, one entry after another, before any pin is written.
pub(crate) struct JointParams<'a> {
    /// The design.
    ir: &'a Ir,
    /// Its library, which gives each derived param.
    compiled: &'a Compiled,
    /// The writes the entries ask of the device pins.
    pins: GatheredPins<'a>,
    /// The value of every param, the entries so far taken in.
    table: Params,
    /// What the host gave, in the order given.
    given: Vec<GivenParam>,
}

/// One value a host gave, as a refusal names it.
struct GivenParam {
    /// The param, or the leaf of a composite one.
    target: ParamTarget,
    /// The value as the host wrote it.
    shown: String,
}

/// The params of a request, all read: what one write puts in a circuit.
pub(crate) struct GatheredParams {
    /// The value of every param once written.
    table: Params,
    /// What the host gave.
    given: Vec<GivenParam>,
    /// The value of each pin.
    writes: Vec<HostParamWrite>,
}

impl<'a> JointParams<'a> {
    /// No entry read: the values `ir` elaborated to, over the pins of `circuit`.
    pub(crate) fn of(ir: &'a Ir, compiled: &'a Compiled, circuit: &'a CircuitInstance) -> JointParams<'a> {
        JointParams::over(ir, compiled, circuit, Params::with_plan(ir, compiled.derive_plan().clone()))
    }

    /// No entry read: the values of `table`, over the pins of `circuit`.
    pub(crate) fn over(ir: &'a Ir, compiled: &'a Compiled, circuit: &'a CircuitInstance, table: Params) -> JointParams<'a> {
        JointParams { ir, compiled, pins: GatheredPins::of(circuit), table, given: Vec::new() }
    }

    /// Reads the params of `request`: the numbers, then the texts, each in the order given.
    pub(crate) fn request(&mut self, request: &ResolvedRequest<'_>) -> Result<(), Failure> {
        for (target, value) in &request.params {
            self.number(target, *value)?;
        }
        for (target, text) in &request.texts {
            self.text(target, text)?;
        }
        Ok(())
    }

    /// Reads one value a host gives the param at `path`. `E0801` for a path of no param, `E0802` for a value the type of the
    /// param does not hold or a param that is not written.
    pub(crate) fn value(&mut self, path: &str, value: &HostValue) -> Result<(), Failure> {
        let top = self.ir.top().path();
        let target = match value {
            HostValue::Real(_) => ParamTarget::resolve(self.ir, top, path)?,
            _ => ParamTarget::resolve_text(self.ir, top, path)?,
        };
        Session::refuse_kind(self.ir, &self.table, &target, value)?;
        match value {
            HostValue::Real(real) => self.number(&target, *real),
            other => self.text(&target, &other.shown()),
        }
    }

    /// Reads the number `value` for `target`.
    fn number(&mut self, target: &ParamTarget, value: f64) -> Result<(), Failure> {
        let ParamPath { instance, param } = &target.param;
        match &target.leaf {
            Some(leaf) => Session::set_leaf(&mut self.table, self.compiled, &mut self.pins, &target.param, leaf, &LeafInput::Number(value))?,
            None => {
                self.table.refuse_unfit(instance, param, value)?;
                // a param that selects the body was read at elaboration: the design already holds this value
                if !target.param.selects_body(self.ir) {
                    Session::set_param(&mut self.table, self.compiled, &mut self.pins, &target.param, value)?;
                }
            }
        }
        self.keep(target, value.to_string());
        Ok(())
    }

    /// Reads `text` for `target`.
    fn text(&mut self, target: &ParamTarget, text: &str) -> Result<(), Failure> {
        Session::set_target_text(&mut self.table, self.compiled, &mut self.pins, self.ir, target, text)?;
        self.keep(target, format!("`{}`", text.trim()));
        Ok(())
    }

    /// Keeps what the host gave `target`, in place of what it gave it before.
    fn keep(&mut self, target: &ParamTarget, shown: String) {
        self.given.retain(|given| !target.covers(&given.target));
        self.given.push(GivenParam { target: target.clone(), shown });
    }

    /// Every entry read: the circuit is free to be written.
    pub(crate) fn gathered(self) -> GatheredParams {
        GatheredParams { table: self.table, given: self.given, writes: self.pins.into_writes() }
    }
}

impl GatheredParams {
    /// The value of every param, no pin written and no `where` judged.
    pub(crate) fn into_table(self) -> Params {
        self.table
    }

    /// Writes every param to `circuit` at once and gives the table of what they are now. A false `where` is `E0802` naming the
    /// param it judges, or the params given that make it false (`E0317` for a composite param of its own `where`), and a
    /// library that refuses a value its instance is created with is `Failure::Backend`: no `where` of the design refused it.
    pub(crate) fn write_to(mut self, circuit: &mut CircuitInstance) -> Result<Params, Failure> {
        let writes = std::mem::take(&mut self.writes);
        let written: Vec<ParamPath> = writes.iter().map(|write| ParamPath { instance: write.path.clone(), param: write.param.clone() }).collect();
        match circuit.set_together(writes) {
            Ok(HostParamsSet::Written) => Ok(self.table),
            Ok(HostParamsSet::Refused { check }) => Err(self.refused(&written, &check)),
            Err(error) => {
                let given: Vec<&GivenParam> = self.given.iter().collect();
                Err(Failure::Backend(format!("the design does not take {}: {error}", GivenParam::listed(&given))))
            }
        }
    }

    /// The refusal of the values together by the check at `check`, over the params `written`.
    fn refused(&self, written: &[ParamPath], check: &str) -> Failure {
        let why = format!("the write is refused, where condition {check} is false");
        if let Some(given) = self.given.iter().rev().find(|given| GatheredParams::judges(check, &given.target.param)) {
            return self.refused_own(given, &why);
        }
        // a param recomputed from the ones given: the check names it, and its value is no text of the host
        if let Some(derived) = written.iter().find(|param| GatheredParams::judges(check, param)) {
            let value = self.table.get(&derived.instance, &derived.param).map_or_else(|| "it is given".to_string(), |value| value.to_string());
            return Failure::Host { code: "E0802", message: format!("`{}` refuses the value {value}: {why}", derived.label()) };
        }
        let beside: Vec<&GivenParam> = self.given.iter().filter(|given| check.contains(&format!("{}.check:", given.target.param.instance))).collect();
        let named = if beside.is_empty() { self.given.iter().collect() } else { beside };
        match named.as_slice() {
            [one] => one.refused(&why),
            several => Failure::Host { code: "E0802", message: format!("the values {} are refused together: where condition {check} is false", GivenParam::listed(several)) },
        }
    }

    /// The refusal of `given` by the `where` of its own param.
    fn refused_own(&self, given: &GivenParam, why: &str) -> Failure {
        let ParamPath { instance, param } = &given.target.param;
        if self.table.composite_bytes(instance, param).is_none() {
            return given.refused(why);
        }
        let message = format!("the `where` of the param `{}` is false for the value {} written at `{}`", given.target.param.label(), given.shown, given.target.label());
        Failure::Host { code: "E0317", message }
    }

    /// Whether the check at `check` is the one of `param`: a check is `<instance>.check:<param>`, under the path of its unit when
    /// the instance runs fused.
    fn judges(check: &str, param: &ParamPath) -> bool {
        let own = format!("{}.check:{}", param.instance, param.param);
        check.strip_suffix(&own).is_some_and(|before| before.is_empty() || before.ends_with('.'))
    }
}

impl GivenParam {
    /// The `E0802` of this value alone.
    fn refused(&self, why: &str) -> Failure {
        Failure::Host { code: "E0802", message: format!("`{}` refuses the value {}: {why}", self.target.label(), self.shown) }
    }

    /// `` `<param>` = <value>, .. ``.
    fn listed(given: &[&GivenParam]) -> String {
        let each: Vec<String> = given.iter().map(|one| format!("`{}` = {}", one.target.label(), one.shown)).collect();
        each.join(", ")
    }
}
