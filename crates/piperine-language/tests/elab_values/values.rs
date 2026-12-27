//! Scope: value code of `piperine_language::elaboration` for msl-digital: integer types, literals,
//! operators, casts and methods lowered to the IR's own nodes, and integer constant expressions
//! folded at elaboration by the rules the compiled code follows (§1 rule 6, ROADMAP G4 and G5),
//! compared with the compiled code's own integers (`piperine_transpile::runtime`).


use piperine_ir::{BinaryOp, Expression, ExpressionId, Ir, ValueMethod, ValueType, HistoryOperator};
use piperine_transpile::runtime::integer::{Integer, UnsignedInteger};
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_language_fixtures::elaboration_forms::{ElaborationForms, IrReading};

/// Reading the elaborated IR of a test.
struct Read<'a> {
    ir: &'a Ir,
}

impl<'a> Read<'a> {
    /// The body expression of the function named `name`.
    fn body_of(&self, name: &str) -> ExpressionId {
        self.ir.functions().find(|f| f.name() == name).unwrap_or_else(|| panic!("no function `{name}` in:\n{}", self.ir.print_structural())).body()
    }

    /// Every expression reachable from `root`, `root` first.
    fn reach(&self, root: ExpressionId) -> Vec<ExpressionId> {
        let mut out = Vec::new();
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            out.push(e);
            match self.ir.expression(e) {
                Expression::Unary { expression: expr, .. } | Expression::Cast { expression: expr, .. } => stack.push(*expr),
                Expression::Binary { left: lhs, right: rhs, .. } => stack.extend([*lhs, *rhs]),
                Expression::Unwrap { expression, .. } => stack.push(*expression),
                Expression::If { condition: cond, then, otherwise } => stack.extend([*cond, *then, *otherwise]),
                Expression::Method { receiver, arguments: args, .. } => stack.extend(std::iter::once(*receiver).chain(args.iter().copied())),
                Expression::Call { arguments: args, .. } => stack.extend(args.iter().copied()),
                Expression::Block { statements: stmts, value } => {
                    for s in stmts {
                        if let piperine_ir::Statement::Let { initial_value: init, .. } | piperine_ir::Statement::Expression(init) = self.ir.statement(*s) {
                            stack.push(*init);
                        }
                    }
                    stack.extend(value.iter().copied());
                }
                _ => {}
            }
        }
        out
    }

    /// Every expression reachable from `root` through the operands of each form, the statements of each block and the body of
    /// each function it calls, each once.
    fn reach_through_calls(&self, root: ExpressionId) -> Vec<ExpressionId> {
        let (mut out, mut stack) = (Vec::new(), vec![root]);
        while let Some(e) = stack.pop() {
            if out.contains(&e) {
                continue;
            }
            out.push(e);
            let expression = self.ir.expression(e);
            stack.extend(expression.operands());
            if let Expression::Block { statements, .. } = expression {
                stack.extend(statements.iter().flat_map(|s| self.ir.statement(*s).operands()));
            }
            if let Expression::Call { function, .. } = expression {
                stack.push(self.ir.function(*function).body());
            }
        }
        out
    }

    /// The text of the function named `name` in the structural print: its header and the lines
    /// under it.
    fn function_text(&self, name: &str) -> String {
        let text = self.ir.print_structural();
        let head = format!("fn {name}(");
        let start = text.find(&head).unwrap_or_else(|| panic!("no `{head}` in:\n{text}"));
        let rest = &text[start..];
        let end = rest[1..].find("\nfn ").or_else(|| rest[1..].find("\ninstance ")).map_or(rest.len(), |at| at + 1);
        rest[..end].to_string()
    }
}

/// Reads the `local` lines of a structural print.
struct PrintedLocals;

impl PrintedLocals {
    /// The `local` lines of the structural print of an owner: `name: type` for each.
    fn locals_in(text: &str) -> Vec<String> {
        text.lines().filter_map(|l| l.trim().strip_prefix("local ")).map(str::to_string).collect()
    }
}

/// The items and modules of `examples/buck/src` as written, with their derives.
struct BuckItems;

impl BuckItems {
    /// The item of `examples/buck/src/<file>` that starts with `head`, through its closing brace.
    fn buck_item(file: &str, head: &str) -> String {
        let text = std::fs::read_to_string(format!("{}/../../examples/buck/src/{file}", env!("CARGO_MANIFEST_DIR"))).expect("a buck source");
        let at = text.find(head).unwrap_or_else(|| panic!("no `{head}`"));
        let start = text[..at].rfind("#[derive").filter(|d| !text[*d..at].contains('}') && !text[*d..at].contains(";\n")).unwrap_or(at);
        let mut depth = 0usize;
        for (i, c) in text[at..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return text[start..at + i + 1].to_string();
                    }
                }
                _ => {}
            }
        }
        panic!("`{head}` does not close")
    }

    /// A module of `examples/buck/src/<file>` with its `digital` block, as written.
    fn buck_module(file: &str, name: &str) -> String {
        format!("{}\n{}", BuckItems::buck_item(file, &format!("pub module {name}(")), BuckItems::buck_item(file, &format!("digital for {name} ")))
    }
}

#[test]
fn integers_lower_to_typed_ir() {
    // DIG-08 AC 1: the buck's `rev3` and `dithered_width` (examples/buck/src/dpwm.msl), and the
    // remaining operators, a cast in each direction and the integer methods.
    let items = "fn rev3(k: u3) -> u3 { ((k & 1) << 2) | (k & 2) | ((k >> 2) & 1) }\n\
                 fn dithered_width(duty: u12, frame: u3) -> u9 { let coarse = (duty >> 3) as u9; let fine = (duty & 7) as u3; if rev3(frame) < fine { coarse + 1 } else { coarse } }\n\
                 fn ops(a: i16, b: i16) -> i16 { let q = ((a / b) % 7) ^ !a; -q * (q - b) }\n\
                 fn bounded(x: i16) -> i16 { x.clamp(-256, 255).min(x).max(-1) }\n\
                 fn down(x: f64) -> u8 { x.floor() as u8 }\n\
                 fn up(x: u8) -> f64 { x as f64 }";
    let src = ElaborationForms::reaching(items, &["dithered_width(4095, 7)", "ops(1, 2)", "bounded(3)", "down(2.5)", "up(4)"]);
    let ir = SourceElaboration::ir(&src, "Top");
    let read = Read { ir: &ir };

    // The printed forms of the `ir-rust` T29 fixtures (crates/piperine-ir/tests/golden/buck/dpwm.txt),
    // here with every value known.
    assert!(read.function_text("rev3").contains("fn rev3(k: u3) -> u3\n  local k: u3\n  ((((k & 1u3) << 2i32) | (k & 2u3)) | ((k >> 2i32) & 1u3))"), "{}", read.function_text("rev3"));
    let dithered = read.function_text("dithered_width");
    for line in ["fn dithered_width(duty: u12, frame: u3) -> u9", "let coarse = ((duty >> 3i32) as u9)", "let fine = ((duty & 7u12) as u3)", "if (rev3(frame) < fine) { (coarse + 1u9) } else { coarse }"] {
        assert!(dithered.contains(line), "`{line}` in:\n{dithered}");
    }

    // Node by node: `UInt`, `Int`, integer literals, the operators, `Cast` and `Method`.
    let rev3 = read.reach(read.body_of("rev3"));
    assert_eq!(*ir.expression_type(rev3[0]), ValueType::UnsignedInteger(3));
    assert!(matches!(ir.expression(rev3[0]), Expression::Binary { operator: BinaryOp::BitOr, .. }));
    let ops_of = |name: &str| -> Vec<BinaryOp> { read.reach(read.body_of(name)).into_iter().filter_map(|e| if let Expression::Binary { operator: op, .. } = ir.expression(e) { Some(*op) } else { None }).collect() };
    let rev3_ops = ops_of("rev3");
    for op in [BinaryOp::BitAnd, BinaryOp::BitOr, BinaryOp::Shl, BinaryOp::Shr] {
        assert!(rev3_ops.contains(&op), "{op:?} in rev3");
    }
    let literals: Vec<(i128, ValueType)> = rev3.iter().filter_map(|e| if let Expression::Integer(v) = ir.expression(*e) { Some((*v, ir.expression_type(*e).clone())) } else { None }).collect();
    assert!(literals.contains(&(1, ValueType::UnsignedInteger(3))) && literals.contains(&(2, ValueType::UnsignedInteger(3))), "an operand literal takes the other operand's type: {literals:?}");
    assert!(literals.contains(&(2, ValueType::Integer(32))), "a bare shift amount is an `i32` (§1 rule 7): {literals:?}");

    let ops_text = read.function_text("ops");
    assert!(ops_text.contains("fn ops(a: i16, b: i16) -> i16"), "{ops_text}");
    assert!(ops_text.contains("let q = (((a / b) % 7i16) ^ (!a))"), "{ops_text}");
    assert!(ops_text.contains("((-q) * (q - b))"), "{ops_text}");
    for op in [BinaryOp::Div, BinaryOp::Rem, BinaryOp::BitXor, BinaryOp::Mul, BinaryOp::Sub] {
        assert!(ops_of("ops").contains(&op), "{op:?} in ops");
    }

    let bounded = read.reach(read.body_of("bounded"));
    let methods: Vec<ValueMethod> = bounded.iter().filter_map(|e| if let Expression::Method { method, .. } = ir.expression(*e) { Some(*method) } else { None }).collect();
    assert_eq!(methods, [ValueMethod::Max, ValueMethod::Min, ValueMethod::Clamp], "outermost first");
    assert!(bounded.iter().all(|e| !matches!(ir.expression(*e), Expression::Method { .. }) || *ir.expression_type(*e) == ValueType::Integer(16)), "each method gives the receiver's type");
    // a leading `-` is the negation operator (A.6 rule 7), lowered as written in a function body (P3.3)
    assert!(read.function_text("bounded").contains("x.clamp((-256i16), 255i16).min(x).max((-1i16))"), "{}", read.function_text("bounded"));

    let down = read.reach(read.body_of("down"));
    assert!(matches!(ir.expression(down[0]), Expression::Cast { to: ValueType::UnsignedInteger(8), .. }) && *ir.expression_type(down[0]) == ValueType::UnsignedInteger(8));
    assert!(down.iter().any(|e| matches!(ir.expression(*e), Expression::Method { method: ValueMethod::Floor, .. }) && *ir.expression_type(*e) == ValueType::F64));
    let up = read.reach(read.body_of("up"));
    assert!(matches!(ir.expression(up[0]), Expression::Cast { to: ValueType::F64, .. }) && *ir.expression_type(up[0]) == ValueType::F64);

    // The function signatures carry the integer types.
    let dw = ir.functions().find(|f| f.name() == "dithered_width").expect("dithered_width");
    assert_eq!(dw.params().iter().map(|p| p.value_type.clone()).collect::<Vec<_>>(), [ValueType::UnsignedInteger(12), ValueType::UnsignedInteger(3)]);
    assert_eq!(*dw.return_type(), ValueType::UnsignedInteger(9));
}

