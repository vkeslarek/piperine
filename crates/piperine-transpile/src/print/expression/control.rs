//! Loops, exits and function values of the IR as Rust (design "Control flow: known decisions print plain Rust"); an assignment is a statement
//! (`print/statement.rs`).
//! Where every decision is known the text is plain Rust: `loop`, `while`, `for`, `break`,
//! `continue`, `return`, each loop counted by an `runtime::Trips` so that a loop of more than 2^24
//! iterations is a panic, not a hang (Q5 (b), §1 rule 11). The methods are
//! `ExpressionPrinter`'s: `print/expression.rs` only dispatches to them.

use piperine_ir::{DispatchArm, Expression, ExpressionId, FunctionId, StatementId, ValueType};

use crate::TranspileError;
use crate::print::expression::{ExpressionPrinter, ExpressionPiece, Precedence};
use crate::print::{Text, TypeItems};

impl<'a> ExpressionPrinter<'a> {
    /// A loop, `loop`, `while` or `for`: plain Rust counted by an `runtime::Trips`.
    pub(super) fn loop_expression(&self, e: ExpressionId) -> Result<ExpressionPiece, TranspileError> {
        match self.ir.expression(e) {
            Expression::Loop { body } => self.counted_loop(e, "loop", body),
            Expression::While { condition: cond, body } => self.counted_while(e, *cond, body),
            Expression::ForRange { local, low, high, inclusive, reverse, body } => self.counted_for(e, *local, *low, *high, *inclusive, *reverse, body),
            _ => Err(self.unsupported(e, "a form that is not a loop")),
        }
    }

    /// `loop { .. }` counted by an `runtime::Trips`.
    fn counted_loop(&self, e: ExpressionId, word: &str, body: &[StatementId]) -> Result<ExpressionPiece, TranspileError> {
        let lines = self.loop_body(body)?;
        Ok(self.counted(e, word, &format!("{}loop {}", self.label_read_in(&lines), Self::braced(&format!("trips_.tick();{}", Self::after(&lines))))))
    }

    /// `while cond { .. }` counted by an `runtime::Trips`.
    fn counted_while(&self, e: ExpressionId, cond: ExpressionId, body: &[StatementId]) -> Result<ExpressionPiece, TranspileError> {
        let lines = self.loop_body(body)?;
        let outer = self.condition.replace(Some(self.loops.get()));
        let condition = self.piece(cond).map(|printed| printed.at(Precedence::Or));
        self.condition.set(outer);
        Ok(self.counted(e, "while", &format!("{}while {} {}", self.label_read_in(&lines), condition?, Self::braced(&format!("trips_.tick();{}", Self::after(&lines))))))
    }

    /// `for local in low..high { .. }` counted by an `runtime::Trips`. A range over the `runtime` integers
    /// is not iterable, so Rust counts the raw values and the body binds the loop's local from
    /// each (`.rev()` walks the range from the top down).
    fn counted_for(&self, e: ExpressionId, local: u32, low: ExpressionId, high: ExpressionId, inclusive: bool, reverse: bool, body: &[StatementId]) -> Result<ExpressionPiece, TranspileError> {
        let (low_ty, high_ty) = (self.ir.expression_type(low), self.ir.expression_type(high));
        let Some(name) = self.local(local) else {
            return Err(self.unsupported(e, "a loop variable out of range"));
        };
        if low_ty == high_ty && low_ty.is_wide_integer() {
            return self.counted_wide_for(e, name, (low, high), (inclusive, reverse), body);
        }
        let path = match (low_ty, high_ty) {
            (ValueType::UnsignedInteger(_) | ValueType::Integer(_), _) if low_ty == high_ty => self.integer_path(low_ty, e)?,
            _ => return Err(self.unsupported(e, "a `for` range whose bounds are not one known integer type")),
        };
        let raw = crate::print::Text::generated("index");
        let (low, high) = (self.piece(low)?.at(Precedence::Atom), self.piece(high)?.at(Precedence::Atom));
        let dots = if inclusive { "..=" } else { ".." };
        let range = if reverse { format!("({low}.get(){dots}{high}.get()).rev()") } else { format!("{low}.get(){dots}{high}.get()") };
        let lines = self.loop_body(body)?;
        // the loop variable of `for k in 0..N` may be unread: the loop then counts trips only
        let bound = format!("#[allow(unused_variables)] let {name} = {path}::new({raw});");
        Ok(self.counted(e, "for", &format!("{}for {raw} in {range} {}", self.label_read_in(&lines), Self::braced(&format!("trips_.tick();\n{bound}{}", Self::after(&lines))))))
    }

