//! A run failure at the placements it names: the same frame a `check` error has, with the help of its code. The
//! solver names unknowns and devices by the paths of their instances; the design holds where each was placed.

use piperine_ir::{Ir, IrOrigin};
use piperine_language::msl::{Diagnostic, Span};
use piperine_language::pom::Design;
use piperine_solver::prelude::{AnalogError, RunCode};

use crate::failure::Failure;

/// The placements a fault's text names.
struct NamedPlacements<'ir> {
    /// Each instance named, by its path, with where it was placed, in the order the text names them.
    found: Vec<(&'ir str, &'ir IrOrigin)>,
}

impl<'ir> NamedPlacements<'ir> {
    /// How many placements a frame marks.
    const MARKED: usize = 3;

    /// The instances of `ir` below its top that `text` names, the first [`NamedPlacements::MARKED`].
    fn of(ir: &'ir Ir, text: &str) -> NamedPlacements<'ir> {
        let part_of_a_path = |c: char| c.is_alphanumeric() || c == '_';
        let named_at = |path: &str| {
            text.match_indices(path).find(|(at, _)| {
                let before = text[..*at].chars().next_back();
                let after = text[at + path.len()..].chars().next();
                !before.is_some_and(|c| part_of_a_path(c) || c == '.') && !after.is_some_and(part_of_a_path)
            })
        };
        let top = ir.top().path();
        let mut found: Vec<(usize, &str, &IrOrigin)> = ir
            .instances()
            .filter(|instance| instance.path() != top)
            .filter_map(|instance| named_at(instance.path()).map(|(at, _)| (at, instance.path(), instance.origin())))
            .collect();
        found.sort_by_key(|(at, ..)| *at);
        found.truncate(NamedPlacements::MARKED);
        NamedPlacements { found: found.into_iter().map(|(_, path, origin)| (path, origin)).collect() }
    }

    /// The bytes of `text` of the statement at `origin`: to its `;`, or to the end of its line.
    fn span(text: &str, origin: &IrOrigin) -> Option<Span> {
        let line_start: usize = text.split_inclusive('\n').take(origin.line.checked_sub(1)? as usize).map(str::len).sum();
        let line = text.get(line_start..)?.split('\n').next()?;
        let column = line.char_indices().nth(origin.column.checked_sub(1)? as usize).map(|(at, _)| at)?;
        let end = line[column..].find(';').map_or(line.trim_end().len(), |at| column + at + 1);
        Some(Span::new(line_start + column, line_start + end))
    }

    /// The frame of `code` saying `message` at these placements in the files of `design`, those of the first one's file;
    /// `None` when none is found in a file.
    fn frame(&self, design: &Design, code: RunCode, message: &str) -> Option<String> {
        let (_, first) = self.found.first()?;
        let files = design.files();
        let file = files.iter().find(|file| file.name() == &*first.file)?;
        let mut marks = self.found.iter().filter(|(_, origin)| origin.file == first.file).filter_map(|(path, origin)| {
            Some((NamedPlacements::span(file.text(), origin)?, format!("`{path}` is placed here")))
        });
        let (span, label) = marks.next()?;
        let diagnostic = marks.fold(Diagnostic::new(code.as_str(), message, span, label), |diagnostic, (span, label)| diagnostic.with_label(span, label));
        Some(diagnostic.with_help(code.help()).render(file.name(), file.text()))
    }
}

impl Failure {
    /// This failure with the frame of the placements it names, when it is a solver's fault with a run code that names
    /// some and `design` reads; else the failure as it is.
    pub(crate) fn located(mut self, ir: &Ir, design: impl FnOnce() -> Option<Design>) -> Failure {
        if let Failure::Solver { error, frame, .. } = &mut self
            && frame.is_none()
            && let Some(run) = Failure::run_fault(error)
        {
            // a fault in the code of one instance names it in what it says, with no unknown
            let placements = NamedPlacements::of(ir, &format!("{}\n{}", run.names.join(", "), run.detail));
            if !placements.found.is_empty()
                && let Some(design) = design()
            {
                *frame = placements.frame(&design, run.code, &run.detail);
            }
        }
        self
    }

    /// The run fault `error` is, or wraps.
    pub(crate) fn run_fault(error: &AnalogError) -> Option<&piperine_solver::prelude::RunError> {
        match error {
            AnalogError::Run(run) => Some(run),
            AnalogError::WithCause { cause, .. } => cause.downcast_ref::<AnalogError>().and_then(Failure::run_fault),
            AnalogError::Scattering { cause, .. } => Failure::run_fault(cause),
            _ => None,
        }
    }
}