#[test]
fn integer_constants_fold() {
    // DIG-08 AC 2, re-pinned by P3.3 (EVAL-03 AC 4): the read of `N_PERIOD: u9 = 400` is the value its `const` fixed, 400 of
    // `u9`; a function body asks no known value, so `N_PERIOD - 1` is lowered as written over that value, `(400u9 - 1u9)`,
    // where it was folded to 399 before (and `400 - 4` to 396). A `const` folds: `LAST` is 399.
    let items = "const N_PERIOD: u9 = 400;\nconst DEAD_COUNTS: u9 = 4;\nconst E_MIN: i16 = -256;\nconst LAST: u9 = N_PERIOD - 1;\n\
                 fn last() -> u9 { N_PERIOD - 1 }\n\
                 fn last_known() -> u9 { LAST }\n\
                 fn wrap(count: u9) -> bool { count == N_PERIOD - 1 }\n\
                 fn tail(next: u9, off_at: u9) -> bool { next >= off_at + DEAD_COUNTS && next < N_PERIOD - DEAD_COUNTS }\n\
                 fn floor_e() -> i16 { E_MIN }\n\
                 fn widened() -> i32 { (N_PERIOD as i32) * 2 }";
    let src = ElaborationForms::reaching(items, &["last()", "last_known()", "wrap(3)", "tail(1, 2)", "floor_e()", "widened()"]);
    let ir = SourceElaboration::ir(&src, "Top");
    let read = Read { ir: &ir };
    let folded = |name: &str| {
        let body = read.body_of(name);
        (ir.expression(body).clone(), ir.expression_type(body).clone())
    };
    assert_eq!(folded("last_known"), (Expression::Integer(399), ValueType::UnsignedInteger(9)));
    assert!(read.function_text("last").contains("(400u9 - 1u9)"), "{}", read.function_text("last"));
    assert_eq!(folded("floor_e"), (Expression::Integer(-256), ValueType::Integer(16)));
    assert!(read.function_text("widened").contains("((400u9 as i32) * 2i32)"), "a cast of a constant is the run's: {}", read.function_text("widened"));
    assert!(read.function_text("wrap").contains("(count == (400u9 - 1u9))"), "{}", read.function_text("wrap"));
    let tail = read.function_text("tail");
    assert!(tail.contains("(next >= (off_at + 4u9))") && tail.contains("(next < (400u9 - 4u9))"), "{tail}");
}

/// A one-line function `fn name() -> T { e }` with its body moved into a `const` the function reads: the form whose value
/// elaboration knows (a `const` is a required position, P3.3), where a function body is lowered as written.
struct FoldedConstant;

impl FoldedConstant {
    /// `const NAME: T = e; fn name() -> T { NAME }` for `function`, `fn name() -> T { e }`.
    fn of(function: &str) -> String {
        let (head, body) = function.split_once(" { ").expect("a one-line function");
        let body = body.strip_suffix(" }").expect("a one-line function");
        let (name, ty) = head.trim_start_matches("fn ").split_once("() -> ").expect("a function of no parameter");
        let constant = name.to_uppercase();
        format!("const {constant}: {ty} = {body};\n{head} {{ {constant} }}")
    }
}

/// One folded case: the function, the type its result has, the value the specification gives
/// (with the rule), and the value the compiled code's integers give.
struct Fold {
    function: &'static str,
    value_type: ValueType,
    spec: i128,
    compiled: i128,
}

#[test]
fn folded_casts_shifts_and_sums_wrap_as_compiled_code_does() {
    let cases = [
        // G4: `as` from `f64` saturates to the target's range.
        Fold { function: "fn f0() -> u8 { 300.0 as u8 }", value_type: ValueType::UnsignedInteger(8), spec: 255, compiled: i128::from(UnsignedInteger::<8>::from_f64(300.0).get()) },
        // G4: NaN gives 0.
        Fold { function: "fn f1() -> u8 { (0.0 / 0.0) as u8 }", value_type: ValueType::UnsignedInteger(8), spec: 0, compiled: i128::from(UnsignedInteger::<8>::from_f64(f64::NAN).get()) },
        // G5: `<<` by the width or more gives 0.
        Fold { function: "fn f2() -> u8 { 1u8 << 9 }", value_type: ValueType::UnsignedInteger(8), spec: 0, compiled: i128::from((UnsignedInteger::<8>::new(1) << Integer::<32>::new(9)).get()) },
        // G5: a signed `>>` by the width or more gives the sign.
        Fold { function: "fn f3() -> i8 { -1i8 >> 9 }", value_type: ValueType::Integer(8), spec: -1, compiled: i128::from((Integer::<8>::new(-1) >> Integer::<32>::new(9)).get()) },
        // §1 rule 6: arithmetic wraps modulo 2^N.
        Fold { function: "fn f4() -> u9 { 511u9 + 1 }", value_type: ValueType::UnsignedInteger(9), spec: 0, compiled: i128::from((UnsignedInteger::<9>::new(511) + UnsignedInteger::<9>::new(1)).get()) },
        // G4 on a signed target, both ends, and truncation toward zero.
        Fold { function: "fn f5() -> i8 { -200.7 as i8 }", value_type: ValueType::Integer(8), spec: -128, compiled: i128::from(Integer::<8>::from_f64(-200.7).get()) },
        Fold { function: "fn f6() -> i8 { 126.9 as i8 }", value_type: ValueType::Integer(8), spec: 126, compiled: i128::from(Integer::<8>::from_f64(126.9).get()) },
        Fold { function: "fn f7() -> u8 { -3.9 as u8 }", value_type: ValueType::UnsignedInteger(8), spec: 0, compiled: i128::from(UnsignedInteger::<8>::from_f64(-3.9).get()) },
        // §1 rule 1: among integer types `as` truncates (300 mod 256) and extends by the sign.
        Fold { function: "fn f8() -> u8 { 300 as u8 }", value_type: ValueType::UnsignedInteger(8), spec: 44, compiled: i128::from(Integer::<32>::new(300).to_unsigned_integer::<8>().get()) },
        Fold { function: "fn f9() -> u16 { -1i8 as u16 }", value_type: ValueType::UnsignedInteger(16), spec: 65535, compiled: i128::from(Integer::<8>::new(-1).to_unsigned_integer::<16>().get()) },
        // §1 rule 6 in two's complement: -128 / -1 wraps to -128; `*` wraps.
        Fold { function: "fn f10() -> i8 { -128i8 / -1 }", value_type: ValueType::Integer(8), spec: -128, compiled: i128::from((Integer::<8>::new(-128) / Integer::<8>::new(-1)).get()) },
        Fold { function: "fn f11() -> u8 { 255u8 * 2 }", value_type: ValueType::UnsignedInteger(8), spec: 254, compiled: i128::from((UnsignedInteger::<8>::new(255) * UnsignedInteger::<8>::new(2)).get()) },
        // `%` keeps the dividend's sign, as in Rust; `!` and unary `-` wrap.
        Fold { function: "fn f12() -> i8 { -7i8 % 3 }", value_type: ValueType::Integer(8), spec: -1, compiled: i128::from((Integer::<8>::new(-7) % Integer::<8>::new(3)).get()) },
        Fold { function: "fn f13() -> u4 { !0u4 }", value_type: ValueType::UnsignedInteger(4), spec: 15, compiled: i128::from((!UnsignedInteger::<4>::new(0)).get()) },
        Fold { function: "fn f14() -> u4 { -1u4 }", value_type: ValueType::UnsignedInteger(4), spec: 15, compiled: i128::from((-UnsignedInteger::<4>::new(1)).get()) },
        // An unsigned `>>` by the width or more is 0; within the width it is logical.
        Fold { function: "fn f15() -> u8 { 128u8 >> 8 }", value_type: ValueType::UnsignedInteger(8), spec: 0, compiled: i128::from((UnsignedInteger::<8>::new(128) >> Integer::<32>::new(8)).get()) },
        Fold { function: "fn f16() -> i8 { -128i8 >> 7 }", value_type: ValueType::Integer(8), spec: -1, compiled: i128::from((Integer::<8>::new(-128) >> Integer::<32>::new(7)).get()) },
        // `clamp`, `min`, `max` of constants.
        Fold { function: "fn f17() -> i16 { 300i16.clamp(-256, 255) }", value_type: ValueType::Integer(16), spec: 255, compiled: i128::from(Integer::<16>::new(300).clamp(Integer::<16>::new(-256), Integer::<16>::new(255)).get()) },
    ];
    // Each case is evaluated where a known value is asked, a `const` (P3.3): `fn fk() -> T { e }` is read as
    // `const Fk: T = e; fn fk() -> T { Fk }`, so the function returns the value the `const` fixed.
    let items: Vec<String> = cases.iter().map(|c| FoldedConstant::of(c.function)).collect();
    let calls: Vec<String> = (0..cases.len()).map(|k| format!("f{k}()")).collect();
    let src = ElaborationForms::reaching(&items.join("\n"), &calls.iter().map(String::as_str).collect::<Vec<_>>());
    let ir = SourceElaboration::ir(&src, "Top");
    let read = Read { ir: &ir };
    for (k, case) in cases.iter().enumerate() {
        assert_eq!(case.spec, case.compiled, "{}: the compiled code's integers disagree with the specification", case.function);
        let body = read.body_of(&format!("f{k}"));
        assert_eq!((ir.expression(body).clone(), ir.expression_type(body).clone()), (Expression::Integer(case.spec), case.value_type.clone()), "{}", case.function);
    }
}

#[test]
fn a_constant_division_by_zero_is_e0104() {
    // DIG-08 AC 4, §1 rule 11: a panic while a const expression is evaluated is `E0104`. Re-pinned by P3.3 (EVAL-03 AC 4):
    // a function body is no const expression, so each failing form stands in a `const` the function reads.
    for (src, at) in [
        ("const K: u8 = 1 / 0;\nfn f() -> u8 { K }", "1 / 0"),
        ("const K: u8 = 7 % 0;\nfn f() -> u8 { K }", "7 % 0"),
        ("const Z: i8 = 0;\nconst K: i8 = 5i8 / Z;\nfn f() -> i8 { K }", "5i8 / Z"),
        ("const K: i16 = 3i16.clamp(2, 1);\nfn f() -> i16 { K }", "3i16.clamp(2, 1)"),
    ] {
        let src = ElaborationForms::reaching(src, &["f()"]);
        let err = SourceElaboration::run(&src, "Top").expect_err(at);
        assert_eq!(SourceElaboration::codes(&err), ["E0104"], "{at}");
        let span = err[0].diagnostic.span();
        assert_eq!(&src[span.start..span.end], at);
    }
    // A division in a function body is left to the run (§1 rule 11), its divisor a constant or not: it panics there (`E0105`)
    // only if the run reaches it.
    SourceElaboration::ir(&ElaborationForms::reaching("fn f(d: u8) -> u8 { 7 / d }", &["f(0)"]), "Top");
    SourceElaboration::ir(&ElaborationForms::reaching("fn f() -> u8 { 7 % 0 }\nfn g() -> i16 { 3i16.clamp(2, 1) }", &["f()", "g()"]), "Top");
}