    /// [`Self::counted_for`] over integers wider than 64 bits, which Rust has no range of: the value of the next pass is stepped
    /// before the body, so a `continue` goes on with it, and whether there is one is known before the step, so the last value of
    /// the type ends the loop.
    fn counted_wide_for(&self, e: ExpressionId, name: &str, (low, high): (ExpressionId, ExpressionId), (inclusive, reverse): (bool, bool), body: &[StatementId]) -> Result<ExpressionPiece, TranspileError> {
        let counted = self.ir.expression_type(low);
        let path = self.wide_path(counted, e)?;
        let one = if matches!(counted, ValueType::Integer(_)) { "from_i128(1_i128)" } else { "from_u128(1_u128)" };
        let (low, high) = (self.piece(low)?.at(Precedence::Low), self.piece(high)?.at(Precedence::Low));
        let lines = self.loop_body(body)?;
        let within = if inclusive { "<=" } else { "<" };
        let (first, step, further) = match (reverse, inclusive) {
            (false, true) => ("low_", "wrapping_add", "next_ < high_"),
            (false, false) => ("low_", "wrapping_add", "next_.wrapping_add(one_) < high_"),
            (true, true) => ("high_", "wrapping_sub", "next_ > low_"),
            (true, false) => ("high_.wrapping_sub(one_)", "wrapping_sub", "next_ > low_"),
        };
        let opening = format!("let (low_, high_, one_) = ({low}, {high}, {path}::{one});\nlet mut next_ = {first};\nlet mut more_ = low_ {within} high_;");
        let pass = format!("trips_.tick();\n#[allow(unused_variables)] let {name} = next_;\nmore_ = {further};\nnext_ = next_.{step}(one_);{}", Self::after(&lines));
        Ok(self.counted(e, "for", &format!("{opening}\n{}while more_ {}", self.label_read_in(&lines), Self::braced(&pass))))
    }

    /// `text`, a loop, as a block that makes its `runtime::Trips` first: `form` and the loop's origin
    /// name the loop when it runs past the bound.
    fn counted(&self, e: ExpressionId, form: &str, text: &str) -> ExpressionPiece {
        let origin = self.ir.expression_origin(e);
        let named = format!("{form} @ {}:{}:{}", origin.file, origin.line, origin.column);
        let inside = format!("let mut trips_ = runtime::Trips::new({named:?});\n{text}");
        ExpressionPiece::new(Self::braced(&inside), Precedence::Low)
    }

    /// The lines of `body`, counted as inside a loop while they print.
    fn loop_body(&self, body: &[StatementId]) -> Result<String, TranspileError> {
        self.loops.set(self.loops.get() + 1);
        let lines = self.block_lines(body, None);
        self.loops.set(self.loops.get() - 1);
        lines
    }

    /// `lines` after a line that precedes them: a newline and `lines`, or nothing when empty.
    fn after(lines: &str) -> String {
        if lines.is_empty() { String::new() } else { format!("\n{lines}") }
    }

    /// The label of a loop whose body holds the lines `lines`, when an exit in them names it: the condition of a `while` there leaves it.
    fn label_read_in(&self, lines: &str) -> String {
        let label = format!("'loop{}", self.loops.get() + 1);
        let named = lines.match_indices(&label).any(|(at, _)| !lines[at + label.len()..].starts_with(|next: char| next.is_ascii_digit()));
        if named { format!("{label}: ") } else { String::new() }
    }

    /// `word`, an exit of the innermost loop, with the label of the loop where it stands in the condition of a `while`.
    fn exit_of_loop(&self, word: &str) -> String {
        let depth = self.loops.get();
        if self.condition.get() == Some(depth) { format!("{word} 'loop{depth}") } else { word.to_string() }
    }

    /// `break` or `break value` out of the innermost loop.
    pub(super) fn leave_loop(&self, e: ExpressionId, value: Option<ExpressionId>) -> Result<ExpressionPiece, TranspileError> {
        if self.loops.get() == 0 {
            return Err(self.unsupported(e, "`break` outside a loop"));
        }
        let text = match value {
            Some(v) => format!("{} {}", self.exit_of_loop("break"), self.piece(v)?.at(Precedence::Low)),
            None => self.exit_of_loop("break"),
        };
        Ok(ExpressionPiece::new(text, Precedence::Low))
    }

