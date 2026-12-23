//! The code of the tree: statements and expressions, written by an iterative walk.

use crate::differentiate::Variable;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{DispatchArm, 
    BinaryOp, CommitTarget, Drive, EmitField, ValueEnvironment, Expression, ExpressionData, Ir, Operator, PresencePart, Place, Projection, QuantityRole, Statement, Terminal, UnaryOp, ValueType,
};
use crate::typing::Typing;

use super::{PrintPiece, IrPrinter, PrintScope};

impl<'a> IrPrinter<'a> {
    /// A terminal by the name the scope gives it.
    pub(super) fn terminal(scope: PrintScope<'_>, t: Terminal) -> String {
        match t {
            Terminal::Ground => "gnd".to_string(),
            Terminal::Node(i) => scope.nodes.get(i as usize).map_or(format!("<bad node {i}>"), |n| IrPrinter::name(&n.name)),
            Terminal::Own(k) => format!("own{k}"),
        }
    }

    /// What a `ddx` differentiates against, as the read of it prints.
    fn variable(scope: PrintScope<'_>, variable: Variable) -> String {
        match variable {
            Variable::Potential { plus, minus } => format!("probe({}, {})", IrPrinter::terminal(scope, plus), IrPrinter::terminal(scope, minus)),
            Variable::Flow { branch } => format!("flow(b{branch})"),
        }
    }

    /// A carrier by the name the scope gives it.
    pub(super) fn carrier(scope: PrintScope<'_>, i: u32) -> String {
        scope.carriers.get(i as usize).map_or(format!("<bad carrier {i}>"), |c| IrPrinter::name(&c.name))
    }

    /// What a commit names inside its carrier, as pieces after the carrier's name: `[element]`, then `.k` for a field
    /// and `[index]` for an element of a value array.
    pub(super) fn target(next: &mut Vec<PrintPiece>, target: &CommitTarget) {
        if let Some(element) = target.element {
            next.extend([PrintPiece::Text("[".into()), PrintPiece::Expression(element), PrintPiece::Text("]".into())]);
        }
        for step in &target.path {
            match step {
                Projection::Field(k) => next.push(PrintPiece::Text(format!(".{k}"))),
                Projection::Index(index) => next.extend([PrintPiece::Text("[".into()), PrintPiece::Expression(*index), PrintPiece::Text("]".into())]),
            }
        }
    }

    /// What a definition names inside its carrier, for the structural form: ` at N` for the element, then the steps.
    pub(super) fn drive_target_key(drive: &Drive) -> String {
        let mut out = drive.element.map_or(String::new(), |e| format!(" at {e}"));
        for step in &drive.path {
            match step {
                Projection::Field(k) => out.push_str(&format!(".{k}")),
                Projection::Index(index) => out.push_str(&format!("[e{}]", index.0)),
            }
        }
        out
    }

    /// `target`, as the structural form writes it: `at eN` for the element, `.k` and `[eN]` for the steps.
    pub(super) fn target_key(target: &CommitTarget) -> String {
        let mut out = target.element.map_or(String::new(), |e| format!("at e{}", e.0));
        for step in &target.path {
            match step {
                Projection::Field(k) => out.push_str(&format!(".{k}")),
                Projection::Index(index) => out.push_str(&format!("[e{}]", index.0)),
            }
        }
        out
    }

    /// An assignment target as pieces: the local, then `.k` for a field and `[index]` for an element.
    pub(super) fn place(scope: PrintScope<'_>, place: &Place) -> Vec<PrintPiece> {
        let mut pieces = vec![PrintPiece::Text(IrPrinter::local(scope, place.local))];
        for step in &place.path {
            match step {
                Projection::Field(k) => pieces.push(PrintPiece::Text(format!(".{k}"))),
                Projection::Index(index) => pieces.extend([PrintPiece::Text("[".into()), PrintPiece::Expression(*index), PrintPiece::Text("]".into())]),
            }
        }
        pieces
    }

    /// A local by the name the scope gives it.
    pub(super) fn local(scope: PrintScope<'_>, i: u32) -> String {
        scope.locals.get(i as usize).map_or(format!("<bad local {i}>"), |l| IrPrinter::name(&l.name))
    }

