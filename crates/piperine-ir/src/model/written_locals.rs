//! The locals a piece of code writes (`Ir::written_locals`): the effect of a statement or a closure
//! body is each local it assigns, which the analog printer reads to keep a statement a later read needs.

use std::collections::BTreeSet;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::ids::ExpressionId;
use crate::model::{Ir, Statement};

/// What [`Ir::written_locals`] found, by expression: a slice of an `analog` block asks it of the same expressions once
/// for each site whose inputs are printed, so each is walked once.
#[derive(Debug)]
pub(crate) struct WrittenLocals {
    found: Box<[OnceLock<Box<[u32]>>]>,
    walks: AtomicU64,
}

impl WrittenLocals {
    /// Room for the expressions of an arena of `expressions`.
    fn for_arena(expressions: usize) -> WrittenLocals {
        WrittenLocals { found: (0..expressions).map(|_| OnceLock::new()).collect(), walks: AtomicU64::new(0) }
    }
}

impl Ir {
    /// How many expressions [`written_locals`](Self::written_locals) has walked for the first time.
    pub fn written_local_walks(&self) -> u64 {
        self.written.of(|| WrittenLocals::for_arena(self.expressions.len())).walks.load(Ordering::Relaxed)
    }

    /// The locals `statement` assigns that it does not declare itself: the place of an assignment, and every local a loop, an `if` or
    /// a block in what it evaluates writes.
    pub fn locals_written_by(&self, statement: &Statement) -> Vec<u32> {
        let mut written: Vec<u32> = statement.operands().into_iter().flat_map(|operand| self.written_locals(operand)).collect();
        if let Statement::Assign { place, .. } = statement {
            written.push(place.local);
        }
        written
    }

    /// The locals declared outside `e` that `e` assigns, in index order: every `Statement::Assign`
    /// target in `e` (a closure body, a loop body and a nested block included) except a local a
    /// `Statement::Let` inside `e` declares, which no code after `e` can see.
    pub fn written_locals(&self, e: ExpressionId) -> Vec<u32> {
        let memo = self.written.of(|| WrittenLocals::for_arena(self.expressions.len()));
        let walk = || {
            memo.walks.fetch_add(1, Ordering::Relaxed);
            self.walk_written_locals(e)
        };
        match memo.found.get(e.index()) {
            Some(found) => found.get_or_init(walk).to_vec(),
            // an expression added after the first question
            None => walk().into_vec(),
        }
    }

    /// The walk of [`written_locals`](Self::written_locals).
    fn walk_written_locals(&self, e: ExpressionId) -> Box<[u32]> {
        let (mut written, mut declared, mut seen) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let mut stack = vec![e];
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            let kind = self.expression(id);
            stack.extend(kind.operands());
            for statement in kind.statements() {
                match self.statement(*statement) {
                    Statement::Assign { place, .. } => {
                        written.insert(place.local);
                    }
                    Statement::Let { local, .. } => {
                        declared.insert(*local);
                    }
                    _ => {}
                }
                stack.extend(self.statement(*statement).operands());
            }
        }
        written.difference(&declared).copied().collect()
    }
}
