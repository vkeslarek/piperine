//! `HostWrite`: the params one write of the host gives, judged together (§23.1 rule 6). One command line's `--param`
//! entries, one manifest's run params, one `set` with all it derives and forwards: every value is put in place, each
//! `where` they reach is judged once over the final values, and a false one writes none of them.

use piperine_solver::prelude::{ParamWrite, WriteRefusal};

use crate::failure::Failure;
use crate::params::{Changed, Derive, Params};
use crate::pins::PinPins;

use super::Session;

/// The values the host gives in one write, read against the table as the earlier ones leave it.
pub(crate) struct HostWrite {
    /// The table with the values given so far in place.
    working: Params,
    /// Each param given: what the host named, the value as it gave it and the change of the param.
    given: Vec<(String, String, Changed)>,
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
        let written: Vec<Changed> = changes.iter().filter(|change| !Session::unwritten(circuit, change, table.absorbs(&change.instance, &change.param))).cloned().collect();
        let writes: Vec<ParamWrite> = written.iter().map(HostWrite::param_write).collect();
        circuit.write_together(&writes).map_err(|refusal| HostWrite::refused(refusal, &written, &self.given, table))?;
        table.apply(&changes);
        Ok(())
    }

    /// `change` as the circuit takes it.
    pub(crate) fn param_write(change: &Changed) -> ParamWrite {
        ParamWrite { path: change.instance.clone(), param: change.param.clone(), value: change.param_value() }
    }

    /// The `E0802` of a refused write of `written`, of which the host gave `given`: a false `where` is named with the
    /// entries that reach it. A library that does not take the values its instances are created with is no refusal of the
    /// design: `Failure::Backend`.
    pub(crate) fn refused(refusal: WriteRefusal, written: &[Changed], given: &[(String, String, Changed)], table: &Params) -> Failure {
        let message = match refusal {
            WriteRefusal::Where { check } => {
                let condition = table.condition(&check);
                let name = condition.as_ref().map_or_else(|| check.clone(), |(name, _, _)| name.clone());
                let mut reaching: Vec<&(String, String, Changed)> = condition
                    .as_ref()
                    .map(|(_, instance, reads)| given.iter().filter(|entry| reads.iter().any(|read| HostWrite::reaches(table, &entry.2, instance, read))).collect())
                    .unwrap_or_default();
                if reaching.is_empty() {
                    reaching = given.iter().collect();
                }
                match reaching.as_slice() {
                    [(label, shown, _)] => format!("`{label}` refuses the value {shown}: where condition {name} is false"),
                    several => format!("{} are refused together: where condition {name} is false", several.iter().map(|(label, shown, _)| format!("`{label}` = {shown}")).collect::<Vec<_>>().join(" and ")),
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
    fn labels(given: &[(String, String, Changed)]) -> String {
        given.iter().map(|(label, _, _)| format!("`{label}`")).collect::<Vec<_>>().join(", ")
    }

    /// Whether writing `from` moves the param `param` of `instance`: it is that param, or the param is derived from
    /// one that it moves.
    fn reaches(table: &Params, from: &Changed, instance: &str, param: &str) -> bool {
        (from.instance == instance && from.param == param)
            || table.plan().giving(instance, param).is_some_and(|binding| binding.reads.iter().any(|read| HostWrite::reaches(table, from, &binding.parent, read)))
    }
}