#[test]
fn an_enum_is_its_tag_and_a_match_is_an_if_chain() {
    // DIG-08 AC 9 (the name is kept: msl-digital C72 cites it), §2 rule 5, CV-20 AC 4: the enum is an IR enum.
    let items = "#[derive(Repr, PartialEq)]\npub enum Mode { Off, SoftStart, Regulate, Hiccup }\n\
                 #[derive(Repr, PartialEq)]\npub enum Fault { Clear, OverCurrent, OverVoltage }\n\
                 fn hiccup() -> Mode { Mode::Hiccup }\n\
                 fn clear() -> Fault { Fault::Clear }\n\
                 fn warning(s: Severity) -> bool { s == Severity::Warning }\n\
                 fn next(m: Mode, ok: bool) -> Mode {\n\
                   match m {\n\
                     Mode::SoftStart | Mode::Regulate => Mode::Regulate,\n\
                     Mode::Off => if ok { Mode::SoftStart } else { Mode::Off },\n\
                     Mode::Hiccup => Mode::SoftStart,\n\
                   }\n\
                 }\n\
                 fn severe(f: Fault) -> Severity { match f { Fault::Clear => Severity::Info, _ => Severity::Error } }\n\
                 fn once(f: Fault) -> u8 { match severe(f) { Severity::Info => 0, Severity::Warning => 1, Severity::Error => 2 } }";
    let calls = ["hiccup()", "clear()", "warning(Severity::Warning)", "next(Mode::Off, true)", "once(Fault::Clear)"];
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &calls), "Top");
    let read = Read { ir: &ir };
    let function = |name: &str| ir.functions().find(|f| f.name() == name).unwrap_or_else(|| panic!("no {name}"));

    // §2 rule 5: an enum of `StandardValue` unit variants has a tag of `ceil(log2 StandardValue)` levels; a `match` is an `if`
    // chain that reads its scrutinee once. The enums are the buck's (examples/buck/src/supervisor.msl)
    // and the stdlib's `Severity` (std/io.msl). `Mode`, `Fault` and `Severity` are IR enums since composite-values T48: a function's result and
    // parameter have the enum's arena type, `Hiccup` is `VariantOf` its 4th variant (discriminant 3).
    let enum_named = |name: &str| ValueType::Enum(piperine_ir::IrTypeId(ir.types().iter().position(|t| t.name == name).unwrap_or_else(|| panic!("no type {name}")) as u32));
    assert_eq!(*function("hiccup").return_type(), enum_named("Mode"));
    assert!(matches!(ir.expression(read.body_of("hiccup")), Expression::VariantOf { variant: 3, fields, .. } if fields.is_empty()));
    assert_eq!(*function("clear").return_type(), enum_named("Fault"));
    assert!(matches!(ir.expression(read.body_of("clear")), Expression::VariantOf { variant: 0, fields, .. } if fields.is_empty()));
    assert_eq!(function("warning").params()[0].value_type, enum_named("Severity"));
    assert!(read.function_text("warning").contains("(s == (Severity::Warning() : t"), "{}", read.function_text("warning"));
    assert_eq!(function("next").params().iter().map(|p| p.value_type.clone()).collect::<Vec<_>>(), [enum_named("Mode"), ValueType::Bool]);

    // The arms in order, each a variant test; an or-pattern is `||`; the last
    // arm is the final `else`; a param is read where it is.
    let next = read.function_text("next");
    assert!(next.contains("if (matches!(m, Mode::SoftStart) || matches!(m, Mode::Regulate)) { (Mode::Regulate() : t"), "{next}");
    assert!(next.contains("else { if matches!(m, Mode::Off) {"), "{next}");
    // `_` is the final `else`.
    assert!(read.function_text("severe").contains("if matches!(f, Fault::Clear) { (Severity::Info() : t"), "{}", read.function_text("severe"));
    // A scrutinee that is not a plain read is bound to a local once, and read through it.
    let once = read.function_text("once");
    assert_eq!(once.matches("severe(f)").count(), 1, "{once}");
    assert!(once.contains("let match$0 = severe(f)"), "{once}");
    assert!(once.contains("if matches!(match$0, Severity::Info) { 0u8 } else { if matches!(match$0, Severity::Warning) { 1u8 } else { 2u8 } }"), "{once}");
    // An enum of one variant has a tag of no level and is an IR enum all the same: its value is the
    // variant (composite-values T48; it cannot be carried, the checker says so by name).
    let src = ElaborationForms::reaching("#[derive(Repr, PartialEq)]\npub enum One { Only }\nfn only() -> One { One::Only }", &["only()"]);
    let ir = SourceElaboration::ir(&src, "Top");
    assert!(ir.expressions().any(|e| matches!(e, Expression::VariantOf { variant: 0, fields, .. } if fields.is_empty())));
}

#[test]
fn an_option_is_a_flag_and_a_payload() {
    // DIG-08 AC 10, re-pinned by T250 (C148): an `Option<T>` is the ordinary IR enum through `Some`, `None`, `is_some`,
    // `is_none`, `unwrap_or`, `if let` and `match` (the name is kept: the plan of msl-digital cites it).
    // `supervise` holds `Supervisor`'s `fault_now` (examples/buck/src/supervisor.msl)
    let items = "#[derive(Repr, PartialEq)]\npub enum Fault { Clear, OverCurrent, OverVoltage }\n\
                 const OC_PERIODS: u4 = 8;\nconst OV_SAMPLES: u2 = 2;\n\
                 fn supervise(oc_n: u4, ov_n: u2) -> u8 {\n\
                   let fault_now = if oc_n >= OC_PERIODS { Some(Fault::OverCurrent) }\n\
                                   else if ov_n >= OV_SAMPLES { Some(Fault::OverVoltage) }\n\
                                   else { None };\n\
                   let latched = if let Some(f) = fault_now { f } else { Fault::Clear };\n\
                   let quiet = fault_now.is_none();\n\
                   let tripped = fault_now.is_some();\n\
                   let cause = fault_now.unwrap_or(Fault::Clear);\n\
                   let code: u8 = match fault_now { Some(Fault::OverCurrent) => 1, Some(f) => if f == latched { 2 } else { 3 }, None => 0 };\n\
                   if quiet && !tripped && cause == Fault::Clear { code } else { code + 1 }\n\
                 }\n\
                 fn literal() -> u8 { Some(3u8).unwrap_or(9) }\n\
                 fn pick(o: Option<u8>) -> u8 { o.unwrap_or(5) }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["supervise(0, 0)", "literal()", "pick(Some(2))"]), "Top");
    let text = ir.print_structural();
    let read = Read { ir: &ir };

    // Re-pinned by T250 (C148): an `Option` is the arena enum of `std/option.msl`, not a flag and a payload. A `let` of one is
    // one local of the enum; `Some`/`None` build its variants; `if let` and `match` test the variant and read `Some`'s field;
    // `is_some`, `is_none` and `unwrap_or` are calls of the MSL methods, as any method of a generic enum is.
    let supervise = read.function_text("supervise");
    let locals = PrintedLocals::locals_in(&supervise);
    // `Fault` is an IR enum: the payload is the enum, not its tag.
    let position = |name: &str| ir.types().iter().position(|t| t.name == name).unwrap_or_else(|| panic!("{name} is in the arena"));
    let (fault, option) = (format!("t{}", position("Fault")), format!("t{}", position("Option<Fault>")));
    for local in [format!("fault_now: {option}"), format!("f: {fault}"), format!("latched: {fault}"), "quiet: bool".to_string(), "tripped: bool".to_string(), format!("cause: {fault}")] {
        assert!(locals.contains(&local), "local {local} in:\n{supervise}");
    }
    assert!(!locals.iter().any(|local| local.contains(".is:") || local.contains(".val:")), "no local is half of a pair:\n{supervise}");
    let (over_current, over_voltage, clear) = (format!("(Fault::OverCurrent() : {fault})"), format!("(Fault::OverVoltage() : {fault})"), format!("(Fault::Clear() : {fault})"));
    let some = |value: &str| format!("(\"Option<Fault>\"::Some({value}) : {option})");
    let (is_some, payload) = ("matches!(fault_now, \"Option<Fault>\"::Some)".to_string(), format!("(fault_now as variant 1 .0 : {fault})"));
    for line in [
        format!("let fault_now = if (oc_n >= 8u4) {{ {} }} else {{ if (ov_n >= 2u2) {{ {} }} else {{ (\"Option<Fault>\"::None() : {option}) }} }}", some(&over_current), some(&over_voltage)),
        // `if let`: the variant decides, the binding reads `Some`'s field.
        format!("let latched = if {is_some} {{ let f = {payload}; f }} else {{ {clear} }}"),
        "let quiet = \"std::option::Option<T>.is_none::<Fault>\"(fault_now)".to_string(),
        "let tripped = \"std::option::Option<T>.is_some::<Fault>\"(fault_now)".to_string(),
        format!("let cause = \"std::option::Option<T>.unwrap_or::<Fault>\"(fault_now, {clear})"),
        // `match`: `Some(v)` tests the variant and the field for `v`, `Some(f)` binds the field, `None` is the last arm.
        format!("let code = if ({is_some} && matches!({payload}, Fault::OverCurrent)) {{ 1u8 }} else {{ if {is_some} {{ let f = {payload}; if (f == latched) {{ 2u8 }} else {{ 3u8 }} }} else {{ 0u8 }} }}"),
    ] {
        assert!(supervise.contains(&line), "`{line}` in:\n{supervise}");
    }

    // `unwrap_or` of a literal `Some` and of a param is the call of the method on the enum value.
    let literal = read.function_text("literal");
    assert!(literal.contains("\"std::option::Option<T>.unwrap_or::<u8>\"((\"Option<u8>\"::Some(3u8)"), "{literal}");
    let pick = read.function_text("pick");
    assert!(pick.contains("\"std::option::Option<T>.unwrap_or::<u8>\"(o, 5u8)"), "{pick}");
    assert!(!text.contains("flagged"), "no value type carries a flag:\n{text}");

    // The reaction form of `Supervisor` (supervisor.msl): `fault_now` is one local of the enum, and `if let Some(f) =
    // fault_now` tests its variant and reads its field.
    let spec = std::fs::read_to_string(format!("{}/../../examples/buck/src/spec.msl", env!("CARGO_MANIFEST_DIR"))).expect("spec.msl");
    let src = format!(
        "{spec}\n{}\n{}\n{}\n{}\n{}",
        BuckItems::buck_item("supervisor.msl", "pub enum Mode"),
        BuckItems::buck_item("supervisor.msl", "pub enum Fault"),
        BuckItems::buck_item("supervisor.msl", "pub fn in_window"),
        BuckItems::buck_item("supervisor.msl", "pub fn ovp_threshold"),
        BuckItems::buck_module("supervisor.msl", "Supervisor")
    );
    let ir = SourceElaboration::ir(&src, "Supervisor");
    let text = ir.print_structural();
    let locals = PrintedLocals::locals_in(&text);
    let position = |name: &str| ir.types().iter().position(|t| t.name == name).unwrap_or_else(|| panic!("{name} is in the arena"));
    let (mode, fault, option) = (position("Mode"), position("Fault"), position("Option<Fault>"));
    assert!(locals.contains(&format!("fault_now: t{option}")), "{text}");
    assert!(text.contains(&format!("if matches!(fault_now, \"Option<Fault>\"::Some) {{ let f = (fault_now as variant 1 .0 : t{fault}); mode <- (Mode::Hiccup() : t{mode}); fault <- f;")), "{text}");
}

#[test]
fn a_tuple_let_is_one_local_per_component() {
    // DIG-08 AC 11: `let (m, r) = (x, y);` is two locals, each typed by its own component.
    // `in_window` of the buck (examples/buck/src/supervisor.msl).
    let items = "pub fn in_window(meas: u10, reference: u10) -> bool {\n\
                   let (m, r) = (meas as u11, reference as u11);\n\
                   let half = r >> 4;\n\
                   m + half >= r && m <= r + half\n\
                 }\n\
                 fn mixed(u: u8) -> u8 { let (a, b) = (u, 1u8); a + b }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["in_window(1, 2)", "mixed(3)"]), "Top");
    let read = Read { ir: &ir };
    let window = read.function_text("in_window");
    assert!(window.contains("let m = (meas as u11)\n  let r = (reference as u11)"), "{window}");
    let locals = PrintedLocals::locals_in(&window);
    assert!(locals.contains(&"m: u11".to_string()) && locals.contains(&"r: u11".to_string()), "{window}");
    let mixed = read.function_text("mixed");
    let locals = PrintedLocals::locals_in(&mixed);
    assert!(locals.contains(&"a: u8".to_string()) && locals.contains(&"b: u8".to_string()), "each component has its own type:\n{mixed}");
}

