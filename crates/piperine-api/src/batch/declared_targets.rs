//! `DeclaredTargets`: the targets the `emit` sites of an elaborated design write, by instance and name, known before any run.
//!
//! A `target` is a record of the stream `checks` whose `kind` and `name` are texts of its site, so the design says them all,
//! but for what an extern device writes by itself.

use piperine_ir::{EmitField, Ir, ReservedStream};

use crate::verdict::TargetMargin;

/// Every target a design can write.
pub(crate) struct DeclaredTargets {
    /// One for each instance and name, in the order of the instances and of their sites; no run has given them a margin.
    targets: Vec<TargetMargin>,
}

impl DeclaredTargets {
    /// The targets of `ir`; `None` when the design does not say them all: it places an extern device, or a check of it has no
    /// text for its kind or for its name.
    pub(crate) fn of(ir: &Ir) -> Option<DeclaredTargets> {
        let mut declared = DeclaredTargets { targets: Vec::new() };
        for instance in ir.instances() {
            let body = instance.body();
            if body.external().is_some() {
                return None;
            }
            for (stream, fields) in body.emit_sites() {
                let (operator, stream) = body.stream_instance(&body.streams().get(stream as usize)?.name);
                if !ReservedStream::Checks.is(stream) || DeclaredTargets::text(fields, "kind")? != "target" {
                    continue;
                }
                let writer = operator.map_or_else(|| instance.path().to_string(), |operator| format!("{}.{operator}", instance.path()));
                declared.add(writer, DeclaredTargets::text(fields, "name")?);
            }
        }
        Some(declared)
    }

    /// The targets, none with a margin of its own.
    pub(crate) fn targets(&self) -> &[TargetMargin] {
        &self.targets
    }

    /// The target `name` of the instance at `instance`, once.
    fn add(&mut self, instance: String, name: &str) {
        if !self.targets.iter().any(|target| target.instance == instance && target.name == name) {
            self.targets.push(TargetMargin { instance, name: name.to_string(), margin: 0.0 });
        }
    }

    /// The text of the field `field` of a site with `fields`.
    fn text<'a>(fields: &'a [EmitField], field: &str) -> Option<&'a str> {
        fields.iter().find_map(|one| match one {
            EmitField::Text { name, text } if name == field => Some(text.as_str()),
            _ => None,
        })
    }
}
