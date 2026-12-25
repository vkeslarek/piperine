//! `ExpressionPrinter`: the value forms of the IR as Rust expressions, and an IR function as a
//! Rust `fn` generic over `RuntimeReal`. A block's statements print through the owner's
//! `StatementPrinter` (`print/statement.rs`), and a record write (a trace, an `emit`, a commit)
//! through its `RecordPrinter` (`print/record.rs`).
//!
//! A real is `R::constant(v)`; arithmetic is Rust's operators on `R`; a comparison of reals
//! compares their values (`a.value() > b.value()`, a literal operand plain), as the
//! duals compare their values; `exp`, `ln`, `sqrt` and `abs` are
//! `RuntimeReal`'s methods. An `if` and a block print over several lines, one statement each. A local
//! prints under its MSL name (`Text::identifier`), as the generated `<name>_<index>_` when another
//! local of its owner shares that name; a parameter the code never reads prints as `_`. An
//! environment read (`temperature()`, `gmin()`, `source_scale()`) is a generated variable of
//! that name (`temperature_`): a function that reads one, itself or through a call, takes it as
//! a trailing parameter, and a call passes it on. A probe, a `limit` or an `ac_stim` site prints only
//! inside an `analog` block, as the variables its `Reads` name; elsewhere it, like a
//! contribution, has no lowering here and is `Error::Unsupported` with its form, path and
//! origin.
//!
//! Phase B forms. An integer is `runtime::UnsignedInteger<N>` or `runtime::Integer<N>`, named by its `runtime::` path in the
//! text. Every value is known, so an `if` is Rust's `if` and a carrier read is the value its pin
//! decoded to; in the digital printers a real is a plain `f64`, in an `analog` block and in an IR
//! function it is `R`.

pub mod aggregate;
pub mod carrier_array;
pub mod control;
pub mod prepared;
pub mod resolve;
pub mod widths;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{ValueAnalysisKind,
    BinaryOp, Body, ValueEnvironment, Expression, ExpressionId, FunctionId, Ir, Local, MathFn, ValueMethod, IrOrigin, BodyParam, StatementId, TypeData,
    PresencePart, Terminal, UnaryOp, ValueType,
};

use piperine_plan::PreparedValues;

use crate::print::digital::commit_checks::FaultText;
use crate::TranspileError;
use crate::print::analog::carriers::CarrierLift;
use crate::print::expression::carrier_array::{CarrierFacts, ElementRead};
use crate::print::expression::widths::NumberTypes;
use crate::print::{ContributionSums, RealLift, RecordPrinter, StatementPrinter, Text, TypeItems};

/// Binding strength of a printed expression: an operand weaker than its place is parenthesized.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Precedence {
    /// An `if`, a block or a closure: parenthesized wherever it is an operand.
    Low,
    Or,
    And,
    Compare,
    BitOr,
    BitXor,
    BitAnd,
    Shift,
    Add,
    Mul,
    Unary,
    Atom,
}

/// A printed expression and how strongly it binds.
pub(crate) struct ExpressionPiece {
    pub(crate) text: String,
    pub(crate) precedence: Precedence,
}

impl ExpressionPiece {
    /// The printed `text`, binding as strongly as `prec`. A text that begins as a Rust statement does (a block, a `match`, an
    /// `if`, a loop) binds as `Low` whatever `prec` says: as the left operand of an operator at the start of a statement or a
    /// block's tail, Rust would read it as a statement and the operator as a leading one (`match m { .. } + 1e-9`), so it is
    /// parenthesized wherever it is an operand.
    pub(crate) fn new(text: String, precedence: Precedence) -> ExpressionPiece {
        let precedence = if ExpressionPiece::is_statement_like(&text) { Precedence::Low } else { precedence };
        ExpressionPiece { text, precedence }
    }

    /// The text, parenthesized when it binds weaker than `at_least`.
    pub(crate) fn at(self, at_least: Precedence) -> String {
        if self.precedence < at_least { format!("({})", self.text) } else { self.text }
    }

    /// The text as what a `match` reads. No statement begins there, so a text that begins as one stands bare (`match match ..`,
    /// `match { .. }`): rustc warns of parentheses around it.
    pub(crate) fn scrutinee(self) -> String {
        if ExpressionPiece::is_statement_like(&self.text) { self.text } else { self.at(Precedence::Atom) }
    }

    /// Whether `text` begins as a Rust statement does: a block, a `match`, an `if` or a loop.
    fn is_statement_like(text: &str) -> bool {
        ["{", "match ", "if ", "loop ", "while ", "for ", "unsafe "].iter().any(|head| text.starts_with(head))
    }
}

/// Prints the value code of one owner: a function, a body's `analog` block, or the code of a
/// drive, an event or a reaction. Its statements print through `statements`, its record writes
/// through `records`.
#[derive(Debug)]
pub struct ExpressionPrinter<'a> {
    pub(crate) ir: &'a Ir,
    /// The owner's IR path, prefixed to an expression's id in an error: `fn pnjlim`.
    pub(crate) path: String,
    /// The printed name of each local of the owner, by index.
    locals: Vec<String>,
    /// The result type of the function being printed; `None` for any other owner. A `return`
    /// lifts its value to it.
    returns: Option<ValueType>,
    /// The function being printed; `None` for any other owner. A call it makes to a function on a
    /// call cycle with it passes a deeper `runtime::ControlDepth`.
    function: Option<FunctionId>,
    /// How many loops' bodies are being printed: a `break` or `continue` is Rust's, outside a loop it is refused.
    loops: Cell<u32>,
    /// The count of `loops` where the condition of a `while` is being printed: an exit there leaves the loop around the `while`, which
    /// Rust lets it name only by its label.
    condition: Cell<Option<u32>>,
    /// How many closures' bodies are being printed: a `return` there is Rust's, which leaves the closure (its own exit).
    closures: Cell<u32>,
    /// The printed name of each param of the owner's body, by index; empty for a function.
    params: Vec<String>,
    /// What the printer knows of each carrier of the owner's body, by index (arrays of carriers); empty for a function.
    pub(crate) facts: Vec<CarrierFacts>,
    /// The owner's origin: where an error with no expression of its own points.
    pub(crate) origin: IrOrigin,
    /// How the analog read forms print; `None` outside an `analog` block.
    analog: Option<ExpressionReads>,
    /// A real is a plain `f64` (the digital printers) rather than `R` (an `analog` block, an IR
    /// function).
    pub(crate) plain: bool,
    /// The names of the reads (params, nodes, carriers, the environment) printed so far: the
    /// variables the code uses, so a function binds no read it leaves alone.
    used: RefCell<BTreeSet<String>>,
    /// The printer of the owner's statements.
    statements: StatementPrinter,
    /// The printer of the owner's record writes: its traces, `emit`s and commits.
    records: RecordPrinter,
    /// The values the code reads from the pin `prepared:values` and the statements it leaves out (`expression/prepared.rs`);
    /// `None` for code that computes what it needs.
    prepared: Option<&'a PreparedValues>,
    /// The carriers whose variable is already a real of the code, by index: those a build with gradients differentiates against.
    differentiated: BTreeSet<u32>,
}

/// The variables an `analog` block's read forms print as: a probe as the difference of its
/// nodes' variables, a `limit` or `ac_stim` site as the variable of its held value, a carrier
/// read as the variable the carrier's pin was decoded into.
#[derive(Clone, Debug, Default)]
pub struct ExpressionReads {
    /// By body node.
    pub nodes: Vec<String>,
    /// By `limit` site.
    pub limits: Vec<String>,
    /// By `ac_stim` site.
    pub stimuli: Vec<String>,
    /// By body carrier.
    pub carriers: Vec<String>,
    /// By body branch: the variable of a potential branch's flow pin (`i(a, b)`, msl-digital A5).
    pub flows: Vec<String>,
    /// By derivative site: the variable of its rate pin (`rate(D<k>)`).
    pub derivatives: Vec<String>,
    /// By delay site: the variable of its output pin (`delay<k>.value`).
    pub delays: Vec<String>,
    /// By convolution site: the variable of its output pin (`convolution<k>.value`).
    pub convolutions: Vec<String>,
    /// By last-accepted site: the variable of its output pin (`last_accepted<k>.value`).
    pub last_accepted: Vec<String>,
    /// By noise source: the variable of its input's `VALUE` (`noise<k>.value`). A body
    /// printed with none reads 0 where a source is read: a reaction or a guard (§14.8.5).
    pub noises: Vec<String>,
    /// By session parameter: the variable of its pin, an `Option<f64>` known when the host gave
    /// the parameter (`simparam`).
    pub session_parameters: Vec<String>,
    /// By body param: the variable its pin's `PREVIOUS` was decoded into (`p.prev()`, §5.3.1).
    pub param_previous: Vec<String>,
    /// By body carrier: the variable its pin's `PREVIOUS` was decoded into (`c.prev()`, A7).
    pub previous: Vec<String>,
    /// By body carrier: the variable its others pin was decoded into (`s.others()`).
    pub others: Vec<String>,
    /// By body carrier: the variable holding whether the drive net its pin reads is present (the `driving` byte, read
    /// by a `resolve` of the carriers it gathers).
    pub driving: Vec<String>,
    /// Whether the code is evaluated at a solution alone (`PlanMode::is_at_solution`): a `limit` prints as its input.
    pub at_solution: bool,
}

/// Which part of the interpolant of a `table_model` a printed piece reads.
#[derive(Clone, Copy)]
enum TablePart {
    /// The value, with the slope as its tangent.
    Value,
    /// The slope, with the second derivative as its tangent.
    Slope,
    /// The derivative of the given order (2 or more), with the next order as its tangent.
    Derivative(u32),
}

impl<'a> ExpressionPrinter<'a> {
    /// The printer of `function`'s code.
    pub fn of_function(ir: &'a Ir, function: FunctionId) -> ExpressionPrinter<'a> {
        let f = ir.function(function);
        let (path, origin) = (format!("fn {}", f.name()), f.origin().clone());
        ExpressionPrinter {
            ir,
            path,
            locals: Self::names(f.locals(), &BTreeSet::new()),
            returns: Some(f.return_type().clone()),
            function: Some(function),
            loops: Cell::new(0),
            condition: Cell::new(None),
            closures: Cell::new(0),
            params: Vec::new(),
            facts: Vec::new(),
            origin,
            analog: None,
            plain: false,
            used: RefCell::new(BTreeSet::new()),
            statements: StatementPrinter::of_locals(f.locals()),
            records: RecordPrinter::of_function(),
            prepared: None,
            differentiated: BTreeSet::new(),
        }
    }

    /// The printer of a type item's field types: a real is `R`, the item's own generic parameter, or
    /// a plain `f64` for the impls written for the item at `f64` (`plain`).
    pub fn of_type(ir: &'a Ir, data: &TypeData, plain: bool) -> ExpressionPrinter<'a> {
        ExpressionPrinter {
            ir,
            path: format!("type {}", data.path),
            locals: Vec::new(),
            returns: None,
            function: None,
            loops: Cell::new(0),
            condition: Cell::new(None),
            closures: Cell::new(0),
            params: Vec::new(),
            facts: Vec::new(),
            origin: data.origin.clone(),
            analog: None,
            plain,
            used: RefCell::new(BTreeSet::new()),
            statements: StatementPrinter::of_locals(&[]),
            records: RecordPrinter::of_function(),
            prepared: None,
            differentiated: BTreeSet::new(),
        }
    }

    /// The printer of the code of the body named `body`, with its locals and params: its
    /// `analog` block, where a real is `R` and there is no `?`.
    pub fn of_body(ir: &'a Ir, body: Body<'a>) -> ExpressionPrinter<'a> {
        let params: Vec<String> = body.params().iter().map(|p: &BodyParam| Text::identifier(&p.name)).collect();
        let (path, origin) = (format!("body {}", body.name()), body.origin().clone());
        let reserved = Self::reserved(&body, &params);
        ExpressionPrinter {
            ir,
            path,
            locals: Self::names(body.locals(), &reserved),
            returns: None,
            function: None,
            loops: Cell::new(0),
            condition: Cell::new(None),
            closures: Cell::new(0),
            params,
            facts: CarrierFacts::of_body(body),
            origin,
            analog: None,
            plain: false,
            used: RefCell::new(BTreeSet::new()),
            statements: StatementPrinter::of_locals(body.locals()),
            records: RecordPrinter::of_body(body),
            prepared: None,
            differentiated: BTreeSet::new(),
        }
    }

    /// The printer of the code of a drive or an event of `body`: its locals are the drives' (`Body::drive_locals`), a real is a
    /// plain `f64`.
    pub fn of_drive(ir: &'a Ir, body: Body<'a>) -> ExpressionPrinter<'a> {
        Self::of_digital(ir, body).with_locals(body, body.drive_locals())
    }