#[test]
fn numeric_rows_lower_to_methods_and_checked_operations_to_pairs() {
    // CAT-01, CAT-02 (design C6): every f64 and integer row of Appendix H lowers to one
    // `Expr::Method` of its own, with the type H gives (`bool` for `is_nan`, `is_finite`,
    // `is_infinite`, the receiver's otherwise); `exp`, `ln`, `sqrt`, `abs` of an `f64` are methods
    // too. `checked_op(a, b)` is `Some(a op b)` when `!op_overflows(a, b)`, else `None`:
    // re-pinned by T250 (C148), the `Option` is the arena enum, no pair (the name is kept as the plans cite it).
    let items = "fn real(x: f64, y: f64) -> f64 {\n\
                   let a = x.sin() + x.cos() + x.tan() + x.asin() + x.acos() + x.atan() + x.atan2(y) + x.sinh() + x.cosh() + x.tanh();\n\
                   let b = x.powf(y) + x.powi(3) + x.log10() + x.log2() + x.ceil() + x.round() + x.trunc() + x.fract() + x.signum() + x.rem_euclid(y) + x.hypot(y);\n\
                   let c = x.exp() + x.ln() + x.sqrt() + x.abs() + x.floor();\n\
                   let d = x.is_nan() || x.is_finite() || x.is_infinite();\n\
                   if d { a + b + c } else { 0.0 }\n\
                 }\n\
                 fn whole(k: i8, u: u8) -> i8 {\n\
                   let a = k.abs() + k.signum() + k.pow(2) + k.rem_euclid(3) + k.saturating_add(1) + k.saturating_sub(1) + k.saturating_mul(2);\n\
                   let b = u.pow(2) + u.rem_euclid(3) + u.saturating_add(1);\n\
                   a + (b as i8)\n\
                 }\n\
                 fn checked(a: u8, b: u8) -> u8 { let s = a.checked_add(b); let d = a.checked_sub(b); let m = a.checked_mul(b); s.unwrap_or(0) + d.unwrap_or(1) + m.unwrap_or(2) }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["real(1.0, 2.0)", "whole(1, 2)", "checked(1, 2)"]), "Top");
    let text = ir.print_structural();
    let option = format!("t{}", ir.types().iter().position(|t| t.path == "std::option::Option<u8>").unwrap_or_else(|| panic!("`Option<u8>` is in the arena:\n{text}")));
    let read = Read { ir: &ir };
    let methods = |name: &str| -> Vec<(ValueMethod, ValueType)> {
        let mut found: Vec<(ValueMethod, ValueType)> = read.reach(read.body_of(name)).into_iter().filter_map(|e| if let Expression::Method { method, .. } = ir.expression(e) { Some((*method, ir.expression_type(e).clone())) } else { None }).collect();
        found.sort_by_key(|(m, _)| m.name());
        found
    };
    use ValueMethod::*;
    let real: Vec<ValueMethod> = methods("real").into_iter().map(|(m, _)| m).collect();
    let mut want: Vec<ValueMethod> = vec![Sin, Cos, Tan, Asin, Acos, Atan, Atan2, Sinh, Cosh, Tanh, Powf, Powi, Log10, Log2, Ceil, Round, Trunc, Fract, Signum, RemEuclid, Hypot, Floor, IsNan, IsFinite, IsInfinite, Exp, Ln, Sqrt, Abs];
    want.sort_by_key(|m| m.name());
    assert_eq!(real, want);
    for (method, ty) in methods("real") {
        let expected = if matches!(method, IsNan | IsFinite | IsInfinite) { ValueType::Bool } else { ValueType::F64 };
        assert_eq!(ty, expected, "{}", method.name());
    }
    let real_text = read.function_text("real");
    for call in ["x.sin()", "x.atan2(y)", "x.powi(3i32)", "x.rem_euclid(y)", "x.is_nan()"] {
        assert!(real_text.contains(call), "`{call}` in:\n{real_text}");
    }
    assert!(read.reach(read.body_of("real")).iter().any(|e| matches!(ir.expression(*e), Expression::Method { method: ValueMethod::Exp, .. })), "`exp` is a method");
    assert!(real_text.contains("x.exp()"), "`exp` prints as a method:\n{real_text}");

    let whole: Vec<ValueMethod> = methods("whole").into_iter().map(|(m, _)| m).collect();
    let mut want: Vec<ValueMethod> = vec![Abs, Signum, Pow, RemEuclid, SaturatingAdd, SaturatingSub, SaturatingMul, Pow, RemEuclid, SaturatingAdd];
    want.sort_by_key(|m| m.name());
    assert_eq!(whole, want);
    let whole_text = read.function_text("whole");
    assert!(whole_text.contains("k.abs()") && whole_text.contains("k.pow(2u32)") && whole_text.contains("u.saturating_add(1u8)"), "{whole_text}");

    // `checked_op`: `Some` of the wrapping operation when it does not overflow, else `None`.
    let checked = read.function_text("checked");
    for (local, overflows, operation) in [("s", "add", "+"), ("d", "sub", "-"), ("m", "mul", "*")] {
        let line = format!("let {local} = if (!a.{overflows}_overflows(b)) {{ (\"Option<u8>\"::Some((a {operation} b)) : {option}) }} else {{ (\"Option<u8>\"::None() : {option}) }}");
        assert!(checked.contains(&line), "`{line}` in:\n{checked}");
    }
    let overflows: Vec<(ValueMethod, ValueType)> = methods("checked");
    assert_eq!(overflows.iter().map(|(m, _)| *m).collect::<Vec<_>>(), [AddOverflows, MulOverflows, SubOverflows]);
    assert!(overflows.iter().all(|(_, ty)| *ty == ValueType::Bool));

    // Over constants, in a `const` (a required position, P3.3), the rows fold at elaboration with the values the spec states
    // (CAT-02 AC 2, 3, 6): `pow` and `abs` wrap, `saturating_*` clamp, `signum` and `rem_euclid` follow Rust.
    let folded = ["fn k0() -> u8 { 2u8.pow(9) }", "fn k1() -> u8 { 250u8.saturating_add(10) }", "fn k2() -> i8 { (-100i8).saturating_sub(100) }",
                  "fn k3() -> i8 { (-128i8).abs() }", "fn k4() -> i8 { (-5i8).signum() }", "fn k5() -> i8 { (-7i8).rem_euclid(3) }", "fn k6() -> u8 { 16u8.saturating_mul(16) }"]
        .map(FoldedConstant::of).join("\n");
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(&folded, &["k0()", "k1()", "k2()", "k3()", "k4()", "k5()", "k6()"]), "Top");
    let read = Read { ir: &ir };
    for (k, want, ty) in [(0, 0, ValueType::UnsignedInteger(8)), (1, 255, ValueType::UnsignedInteger(8)), (2, -128, ValueType::Integer(8)), (3, -128, ValueType::Integer(8)), (4, -1, ValueType::Integer(8)), (5, 2, ValueType::Integer(8)), (6, 255, ValueType::UnsignedInteger(8))] {
        let body = read.body_of(&format!("k{k}"));
        assert_eq!((ir.expression(body).clone(), ir.expression_type(body).clone()), (Expression::Integer(want), ty), "k{k}");
    }
    // A constant `rem_euclid` by zero is a panic while a const expression is evaluated (`E0104`); in a function body it is
    // the run's panic (`E0105`), and elaboration lowers it as written.
    let err = SourceElaboration::run(&ElaborationForms::reaching(&FoldedConstant::of("fn f() -> u8 { 7u8.rem_euclid(0) }"), &["f()"]), "Top").expect_err("rem_euclid by zero");
    assert_eq!(SourceElaboration::codes(&err), ["E0104"]);
    SourceElaboration::ir(&ElaborationForms::reaching("fn f() -> u8 { 7u8.rem_euclid(0) }", &["f()"]), "Top");
}

#[test]
fn the_surveyed_methods_fold_over_constants() {
    // NAME-07: H.1 rules 9 to 13 over narrow integer constants, on the pattern of the receiver's width (the floats and the
    // wide integers fold in `number_widths`).
    let integers: [(&str, &str, i128); 12] = [
        ("u8", "3u8.abs_diff(250)", 247),
        ("u8", "(-128i8).abs_diff(127)", 255),
        ("i8", "127i8.wrapping_add(1)", -128),
        ("u8", "16u8.wrapping_mul(17)", 16),
        ("u32", "22u8.leading_zeros()", 3),
        ("u32", "0u8.trailing_zeros()", 8),
        ("u32", "(-1i8).count_ones()", 8),
        ("u8", "129u8.rotate_left(1)", 3),
        ("u8", "129u8.rotate_right(9)", 192),
        ("i8", "(-7i8).div_euclid(2)", -4),
        ("i8", "(-128i8).div_euclid(-1)", -128),
        ("u8", "7u8.div_euclid(2)", 3),
    ];
    let mut source = String::new();
    for (index, (ty, call, _)) in integers.iter().enumerate() {
        // in a `const`, a required position, the call folds (P3.3)
        source.push_str(&format!("{}\n", FoldedConstant::of(&format!("fn k{index}() -> {ty} {{ {call} }}"))));
    }
    let calls: Vec<String> = (0..integers.len()).map(|index| format!("k{index}()")).collect();
    let calls: Vec<&str> = calls.iter().map(String::as_str).collect();
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(&source, &calls), "Top");
    let read = Read { ir: &ir };
    for (index, (_, call, want)) in integers.iter().enumerate() {
        assert_eq!(ir.expression(read.body_of(&format!("k{index}"))).clone(), Expression::Integer(*want), "{call}");
    }
    let err = SourceElaboration::run(&ElaborationForms::reaching(&FoldedConstant::of("fn f() -> u8 { 7u8.div_euclid(0) }"), &["f()"]), "Top").expect_err("div_euclid by zero");
    assert_eq!(SourceElaboration::codes(&err), ["E0104"]);
    // in a function body it is the run's panic (`E0105`): elaboration lowers it as written
    SourceElaboration::ir(&ElaborationForms::reaching("fn f() -> u8 { 7u8.div_euclid(0) }", &["f()"]), "Top");
}

#[test]
fn a_row_that_takes_an_fn_runs_a_functions_name_or_a_closure_variable_as_a_closure_literal() {
    // §3.8.6, Appendix H: `F: Fn(T) -> U` admits a closure, a function's name and a closure variable, so the rows of
    // `Option`, `bool` and the iterators do. A literal is inlined; anything else is called as a function value, and no
    // closure literal is needed.
    let shared = "fn inc(v: u8) -> u8 { v + 1 }\nfn nine() -> u8 { 9 }\nfn small(v: u8) -> bool { v < 3 }\n";
    for (item, call) in [
        ("fn viamap(c: u8) -> u8 { let o = if c > 1 { Some(c) } else { None }; let m = o.map(inc); m.unwrap_or(0) }", "viamap(2)"),
        ("fn viavar(c: u8) -> u8 { let g = |v: u8| v + 2; let o = if c > 1 { Some(c) } else { None }; let m = o.map(g); m.unwrap_or(0) }", "viavar(2)"),
        ("fn viaelse(c: u8) -> u8 { let o = if c > 1 { Some(c) } else { None }; o.unwrap_or_else(nine) }", "viaelse(2)"),
        ("fn viathen(c: u8) -> u8 { let t = (c > 1).then(nine); t.unwrap_or(0) }", "viathen(2)"),
        ("fn viafilter(a: [u8; 3]) -> usize { a.iter().filter(small).map(inc).count() }", "viafilter([1, 2, 3])"),
        ("fn viafold(a: [u8; 3]) -> u8 { let step = |acc: u8, x: u8| acc + x; a.iter().fold(0, step) }", "viafold([1, 2, 3])"),
        ("fn viaany(a: [u8; 3]) -> bool { a.iter().any(small) && a.iter().all(small) }", "viaany([1, 2, 3])"),
    ] {
        let source = ElaborationForms::reaching(&format!("{shared}{item}"), &[call]);
        if let Err(refused) = SourceElaboration::run(&source, "Top") {
            panic!("{call}: {}\n{source}", SourceElaboration::codes(&refused).join(", "));
        }
    }
}

#[test]
fn a_str_the_run_chooses_is_read_by_panic_expect_and_a_comparison() {
    // CAT-03 AC 8 and §1.2.9 (T755): a `str` is a value. One elaboration knows is written where it stands (the text of the
    // design's table); one the run chooses is read from that table by the message of `panic`, and by the ordering
    // comparisons. `Option::expect` left the library (CHK-01 AC 6).
    let read = ElaborationForms::reaching("fn why() -> str { \"it is there\" }\nfn f(c: bool) -> u8 { if c { 1 } else { panic(why()) } }", &["f(true)"]);
    let ir = SourceElaboration::ir(&read, "Top");
    let read = Read { ir: &ir };
    let written: Vec<Option<&str>> = read
        .reach_through_calls(read.body_of("f"))
        .into_iter()
        .filter_map(|e| match ir.expression(e) { Expression::Panic { message, .. } => Some(match ir.expression(*message) { Expression::Integer(index) => ir.text(u32::try_from(*index).expect("an index")), _ => None }), _ => None })
        .collect();
    assert_eq!(written, [Some("it is there")], "{ir}");
    let items = "fn pick(c: bool) -> str { if c { \"b\" } else { \"a\" } }\n\
                 fn failed(c: bool) -> u8 { if c { panic(pick(c)) } else { 1 } }\n\
                 fn ordered(c: bool) -> bool { pick(c) < \"b\" }\n\
                 fn same(c: bool) -> bool { let w = pick(c); w == \"a\" }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["failed(false)", "ordered(true)", "same(true)"]), "Top");
    assert_eq!(ir.check(), vec![], "{ir}");
    let read = Read { ir: &ir };
    {
        let name = "failed";
        let reached = read.reach_through_calls(read.body_of(name));
        let messages: Vec<ValueType> = reached.iter().filter_map(|e| match ir.expression(*e) { Expression::Panic { message, .. } => Some(ir.expression_type(*message).clone()), _ => None }).collect();
        assert_eq!(messages, [ValueType::Text], "`{name}` panics with a `str` of the run:\n{}", read.function_text(name));
    }
    for (name, operator) in [("ordered", BinaryOp::LessThan), ("same", BinaryOp::Eq)] {
        let compared: Vec<ValueType> = read
            .reach_through_calls(read.body_of(name))
            .into_iter()
            .filter_map(|e| match ir.expression(e) { Expression::Binary { operator: found, left, .. } if *found == operator => Some(ir.expression_type(*left).clone()), _ => None })
            .collect();
        assert_eq!(compared, [ValueType::Text], "`{name}` compares two `str` of the run:\n{}", read.function_text(name));
    }
}