    /// `continue` in the innermost loop.
    pub(super) fn continue_loop(&self, e: ExpressionId) -> Result<ExpressionPiece, TranspileError> {
        if self.loops.get() == 0 {
            return Err(self.unsupported(e, "`continue` outside a loop"));
        }
        Ok(ExpressionPiece::new(self.exit_of_loop("continue"), Precedence::Low))
    }

    /// `return` or `return value` from the function, or from the closure it is written in.
    pub(super) fn return_from_function(&self, e: ExpressionId, value: Option<ExpressionId>) -> Result<ExpressionPiece, TranspileError> {
        // inside a closure `return` is the closure's own exit, in a function and in a body alike
        if self.returns.is_none() && self.closures.get() == 0 {
            return Err(self.unsupported(e, "`return` outside a function"));
        }
        let text = match value {
            Some(v) => format!("return {}", self.piece(v)?.at(Precedence::Low)),
            None => "return".to_string(),
        };
        Ok(ExpressionPiece::new(text, Precedence::Low))
    }

    // ---- function values and recursion (CV-05 to CV-07) ---------------------------------------

    /// The Rust type of a function value: `std::rc::Rc<dyn Fn(A, B) -> R>`, one owned
    /// representation for every function value (a param, a local, a result, a capture), so that a
    /// function can return one, a capturing closure included (§1.5.10, §1.5.14). A read clones it
    /// (`ExpressionPrinter::local_value`), as a function value is copied.
    pub(super) fn function_type(&self, params: &[ValueType], ret: &ValueType, path: &str) -> Result<String, TranspileError> {
        let mut printed = Vec::with_capacity(params.len());
        for p in params {
            printed.push(self.rust_type(p, path)?);
        }
        Ok(format!("std::rc::Rc<dyn Fn({}) -> {}>", printed.join(", "), self.rust_type(ret, path)?))
    }

    /// The function value `piece` of expression `e` as the one Rust type of its function type, `piece as std::rc::Rc<dyn Fn(..) ->
    /// ..>`. Each named function and each closure is a Rust type of its own, so two of them that meet (the arms of an `if` or a
    /// `match`, an assignment, the elements of an array) would not unify; written as the function type, every function value of one
    /// signature is one Rust type wherever it stands (§1.5.10, §1.5.14).
    pub(super) fn typed_function_value(&self, e: ExpressionId, piece: ExpressionPiece) -> Result<ExpressionPiece, TranspileError> {
        let ValueType::Fn(params, ret) = self.ir.expression_type(e) else {
            return Err(self.unsupported(e, "a function value whose type is not a function type"));
        };
        let ty = self.function_type(params, ret, &self.path)?;
        // a cast binds tighter than every binary operator and looser than a call or a field: a callee or a receiver parenthesizes it
        Ok(ExpressionPiece::new(format!("{} as {ty}", piece.at(Precedence::Atom)), Precedence::Unary))
    }

    /// The read of local `name` of type `ty` as a value: a value that holds a shared part (a function value or an indirect payload),
    /// is cloned (the `Rc` is shared, the read leaves the local usable; its type is not `Copy`, `TypeItems::holds_shared`);
    /// any other local is its name.
    pub(super) fn local_value(&self, name: &str, ty: &ValueType) -> String {
        if TypeItems::holds_shared(self.ir, ty) { format!("{name}.clone()") } else { name.to_string() }
    }

    /// The line a closure that makes commits (an `emit` in its body) opens with: it takes its own handle to the reaction's
    /// `SharedCommits`, as it takes a copy of every function value it captures. A reaction or a kernel whose code holds this line
    /// makes its commits in a `SharedCommits` (`ReactionCommits`).
    pub(crate) const SHARE_COMMITS: &'static str = "let commits_ = commits_.clone();";

