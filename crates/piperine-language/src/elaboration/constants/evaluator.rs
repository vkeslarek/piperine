//! The evaluator: [`ConstEval`], its state, the entry that folds an expression and the families of values it folds,
//! one file each below `evaluator/`.

mod aggregates;
mod comparison;
pub(in crate::elaboration) mod composite;
mod control;
pub(in crate::elaboration) mod dispatch;
mod floats;
mod flow_reads;
mod function_constants;
mod function_results;
mod generated;
mod given_lengths;
mod instance_reads;
mod methods;
mod names;
pub(in crate::elaboration) mod nodes;
mod numbers;
pub(in crate::elaboration) mod operator_plan;
mod options;
mod parsed;
mod patterns;
mod places;
mod open_branches;
pub(in crate::elaboration) mod presence;
mod arena_marks;
mod callable_values;
mod kept_region;
mod let_memo;
mod choice_memo;
pub(in crate::elaboration) mod sequences;
mod levels;
mod table_cells;
mod tables;
mod templates;

pub use composite::{CompositeKind, ConstTree};
pub(in crate::elaboration) use control::ArmValue;
pub use presence::{GivenInput, ProbedTag};
pub(in crate::elaboration) use given_lengths::{GivenLength, GivenParams};

use std::collections::BTreeMap;
use piperine_ir::TypeConstant;
use crate::elaboration::value::compound::EnumLayout;
use crate::elaboration::value::files::IncludedFiles;
use crate::pom::{DeclarationId, Design};
use crate::types::Types;
use composite::Composite;
use control::FnValue;
use super::{Bindings, ConstFault, FaultExit, PlacedLength};

/// The evaluator: one per elaboration run, so a `const` item is folded once per run.
pub struct ConstEval<'d, 't> {
    design: &'d Design,
    types: &'t Types<'d>,
    constants: BTreeMap<DeclarationId, TypeConstant>,
    evaluations: usize,
    locals: BTreeMap<DeclarationId, TypeConstant>,
    depth: usize,
    /// The module-body `let`s being evaluated, innermost last: a read of one of them is a cycle.
    open_lets: Vec<DeclarationId>,
    /// The scalar values of the module-body `let`s the outermost read of one evaluated so far: under a presence probe,
    /// which `let_memo` does not serve, every `let` of a chain is evaluated once within that read.
    let_values: BTreeMap<generated::LetRead, TypeConstant>,
    /// How deep the reads of module-body `let`s nest.
    let_depth: u32,
    /// The values of the module-body `let`s across reads, by instance (`let_memo.rs`).
    let_memo: let_memo::LetMemo,
    /// The values of the choosing conditions (`choice_memo.rs`).
    choice_memo: choice_memo::ChoiceMemo,
    /// The function values the evaluation holds, each named by a composite of the kind `CompositeKind::Function` (`control.rs`).
    functions: Vec<FnValue>,
    /// The value that holds each named `fn` held as a value so far: a name is held by one entry of the kept region, however
    /// often it is read.
    named_functions: BTreeMap<DeclarationId, TypeConstant>,
    /// The composites and function values kept for the whole run: the constants folded once and the named `fn`s held as
    /// values (`kept_region.rs`).
    kept: kept_region::KeptRegion,
    /// The value a `break` or `return` on its way to its target carries; `None` for none.
    leaving: Option<TypeConstant>,
    /// The `const` items being folded and the functions being applied inside them, innermost last: a read of a `const` among them is
    /// a cycle (§3.9.2), and the functions are the links the chain names (§3.9.5).
    open_demands: Vec<DeclarationId>,
    /// The files `include_str` has read, each once (§20 rule 3).
    files: IncludedFiles,
    /// The text of each index of the design's table a `str` param was bound to (`remember_text`).
    param_texts: BTreeMap<i128, Arc<str>>,
    /// The composite values the evaluation holds (`composite.rs`).
    composites: Vec<Composite>,
    /// The `str` values the evaluation holds, each named by a composite of the kind `CompositeKind::Text` (`parsed.rs`).
    texts: Vec<parsed::HeldText>,
    /// The integers wider than 64 bits the evaluation holds, by handle (`numbers.rs`).
    wides: Vec<piperine_ir::WideData>,
    /// How many of them the elaborator has copied into the IR (`take_new_wides`).
    wides_taken: usize,
    /// The handle of each of them.
    wide_handles: std::collections::HashMap<Vec<u64>, u32>,
    /// What the generic parameters of the function instance being lowered are replaced by: empty outside an instance. Every read of the type table goes through it.
    substitution: crate::types::Substitution,
    /// The level count of each type parameter known by it alone (`over_numbers`): what its `T::WIDTH` reads.
    given_levels: BTreeMap<DeclarationId, u32>,
    /// The values the module params of the frame being lowered take: an array length that reads a param (`[u8; n]`,
    /// §8.1.2) folds over them wherever a type of that frame is read.
    frame_params: Bindings,
    /// The templates the evaluation folded, interned by value: a template is a number, equal templates one (`templates.rs`).
    templates: crate::elaboration::structure::templates::Templates,
    /// The values of the params whose type holds a template or a `str` in a part, interned by value.
    held_trees: crate::elaboration::structure::templates::HeldTrees,
    /// The `impl`s of the design, for the calls through a bound (`dispatch.rs`).
    impls: std::rc::Rc<crate::types::ImplTable<'d>>,
    /// The bounds that make an evaluation end (Appendix C.2).
    limits: crate::evaluation::EvaluationLimits,
    /// The steps of the required evaluation in progress.
    steps: crate::evaluation::StepCounter,
    /// The presence probe in progress, `None` outside one (`presence.rs`).
    probe: Option<presence::PresenceProbe>,
}

