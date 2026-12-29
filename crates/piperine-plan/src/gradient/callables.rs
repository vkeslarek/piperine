//! [`CallableTable`]: the function values of one body, each with what its params are ever given and what its body gives for that.
//!
//! A function value reaches its call through locals, structs, arrays and other calls, as any value does, so a [`ReadFlow`] says which
//! ones a value may be ([`ReadFlow::callables`]). A closure is walked where it stands, over the captured locals of that place, and is
//! called elsewhere: the table joins the two, and the body is walked again until it holds still. A named function captures
//! nothing and is walked at each call.

use std::collections::HashMap;

use piperine_ir::{ExpressionId, FunctionId, ValueType};

use super::flow::{ReadFlow, SourceBits};

/// What a function value is, which is its identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Callable {
    /// A named function.
    Function(FunctionId),
    /// The closure with this body.
    Closure(ExpressionId),
}

/// What is known of one function value.
#[derive(Debug)]
struct CallableEntry<'ir> {
    callable: Callable,
    /// Its type.
    value_type: &'ir ValueType,
    /// What each argument of any call of the closure follows.
    arguments: Vec<ReadFlow>,
    /// The reads that decide whether some call of the closure runs.
    conditions: SourceBits,
    /// What the closure gives for those arguments.
    result: ReadFlow,
}

/// The function values of one body.
#[derive(Debug, Default)]
pub(super) struct CallableTable<'ir> {
    entries: Vec<CallableEntry<'ir>>,
    /// The number of each in `entries`.
    numbers: HashMap<Callable, usize>,
    /// Whether an entry was added or grew since the walk of the body began.
    grew: bool,
    /// Whether that walk met a call of a value no function value reaches.
    unnamed: bool,
    /// Whether such a call is one of any function value of its type: once the rest holds still.
    settled: bool,
}

impl<'ir> CallableTable<'ir> {
    /// Whether the body has to be walked again, for what this walk of it did not know at its beginning.
    pub(super) fn again(&mut self) -> bool {
        let (grew, unnamed) = (std::mem::take(&mut self.grew), std::mem::take(&mut self.unnamed));
        let settles = !grew && unnamed && !self.settled;
        self.settled |= settles;
        grew || settles
    }

    /// The number of `callable`, a value of `value_type`.
    pub(super) fn number(&mut self, callable: Callable, value_type: &'ir ValueType) -> usize {
        if let Some(number) = self.numbers.get(&callable) {
            return *number;
        }
        let number = self.entries.len();
        self.entries.push(CallableEntry { callable, value_type, arguments: Vec::new(), conditions: SourceBits::default(), result: ReadFlow::default() });
        self.numbers.insert(callable, number);
        self.grew = true;
        number
    }

    /// What the function value `number` is.
    pub(super) fn callable(&self, number: usize) -> Callable {
        self.entries[number].callable
    }

    /// The function values a call of `callee`, a value of `value_type`, may run. A callee that is none known by name may be any of its
    /// type; nothing when there is none, or while the rest of the body still grows.
    pub(super) fn called(&mut self, callee: &ReadFlow, value_type: &ValueType) -> Vec<usize> {
        let named: Vec<usize> = (0..self.entries.len()).filter(|number| callee.callables.contains(*number)).collect();
        if !named.is_empty() {
            return named;
        }
        self.unnamed = true;
        if !self.settled {
            return Vec::new();
        }
        (0..self.entries.len()).filter(|number| self.entries[*number].value_type == value_type).collect()
    }

    /// Whether a call of no function value the body has is one that loses the derivative of its arguments.
    pub(super) fn is_settled(&self) -> bool {
        self.settled
    }

    /// Notes a call of the closure `number` with `arguments` under `conditions`; what the closure gives, as far as it is known.
    pub(super) fn call(&mut self, number: usize, arguments: &[ReadFlow], conditions: &SourceBits) -> ReadFlow {
        let entry = &mut self.entries[number];
        if entry.arguments.len() < arguments.len() {
            entry.arguments.resize(arguments.len(), ReadFlow::default());
        }
        for (held, argument) in entry.arguments.iter_mut().zip(arguments) {
            self.grew |= held.join(argument);
        }
        self.grew |= entry.conditions.join(conditions);
        entry.result.clone()
    }

    /// What the closure `number` is called with, and under which conditions.
    pub(super) fn given(&self, number: usize) -> (Vec<ReadFlow>, SourceBits) {
        (self.entries[number].arguments.clone(), self.entries[number].conditions.clone())
    }

    /// Notes that the closure `number` gives `result`.
    pub(super) fn gives(&mut self, number: usize, result: &ReadFlow) {
        self.grew |= self.entries[number].result.join(result);
    }
}
