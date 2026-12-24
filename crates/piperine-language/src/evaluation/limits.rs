//! The limits of a required evaluation (Appendix C.2, P3.8) and the counter of its steps. An evaluation that does not
//! end is cut at a limit and reported, never left to hang: the step, specialisation and type size limits are `E0106`, the instance depth
//! `E0341`. The numbers are the defaults of C.2.1.

use crate::types::Substitution;

/// The bounds that make an evaluation end: held in one value so a test or a host may move them together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvaluationLimits {
    /// The steps one required evaluation takes: a step is one call of a function or one iteration of a loop. The next is `E0106`.
    pub steps: u64,
    /// The specialisations of one function. The next is `E0106`.
    pub specialisations: usize,
    /// The parts of one generic argument: a type is one part, and so is each type and each const it is made of. An argument with
    /// more is `E0106`: one that doubles at each level of a recursion outgrows memory long before the specialisations are counted out.
    pub argument_parts: usize,
    /// The nesting of instances. The next nesting is `E0341`.
    pub instance_depth: usize,
}

impl Default for EvaluationLimits {
    /// The defaults of C.2.1: 2^24 steps, 1 024 specialisations of one function, 1 024 parts of one generic argument, an instance depth
    /// of 1 024.
    fn default() -> Self {
        EvaluationLimits { steps: 1 << 24, specialisations: 1024, argument_parts: 1024, instance_depth: 1024 }
    }
}

impl EvaluationLimits {
    /// Whether `taken` steps pass the step limit.
    pub fn passed_by_steps(&self, taken: u64) -> bool {
        taken > self.steps
    }

    /// Whether `count` specialisations of one function pass the specialisation limit.
    pub fn passed_by_specialisations(&self, count: usize) -> bool {
        count > self.specialisations
    }

    /// Whether a generic argument `substitution` gives passes the limit of its parts.
    pub fn passed_by_arguments(&self, substitution: &Substitution) -> bool {
        substitution.entries().any(|(_, argument)| argument.has_more_parts_than(self.argument_parts))
    }

    /// What `E0106` says of the specialisation of the item `name` with such an argument.
    pub fn argument_message(&self, name: &str) -> String {
        format!("specialising `{name}` passes the limit on the size of a generic argument: one has more than {} parts (Appendix C.2)", self.argument_parts)
    }

    /// Whether an instance nested `depth` levels deep passes the instance depth.
    pub fn passed_by_instance_depth(&self, depth: usize) -> bool {
        depth > self.instance_depth
    }
}

/// The steps of the required evaluation in progress. An evaluation opens when the outermost entry begins and counts from zero;
/// an entry nested inside it (a table read, a loop's own value) belongs to the same evaluation.
#[derive(Debug, Clone, Copy, Default)]
pub struct StepCounter {
    /// The steps taken since the outermost evaluation opened.
    taken: u64,
    /// How many entries are open: the evaluation is the outermost one at zero.
    open: usize,
}

impl StepCounter {
    /// Opens an entry: the counter starts from zero when no other entry is open.
    pub fn open(&mut self) {
        if self.open == 0 {
            self.taken = 0;
        }
        self.open += 1;
    }

    /// Closes the entry the last [`StepCounter::open`] opened.
    pub fn close(&mut self) {
        self.open -= 1;
    }

    /// Takes one step and returns the steps taken so far in this evaluation.
    pub fn step(&mut self) -> u64 {
        self.taken += 1;
        self.taken
    }
}
