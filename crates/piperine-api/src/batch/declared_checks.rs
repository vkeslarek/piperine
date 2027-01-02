//! `DeclaredChecks`: what the `emit` sites of an elaborated design can judge, known from the design alone.

use piperine_ir::{EmitField, Ir, ReservedField, ReservedStream, Stream};

/// What a design can judge of a run, from the least to the most.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Judging {
    /// Nothing of it can fail a run, and it writes no `target`.
    #[default]
    Nothing,
    /// It writes a `target`, which reports and judges only when `constraints` names it; nothing else of it can fail a run.
    TargetsAlone,
    /// It holds something that can fail a run.
    CanFail,
}

/// The sites of a design that judge: its `require`s, its `fatal`s, its failed `finish`es and any other check.
pub(crate) struct DeclaredChecks;

impl DeclaredChecks {
    /// The most some instance of `ir` can judge. An extern device can fail a run: the design does not say what it records.
    /// A `cover` counts hits and judges nothing.
    pub(crate) fn of(ir: &Ir) -> Judging {
        let instances = ir.instances().map(|instance| {
            let body = instance.body();
            if body.external().is_some() {
                return Judging::CanFail;
            }
            let sites = body.emit_sites().into_iter();
            let judged = sites.filter_map(|(stream, fields)| body.streams().get(stream as usize).map(|stream| DeclaredChecks::site(stream, fields)));
            judged.max().unwrap_or_default()
        });
        instances.max().unwrap_or_default()
    }

    /// What the site with `fields` that writes `stream` judges.
    fn site(stream: &Stream, fields: &[EmitField]) -> Judging {
        let is_kind = |kind: &str| fields.iter().any(|field| matches!(field, EmitField::Text { name, text } if name == "kind" && text == kind));
        if ReservedStream::Checks.is(&stream.name) {
            return match () {
                () if is_kind("cover") => Judging::Nothing,
                () if is_kind("target") => Judging::TargetsAlone,
                () => Judging::CanFail,
            };
        }
        let failed = ReservedStream::Simulation.is(&stream.name)
            && fields.iter().any(|field| matches!(field, EmitField::Value { field, .. } if stream.fields.get(*field as usize).is_some_and(|written| ReservedField::Failed.is(&written.name))));
        if failed { Judging::CanFail } else { Judging::Nothing }
    }
}