use std::sync::Arc;

use crate::pom::{ConstData, DeclarationKind, GenericArgumentNode, GenericParamData, BodyExpressionId, BodyExpressionKind, PomResolution, BodyTypeId};
use crate::types::{CheckedType, ConstTerm, FoldValues, GenericValue, RangeLength, WrittenNumber};

/// The most nested calls an evaluation follows: a call past it is a panic (§1 rule 11, Q5).
const CALL_DEPTH: usize = 1024;

impl<'d, 't> ConstEval<'d, 't> {
    /// The bounds that make an evaluation end (Appendix C.2).
    pub fn limits(&self) -> crate::evaluation::EvaluationLimits {
        self.limits
    }

    /// Bounds the evaluations that follow by `limits`; the previous bounds come back.
    pub fn set_limits(&mut self, limits: crate::evaluation::EvaluationLimits) -> crate::evaluation::EvaluationLimits {
        std::mem::replace(&mut self.limits, limits)
    }

    /// Runs `evaluation` as one required evaluation: the steps it takes are counted from zero, unless it is nested in another,
    /// whose steps it shares (Appendix C.2).
    pub(super) fn required<T>(&mut self, evaluation: impl FnOnce(&mut Self) -> T) -> T {
        self.steps.open();
        let result = evaluation(self);
        self.steps.close();
        result
    }

    /// Takes one step of the evaluation at `expr` (a call or a loop iteration): past the step limit it is `E0106`, naming the
    /// declaration the expression is written in.
    pub(super) fn take_step(&mut self, expr: BodyExpressionId) -> Result<(), ConstFault> {
        let taken = self.steps.step();
        if !self.limits.passed_by_steps(taken) {
            return Ok(());
        }
        let owner = self.design.declaration_data(self.design.expression_node(expr).owner);
        let name = owner.name.as_ref().map_or_else(String::new, |written| written.text.clone());
        let message = format!("the required evaluation in `{name}` passes the step limit of {} steps (Appendix C.2)", self.limits.steps);
        Err(ConstFault::Coded { expression: expr, code: ConstFault::PAST_A_LIMIT, message, label: "past the step limit" })
    }

    /// Reads the module params of the frame being lowered as `params` from here on; the previous ones come back.
    pub(in crate::elaboration) fn set_frame_params(&mut self, params: Bindings) -> Bindings {
        std::mem::replace(&mut self.frame_params, params)
    }

    /// The module params of the frame being lowered: the body's keys in its own module, the constants a hoisted placement bound
    /// in its frame (`enter_frame`). A template a callable param holds is read here (`placed_module`).
    pub(in crate::elaboration) fn frame_params(&self) -> &Bindings {
        &self.frame_params
    }

    /// What the generic parameters of the instance being lowered are replaced by.
    pub(crate) fn substitution(&self) -> &crate::types::Substitution {
        &self.substitution
    }

    /// Reads the generic parameters as `substitution` replaces them from here on; the previous one comes back.
    pub(crate) fn set_substitution(&mut self, substitution: crate::types::Substitution) -> crate::types::Substitution {
        std::mem::replace(&mut self.substitution, substitution)
    }

    /// Reads, from here on, each parameter of `arguments` as what it is given too, a const one folded over `params` and the ones before
    /// it; the substitution before comes back. One that does not fold gives nothing: what reads it says so.
    pub(in crate::elaboration) fn read_arguments(&mut self, arguments: &[(DeclarationId, GenericArgumentNode)], params: &Bindings) -> crate::types::Substitution {
        let outer = self.substitution.clone();
        for (parameter, argument) in arguments {
            let given = match argument {
                GenericArgumentNode::Type(ty) => self.typed_written(*ty).map(GenericValue::Type),
                GenericArgumentNode::Const(expression) => match self.value(*expression, params) {
                    Ok(TypeConstant::Integer(number)) => Some(GenericValue::Const(ConstTerm::Value(number))),
                    Ok(TypeConstant::Bool(flag)) => Some(GenericValue::Const(ConstTerm::Bool(flag))),
                    // a literal the check left without a width is held as wide as an integer may be
                    Ok(wide @ TypeConstant::Wide(_)) => self.wide_argument(*expression, wide).map(|number| GenericValue::Const(ConstTerm::Value(number))),
                    _ => None,
                },
            };
            if let Some(given) = given {
                self.substitution.bind(*parameter, given);
            }
        }
        outer
    }

