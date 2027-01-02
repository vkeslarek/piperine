//! `DeclaredChecks`: whether the `emit` sites of an elaborated design can judge a run at all, known before any run.

use piperine_ir::{EmitField, Ir, ReservedField, ReservedStream, Stream};

/// The sites of a design that judge: its `require`s, its `target`s and its `fatal`s.
pub(crate) struct DeclaredChecks;

impl DeclaredChecks {
    /// Whether some instance of `ir` can judge a run: it writes a `require` or a `target`, calls `fatal`, or is an extern
    /// device, whose records the design does not say. A `cover` counts hits and judges nothing.
    pub(crate) fn any(ir: &Ir) -> bool {
        ir.instances().any(|instance| {
            let body = instance.body();
            body.external().is_some() || body.emit_sites().into_iter().any(|(stream, fields)| body.streams().get(stream as usize).is_some_and(|stream| DeclaredChecks::judges(stream, fields)))
        })
    }

    /// Whether the site with `fields` that writes `stream` judges: a check that is no `cover`, or the `failed` of a `fatal`.
    fn judges(stream: &Stream, fields: &[EmitField]) -> bool {
        if ReservedStream::Checks.is(&stream.name) {
            return !fields.iter().any(|field| matches!(field, EmitField::Text { name, text } if name == "kind" && text == "cover"));
        }
        ReservedStream::Simulation.is(&stream.name)
            && fields.iter().any(|field| matches!(field, EmitField::Value { field, .. } if stream.fields.get(*field as usize).is_some_and(|written| ReservedField::Failed.is(&written.name))))
    }
}
