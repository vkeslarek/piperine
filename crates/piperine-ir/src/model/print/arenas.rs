//! The `arenas` section: one line per expression and statement, and the id-level references.

use crate::differentiate::Variable;
use crate::ids::{ExpressionId, StatementId};
use crate::model::{
    BinaryOp, BodyData, ChildValue, EmitField, ValueEnvironment, EventSource, Expression, MathFn, PresencePart, ValueMethod, NodeRef, Operator, Projection, QuantityRole, Statement, Terminal, UnaryOp,
};
use crate::real::IrReal;

use super::IrPrinter;

impl<'a> IrPrinter<'a> {
    /// The id-level part of the text: what the tree shows by name or not at all.
    pub(super) fn arenas(&mut self) {
        self.line(0, "arenas");
        self.line(1, &format!("top {}", self.ir.top.0));
        self.bodies_arena();
        self.functions_arena();
        self.instances_arena();
        self.nodes_and_nets_arena();
        self.expressions_arena();
        self.statements_arena();
    }

    /// One `body` line per body, and its `discrete` line when it has drives, events or reactions.
    fn bodies_arena(&mut self) {
        let ir = self.ir;
        for (i, body) in ir.bodies.iter().enumerate() {
            self.body_arena_line(i, body);
            self.discrete_arena_line(i, body);
        }
    }

    /// The `body` line: where checks, live defaults (when the body has one), node natures, branches, children and the analog
    /// block by id.
    fn body_arena_line(&mut self, i: usize, body: &BodyData) {
        let terminal = |t: &Terminal| match t {
            Terminal::Node(i) => i.to_string(),
            Terminal::Ground => "gnd".to_string(),
            Terminal::Own(k) => format!("own{k}"),
        };
            let checks: Vec<String> = body.params.iter().map(|p| p.check.map_or("-".to_string(), |e| format!("e{}", e.0))).collect();
            let live = if body.live_defaults.is_empty() {
                String::new()
            } else {
                let defaults: Vec<String> = body.live_defaults.iter().map(|default| format!("p{}=e{}", default.param, default.expression.0)).collect();
                format!("  live ({})", defaults.join(", "))
            };
            let natures: Vec<String> = body.nodes.iter().map(|n| n.nature.0.to_string()).collect();
            let branches: Vec<String> = body.branches.iter().map(|b| format!("({}, {})", terminal(&b.plus), terminal(&b.minus))).collect();
            let children: Vec<String> = body
                .children
                .iter()
                .enumerate()
                .map(|(ci, c)| {
                    let nodes: Vec<String> = c.nodes.iter().map(terminal).collect();
                    let params: Vec<String> = c.params.iter().map(|(p, _)| p.to_string()).collect();
                    let values: Vec<String> = body
                        .child_params
                        .get(ci)
                        .map_or(&[][..], Vec::as_slice)
                        .iter()
                        .map(|(p, v)| match v {
                            ChildValue::Const(k) => format!("p{p}={k}"),
                            ChildValue::Expression(e) => format!("p{p}=e{}", e.0),
                        })
                        .collect();
                    let values = if values.is_empty() { String::new() } else { format!(" values ({})", values.join(", ")) };
                    let bound = body.child_carriers.get(ci).map_or(&[][..], Vec::as_slice);
                    let carriers = if bound.is_empty() {
                        String::new()
                    } else {
                        let ids: Vec<String> = bound.iter().map(|c| c.map_or("-".to_string(), |c| format!("c{c}"))).collect();
                        format!(" carriers ({})", ids.join(", "))
                    };
                    format!("(body {} nodes ({}) params ({}){values}{carriers})", c.body.0, nodes.join(", "), params.join(", "))
                })
                .collect();
            let analog = body.analog.as_ref().map_or("-".to_string(), |statements| {
                let ids: Vec<String> = statements.iter().map(|s| format!("s{}", s.0)).collect();
                format!("({})", ids.join(", "))
            });
            self.line(
                1,
                &format!(
                    "body {i}: where ({}){live}  natures ({})  branches ({})  children ({})  analog {analog}",
                    checks.join(", "),
                    natures.join(", "),
                    branches.join(", "),
                    children.join(", ")
                ),
            );
    }