    /// The number the const argument `expression` is when `wide`, its value, is held as a wide integer; `None` out of the range of one.
    fn wide_argument(&self, expression: BodyExpressionId, wide: TypeConstant) -> Option<i128> {
        match self.wide_value(&self.typed(expression)?, wide)? {
            Ok(number) => i128::try_from(number).ok(),
            Err(negative) => Some(negative),
        }
    }

    /// `ty` under the substitution of the instance being lowered, an array length written as an expression over the
    /// const parameters (`[f64; N + 1]`) folded to the number it is for these arguments (§3.8.3); one that does not
    /// fold stays generic, and the obligation of the instantiation reports it.
    pub(in crate::elaboration) fn resolved(&self, ty: &CheckedType) -> CheckedType {
        self.folded_lengths(&self.substitution.apply(ty))
    }

    /// The value of the integer const expression `expr` of the instance being lowered: its const parameters are
    /// the substitution's arguments. `None` when it does not fold.
    pub(in crate::elaboration) fn integer(&self, expr: BodyExpressionId) -> Option<u128> {
        WrittenNumber::of(self.design, expr).or_else(|| self.evaluated_here(expr))
    }

    /// The integer const expression `expr` evaluated by an evaluator of its own under what this instance binds: the types of the
    /// instance are read while a value is being computed, and reading one leaves no trace in it. `None` for an expression the check
    /// did not type and for one that has no value here.
    fn evaluated_here(&self, expr: BodyExpressionId) -> Option<u128> {
        if self.depth >= CALL_DEPTH {
            return None;
        }
        self.types.value_type(expr)?;
        self.types.folded_once(expr, |read| self.parameter_number(read), || self.apart()?.counted(expr))
    }

    /// An evaluator of its own under what this instance binds. `None` where this one is nested too deep for another.
    fn apart(&self) -> Option<ConstEval<'d, 't>> {
        if self.depth >= CALL_DEPTH {
            return None;
        }
        let mut apart = ConstEval::new(self.design, self.types);
        apart.set_limits(self.limits);
        apart.depth = self.depth + 1;
        apart.substitution = self.substitution.clone();
        apart.given_levels = self.given_levels.clone();
        apart.frame_params = self.frame_params.clone();
        // a param wider than 64 bits is an entry of this evaluator
        apart.wides = self.wides.clone();
        Some(apart)
    }

    /// The integer the const parameter or the param `parameter` is here.
    fn parameter_number(&self, parameter: DeclarationId) -> Option<i128> {
        match (self.substitution.get(parameter), self.frame_params.get(parameter)) {
            (Some(GenericValue::Const(ConstTerm::Value(number))), _) => Some(*number),
            (None, Some(TypeConstant::Integer(number))) => Some(number),
            _ => None,
        }
    }

    /// The value of the const expression `expr` over the params of the frame, when it is a non-negative integer of up to 128 bits. The
    /// range of an array, which stands where its length is asked (`GenericsSolver::canonical_range_length`), is its count of elements.
    pub(crate) fn counted(&mut self, expr: BodyExpressionId) -> Option<u128> {
        if let Some(range) = RangeLength::of(self.design, expr) {
            return self.range_count(&range);
        }
        let params = self.frame_params.clone();
        match self.value(expr, &params) {
            Ok(TypeConstant::Integer(value)) => u128::try_from(value).ok(),
            Ok(wide @ TypeConstant::Wide(_)) => self.wide_value(&self.typed(expr)?, wide)?.ok(),
            _ => None,
        }
    }

    /// The number of elements of `range`; `None` when a bound has no value here, or when it starts after its end.
    fn range_count(&self, range: &RangeLength) -> Option<u128> {
        let low = range.low.map_or(Some(0), |low| self.integer(low))?;
        let high = match range.high {
            Some(high) => self.integer(high)?.checked_add(u128::from(range.inclusive))?,
            None => match self.typed(range.array)? {
                CheckedType::Array(_, length) => u128::from(length.fixed()?),
                _ => return None,
            },
        };
        high.checked_sub(low)
    }