    // ---- the tree of one statement or expression -------------------------------------------

    /// The text of `root`, written by an explicit stack.
    pub(super) fn render(&mut self, scope: PrintScope<'_>, root: PrintPiece) -> String {
        if self.structural {
            // A statement is written out on its own: its numbering starts afresh.
            self.printed.clear();
            self.on_stack.clear();
            self.numbers.clear();
        }
        let mut text = String::new();
        let mut stack = vec![root];
        let mut next = Vec::new();
        while let Some(piece) = stack.pop() {
            match piece {
                PrintPiece::Text(t) => text.push_str(&t),
                PrintPiece::Exit(id) => {
                    self.on_stack.remove(&id);
                }
                PrintPiece::Statement(id) => self.statement(scope, id, &mut next),
                PrintPiece::Expression(id) => self.expression(scope, id, &mut next),
                PrintPiece::Arm(id) => {
                    let block = matches!(self.ir.expressions.get(id.index()).map(|e| &e.kind), Some(Expression::Block { .. }));
                    if block && !self.printed.contains(&id) {
                        next.push(PrintPiece::Expression(id));
                    } else {
                        next.extend([PrintPiece::Text("{ ".into()), PrintPiece::Expression(id), PrintPiece::Text(" }".into())]);
                    }
                }
            }
            // `next` holds the pieces in the order they are written.
            stack.extend(next.drain(..).rev());
        }
        text
    }

    /// Pushes the pieces of statement `id` onto the walk; one arm per `Statement` form.
    pub(super) fn statement(&self, scope: PrintScope<'_>, id: StatementId, next: &mut Vec<PrintPiece>) {
        let Some(statement) = self.ir.statements.get(id.index()) else {
            next.push(PrintPiece::Text(format!("<bad stmt {}>", id.0)));
            return;
        };
        match statement {
            Statement::Let { local, initial_value } => {
                next.push(PrintPiece::Text(format!("let {} = ", IrPrinter::local(scope, *local))));
                next.push(PrintPiece::Expression(*initial_value));
            }
            Statement::Expression(e) => next.push(PrintPiece::Expression(*e)),
            Statement::Assign { place, operator: op, value } => {
                let op = op.map_or(String::new(), |op| IrPrinter::binary_op(op).to_string());
                next.extend(IrPrinter::place(scope, place));
                next.push(PrintPiece::Text(format!(" {op}= ")));
                next.push(PrintPiece::Expression(*value));
            }
            Statement::BoundStep { value, when, .. } => {
                next.extend([PrintPiece::Text("bound_step(".into()), PrintPiece::Expression(*value), PrintPiece::Text(")".into())]);
                if let Some(when) = when {
                    next.extend([PrintPiece::Text(" when ".into()), PrintPiece::Expression(*when)]);
                }
            }
            Statement::Contribute { branch, quantity, addends } => {
                let q = if *quantity == QuantityRole::Flow { "flow" } else { "potential" };
                next.push(PrintPiece::Text(format!("b{branch}.{q} +> ")));
                for (i, a) in addends.iter().enumerate() {
                    let sep = if i == 0 { "" } else { ", " };
                    let op = if a.operator == Operator::Direct { "direct" } else { "ddt" };
                    let neg = if a.negated { "neg " } else { "" };
                    next.push(PrintPiece::Text(format!("{sep}{neg}{op} ")));
                    next.push(PrintPiece::Expression(a.value));
                }
            }
            Statement::Commit { carrier, value, after, target } => {
                next.push(PrintPiece::Text(IrPrinter::carrier(scope, *carrier)));
                if let Some(target) = target {
                    IrPrinter::target(next, target);
                }
                next.push(PrintPiece::Text(" <- ".into()));
                next.push(PrintPiece::Expression(*value));
                if let Some(after) = after {
                    next.extend([PrintPiece::Text(" after ".into()), PrintPiece::Expression(*after)]);
                }
            }
            Statement::Trace { site, fields } => {
                next.push(PrintPiece::Text(format!("trace{site} {{")));
                IrPrinter::emit_fields(next, fields, &|field| format!("f{field}"));
                next.push(PrintPiece::Text("}".into()));
            }
            Statement::Emit { stream, fields } => {
                let stream_plan = scope.streams.get(*stream as usize);
                let name = stream_plan.map_or(format!("<bad stream {stream}>"), |s| IrPrinter::name(&s.name));
                next.push(PrintPiece::Text(format!("emit {name}(")));
                let field_name = |field: u32| {
                    stream_plan.and_then(|s| s.fields.get(field as usize)).map_or("<bad field>".to_string(), |f| IrPrinter::name(&f.name))
                };
                IrPrinter::emit_fields(next, fields, &field_name);
                next.push(PrintPiece::Text(")".into()));
            }
        }
    }