#[test]
fn a_panic_takes_the_type_of_its_position() {
    // T754, §1 rule 11: `panic` gives no value, so a branch of an `if`, an arm of a `match` and a whole body that end in it
    // check, and each is one IR form of the type of its position (§1.5.16), its message the text of the design's table.
    let items = "fn a(c: bool) -> u8 { if c { 1 } else { panic(\"low\") } }\nfn b(o: Option<u8>) -> u8 { match o { Some(x) => x, None => panic(\"none\") } }\nfn d() -> u8 { panic(\"always\") }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["a(true)", "b(Some(1))", "d()"]), "Top");
    assert_eq!(ir.check(), vec![], "{ir}");
    let read = Read { ir: &ir };
    for (name, text) in [("a", "low"), ("b", "none"), ("d", "always")] {
        let panics: Vec<(ValueType, Option<String>)> = read
            .reach_through_calls(read.body_of(name))
            .into_iter()
            .filter_map(|e| match ir.expression(e) {
                Expression::Panic { message, .. } => {
                    let written = match ir.expression(*message) {
                        Expression::Integer(index) => ir.text(u32::try_from(*index).expect("an index")).map(str::to_string),
                        _ => None,
                    };
                    Some((ir.expression_type(e).clone(), written))
                }
                _ => None,
            })
            .collect();
        assert_eq!(panics, [(ValueType::UnsignedInteger(8), Some(text.to_string()))], "`{name}`:\n{}", read.function_text(name));
    }
}

#[test]
fn a_panic_on_a_path_that_runs_at_elaboration_is_e0104_with_its_text() {
    // T754, §1 rule 11: the path a const expression takes runs at elaboration, so its panic is `E0104` naming the text; the
    // path it does not take does not run.
    let items = "fn pick(c: bool) -> u8 { if c { 1 } else { panic(\"no such case\") } }\nconst K: u8 = pick(false);\nfn f() -> u8 { K }";
    let err = SourceElaboration::run(&ElaborationForms::reaching(&items, &["f()"]), "Top").expect_err("a panic in a const");
    assert_eq!(SourceElaboration::codes(&err), ["E0104"], "{items}");
    assert!(err[0].diagnostic.message.contains("no such case"), "{}", err[0].diagnostic.message);
    let taken = items.replace("pick(false)", "pick(true)");
    SourceElaboration::ir(&ElaborationForms::reaching(&taken, &["f()"]), "Top");
}

#[test]
fn option_rows_lower_on_the_pair() {
    // CAT-03, as H.4 and C148 amend it (T250; the name is the one msl-fixes cites): an `Option` is the arena enum `std`
    // declares, and its rows run their MSL bodies, each a `match` over the variant. `unwrap` is the IR's
    // `Unwrap` of `Some`'s payload with the message of the panic; `unwrap_or_else`, `map`, `and_then`, `or`, `then` and
    // `then_some` build and test the enum's variants. A closure given to a row is an argument of the row's instance, as a
    // closure given to any generic function is (§3.8.6): it is no longer inlined into a pair.
    let some = "let o = if c > 1 { Some(x) } else { None };";
    let items = format!(
        "fn unw(c: u8, x: u8) -> u8 {{ {some} o.unwrap() }}\n\
         fn els(c: u8, x: u8) -> u8 {{ {some} o.unwrap_or_else(|| 9) }}\n\
         fn mp(c: u8, x: u8) -> u8 {{ {some} let m = o.map(|v| v + 1); m.unwrap_or(0) }}\n\
         fn chain(c: u8, x: u8) -> u8 {{ {some} let m = o.and_then(|v| if v > 3 {{ Some(v) }} else {{ None }}); m.unwrap_or(0) }}\n\
         fn orr(c: u8, x: u8) -> u8 {{ {some} let p = if c > 5 {{ Some(x) }} else {{ None }}; let m = o.or(p); m.unwrap_or(0) }}\n\
         fn th(c: u8) -> u8 {{ let t = (c > 1).then(|| 7u8); let s = (c > 2).then_some(5u8); t.unwrap_or(0) + s.unwrap_or(0) }}"
    );
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(&items, &["unw(2, 1)", "els(2, 1)", "mp(2, 1)", "chain(2, 1)", "orr(2, 1)", "th(2)"]), "Top");
    assert_eq!(ir.check(), vec![], "{ir}");
    let text = ir.print_structural();
    for (row, closure) in [("unwrap_or_else::<u8, closure$els$0>\"(o, || 9u8)", "els"), ("map::<u8, u8, closure$mp$0>\"(o, |v| (v + 1u8))", "mp"), ("and_then::<u8, u8, closure$chain$0>\"(o, |v| if", "chain")] {
        assert!(text.contains(&format!("\"std::option::Option<T>.{row}")), "`{closure}` gives its closure to the row:\n{text}");
    }
    let read = Read { ir: &ir };

    // `unwrap`: an `Unwrap` of `Some`'s payload, with the text of its panic
    let unwraps: Vec<String> = read.reach(read.body_of("unw")).into_iter().filter_map(|e| if let Expression::Unwrap { message, .. } = ir.expression(e) { Some(message.clone()) } else { None }).collect();
    assert_eq!(unwraps, ["called `Option::unwrap()` on a `None` value"]);

    // every other row builds the enum's variants and tests them, in its body as `std` writes it or, for `then` and
    // `then_some`, as the intrinsic producer builds `Some` or `None`
    for name in ["els", "mp", "chain", "orr", "th"] {
        let reached = read.reach_through_calls(read.body_of(name));
        let built = reached.iter().any(|e| matches!(ir.expression(*e), Expression::VariantOf { .. }));
        let tested = reached.iter().any(|e| matches!(ir.expression(*e), Expression::IsVariant { .. } | Expression::Dispatch { .. }));
        assert!(built && tested, "`{name}` builds and tests the variants of `Option`:\n{}", read.function_text(name));
    }
}

#[test]
fn a_const_reading_a_run_value_is_e0188() {
    // §3.9.2: the initializer of a `const` that is not a const expression is `E0188` naming the
    // `const`; a `const` without a value outside a trait is the same code. A `const` that calls a function reading the
    // environment, which only a run gives, was `E0188` here, then `E0122` at the checker (params-and-io T36); since
    // spec-closure T213 it is the code of its position, the initializer of a `const` (Appendix B.2.1, row 1): `E0188` at the
    // checker, the message naming the chain (`h`, then `now`), and the evaluator is not reached.
    // (`temperature()` is constant during an analysis, so a function that reads only it is pure: generics D13 amended,
    // the §3 table; a `const` over it is the evaluator's `E0188`, as before)
    let pure = ElaborationForms::reaching("fn h() -> f64 { temperature().unwrap_or(1.0) }\nconst K: f64 = h();", &["K"]);
    let err = SourceElaboration::run(&pure, "Top").expect_err("a const reading the environment");
    assert_eq!(SourceElaboration::codes(&err), ["E0188"], "{pure}");
    let src = ElaborationForms::reaching("fn h() -> f64 { now() }\nconst K: f64 = h();", &["K"]);
    let err = SourceElaboration::run(&src, "Top").expect_err("a const calling a solve-reading function");
    assert_eq!(SourceElaboration::codes(&err), ["E0188"], "{src}");
    assert!(err[0].diagnostic.message.contains("`h`") && err[0].diagnostic.message.contains("`now`") && !err[0].diagnostic.message.contains("solve-reading"), "{}", err[0].diagnostic.message);
    let src = ElaborationForms::reaching("const K: u8;", &["K"]);
    let err = SourceElaboration::run(&src, "Top").expect_err("has no value");
    assert_eq!(SourceElaboration::codes(&err), ["E0188"], "{src}");
    assert!(err[0].diagnostic.message.contains("`K`") && err[0].diagnostic.message.contains("has no value"), "{}", err[0].diagnostic.message);
}

#[test]
fn a_const_that_depends_on_itself_is_e0188() {
    // §3.9.2: a constant that depends on itself, directly or through another `const`, is `E0188`.
    for src in ["const K: u8 = K + 1;\nfn f() -> u8 { K }", "const A: u8 = B;\nconst B: u8 = A;\nfn f() -> u8 { A }"] {
        let src = ElaborationForms::reaching(src, &["f()"]);
        let err = SourceElaboration::run(&src, "Top").expect_err("a cycle");
        assert_eq!(SourceElaboration::codes(&err), ["E0188"], "{src}");
        assert!(err[0].diagnostic.message.contains("depends on itself"), "{}", err[0].diagnostic.message);
    }
}

#[test]
fn name07_ac5_two_str_values_compared_order_them_lexicographically() {
    // NAME-07 AC 5 (T178, H.8 rule 3): `<`, `<=`, `>` and `>=` on two `str` order them lexicographically by code point, known at
    // elaboration: the prefix is the lesser, `"B"` (66) is before `"a"` (97), and a longer common prefix does not outweigh a later
    // difference
    let cases = [("\"abc\" < \"abd\"", true), ("\"abd\" < \"abc\"", false), ("\"ab\" < \"abc\"", true), ("\"B\" < \"a\"", true), ("\"abc\" <= \"abc\"", true), ("\"b\" > \"abc\"", true), ("\"abc\" > \"b\"", false), ("\"a\" >= \"b\"", false), ("\"é\" > \"z\"", true)];
    for (written, expected) in cases {
        let items = format!("fn pick() -> bool {{ {written} }}");
        let ir = SourceElaboration::ir(&ElaborationForms::reaching(&items, &["pick()"]), "Top");
        let text = piperine_language_fixtures::elaboration_forms::IrReading::function_text(&ir, "pick");
        assert!(text.contains(&format!("{expected}")), "`{written}` is {expected} in:\n{text}");
    }
}

#[test]
fn name09_ac1_resolve_min_max_bits_integer_types_epsilon() {
    // NAME-09 AC 1, §1.1.9: `u8::MAX`, `i8::MIN`, `u16::BITS` and `f64::EPSILON` resolve to the constant of the `impl` of the
    // type, each at its own width (`MIN` and `MAX` of a signed type are the wrapping shifts, `BITS` is the width), in a `fn`
    // written before and after the `const` that reads one, and a trait's constant through the type (`u8::ZERO`) with them.
    let items = "fn width() -> u32 { u16::BITS }\nconst TOP: u8 = u8::MAX;\nfn top() -> u8 { TOP }\n\
                 fn low() -> i8 { i8::MIN }\nfn high() -> i8 { i8::MAX }\nfn low16() -> i16 { i16::MIN }\nfn high16() -> i16 { i16::MAX }\n\
                 fn low64() -> i64 { i64::MIN }\nfn top4() -> u4 { u4::MAX }\nfn least() -> u8 { u8::MIN }\nfn zero() -> u8 { u8::ZERO }\n\
                 fn epsilon() -> f64 { f64::EPSILON }\nfn epsilon32() -> f32 { f32::EPSILON }";
    let src = ElaborationForms::reaching(items, &["width()", "top()", "low()", "high()", "low16()", "high16()", "low64()", "top4()", "least()", "zero()", "epsilon()", "epsilon32()"]);
    let ir = SourceElaboration::ir(&src, "Top");
    let read = Read { ir: &ir };
    let folded = |name: &str| {
        let body = read.body_of(name);
        (ir.expression(body).clone(), ir.expression_type(body).clone())
    };
    assert_eq!(folded("width"), (Expression::Integer(16), ValueType::UnsignedInteger(32)));
    assert_eq!(folded("top"), (Expression::Integer(255), ValueType::UnsignedInteger(8)));
    assert_eq!(folded("low"), (Expression::Integer(-128), ValueType::Integer(8)));
    assert_eq!(folded("high"), (Expression::Integer(127), ValueType::Integer(8)));
    assert_eq!(folded("low16"), (Expression::Integer(-32768), ValueType::Integer(16)));
    assert_eq!(folded("high16"), (Expression::Integer(32767), ValueType::Integer(16)));
    assert_eq!(folded("low64"), (Expression::Integer(i128::from(i64::MIN)), ValueType::Integer(64)));
    assert_eq!(folded("top4"), (Expression::Integer(15), ValueType::UnsignedInteger(4)));
    assert_eq!(folded("least"), (Expression::Integer(0), ValueType::UnsignedInteger(8)));
    assert_eq!(folded("zero"), (Expression::Integer(0), ValueType::UnsignedInteger(8)));
    assert_eq!(folded("epsilon").0, Expression::Real(piperine_ir::IrReal::new(f64::EPSILON)), "f64::EPSILON is 2^-52, not the `f16` one");
    assert_eq!(folded("epsilon32").0, Expression::FloatBits(u128::from(1.1920929e-7_f32.to_bits())));
}

