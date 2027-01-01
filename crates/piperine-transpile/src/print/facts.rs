//! `PrintFacts`: what the printers read of a design time and again, each found at its first read and kept. The printers
//! of one design share one.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use piperine_ir::{Expression, FunctionId, Ir, ValueEnvironment, ValueType};

use crate::print::{ExpressionPrinter, Text, TypeItems};

/// The type items of a design and what is known of each of its functions.
#[derive(Debug)]
pub struct PrintFacts<'a> {
    ir: &'a Ir,
    types: OnceCell<TypeItems<'a>>,
    functions: Vec<FunctionFacts>,
    /// The Rust name of each function, in arena order.
    names: Vec<String>,
}

/// What is known of one function.
#[derive(Debug, Default)]
struct FunctionFacts {
    environment: OnceCell<BTreeSet<ValueEnvironment>>,
    generic: OnceCell<bool>,
    recursive: OnceCell<bool>,
    real_value: OnceCell<bool>,
}

impl<'a> PrintFacts<'a> {
    /// The facts of `ir`, none found yet.
    pub fn of(ir: &'a Ir) -> Rc<PrintFacts<'a>> {
        let functions = ir.functions().map(|_| FunctionFacts::default()).collect();
        Rc::new(PrintFacts { ir, types: OnceCell::new(), functions, names: Self::function_names(ir) })
    }

    /// One name per function, no two alike: the spelling of its name, and where functions share one (two specializations
    /// of one, two names that spell alike) each but the first takes its place in the arena, in a generated name.
    fn function_names(ir: &Ir) -> Vec<String> {
        let mut taken: BTreeMap<String, usize> = BTreeMap::new();
        ir.functions()
            .enumerate()
            .map(|(index, function)| {
                let name = Text::identifier(function.name());
                let first = *taken.entry(name.clone()).or_insert(index);
                if first == index { name } else { Text::generated(&format!("{}_{index}", name.trim_start_matches("r#").trim_end_matches('_'))) }
            })
            .collect()
    }

    /// The Rust name of `function`.
    pub fn function_name(&self, function: FunctionId) -> &str {
        &self.names[function.index()]
    }

    /// Whether the discrete side holds the design alone: no body of it has a node, so that no analog side computes with
    /// it. Its timers are then armed by ticks (`TimerClock`).
    pub fn discrete_alone(&self) -> bool {
        self.ir.bodies().all(|body| body.nodes().is_empty())
    }

    /// The design.
    pub fn ir(&self) -> &'a Ir {
        self.ir
    }

    /// The type items of the design.
    pub fn types(&self) -> &TypeItems<'a> {
        self.types.get_or_init(|| TypeItems::new(self.ir))
    }

    /// Whether the type items have been read.
    pub fn types_are_built(&self) -> bool {
        self.types.get().is_some()
    }

    /// The environment reads of `function`, its own and those of every function it reaches.
    pub fn environment_reads(&self, function: FunctionId) -> &BTreeSet<ValueEnvironment> {
        self.functions[function.index()].environment.get_or_init(|| self.ir.environment_reads(function))
    }

    /// Whether `function` is generic over `RuntimeReal`: it names a real itself, or a function it reaches does. A call of a
    /// generic callee whose real is in neither an argument nor the result names `R` (`call_text`), so the caller binds it.
    pub fn is_generic(&self, function: FunctionId) -> bool {
        *self.functions[function.index()].generic.get_or_init(|| self.ir.reached_functions(function).into_iter().any(|f| self.names_a_real(f)))
    }

    /// Whether `function` is on a call cycle: it reaches itself through calls and function values.
    pub fn is_recursive(&self, function: FunctionId) -> bool {
        *self.functions[function.index()].recursive.get_or_init(|| self.reaches(function, function))
    }

    /// Whether `from` reaches `to` through one or more calls or function values.
    pub fn reaches(&self, from: FunctionId, to: FunctionId) -> bool {
        let mut seen = BTreeSet::new();
        let mut pending = vec![from];
        while let Some(f) = pending.pop() {
            let mut exprs = vec![self.ir.function(f).body()];
            while let Some(e) = exprs.pop() {
                let target = match self.ir.expression(e) {
                    Expression::Call { function, .. } | Expression::FunctionRef(function) => Some(*function),
                    _ => None,
                };
                if let Some(target) = target {
                    if target == to {
                        return true;
                    }
                    if seen.insert(target.index()) {
                        pending.push(target);
                    }
                }
                ExpressionPrinter::children(self.ir, self.ir.expression(e), &mut exprs);
            }
        }
        false
    }

    /// Whether some expression of the body of `function` (a callee's aside) has a type that holds a
    /// real: an aggregate built and compared where no local or result holds it prints `R`.
    pub fn computes_real_value(&self, function: FunctionId) -> bool {
        *self.functions[function.index()].real_value.get_or_init(|| {
            self.any_expression_type(function, |ty| matches!(ty, ValueType::Tuple(_) | ValueType::Array(..) | ValueType::Struct(_) | ValueType::Enum(_)) && self.types().holds_real(ty))
        })
    }

    /// Whether a real (or a type holding one) is among the params, the return or the locals of `function`, its body computes
    /// one, or it reads an environment real (every read but `analysis(..)`, a `bool`).
    fn names_a_real(&self, function: FunctionId) -> bool {
        let f = self.ir.function(function);
        let real = |ty: &ValueType| self.types().holds_real(ty);
        f.params().iter().chain(f.locals()).any(|l| real(&l.value_type))
            || real(f.return_type())
            || self.environment_reads(function).iter().any(|e| !matches!(e, ValueEnvironment::Static | ValueEnvironment::Analysis(_) | ValueEnvironment::TemperatureGiven))
            || self.computes_real_value(function)
            // code that computes a float where no param, local or result holds it (`(n as f32 * 1.5) as u8`) still computes it over `R`
            || self.any_expression_type(function, ValueType::is_float)
    }

    /// Whether the type of some expression of the body of `function` (a callee's aside) is `sought`.
    fn any_expression_type(&self, function: FunctionId, sought: impl Fn(&ValueType) -> bool) -> bool {
        let mut open = vec![self.ir.function(function).body()];
        while let Some(e) = open.pop() {
            if sought(self.ir.expression_type(e)) {
                return true;
            }
            ExpressionPrinter::children(self.ir, self.ir.expression(e), &mut open);
        }
        false
    }
}
