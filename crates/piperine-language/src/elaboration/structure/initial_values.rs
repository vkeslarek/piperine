//! The initial value of a signal with a `where` (part II §5.1.11), judged at elaboration over the params each placed instance has:
//! those its placement gives, the defaults it leaves and what the operators its body holds take from both.

use piperine_ir::{StartItem, TypeConstant};

use super::StructureLowering;
use super::live_starts::InstanceStarts;
use crate::elaboration::constants::Bindings;
use crate::elaboration::digital::signal_where::InitialCondition;
use crate::msl::Diagnostic;

impl StructureLowering<'_, '_, '_> {
    /// The conditions the body just lowered keeps for its instances, each with the params of the operators its signal sits in.
    pub(super) fn take_initial_conditions(&mut self) -> Vec<InitialCondition> {
        let mut conditions = std::mem::take(&mut self.state.digital.structure.initial_conditions);
        for condition in &mut conditions {
            condition.operators = self.operator_params(condition.frame);
        }
        conditions
    }

    /// `E0231` for each of `conditions` that the initial value fails in the instance at `path` whose params hold `params` and
    /// give the initial values `starts`.
    pub(super) fn judge_initial_values(&mut self, conditions: &[InitialCondition], (params, starts): (&Bindings, &InstanceStarts), path: &str) {
        for condition in conditions {
            let Some(initial) = condition.initial.or_else(|| starts.of(StartItem::Carrier(condition.carrier))) else { continue };
            let Some(mut held) = self.values_in_frames(params, &condition.operators) else { continue };
            self.bind_param(&mut held, condition.signal, initial);
            let outer = condition.operators.last().map(|operator| self.elaboration.state.constants.set_substitution(operator.substitution().clone()));
            let judged = self.state.constants.value(condition.condition, &held);
            if let Some(outer) = outer {
                self.state.constants.set_substitution(outer);
            }
            match judged {
                Ok(TypeConstant::Bool(false)) => self.initial_value_fails(condition, initial, path),
                Ok(_) => {}
                Err(fault) => self.const_fault(&fault, "the `where` of a signal"),
            }
        }
    }

    /// `E0231` at the `where` of `condition`, false for the initial value `initial` in the instance at `path`.
    fn initial_value_fails(&mut self, condition: &InitialCondition, initial: TypeConstant, path: &str) {
        let node = self.state.design.expression_node(condition.condition);
        let (span, file) = (node.span, self.state.design.declaration_data(condition.signal).file);
        let name = format!("{path}.{}", condition.name);
        let message = format!("the initial value {initial} of the signal `{name}` fails its `where` (§5.1.11)");
        self.report(file, Diagnostic::new("E0231", message, span, "`where` is false for the initial value"));
    }
}