#[test]
fn the_least_and_the_greatest_value_of_a_signed_type_exist_at_every_width() {
    // H.1, §1.1.2: an `i1` holds -1 and 0, and an `i100` is wider than any machine integer
    let items = "fn low() -> i1 { i1::MIN }\nfn high() -> i1 { i1::MAX }\nfn low2() -> i2 { i2::MIN }\nfn high2() -> i2 { i2::MAX }\nfn low100() -> i100 { i100::MIN }\nfn high100() -> i100 { i100::MAX }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["low()", "high()", "low2()", "high2()", "low100()", "high100()"]), "Top");
    let read = Read { ir: &ir };
    for (name, value, width) in [("low", -1, 1), ("high", 0, 1), ("low2", -2, 2), ("high2", 1, 2), ("low100", -(1 << 99), 100), ("high100", (1 << 99) - 1, 100)] {
        let body = read.body_of(name);
        assert_eq!(ir.expression_type(body), &ValueType::Integer(width), "{name}");
        // a constant wider than 64 bits is an entry of the table of wide constants, its limbs the least first
        match ir.expression(body) {
            Expression::Wide(id) => assert_eq!((width > 64, &ir.wide(*id).limbs), (true, &vec![value as u64, (value >> 64) as u64]), "{name}"),
            held => assert_eq!((width > 64, held), (false, &Expression::Integer(value)), "{name}"),
        }
    }
}

#[test]
fn name09_a_type_without_the_constant_is_refused_by_name() {
    // §1.1.9 Resolution: a constant read through `T` that `T` does not have is `E0161`, never a zero.
    let src = ElaborationForms::reaching("fn f() -> u8 { u8::NOPE }", &["f()"]);
    let err = SourceElaboration::run(&src, "Top").expect_err("no such constant");
    assert_eq!(SourceElaboration::codes(&err), ["E0161"], "{src}");
    assert!(err[0].diagnostic.message.contains("`NOPE`"), "{}", err[0].diagnostic.message);
}

#[test]
fn name08_ac2_unit_equals_unit_is_true() {
    // NAME-08 AC 2, H.8 rule 7: `()` implements `PartialEq`, so `() == ()` is `true` and `() != ()` is `false`, written directly
    // and through a bound (`T: PartialEq` met by `()`), in a `fn` written before and after the one that calls it.
    let items = "fn same() -> bool { () == () }\nfn other() -> bool { () != () }\nfn through() -> bool { equal((), ()) }\nfn equal<T: PartialEq>(a: T, b: T) -> bool { a == b }\nfn pair() -> bool { equal(((), 1u8), ((), 1u8)) }";
    let src = ElaborationForms::reaching(items, &["same()", "other()", "through()", "pair()"]);
    let ir = SourceElaboration::ir(&src, "Top");
    let read = Read { ir: &ir };
    // the comparison of two `()` is the one `==` of the IR over two `()` literals, typed `bool`: the value of each, `true` for `==`
    // and `false` for `!=` and through the bound, is the run's (the transpiler compares the two values of width 0), which the
    // probe of this task read as 5 and 7 in a source voltage
    for (name, operator) in [("same", BinaryOp::Eq), ("other", BinaryOp::Ne)] {
        let body = read.body_of(name);
        let Expression::Binary { operator: found, left, right } = ir.expression(body).clone() else { panic!("{name}: a comparison, found {:?}", ir.expression(body)) };
        assert_eq!(found, operator, "{name}");
        assert_eq!((ir.expression(left).clone(), ir.expression(right).clone()), (Expression::Unit, Expression::Unit), "{name}");
        assert_eq!(ir.expression_type(body).clone(), ValueType::Bool, "{name}");
    }
}

/// `UInt::<N>::MAX`, `Int::<N>::MAX`, `Int::<N>::MIN` and `UInt::<N>::BITS` read in a function generic over `N` (H.1, §3.8.3) give
/// the constants of the instance's width: `wide(3u4) + 100 wide(1u10)` is `15 + 4 + 100 (1023 + 10)` = 103 319 and
/// `signed(1i8) + 1000 signed(1i4)` is `127 - 128 + 1000 (7 - 8)` = -1 001. The param value folds to their sum, 102 318, and an analog body
/// lowers each instance with its own constants.
#[test]
fn a_constant_of_a_generic_width_reads_its_instance() {
    let items = "fn wide<const N: usize>(a: UInt<N>) -> f64 { UInt::<N>::MAX as f64 + UInt::<N>::BITS as f64 }\n\
                 fn signed<const N: usize>(a: Int<N>) -> f64 { Int::<N>::MAX as f64 + Int::<N>::MIN as f64 }";
    let call = "wide(3u4) + 100.0 * wide(1u10) + signed(1i8) + 1000.0 * signed(1i4)";
    for (position, source) in super::control::ThreePositions::sources(items, call) {
        let ir = SourceElaboration::run(&source, "Top").unwrap_or_else(|refused| panic!("{position}: {refused:?}"));
        if position == "a param value" {
            let values: Vec<String> = ir.instance_at("Top.s").expect("the instance").params().iter().map(|value| value.to_string()).collect();
            assert_eq!(values, ["102318.0"], "{position}");
            continue;
        }
        let text = ir.print_structural();
        for (instance, tail) in [("wide::<4>", "((15u4 as f64) + (4u32 as f64))"), ("wide::<10>", "((1023u10 as f64) + (10u32 as f64))"), ("signed::<8>", "((127i8 as f64) + (-128i8 as f64))"), ("signed::<4>", "((7i4 as f64) + (-8i4 as f64))")] {
            let body: Vec<&str> = text.lines().skip_while(|line| !line.starts_with(&format!("fn \"{instance}\"("))).skip(1).take_while(|line| line.starts_with("  ")).collect();
            assert_eq!(body.last().map(|line| line.trim()), Some(tail), "{position}: `{instance}`: {text}");
        }
    }
}

#[test]
fn eval01_ac2_i_x_evaluated_index_evaluated_once_printer() {
    // EVAL-01 AC 2 (§1.5.12): `a[i] += x` evaluates the index `i` once; the IR holds it once and the Rust the printer writes
    // computes it once, whatever the index is (a call, a read of the array itself)
    let items = "fn pick(k: u8) -> u8 { k % 3 }\n\
                 fn bump(a: [u8; 3], k: u8) -> [u8; 3] { let b = a; b[pick(k)] += 1; b }\n\
                 fn through(a: [u8; 3]) -> [u8; 3] { let b = a; b[b[0] as u8 % 3] += b[1]; b }\n\
                 fn deep(a: [[u8; 3]; 3], k: u8, j: u8) -> [[u8; 3]; 3] { let b = a; b[pick(k)][j % 3] *= 3; b }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["bump([1, 2, 3], 4)", "through([1, 2, 3])", "deep([[1, 2, 3], [4, 5, 6], [7, 8, 9]], 4, 1)"]), "Top");
    let text = ir.print_structural();
    assert_eq!(text.matches("pick(").count(), 1 + 1 + 1, "the IR calls `pick` once in `bump`, once in `deep` and the definition: {text}");
    let rust = piperine_transpile::Transpiler::new(std::sync::Arc::new(ir)).expect("a transpiler").source().expect("the printed Rust");
    for function in ["bump", "through"] {
        let at = rust.find(&format!("fn {function}(")).unwrap_or_else(|| panic!("no `{function}` in the Rust:\n{rust}"));
        let end = rust[at + 1..].find("\nfn ").map_or(rust.len(), |end| at + 1 + end);
        let printed = &rust[at..end];
        // the index is held first; the read of the old value and the write both take the place it held
        let places = printed.matches("ControlIndex::of(").count();
        assert_eq!((printed.matches("let at0_ = ").count(), printed.matches("ControlIndex::of(at0_,").count()), (1, places), "the index of `{function}` is printed once:\n{printed}");
    }
    // a two-level place: each level is one index, and `pick` runs once in the place, not again in the bound of the inner level
    let at = rust.find("fn deep(").unwrap_or_else(|| panic!("no `deep` in the Rust:\n{rust}"));
    let end = rust[at + 1..].find("\nfn ").map_or(rust.len(), |end| at + 1 + end);
    let printed = &rust[at..end];
    let of_level = |level: usize| [format!("let at{level}_ = "), format!("ControlIndex::of(at{level}_,")].map(|text| printed.matches(&text).count());
    let places = printed.matches("ControlIndex::of(").count();
    assert_eq!((of_level(0)[0], of_level(1)[0], of_level(0)[1] + of_level(1)[1]), (1, 1, places), "one index per level:\n{printed}");
    assert_eq!(rust[at..end].matches("pick").count(), 1, "`pick` is printed once in `deep`:\n{}", &rust[at..end]);
}

#[test]
fn eval01_ac3_a_wide_index_at_run_time_is_read_saturated_by_the_transpiler() {
    // EVAL-01 AC 3: `a[i]` with `i: UInt<100>` is read saturated by the constant evaluator (T258) and, at run time, by the
    // printed Rust through `runtime::IndexPosition` (T716; v6c finding 6 refused it by name until then), whose run the parity test
    // `fixes::a_wide_index_saturates_at_run_time` holds
    let items = "fn wide(a: [u8; 3], i: UInt<100>) -> u8 { a[i] }";
    let ir = SourceElaboration::ir(&ElaborationForms::reaching(items, &["wide([1, 2, 3], 1)"]), "Top");
    let rust = piperine_transpile::Transpiler::new(std::sync::Arc::new(ir)).expect("a transpiler").source().expect("the wide index is printed");
    let at = rust.find("fn wide(").unwrap_or_else(|| panic!("no `wide` in the Rust:\n{rust}"));
    let end = rust[at + 1..].find("\nfn ").map_or(rust.len(), |end| at + 1 + end);
    assert_eq!(rust[at..end].matches("runtime::ControlIndex::at(&").count(), 1, "one checked read:\n{}", &rust[at..end]);
    assert_eq!(rust[at..end].matches("runtime::IndexPosition::position(").count(), 1, "its index read saturated:\n{}", &rust[at..end]);
}

#[test]
fn a_module_body_tuple_holding_an_emitting_function_elaborates() {
    // a function value that is held and never called writes no record (§19), so it leaves no trace site
    let held = "fn note(x: f64) -> f64 { emit(\"note\", x: x); x }\nmodule Top() { let h = (note, 1.0); p: f64 = h.1; }";
    let ir = SourceElaboration::ir(held, "Top");
    assert!(!ir.print_structural().contains("trace"), "{}", ir.print_structural());
    assert_eq!(IrReading::param_values(held), ["1.0"]);
    let called = "fn note(x: f64) -> f64 { emit(\"note\", x: x); x }\nmodule Top() { let h = (note, 1.0); let z = (h.0)(1.0); }";
    let refused = SourceElaboration::run(called, "Top").expect_err("a call of a function that emits in a module body");
    assert_eq!(SourceElaboration::codes(&refused), ["E0601"]);
}