    /// The fields of a `trace` or an `emit`, separated by `, `: a value as `<name> = <expression>`, a text as
    /// `<name> = "<text>"`; `value_name` names the field a value is written to.
    fn emit_fields(next: &mut Vec<PrintPiece>, fields: &[EmitField], value_name: &dyn Fn(u32) -> String) {
        for (i, f) in fields.iter().enumerate() {
            if i > 0 {
                next.push(PrintPiece::Text(", ".into()));
            }
            match f {
                EmitField::Value { field, value } => {
                    next.push(PrintPiece::Text(format!("{} = ", value_name(*field))));
                    next.push(PrintPiece::Expression(*value));
                }
                EmitField::Text { name, text } => next.push(PrintPiece::Text(format!("{} = {text:?}", IrPrinter::name(name)))),
            }
        }
    }

    /// `items` separated by `, `.
    pub(super) fn list(next: &mut Vec<PrintPiece>, items: &[ExpressionId]) {
        for (i, &item) in items.iter().enumerate() {
            if i > 0 {
                next.push(PrintPiece::Text(", ".into()));
            }
            next.push(PrintPiece::Expression(item));
        }
    }

    /// A dispatch: `dispatch value { Leaves::Leaf0(a, b) => body; Leaves::Leaf1() => body }`, one arm per variant, its locals the
    /// fields of the variant.
    fn dispatch_pieces(&self, scope: PrintScope<'_>, next: &mut Vec<PrintPiece>, value: ExpressionId, arms: &[DispatchArm]) {
        let enumeration = match self.ir.expressions.get(value.index()).map(|data| &data.value_type) {
            Some(ValueType::Enum(id)) => Some(*id),
            _ => None,
        };
        next.extend([PrintPiece::Text("dispatch ".into()), PrintPiece::Expression(value), PrintPiece::Text(" { ".into())]);
        for (index, arm) in arms.iter().enumerate() {
            let variant = enumeration.map_or_else(|| format!("<variant {index}>"), |id| self.variant_name(id, index as u32));
            let locals: Vec<String> = arm.environment.iter().map(|local| IrPrinter::local(scope, *local)).collect();
            let separator = if index == 0 { "" } else { "; " };
            next.extend([PrintPiece::Text(format!("{separator}{variant}({}) => ", locals.join(", "))), PrintPiece::Expression(arm.body)]);
        }
        next.push(PrintPiece::Text(" }".into()));
    }

    /// A loop body: `head { s0; s1 }`, the statements written in order.
    pub(super) fn statements(next: &mut Vec<PrintPiece>, head: &str, statements: &[StatementId]) {
        next.push(PrintPiece::Text(if head.is_empty() { "{ ".to_string() } else { format!("{head} {{ ") }));
        for (i, &s) in statements.iter().enumerate() {
            if i > 0 {
                next.push(PrintPiece::Text("; ".into()));
            }
            next.push(PrintPiece::Statement(s));
        }
        next.push(PrintPiece::Text(" }".into()));
    }

