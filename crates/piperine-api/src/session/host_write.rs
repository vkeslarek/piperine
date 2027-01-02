//! `HostWrite`: the params one write of the host gives, judged together (§23.1 rule 6). One command line's `--param`
//! entries, one manifest's run params, one `set` with all it derives and forwards: every value is put in place, each
//! `where` they reach is judged once over the final values, and a false one writes none of them.

use piperine_plan::DeriveSource;
use piperine_solver::prelude::{ParamWrite, WriteRefusal};

use crate::failure::Failure;
use crate::given_part::GivenPart;
use crate::params::{Changed, Derive, Params};
use crate::pins::PinPins;

use super::Session;

/// What a host gave of one param: what it named, the value as it gave it and the change of the param.
type Given = (String, String, Changed);

/// The values the host gives in one write, read against the table as the earlier ones leave it.
#[derive(Clone)]
pub(crate) struct HostWrite {
    /// The table with the values given so far in place.
    working: Params,
    /// Each param given.
    given: Vec<Given>,
}

/// The writes that stand together at one time of the host's schedule, the later value of a param in place of the earlier:
/// every `where` they reach is judged over them.
#[derive(Default)]
pub(crate) struct StandingWrites {
    /// What a device pin holds of them.
    written: Vec<Changed>,
    /// What the host gave.
    given: Vec<Given>,
}

impl StandingWrites {
    /// Puts `given` and `written`, what a device pin holds of all it changes, after what stands.
    pub(crate) fn add(&mut self, given: Given, written: impl Iterator<Item = Changed>) {
        self.given.retain(|(_, _, held)| !StandingWrites::same_param(held, &given.2));
        self.given.push(given);
        for change in written {
            self.written.retain(|held| !StandingWrites::same_param(held, &change));
            self.written.push(change);
        }
    }

    /// Judges the writes on `pins`; `E0802` names the entries of `table` that reach a false `where`.
    pub(crate) fn judge(&self, pins: &dyn PinPins, table: &Params) -> Result<(), Failure> {
        let writes: Vec<ParamWrite> = self.written.iter().map(HostWrite::param_write).collect();
        pins.check_together(&writes).map_err(|refusal| HostWrite::refused(refusal, &self.written, &self.given, table))
    }

    /// Whether two changes are of one param.
    fn same_param(one: &Changed, other: &Changed) -> bool {
        one.instance == other.instance && one.param == other.param
    }
}

impl HostWrite {
    /// A write over `table` that gives nothing yet.
    pub(crate) fn over(table: &Params) -> HostWrite {
        HostWrite { working: table.clone(), given: Vec::new() }
    }

    /// The write of what `give` gives, committed: one host call.
    pub(crate) fn one(table: &mut Params, derive: &dyn Derive, circuit: &mut dyn PinPins, give: impl FnOnce(&mut HostWrite) -> Result<(), Failure>) -> Result<(), Failure> {
        let mut write = HostWrite::over(table);
        give(&mut write)?;
        write.commit(table, derive, circuit)
    }

    /// The table as the values given so far leave it, which the next one is read against.
    pub(crate) fn table(&self) -> &Params {
        &self.working
    }

    /// Takes `change`, named `label` and given as `shown`. A later value of a param replaces the earlier one, and the
    /// value before the write stays the first's.
    pub(crate) fn give(&mut self, label: String, shown: String, mut change: Changed) {
        self.working.apply(std::slice::from_ref(&change));
        match self.given.iter_mut().find(|(_, _, held)| held.instance == change.instance && held.param == change.param) {
            Some(held) => {
                // parts add up; a param given whole, earlier or now, stays given whole
                if !change.parts.is_empty() && !held.2.derived {
                    let mut parts = held.2.parts.clone();
                    if !parts.is_empty() {
                        GivenPart::merge(&mut parts, &change.parts);
                    }
                    change.parts = parts;
                }
                change.old = held.2.old;
                change.old_bytes = held.2.old_bytes.clone();
                *held = (label, shown, change);
            }
            None => self.given.push((label, shown, change)),
        }
    }

    /// What the values given change in `table`, each param derived from them after them; nothing is written.
    pub(crate) fn changes(&self, table: &Params, derive: &dyn Derive) -> Result<Vec<Changed>, Failure> {
        table.changes_together(self.given.iter().map(|(_, _, change)| change.clone()).collect(), derive)
    }

    /// Writes the given params and every param derived from them to `circuit` as one, and takes them into `table`.
    pub(crate) fn commit(self, table: &mut Params, derive: &dyn Derive, circuit: &mut dyn PinPins) -> Result<(), Failure> {
        let changes = self.changes(table, derive)?;
        let written = HostWrite::written(&changes, table, circuit);
        let writes: Vec<ParamWrite> = written.iter().map(HostWrite::param_write).collect();
        circuit.write_together(&writes).map_err(|refusal| HostWrite::refused(refusal, &written, &self.given, table))?;
        table.apply(&changes);
        Ok(())
    }