    /// The printer of the plain code of `body`: its locals are the body's, a real is a plain `f64`.
    pub fn of_digital(ir: &'a Ir, body: Body<'a>) -> ExpressionPrinter<'a> {
        ExpressionPrinter { plain: true, ..Self::of_body(ir, body) }
    }

    /// The printer of an expression a placement gives a child's param (`ChildValue::Expression`): over
    /// the params of `body`, plain reals.
    pub fn of_placement(ir: &'a Ir, body: Body<'a>) -> ExpressionPrinter<'a> {
        Self::of_digital(ir, body)
    }

    /// The printer of reaction `k` of `body`: its own locals, plain reals, and commits.
    pub fn of_reaction(ir: &'a Ir, body: Body<'a>, k: usize) -> ExpressionPrinter<'a> {
        let base = Self::of_digital(ir, body);
        let Some(reaction) = body.reactions().get(k) else { return base };
        let params: Vec<String> = body.params().iter().map(|p: &BodyParam| Text::identifier(&p.name)).collect();
        let reserved = Self::reserved(&body, &params);
        ExpressionPrinter {
            path: format!("body {} reaction {k}", body.name()),
            locals: Self::names(&reaction.locals, &reserved),
            origin: reaction.origin.clone(),
            statements: StatementPrinter::of_locals(&reaction.locals),
            records: base.records.committing(),
            ..base
        }
    }

    /// The names a local of `body` must not print as: its params, nodes and carriers.
    fn reserved(body: &Body<'_>, params: &[String]) -> BTreeSet<String> {
        params
            .iter()
            .cloned()
            .chain(body.nodes().iter().map(|n| Text::identifier(&n.name)))
            .chain(body.carriers().iter().map(|c| Text::identifier(&c.name)))
            .collect()
    }

    /// This printer over `locals`, a table of locals of `body`'s own besides the body's (a convolution site's): a
    /// `Local` read indexes it.
    pub fn with_locals(self, body: Body<'a>, locals: &[piperine_ir::Local]) -> ExpressionPrinter<'a> {
        let params: Vec<String> = body.params().iter().map(|p: &BodyParam| Text::identifier(&p.name)).collect();
        let reserved = Self::reserved(&body, &params);
        ExpressionPrinter { locals: Self::names(locals, &reserved), statements: StatementPrinter::of_locals(locals), ..self }
    }

    /// This printer with the analog read forms printing as `reads` names them.
    pub fn with_reads(self, reads: ExpressionReads) -> ExpressionPrinter<'a> {
        ExpressionPrinter { analog: Some(reads), ..self }
    }

    /// This printer with the carriers `differentiated` printing as reals of the code, which no reading lifts to a constant.
    pub(crate) fn with_differentiated(self, differentiated: BTreeSet<u32>) -> ExpressionPrinter<'a> {
        ExpressionPrinter { differentiated, ..self }
    }

    /// Whether the variable of carrier `carrier` is a real of the code.
    pub(crate) fn is_differentiated(&self, carrier: u32) -> bool {
        self.differentiated.contains(&carrier)
    }

    /// This printer with a contribution printing as an addition to the accumulators `sums` names.
    pub fn with_contribution_sums(self, sums: ContributionSums) -> ExpressionPrinter<'a> {
        let statements = self.statements.with_contribution_sums(sums);
        ExpressionPrinter { statements, ..self }
    }

    /// This printer without the contributions and the traces of the code: a function other than `terms` writes none.
    pub(crate) fn without_terms(self) -> ExpressionPrinter<'a> {
        let statements = self.statements.without_terms();
        ExpressionPrinter { statements, ..self }
    }

    /// The printer of the owner's record writes: what the code printed so far commits and whether it finishes.
    pub fn records(&self) -> &RecordPrinter {
        &self.records
    }

    /// Statement `s` of the owner, printed by its `StatementPrinter`; one the code leaves out as the raise of its fault, or as
    /// nothing.
    pub fn statement(&self, s: StatementId) -> Result<String, TranspileError> {
        if let Some(left) = self.omitted_statement(s) {
            return Ok(left);
        }
        self.statements.statement(self, s)
    }

    /// Whether the code printed so far reads the variable `name` (a param, node, carrier or
    /// environment read).
    pub fn uses(&self, name: &str) -> bool {
        self.used.borrow().contains(name)
    }

    /// The Rust type a pin of `ty` is decoded as: `bool`, `f64`, `runtime::UnsignedInteger<N>`, `runtime::Integer<N>`.
    pub fn type_of(&self, ty: &ValueType) -> Result<String, TranspileError> {
        self.rust_type(ty, &self.path)
    }

    /// The Rust type a pin of `ty` is decoded as: a real is the plain `f64` whatever the code's
    /// own real is.
    pub fn pin_type(&self, ty: &ValueType) -> Result<String, TranspileError> {
        match ty {
            ValueType::F64 => Ok("f64".to_string()),
            // a tuple of reals read from a pin holds the plain `f64` as well
            ValueType::Tuple(parts) => {
                let parts = parts.iter().map(|part| self.pin_type(part)).collect::<Result<Vec<_>, TranspileError>>()?;
                Ok(if parts.len() == 1 { format!("({},)", parts[0]) } else { format!("({})", parts.join(", ")) })
            }
            ValueType::Array(element, length) => Ok(format!("[{}; {length}]", self.pin_type(element)?)),
            // a struct or an enum that holds a real is decoded at `f64` too: its `Carried` impl is at `f64` (`print/types.rs`)
            ValueType::Struct(id) | ValueType::Enum(id) => {
                let items = TypeItems::new(self.ir);
                Ok(if items.holds_real(ty) { format!("{}<f64>", items.name(*id)) } else { items.name(*id).to_string() })
            }
            other if other.is_other_float() => Ok(NumberTypes::spelled(other)),
            other => self.rust_type(other, &self.path),
        }
    }

    /// The expression that decodes the pin bytes `bytes` as a value of the Rust type `rust`.
    pub(crate) fn pin_value(rust: &str, bytes: &str) -> String {
        format!("<{rust} as runtime::Carried>::from_pin({bytes})")
    }

    /// `runtime::UnsignedInteger::<N>::new(0)` or `runtime::Integer::<N>::new(0)`: the value of an integer param no one
    /// wrote.
    pub fn zero(ty: &ValueType) -> String {
        if let Some(zero) = Self::number_zero(ty) {
            return zero;
        }
        match ty {
            ValueType::UnsignedInteger(n) => format!("runtime::UnsignedInteger::<{n}>::new(0)"),
            ValueType::Integer(n) => format!("runtime::Integer::<{n}>::new(0)"),
            ValueType::Text => "runtime::UnsignedInteger::<32>::new(0)".to_string(),
            _ => "0".to_string(),
        }
    }

    /// Notes that the code reads the variable `name`, and gives it back.
    pub(crate) fn read(&self, name: &str) -> String {
        self.used.borrow_mut().insert(name.to_string());
        name.to_string()
    }

    /// The read `variable` of a carrier or its previous value, as the code's own real when the
    /// carrier holds one: the pin decodes at `f64`.
    pub(super) fn carrier_value(&self, e: ExpressionId, variable: String) -> ExpressionPiece {
        if let Some(lifted) = Some(self.ir.expression_type(e)).filter(|_| !self.plain).and_then(|ty| CarrierLift::new(self.ir).expression(ty, &variable)) {
            // a composite that holds reals (an array carrier of `f64`): each real is lifted to `R`
            ExpressionPiece::new(lifted, Precedence::Atom)
        } else if *self.ir.expression_type(e) == ValueType::F64 && !self.plain {
            ExpressionPiece::new(format!("R::constant({variable})"), Precedence::Atom)
        } else if self.carries_a_width(self.ir.expression_type(e)) {
            ExpressionPiece::new(Self::held(self.ir.expression_type(e), &variable), Precedence::Atom)
        } else {
            ExpressionPiece::new(variable, Precedence::Atom)
        }
    }

    /// The printed name of local `i`.
    pub fn local(&self, i: u32) -> Option<&str> {
        self.locals.get(i as usize).map(String::as_str)
    }

    /// `plus − minus` as the probe reads it: a node's variable, `R::constant(0.0)` (`0.0` in
    /// plain code) for ground on the left, nothing subtracted for ground on the right (`x − 0`
    /// is `x`, bit for bit).
    pub fn probe(&self, plus: Terminal, minus: Terminal) -> Option<String> {
        Some(self.probe_piece(plus, minus)?.text)
    }

    /// The probe `plus − minus` as a piece; `None` outside an `analog` block or for a terminal of its own.
    fn probe_piece(&self, plus: Terminal, minus: Terminal) -> Option<ExpressionPiece> {
        let reads = self.analog.as_ref()?;
        let ground = if self.plain { "0.0" } else { "R::constant(0.0)" };
        let node = |t: Terminal| match t {
            Terminal::Node(i) => reads.nodes.get(i as usize).map(|n| self.read(n)),
            Terminal::Ground => Some(ground.to_string()),
            Terminal::Own(_) => None,
        };
        let (p, m) = (node(plus)?, node(minus)?);
        Some(match minus {
            Terminal::Ground if plus != Terminal::Ground => ExpressionPiece::new(p, Precedence::Atom),
            _ => ExpressionPiece::new(format!("{p} - {m}"), Precedence::Add),
        })
    }

    /// `function` as one Rust `fn` under its comment: its params, then one trailing param per
    /// environment read it makes. It is generic over `RuntimeReal` when a real appears in it.
    pub fn function(ir: &'a Ir, function: FunctionId) -> Result<String, TranspileError> {
        let f = ir.function(function);
        let printer = Self::of_function(ir, function);
        let mut params = Vec::new();
        for (i, local) in f.params().iter().enumerate() {
            let ty = printer.rust_type(&local.value_type, &format!("{} param {}", printer.path, local.name))?;
            params.push(format!("{}: {ty}", Self::unused_prefix(ir, f.body(), i as u32, &printer.locals[i])));
        }
        let envs = Self::environment_reads(ir, function);
        for env in &envs {
            let ty = if matches!(env, ValueEnvironment::Static | ValueEnvironment::Analysis(_) | ValueEnvironment::TemperatureGiven) { "bool" } else { "R" };
            params.push(format!("{}: {ty}", Self::environment_name(*env)));
        }
        // a function on a call cycle carries its depth (Q5 (b)); one that is not keeps its text
        if Self::is_recursive(ir, function) {
            params.push("depth_: runtime::ControlDepth".to_string());
        }
        let ret = printer.rust_type(f.return_type(), &format!("{} return", printer.path))?;
        let generic = if Self::is_generic(ir, function) { "<R: RuntimeReal>" } else { "" };
        let mut t = Text::new();
        t.comment(&printer.path, f.origin());
        t.line(&format!("fn {}{generic}({}) -> {ret} {{", Text::identifier(f.name()), params.join(", ")));
        let body = printer.function_body(f.body())?;
        t.indented(|t| t.line(&body));
        t.line("}");
        Ok(t.finish())
    }

    /// The call of `function` with the printed arguments `printed`: the environment reads and the depth argument it
    /// takes follow them, and a generic function the arguments do not fix names its `RuntimeReal` type.
    pub(super) fn call_text(&self, function: FunctionId, mut printed: Vec<String>) -> String {
        let function = &function;
        let params = self.ir.function(*function).params();
        printed.extend(Self::environment_reads(self.ir, *function).into_iter().map(|env| self.read(Self::environment_name(env))));
        printed.extend(self.depth_argument(*function));
        // a generic function called with no argument that fixes its `RuntimeReal` type names it
        let items = TypeItems::new(self.ir);
        // `R` is fixed by what the call passes or returns; a function that holds a real only in
        // a local (a struct field) leaves it open, so the call names it
        let ret = self.ir.function(*function).return_type();
        let aggregate_result = matches!(ret, ValueType::Struct(_) | ValueType::Enum(_) | ValueType::Tuple(_) | ValueType::Array(..)) && items.holds_real(ret);
        // in reaction code (`plain`) a result alone does not fix it: a value that goes on through a
        // generic call leaves it open
        // a scalar result alone, with arguments that hold no real (a method of an enum that returns an `f64`),
        // leaves `R` open where the call is an argument of a generic function, so the call names it
        let result_alone = !params.is_empty() && !params.iter().any(|p| items.fixes_real(&p.value_type));
        let fixed = params.iter().any(|p| items.fixes_real(&p.value_type)) || (items.fixes_real(ret) && !aggregate_result && !result_alone && !(self.plain && Self::computes_real_value(self.ir, *function))) || !Self::environment_reads(self.ir, *function).is_empty();
        let real = if (printed.is_empty() || !fixed) && Self::is_generic(self.ir, *function) { format!("::<{}>", if self.plain { "f64" } else { "R" }) } else { String::new() };
        format!("{}{real}({})", Text::identifier(self.ir.function(*function).name()), printed.join(", "))
    }

    /// Whether `function` is generic over `RuntimeReal`: it names a real itself, or a function it calls does. A call of a
    /// generic callee whose real is in neither an argument nor the result names `R` (`call_text`), so the caller binds it.
    pub fn is_generic(ir: &Ir, function: FunctionId) -> bool {
        Self::reached_functions(ir, function).into_iter().any(|f| Self::names_a_real(ir, f))
    }

    /// Whether a real (or a type holding one) is among the params, the return or the locals of `function`, its body computes
    /// one, or it reads an environment real (every read but `analysis(..)`, a `bool`).
    fn names_a_real(ir: &Ir, function: FunctionId) -> bool {
        let f = ir.function(function);
        let items = TypeItems::new(ir);
        let real = |ty: &ValueType| items.holds_real(ty);
        f.params().iter().chain(f.locals()).any(|l| real(&l.value_type))
            || real(f.return_type())
            || Self::environment_reads(ir, function).iter().any(|e| !matches!(e, ValueEnvironment::Static | ValueEnvironment::Analysis(_) | ValueEnvironment::TemperatureGiven))
            || Self::computes_real_value(ir, function)
            || Self::computes_a_float(ir, function)
    }

    /// `function` and every function it calls or takes as a value, through any number of calls, each once.
    fn reached_functions(ir: &Ir, function: FunctionId) -> Vec<FunctionId> {
        let mut seen = BTreeSet::new();
        let mut reached = Vec::new();
        let mut functions = vec![function];
        while let Some(f) = functions.pop() {
            if !seen.insert(f.index()) {
                continue;
            }
            reached.push(f);
            let mut exprs = vec![ir.function(f).body()];
            while let Some(e) = exprs.pop() {
                match ir.expression(e) {
                    Expression::Call { function, .. } | Expression::FunctionRef(function) => functions.push(*function),
                    Expression::Resolve { by_count, .. } => functions.extend(by_count.iter().copied()),
                    _ => {}
                }
                Self::children(ir, ir.expression(e), &mut exprs);
            }
        }
        reached
    }

    /// Whether some expression of the body of `function` (a callee's aside) is a float: code that computes one where no param, local or
    /// result holds it (`(n as f32 * 1.5) as u8`) still computes it over `R`.
    fn computes_a_float(ir: &Ir, function: FunctionId) -> bool {
        let mut open = vec![ir.function(function).body()];
        while let Some(e) = open.pop() {
            if ir.expression_type(e).is_float() {
                return true;
            }
            Self::children(ir, ir.expression(e), &mut open);
        }
        false
    }

    /// Whether some expression of the body of `function` (a callee's aside) has a type that holds a
    /// real: an aggregate built and compared where no local or result holds it prints `R`.
    fn computes_real_value(ir: &Ir, function: FunctionId) -> bool {
        let items = TypeItems::new(ir);
        let mut exprs = vec![ir.function(function).body()];
        while let Some(e) = exprs.pop() {
            if matches!(ir.expression_type(e), ValueType::Tuple(_) | ValueType::Array(..) | ValueType::Struct(_) | ValueType::Enum(_)) && items.holds_real(ir.expression_type(e)) {
                return true;
            }
            Self::children(ir, ir.expression(e), &mut exprs);
        }
        false
    }

    /// The body of a function: its statements, then its value.
    fn function_body(&self, e: ExpressionId) -> Result<String, TranspileError> {
        match self.ir.expression(e) {
            Expression::Block { statements: stmts, value } => {
                let mut lines = Vec::with_capacity(stmts.len() + 1);
                for s in stmts {
                    lines.push(self.statement(*s)?);
                }
                match value {
                    Some(v) => lines.push(self.expression(*v)?),
                    None => {}
                }
                Ok(lines.join("\n"))
            }
            _ => self.expression(e),
        }
    }

    /// `e` as a Rust expression; an `if` or a block spans several lines, each inner line indented
    /// by four spaces relative to the first.
    pub fn expression(&self, e: ExpressionId) -> Result<String, TranspileError> {
        Ok(self.piece(e)?.text)
    }

    /// `e` as the receiver of a method call: parenthesized unless it is an atom.
    pub fn operand(&self, e: ExpressionId) -> Result<String, TranspileError> {
        Ok(self.piece(e)?.at(Precedence::Atom))
    }

    /// `e`, a `bool`, as an operand of `&&`.
    pub fn condition(&self, e: ExpressionId) -> Result<String, TranspileError> {
        Ok(self.piece(e)?.at(Precedence::Compare))
    }

    /// `-e`, `e` parenthesized unless it is an atom.
    pub fn negated(&self, e: ExpressionId) -> Result<String, TranspileError> {
        Ok(format!("-{}", self.piece(e)?.at(Precedence::Atom)))
    }

    /// `e` as the right operand of a `+`: parenthesized when it binds no stronger than `+`.
    pub fn right_of_add(&self, e: ExpressionId) -> Result<String, TranspileError> {
        Ok(self.piece(e)?.at(Precedence::Mul))
    }

    /// The environment reads of `function`, its own and those of every function it calls, in
    /// `ValueEnvironment` order.
    pub fn environment_reads(ir: &Ir, function: FunctionId) -> Vec<ValueEnvironment> {
        let mut found = BTreeSet::new();
        for f in Self::reached_functions(ir, function) {
            let mut exprs = vec![ir.function(f).body()];
            while let Some(e) = exprs.pop() {
                if let Expression::Environment(env) = ir.expression(e) {
                    found.insert(*env);
                }
                Self::children(ir, ir.expression(e), &mut exprs);
            }
        }
        found.into_iter().collect()
    }

    /// The generated variable an environment read is: `temperature_`, `gmin_`, `source_scale_`,
    /// `time_`, `is_static_`.
    pub fn environment_name(env: ValueEnvironment) -> &'static str {
        match env {
            ValueEnvironment::Temperature => "temperature_",
            ValueEnvironment::Gmin => "gmin_",
            ValueEnvironment::SourceScale => "source_scale_",
            ValueEnvironment::Time => "time_",
            ValueEnvironment::Static => "is_static_",
            ValueEnvironment::Frequency => "freq_",
            ValueEnvironment::TemperatureGiven => "temperature_given_",
            ValueEnvironment::Analysis(ValueAnalysisKind::Dc) => "is_dc_",
            ValueEnvironment::Analysis(ValueAnalysisKind::Transient) => "is_transient_",
            ValueEnvironment::Analysis(ValueAnalysisKind::Ac) => "is_ac_",
            ValueEnvironment::Analysis(ValueAnalysisKind::Noise) => "is_noise_",
            ValueEnvironment::Analysis(ValueAnalysisKind::DcSweep) => "is_dc_sweep_",
        }
    }

    /// `name`, or `_` when `body` never reads local `local`: a parameter the code ignores. Not
    /// `_name`, which an MSL name could spell.
    pub(super) fn unused_prefix(ir: &Ir, body: ExpressionId, local: u32, name: &str) -> String {
        let mut exprs = vec![body];
        while let Some(e) = exprs.pop() {
            match ir.expression(e) {
                Expression::Local(i) if *i == local => return name.to_string(),
                other => Self::children(ir, other, &mut exprs),
            }
        }
        "_".to_string()
    }

    /// The expressions `expr` holds, statements included.
    pub(crate) fn children(ir: &Ir, expr: &Expression, out: &mut Vec<ExpressionId>) {
        match expr {
            // the statements of a block run before its value
            Expression::Block { statements, value } => {
                for statement in statements {
                    out.extend(ir.statement(*statement).operands());
                }
                out.extend(value);
            }
            form => {
                out.extend(form.operands());
                for statement in form.statements() {
                    out.extend(ir.statement(*statement).operands());
                }
            }
        }
    }

    /// Each local's MSL name as `Text::identifier` prints it; the generated `<name>_<index>_` when
    /// another local of the same owner, or a name in `reserved` (a param, node or carrier the
    /// code reads), prints the same. Each local is spelled once and the printed names counted once.
    pub fn names(locals: &[Local], reserved: &BTreeSet<String>) -> Vec<String> {
        let printed: Vec<String> = locals.iter().map(|l| Text::identifier(&l.name)).collect();
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for name in &printed {
            *counts.entry(name.as_str()).or_insert(0) += 1;
        }
        locals
            .iter()
            .zip(&printed)
            .enumerate()
            .map(|(i, (l, name))| if counts[name.as_str()] > 1 || reserved.contains(name) { Text::generated(&format!("{}_{i}", l.name)) } else { name.clone() })
            .collect()
    }

    /// `ty` as the source spells it: `UInt<65>`, `Int<0>`.
    fn type_name(ty: &ValueType) -> String {
        match ty {
            ValueType::UnsignedInteger(n) => format!("UInt<{n}>"),
            ValueType::Integer(n) => format!("Int<{n}>"),
            other => other.to_string(),
        }
    }

    /// The Rust type of a value type: `R` (`f64` in plain code), `R::In<f32>` (`f32`), `bool`, `()`, `runtime::UnsignedInteger<N>`,
    /// `runtime::Integer<N>`. A type
    /// Rust lacks is `Error::Unsupported` naming it: an integer wider than 64 bits (or of no
    /// width), a function type. (The IR has no `Float<16>` or `Float<128>`: the only real is
    /// `f64`, so there is nothing of those to refuse.)
    pub(super) fn rust_type(&self, ty: &ValueType, path: &str) -> Result<String, TranspileError> {
        match ty {
            ValueType::F32 | ValueType::F16 | ValueType::F128 if self.plain => Ok(NumberTypes::spelled(ty)),
            // in the code of a real a float of another width carries its tangent (§14.2.3)
            ValueType::F32 | ValueType::F16 | ValueType::F128 => Ok(format!("R::In<{}>", NumberTypes::spelled(ty))),
            ValueType::UnsignedInteger(n) | ValueType::Integer(n) if *n > 64 => Ok(NumberTypes::spelled(ty)),
            ValueType::F64 => Ok(if self.plain { "f64" } else { "R" }.to_string()),
            ValueType::Bool => Ok("bool".to_string()),
            ValueType::Unit => Ok("()".to_string()),
            // a `str` chosen at run time is the index of its text in the design's table
            ValueType::Text => Ok("runtime::UnsignedInteger<32>".to_string()),
            ValueType::UnsignedInteger(n) | ValueType::Integer(n) if *n == 0 => Err(TranspileError::Unsupported {
                form: format!("the type {}, whose width is outside 1..=4294967295", Self::type_name(ty)),
                path: path.to_string(),
                origin: self.origin.clone(),
            }),
            ValueType::UnsignedInteger(n) => Ok(format!("runtime::UnsignedInteger<{n}>")),
            ValueType::Integer(n) => Ok(format!("runtime::Integer<{n}>")),
            ValueType::Fn(params, ret) => self.function_type(params, ret, path),
            ValueType::Tuple(parts) => {
                let parts: Result<Vec<String>, TranspileError> = parts.iter().map(|part| self.rust_type(part, path)).collect();
                let parts = parts?;
                Ok(if parts.len() == 1 { format!("({},)", parts[0]) } else { format!("({})", parts.join(", ")) })
            }
            ValueType::Array(element, length) => Ok(format!("[{}; {length}]", self.rust_type(element, path)?)),
            // One item per arena entry (`print/types.rs`); a type that holds a real is generic over it.
            ValueType::Struct(id) | ValueType::Enum(id) => {
                let items = TypeItems::new(self.ir);
                let generic = match (items.holds_real(ty), self.plain) {
                    (false, _) => String::new(),
                    (true, true) => "<f64>".to_string(),
                    (true, false) => "<R>".to_string(),
                };
                Ok(format!("{}{generic}", items.name(*id)))
            }
        }
    }

    /// `runtime::UnsignedInteger::<N>` or `runtime::Integer::<N>`: the path an integer's associated functions are called
    /// through; a width outside 1..=64 is refused as `rust_type` refuses it.
    pub(super) fn integer_path(&self, ty: &ValueType, e: ExpressionId) -> Result<String, TranspileError> {
        match ty {
            ValueType::UnsignedInteger(n) | ValueType::Integer(n) if (1..=64).contains(n) => {
                Ok(format!("runtime::{}::<{n}>", if matches!(ty, ValueType::UnsignedInteger(_)) { "UnsignedInteger" } else { "Integer" }))
            }
            ValueType::Text => Ok("runtime::UnsignedInteger::<32>".to_string()),
            other => Err(self.unsupported(e, &format!("the type {}, whose width is outside 1..=64", Self::type_name(other)))),
        }
    }

    /// The refusal of `form` at expression `e`: its path is the owner's and `e`'s id, its origin `e`'s.
    pub(super) fn unsupported(&self, e: ExpressionId, form: &str) -> TranspileError {
        TranspileError::Unsupported {
            form: form.to_string(),
            path: format!("{} e{}", self.path, e.index()),
            origin: self.ir.expression_origin(e).clone(),
        }
    }

    /// A `table_model` (or its slope) as a block: the model is built once, in a `static` of its own, from the samples and
    /// the control; the value and the slope are read at the value of `x`, and the tangent of `x` goes through the slope
    /// (`Real::compose`), so the derivative of a contribution is that of the interpolant (§22.2.15 rule 5); plain code reads the
    /// value alone.
    fn table_piece(&self, e: ExpressionId, x: ExpressionId, table: &[(piperine_ir::IrReal, piperine_ir::IrReal)], control: &piperine_ir::TableControl, part: TablePart) -> Result<ExpressionPiece, TranspileError> {
        let samples: Vec<String> = table.iter().map(|(a, v)| format!("({}, {})", Text::real(a.get()), Text::real(v.get()))).collect();
        // `x` initializes a `let`: no operator binds it, so it takes no parentheses
        let at = self.piece(x)?.at(Precedence::Low);
        // plain code (a reaction, a function of plain reals) reads the interpolant at `x` itself, with no tangent to carry
        let result = match part {
            TablePart::Value if self.plain => "model_.value(x_)".to_string(),
            TablePart::Slope if self.plain => "model_.slope(x_)".to_string(),
            TablePart::Derivative(order) if self.plain => format!("model_.derivative(x_, {order})"),
            TablePart::Value => "x_.compose(model_.value(x_.value()), model_.slope(x_.value()))".to_string(),
            TablePart::Slope => "x_.compose(model_.slope(x_.value()), model_.derivative(x_.value(), 2))".to_string(),
            TablePart::Derivative(order) => format!("x_.compose(model_.derivative(x_.value(), {order}), model_.derivative(x_.value(), {}))", order + 1),
        };
        let origin = self.ir.expression_origin(e);
        let call = format!("{}:{}:{}", origin.file, origin.line, origin.column);
        Ok(ExpressionPiece::new(
            format!("{{ static TABLE_: std::sync::OnceLock<runtime::TableModel> = std::sync::OnceLock::new(); let model_ = TABLE_.get_or_init(|| runtime::TableModel::new(&[{}], \"{}\", {call:?})); let x_ = {at}; {result} }}", samples.join(", "), control.text()),
            Precedence::Atom,
        ))
    }

    /// `e` as a printed piece: one arm per form of `Expr`.
    pub(super) fn piece(&self, e: ExpressionId) -> Result<ExpressionPiece, TranspileError> {
        if let Some(read) = self.prepared_piece(e)? {
            return Ok(read);
        }
        let atom = |text: String| Ok(ExpressionPiece::new(text, Precedence::Atom));
        match self.ir.expression(e) {
            Expression::Real(r) if self.plain => {
                let text = Text::real(r.get());
                let prec = if text.starts_with('-') { Precedence::Unary } else { Precedence::Atom };
                Ok(ExpressionPiece::new(text, prec))
            }
            Expression::Real(r) => atom(format!("R::constant({})", Text::real(r.get()))),
            Expression::Bool(b) => atom(b.to_string()),
            Expression::Unit => atom("()".to_string()),
            Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) if Self::is_number_width(self.ir.expression_type(e)) => self.number_literal(e),
            Expression::Integer(v) => atom(format!("{}::new({v})", self.integer_path(self.ir.expression_type(e), e)?)),
            Expression::FloatBits(_) | Expression::Wide(_) => self.number_literal(e),
            Expression::Local(i) => match self.locals.get(*i as usize) {
                Some(name) => atom(self.local_value(name, self.ir.expression_type(e))),
                None => Err(self.unsupported(e, "a local out of range")),
            },
            Expression::Param(i) => match self.params.get(*i as usize) {
                Some(name) => atom(self.read(name)),
                None => Err(self.unsupported(e, "a param read outside a body")),
            },
            Expression::Environment(env) => atom(self.read(Self::environment_name(*env))),
            // the event pin's `CHANGED` byte of this microstep, bound as a `bool` (ABI §7.1)
            Expression::Fired(k) => atom(self.read(&Text::generated(&format!("event{k}_fired")))),
            // the forms of §22.1: the levels of the operands, compared (`same`) or moved to another type (`cast`)
            Expression::Same { first: a, second: b } => Ok(ExpressionPiece::new(format!("{} == {}", self.levels(*a)?, self.levels(*b)?), Precedence::Compare)),
            Expression::LevelCast { expression: expr, to, part, .. } => self.level_cast(*expr, to, *part),
            Expression::CarrierElement { carrier, index } => self.element_piece(e, *carrier, *index, ElementRead::Value),
            Expression::ElementPrevious { carrier, index } => self.element_piece(e, *carrier, *index, ElementRead::Previous),
            Expression::ElementChanged { carrier, index } => self.element_piece(e, *carrier, *index, ElementRead::Changed),
            Expression::Others(c) => match self.analog.as_ref().and_then(|r| r.others.get(*c as usize)) {
                Some(name) => Ok(self.carrier_value(e, self.read(name))),
                None => Err(self.unsupported(e, "others() of a resolved carrier")),
            },
            Expression::Resolve { by_count, drives, except } => self.resolve_piece(e, by_count, drives, *except),
            Expression::Carrier(c) if self.facts.get(*c as usize).is_some_and(|f| f.count.is_some()) => self.whole_piece(e, *c),
            Expression::Carrier(c) => match self.analog.as_ref().and_then(|r| r.carriers.get(*c as usize)) {
                Some(name) if self.differentiated.contains(c) => atom(self.read(name)),
                Some(name) => Ok(self.carrier_value(e, self.read(name))),
                None => Err(self.unsupported(e, "a carrier read")),
            },
            Expression::Unary { operator: op, expression: expr } => {
                let operand = self.piece(*expr)?.at(Precedence::Atom);
                let sign = if *op == UnaryOp::Neg { "-" } else { "!" };
                Ok(ExpressionPiece::new(format!("{sign}{operand}"), Precedence::Unary))
            }
            Expression::Binary { operator: op, left: lhs, right: rhs } if self.is_aggregate_operand(*lhs) => self.aggregate_comparison(e, *op, *lhs, *rhs),
            Expression::Binary { operator: op, left: lhs, right: rhs } => self.binary(e, *op, *lhs, *rhs),
            Expression::If { .. } if self.leaves_out_as_terms(e) => Ok(ExpressionPiece::new("()".to_string(), Precedence::Atom)),
            Expression::If { condition: cond, then, otherwise } => self.if_else(e, *cond, *then, *otherwise),
            // a block whose every statement is left out is its value: braces around it alone would be a warning
            Expression::Block { statements: stmts, value: Some(value) } if self.leaves_out_all(stmts) => self.piece(*value),
            Expression::Block { statements: stmts, value } => {
                let lines = self.block_lines(stmts, *value)?;
                let text = if lines.is_empty() { "{}".to_string() } else { format!("{{\n{}\n}}", Self::indent(&lines)) };
                Ok(ExpressionPiece::new(text, Precedence::Low))
            }
            Expression::Call { function, arguments: args } => {
                let printed = args.iter().map(|a| self.expression(*a)).collect::<Result<Vec<_>, TranspileError>>()?;
                Ok(ExpressionPiece::new(self.call_text(*function, printed), Precedence::Atom))
            }
            Expression::Math { function: f, arguments: args } => {
                let [arg] = args.as_slice() else {
                    return Err(self.unsupported(e, "a math function with other than one argument"));
                };
                if self.carries_a_width(self.ir.expression_type(*arg)) {
                    return self.width_function(*arg, &format!("{f:?}"));
                }
                let name = match f {
                    MathFn::Exp => "exp",
                    MathFn::Ln => "ln",
                    MathFn::Sqrt => "sqrt",
                    MathFn::Abs => "abs",
                };
                atom(format!("{}.{name}()", self.receiver_text(*arg)?))
            }
            Expression::Table { abscissa: x, table, control } => self.table_piece(e, *x, table, control, TablePart::Value),
            Expression::TableSlope { abscissa: x, table, control } => self.table_piece(e, *x, table, control, TablePart::Slope),
            Expression::TableDerivative { abscissa: x, order, table, control } => self.table_piece(e, *x, table, control, TablePart::Derivative(*order)),
            // a closure is a function value, the `Rc<dyn Fn>` every function value is, printed as that type
            Expression::Closure { .. } => self.typed_function_value(e, self.closure_value(e)?),
            Expression::Dispatch { value, arms } => self.dispatch(e, *value, arms),
            Expression::Probe { plus, minus } => self.probe_piece(*plus, *minus).ok_or_else(|| self.unsupported(e, "probe")),
            Expression::Derivative(k) => match self.analog.as_ref().and_then(|r| r.derivatives.get(*k as usize)) {
                Some(name) => atom(self.read(name)),
                None => Err(self.unsupported(e, "the rate of a derivative site")),
            },
            Expression::Delay(k) => match self.analog.as_ref().and_then(|r| r.delays.get(*k as usize)) {
                Some(name) => atom(self.read(name)),
                None => Err(self.unsupported(e, "the output of a delay site")),
            },
            Expression::LastAccepted(k) => match self.analog.as_ref().and_then(|r| r.last_accepted.get(*k as usize)) {
                Some(name) => atom(self.read(name)),
                None => Err(self.unsupported(e, "the output of a last-accepted site")),
            },
            Expression::Convolution(k) => match self.analog.as_ref().and_then(|r| r.convolutions.get(*k as usize)) {
                Some(name) => atom(self.read(name)),
                None => Err(self.unsupported(e, "the output of a convolution site")),
            },
            // `simparam(name)`: the pin holds `Some` of the value when the host gave the parameter, else `None`; whether it
            // is there, or the value (0 when it is not), an `R` in a generic block
            Expression::SessionParameter { parameter, part } => {
                let Some(name) = self.analog.as_ref().and_then(|r| r.session_parameters.get(*parameter as usize)) else {
                    return Err(self.unsupported(e, "a session parameter"));
                };
                let pin = self.read(name);
                atom(match (part, self.plain) {
                    (PresencePart::Present, _) => format!("{pin}.is_some()"),
                    (PresencePart::Value, true) => format!("{pin}.unwrap_or(0.0)"),
                    (PresencePart::Value, false) => format!("R::constant({pin}.unwrap_or(0.0))"),
                })
            }
            // §14.8.5: a reaction or a guard reads 0 (its printer names no noise input), as does
            // every accepted solution of `analog`
            Expression::Noise(k) => match self.analog.as_ref().map(|r| r.noises.get(*k as usize)) {
                Some(Some(name)) => atom(self.read(name)),
                Some(None) if self.analog.as_ref().is_some_and(|r| r.noises.is_empty()) => atom("0.0".to_string()),
                _ => Err(self.unsupported(e, "the value of a noise source")),
            },
            Expression::ParamPrevious(p) => match self.analog.as_ref().and_then(|r| r.param_previous.get(*p as usize)) {
                Some(name) => atom(self.read(name)),
                None => Err(self.unsupported(e, "the previous value of a param")),
            },
            Expression::Flow { branch } => match self.analog.as_ref().and_then(|r| r.flows.get(*branch as usize)) {
                Some(name) => atom(self.read(name)),
                None => Err(self.unsupported(e, "the flow of a potential branch")),
            },
            Expression::Previous(c) => match self.analog.as_ref().and_then(|r| r.previous.get(*c as usize)) {
                Some(name) => Ok(self.carrier_value(e, self.read(name))),
                None => Err(self.unsupported(e, "the previous value of a carrier")),
            },
            Expression::Limit { unlimited, .. } if self.analog.as_ref().is_some_and(|reads| reads.at_solution) => self.piece(*unlimited),
            Expression::Limit { site, .. } => match self.analog.as_ref().and_then(|r| r.limits.get(*site as usize)) {
                Some(name) => atom(name.clone()),
                None => Err(self.unsupported(e, "limit")),
            },
            Expression::Stimulus { site, .. } => match self.analog.as_ref().and_then(|r| r.stimuli.get(*site as usize)) {
                Some(name) => atom(name.clone()),
                None => Err(self.unsupported(e, "ac_stim")),
            },
            Expression::Cast { expression: expr, to } => self.cast(e, *expr, to),
            Expression::Method { method, receiver, arguments: args } => self.method(*method, *receiver, args),
            Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } => self.loop_expression(e),
            Expression::Break(value) => self.leave_loop(e, *value),
            Expression::Continue => self.continue_loop(e),
            Expression::Return(value) => self.return_from_function(e, *value),
            Expression::Panic { message, shown } => self.panic_with(e, *message, *shown),
            Expression::Ddx { .. } => Err(self.unsupported(e, "a `ddx` the tangent pass did not resolve")),
            Expression::FunctionRef(function) => self.typed_function_value(e, self.function_value(*function)?),
            Expression::CallValue { callee, arguments: args } => self.call_value(e, *callee, args),
            Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::Index { .. } | Expression::Length(_) | Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::Unwrap { .. } => self.aggregate(e),
        }
    }

    /// The closure `e` as the closure itself: `move |a, b| body`, which captures by value
    /// (§1.5.14). A `limit` or a `convolve` function is this text, lent where Rust's expected `Fn` types its
    /// parameters; as a value it is in an `Rc` with its parameters typed (`typed_closure`).
    pub fn closure(&self, e: ExpressionId) -> Result<String, TranspileError> {
        self.closure_text(e, false)
    }

    /// The function `e` of a `limit` (§14.7.1): a closure as it is written, a named function as the closure that calls it.
    pub(super) fn limiter(&self, e: ExpressionId) -> Result<String, TranspileError> {
        let Expression::FunctionRef(function) = self.ir.expression(e) else {
            return self.closure(e);
        };
        let call = self.call_text(*function, vec!["proposed".to_string(), "previous".to_string()]);
        Ok(format!("move |proposed, previous| {call}"))
    }

    /// The closure `e` with each parameter written with its Rust type, the checked type of its local:
    /// `move |a: A, b: B| body`. A closure value is cast to its function type (`typed_function_value`), and a
    /// cast gives Rust no expected signature to infer an untyped parameter from, so a body that calls a
    /// parameter or reads a field or an element of it would not compile.
    pub(super) fn typed_closure(&self, e: ExpressionId) -> Result<String, TranspileError> {
        self.closure_text(e, true)
    }

    /// The closure `e` as `move |params| body`, each parameter with its Rust type when `typed`.
    fn closure_text(&self, e: ExpressionId, typed: bool) -> Result<String, TranspileError> {
        let Expression::Closure { params, body } = self.ir.expression(e) else {
            return Err(self.unsupported(e, "a form that is not a closure"));
        };
        let mut names = Vec::with_capacity(params.len());
        for p in params {
            let (Some(name), Some(ty)) = (self.locals.get(*p as usize), self.statements.local_type(*p)) else {
                return Err(self.unsupported(e, "a closure parameter out of range"));
            };
            let name = Self::unused_prefix(self.ir, *body, *p, name);
            names.push(if typed { format!("{name}: {}", self.rust_type(ty, &self.path)?) } else { name });
        }
        self.closures.set(self.closures.get() + 1);
        let printed = self.expression(*body);
        self.closures.set(self.closures.get() - 1);
        Ok(format!("move |{}| {}", names.join(", "), printed?))
    }

    /// The levels of `e` as `runtime::LevelWords`: what `same` compares and `cast` moves. A real of the
    /// code's own type (`R`) is read at its value.
    fn levels(&self, e: ExpressionId) -> Result<String, TranspileError> {
        // a call argument needs no parentheses; the `.value()` of a real binds to an atom
        let ty = self.ir.expression_type(e);
        let real = *ty == ValueType::F64 && !self.plain;
        let operand = self.piece(e)?.at(if real { Precedence::Atom } else { Precedence::Low });
        let operand = match real {
            true => format!("{operand}.value()"),
            false if self.plain => operand,
            false => RealLift::new(self.ir, &TypeItems::new(self.ir)).value(ty, &operand),
        };
        Ok(format!("runtime::Carried::to_levels({operand})"))
    }

    /// One read of `cast::<A, B>(x)` (§22.1.3), the levels of `x` under `to`: whether they name a value (a tag that names
    /// no variant of an enum `to`, or of one in a struct or a payload of it, does not), or that value.
    fn level_cast(&self, expr: ExpressionId, to: &ValueType, part: PresencePart) -> Result<ExpressionPiece, TranspileError> {
        let target = self.pin_type(to)?;
        let cast = format!("<{target} as runtime::Carried>::try_from_levels(&{})", self.levels(expr)?);
        let text = match part {
            PresencePart::Present => format!("{cast}.is_some()"),
            // levels that name no value read as the zero of the type
            PresencePart::Value if *to == ValueType::F64 && !self.plain => format!("R::constant({cast}.unwrap_or_else(runtime::Carried::zeroed))"),
            PresencePart::Value if self.plain => format!("{cast}.unwrap_or_else(runtime::Carried::zeroed)"),
            PresencePart::Value => RealLift::new(self.ir, &TypeItems::new(self.ir)).expression(to, &format!("{cast}.unwrap_or_else(runtime::Carried::zeroed)"), "R", 0),
        };
        Ok(ExpressionPiece::new(text, Precedence::Atom))
    }

    /// `expr as to`. A cast to the type the value already has is the value (§1.4.5), for every type: the number
    /// conversions keep their own lowering, which gives the value, and any other type is its operand.
    fn cast(&self, e: ExpressionId, expr: ExpressionId, to: &ValueType) -> Result<ExpressionPiece, TranspileError> {
        if let Some(piece) = self.number_cast(e, expr, to)? {
            return Ok(piece);
        }
        let from = self.ir.expression_type(expr);
        let (source, target) = (from, to);
        let generic_real = *source == ValueType::F64 && !self.plain;
        let piece = self.piece(expr)?;
        // the operand as the one argument of a call needs no parentheses of its own (`from_f64(-zero)`), which Rust warns of
        let argument = piece.text.clone();
        let operand = piece.at(Precedence::Atom);
        let converted = match (source, target) {
            (ValueType::UnsignedInteger(_) | ValueType::Integer(_), ValueType::UnsignedInteger(_)) => {
                self.integer_path(source, e)?;
                format!("{operand}.to_unsigned_integer::<{}>()", self.integer_width(target, e)?)
            }
            (ValueType::UnsignedInteger(_) | ValueType::Integer(_), ValueType::Integer(_)) => {
                self.integer_path(source, e)?;
                format!("{operand}.to_integer::<{}>()", self.integer_width(target, e)?)
            }
            (ValueType::F64, ValueType::UnsignedInteger(_) | ValueType::Integer(_)) => {
                let x = if generic_real { format!("{operand}.value()") } else { argument };
                format!("{}::from_f64({x})", self.integer_path(target, e)?)
            }
            (ValueType::Bool, ValueType::UnsignedInteger(_) | ValueType::Integer(_)) => {
                format!("{}::from_bool({argument})", self.integer_path(target, e)?)
            }
            // an enum without fields converts to its discriminant, which Rust gives as the enum cast to an integer
            // of any width, of which the target keeps the low bits (§1.4.5)
            (ValueType::Enum(_), ValueType::UnsignedInteger(_)) => format!("{}::new(({operand} as i64) as u64)", self.integer_path(target, e)?),
            (ValueType::Enum(_), ValueType::Integer(_)) => format!("{}::new({operand} as i64)", self.integer_path(target, e)?),
            (ValueType::UnsignedInteger(_) | ValueType::Integer(_), ValueType::F64) => {
                self.integer_path(source, e)?;
                if self.plain { format!("{operand}.to_f64()") } else { format!("R::constant({operand}.to_f64())") }
            }
            _ if source == target => return self.piece(expr),
            _ => return Err(self.unsupported(e, &format!("a cast from {from} to {to}"))),
        };
        Ok(ExpressionPiece::new(converted, Precedence::Atom))
    }

    /// The width of integer type `ty`, checked to be in 1..=64.
    fn integer_width(&self, ty: &ValueType, e: ExpressionId) -> Result<u32, TranspileError> {
        self.integer_path(ty, e)?;
        Ok(match ty {
            ValueType::UnsignedInteger(n) | ValueType::Integer(n) => *n,
            _ => 0,
        })
    }

    /// The function of `NativeFloats` that is `method` over `receiver`, where Rust's own method is not what H.2 states (`min` and
    /// `max` of signed zeros, `div_euclid`): an `f32`, or an `f64` of plain code; in an `R` context an `f64` takes the method of
    /// `RuntimeReal`, which states the same `min` and `max`.
    fn native_float_function(&self, method: ValueMethod, receiver: ExpressionId) -> Option<&'static str> {
        let single = match self.ir.expression_type(receiver) {
            ValueType::F32 => true,
            ValueType::F64 if self.plain => false,
            _ => return None,
        };
        match method {
            ValueMethod::DivEuclid => Some(if single { "div_euclid_f32" } else { "div_euclid_f64" }),
            ValueMethod::Min => Some(if single { "minimum_f32" } else { "minimum_f64" }),
            ValueMethod::Max => Some(if single { "maximum_f32" } else { "maximum_f64" }),
            _ => None,
        }
    }

    /// Whether `receiver` is a plain Rust float (`f32`, or `f64` outside analog code).
    fn is_native_float(&self, receiver: ExpressionId) -> bool {
        match self.ir.expression_type(receiver) {
            ValueType::F32 => true,
            ValueType::F64 => self.plain,
            _ => false,
        }
    }

    /// `receiver.method(args)`, each row by its MSL name (`ValueMethod::name`).
    fn method(&self, method: ValueMethod, receiver: ExpressionId, args: &[ExpressionId]) -> Result<ExpressionPiece, TranspileError> {
        if self.carries_a_width(self.ir.expression_type(receiver)) {
            return self.width_method(method, receiver, args);
        }
        if let (Some(function), [other]) = (self.native_float_function(method, receiver), args) {
            let call = format!("runtime::numbers::arithmetic::NativeFloats::{function}({}, {})", self.expression(receiver)?, self.expression(*other)?);
            return Ok(ExpressionPiece::new(call, Precedence::Atom));
        }
        if let (ValueMethod::Clamp, [lo, hi]) = (method, args)
            && self.is_native_float(receiver)
        {
            let call = format!("runtime::real::PlainClamp::clamped({}, {}, {})", self.first_argument_text(receiver)?, self.expression(*lo)?, self.expression(*hi)?);
            return Ok(ExpressionPiece::new(call, Precedence::Atom));
        }
        let name = method.name();
        let mut printed = Vec::with_capacity(args.len());
        for a in args {
            let text = match (method, self.ir.expression(*a)) {
                // `powi` takes a Rust `i32`; the IR's `i32` is an `runtime::Integer<32>`. A literal exponent
                // is an `i32` literal: analog code has no `runtime::Integer`.
                (ValueMethod::Powi, Expression::Integer(v)) => format!("{v}_i32"),
                (ValueMethod::Powi, _) => format!("{}.get() as i32", self.piece(*a)?.at(Precedence::Atom)),
                (ValueMethod::Pow, _) if self.ir.expression_type(receiver).is_wide_integer() => self.wide_exponent(*a)?,
                _ => self.expression(*a)?,
            };
            printed.push(text);
        }
        Ok(ExpressionPiece::new(format!("{}.{name}({})", self.receiver_text(receiver)?, printed.join(", ")), Precedence::Atom))
    }

    /// The receiver of a method or of `exp`, `ln`, `sqrt` and `abs` as an atom. A real literal in plain code, negated or not, is
    /// written with its width, `0.5f64`: rustc cannot pick the float type of a method called on a bare literal (`E0689`), and
    /// the width is the one the check settled, whether the source wrote it as a suffix or not. Any other plain real that may be
    /// made of literals alone, arithmetic of them or a local that holds them, is cast to it, `(x as f64)`. The literals of
    /// the other float widths are printed with their type.
    fn receiver_text(&self, receiver: ExpressionId) -> Result<String, TranspileError> {
        let piece = self.piece(receiver)?;
        let literal = match self.ir.expression(receiver) {
            Expression::Unary { operator: UnaryOp::Neg, expression } => self.ir.expression(*expression),
            written => written,
        };
        if self.plain && matches!(literal, Expression::Real(r) if r.get().is_finite()) {
            let text = format!("{}f64", piece.at(Precedence::Low));
            let precedence = if text.starts_with('-') { Precedence::Unary } else { Precedence::Atom };
            return Ok(ExpressionPiece::new(text, precedence).at(Precedence::Atom));
        }
        if self.is_plain_real_of_open_type(receiver) {
            return Ok(format!("({} as f64)", piece.at(Precedence::Atom)));
        }
        Ok(piece.at(Precedence::Atom))
    }

    /// Whether `e` is a real of plain code whose float type rustc may have nothing to take it from.
    fn is_plain_real_of_open_type(&self, e: ExpressionId) -> bool {
        self.plain && *self.ir.expression_type(e) == ValueType::F64 && self.may_be_made_of_literals(e)
    }

    /// Whether every part that could give `e` a type may be a bare literal: a literal, a local (its `let` writes no type),
    /// an operator or a choice over such values, or a part of an aggregate that holds one. A param, a carrier, a probe and
    /// the result of a call have their types.
    fn may_be_made_of_literals(&self, e: ExpressionId) -> bool {
        match self.ir.expression(e) {
            Expression::Real(r) => r.get().is_finite(),
            Expression::Local(_) => true,
            Expression::Unary { expression, .. } | Expression::Field { expression, .. } | Expression::Index { expression, .. } => self.may_be_made_of_literals(*expression),
            Expression::Binary { left, right, .. } => self.may_be_made_of_literals(*left) && self.may_be_made_of_literals(*right),
            Expression::If { then, otherwise, .. } => self.may_be_made_of_literals(*then) && self.may_be_made_of_literals(*otherwise),
            Expression::Block { value: Some(value), .. } => self.may_be_made_of_literals(*value),
            Expression::Cast { expression, to } => self.ir.expression_type(*expression) == to && self.may_be_made_of_literals(*expression),
            Expression::Tuple(items) | Expression::Array(items) => items.iter().any(|item| self.may_be_made_of_literals(*item)),
            Expression::ArrayRepeat { element, .. } => self.may_be_made_of_literals(*element),
            _ => false,
        }
    }

    /// The receiver of a method printed as the first argument of a call by path: bare, a finite real literal in
    /// plain code still with its width.
    fn first_argument_text(&self, receiver: ExpressionId) -> Result<String, TranspileError> {
        let text = self.expression(receiver)?;
        if self.plain && matches!(self.ir.expression(receiver), Expression::Real(r) if r.get().is_finite()) {
            return Ok(format!("{text}f64"));
        }
        if self.is_plain_real_of_open_type(receiver) {
            return Ok(format!("{} as f64", self.piece(receiver)?.at(Precedence::Atom)));
        }
        Ok(text)
    }

    /// The Rust operator `op` prints as and how strongly it binds; `real` is a real in an `R`
    /// context, which has no bit or shift operator (§12 of the analog subset).
    pub(super) fn operator(&self, e: ExpressionId, op: BinaryOp, real: bool) -> Result<(&'static str, Precedence), TranspileError> {
        Ok(match op {
            BinaryOp::Add => ("+", Precedence::Add),
            BinaryOp::Sub => ("-", Precedence::Add),
            BinaryOp::Mul => ("*", Precedence::Mul),
            BinaryOp::Div => ("/", Precedence::Mul),
            BinaryOp::LessThan => ("<", Precedence::Compare),
            BinaryOp::LessEqual => ("<=", Precedence::Compare),
            BinaryOp::GreaterThan => (">", Precedence::Compare),
            BinaryOp::GreaterEqual => (">=", Precedence::Compare),
            BinaryOp::Eq => ("==", Precedence::Compare),
            BinaryOp::Ne => ("!=", Precedence::Compare),
            BinaryOp::And => ("&&", Precedence::And),
            BinaryOp::Or => ("||", Precedence::Or),
            BinaryOp::Rem => ("%", Precedence::Mul),
            BinaryOp::BitAnd if !real => ("&", Precedence::BitAnd),
            BinaryOp::BitOr if !real => ("|", Precedence::BitOr),
            BinaryOp::BitXor if !real => ("^", Precedence::BitXor),
            BinaryOp::Shl if !real => ("<<", Precedence::Shift),
            BinaryOp::Shr if !real => (">>", Precedence::Shift),
            BinaryOp::BitAnd | BinaryOp::BitOr | BinaryOp::BitXor | BinaryOp::Shl | BinaryOp::Shr => {
                return Err(self.unsupported(e, &format!("the operator {op:?} on a real in analog code")));
            }
        })
    }

    /// `panic(message)`: the fault of the run naming the text `message` holds, spelled in place when it is one text,
    /// else read from the design's text table by the value `message` computes. Its type is written when it has one: an
    /// operand or a method receiver gives Rust nothing to take the type of what never returns from.
    fn panic_with(&self, e: ExpressionId, message: ExpressionId, shown: Option<ExpressionId>) -> Result<ExpressionPiece, TranspileError> {
        let written = match self.ir.expression(message) {
            Expression::Integer(index) => u32::try_from(*index).ok().and_then(|index| self.ir.text(index)),
            _ => None,
        };
        let text = match written {
            Some(written) => format!("{written:?}.to_string()"),
            None => format!("{}.to_string()", self.held_text(message)?),
        };
        let text = match shown {
            Some(shown) => FaultText { printer: self }.followed_by(text, shown)?,
            None => text,
        };
        let ty = self.ir.expression_type(e);
        if *ty == ValueType::Unit {
            return Ok(ExpressionPiece::new(format!("runtime::Panic::raise({text})"), Precedence::Atom));
        }
        let ty = self.rust_type(ty, &self.path)?;
        Ok(ExpressionPiece::new(format!("runtime::Panic::raise_as::<{ty}>({text})"), Precedence::Atom))
    }

    /// The text the `str` value `expr` holds, read from the design's table.
    fn held_text(&self, expr: ExpressionId) -> Result<String, TranspileError> {
        let texts: Vec<String> = (0..self.ir.texts().len().max(1)).filter_map(|index| u32::try_from(index).ok()).filter_map(|index| self.ir.text(index)).map(|text| format!("{text:?}")).collect();
        Ok(format!("[{}][{}.get() as usize]", texts.join(", "), self.piece(expr)?.at(Precedence::Atom)))
    }

    /// `lhs op rhs`, each operand parenthesized as the operator's strength asks.
    fn binary(&self, e: ExpressionId, op: BinaryOp, lhs: ExpressionId, rhs: ExpressionId) -> Result<ExpressionPiece, TranspileError> {
        let real = *self.ir.expression_type(lhs) == ValueType::F64 && !self.plain;
        let (symbol, prec) = self.operator(e, op, real)?;
        // the order of two `str` is the order of their texts, not of their places in the table (§1.2.9)
        if *self.ir.expression_type(lhs) == ValueType::Text && matches!(op, BinaryOp::LessThan | BinaryOp::LessEqual | BinaryOp::GreaterThan | BinaryOp::GreaterEqual) {
            return Ok(ExpressionPiece::new(format!("{} {symbol} {}", self.held_text(lhs)?, self.held_text(rhs)?), prec));
        }
        let (l, r) = match prec {
            Precedence::Compare => (self.compared(lhs)?, self.compared(rhs)?),
            // a bit operator and a shift keep every operand parenthesized: Rust's precedence for
            // them is not the one a reader expects
            Precedence::BitAnd | Precedence::BitOr | Precedence::BitXor | Precedence::Shift => {
                (self.piece(lhs)?.at(Precedence::Unary), self.piece(rhs)?.at(Precedence::Unary))
            }
            // left-associative: an equal-strength operand binds on the left, not on the right
            _ => (self.piece(lhs)?.at(prec), self.piece(rhs)?.at(Self::stronger(prec))),
        };
        Ok(ExpressionPiece::new(format!("{l} {symbol} {r}"), prec))
    }

    /// An operand of a comparison: a real in an `R` context compares by value (a literal plain),
    /// anything else as it is; Rust's comparisons do not chain, so a weaker operand is
    /// parenthesized.
    fn compared(&self, e: ExpressionId) -> Result<String, TranspileError> {
        if *self.ir.expression_type(e) != ValueType::F64 || self.plain {
            return Ok(self.piece(e)?.at(Self::stronger(Precedence::Compare)));
        }
        match self.ir.expression(e) {
            Expression::Real(r) => Ok(Text::real(r.get())),
            _ => Ok(format!("{}.value()", self.piece(e)?.at(Precedence::Atom))),
        }
    }

    /// The strength one step above `prec`: what the right operand of a left-associative operator needs.
    pub(super) fn stronger(prec: Precedence) -> Precedence {
        match prec {
            Precedence::Low => Precedence::Or,
            Precedence::Or => Precedence::And,
            Precedence::And => Precedence::Compare,
            Precedence::Compare => Precedence::BitOr,
            Precedence::BitOr => Precedence::BitXor,
            Precedence::BitXor => Precedence::BitAnd,
            Precedence::BitAnd => Precedence::Shift,
            Precedence::Shift => Precedence::Add,
            Precedence::Add => Precedence::Mul,
            Precedence::Mul => Precedence::Unary,
            Precedence::Unary | Precedence::Atom => Precedence::Atom,
        }
    }

    /// `cond`, a `bool`, as the condition of an `if`.
    pub(super) fn if_condition(&self, cond: ExpressionId) -> Result<String, TranspileError> {
        if matches!(self.ir.expression(cond), Expression::If { .. } | Expression::Block { .. }) {
            // `if if a { b } else { c } { .. }` and `if { s; c } { .. }` are valid Rust; parentheses
            // around either are a warning.
            Ok(self.piece(cond)?.text)
        } else {
            Ok(self.piece(cond)?.at(Precedence::Or))
        }
    }

    /// `if c {` arm `} else {` arm `}`; an `else` arm that is itself an `if` chains as `else if`,
    /// and a unit `if` with no `else` to speak of has none.
    fn if_else(&self, e: ExpressionId, cond: ExpressionId, then: ExpressionId, otherwise: ExpressionId) -> Result<ExpressionPiece, TranspileError> {
        let ty = self.ir.expression_type(e);
        let condition = self.if_condition(cond)?;
        let mut text = format!("if {condition} {}", Self::braced(&self.arm(then)?));
        match self.ir.expression(otherwise) {
            _ if self.reads_prepared(otherwise) => text.push_str(&format!(" else {}", Self::braced(&self.expression(otherwise)?))),
            _ if self.leaves_out_as_terms(otherwise) => {}
            Expression::Unit if *ty == ValueType::Unit => {}
            // an arm that does nothing (a `match` arm with no contribution) prints no `else`
            Expression::Block { statements: stmts, value: None } if stmts.is_empty() && *ty == ValueType::Unit => {}
            Expression::If { condition: cond, then, otherwise: next } => {
                text.push_str(" else ");
                text.push_str(&self.if_else(otherwise, *cond, *then, *next)?.text);
            }
            _ => text.push_str(&format!(" else {}", Self::braced(&self.arm(otherwise)?))),
        }
        Ok(ExpressionPiece::new(text, Precedence::Low))
    }

    /// `lines` in a pair of braces, indented; `{}` when there is nothing inside.
    pub(super) fn braced(lines: &str) -> String {
        if lines.is_empty() { "{}".to_string() } else { format!("{{\n{}\n}}", Self::indent(lines)) }
    }

    /// The inside of a pair of braces: a block's lines without its braces, any other expression
    /// as it is.
    pub(super) fn arm(&self, e: ExpressionId) -> Result<String, TranspileError> {
        match self.ir.expression(e) {
            _ if self.reads_prepared(e) => self.expression(e),
            Expression::Block { statements: stmts, value } => self.block_lines(stmts, *value),
            _ => self.expression(e),
        }
    }

    /// A block's statements, one per line, then its value.
    pub(super) fn block_lines(&self, stmts: &[StatementId], value: Option<ExpressionId>) -> Result<String, TranspileError> {
        let mut lines = Vec::with_capacity(stmts.len() + 1);
        for s in stmts.iter().filter(|s| !self.leaves_out(**s)) {
            lines.push(self.statement(*s)?);
        }
        if let Some(v) = value {
            lines.push(self.expression(v)?);
        }
        Ok(lines.join("\n"))
    }

    /// Every line of `text` four spaces deeper; empty lines stay empty.
    pub(super) fn indent(text: &str) -> String {
        text.lines().map(|l| if l.is_empty() { String::new() } else { format!("    {l}") }).collect::<Vec<_>>().join("\n")
    }
}