    /// Pushes the pieces of expression `id` onto the walk; one arm per `Expression` form.
    pub(super) fn expression(&mut self, scope: PrintScope<'_>, id: ExpressionId, next: &mut Vec<PrintPiece>) {
        let Some(data) = self.ir.expressions.get(id.index()) else {
            next.push(PrintPiece::Text(format!("<bad expr {}>", id.0)));
            return;
        };
        if self.on_stack.contains(&id) {
            next.push(PrintPiece::Text(format!("<cycle {}>", self.reference(id))));
            return;
        }
        if !self.printed.insert(id) {
            next.push(PrintPiece::Text(self.reference(id)));
            return;
        }
        let number = self.numbers.len();
        self.numbers.insert(id, number);
        self.on_stack.insert(id);
        let text = |t: String| PrintPiece::Text(t);
        // The structural form writes a type its form does not imply.
        let note = self.structural && self.implied(scope, data).as_ref() != Some(&data.value_type);
        if note {
            next.push(text("(".into()));
        }
        match &data.kind {
            Expression::Real(r) => next.push(text(IrPrinter::real(*r))),
            Expression::Bool(b) => next.push(text(b.to_string())),
            Expression::Unit => next.push(text("()".into())),
            Expression::Local(i) => next.push(text(IrPrinter::local(scope, *i))),
            Expression::Param(i) => {
                next.push(text(scope.params.get(*i as usize).map_or(format!("<bad param {i}>"), |p| IrPrinter::name(&p.name))))
            }
            Expression::Unary { operator: op, expression } => {
                let sym = if *op == UnaryOp::Neg { "(-" } else { "(!" };
                next.extend([text(sym.into()), PrintPiece::Expression(*expression), text(")".into())]);
            }
            Expression::Binary { operator: op, left: lhs, right: rhs } => next.extend([
                text("(".into()),
                PrintPiece::Expression(*lhs),
                text(format!(" {} ", IrPrinter::binary_op(*op))),
                PrintPiece::Expression(*rhs),
                text(")".into()),
            ]),
            Expression::If { condition: cond, then, otherwise } => next.extend([
                text("if ".into()),
                PrintPiece::Expression(*cond),
                text(" ".into()),
                PrintPiece::Arm(*then),
                text(" else ".into()),
                PrintPiece::Arm(*otherwise),
            ]),
            Expression::Block { statements, value } => {
                next.push(text("{ ".into()));
                for (i, &s) in statements.iter().enumerate() {
                    if i > 0 {
                        next.push(text("; ".into()));
                    }
                    next.push(PrintPiece::Statement(s));
                }
                if let Some(v) = value {
                    if !statements.is_empty() {
                        next.push(text("; ".into()));
                    }
                    next.push(PrintPiece::Expression(*v));
                }
                next.push(text(" }".into()));
            }
            Expression::Call { function, arguments: args } => {
                let name = self.ir.functions.get(function.index()).map_or("<bad function>".to_string(), |f| IrPrinter::name(&f.name));
                next.push(text(format!("{name}(")));
                IrPrinter::list(next, args);
                next.push(text(")".into()));
            }
            Expression::Tuple(parts) => {
                next.push(text("(".into()));
                IrPrinter::list(next, parts);
                next.push(text(if parts.len() == 1 { ",)" } else { ")" }.into()));
            }
            Expression::Array(parts) => {
                next.push(text("[".into()));
                IrPrinter::list(next, parts);
                next.push(text("]".into()));
            }
            Expression::ArrayRepeat { element, count } => next.extend([text("[".into()), PrintPiece::Expression(*element), text(format!("; {count}]"))]),
            Expression::StructOf { value_type, fields } => {
                next.push(text(format!("{}(", self.type_name(*value_type))));
                IrPrinter::list(next, fields);
                next.push(text(")".into()));
            }
            Expression::VariantOf { value_type, variant, fields } => {
                next.push(text(format!("{}(", self.variant_name(*value_type, *variant))));
                IrPrinter::list(next, fields);
                next.push(text(")".into()));
            }
            Expression::Field { expression, index } => next.extend([PrintPiece::Expression(*expression), text(format!(".{index}"))]),
            Expression::Index { expression, index } => next.extend([PrintPiece::Expression(*expression), text("[".into()), PrintPiece::Expression(*index), text("]".into())]),
            Expression::Length(expression) => next.extend([PrintPiece::Expression(*expression), text(".len()".into())]),
            Expression::IsVariant { expression, variant } => {
                let value_type = self.ir.expressions.get(expression.index()).map(|e| &e.value_type);
                let name = match value_type {
                    Some(ValueType::Enum(id)) => self.variant_name(*id, *variant),
                    _ => format!("<variant {variant}>"),
                };
                next.extend([text("matches!(".into()), PrintPiece::Expression(*expression), text(format!(", {name})"))]);
            }
            Expression::VariantField { expression, variant, field } => next.extend([PrintPiece::Expression(*expression), text(format!(" as variant {variant} .{field}"))]),
            Expression::Dispatch { value, arms } => self.dispatch_pieces(scope, next, *value, arms),
            Expression::Default(value_type) => next.push(text(format!("{value_type}::default()"))),
            Expression::Table { abscissa: x, table, control } | Expression::TableSlope { abscissa: x, table, control } | Expression::TableDerivative { abscissa: x, table, control, .. } => {
                let name = match data.kind {
                    Expression::TableSlope { .. } => "table_slope".to_string(),
                    Expression::TableDerivative { order, .. } => format!("table_derivative{order}"),
                    _ => "table".to_string(),
                };
                next.extend([text(format!("{name}(")), PrintPiece::Expression(*x), text(format!(", \"{}\", {})", control.text(), IrPrinter::samples(table)))]);
            }
            Expression::Math { function: f, arguments: args } => {
                next.push(text(format!("{}(", IrPrinter::math_name(*f))));
                IrPrinter::list(next, args);
                next.push(text(")".into()));
            }
            Expression::Closure { params, body } => {
                let names: Vec<String> = params.iter().map(|p| IrPrinter::local(scope, *p)).collect();
                next.extend([text(format!("|{}| ", names.join(", "))), PrintPiece::Expression(*body)]);
            }
            Expression::Probe { plus, minus } => {
                next.push(text(format!("probe({}, {})", IrPrinter::terminal(scope, *plus), IrPrinter::terminal(scope, *minus))))
            }
            Expression::Environment(ValueEnvironment::Analysis(kind)) => next.push(text(format!("analysis({kind:?})"))),
            Expression::Environment(environment) => next.push(text(format!("{}()", IrPrinter::environment_name(*environment)))),
            Expression::Limit { site, unlimited: x, limiter: f, seed } => {
                next.extend([text(format!("limit L{site} (")), PrintPiece::Expression(*x), text(", ".into()), PrintPiece::Expression(*f)]);
                if let Some(s) = seed {
                    next.extend([text(", seed ".into()), PrintPiece::Expression(*s)]);
                }
                next.push(text(")".into()));
            }
            Expression::Stimulus { site, magnitude: mag, phase } => {
                next.extend([text(format!("ac_stim S{site} (")), PrintPiece::Expression(*mag)]);
                if let Some(p) = phase {
                    next.extend([text(", phase ".into()), PrintPiece::Expression(*p)]);
                }
                next.push(text(")".into()));
            }
            // An integer literal carries its type as a suffix: `5u9`, `-3i16`.
            Expression::Integer(v) => {
                let suffix = if data.value_type.is_integer() { data.value_type.to_string() } else { String::new() };
                next.push(text(format!("{v}{suffix}")));
            }
            Expression::FloatBits(bits) => next.push(text(IrPrinter::float_bits_text(&data.value_type, *bits))),
            Expression::Wide(id) => next.push(text(self.wide_text(*id))),
            Expression::Cast { expression, to } => next.extend([text("(".into()), PrintPiece::Expression(*expression), text(format!(" as {to})"))]),
            Expression::Method { method, receiver, arguments: args } => {
                next.extend([PrintPiece::Expression(*receiver), text(format!(".{}(", IrPrinter::method_name(*method)))]);
                IrPrinter::list(next, args);
                next.push(text(")".into()));
            }
            Expression::Carrier(i) => next.push(text(IrPrinter::carrier(scope, *i))),
            Expression::Flow { branch } => next.push(text(format!("flow(b{branch})"))),
            Expression::Previous(i) => next.push(text(format!("{}.prev()", IrPrinter::carrier(scope, *i)))),
            Expression::Others(i) => next.push(text(format!("{}.others()", IrPrinter::carrier(scope, *i)))),
            Expression::Resolve { by_count, drives, except } => {
                let functions: Vec<String> = by_count.iter().map(|f| self.ir.functions.get(f.index()).map_or("<bad function>".to_string(), |f| IrPrinter::name(&f.name))).collect();
                let drives: Vec<String> = drives.iter().map(|c| IrPrinter::carrier(scope, *c)).collect();
                let except = except.map_or(String::new(), |k| format!(" except {k}"));
                next.push(text(format!("resolve [{}] of ({}){except}", functions.join(", "), drives.join(", "))));
            }
            Expression::CarrierElement { carrier, index } => {
                next.extend([text(format!("{}[", IrPrinter::carrier(scope, *carrier))), PrintPiece::Expression(*index), text("]".into())])
            }
            Expression::ElementPrevious { carrier, index } => {
                next.extend([text(format!("{}[", IrPrinter::carrier(scope, *carrier))), PrintPiece::Expression(*index), text("].prev()".into())])
            }
            Expression::ElementChanged { carrier, index } => {
                next.extend([text(format!("{}[", IrPrinter::carrier(scope, *carrier))), PrintPiece::Expression(*index), text("].changed()".into())])
            }
            Expression::Derivative(k) => next.push(text(format!("rate(D{k})"))),
            Expression::Delay(k) => next.push(text(format!("delay{k}.value"))),
            Expression::Convolution(k) => next.push(text(format!("convolution{k}.value"))),
            Expression::LastAccepted(k) => next.push(text(format!("last_accepted{k}.value"))),
            Expression::Noise(k) => next.push(text(format!("noise{k}.value"))),
            Expression::SessionParameter { parameter, part } => {
                let name = scope.session_parameters.get(*parameter as usize).map_or(format!("<bad session parameter {parameter}>"), |p| format!("{:?}", p.name));
                next.push(text(format!("simparam({name}).{}", IrPrinter::presence(*part))));
            }
            Expression::ParamPrevious(i) => next.push(text(format!("{}.prev()", scope.params.get(*i as usize).map_or(format!("<bad param {i}>"), |p| IrPrinter::name(&p.name))))),
            Expression::Fired(e) => next.push(text(format!("fired(E{e})"))),
            Expression::Same { first: a, second: b } => next.extend([text("same(".into()), PrintPiece::Expression(*a), text(", ".into()), PrintPiece::Expression(*b), text(")".into())]),
            Expression::LevelCast { expression, to, tags, part } => {
                let tags = tags.as_ref().map(|t| format!(" in {t:?}")).unwrap_or_default();
                next.extend([text(format!("cast::<{to}{tags}>(")), PrintPiece::Expression(*expression), text(format!(").{}", IrPrinter::presence(*part)))]);
            }
            Expression::Loop { body } => IrPrinter::statements(next, "loop", body),
            Expression::While { condition: cond, body } => {
                next.extend([text("while ".into()), PrintPiece::Expression(*cond), text(" ".into())]);
                IrPrinter::statements(next, "", body);
            }
            Expression::ForRange { local, low, high, inclusive, reverse, body } => {
                let range = if *inclusive { "..=" } else { ".." };
                let (open, close) = if *reverse { ("(", ").rev()") } else { ("", "") };
                next.extend([text(format!("for {} in {open}", IrPrinter::local(scope, *local))), PrintPiece::Expression(*low), text(range.into()), PrintPiece::Expression(*high), text(format!("{close} "))]);
                IrPrinter::statements(next, "", body);
            }
            Expression::Break(value) => {
                next.push(text("break".into()));
                if let Some(value) = value {
                    next.extend([text(" ".into()), PrintPiece::Expression(*value)]);
                }
            }
            Expression::Continue => next.push(text("continue".into())),
            Expression::Panic { message, shown } => {
                next.extend([text("panic(".into()), PrintPiece::Expression(*message)]);
                if let Some(shown) = shown {
                    next.extend([text(", ".into()), PrintPiece::Expression(*shown)]);
                }
                next.push(text(")".into()));
            }
            Expression::Return(value) => {
                next.push(text("return".into()));
                if let Some(value) = value {
                    next.extend([text(" ".into()), PrintPiece::Expression(*value)]);
                }
            }
            Expression::FunctionRef(function) => next.push(text(self.ir.functions.get(function.index()).map_or("<bad function>".to_string(), |f| IrPrinter::name(&f.name)))),
            Expression::CallValue { callee, arguments: args } => {
                next.extend([PrintPiece::Expression(*callee), text("(".into())]);
                IrPrinter::list(next, args);
                next.push(text(")".into()));
            }
            Expression::Ddx { value, variable } => next.extend([text("ddx(".into()), PrintPiece::Expression(*value), text(format!(", {})", IrPrinter::variable(scope, *variable)))]),
            Expression::Unwrap { expression, variant, field, message } => {
                next.extend([text("unwrap(".into()), PrintPiece::Expression(*expression), text(format!(" as variant {variant} .{field}, {message:?})"))]);
            }
        }
        if note {
            next.push(text(format!(" : {})", data.value_type)));
        }
        next.push(PrintPiece::Exit(id));
    }