    /// An evaluator that knows only `values`: the number of each const parameter and each param of a module, and the type of each
    /// type parameter, whose constants an expression reads, with the level count its `T::WIDTH` is (§2). The literal variables a check in progress left in `types` are read
    /// as it settled them.
    pub(crate) fn over_numbers(design: &'d Design, types: &'t Types<'d>, values: &FoldValues) -> Self {
        let mut evaluator = ConstEval::new(design, types);
        evaluator.frame_params = values.params().clone();
        evaluator.substitution = types.settled_literals().clone();
        for (parameter, given) in values.types() {
            evaluator.substitution.bind(parameter, GenericValue::Type(given.clone()));
        }
        for (declaration, number) in values.numbers() {
            let value = i128::try_from(number).ok();
            match &design.declaration_data(declaration).kind {
                DeclarationKind::GenericParam(GenericParamData::Const { .. }) => {
                    value.into_iter().for_each(|value| evaluator.substitution.bind(declaration, GenericValue::Const(ConstTerm::Value(value))));
                }
                DeclarationKind::Param(_) => value.into_iter().for_each(|value| evaluator.frame_params.bind(declaration, TypeConstant::Integer(value))),
                _ => evaluator.given_levels.extend(u32::try_from(number).ok().map(|levels| (declaration, levels))),
            }
        }
        evaluator
    }

    /// `ty` with the const terms it holds, an array length, an integer width or an argument of a generic type, folded over the const
    /// arguments of the substitution; `T::WIDTH` is the level count of the type `T` is given (§2).
    pub(super) fn folded_lengths(&self, ty: &CheckedType) -> CheckedType {
        ty.replacing_terms(&|term| self.number_of(term).map(ConstTerm::Value).or_else(|| self.argument_here(term)))
    }

    /// The const term `term`, an argument of a generic type, as the `bool` or the negative number it is here (`Flag<{ n }>` over a param
    /// `n: bool`), which count nothing. `None` for a term of another type and for one that has no value here.
    fn argument_here(&self, term: &ConstTerm) -> Option<ConstTerm> {
        let ConstTerm::Expression(expression) = term else { return None };
        if !matches!(self.types.value_type(*expression)?, CheckedType::Bool | CheckedType::Integer(_)) {
            return None;
        }
        match self.apart()?.value(*expression, &self.frame_params) {
            Ok(TypeConstant::Bool(flag)) => Some(ConstTerm::Bool(flag)),
            Ok(TypeConstant::Integer(number)) => Some(ConstTerm::Value(number)),
            _ => None,
        }
    }

    /// The integer the const term `term` is in the instance being lowered, `None` for a parameter nothing gives and for an
    /// expression that does not fold. One read from another generic item folds over the arguments it is given.
    pub(in crate::elaboration) fn number_of(&self, term: &ConstTerm) -> Option<i128> {
        match term {
            ConstTerm::Value(number) => Some(*number),
            ConstTerm::Param(parameter) => match self.substitution.get(*parameter) {
                Some(GenericValue::Const(ConstTerm::Value(number))) => Some(*number),
                _ => None,
            },
            ConstTerm::Expression(expression) => self.integer(*expression).and_then(|count| i128::try_from(count).ok()),
            ConstTerm::Given(given) => {
                let given_type = |ty: &CheckedType| {
                    let ty = self.substitution.apply(ty);
                    let levels = self.types.repr_levels(&ty).or_else(|| ty.levels());
                    (ty, levels)
                };
                self.types.fold_with(given.expression(), given.values(&|argument| self.number_of(argument), &given_type)).and_then(|count| i128::try_from(count).ok())
            }
            ConstTerm::Placed(placed) => match self.frame_params.placed(placed)? {
                PlacedLength::One(number) => Some(number),
                PlacedLength::Several => None,
            },
            ConstTerm::Width(ty) => self.levels_here(ty).map(i128::from),
            ConstTerm::Bool(_) | ConstTerm::Inferred(_) => None,
        }
    }

    /// The number the const term `term` is over `params`, a `bool` as 0 or 1: an expression has the value the evaluator gives it, which
    /// wraps at the type it is written with (§1 rule 6), else the one it folds to.
    pub(in crate::elaboration) fn term_value(&mut self, term: &ConstTerm, params: &Bindings) -> Option<i128> {
        match term {
            ConstTerm::Bool(flag) => Some(i128::from(*flag)),
            ConstTerm::Expression(expression) => match self.value(*expression, params) {
                Ok(TypeConstant::Integer(number)) => Some(number),
                Ok(TypeConstant::Bool(flag)) => Some(i128::from(flag)),
                _ => self.number_of(term),
            },
            _ => self.number_of(term),
        }
    }

    /// The type the checker gave `expr` under the substitution of the instance being lowered.
    pub(in crate::elaboration) fn typed(&self, expr: BodyExpressionId) -> Option<CheckedType> {
        self.types.value_type(expr).map(|ty| self.resolved(ty))
    }

    /// The type of what `expr` folds to ([`ConstEval::fold`]): the one its `lift` gives it (§3.2.3), else its own.
    pub(in crate::elaboration) fn folded_type(&self, expr: BodyExpressionId) -> Option<CheckedType> {
        match self.types.lifted_type(expr) {
            Some(lifted) => Some(self.resolved(lifted)),
            None => self.typed(expr),
        }
    }