    /// What the write puts in `table`'s circuit, as a schedule that starts from it judges its first set.
    pub(crate) fn standing(&self, table: &Params, derive: &dyn Derive, circuit: &dyn PinPins) -> Result<StandingWrites, Failure> {
        let changes = self.changes(table, derive)?;
        Ok(StandingWrites { written: HostWrite::written(&changes, table, circuit), given: self.given.clone() })
    }

    /// Those of `changes` a pin of `circuit` holds.
    fn written(changes: &[Changed], table: &Params, circuit: &dyn PinPins) -> Vec<Changed> {
        changes.iter().filter(|change| !Session::unwritten(circuit, change, table.absorbs(&change.instance, &change.param))).cloned().collect()
    }

    /// The condition `text` of the `where` of `instance` and the value of each param in `reads` that did not meet it: the
    /// one the refused write gave it, else the one it stands at.
    fn condition_said(table: &Params, written: &[Changed], instance: &str, reads: &[String], text: &str) -> String {
        let values: Vec<String> = reads
            .iter()
            .filter_map(|read| {
                let given = written.iter().find(|change| change.instance == instance && change.param == *read).map(Changed::shown);
                let value = given.or_else(|| table.standing(instance, read).map(|standing| standing.shown()))?;
                Some(format!("{read} = {value}"))
            })
            .collect();
        match values.is_empty() {
            true => format!(": `{text}` does not hold"),
            false => format!(": `{text}` does not hold for {}", values.join(", ")),
        }
    }

    /// `change` as the circuit takes it.
    pub(crate) fn param_write(change: &Changed) -> ParamWrite {
        ParamWrite { path: change.instance.clone(), param: change.param.clone(), value: change.param_value() }
    }

    /// The `E0802` of a refused write of `written`, of which the host gave `given`: a false `where` is named with the
    /// entries that reach it. A library that does not take the values its instances are created with is no refusal of the
    /// design: `Failure::Backend`.
    pub(crate) fn refused(refusal: WriteRefusal, written: &[Changed], given: &[Given], table: &Params) -> Failure {
        let message = match refusal {
            WriteRefusal::Where { check } => {
                let condition = table.condition(&check);
                let name = condition.as_ref().map_or_else(|| check.clone(), |(name, ..)| name.clone());
                let written_as = condition.as_ref().map_or_else(String::new, |(_, instance, reads, text)| HostWrite::condition_said(table, written, instance, reads, text));
                let mut reaching: Vec<&Given> = condition
                    .as_ref()
                    .map(|(_, instance, reads, _)| given.iter().filter(|entry| reads.iter().any(|read| HostWrite::reaches(table, given, &entry.2, instance, read))).collect())
                    .unwrap_or_default();
                if reaching.is_empty() {
                    reaching = given.iter().collect();
                }
                match reaching.as_slice() {
                    [(label, shown, _)] => format!("`{label}` refuses the value {shown}: where condition {name} is false{written_as}"),
                    several => format!("{} are refused together: where condition {name} is false", several.iter().map(|(label, shown, _)| format!("`{label}` = {shown}")).collect::<Vec<_>>().join(" and ")) + &written_as,
                }
            }
            WriteRefusal::Value { index, error } => {
                let refused = written.get(index);
                let named = refused.and_then(|change| given.iter().find(|(_, _, held)| held.instance == change.instance && held.param == change.param));
                match (named, refused) {
                    (Some((label, shown, _)), _) => format!("`{label}` refuses the value {shown}: {error}"),
                    (None, Some(change)) => format!("`{}` refuses the value {}: {error}", change.label(), change.shown()),
                    (None, None) => error.to_string(),
                }
            }
            WriteRefusal::Reshape { instance } => format!("{} would need instance {instance} in another shape", HostWrite::labels(given)),
            WriteRefusal::Failed(error) => return Failure::Backend(format!("{} cannot be written: {error}", HostWrite::labels(given))),
        };
        Failure::Host { code: "E0802", message }
    }

    /// The names of the given entries, as a refusal of the whole write lists them.
    fn labels(given: &[Given]) -> String {
        given.iter().map(|(label, _, _)| format!("`{label}`")).collect::<Vec<_>>().join(", ")
    }

    /// Whether writing `from` moves the param `param` of `instance`: it is that param, or the param is derived from
    /// one that it moves. A param that holds its default is moved only while the host has not given it, before the write
    /// (`table`) or in it (`given`).
    fn reaches(table: &Params, given: &[Given], from: &Changed, instance: &str, param: &str) -> bool {
        if from.instance == instance && from.param == param {
            return true;
        }
        let Some(binding) = table.plan().deriving(instance, param) else { return false };
        if binding.source == DeriveSource::Default && (!table.holds_default(instance, param) || given.iter().any(|(_, _, held)| held.instance == instance && held.param == param && held.parts.is_empty())) {
            return false;
        }
        binding.reads.iter().any(|read| HostWrite::reaches(table, given, from, &binding.parent, read))
    }
}

