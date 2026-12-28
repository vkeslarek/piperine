//! The reads of the prepared values in the analog code (`prepared.rs`).

use piperine_plan::{PlanMode, PlanSource};
use crate::TranspileError;
use crate::print::{AnalogPrinter, ExpressionPrinter, Text};

impl AnalogPrinter<'_> {
    /// The Rust type of the pin as a function reads it.
    pub(crate) fn prepared_pin(&self) -> String {
        format!("runtime::PreparedPin<{}>", self.plan.prepared().size())
    }

    /// The `let`s that bind the reads of the values from the bytes a function held, as `decode` does from a lens.
    pub(crate) fn bind_held(&self, frame: &[PlanSource], reads: &[(usize, PlanSource)]) -> Result<Vec<String>, TranspileError> {
        reads.iter().map(|(i, source)| self.decode("reads_", frame, *i, *source)).collect()
    }

    /// The lines that bind read `i` of a function whose reads are `frame`, the pin of the prepared values, from its lens `cx`:
    /// its bytes and, when a step can fault, the computation that says the message of a fault it holds, over the bytes of the
    /// reads it takes, held only when the pin holds a mark.
    pub(crate) fn decode_prepared(&self, cx: &str, frame: &[PlanSource], i: usize) -> Result<String, TranspileError> {
        let (name, held) = (ExpressionPrinter::prepared_name(), Text::generated("prepared_pin"));
        let prepared = self.plan.prepared();
        let mut lines = vec![format!("let {held} = runtime::PreparedPin::<{}>::of({cx}.held_read(ReadPosition::at({i}))?);", prepared.size())];
        if prepared.can_fault() {
            let mut places = Vec::new();
            for source in self.plan.functions().iter().filter(|f| f.mode == PlanMode::Prepared).flat_map(|f| &f.reads) {
                let Some(place) = frame.iter().position(|read| read == source) else {
                    return Err(self.unsupported(&format!("a function that reads the prepared values and not `{}`", self.read_name(*source))));
                };
                places.push(place.to_string());
            }
            let (reads, faults) = (Text::generated("prepared_reads"), Text::generated("prepared_faults"));
            lines.push(format!("let {reads} = runtime::HeldReads::when({held}.holds_mark({}), {cx}, &[{}])?;", prepared.faults().start, places.join(", ")));
            lines.push(format!("let {faults} = || {reads}.faults(Self::prepared_faults);"));
            lines.push(format!("let {held} = {held}.with_faults(&{faults});"));
        }
        lines.push(format!("let {name} = &{held};"));
        Ok(lines.join("\n"))
    }
}