    /// The type of the port or signal `decl` when it is a carrier or an array of them, under the substitution.
    pub(in crate::elaboration) fn typed_carrier(&self, decl: DeclarationId) -> Option<CheckedType> {
        self.types.carrier(decl).map(|ty| self.resolved(ty))
    }

    /// The type of the port or signal `decl` when it is an array of carriers, under the substitution.
    pub(in crate::elaboration) fn typed_carrier_array(&self, decl: DeclarationId) -> Option<CheckedType> {
        self.types.carrier_array(decl).map(|ty| self.resolved(ty))
    }

    /// The type of the port or signal `decl` when it is an array of nodes, under the substitution.
    pub(in crate::elaboration) fn typed_node_array(&self, decl: DeclarationId) -> Option<CheckedType> {
        self.types.node_array(decl).map(|ty| self.resolved(ty))
    }

    /// The type of the binding `binding` under the substitution.
    pub(in crate::elaboration) fn typed_local(&self, binding: DeclarationId) -> Option<CheckedType> {
        self.types.local(binding).map(|ty| self.resolved(ty))
    }

    /// The type written at `ty` as the checker typed it, under no substitution: what names an instance the same way
    /// wherever it is asked (`impl_qualified_name`).
    pub(in crate::elaboration) fn written_as_declared(&self, ty: BodyTypeId) -> Option<CheckedType> {
        self.types.written(ty).cloned()
    }

    /// The header the check read for the trait `impl` `declaration`: its self type and its trait's arguments.
    pub(in crate::elaboration) fn impl_header(&self, declaration: DeclarationId) -> Option<&crate::types::ImplHeader> {
        self.types.impl_header(declaration)
    }

    /// The type the type node `ty` writes under the substitution.
    pub(in crate::elaboration) fn typed_written(&self, ty: BodyTypeId) -> Option<CheckedType> {
        self.types.written(ty).map(|ty| self.resolved(ty))
    }

    /// Whether the type written `ty` is a type parameter, as declared: under no instance's substitution.
    pub(in crate::elaboration) fn writes_a_type_parameter(types: &Types<'_>, ty: BodyTypeId) -> bool {
        matches!(types.written(ty), Some(CheckedType::Param(_)))
    }

    /// Whether the type written `ty` is an enum some variant of which carries a value. The answer is of the declaration as
    /// written, with no instance's substitution, which is why it needs no evaluator.
    pub(in crate::elaboration) fn writes_a_payload_enum(design: &Design, types: &Types<'_>, ty: BodyTypeId) -> bool {
        matches!(types.written(ty), Some(CheckedType::Enum(nominal)) if design.enum_carries_a_payload(nominal.declaration))
    }

    /// An evaluator for the checked design, with no cached constants or active bindings.
    pub fn new(design: &'d Design, types: &'t Types<'d>) -> Self {
        ConstEval { design, types, constants: BTreeMap::new(), evaluations: 0, locals: BTreeMap::new(), depth: 0, open_lets: Vec::new(), let_values: BTreeMap::new(), let_depth: 0, let_memo: let_memo::LetMemo::default(), choice_memo: choice_memo::ChoiceMemo::default(), functions: Vec::new(), named_functions: BTreeMap::new(), kept: kept_region::KeptRegion::default(), leaving: None, open_demands: Vec::new(), files: IncludedFiles::new(), param_texts: BTreeMap::new(), composites: Vec::new(), texts: Vec::new(), wides: Vec::new(), wides_taken: 0, wide_handles: std::collections::HashMap::new(), substitution: crate::types::Substitution::new(), given_levels: BTreeMap::new(), frame_params: Bindings::new(), templates: crate::elaboration::structure::templates::Templates::default(), held_trees: crate::elaboration::structure::templates::HeldTrees::default(), impls: types.impl_table(), limits: crate::evaluation::EvaluationLimits::default(), steps: crate::evaluation::StepCounter::default(), probe: None }
    }

    /// Remembers that a `str` param bound to `index` holds `text`.
    pub(in crate::elaboration) fn remember_text(&mut self, index: i128, text: &str) {
        self.param_texts.insert(index, Arc::from(text));
    }

    /// The text a `str` param bound to `index` holds; `None` for an index no param was bound to.
    pub(in crate::elaboration) fn remembered_text(&self, index: i128) -> Option<Arc<str>> {
        self.param_texts.get(&index).cloned()
    }

    /// How many `const` items this evaluator has folded, each counted once however many times
    /// it was read.
    pub fn evaluations(&self) -> usize {
        self.evaluations
    }

    /// How many files `include_str` has opened, one per distinct resolved path (§20 rule 3).
    pub fn files_read(&self) -> usize {
        self.files.reads()
    }