    /// How a later use of `id` prints: its arena id in the full text, its number in this
    /// statement in the structural form.
    pub(super) fn reference(&self, id: ExpressionId) -> String {
        match self.numbers.get(&id) {
            Some(k) if self.structural => format!("^{k}"),
            _ => format!("e{}", id.0),
        }
    }

    /// The type of a block with `value`: the value's recorded type, `()` without one.
    pub(super) fn block_type(ir: &Ir, value: &Option<ExpressionId>) -> ValueType {
        match value {
            Some(v) => ir.expressions.get(v.index()).map_or(ValueType::Unit, |e| e.value_type.clone()),
            None => ValueType::Unit,
        }
    }

    /// The type an expression's form implies, given the recorded types of its operands; `None`
    /// when an id it needs is out of range or the operands fit no rule. An operand outside `f64`
    /// and `bool`, or an operator M1 does not have, selects the digital rules of `Typing`.
    pub(super) fn implied(&self, scope: PrintScope<'_>, data: &ExpressionData) -> Option<ValueType> {
        let ir = self.ir;
        let value_type = |id: &ExpressionId| ir.expressions.get(id.index()).map(|e| e.value_type.clone());
        match &data.kind {
            Expression::Integer(_) => data.value_type.is_integer().then(|| data.value_type.clone()),
            Expression::FloatBits(_) => data.value_type.is_other_float().then(|| data.value_type.clone()),
            Expression::Wide(_) => data.value_type.is_wide_integer().then(|| data.value_type.clone()),
            Expression::Cast { expression, to } => Typing::cast(&value_type(expression)?, to),
            Expression::Method { method, receiver, arguments: args } => {
                let args: Option<Vec<ValueType>> = args.iter().map(value_type).collect();
                let args = args?;
                Typing::method(*method, &value_type(receiver)?, &args.iter().collect::<Vec<_>>())
            }
            Expression::Same { first: a, second: b } => Typing::same(&value_type(a)?, &value_type(b)?),
            Expression::LevelCast { expression, to, part, .. } => Typing::level_cast(&value_type(expression)?, to, *part, &ir.types),
            Expression::Carrier(i) | Expression::Previous(i) => scope.carriers.get(*i as usize).map(|c| Typing::read_of_carrier(c)),
            Expression::Others(i) => scope.carriers.get(*i as usize).map(|c| Typing::read_of(&c.value_type)),
            Expression::Resolve { by_count, .. } => by_count.first().and_then(|f| ir.functions.get(f.index())).map(|f| f.return_type.clone()),
            Expression::CarrierElement { carrier, .. } | Expression::ElementPrevious { carrier, .. } => {
                scope.carriers.get(*carrier as usize).map(|c| Typing::read_of(&c.value_type))
            }
            Expression::ElementChanged { .. } => Some(ValueType::Bool),
            Expression::Unary { operator: op, expression } if value_type(expression).is_some_and(|t| Typing::digital(&t)) => Typing::unary(*op, &value_type(expression)?),
            Expression::Binary { operator: op, left: lhs, right: rhs }
                if Typing::digital_op(*op) || [lhs, rhs].iter().any(|e| value_type(e).is_some_and(|t| Typing::digital(&t))) =>
            {
                Typing::binary(*op, &value_type(lhs)?, &value_type(rhs)?)
            }
            kind => self.implied_core(scope, kind),
        }
    }