    /// The dispatch `e` (P2.3): `match value.clone() { E::Leaf0(a, b) => (|| -> T { body })(), .. }`. Each arm is the body of its
    /// leaf, so it is a Rust closure called where it stands: a `return` in it leaves the arm, as it leaves a closure.
    pub(super) fn dispatch(&self, e: ExpressionId, value: ExpressionId, arms: &[DispatchArm]) -> Result<ExpressionPiece, TranspileError> {
        let result = self.rust_type(self.ir.expression_type(e), &self.path)?;
        let scrutinee = self.piece(value)?.at(Precedence::Atom);
        let mut lines = Vec::with_capacity(arms.len());
        for (index, arm) in arms.iter().enumerate() {
            lines.push(self.dispatch_arm(e, value, index, arm, &result)?);
        }
        Ok(ExpressionPiece::new(format!("match {scrutinee}.clone() {{ {} }}", lines.join(" ")), Precedence::Atom))
    }

    /// One arm of the dispatch `e` on `value`: the pattern of its variant, its fields bound to the arm's locals, and its body as a
    /// closure called at once.
    fn dispatch_arm(&self, e: ExpressionId, value: ExpressionId, index: usize, arm: &DispatchArm, result: &str) -> Result<String, TranspileError> {
        let (variant, fields) = self.variant_label(self.ir.expression_type(value), index as u32).ok_or_else(|| self.unsupported(e, "a dispatch on a value that is not an enum"))?;
        let ValueType::Enum(owner) = self.ir.expression_type(value).clone() else { return Err(self.unsupported(e, "a dispatch on a value that is not an enum")) };
        let reach = piperine_ir::TypeReach::new(self.ir.types());
        let mut names = Vec::with_capacity(arm.environment.len());
        let mut unwrapped = String::new();
        for (local, (_, held)) in arm.environment.iter().zip(&fields) {
            let name = Self::unused_prefix(self.ir, arm.body, *local, self.local(*local).ok_or_else(|| self.unsupported(e, "a dispatch local out of range"))?);
            // a payload held behind an `Rc` (R-4) is bound to the value it holds
            if name != "_" && reach.is_indirect(owner, held) {
                unwrapped.push_str(&format!("let {name} = (*{name}).clone(); "));
            }
            names.push(name);
        }
        let pattern = if names.is_empty() { variant } else { format!("{variant}({})", names.join(", ")) };
        let loops = self.loops.replace(0);
        self.closures.set(self.closures.get() + 1);
        let body = self.expression(arm.body);
        self.closures.set(self.closures.get() - 1);
        self.loops.set(loops);
        Ok(format!("{pattern} => (|| -> {result} {{ {unwrapped}{} }})(),", body?))
    }

    /// The closure `e` as a function value: `std::rc::Rc::new(move |a: A, ..| ..)`. A `move` closure
    /// takes each local it reads, so each function value it captures from outside is cloned
    /// first (`{ let f = f.clone(); std::rc::Rc::new(move |..| f(..)) }`) and stays usable after.
    pub(super) fn closure_value(&self, e: ExpressionId) -> Result<ExpressionPiece, TranspileError> {
        let closure = self.typed_closure(e)?;
        let value = format!("std::rc::Rc::new({closure})");
        let mut lines = Vec::new();
        if closure.contains("commits_") {
            lines.push(Self::SHARE_COMMITS.to_string());
        }
        for local in self.captured_function_values(e) {
            let Some(name) = self.local(local) else {
                return Err(self.unsupported(e, "a captured local out of range"));
            };
            lines.push(format!("let {name} = {name}.clone();"));
        }
        if lines.is_empty() {
            return Ok(ExpressionPiece::new(value, Precedence::Atom));
        }
        lines.push(value);
        Ok(ExpressionPiece::new(format!("{{\n{}\n}}", Self::indent(&lines.join("\n"))), Precedence::Low))
    }

    /// The locals closure `e` reads that are bound outside it and hold a shared part (a function value, alone or in a composite), in index order:
    /// every `Local` read in its body but its own params, the params of the closures inside it
    /// and the `let` and `for` locals of the blocks and loops inside it.
    fn captured_function_values(&self, e: ExpressionId) -> Vec<u32> {
        let mut bound = std::collections::BTreeSet::new();
        let mut read = std::collections::BTreeSet::new();
        let mut exprs = vec![e];
        while let Some(id) = exprs.pop() {
            let kind = self.ir.expression(id);
            match kind {
                Expression::Closure { params, .. } => bound.extend(params.iter().copied()),
                Expression::ForRange { local, .. } => {
                    bound.insert(*local);
                }
                Expression::Local(i) if TypeItems::holds_shared(self.ir, self.ir.expression_type(id)) => {
                    read.insert(*i);
                }
                _ => {}
            }
            for s in kind.statements() {
                if let piperine_ir::Statement::Let { local, .. } = self.ir.statement(*s) {
                    bound.insert(*local);
                }
            }
            Self::children(self.ir, kind, &mut exprs);
        }
        read.difference(&bound).copied().collect()
    }