    /// The `discrete` line of a body: its drives, events and reactions by id; none for a body with none.
    fn discrete_arena_line(&mut self, i: usize, body: &BodyData) {
            if !(body.drives.is_empty() && body.events.is_empty() && body.reactions.is_empty()) {
                let opt = |e: Option<ExpressionId>| e.map_or("-".to_string(), |a| format!("e{}", a.0));
                let drives: Vec<String> = body.drives.iter().map(|d| format!("(c{} e{} {}{})", d.carrier, d.value.0, opt(d.after), IrPrinter::drive_target_key(d))).collect();
                let events: Vec<String> = body
                    .events
                    .iter()
                    .map(|ev| match &ev.source {
                        EventSource::Changed(c) => format!("(changed c{c} {})", opt(ev.guard)),
                        EventSource::ParamChanged(p) => format!("(param_changed p{p} {})", opt(ev.guard)),
                        EventSource::Cross { expression: e, ttol: None, etol: None } => format!("(cross e{} {})", e.0, opt(ev.guard)),
                        EventSource::Cross { expression: e, ttol, etol } => format!("(cross e{} {} ttol {} etol {})", e.0, opt(ev.guard), opt(*ttol), opt(*etol)),
                        EventSource::At(e) => format!("(at e{} {})", e.0, opt(ev.guard)),
                        EventSource::Settle => format!("(settle {})", opt(ev.guard)),
                        EventSource::ElementChanged { carrier, element } => format!("(element_changed c{carrier} {element} {})", opt(ev.guard)),
                    })
                    .collect();
                let reactions: Vec<String> = body
                    .reactions
                    .iter()
                    .map(|r| {
                        let on: Vec<String> = r.on.iter().map(u32::to_string).collect();
                        let statements: Vec<String> = r.statements.iter().map(|s| format!("s{}", s.0)).collect();
                        format!("(on ({}) ({}))", on.join(", "), statements.join(", "))
                    })
                    .collect();
                self.line(
                    1,
                    &format!("body {i} discrete: drives ({})  events ({})  reactions ({})", drives.join(", "), events.join(", "), reactions.join(", ")),
                );
            }
    }

    /// One `fn` line per function.
    fn functions_arena(&mut self) {
        let ir = self.ir;
        for (i, function) in ir.functions.iter().enumerate() {
            self.line(1, &format!("fn {i}: body e{}", function.body.0));
        }
    }

    /// One `instance` line per instance.
    fn instances_arena(&mut self) {
        let ir = self.ir;
        for (i, instance) in ir.instances.iter().enumerate() {
            let parent = instance.parent.map_or("-".to_string(), |p| p.0.to_string());
            let children: Vec<String> = instance.children.iter().map(|c| c.0.to_string()).collect();
            let nets = if instance.nets.is_empty() {
                String::new()
            } else {
                let ids: Vec<String> = instance.nets.iter().map(|n| n.0.to_string()).collect();
                format!("  nets ({})", ids.join(", "))
            };
            let nodes: Vec<String> = instance
                .nodes
                .iter()
                .map(|n| match n {
                    NodeRef::Node(id) => id.0.to_string(),
                    NodeRef::Ground => "gnd".to_string(),
                })
                .collect();
            self.line(
                1,
                &format!(
                    "instance {i}: name {}  body {}  parent {parent}  children ({})  nodes ({}){nets}",
                    IrPrinter::name(&instance.name),
                    instance.body.0,
                    children.join(", "),
                    nodes.join(", ")
                ),
            );
        }
    }

    /// One `node` line per node and one `net` line per net.
    fn nodes_and_nets_arena(&mut self) {
        let ir = self.ir;
        for (i, node) in ir.nodes.iter().enumerate() {
            self.line(1, &format!("node {i}: nature {}  declared by {}", node.nature.0, node.declared_by.0));
        }
        for (i, net) in ir.nets.iter().enumerate() {
            self.line(1, &format!("net {i}: declared by {}", net.declared_by.0));
        }
    }

    /// One `e` line per expression: its type, form by ids and origin.
    fn expressions_arena(&mut self) {
        let ir = self.ir;
        for (i, data) in ir.expressions.iter().enumerate() {
            self.line(1, &format!("e{i}: {} = {}  @{}", data.value_type, IrPrinter::form(&data.kind), data.origin));
        }
    }

    /// One `s` line per statement.
    fn statements_arena(&mut self) {
        let ir = self.ir;
        for (i, statement) in ir.statements.iter().enumerate() {
            self.line(1, &format!("s{i}: {}", IrPrinter::statement_form(statement)));
        }
    }