    /// The M1 rule of `implied`, unchanged: every M1 golden print keeps its bytes.
    pub(super) fn implied_core(&self, scope: PrintScope<'_>, kind: &Expression) -> Option<ValueType> {
        let ir = self.ir;
        let value_type = |id: &ExpressionId| ir.expressions.get(id.index()).map(|e| e.value_type.clone());
        match kind {
            Expression::Environment(ValueEnvironment::Static | ValueEnvironment::Analysis(_) | ValueEnvironment::TemperatureGiven) | Expression::Fired(_) => Some(ValueType::Bool),
            Expression::Real(_) | Expression::Math { .. } | Expression::Table { .. } | Expression::TableSlope { .. } | Expression::TableDerivative { .. } | Expression::Probe { .. } | Expression::Environment(_) | Expression::Limit { .. } | Expression::Stimulus { .. } | Expression::Flow { .. } | Expression::Derivative(_) | Expression::Delay(_) | Expression::Convolution(_) | Expression::LastAccepted(_) | Expression::Noise(_) => {
                Some(ValueType::F64)
            }
            Expression::SessionParameter { part: PresencePart::Present, .. } => Some(ValueType::Bool),
            Expression::SessionParameter { part: PresencePart::Value, .. } => Some(ValueType::F64),
            Expression::Bool(_) => Some(ValueType::Bool),
            Expression::Unit => Some(ValueType::Unit),
            Expression::Local(i) => scope.locals.get(*i as usize).map(|l| l.value_type.clone()),
            Expression::Param(i) | Expression::ParamPrevious(i) => scope.params.get(*i as usize).map(|p| p.value_type.clone()),
            Expression::Unary { operator: UnaryOp::Neg, .. } => Some(ValueType::F64),
            Expression::Unary { operator: UnaryOp::Not, .. } => Some(ValueType::Bool),
            Expression::Binary { operator: BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div, .. } => Some(ValueType::F64),
            Expression::Binary { .. } => Some(ValueType::Bool),
            Expression::If { then, .. } => value_type(then),
            Expression::Block { value, .. } => Some(IrPrinter::block_type(ir, value)),
            Expression::Call { function, .. } => ir.functions.get(function.index()).map(|f| f.return_type.clone()),
            Expression::Dispatch { .. } => None,
            Expression::Closure { params, body } => {
                let params: Option<Vec<ValueType>> = params.iter().map(|p| scope.locals.get(*p as usize).map(|l| l.value_type.clone())).collect();
                Some(ValueType::Fn(params?, Box::new(value_type(body)?)))
            }
            Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) | Expression::Cast { .. } | Expression::Method { .. } => None,
            Expression::Carrier(_) | Expression::Previous(_) | Expression::Others(_) | Expression::Resolve { .. } | Expression::CarrierElement { .. } | Expression::ElementPrevious { .. } | Expression::ElementChanged { .. } => None,
            Expression::Same { .. } | Expression::LevelCast { .. } => None,
            Expression::While { .. } | Expression::ForRange { .. } => Some(ValueType::Unit),
            // A diverging form fits any type, and a loop is typed by its breaks: both write theirs.
            Expression::Loop { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) | Expression::Panic { .. } => None,
            Expression::FunctionRef(function) => ir.functions.get(function.index()).map(|f| ValueType::Fn(f.params.iter().map(|p| p.value_type.clone()).collect(), Box::new(f.return_type.clone()))),
            Expression::CallValue { callee, .. } => match value_type(callee)? {
                ValueType::Fn(_, return_type) => Some(*return_type),
                _ => None,
            },
            // The aggregate forms are typed by their arena entry: the structural form writes the type.
            Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::Index { .. } => None,
            Expression::Length(_) => Some(ValueType::UnsignedInteger(64)),
            Expression::IsVariant { .. } => Some(ValueType::Bool),
            Expression::VariantField { .. } | Expression::Unwrap { .. } | Expression::Ddx { .. } => None,
            Expression::Default(value_type) => Some(value_type.clone()),
        }
    }
}