#[test]
fn eval05_ac5_item_declared_inside_block_literal_has_suffix() {
    // 2.0 * 1.0 + 2.0 (the items of the block), 3 + 4 (the suffixes), and 200 + 100 wrapped at the eight bits a block gives: 44
    let items = "fn f(x: f64) -> f64 { const K: f64 = 2.0; struct P { a: f64 } fn twice(y: f64) -> f64 { 2.0 * y } let p = P { a: twice(x) };\n\
        let w: UInt<{ 4 + 4 }> = 200; p.a + K + 3usize as f64 + 4isize as f64 + (w + 100) as f64 }";
    assert_eq!(IrReading::param_values(&ElaborationForms::with_params(items, "p: f64 = f(1.0);")), ["55.0"]);
}

#[test]
fn every_pattern_of_the_grammar_gives_its_value() {
    // B.3 at n = 3: 1 (literal) + 2 (string) + 4 (range) + 8 (or) + 3 (`@`) + 5 (struct) + 6 (tuple struct) + 5 (array, 1 + 4)
    // + 16 (unit struct) = 50
    let items = "struct U; struct P { a: u8, b: u8 } struct W(u8, u8);\n\
        fn f(n: u8, s: str, p: P, w: W, a: [u8; 4], u: U) -> u8 {\n\
        (match n { 3 => 1, _ => 0 }) + match s { \"on\" => 2, _ => 0 } + match n { 0..=2 => 0, 3..=5 => 4, _ => 0 }\n\
        + match n { 1 | 3 => 8, _ => 0 } + match n { x @ 2..=9 => x, _ => 0 } + match p { P { a: 1, b } => b, _ => 0 }\n\
        + match w { W(x, 2) => x, _ => 0 } + match a { [first, .., last] => first + last } + match u { U => 16 } }";
    let params = "p: u8 = f(3, \"on\", P { a: 1, b: 5 }, W(6, 2), [1, 2, 3, 4], U);";
    assert_eq!(IrReading::param_values(&ElaborationForms::with_params(items, params)), ["50"]);
}

#[test]
fn a_module_body_closure_that_probes_elaborates() {
    // T606 (ELAB-01): a closure of a module body runs where it is called, so the probe it reads is read there
    let src = "module Top() { signal p: Electrical; let c = |y: f64| y + v(p); let z = c(1.0); }\nanalog for Top { v(p) +> z - z + 2.0; }";
    let printed = SourceElaboration::ir(src, "Top").print_structural();
    assert!(printed.contains("probe(p"), "`z` reads the probe: {printed}");
}

/// Designs over a chain of 40 module-body `let`s after `a0`, each reading the one before it twice: a walk per path is
/// 2^40 reads, one per name is 40.
struct LetChain;

impl LetChain {
    /// The links of the chain.
    const LINKS: usize = 40;

    /// The `let`s `a0 = first;`, `a1 = a0 + a0;` up to `a<links>`.
    fn lets(first: &str, links: usize) -> String {
        let rest: Vec<String> = (1..=links).map(|link| format!("let a{link} = a{previous} + a{previous};", previous = link - 1)).collect();
        format!("let a0 = {first}; {}", rest.join(" "))
    }

    /// `body` declared beside a chain of `links` in `Top`, with the `analog` block `analog` when it is not empty.
    fn top(links: usize, body: &str, analog: &str) -> String {
        let lets = Self::lets("g", links);
        let block = if analog.is_empty() { String::new() } else { format!("analog for Top {{ {analog} }}") };
        format!("module Top() {{ signal a: Electrical; g: f64 = 1.0; {lets} {body} }}\n{block}")
    }

    /// The expressions of the design `source` gives for a chain, by its links.
    fn expressions(source: impl Fn(usize) -> String, links: usize) -> usize {
        SourceElaboration::ir(&source(links), "Top").expressions().count()
    }

    /// The expressions one link more costs, when every link costs the same.
    fn cost_of_a_link(source: impl Fn(usize) -> String) -> usize {
        let [few, some, many] = [Self::LINKS / 2, Self::LINKS, 2 * Self::LINKS].map(|links| Self::expressions(&source, links));
        assert_eq!(many - some, 2 * (some - few), "{few}, {some}, {many} expressions for {}", source(2));
        assert_eq!((some - few) % (Self::LINKS / 2), 0, "{few}, {some} expressions for {}", source(2));
        (some - few) / (Self::LINKS / 2)
    }
}

#[test]
fn a_chain_of_module_body_lets_is_read_once_per_name() {
    // T759, T777: each root that reads the chain binds each name of it once, which is the three expressions of `a + a`, and each
    // operating-point variable is one read. The variables read what the `analog` block bound; a drive and a closure held as a value
    // are roots of their own, beside the one of the variables
    let drive = |links| LetChain::top(links, &format!("signal y: Bit<f64>; y = a{links};"), "");
    let state = |links| LetChain::top(links, "signal q: Charge;", &format!("charge(q) +> a{links} * v(a); i(a, gnd) +> v(a) * ddt(q) * 1.0e-12;"));
    let closure = |links| LetChain::top(links, "", &format!("let scaled = |x: f64| x * a{links}; i(a, gnd) +> scaled(v(a));"));
    // the same chain over a probe, read by the `analog` block itself
    let probes = |links| format!("module Top() {{ signal a: Electrical; {} }}\nanalog for Top {{ i(a, gnd) +> a{links} * 1.0e-12; }}", LetChain::lets("v(a)", links));
    assert_eq!([LetChain::cost_of_a_link(drive), LetChain::cost_of_a_link(state), LetChain::cost_of_a_link(closure), LetChain::cost_of_a_link(probes)], [7, 4, 7, 4]);
}

#[test]
fn a_faulting_body_let_is_bound_once_where_it_is_read() {
    // T777: a chain whose links divide integers, so none of them may move to where it is not read: read twice under one `if` it is
    // bound once in the arm, and a link costs the same however long the chain is
    let source = |links: usize| {
        let rest: String = (1..=links).map(|link| format!(" let n{link} = (n{previous} + n{previous}) / d;", previous = link - 1)).collect();
        format!(
            "module Top() {{ signal a: Electrical; d: u32 = 2; let n0 = d;{rest} }}\n\
             analog for Top {{ if v(a) > 0.5 {{ i(a, gnd) +> (n{links} as f64) * v(a); i(a, gnd) +> (n{links} as f64) * 1.0e-3; }} }}"
        )
    };
    LetChain::cost_of_a_link(source);
    let ir = SourceElaboration::ir(&source(3), "Top");
    let body = ir.bodies().find(|body| body.name() == "Top").expect("the body of `Top`");
    let block = body.analog().expect("the `analog` block of `Top`");
    assert!(
        !block.iter().any(|at| matches!(ir.statement(*at), piperine_ir::Statement::Let { .. })),
        "a value that can fault is computed under the condition alone: {ir}"
    );
}

#[test]
fn a_chain_of_module_body_lets_is_evaluated_once_per_name() {
    // T759: the evaluator reads a chain once per name, so the condition is decided, with the exact value 2^40
    let lets = LetChain::lets("1.0", LetChain::LINKS);
    for (expected, children) in [("1099511627776.0", vec!["taken"]), ("1099511627775.0", vec![])] {
        let source = format!("module Mark() {{ g: f64 = 1.0; }}\nmodule Top() {{ {lets} if a40 == {expected} {{ let taken = Mark(); }} }}");
        let ir = SourceElaboration::ir(&source, "Top");
        let top = ir.bodies().find(|body| body.name() == "Top").expect("a body Top");
        let names: Vec<&str> = top.children().iter().map(|child| child.name.as_str()).collect();
        assert_eq!(names, children, "{expected}");
    }
}

#[test]
fn a_chain_of_analog_lets_is_lowered_once_in_each_value_that_stands_alone() {
    // T761, T776: a `ddx` value, a `ddt` state and a noise density read an `analog` `let` as the local it is, so a link costs its
    // own statement and the read its operating-point variable is; under the `ddx` it also costs the statement of its tangent.
    // The count is of the arena, with the expressions the tangent pass made and nothing reads. By the code of the pass, for the link
    // `x = (p + p) * 0.5`, whose `p` has the tangent `dp`:
    //   6 = `p`, `p`, `p + p`, `0.5`, the product, and the read of `x` its variable is;
    //   9 = `dp` twice, made to ask whether `p` moves (`flat_form`); `dp`, `dp`, `dp + dp`, the zero tangent of `0.5`, `0.5` read again
    //       and the product `(dp + dp) * 0.5` (`binary`); and the read of `x` made for the shape of its tangent (`let_in_place`)
    let chain = |held: &'static str, contribution: fn(usize) -> String| {
        move |count: usize| {
            let links: String = (1..=count).map(|link| format!("let x{link} = (x{previous} + x{previous}) * 0.5; ", previous = link - 1)).collect();
            format!("module Top() {{ signal a: Electrical;{held} }}\nanalog for Top {{ let x0 = v(a); {links}{} }}", contribution(count))
        }
    };
    let derivative = LetChain::cost_of_a_link(chain("", |end| format!("i(a, gnd) +> ddx(x{end} * x{end}, v(a));")));
    let state = LetChain::cost_of_a_link(chain(" signal kept: Tracked;", |end| format!("potential(kept) +> x{end}; i(a, gnd) +> ddt(kept) * 1.0e-12;")));
    let density = LetChain::cost_of_a_link(chain("", |end| format!("i(a, gnd) +> noise(x{end} * x{end}, \"chain\");")));
    assert_eq!([derivative, state, density], [6 + 9, 6, 6]);
}

#[test]
fn a_generic_struct_of_a_module_parameter_is_read_in_its_analog_block() {
    // T762: `A<N>` under `M<2>` is named by no function of the design; the field of a `let` of that type is read in
    // `analog<N>`, over a generic function's result and over a literal, by the field and through a second name
    let design = |value: &str, read: &str| {
        format!(
            "struct A<const N: usize> {{ k: [[f64; N]; N] }}\n\
             fn make<const N: usize>(r: [f64; N]) -> A<N> {{ let k = [[0.0; N]; N]; for i in 0..N {{ k[i][i] = r[i]; }} A {{ k: k }} }}\n\
             module M<const N: usize>(p: [Electrical; N]) where N >= 1 {{ r: [f64; N]; let approximation = {value}; }}\n\
             analog<N> for M<N> {{ {read} let total = 0.0; for k in 0..N {{ total += modes[k][k] * v(p[k]); }} i(p[0]) +> 1.0e-3 * total; }}\n\
             module Top() {{ signal a: Electrical; signal b: Electrical; let m = M::<2> {{ r: [1.0, 2.0] }}([a, b]); }}\n"
        )
    };
    for (value, read) in [("make(r)", "let modes = approximation.k;"), ("A::<N> { k: [[1.0; N]; N] }", "let modes = approximation.k;"), ("make(r)", "let whole = approximation; let modes = whole.k;")] {
        let ir = SourceElaboration::ir(&design(value, read), "Top");
        assert_eq!(ir.check(), vec![], "{value}; {read}: {ir}");
    }
}

/// What a design costs, counted: designs whose code reads each name twice, whose cost must grow by the same step for each link.
struct SiteGrowth;

/// The counts of one design.
#[derive(Debug, Clone, Copy)]
struct Counts {
    /// The expressions of the IR.
    expressions: i64,
    /// The statements of the IR.
    statements: i64,
    /// The functions of the IR.
    functions: i64,
    /// The bytes of the printed Rust.
    bytes: i64,
    /// What the elaboration counted.
    run: piperine_language::elaboration::RunStatistics,
}

impl SiteGrowth {
    /// The counts of `source`, whose IR is well formed.
    fn of(source: &str) -> Counts {
        let design = SourceElaboration::design(source);
        let (result, run) = piperine_language::elaboration::Elaborator::new(&design).run_with_statistics("Top", &piperine_language::elaboration::StructuralOverrides::none());
        let ir = result.unwrap_or_else(|diagnostics| panic!("{diagnostics:?} for {source}"));
        let (expressions, statements, functions) = (ir.expressions().count() as i64, Self::statements(&ir).len() as i64, ir.functions().count() as i64);
        let rust = piperine_transpile::Transpiler::new(std::sync::Arc::new(ir)).expect("a transpiler").source().unwrap_or_else(|error| panic!("{error:?} for {source}"));
        Counts { expressions, statements, functions, bytes: rust.len() as i64, run }
    }

