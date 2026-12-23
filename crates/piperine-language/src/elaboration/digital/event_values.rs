//! An event held by a name (part IV §13 rules 3, 8 and 10): `let up = cross(e);` in a module body names the event, and
//! every use of the name, the head of an `on` among them, is that event. A `cross` or an `at` placed in an `analog` block
//! is a placement like any other there: its event is watched by no reaction, so the `let` that holds it binds no local.

use super::DigitalLowering;
use super::events::Disjunct;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Span;
use crate::pom::{PathId, PomResolution};
use crate::refusal::forms::AnalogForm;

impl DigitalLowering<'_, '_, '_> {
    /// The disjuncts of the name `path` standing as an event: those of the value its module-body `let` holds, in place.
    /// `None` after a diagnostic.
    pub(super) fn named_event_disjuncts(&mut self, scope: &mut ElaboratorScope, path: PathId, span: Span) -> Option<Vec<Disjunct>> {
        let resolved = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution);
        let value = match resolved {
            Some(PomResolution::Declaration(declaration)) => self.body_let_value(declaration),
            _ => None,
        };
        let Some(value) = value else {
            self.refuse(scope.values.file, span, AnalogForm::NameAsEvent);
            return None;
        };
        self.disjuncts(scope, value)
    }
}
