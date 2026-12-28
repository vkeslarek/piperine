//! What a function of the `analog` block leaves out of its statements because nothing it computes reads it (derivatives
//! design 6.7): a `let` whose local is read nowhere, and the parts of a tuple `let` past the first whose value is read
//! nowhere, printed as `()`. The second is what drops the tangents a `ddx` binds beside its value from a function that
//! reads the value alone: a call of a tangent function whose tangent is not read is printed as the call of the function it
//! is the tangent of.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Expression, ExpressionId, Ir, Statement, StatementId, ValueType};
use piperine_plan::PreparedValues;

/// Which parts of a local the code reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LocalParts {
    /// The locals read, whole or in part.
    read: BTreeSet<u32>,
    /// The locals read as a whole.
    whole: BTreeSet<u32>,
    /// The parts read one by one.
    parts: BTreeSet<(u32, u32)>,
}

impl LocalParts {
    /// Notes a read of the whole of `local`.
    pub(crate) fn of_whole(&mut self, local: u32) {
        self.read.insert(local);
        self.whole.insert(local);
    }

    /// Notes a read of the part `part` of `local`.
    pub(crate) fn of_part(&mut self, local: u32, part: u32) {
        self.read.insert(local);
        self.parts.insert((local, part));
    }

    /// Adds what `other` reads.
    fn join(&mut self, other: &LocalParts) {
        self.read.extend(&other.read);
        self.whole.extend(&other.whole);
        self.parts.extend(&other.parts);
    }
}

/// One `let` of the block.
#[derive(Debug)]
struct BlockLet {
    /// The statement.
    statement: StatementId,
    /// The local it binds.
    local: u32,
    /// Whether the code may leave it out when nothing reads its local: it cannot fault and does nothing but bind.
    may_be_left_out: bool,
    /// Where its value ends, for a tuple whose parts past the first may be left out: the tuples and the calls of tangent
    /// functions it is made of, each with the parts that may be left out there.
    ends: Vec<(ExpressionId, BTreeSet<u32>)>,
}

/// The `let`s of a block, and what may be left out of them.
#[derive(Debug, Default)]
pub(crate) struct BlockLets {
    /// Every `let`, the nested ones included.
    lets: Vec<BlockLet>,
}

/// What the code leaves out, for what has been found read so far.
#[derive(Debug, Clone, Default)]
pub(crate) struct UnreadParts {
    /// The `let`s left out.
    dead: BTreeSet<StatementId>,
    /// The `let`s left out, by the local each binds: those a later read brings back.
    left_out_by_local: BTreeMap<u32, Vec<StatementId>>,
    /// The expressions printed without some of their parts, each with those parts.
    projected: BTreeMap<ExpressionId, BTreeSet<u32>>,
    /// The parts left out of each narrowed local.
    narrowed: BTreeMap<u32, BTreeSet<u32>>,
    /// What the code read since this was made.
    pub(crate) demand: LocalParts,
}

impl UnreadParts {
    /// Whether the `let` `statement` is left out.
    pub(crate) fn drops(&self, statement: StatementId) -> bool {
        self.dead.contains(&statement)
    }

    /// Keeps again the `let`s of `local`, now read, and gives them: the walk of what the code reads goes on into their
    /// values, so a chain of `let`s that read one another is found in one round and not in one round for each.
    pub(crate) fn restore(&mut self, local: u32) -> Vec<StatementId> {
        let restored = self.left_out_by_local.remove(&local).unwrap_or_default();
        restored.iter().for_each(|statement| {
            self.dead.remove(statement);
        });
        restored
    }

    /// The parts left out of the value `expression`, when some are.
    pub(crate) fn left_out_of(&self, expression: ExpressionId) -> Option<&BTreeSet<u32>> {
        self.projected.get(&expression)
    }

    /// The parts left out of `local`, when some are.
    pub(crate) fn left_out_of_local(&self, local: u32) -> Option<&BTreeSet<u32>> {
        self.narrowed.get(&local)
    }
}

impl BlockLets {
    /// The `let`s of the statements `block` of `ir`, whose code reads the values `prepared` from its pin.
    pub(crate) fn of(ir: &Ir, block: &[StatementId], prepared: Option<&PreparedValues>) -> BlockLets {
        let mut found = Vec::new();
        let mut assigned = BTreeSet::new();
        let mut open: Vec<StatementId> = block.to_vec();
        let mut expressions: Vec<ExpressionId> = Vec::new();
        let mut seen = BTreeSet::new();
        loop {
            while let Some(statement) = open.pop() {
                match ir.statement(statement) {
                    Statement::Let { local, initial_value } => found.push((statement, *local, *initial_value)),
                    Statement::Assign { place, .. } => {
                        assigned.insert(place.local);
                    }
                    _ => {}
                }
                expressions.extend(ir.statement(statement).operands());
            }
            let Some(expression) = expressions.pop() else { break };
            if seen.insert(expression) {
                let kind = ir.expression(expression);
                expressions.extend(kind.operands());
                open.extend_from_slice(kind.statements());
            }
        }
        let mut bound: BTreeMap<u32, usize> = BTreeMap::new();
        for (_, local, _) in &found {
            *bound.entry(*local).or_default() += 1;
        }
        let lets = found
            .into_iter()
            .map(|(statement, local, value)| {
                let kept = assigned.contains(&local);
                let may_be_left_out = !kept && Self::only_binds(ir, value) && !ir.statement_can_fault(statement);
                let ends = if kept || bound[&local] > 1 { None } else { Self::ends(ir, value, prepared) };
                BlockLet { statement, local, may_be_left_out, ends: ends.unwrap_or_default() }
            })
            .collect();
        BlockLets { lets }
    }