    /// The statements of every `analog` block, block and loop of `ir`.
    fn statements(ir: &piperine_ir::Ir) -> Vec<piperine_ir::StatementId> {
        let top = ir.bodies().flat_map(|body| body.analog().unwrap_or_default().iter().copied().collect::<Vec<_>>());
        top.chain(ir.expressions().flat_map(|expression| expression.statements().to_vec())).collect()
    }

    /// `Top` with the node `a`, the signals `h0`, `h1` and on that `block` gives a potential to, and the `analog` block `block`, after
    /// `items`.
    fn top(items: &str, block: &str) -> String {
        let held: String = (0..).take_while(|k| block.contains(&format!("potential(h{k})"))).map(|k| format!(" signal h{k}: Tracked;")).collect();
        format!("{items}\nmodule Top() {{ signal a: Electrical;{held} }}\nanalog for Top {{ {block} }}")
    }

    /// `let x0 = first;` and `links` links `let x1 = x0 * x0 + x0;`.
    fn squares(first: &str, links: usize) -> String {
        let rest: String = (1..=links).map(|link| format!(" let x{link} = x{previous} * x{previous} + x{previous};", previous = link - 1)).collect();
        format!("let x0 = {first};{rest}")
    }

    /// The printed Rust of `source` holds under `bound` bytes.
    fn holds_under(source: &str, bound: i64) {
        let bytes = Self::of(source).bytes;
        assert!(bytes < bound, "{bytes} bytes, {bound} allowed for {source}");
    }

    /// The bytes of the design `source` gives for each number of passes; `name{digits}` differs in width between passes of one and two
    /// digits, so the lengths are read with every decimal number as one byte.
    fn printed(source: impl Fn(usize) -> String, passes: usize) -> i64 {
        let design = SourceElaboration::design(&source(passes));
        let (result, _) = piperine_language::elaboration::Elaborator::new(&design).run_with_statistics("Top", &piperine_language::elaboration::StructuralOverrides::none());
        let ir = result.unwrap_or_else(|diagnostics| panic!("{diagnostics:?}"));
        let rust = piperine_transpile::Transpiler::new(std::sync::Arc::new(ir)).expect("a transpiler").source().expect("the printed Rust");
        let mut length = 0;
        let mut in_number = false;
        for character in rust.chars() {
            length += i64::from(!(in_number && character.is_ascii_digit()));
            in_number = character.is_ascii_digit();
        }
        length
    }
}

#[test]
fn an_assignment_lowers_its_value_once() {
    // T776: `y = x_n;` reads the local `x_n`; its value is not lowered again: 5 expressions and 1 statement a link
    let cost = |links: usize| SiteGrowth::of(&SiteGrowth::top("", &format!("{} let y = 0.0; y = x{links}; i(a, gnd) +> y;", SiteGrowth::squares("v(a)", links))));
    let (short, long) = (cost(20), cost(40));
    assert_eq!(long.expressions - short.expressions, 120, "the five of `x * x + x` and the read its operating-point variable is");
    assert_eq!(long.statements - short.statements, 20);
}

#[test]
fn sites_do_not_copy_the_chain() {
    // T776: `K` sites that read the end of a chain of `n` `let`s cost `K` plus `n`, never `K` times `n`
    let sites: [fn(usize) -> String; 3] = [
        |k| format!("potential(h{k}) +> x_end * {}.0e-12; i(a, gnd) +> ddt(h{k});", k + 1),
        |k| format!("i(a, gnd) +> noise(x_end * x_end * {}.0e-20, \"n{k}\");", k + 1),
        |k| format!("potential(h{k}) +> x_end * {}.0e-3; i(a, gnd) +> delay(h{k}, 1.0e-6);", k + 1),
    ];
    for site in sites {
        let cost = |links: usize, count: usize| {
            let calls: Vec<String> = (0..count).map(site).collect();
            SiteGrowth::of(&SiteGrowth::top("", &format!("{} let x_end = x{links}; {}", SiteGrowth::squares("v(a)", links), calls.join(" ")))).expressions
        };
        assert_eq!(cost(40, 8) - cost(40, 4), cost(20, 8) - cost(20, 4), "{}", site(0));
    }
}

#[test]
fn a_limit_at_the_head_of_a_chain_is_read_as_a_local() {
    // T776: a charge and a noise density at the end of a chain that starts from a `limit` read the block's own chain
    let cost = |links: usize| {
        let block = format!("{} potential(h0) +> x{links} * 1.0e-12; i(a, gnd) +> ddt(h0) + noise(x{links} * x{links}, \"n\");", SiteGrowth::squares("limit(a, |new, old| if new > old + 1.0 { old + 1.0 } else { new }, 0.0)", links));
        SiteGrowth::of(&SiteGrowth::top("", &block)).expressions
    };
    assert_eq!(cost(40) - cost(20), 120, "the five of `x * x + x` and the read its operating-point variable is");
}

#[test]
fn a_site_under_an_if_shadows_each_statement_once() {
    // T776: the inputs of 4 sites of one arm read `n` `let`s of the arm: each `let` is written once more, before the `if`
    for links in [5, 10, 20] {
        let densities: String = (0..4).map(|k| format!("i(a, gnd) +> noise(x{links} * x{links} * {}.0e-20, \"n{k}\"); ", k + 1)).collect();
        let block = format!("if v(a) > 0.5 {{ {} {densities} }}", SiteGrowth::squares("v(a)", links).replace("let x0 = v(a);", "let x0 = v(a) * 2.0;"));
        assert_eq!(SiteGrowth::of(&SiteGrowth::top("", &block)).run.shadow_statements, links + 1, "an arm of {} `let`s", links + 1);
    }
}

#[test]
fn the_shadow_of_an_arm_makes_no_site_of_its_own() {
    // T776: the statements a site of an arm reads run once more before the `if`; what they place, record or limit stands once
    let block = "potential(h0) +> v(a) * 2.0; if v(a) > 0.5 { let x = v(a) * 2.0; emit(\"seen\", x: x); let l = limit(h0, |new, old| if new > old + 1.0 { old + 1.0 } else { new }, 0.0); let y = l * x + noise(x * x * 1.0e-20, \"first\"); \
                 i(a, gnd) +> 1.0e-12 * ddt(h0) + noise(y * y * 1.0e-20, \"second\"); }";
    let ir = SourceElaboration::ir(&SiteGrowth::top("", block), "Top");
    let body = ir.bodies().find(|body| body.name() == "Top").expect("the body of `Top`");
    assert_eq!((body.limits().len(), body.noise_sources().len(), body.history_sites().of(HistoryOperator::Derivative).len(), body.traces().len()), (1, 2, 1, 1));
    let written = SiteGrowth::statements(&ir).into_iter().filter(|at| matches!(ir.statement(*at), piperine_ir::Statement::Trace { .. })).count();
    assert_eq!(written, 1, "one statement writes the record");
}

#[test]
fn a_loop_exit_read_by_a_ddt_is_linear_in_its_passes() {
    // T776: a `ddt` after an unrolled loop with an exit a pass reads the local the loop leaves; the source grows by the same step a pass
    let one_site = |passes: usize| SiteGrowth::top("", &format!("let w = v(a); for k in 0..{passes} {{ if w > 90.0 {{ break; }} w = w * 1.5; }} potential(h0) +> w * 1.0e-12; i(a, gnd) +> ddt(h0);"));
    // and a site more in each pass, under the guard of the exits before it
    let site_a_pass = |passes: usize| SiteGrowth::top("", &format!("let w = v(a); for k in 0..{passes} {{ if w > 90.0 {{ break; }} w = w * 1.5; i(a, gnd) +> noise(w * w * 1.0e-20, \"pass\"); }} potential(h0) +> w * 1.0e-12; i(a, gnd) +> ddt(h0);"));
    let sources: [&dyn Fn(usize) -> String; 2] = [&one_site, &site_a_pass];
    for source in sources {
        let [few, some, many] = [4, 8, 16].map(|passes| SiteGrowth::printed(source, passes));
        assert_eq!(many - some, 2 * (some - few), "{few}, {some}, {many} bytes for {}", source(4));
    }
    SiteGrowth::holds_under(&one_site(8), 32 * 1024);
    SiteGrowth::holds_under(&one_site(10), 40 * 1024);
}

#[test]
fn a_chain_of_differentiated_calls_is_expanded_once_per_function() {
    // T757: 40 functions, each calling the next twice, under one `ddx`: each is one function and one tangent function
    let source = |depth: usize| {
        let functions: String = (1..depth).map(|k| format!("fn f{k}(x: f64) -> f64 {{ f{next}(x) * 0.5 + f{next}(x) * 0.25 }}\n", next = k + 1)).collect();
        SiteGrowth::top(&format!("{functions}fn f{depth}(x: f64) -> f64 {{ x * x }}\n"), "i(a, gnd) +> ddx(f1(v(a)), v(a));")
    };
    let [few, some, many] = [20, 40, 60].map(|depth| SiteGrowth::of(&source(depth)));
    assert_eq!(some.functions - few.functions, 40, "one function and its tangent a level");
    assert_eq!(many.expressions - some.expressions, some.expressions - few.expressions);
}

#[test]
fn ifs_in_a_differentiated_fn_do_not_fork() {
    // T292: a function of `k` `if`s in a row under a `ddx` is its tangent function, not one run a path
    let source = |ifs: usize| {
        let body: String = (0..ifs).map(|k| format!("if x > {k}.5 {{ y = y * 1.5; }} ")).collect();
        SiteGrowth::top(&format!("fn f(x: f64) -> f64 {{ let y = x; {body} y }}"), "i(a, gnd) +> ddx(f(v(a)), v(a));")
    };
    let [few, some, many, most] = [20, 40, 60, 80].map(|ifs| SiteGrowth::of(&source(ifs)).expressions);
    assert_eq!(some - few, many - some);
    assert_eq!(some - few, most - many);
}

#[test]
fn a_ddx_over_assignments_under_ifs_is_linear() {
    // T292: each assignment under an `if` has one tangent statement beside it
    let source = |ifs: usize| {
        let body: String = (0..ifs).map(|k| format!("if y > {k}.5 {{ y = y * 2.0; }} ")).collect();
        SiteGrowth::top("", &format!("let y = v(a); {body} i(a, gnd) +> ddx(y, v(a)) * 1.0e-3;"))
    };
    let [few, some, many] = [20, 40, 60].map(|ifs| SiteGrowth::of(&source(ifs)));
    assert_eq!(some.expressions - few.expressions, many.expressions - some.expressions);
    assert_eq!(some.statements - few.statements, many.statements - some.statements);
}

#[test]
fn a_loop_exit_under_ddx_is_linear_in_its_passes() {
    // T292: a `ddx` of what an unrolled loop leaves, with one exit a pass and with two, prints the same number of bytes more for each pass
    let one = |passes: usize| SiteGrowth::top("", &format!("let w = v(a); for k in 0..{passes} {{ if w > 90.0 {{ break; }} w = w * 1.5; }} i(a, gnd) +> ddx(w, v(a)) * 1.0e-3;"));
    let two = |passes: usize| {
        SiteGrowth::top("", &format!("let w = v(a); for k in 0..{passes} {{ if w < -90.0 {{ continue; }} w = w * 1.5; if w > 90.0 {{ break; }} w = w + 0.1; }} i(a, gnd) +> ddx(w, v(a)) * 1.0e-3;"))
    };
    let sources: [&dyn Fn(usize) -> String; 2] = [&one, &two];
    for source in sources {
        let [few, some, many] = [4, 8, 16].map(|passes| SiteGrowth::printed(source, passes));
        assert_eq!(many - some, 2 * (some - few), "{few}, {some}, {many} bytes for {}", source(4));
        SiteGrowth::holds_under(&source(8), 32 * 1024);
        SiteGrowth::holds_under(&source(10), 40 * 1024);
    }
}