#[cfg(test)]
mod tests {
    use piperine_ir::{
        BinaryOp, Expression, ExpressionId, FunctionId, BuildFunctionSpec, Ir, IrBuilder, Local, ValueMethod, IrOrigin, Statement, UnaryOp, ValueType,
    };

    use super::ExpressionPrinter;
    use crate::TranspileError;
    use piperine_ir_fixtures::single_body::Alone;
    use piperine_ir_fixtures::devices::Devices;
    use piperine_ir_fixtures::digital::{Buck, DigitalExpressionBuilder, ValueAliases};

    /// The device bodies the expression tests read.
    struct DeviceLibrary;

    impl DeviceLibrary {
        /// The resistor, the voltage source and the diode (with `vt` and `pnjlim`) in one `Ir`.
        fn library() -> Ir {
            let mut b = IrBuilder::new();
            let r = Devices::resistor(&mut b);
            Devices::voltage_source(&mut b);
            Devices::diode(&mut b);
            let top = Devices::alone(&mut b, r, "R", 1, vec![1000.0]);
            b.finish(top)
        }

        /// The value of the first addend of `body`'s only contribution.
        fn contributed<'a>(ir: &'a Ir, body: &str) -> (piperine_ir::Body<'a>, piperine_ir::ExpressionId) {
            let body = ir.bodies().find(|b| b.name() == body).unwrap_or_else(|| panic!("no body {body}"));
            let value = body
                .analog()
                .unwrap_or_default()
                .iter()
                .find_map(|s| match ir.statement(*s) {
                    Statement::Contribute { addends, .. } => Some(addends[0].value),
                    _ => None,
                })
                .expect("a contribution");
            (body, value)
        }
    }

    /// A function of an `Ir` as printed text.
    struct FunctionPrint;

    impl FunctionPrint {
        fn function(ir: &Ir, name: &str) -> String {
            let f = ir.functions().find(|f| f.name() == name).unwrap_or_else(|| panic!("no fn {name}"));
            ExpressionPrinter::function(ir, f.id()).unwrap_or_else(|e| panic!("{name}: {e}"))
        }
    }

    /// A function of one expression, defined in an `IrBuilder`.
    struct FunctionDefinition;

    impl FunctionDefinition {
        /// A function of one expression: `fn name(params) -> ret { body }` at `dpwm.msl:1`.
        fn defined(
            b: &mut IrBuilder,
            name: &str,
            params: &[(&str, ValueType)],
            ret: ValueType,
            body: impl FnOnce(&mut DigitalExpressionBuilder<'_>) -> ExpressionId,
        ) -> FunctionId {
            let mut x = DigitalExpressionBuilder::new(b, "dpwm.msl", 1, 1);
            let body = body(&mut x);
            let locals: Vec<Local> = params.iter().map(|(n, t)| Local { name: (*n).to_string(), value_type: t.clone(), mutable: false }).collect();
            b.function(BuildFunctionSpec {
                name: name.into(),
                origin: IrOrigin { file: "dpwm.msl".into(), line: 1, column: 1 },
                params: locals.clone(),
                return_type: ret,
                locals,
                body,
            })
        }
    }

    #[test]
    fn a_function_prints_as_a_generic_fn() {
        let ir = DeviceLibrary::library();
        // std/analog.msl:10: `pub fn vt(t: f64) -> f64 { K_B * t / Q }`, the constants folded
        let vt = "\
// fn vt @ analog.msl:10:1
fn vt<R: RuntimeReal>(t: R) -> R {
    R::constant(1.380649e-23) * t / R::constant(1.602176634e-19)
}
";
        assert_eq!(FunctionPrint::function(&ir, "vt"), vt);

        // std/analog.msl:21-31, line by line; its two `let arg` are distinct locals of one owner, printed `arg_4_` and `arg_5_`
        let pnjlim = "\
// fn pnjlim @ analog.msl:21:1
fn pnjlim<R: RuntimeReal>(new: R, old: R, nvt: R, vcrit: R) -> R {
    if new.value() > vcrit.value() && (new - old).abs().value() > (R::constant(2.0) * nvt).value() {
        if old.value() > 0.0 {
            let arg_4_ = (new - old) / nvt;
            if arg_4_.value() > 0.0 {
                old + nvt * (R::constant(2.0) + (arg_4_ - R::constant(2.0)).ln())
            } else {
                old - nvt * (R::constant(2.0) + (R::constant(2.0) - arg_4_).ln())
            }
        } else {
            nvt * (new / nvt).ln()
        }
    } else if new.value() < 0.0 {
        let arg_5_ = if old.value() > 0.0 {
            -old - R::constant(1.0)
        } else {
            R::constant(2.0) * old - R::constant(1.0)
        };
        if new.value() < arg_5_.value() {
            arg_5_
        } else {
            new
        }
    } else {
        new
    }
}
";
        assert_eq!(FunctionPrint::function(&ir, "pnjlim"), pnjlim);
    }

    #[test]
    fn an_unsupported_form_is_named_with_path_and_origin() {
        let ir = DeviceLibrary::library();
        let at = |line, col| IrOrigin { file: "devices.msl".into(), line, column: col };

        // `i(p, n) +> v(p, n) / r`: the probe `v(p, n)` (devices.msl:8) has no value lowering
        let (resistor, value) = DeviceLibrary::contributed(&ir, "Resistor");
        let Expression::Binary { left: probe, .. } = ir.expression(value) else { panic!("v(p, n) / r") };
        let err = ExpressionPrinter::of_body(&ir, resistor).expression(value).expect_err("a probe is not a value form");
        assert_eq!(
            err,
            TranspileError::Unsupported { form: "probe".into(), path: format!("body Resistor e{}", probe.index()), origin: at(8, 32) }
        );

        // `v(p, n) +> dc * source_scale() + ac_stim(ac)`: the stimulus (devices.msl:21) neither
        let (vsource, value) = DeviceLibrary::contributed(&ir, "Vsource");
        let Expression::Binary { right: stim, .. } = ir.expression(value) else { panic!("dc * source_scale() + ac_stim(ac)") };
        let err = ExpressionPrinter::of_body(&ir, vsource).expression(value).expect_err("ac_stim is not a value form");
        assert_eq!(
            err,
            TranspileError::Unsupported { form: "ac_stim".into(), path: format!("body Vsource e{}", stim.index()), origin: at(21, 30) }
        );
        // the message names the three
        let text = err.to_string();
        assert!(text.contains("ac_stim") && text.contains("body Vsource") && text.contains("devices.msl:21:30"), "{text}");
    }

    #[test]
    fn each_new_row_prints_as_its_method() {
        // CAT-01 to CAT-03 (Appendix H): each row of `f64` and of the integers prints as the
        // method of its MSL name on the receiver; `powi` takes its `i32` exponent as a Rust `i32`;
        // `unwrap` and `expect` read the payload of `Some` of the arena enum `Option` is, a panic with their message on
        // any other variant.
        let f = ValueType::F64;
        let (u8_, i8_, i32_, u32_) = (ValueAliases::unsigned(8), ValueAliases::signed(8), ValueAliases::signed(32), ValueAliases::unsigned(32));
        // (row, receiver, other operands, result type, text)
        type Row = (ValueMethod, ValueType, Vec<ValueType>, ValueType, &'static str);
        let rows: Vec<Row> = vec![
            (ValueMethod::Sin, f.clone(), vec![], f.clone(), "x.sin()"),
            (ValueMethod::Cos, f.clone(), vec![], f.clone(), "x.cos()"),
            (ValueMethod::Tan, f.clone(), vec![], f.clone(), "x.tan()"),
            (ValueMethod::Asin, f.clone(), vec![], f.clone(), "x.asin()"),
            (ValueMethod::Acos, f.clone(), vec![], f.clone(), "x.acos()"),
            (ValueMethod::Atan, f.clone(), vec![], f.clone(), "x.atan()"),
            (ValueMethod::Sinh, f.clone(), vec![], f.clone(), "x.sinh()"),
            (ValueMethod::Cosh, f.clone(), vec![], f.clone(), "x.cosh()"),
            (ValueMethod::Tanh, f.clone(), vec![], f.clone(), "x.tanh()"),
            (ValueMethod::Log10, f.clone(), vec![], f.clone(), "x.log10()"),
            (ValueMethod::Log2, f.clone(), vec![], f.clone(), "x.log2()"),
            (ValueMethod::Ceil, f.clone(), vec![], f.clone(), "x.ceil()"),
            (ValueMethod::Round, f.clone(), vec![], f.clone(), "x.round()"),
            (ValueMethod::Trunc, f.clone(), vec![], f.clone(), "x.trunc()"),
            (ValueMethod::Fract, f.clone(), vec![], f.clone(), "x.fract()"),
            (ValueMethod::Signum, f.clone(), vec![], f.clone(), "x.signum()"),
            (ValueMethod::IsNan, f.clone(), vec![], ValueType::Bool, "x.is_nan()"),
            (ValueMethod::IsFinite, f.clone(), vec![], ValueType::Bool, "x.is_finite()"),
            (ValueMethod::IsInfinite, f.clone(), vec![], ValueType::Bool, "x.is_infinite()"),
            (ValueMethod::Atan2, f.clone(), vec![f.clone()], f.clone(), "x.atan2(y)"),
            (ValueMethod::Powf, f.clone(), vec![f.clone()], f.clone(), "x.powf(y)"),
            (ValueMethod::Hypot, f.clone(), vec![f.clone()], f.clone(), "x.hypot(y)"),
            (ValueMethod::RemEuclid, f.clone(), vec![f.clone()], f.clone(), "x.rem_euclid(y)"),
            (ValueMethod::Powi, f.clone(), vec![i32_.clone()], f.clone(), "x.powi(y.get() as i32)"),
            (ValueMethod::IntegerAbs, i8_.clone(), vec![], i8_.clone(), "x.abs()"),
            (ValueMethod::Signum, i8_.clone(), vec![], i8_.clone(), "x.signum()"),
            (ValueMethod::Pow, u8_.clone(), vec![u32_.clone()], u8_.clone(), "x.pow(y)"),
            (ValueMethod::RemEuclid, u8_.clone(), vec![u8_.clone()], u8_.clone(), "x.rem_euclid(y)"),
            (ValueMethod::SaturatingAdd, u8_.clone(), vec![u8_.clone()], u8_.clone(), "x.saturating_add(y)"),
            (ValueMethod::SaturatingSub, i8_.clone(), vec![i8_.clone()], i8_.clone(), "x.saturating_sub(y)"),
            (ValueMethod::SaturatingMul, u8_.clone(), vec![u8_.clone()], u8_.clone(), "x.saturating_mul(y)"),
            (ValueMethod::AddOverflows, u8_.clone(), vec![u8_.clone()], ValueType::Bool, "x.add_overflows(y)"),
            (ValueMethod::SubOverflows, i8_.clone(), vec![i8_.clone()], ValueType::Bool, "x.sub_overflows(y)"),
            (ValueMethod::MulOverflows, u8_.clone(), vec![u8_.clone()], ValueType::Bool, "x.mul_overflows(y)"),
        ];
        let mut b = IrBuilder::new();
        for (k, (method, recv, others, result, ..)) in rows.iter().enumerate() {
            let mut params = vec![("x", recv.clone())];
            params.extend(others.iter().enumerate().map(|(i, t)| (["y", "z"][i], t.clone())));
            FunctionDefinition::defined(&mut b, &format!("row{k}"), &params, result.clone(), |x| {
                let receiver = x.local(0, recv.clone());
                let args: Vec<ExpressionId> = others.iter().enumerate().map(|(i, t)| x.local(i as u32 + 1, t.clone())).collect();
                x.method(*method, receiver, args, result.clone())
            });
        }
        // A literal exponent prints as an `i32` literal (analog code has no `runtime::Integer`).
        FunctionDefinition::defined(&mut b, "powi_literal", &[("x", f.clone())], f.clone(), |x| {
            let receiver = x.local(0, ValueType::F64);
            let exponent = x.integer(3, ValueAliases::signed(32));
            x.method(ValueMethod::Powi, receiver, vec![exponent], ValueType::F64)
        });
        // `unwrap` and `expect` of `Option<u8>`, the enum `std` declares (H.4, C148): the payload of its variant `Some`
        let variants = vec![
            piperine_ir::TypeVariantData { name: "None".into(), discriminant: 0, form: piperine_ir::TypeFieldsForm::Unit, fields: vec![] },
            piperine_ir::TypeVariantData { name: "Some".into(), discriminant: 1, form: piperine_ir::TypeFieldsForm::Tuple, fields: vec![("0".into(), u8_.clone())] },
        ];
        let kind = piperine_ir::ModelTypeKind::Enum { tag_levels: 1, variants };
        let derives = piperine_ir::Derives { clone: true, copy: true, ..piperine_ir::Derives::default() };
        let origin = Buck::origin("rows.msl", 1, 1);
        let option = ValueType::Enum(b.type_data(piperine_ir::TypeData { name: "OptionU8".into(), path: "m::OptionU8".into(), origin, kind, derives, instance: None, repr: piperine_ir::ReprForm::Derived }));
        for (name, message) in [("unwrapped", "called `Option::unwrap()` on a `None` value"), ("expected", "need the \"reading\"")] {
            FunctionDefinition::defined(&mut b, name, &[("o", option.clone())], u8_.clone(), |x| {
                let o = x.local(0, option.clone());
                let at = x.origin();
                x.builder.expression(Expression::Unwrap { expression: o, variant: 1, field: 0, message: message.to_string() }, ValueAliases::unsigned(8), at)
            });
        }
        let ir = Alone::finish(b);
        for (k, (method, _, _, _, want)) in rows.iter().enumerate() {
            let (name, text) = (format!("row{k}"), FunctionPrint::function(&ir, &format!("row{k}")));
            assert!(text.lines().any(|l| l.trim() == *want), "{method:?}: `{want}` is the body of {name}:\n{text}");
        }
        assert!(FunctionPrint::function(&ir, "powi_literal").lines().any(|l| l.trim() == "x.powi(3_i32)"), "{}", FunctionPrint::function(&ir, "powi_literal"));
        assert!(FunctionPrint::function(&ir, "unwrapped").contains("=> field_, _ => runtime::Panic::raise(\"called `Option::unwrap()` on a `None` value\".to_string()) }"), "{}", FunctionPrint::function(&ir, "unwrapped"));
        assert!(FunctionPrint::function(&ir, "expected").contains("=> field_, _ => runtime::Panic::raise(\"need the \\\"reading\\\"\".to_string()) }"), "{}", FunctionPrint::function(&ir, "expected"));
    }

    #[test]
    fn integer_expressions_print() {
        let mut b = IrBuilder::new();
        let rev3 = Buck::rev3(&mut b);
        Buck::dithered_width(&mut b, rev3);
        // §1 rule 6: `-(a % b)` on `i16`; a cast from an integer; a real cast to an integer takes
        // the real's value; `min` and `clamp`
        FunctionDefinition::defined(&mut b, "negated_rem", &[("a", ValueAliases::signed(16)), ("b", ValueAliases::signed(16))], ValueAliases::signed(16), |x| {
            let (a, c) = (x.local(0, ValueAliases::signed(16)), x.local(1, ValueAliases::signed(16)));
            let rem = x.bin(BinaryOp::Rem, a, c, ValueAliases::signed(16));
            x.unary(UnaryOp::Neg, rem, ValueAliases::signed(16))
        });
        FunctionDefinition::defined(&mut b, "widen", &[("x", ValueAliases::unsigned(10))], ValueAliases::signed(16), |x| {
            let v = x.local(0, ValueAliases::unsigned(10));
            x.cast(v, ValueAliases::signed(16), ValueAliases::signed(16))
        });
        FunctionDefinition::defined(&mut b, "truncated", &[("x", ValueType::F64)], ValueAliases::unsigned(10), |x| {
            let v = x.local(0, ValueType::F64);
            x.cast(v, ValueAliases::unsigned(10), ValueAliases::unsigned(10))
        });
        FunctionDefinition::defined(&mut b, "capped", &[("x", ValueAliases::unsigned(8))], ValueAliases::unsigned(8), |x| {
            let v = x.local(0, ValueAliases::unsigned(8));
            let cap = x.integer(168, ValueAliases::unsigned(8));
            x.method(ValueMethod::Min, v, vec![cap], ValueAliases::unsigned(8))
        });
        FunctionDefinition::defined(&mut b, "held", &[("x", ValueAliases::signed(32))], ValueAliases::signed(32), |x| {
            let v = x.local(0, ValueAliases::signed(32));
            let (lo, hi) = (x.integer(0, ValueAliases::signed(32)), x.integer(2880, ValueAliases::signed(32)));
            x.method(ValueMethod::Clamp, v, vec![lo, hi], ValueAliases::signed(32))
        });
        let ir = Alone::finish(b);

        // dpwm.msl:14: `fn rev3(k: u3) -> u3 { ((k & 1) << 2) | (k & 2) | ((k >> 2) & 1) }`; a
        // literal is `runtime::UnsignedInteger::<3>::new(1)`, the shift amount literal `i32`; every operand of a
        // bit operator or a shift keeps its parentheses
        let rev3_text = "\
// fn rev3 @ dpwm.msl:14:1
fn rev3(k: runtime::UnsignedInteger<3>) -> runtime::UnsignedInteger<3> {
    (((k & runtime::UnsignedInteger::<3>::new(1)) << runtime::Integer::<32>::new(2)) | (k & runtime::UnsignedInteger::<3>::new(2))) | ((k >> runtime::Integer::<32>::new(2)) & runtime::UnsignedInteger::<3>::new(1))
}
";
        assert_eq!(FunctionPrint::function(&ir, "rev3"), rev3_text);

        // dpwm.msl:18-22: a cast is the type's method, `rev3(frame) < fine` compares the integers
        let dithered_text = "\
// fn dithered_width @ dpwm.msl:18:1
fn dithered_width(duty: runtime::UnsignedInteger<12>, frame: runtime::UnsignedInteger<3>) -> runtime::UnsignedInteger<9> {
    let coarse = (duty >> runtime::Integer::<32>::new(3)).to_unsigned_integer::<9>();
    let fine = (duty & runtime::UnsignedInteger::<12>::new(7)).to_unsigned_integer::<3>();
    if rev3(frame) < fine {
        coarse + runtime::UnsignedInteger::<9>::new(1)
    } else {
        coarse
    }
}
";
        assert_eq!(FunctionPrint::function(&ir, "dithered_width"), dithered_text);

        // the integer operators of §1
        let text = |name: &str| FunctionPrint::function(&ir, name).lines().skip(1).collect::<Vec<_>>().join("\n");
        assert_eq!(text("negated_rem"), "fn negated_rem(a: runtime::Integer<16>, b: runtime::Integer<16>) -> runtime::Integer<16> {\n    -(a % b)\n}");
        assert_eq!(text("widen"), "fn widen(x: runtime::UnsignedInteger<10>) -> runtime::Integer<16> {\n    x.to_integer::<16>()\n}");
        assert_eq!(
            text("truncated"),
            "fn truncated<R: RuntimeReal>(x: R) -> runtime::UnsignedInteger<10> {\n    runtime::UnsignedInteger::<10>::from_f64(x.value())\n}"
        );
        assert_eq!(text("capped"), "fn capped(x: runtime::UnsignedInteger<8>) -> runtime::UnsignedInteger<8> {\n    x.min(runtime::UnsignedInteger::<8>::new(168))\n}");
        assert_eq!(text("held"), "fn held(x: runtime::Integer<32>) -> runtime::Integer<32> {\n    x.clamp(runtime::Integer::<32>::new(0), runtime::Integer::<32>::new(2880))\n}");
    }

    #[test]
    fn a_type_rust_lacks_is_refused_by_name() {
        // §1 rule 5: an integer width is any `N >= 1`; a width of 0 has no Rust type and is named. (RS-Q6's 1..=64 is
        // superseded by Q4 of the number widths: `UInt<65>` and wider print as `runtime::WideUnsignedInteger`, tests/number_widths.rs.)
        let at = IrOrigin { file: "dpwm.msl".into(), line: 1, column: 1 };
        for (ty, name) in [(ValueAliases::unsigned(0), "UInt<0>"), (ValueAliases::signed(0), "Int<0>")] {
            let mut b = IrBuilder::new();
            let f = FunctionDefinition::defined(&mut b, "wide", &[("x", ty.clone())], ValueType::Bool, |x| x.boolean(true));
            let ir = Alone::finish_unchecked(b);
            assert_eq!(
                ExpressionPrinter::function(&ir, f),
                Err(TranspileError::Unsupported {
                    form: format!("the type {name}, whose width is outside 1..=4294967295"),
                    path: "fn wide param x".into(),
                    origin: at.clone()
                }),
                "a parameter of {name}"
            );
        }
        // and `check()` refuses the same IR, so `Transpiler` never reaches a printer with it
        let mut b = IrBuilder::new();
        FunctionDefinition::defined(&mut b, "wide", &[("x", ValueAliases::unsigned(0))], ValueType::Bool, |x| x.boolean(true));
        assert!(!Alone::finish_unchecked(b).check().is_empty(), "check() names the type too");
    }
}