    /// Whether `value` runs no statement but `let`s and leaves no loop or function.
    fn only_binds(ir: &Ir, value: ExpressionId) -> bool {
        let mut open = vec![value];
        while let Some(at) = open.pop() {
            let kind = ir.expression(at);
            if matches!(kind, Expression::Break(_) | Expression::Continue | Expression::Return(_)) {
                return false;
            }
            open.extend(kind.operands());
            for statement in kind.statements() {
                if !matches!(ir.statement(*statement), Statement::Let { .. }) {
                    return false;
                }
                open.extend(ir.statement(*statement).operands());
            }
        }
        true
    }

    /// Where the tuple `value` ends, each end with the parts past the first that nothing but the tuple evaluates for an effect;
    /// `None` for a value whose ends are not all written out (a loop, a local, a call of no tangent function, a value read
    /// whole from the pin of the prepared values).
    fn ends(ir: &Ir, value: ExpressionId, prepared: Option<&PreparedValues>) -> Option<Vec<(ExpressionId, BTreeSet<u32>)>> {
        let ValueType::Tuple(types) = ir.expression_type(value) else { return None };
        let all: BTreeSet<u32> = (1..types.len() as u32).collect();
        let mut ends = Vec::new();
        let mut open = vec![value];
        while let Some(at) = open.pop() {
            if prepared.is_some_and(|prepared| prepared.item(at).is_some()) {
                return None;
            }
            match ir.expression(at) {
                Expression::Tuple(parts) => {
                    let may = all.iter().copied().filter(|part| parts.get(*part as usize).is_some_and(|part| !ir.expression_can_fault(*part) && Self::only_binds(ir, *part))).collect();
                    ends.push((at, may));
                }
                Expression::Call { function, arguments } => {
                    let original = ir.function(ir.function(*function).tangent_of()?);
                    let tangents = arguments.get(original.params().len()..)?;
                    let quiet = tangents.iter().all(|argument| !ir.expression_can_fault(*argument) && Self::only_binds(ir, *argument));
                    ends.push((at, if quiet { all.clone() } else { BTreeSet::new() }));
                }
                Expression::If { then, otherwise, .. } => open.extend([*then, *otherwise]),
                Expression::Dispatch { arms, .. } => open.extend(arms.iter().map(|arm| arm.body)),
                Expression::Block { value: Some(value), .. } => open.push(*value),
                Expression::Block { value: None, .. } | Expression::Panic { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) => {}
                _ => return None,
            }
        }
        Some(ends)
    }

    /// What is left out of the code when it reads `demand`.
    pub(crate) fn unread_parts(&self, demand: &LocalParts) -> UnreadParts {
        let mut unread_parts = UnreadParts::default();
        for binding in &self.lets {
            if binding.may_be_left_out && !demand.read.contains(&binding.local) {
                unread_parts.dead.insert(binding.statement);
                unread_parts.left_out_by_local.entry(binding.local).or_default().push(binding.statement);
            }
            if demand.whole.contains(&binding.local) {
                continue;
            }
            // a part is left out of the local when every end can leave it out: the arms share one type
            let Some((_, first)) = binding.ends.first() else { continue };
            let out: BTreeSet<u32> = first.iter().copied().filter(|part| !demand.parts.contains(&(binding.local, *part)) && binding.ends.iter().all(|(_, may)| may.contains(part))).collect();
            if out.is_empty() {
                continue;
            }
            unread_parts.projected.extend(binding.ends.iter().map(|(end, _)| (*end, out.clone())));
            unread_parts.narrowed.insert(binding.local, out);
        }
        unread_parts
    }

    /// The narrowing of the code that reads what `read` says it reads under a narrowing: the least one, found from the code that
    /// reads nothing, adding what each round reads until no round reads more.
    pub(crate) fn settle(&self, mut read: impl FnMut(UnreadParts) -> LocalParts) -> UnreadParts {
        let mut demand = LocalParts::default();
        loop {
            let found = read(self.unread_parts(&demand));
            let mut joined = demand.clone();
            joined.join(&found);
            if joined == demand {
                return self.unread_parts(&demand);
            }
            demand = joined;
        }
    }
}
