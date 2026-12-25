//! The evaluator and its two modes. The required mode (P3.2): [`Evaluator::known`] evaluates an expression of the value language (expressions,
//! statements, patterns, calls, the methods of Appendix H) to the value a run would give it, and builds no IR.
//!
//! A value is known or the evaluation fails: a read of something only a run gives, a panic (§1 rule 11) or a form not
//! supported yet is the [`ConstFault`] that says so, once, at the expression it sits on. The position that asked for the
//! value names the code (its row of T1): the evaluator never guesses one.

use piperine_ir::TypeConstant;

use crate::elaboration::{Bindings, ConstEval, ConstFault, ConstTree};
use crate::pom::{BodyExpressionId, DeclarationId, Design};
use crate::types::{PositionRow, Substitution, Types};

use super::{Evaluated, PositionClass, ResidualLowering};

/// A value the evaluator computed: a scalar, or a composite taken apart down to its scalars (§1.2, §1.3).
#[derive(Debug, Clone, PartialEq)]
pub struct KnownValue {
    /// The value, its composites taken apart.
    tree: ConstTree,
}

impl KnownValue {
    /// The value `tree` is.
    pub(super) fn from_tree(tree: ConstTree) -> KnownValue {
        KnownValue { tree }
    }

    /// The value as a tree of scalars.
    pub fn tree(&self) -> &ConstTree {
        &self.tree
    }

    /// The scalar the value is; `None` for a composite.
    pub fn scalar(&self) -> Option<TypeConstant> {
        match self.tree {
            ConstTree::Scalar(value) => Some(value),
            ConstTree::Composite { .. } => None,
        }
    }
}

/// What the names an expression reads from outside it are bound to: the params of the frame it stands in and the arguments
/// of the generic parameters of the instance it belongs to. An expression's own locals are the evaluation's.
#[derive(Debug, Clone, Default)]
pub struct EvaluationEnvironment {
    /// The value of each param the expression may read.
    bindings: Bindings,
    /// What each generic parameter of the enclosing instance stands for.
    substitution: Substitution,
}

impl EvaluationEnvironment {
    /// No param bound and no generic argument: the environment of a `const` item.
    pub fn new() -> Self {
        EvaluationEnvironment::default()
    }

    /// The environment that reads the params of `bindings`.
    pub fn with_bindings(bindings: Bindings) -> Self {
        EvaluationEnvironment { bindings, substitution: Substitution::new() }
    }

    /// This environment, its generic parameters read as `substitution` gives them.
    pub fn substituted(self, substitution: Substitution) -> Self {
        EvaluationEnvironment { substitution, ..self }
    }
}

/// The evaluator of the value language over one checked design.
pub struct Evaluator<'e, 'd, 't> {
    /// The engine that runs the value language: one per run, so a `const` item is evaluated once.
    pub(super) engine: &'e mut ConstEval<'d, 't>,
}

impl<'e, 'd, 't> Evaluator<'e, 'd, 't> {
    /// The evaluator that runs on `engine`, whose design and types it reads.
    pub fn over(engine: &'e mut ConstEval<'d, 't>) -> Self {
        Evaluator { engine }
    }

    /// A fresh engine for `design` checked as `types`, with no value cached: what [`Evaluator::over`] runs on.
    pub fn engine(design: &'d Design, types: &'t Types<'d>) -> ConstEval<'d, 't> {
        ConstEval::new(design, types)
    }

    /// The required mode: the value `expression` has in `environment`, or the fault that keeps it from one. No IR is built
    /// and neither the POM nor the types are written.
    pub fn known(&mut self, expression: BodyExpressionId, environment: &EvaluationEnvironment) -> Result<KnownValue, ConstFault> {
        let outer = self.engine.set_substitution(environment.substitution.clone());
        let tree = self.engine.tree(expression, &environment.bindings);
        self.engine.set_substitution(outer);
        tree.map(KnownValue::from_tree)
    }

    /// The text of the `str` expression `expression` in `environment` (§1.2.9): the value it evaluates to, whatever its form
    /// (a call of a function that returns one, an `if` that chooses one, ..), or the fault that keeps it from one.
    pub fn known_text(&mut self, expression: BodyExpressionId, environment: &EvaluationEnvironment) -> Result<std::sync::Arc<str>, ConstFault> {
        let outer = self.engine.set_substitution(environment.substitution.clone());
        let text = self.engine.text_of_expression(expression, &environment.bindings);
        self.engine.set_substitution(outer);
        text.map(|(_, text)| text)
    }

    /// The text the `Option<str>` `expression` holds under `environment`, `None` when it holds none.
    pub fn known_optional_text(&mut self, expression: BodyExpressionId, environment: &EvaluationEnvironment) -> Result<Option<std::sync::Arc<str>>, ConstFault> {
        let outer = self.engine.set_substitution(environment.substitution.clone());
        let text = self.engine.optional_text_of_expression(expression, &environment.bindings);
        self.engine.set_substitution(outer);
        text
    }

    /// The value of the `const` item `constant`: its initializer evaluated at the const position of an initializer, once (a
    /// `const` whose value reads the instance it is read for, once per read, §3.7.1).
    pub fn constant(&mut self, constant: DeclarationId) -> Result<KnownValue, ConstFault> {
        self.engine.constant_tree(constant).map(KnownValue::from_tree)
    }

    /// The text of the `const` item `constant` of type `str`: its initializer evaluated, the file of an `include_str` read the
    /// first time it is asked (§20 rule 3).
    pub fn constant_text(&mut self, constant: DeclarationId) -> Result<std::sync::Arc<str>, ConstFault> {
        self.engine.text(constant)
    }

    /// The text of the file `path` names, as the call of `include_str` at `call` reads it: beside the source that holds the call,
    /// read the first time it is named (§20 rules 2 to 4), wherever the call stands.
    pub fn included_text(&mut self, call: BodyExpressionId, path: &str) -> Result<std::sync::Arc<str>, ConstFault> {
        self.engine.included_text(call, path)
    }

    /// The residual of `expression` standing at `position`, written by `lowering`: the known value where the position asks
    /// one, the expression as written everywhere else. `None` after the diagnostic of what kept it from either.
    pub fn residual(expression: BodyExpressionId, position: &PositionRow, lowering: &mut dyn ResidualLowering<'d, 't>) -> Option<Evaluated> {
        if !Self::asks_known(position) {
            return lowering.as_written(expression).map(|residual| Evaluated { residual, known: None });
        }
        let environment = lowering.environment();
        match Evaluator::over(lowering.engine()).known(expression, &environment) {
            Ok(known) => lowering.known(expression, &known).map(|residual| Evaluated { residual, known: Some(known) }),
            Err(fault) => {
                lowering.fault(&fault, position);
                None
            }
        }
    }

    /// Whether `position` asks a known value: its class is the required one (P3.3).
    fn asks_known(position: &PositionRow) -> bool {
        PositionClass::of_row(position).asks_known()
    }
}