    /// Whether `function` is on a call cycle: it reaches itself through calls and function values.
    pub fn is_recursive(ir: &piperine_ir::Ir, function: FunctionId) -> bool {
        Self::reaches(ir, function, function)
    }

    /// Whether `from` reaches `to` through one or more calls or function values.
    fn reaches(ir: &piperine_ir::Ir, from: FunctionId, to: FunctionId) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        let mut pending = vec![from];
        while let Some(f) = pending.pop() {
            let mut exprs = vec![ir.function(f).body()];
            while let Some(e) = exprs.pop() {
                let target = match ir.expression(e) {
                    Expression::Call { function, .. } | Expression::FunctionRef(function) => Some(*function),
                    _ => None,
                };
                if let Some(g) = target {
                    if g == to {
                        return true;
                    }
                    if seen.insert(g.index()) {
                        pending.push(g);
                    }
                }
                Self::children(ir, ir.expression(e), &mut exprs);
            }
        }
        false
    }

    /// The trailing `runtime::ControlDepth` argument of a call to `callee`: `depth_.deeper("callee")` from
    /// a function on a call cycle with it, `runtime::ControlDepth::root()` from anywhere else; nothing when
    /// `callee` is on no cycle.
    pub(super) fn depth_argument(&self, callee: FunctionId) -> Option<String> {
        if !Self::is_recursive(self.ir, callee) {
            return None;
        }
        let same_cycle = self.function.is_some_and(|caller| Self::reaches(self.ir, callee, caller) && Self::reaches(self.ir, caller, callee));
        Some(if same_cycle { format!("depth_.deeper({:?})", self.ir.function(callee).name()) } else { "runtime::ControlDepth::root()".to_string() })
    }

    /// A function used as a value: its path in an `Rc`, or a closure over the trailing arguments it
    /// takes (the environment, the depth) so that its type is the `Fn` of its params.
    pub(super) fn function_value(&self, function: FunctionId) -> Result<ExpressionPiece, TranspileError> {
        let f = self.ir.function(function);
        let envs = Self::environment_reads(self.ir, function);
        let depth = self.depth_argument(function);
        let generic = if Self::is_generic(self.ir, function) { format!("::<{}>", if self.plain { "f64" } else { "R" }) } else { String::new() };
        let name = format!("{}{generic}", Text::identifier(f.name()));
        if envs.is_empty() && depth.is_none() {
            return Ok(ExpressionPiece::new(format!("std::rc::Rc::new({name})"), Precedence::Atom));
        }
        let params: Vec<String> = (0..f.params().len()).map(|i| Text::generated(&format!("arg{i}"))).collect();
        let mut arguments = params.clone();
        arguments.extend(envs.into_iter().map(|env| self.read(Self::environment_name(env))));
        arguments.extend(depth);
        Ok(ExpressionPiece::new(format!("std::rc::Rc::new(move |{}| {name}({}))", params.join(", "), arguments.join(", ")), Precedence::Atom))
    }

    /// `callee(args)` where `callee` is a value of function type: a local is called by its name,
    /// through the `Rc` it holds, not cloned. Every other callee (a field, an index, a call result,
    /// a block, anything that is not a plain path) is printed in parentheses, `(callee)(args)`:
    /// Rust reads `h.f(args)` as a method call, and the parentheses make every form a call of the
    /// value.
    pub(super) fn call_value(&self, e: ExpressionId, callee: ExpressionId, args: &[ExpressionId]) -> Result<ExpressionPiece, TranspileError> {
        if !matches!(self.ir.expression_type(callee), ValueType::Fn(..)) {
            return Err(self.unsupported(e, "a call through a value that is not a function"));
        }
        let printed = args.iter().map(|a| self.expression(*a)).collect::<Result<Vec<_>, TranspileError>>()?;
        let called = match self.ir.expression(callee) {
            Expression::Local(i) => match self.local(*i) {
                Some(name) => name.to_string(),
                None => return Err(self.unsupported(callee, "a local out of range")),
            },
            _ => format!("({})", self.piece(callee)?.text),
        };
        Ok(ExpressionPiece::new(format!("{called}({})", printed.join(", ")), Precedence::Atom))
    }
}