    /// The text of the `const` item `decl` of type `str`: the value its initializer evaluates to (§1.2.9), the file of an
    /// `include_str` read beside the source that holds the call, the first time (§20 rules 1 to 4).
    pub fn text(&mut self, decl: DeclarationId) -> Result<Arc<str>, ConstFault> {
        let data = self.design.declaration_data(decl);
        let DeclarationKind::Const(ConstData { value: Some(expr), .. }) = &data.kind else {
            return Err(ConstFault::NoValue { declaration: decl });
        };
        let expr = *expr;
        let value = self.fold_constant(decl)?;
        self.held_text(expr, value).map(|(_, text)| text)
    }

    /// The value of a `const` item, folded the first time it is asked for.
    pub fn constant(&mut self, decl: DeclarationId) -> Result<TypeConstant, ConstFault> {
        let value = self.fold_constant(decl)?;
        if self.composite_of(value).is_some() {
            return Err(match &self.design.declaration_data(decl).kind {
                DeclarationKind::Const(ConstData { value: Some(expr), .. }) => ConstFault::mistyped(*expr, "a composite value where a scalar is required"),
                _ => ConstFault::NoValue { declaration: decl },
            });
        }
        Ok(value)
    }

    /// What a `const` item folds to, a composite included, folded the first time it is asked for (at each read when its value
    /// reads the instance, `reads_instance`).
    pub(crate) fn fold_constant(&mut self, decl: DeclarationId) -> Result<TypeConstant, ConstFault> {
        let once = !self.reads_instance(decl);
        if let (true, Some(value)) = (once, self.constants.get(&decl)) {
            return Ok(*value);
        }
        let DeclarationKind::Const(ConstData { value: Some(expr), .. }) = &self.design.declaration_data(decl).kind else {
            return Err(ConstFault::NoValue { declaration: decl });
        };
        let expr = *expr;
        let outer = std::mem::take(&mut self.locals);
        self.open_demands.push(decl);
        // a `const` read by a `const` read by another is a chain nothing bounds
        let value = crate::stack::Stack::wide(|| self.fold(expr, &Bindings::new()));
        self.open_demands.pop();
        self.locals = outer;
        let value = value.map_err(|fault| match fault {
            ConstFault::Dynamic { expression: expr, what } => ConstFault::NotConstant { expression: expr, constant: decl, what },
            other => other,
        })?;
        self.evaluations += 1;
        if !once {
            return Ok(value);
        }
        let value = self.kept_value(value);
        self.constants.insert(decl, value);
        Ok(value)
    }

    /// Whether the value of the `const` item `decl` reads the instance it is read for: a trait's default (`Self` and the
    /// trait's parameters are the `impl`'s it is read through) or a constant of a generic `impl`. Its value is folded at each
    /// read, never kept for another (§3.7.1).
    pub(crate) fn reads_instance(&self, decl: DeclarationId) -> bool {
        self.design.declaration_data(decl).parent.is_some_and(|parent| match self.design.declaration_data(parent).kind {
            DeclarationKind::Trait(_) => true,
            DeclarationKind::Impl(_) => self.design.declaration_data(parent).generics_span.is_some(),
            _ => false,
        })
    }

    /// `value` as a scalar: a composite is refused, because its handle names an entry of this
    /// evaluator and means nothing outside it (`tree` gives a composite out).
    pub(super) fn scalar(&self, expr: BodyExpressionId, value: TypeConstant) -> Result<TypeConstant, ConstFault> {
        match self.composite_of(value) {
            Some(_) => Err(ConstFault::mistyped(expr, "a composite value where a scalar is required")),
            None => Ok(value),
        }
    }

    /// The value of `expr` with the params of `bindings` bound.
    pub fn value(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let value = self.fold(expr, bindings)?;
        self.scalar(expr, value)
    }

    /// The value of `expr` as it is written, with the params of `bindings` bound: an argument the checker lifted is not passed through its
    /// `lift` (the lowering of a body lifts the value it lowered, `lower_lift`).
    pub fn written_value(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        self.required(|this| {
            let value = this.fold_written(expr, bindings)?;
            this.scalar(expr, value)
        })
    }

    /// [`ConstEval::fold`] where a param is bound to its variant alone: what the variant carries is unknown, and a value
    /// that reads it is the fault of that read.
    fn over_variants(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        self.past_unbound(|constants| {
            let value = constants.fold(expr, bindings)?;
            let tree = constants.export(value);
            constants.all_known(&tree).map(|()| value)
        })
    }

    /// What `expr` folds to, a composite included: the evaluator's own recursion. An argument the checker lifted is the
    /// `lift` of its `Lift` impl applied to it (§3.2.3).
    pub(super) fn fold(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        if bindings.holds_variants() && !self.probing() {
            return self.over_variants(expr, bindings);
        }
        let carried = self.take_carry();
        let value = self.required(|this| this.fold_lifted(expr, bindings))?;
        // the one rule of a presence probe: an unknown leaves a fold only into a form that carries it (`presence.rs`)
        if !carried {
            self.read_known(expr, value)?;
        }
        Ok(value)
    }