    /// An expression's form with its operands as ids.
    pub(super) fn form(kind: &Expression) -> String {
        let e = |id: &ExpressionId| format!("e{}", id.0);
        let opt = |id: &Option<ExpressionId>| id.as_ref().map_or("-".to_string(), e);
        let ids = |list: &[ExpressionId]| list.iter().map(e).collect::<Vec<_>>().join(", ");
        let terminal = |t: &Terminal| match t {
            Terminal::Node(i) => format!("n{i}"),
            Terminal::Ground => "gnd".to_string(),
            Terminal::Own(k) => format!("own{k}"),
        };
        match kind {
            Expression::Real(r) => format!("real {}", IrPrinter::real(*r)),
            Expression::Bool(b) => format!("bool {b}"),
            Expression::Unit => "unit".to_string(),
            Expression::Local(i) => format!("local {i}"),
            Expression::Param(i) => format!("param {i}"),
            Expression::Unary { operator: op, expression } => format!("{} {}", if *op == UnaryOp::Neg { "neg" } else { "not" }, e(expression)),
            Expression::Binary { operator: op, left: lhs, right: rhs } => format!("{} {} {}", IrPrinter::binary_name(*op), e(lhs), e(rhs)),
            Expression::If { condition: cond, then, otherwise } => format!("if {} {} {}", e(cond), e(then), e(otherwise)),
            Expression::Block { statements, value } => {
                let statements: Vec<String> = statements.iter().map(|s| format!("s{}", s.0)).collect();
                format!("block ({}) {}", statements.join(", "), opt(value))
            }
            Expression::Call { function, arguments: args } => format!("call fn {} ({})", function.0, ids(args)),
            Expression::Math { function: f, arguments: args } => format!("{} ({})", IrPrinter::math_name(*f), ids(args)),
            Expression::Table { abscissa: x, table, control } => format!("table {} \"{}\" {}", e(x), control.text(), IrPrinter::samples(table)),
            Expression::TableDerivative { abscissa: x, order, table, control } => format!("table_derivative {order} {} \"{}\" {}", e(x), control.text(), IrPrinter::samples(table)),
            Expression::TableSlope { abscissa: x, table, control } => format!("table_slope {} \"{}\" {}", e(x), control.text(), IrPrinter::samples(table)),
            Expression::Closure { params, body } => {
                let params: Vec<String> = params.iter().map(u32::to_string).collect();
                format!("closure ({}) {}", params.join(", "), e(body))
            }
            Expression::Dispatch { value, arms } => {
                let arms: Vec<String> = arms.iter().map(|arm| format!("({}) {}", arm.environment.iter().map(u32::to_string).collect::<Vec<_>>().join(", "), e(&arm.body))).collect();
                format!("dispatch {} [{}]", e(value), arms.join("; "))
            }
            Expression::Probe { plus, minus } => format!("probe {} {}", terminal(plus), terminal(minus)),
            Expression::Environment(ValueEnvironment::Analysis(kind)) => format!("env analysis {kind:?}"),
            Expression::Environment(environment) => format!("env {}", IrPrinter::environment_name(*environment)),
            Expression::Limit { site, unlimited: x, limiter: f, seed } => format!("limit L{site} {} {} {}", e(x), e(f), opt(seed)),
            Expression::Stimulus { site, magnitude: mag, phase } => format!("ac_stim S{site} {} {}", e(mag), opt(phase)),
            Expression::Integer(v) => format!("int {v}"),
            Expression::FloatBits(bits) => format!("bits 0x{bits:x}"),
            Expression::Wide(id) => format!("wide {}", id.0),
            Expression::Cast { expression, to } => format!("cast {} to {to}", e(expression)),
            Expression::Method { method, receiver, arguments: args } => format!("{} {} ({})", IrPrinter::method_name(*method), e(receiver), ids(args)),
            Expression::Carrier(i) => format!("carrier {i}"),
            Expression::Flow { branch } => format!("flow b{branch}"),
            Expression::Previous(i) => format!("previous {i}"),
            Expression::Others(i) => format!("others {i}"),
            Expression::Resolve { by_count, drives, except } => {
                let functions: Vec<String> = by_count.iter().map(|f| f.0.to_string()).collect();
                format!("resolve fns [{}] drives {drives:?} except {except:?}", functions.join(" "))
            }
            Expression::CarrierElement { carrier, index } => format!("carrier_element {carrier} {}", e(index)),
            Expression::ElementPrevious { carrier, index } => format!("element_previous {carrier} {}", e(index)),
            Expression::ElementChanged { carrier, index } => format!("element_changed {carrier} {}", e(index)),
            Expression::Derivative(k) => format!("derivative D{k}"),
            Expression::Delay(k) => format!("delay {k}"),
            Expression::Convolution(k) => format!("convolution {k}"),
            Expression::LastAccepted(k) => format!("last_accepted {k}"),
            Expression::Noise(k) => format!("noise {k}"),
            Expression::SessionParameter { parameter, part } => format!("simparam {parameter} {}", IrPrinter::presence(*part)),
            Expression::ParamPrevious(i) => format!("param_previous {i}"),
            Expression::Fired(i) => format!("fired {i}"),
            Expression::Same { first: a, second: b } => format!("same {} {}", e(a), e(b)),
            Expression::LevelCast { expression, to, tags, part } => match tags {
                Some(tags) => format!("level_cast {} to {to} tags {tags:?} {}", e(expression), IrPrinter::presence(*part)),
                None => format!("level_cast {} to {to} {}", e(expression), IrPrinter::presence(*part)),
            },
            Expression::Ddx { value, variable } => match variable {
                Variable::Potential { plus, minus } => format!("ddx {} probe {} {}", e(value), terminal(plus), terminal(minus)),
                Variable::Flow { branch } => format!("ddx {} flow b{branch}", e(value)),
            },
            Expression::Unwrap { expression, variant, field, message } => format!("unwrap {} v{variant} .{field} {message:?}", e(expression)),
            Expression::Loop { body } => format!("loop ({})", IrPrinter::statement_ids(body)),
            Expression::While { condition: cond, body } => format!("while {} ({})", e(cond), IrPrinter::statement_ids(body)),
            Expression::ForRange { local, low, high, inclusive, reverse, body } => {
                let flags = format!("{}{}", if *inclusive { " inclusive" } else { "" }, if *reverse { " reverse" } else { "" });
                format!("for local {local} {} {}{flags} ({})", e(low), e(high), IrPrinter::statement_ids(body))
            }
            Expression::Break(value) => format!("break {}", opt(value)),
            Expression::Continue => "continue".to_string(),
            Expression::Panic { message, shown } => format!("panic {}{}", e(message), shown.as_ref().map_or_else(String::new, |shown| format!(" {}", e(shown)))),
            Expression::Return(value) => format!("return {}", opt(value)),
            Expression::FunctionRef(function) => format!("function_ref fn {}", function.0),
            Expression::CallValue { callee, arguments: args } => format!("call_value {} ({})", e(callee), ids(args)),
            Expression::Tuple(parts) => format!("tuple ({})", ids(parts)),
            Expression::Array(parts) => format!("array ({})", ids(parts)),
            Expression::ArrayRepeat { element, count } => format!("array_repeat {} x{count}", e(element)),
            Expression::StructOf { value_type, fields } => format!("struct_of t{} ({})", value_type.0, ids(fields)),
            Expression::VariantOf { value_type, variant, fields } => format!("variant_of t{} v{variant} ({})", value_type.0, ids(fields)),
            Expression::Field { expression, index } => format!("field {} .{index}", e(expression)),
            Expression::Index { expression, index } => format!("index {} {}", e(expression), e(index)),
            Expression::Length(expression) => format!("length {}", e(expression)),
            Expression::IsVariant { expression, variant } => format!("is_variant {} v{variant}", e(expression)),
            Expression::VariantField { expression, variant, field } => format!("variant_field {} v{variant} .{field}", e(expression)),
            Expression::Default(value_type) => format!("default {value_type}"),
        }
    }

