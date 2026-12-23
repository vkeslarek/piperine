//! `noise(psd, name)` (Part IV §14.8, design mechanism 3): one
//! source per call per frame, the `NOISE` input `noise:<k>`; every read of the call is
//! `Expr::Noise(k)`, 0 in every solve and the source's input in a noise sweep. The stdlib's
//! `white_noise` and `flicker_noise` are modules with a result, hoisted into the body, so they
//! run through this lowering with no rule of their own.
//!
//! `psd` is lowered *standalone*, as a derivative state is (§14 rule 9): the assembly evaluates
//! it in a noise sweep at the operating point and the point's frequency. `name` groups the
//! sources of a report; it is a literal found after inlining (an `Option<str>` input of a hoisted
//! module is the caller's), anything else is `P0001` naming it. Two sources with one name stay
//! two inputs: their powers add.

use super::AnalogLowering;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, NoiseSource, IrOrigin, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::AnalogForm;
use crate::pom::{BodyExpressionId, BodyExpressionKind, LanguageItem, PomResolution};

impl AnalogLowering<'_, '_, '_> {
    /// A `noise` call read as a value: `Expr::Noise(k)`. The source is made the first time the call
    /// is read in the frame; `None` after a diagnostic.
    pub(super) fn lower_noise(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, args: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(source) = self.state.structure.frames[scope.values.frame].noise_sources.get(&call).copied() {
            return Some(self.emit(Expression::Noise(source), ValueType::F64, origin));
        }
        let span = self.state.design.expression_node(call).span;
        let [density, rest @ ..] = args else { return None };
        let mut standalone = Self::standalone_scope(scope);
        standalone.analog.at_solution = true;
        standalone.analog.value_input = true;
        // the locals the density binds (the chains of `let`s it reads) take the ids after the table's own
        standalone.values.locals = scope.values.locals.clone();
        let (density, read_at) = (*density, self.expression_origin(*density));
        let density = self.values().lower_standalone_value(&mut standalone, read_at, density)?;
        scope.adopt_standalone(&mut standalone);
        // a local that no block of the density binds has nowhere to stand
        if standalone.values.locals.len() != scope.values.locals.len() + standalone.values.named.block_bound() {
            self.refuse(scope.values.file, span, AnalogForm::ClosureOrOptionBindingInsideNoiseDensity);
            return None;
        }
        scope.values.locals = standalone.values.locals;
        let density = self.density_over_copies(scope, density)?;
        let group = self.noise_group(scope, rest.first().copied())?;
        let source = self.state.digital.structure.noise_sources.len() as u32;
        self.state.digital.structure.noise_sources.push(NoiseSource { name: format!("noise{source}"), group, density, origin: origin.clone() });
        self.state.structure.frames[scope.values.frame].noise_sources.insert(call, source);
        Some(self.emit(Expression::Noise(source), ValueType::F64, origin))
    }

    /// The group name `arg` of a `noise` call stands for: `Some(None)` for one left out or `None`,
    /// `Some(Some(text))` for a literal (through `Some(..)`, parentheses, a `const` or a hoisted
    /// module's input the caller gave one), `None` after a diagnostic.
    fn noise_group(&mut self, scope: &mut ElaboratorScope, arg: Option<BodyExpressionId>) -> Option<Option<String>> {
        let Some(arg) = arg else { return Some(None) };
        let node = self.state.design.expression_node(arg).clone();
        match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => return self.noise_group(scope, Some(*inner)),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(resolution) if self.state.design.language_items().names(resolution, LanguageItem::OptionNone) => return Some(None),
                Some(PomResolution::Declaration(decl)) => match self.structure().input_of(scope, decl) {
                    Some(None) => return Some(None),
                    Some(Some(given)) => return self.structure().in_caller(scope, |this, scope| this.analog().noise_group(scope, Some(given))),
                    None => {}
                },
                _ => {}
            },
            BodyExpressionKind::Call { arguments: args, .. } if self.values().is_some_call(arg) => return self.noise_group(scope, args.first().map(|a| a.value)),
            _ => {}
        }
        match self.digital().text_of(scope, arg) {
            Some(text) => Some(Some(text)),
            None => {
                self.refuse(scope.values.file, node.span, AnalogForm::NoiseNameThatIsNotTextLiteral);
                None
            }
        }
    }
}
