//! `HostWrite`: the params one write of the host gives, judged together (§23.1 rule 6). One command line's `--param`
//! entries, one manifest's run params, one `set` with all it derives and forwards: every value is put in place, each
//! `where` they reach is judged once over the final values, and a false one writes none of them.

use piperine_solver::prelude::{ParamWrite, WriteRefusal};

use crate::failure::Failure;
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
                    .map(|(_, instance, reads, _)| given.iter().filter(|entry| reads.iter().any(|read| HostWrite::reaches(table, &entry.2, instance, read))).collect())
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
    /// one that it moves.
    fn reaches(table: &Params, from: &Changed, instance: &str, param: &str) -> bool {
        (from.instance == instance && from.param == param)
            || table.plan().giving(instance, param).is_some_and(|binding| binding.reads.iter().any(|read| HostWrite::reaches(table, from, &binding.parent, read)))
    }
}