    /// The read a form whose value may be absent makes: `present` or `value`.
    pub(super) fn presence(part: PresencePart) -> &'static str {
        match part {
            PresencePart::Present => "present",
            PresencePart::Value => "value",
        }
    }

    /// Statement ids as `s0, s1`.
    pub(super) fn statement_ids(statements: &[StatementId]) -> String {
        statements.iter().map(|s| format!("s{}", s.0)).collect::<Vec<_>>().join(", ")
    }

    /// A statement's form with its operands as ids.
    pub(super) fn statement_form(statement: &Statement) -> String {
        match statement {
            Statement::Let { local, initial_value } => format!("let {local} e{}", initial_value.0),
            Statement::Expression(e) => format!("expr e{}", e.0),
            Statement::Assign { place, operator: op, value } => {
                let fields: String = place
                    .path
                    .iter()
                    .map(|step| match step {
                        Projection::Field(k) => format!(".{k}"),
                        Projection::Index(index) => format!("[e{}]", index.0),
                    })
                    .collect();
                let op = op.map_or("-".to_string(), |op| IrPrinter::binary_name(op).to_string());
                format!("assign {}{fields} {op} e{}", place.local, value.0)
            }
            Statement::BoundStep { site, value, when } => match when {
                Some(when) => format!("bound_step B{site} e{} when e{}", value.0, when.0),
                None => format!("bound_step B{site} e{}", value.0),
            },
            Statement::Contribute { branch, quantity, addends } => {
                let q = if *quantity == QuantityRole::Flow { "flow" } else { "potential" };
                let parts: Vec<String> = addends
                    .iter()
                    .map(|a| {
                        let op = if a.operator == Operator::Direct { "direct" } else { "ddt" };
                        let neg = if a.negated { "neg " } else { "" };
                        format!("{neg}{op} e{}", a.value.0)
                    })
                    .collect();
                format!("contribute b{branch} {q} ({})", parts.join(", "))
            }
            Statement::Commit { carrier, value, after, target } => {
                let target = target.as_ref().map_or(String::new(), |t| format!(" {}", IrPrinter::target_key(t)));
                format!("commit c{carrier} e{} {}{target}", value.0, after.map_or("-".to_string(), |a| format!("e{}", a.0)))
            }
            Statement::Trace { site, fields } => {
                let parts: Vec<String> = fields
                    .iter()
                    .map(|f| match f {
                        EmitField::Value { field, value } => format!("f{field} e{}", value.0),
                        EmitField::Text { name, text } => format!("{} {text:?}", IrPrinter::name(name)),
                    })
                    .collect();
                format!("trace t{site} ({})", parts.join(", "))
            }
            Statement::Emit { stream, fields } => {
                let parts: Vec<String> = fields
                    .iter()
                    .map(|f| match f {
                        EmitField::Value { field, value } => format!("f{field} e{}", value.0),
                        EmitField::Text { name, text } => format!("{} {text:?}", IrPrinter::name(name)),
                    })
                    .collect();
                format!("emit s{stream} ({})", parts.join(", "))
            }
        }
    }

    /// The operator symbol of a binary operator.
    pub(super) fn binary_op(op: BinaryOp) -> &'static str {
        match op {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::LessThan => "<",
            BinaryOp::LessEqual => "<=",
            BinaryOp::GreaterThan => ">",
            BinaryOp::GreaterEqual => ">=",
            BinaryOp::Eq => "==",
            BinaryOp::Ne => "!=",
            BinaryOp::And => "&&",
            BinaryOp::Or => "||",
            BinaryOp::Rem => "%",
            BinaryOp::BitAnd => "&",
            BinaryOp::BitOr => "|",
            BinaryOp::BitXor => "^",
            BinaryOp::Shl => "<<",
            BinaryOp::Shr => ">>",
        }
    }

    /// The name of a binary operator in the arena form.
    pub(super) fn binary_name(op: BinaryOp) -> &'static str {
        match op {
            BinaryOp::Add => "add",
            BinaryOp::Sub => "sub",
            BinaryOp::Mul => "mul",
            BinaryOp::Div => "div",
            BinaryOp::LessThan => "lt",
            BinaryOp::LessEqual => "le",
            BinaryOp::GreaterThan => "gt",
            BinaryOp::GreaterEqual => "ge",
            BinaryOp::Eq => "eq",
            BinaryOp::Ne => "ne",
            BinaryOp::And => "and",
            BinaryOp::Or => "or",
            BinaryOp::Rem => "rem",
            BinaryOp::BitAnd => "bitand",
            BinaryOp::BitOr => "bitor",
            BinaryOp::BitXor => "bitxor",
            BinaryOp::Shl => "shl",
            BinaryOp::Shr => "shr",
        }
    }

    /// The name of a method in the arena form.
    pub(super) fn method_name(method: ValueMethod) -> &'static str {
        method.name()
    }

    /// The samples of a table model as `[(a, v), ..]`, each number as `real` writes it.
    pub(super) fn samples(table: &[(IrReal, IrReal)]) -> String {
        let pairs: Vec<String> = table.iter().map(|(abscissa, value)| format!("({}, {})", IrPrinter::real(*abscissa), IrPrinter::real(*value))).collect();
        format!("[{}]", pairs.join(", "))
    }

    /// The name of a math function.
    pub(super) fn math_name(f: MathFn) -> &'static str {
        match f {
            MathFn::Exp => "exp",
            MathFn::Ln => "ln",
            MathFn::Sqrt => "sqrt",
            MathFn::Abs => "abs",
        }
    }

    /// The name of an environment query.
    pub(super) fn environment_name(environment: ValueEnvironment) -> &'static str {
        match environment {
            ValueEnvironment::Temperature => "temperature",
            ValueEnvironment::Gmin => "gmin",
            ValueEnvironment::SourceScale => "source_scale",
            ValueEnvironment::Time => "time",
            ValueEnvironment::Static => "static",
            ValueEnvironment::Frequency => "freq",
            ValueEnvironment::Analysis(_) => "analysis",
            ValueEnvironment::TemperatureGiven => "temperature_given",
        }
    }
}