    /// [`ConstEval::fold`] without the opening of an evaluation.
    fn fold_lifted(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let Some(lift) = self.types.lifted(expr).cloned() else { return self.fold_before_lift(expr, bindings) };
        // the argument of the `lift` is an argument of a call: a probe does not read it until something does (`presence.rs`)
        let value = self.payload_of(|this| this.fold_before_lift(expr, bindings))?;
        // the `lift` of a generic impl reads the impl's parameters as the check recorded them for this argument
        let outer = self.lift_substitution(expr, &lift)?.map(|own| self.set_substitution(own));
        let lifted = self.apply_function(expr, lift.item, vec![control::ControlArgument { value }]);
        if let Some(outer) = outer {
            self.set_substitution(outer);
        }
        lifted
    }

    /// What `expr` folds to before any lift: the function value it is (`control.rs`), else its value as written.
    fn fold_before_lift(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        if matches!(self.types.value_type(expr), Some(CheckedType::Fn(..)))
            && let Some(function) = self.function_value(expr, bindings)?
        {
            return Ok(self.function_constant(function));
        }
        self.fold_written(expr, bindings)
    }

    /// What the body of the `lift` of the instantiation `lift`, made at `site`, reads the parameters of its generic `impl` as: the arguments the
    /// check recorded (`M = 32` of `impl<const M: usize> Lift<Int<M>> for L` given `7`). `None` for an `impl` with none.
    fn lift_substitution(&mut self, site: BodyExpressionId, lift: &crate::types::Instantiation) -> Result<Option<crate::types::Substitution>, ConstFault> {
        let Some(owner) = self.design.declaration_data(lift.item).parent.filter(|owner| self.design.declaration_data(*owner).generics_span.is_some()) else { return Ok(None) };
        self.substitution_here(site, owner, &lift.arguments).map(Some)
    }

    /// What `expr` folds to as it is written, before any lift.
    fn fold_written(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        if let Some(held) = self.held_operand(expr, bindings) {
            return held;
        }
        if let Some(node) = self.named_node(expr, bindings) {
            return node;
        }
        let kind = self.design.expression_node(expr).kind.clone();
        match &kind {
            BodyExpressionKind::Literal(lit) => self.literal(expr, &lit.kind),
            BodyExpressionKind::Parenthesized(inner) => self.fold(*inner, bindings),
            BodyExpressionKind::Path(_) => self.path(expr, bindings),
            BodyExpressionKind::Tuple(items) => self.tuple_value(items, bindings),
            BodyExpressionKind::Array(items) => self.array_value(items, bindings),
            BodyExpressionKind::ArrayRepeat { element: elem, len } => self.repeat_value(expr, *elem, *len, bindings),
            // `Alias { .. }`: the chain's bindings, then the fields written (§8.6.9)
            BodyExpressionKind::Struct { .. } if let Some((module, fields)) = self.types.template_expression(expr) => {
                let fields = self.design.fields_through_alias(self.design.alias_named_by(expr), fields);
                self.template_literal(expr, module, &fields, bindings)
            }
            BodyExpressionKind::Struct { path, fields, .. } => self.struct_value(expr, *path, fields, bindings),
            // an item of a placed instance (`instance_reads.rs`)
            BodyExpressionKind::Field { .. } if let Some(item) = self.instance_item(expr, bindings) => item,
            BodyExpressionKind::Field { expression: recv, name, .. } => self.field_value(expr, *recv, &name.text, bindings),
            BodyExpressionKind::Index { expression: base, index } => self.index_value(expr, *base, *index, bindings),
            BodyExpressionKind::Range { low: lo, high: hi, inclusive } => self.range_value(*lo, *hi, *inclusive, bindings),
            BodyExpressionKind::Unary { op, expression: operand } => self.unary(expr, *op, *operand, bindings),
            BodyExpressionKind::Binary { op, left: lhs, right: rhs } => self.binary(expr, *op, *lhs, *rhs, bindings),
            // the forms that may have no value, or that leave (`control.rs`)
            BodyExpressionKind::If { .. } | BodyExpressionKind::Block(_) | BodyExpressionKind::While { .. } | BodyExpressionKind::Loop { .. } | BodyExpressionKind::For { .. } | BodyExpressionKind::Assign { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Break(_) | BodyExpressionKind::Continue | BodyExpressionKind::Return(_) => self.exec_value(expr, bindings),
            // `?`, the call of an `impl` of `Try`, which may leave (`control.rs`)
            BodyExpressionKind::Try(_) if matches!(self.types.callee(expr), Some(crate::types::Callee::Method(_))) => self.exec_value(expr, bindings),
            BodyExpressionKind::Call { callee, arguments: args, .. } if let Some(owner) = self.constructed(*callee) => self.constructor_value(expr, owner, &args.iter().map(|a| a.value).collect::<Vec<_>>(), bindings),
            BodyExpressionKind::Call { arguments: args, .. } => self.call(expr, &args.iter().map(|a| a.value).collect::<Vec<_>>(), bindings),
            BodyExpressionKind::MethodCall { receiver: recv, arguments: args, .. } => self.method(expr, *recv, &args.iter().map(|a| a.value).collect::<Vec<_>>(), bindings),
            BodyExpressionKind::Cast { expression: operand, .. } => self.cast(expr, *operand, bindings),
            _ => Err(ConstFault::without_row(expr, "this form in a const expression")),
        }
    }

    /// The integer type the checker gave `expr`, as the width and sign the evaluator wraps to.
    pub(super) fn width(&self, expr: BodyExpressionId) -> Option<Width> {
        self.typed(expr).and_then(|ty| Width::of(&ty))
    }

    /// The level count of `T::WIDTH` inside an instance: `T` is a type parameter the substitution replaces by a
    /// type with a `Repr` (§2), alone or in the type the path names (`Option::<T>::WIDTH`). `None` when `expr` is no such path or
    /// `T` has no argument here.
    pub(in crate::elaboration) fn parameter_levels(&self, expr: BodyExpressionId) -> Option<u32> {
        if let Some(open) = self.types.open_width(expr) {
            return self.levels_here(open);
        }
        let BodyExpressionKind::Path(path) = &self.design.expression_node(expr).kind else { return None };
        let segments = &self.design.path_node(*path).segments;
        let [owner, member] = segments.as_slice() else { return None };
        if !self.design.language_items().names(member.resolution, crate::pom::LanguageItem::ReprWidth) {
            return None;
        }
        let PomResolution::Declaration(parameter) = owner.resolution else { return None };
        self.parameter_width(parameter)
    }

    /// The level count of `ty` in the instance being lowered; `None` while it reads a parameter nothing gives.
    fn levels_here(&self, ty: &CheckedType) -> Option<u32> {
        if let CheckedType::Param(parameter) = ty {
            return self.parameter_width(*parameter);
        }
        let given = self.substitution.instantiate(self.types, ty);
        if given.has_param() { None } else { self.types.repr_levels(&given) }
    }

    /// The level count of the type the substitution gives the type parameter `parameter`.
    pub(in crate::elaboration) fn parameter_width(&self, parameter: DeclarationId) -> Option<u32> {
        if let Some(levels) = self.given_levels.get(&parameter) {
            return Some(*levels);
        }
        match self.substitution.get(parameter)? {
            GenericValue::Type(ty) => self.types.repr_levels(ty).or_else(|| ty.levels()),
            _ => None,
        }
    }

}

/// The width and sign of an integer type: what a result wraps to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Width {
    pub(super) bits: u32,
    pub(super) signed: bool,
}