#[cfg(test)]
mod tests {
    use piperine_ir::{BinaryOp, BodyParam, BodySpec, Child, Expression, InstanceSpec, Ir, IrBuilder, IrOrigin, IrReal, LiveDefault, TypeConstant, ValueType};

    use super::*;

    /// The divider of the spec's first example, `R { r = 2.0, g = 1.0 / r where g < 10.0 }` placed as `Top.both`,
    /// which holds its default.
    struct DefaultedDivider;

    impl DefaultedDivider {
        fn origin() -> IrOrigin {
            IrOrigin { file: "host_write.rs".into(), line: 1, column: 1 }
        }

        fn param(name: &str, value: f64) -> BodyParam {
            BodyParam { name: name.into(), value_type: ValueType::F64, default: Some(TypeConstant::Real(IrReal::new(value))), check: None, check_label: None, structure: Default::default(), source: Default::default(), origin: DefaultedDivider::origin() }
        }

        fn ir() -> Ir {
            let mut b = IrBuilder::new();
            let one = b.expression(Expression::Real(IrReal::new(1.0)), ValueType::F64, DefaultedDivider::origin());
            let r = b.expression(Expression::Param(0), ValueType::F64, DefaultedDivider::origin());
            let quotient = b.expression(Expression::Binary { operator: BinaryOp::Div, left: one, right: r }, ValueType::F64, DefaultedDivider::origin());
            let g = b.expression(Expression::Param(1), ValueType::F64, DefaultedDivider::origin());
            let ten = b.expression(Expression::Real(IrReal::new(10.0)), ValueType::F64, DefaultedDivider::origin());
            let below = b.expression(Expression::Binary { operator: BinaryOp::LessThan, left: g, right: ten }, ValueType::Bool, DefaultedDivider::origin());
            let guarded = BodyParam { check: Some(below), ..DefaultedDivider::param("g", 0.5) };
            let spec = |name: &str, params: Vec<BodyParam>, children: Vec<Child>| BodySpec { name: name.into(), origin: DefaultedDivider::origin(), params, nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children };
            let leaf = b.body(spec("R", vec![DefaultedDivider::param("r", 2.0), guarded], vec![]));
            b.live_default(leaf, LiveDefault { param: 1, expression: quotient }).expect("a body this builder handed out");
            let top = b.body(spec("Top", vec![], vec![Child { name: "both".into(), body: leaf, nodes: vec![], params: vec![], origin: DefaultedDivider::origin() }]));
            let parent = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body: top, parent: None, nodes: vec![], params: vec![], origin: DefaultedDivider::origin() });
            let values = [2.0, 0.5].map(|v| TypeConstant::Real(IrReal::new(v))).to_vec();
            let both = b.instance(InstanceSpec { path: "Top.both".into(), name: "both".into(), body: leaf, parent: Some(parent), nodes: vec![], params: values, origin: DefaultedDivider::origin() });
            b.set_live_defaults(both, vec![1]).expect("an instance this builder handed out");
            b.finish(parent)
        }

        /// The message of the `E0802` of the false `where` of `g`, the host having given `given`.
        fn refusal(table: &Params, given: &[(&str, f64)]) -> String {
            let given: Vec<Given> = given
                .iter()
                .map(|(param, value)| (format!("Top.both.{param}"), value.to_string(), table.given_number("Top.both", param, *value).expect("a param of the table")))
                .collect();
            let mut written: Vec<Changed> = given.iter().map(|(_, _, change)| change.clone()).collect();
            // what a pin holds of the write has the recomputed default too: no design is compiled here, so it is written out
            if written.iter().all(|change| change.param != "g") {
                written.push(table.given_number("Top.both", "g", 20.0).expect("a param of the table"));
            }
            let ir = DefaultedDivider::ir();
            let pin = ir.instance_at("Top.both").and_then(|i| i.body().params().iter().find(|p| p.name == "g").map(BodyParam::check_name)).expect("g has a where");
            match HostWrite::refused(WriteRefusal::Where { check: format!("Top.both.{pin}") }, &written, &given, table) {
                Failure::Host { code: "E0802", message } => message,
                other => panic!("E0802, found {other}"),
            }
        }
    }

    #[test]
    fn a_refused_where_is_traced_through_a_default() {
        // LPD-09 AC 1: `r = 0.05` gives `g = 1 / 0.05 = 20`, and `g < 10.0` is false: the set is named with its value and
        // the `where` of `g`
        let table = Params::of(&DefaultedDivider::ir());
        assert_eq!(DefaultedDivider::refusal(&table, &[("r", 0.05)]), "`Top.both.r` refuses the value 0.05: where condition Top.both.g is false: `g < 10.0` does not hold for g = 20");
    }

    #[test]
    fn a_default_the_host_gave_is_not_traced() {
        // a `g` given in the same write is the host's, so `r` does not reach the `where` of `g`
        let table = Params::of(&DefaultedDivider::ir());
        assert_eq!(DefaultedDivider::refusal(&table, &[("r", 0.05), ("g", 20.0)]), "`Top.both.g` refuses the value 20: where condition Top.both.g is false: `g < 10.0` does not hold for g = 20");
    }
}
