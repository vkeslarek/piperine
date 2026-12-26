//! What a module reads of a signal of an instance it places (`v(inst.w)`): the result of that instance, constant to a derivative against
//! anything but the signal itself (§14.2.3). A `let` of the instance the same module reads (`inst.analog.g`) is computed in the reader, and
//! what it reads of the signal is read by the instance: a derivative through that read follows the value contributed to the signal.
//!
//! Both are probes of one node, so for the pass over the code (`partial.rs`) a probe of the reader names the node by a number of its own
//! (`SignalValues::results`), and gets the node back after it.

use std::collections::BTreeMap;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, HistoryOperator, Terminal};

use super::AnalogLowering;
use super::site_uses::SiteUses;

impl AnalogLowering<'_, '_, '_> {
    /// The number a probe names the node `node` by where it is a result.
    const fn result_number(node: u32) -> u32 {
        u32::MAX - node
    }

    /// Names by numbers of their own the signals of instances the probes among `expressions` read as results; each number, with its node.
    pub(super) fn name_results(&mut self, expressions: &[LoweredExpr]) -> BTreeMap<u32, u32> {
        let mut results = BTreeMap::new();
        if self.state.analog.probe_readers.is_empty() {
            return results;
        }
        for at in expressions {
            let (Some(reader), Some(Expression::Probe { plus, minus })) = (self.state.analog.probe_readers.get(at).copied(), self.state.builder.expression_kind(*at).cloned()) else { continue };
            let [plus, minus] = [plus, minus].map(|end| match end {
                Terminal::Node(node) if self.is_result(node, reader) => {
                    results.insert(Self::result_number(node), node);
                    Terminal::Node(Self::result_number(node))
                }
                _ => end,
            });
            self.state.builder.replace_expression(*at, Expression::Probe { plus, minus });
        }
        results
    }

    /// Makes every probe among `expressions` name its nodes again, those the pass wrote included.
    pub(super) fn read_results_as_nodes(&mut self, expressions: &[LoweredExpr], results: &BTreeMap<u32, u32>) {
        if results.is_empty() {
            return;
        }
        // the operand of a `delay` stands in the table of its site
        let inputs: Vec<LoweredExpr> = self.state.digital.structure.history_sites.of(HistoryOperator::Delay).iter().flat_map(|site| SiteUses::expressions_in(&self.state.builder, site.input)).collect();
        for at in expressions.iter().copied().chain(inputs) {
            let Some(Expression::Probe { plus, minus }) = self.state.builder.expression_kind(at).cloned() else { continue };
            let [plus, minus] = [plus, minus].map(|end| match end {
                Terminal::Node(number) => Terminal::Node(results.get(&number).copied().unwrap_or(number)),
                _ => end,
            });
            self.state.builder.replace_expression(at, Expression::Probe { plus, minus });
        }
    }

    /// Makes the probes in `value` probes of no one module: a value the whole body reads.
    pub(super) fn read_by_every_module(&mut self, value: LoweredExpr) {
        for at in SiteUses::expressions_in(&self.state.builder, value) {
            self.state.analog.probe_readers.remove(&at);
        }
    }

    /// Whether the node `node` is a signal of an instance the module of the frame `reader` stands outside of: neither that module nor one
    /// it is placed in declares it.
    fn is_result(&self, node: u32, reader: usize) -> bool {
        if !self.is_signal_flow_node(node) {
            return false;
        }
        let frames = &self.state.structure.frames;
        let Some(owner) = (0..frames.len()).find(|frame| self.declares_signal(*frame, node)) else { return false };
        std::iter::successors(Some(reader), |frame| frames[*frame].parent).all(|frame| frame != owner)
    }
}