impl Width {
    /// The width of an integer type of at most 64 bits; a wider one is a `DynamicInteger` (`numbers.rs`).
    pub(super) fn of(ty: &CheckedType) -> Option<Width> {
        match *ty {
            CheckedType::UnsignedInteger(n) if n <= 64 => Some(Width { bits: n, signed: false }),
            CheckedType::Integer(n) if n <= 64 => Some(Width { bits: n, signed: true }),
            _ => None,
        }
    }

    /// `v` modulo `2^bits` (§1 rule 6), held as the compiled code holds it: below `2^bits`
    /// unsigned, sign-extended signed.
    pub(super) fn wrap(self, v: i128) -> TypeConstant {
        let modulus = 1i128 << self.bits;
        let low = v.rem_euclid(modulus);
        TypeConstant::Integer(if self.signed && low >= modulus / 2 { low - modulus } else { low })
    }

    /// The value of `v` modulo `2^bits` as an `i128`, for a running product.
    pub(super) fn wrapped(self, v: i128) -> i128 {
        match self.wrap(v) {
            TypeConstant::Integer(w) => w,
            _ => v,
        }
    }

    /// `v` clamped to the range of this type (`saturating_*`).
    pub(super) fn clamp(self, v: i128) -> i128 {
        let (min, max) = if self.signed { (-(1i128 << (self.bits - 1)), (1i128 << (self.bits - 1)) - 1) } else { (0, (1i128 << self.bits) - 1) };
        v.clamp(min, max)
    }

    /// `x as` this type (G4): truncated toward zero, saturated to the type's range, NaN as 0.
    pub(super) fn saturate(self, x: f64) -> TypeConstant {
        if x.is_nan() {
            return TypeConstant::Integer(0);
        }
        let (min, max) = if self.signed { (-(1i128 << (self.bits - 1)), (1i128 << (self.bits - 1)) - 1) } else { (0, (1i128 << self.bits) - 1) };
        // `as i128` truncates toward zero and saturates; the range of 64 bits fits in it.
        TypeConstant::Integer((x as i128).clamp(min, max))
    }
}
