//! Operators are functions of traits (Appendix H.10): `a + b`, `a & b`, `!a`, `a << k`, `a == b` and the others are the function of the
//! one `impl` of the operator's trait whose type is the left operand's and whose `Rhs` is the right operand's, and take the `Out` that
//! `impl` gives. Every type goes one way: its `impl`s are asked who runs the operator. An `impl` with a body and a bound of a type
//! parameter are called, and the call is recorded; an `impl` whose body the engine gives and a derive take two operands of one type,
//! and no call is recorded; with none the operator is `E0180` naming the missing `impl`.

use crate::msl::Span;
use crate::pom::{BodyArgument, BinaryOperator, BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, FileId, LanguageItem, PomResolution};

use super::ExpressionTyping;
use super::expression::OperandType;
use crate::types::traits::derives::DerivedTrait;
use crate::types::generics::bounds::BoundCheck;
use crate::types::{AssociatedName, Callee, CheckedType, GenericValue};
use super::literal_variables::{LiteralVariables, WidthChoice};
use super::methods::ImplCandidate;

/// An operator whose meaning on a library type is a trait function (H.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OperatorTrait {
    /// `a & b`.
    BitAnd,
    /// `a | b`.
    BitOr,
    /// `a ^ b`.
    BitXor,
    /// `!a`.
    Not,
    /// `a << k`.
    Shl,
    /// `a >> k`.
    Shr,
    /// `a == b`.
    Eq,
    /// `a != b`.
    Ne,
    /// `a + b`.
    Add,
    /// `a - b`.
    Sub,
    /// `a * b`.
    Mul,
    /// `a / b`.
    Div,
    /// `a % b`.
    Rem,
    /// `-a`.
    Neg,
    /// `a < b`.
    LessThan,
    /// `a <= b`.
    LessEqual,
    /// `a > b`.
    GreaterThan,
    /// `a >= b`.
    GreaterEqual,
}

impl OperatorTrait {
    /// The trait of a binary operator, `None` for an operator no trait names (§1.5, H.10 rule 5).
    pub(super) fn of_binary(op: BinaryOperator) -> Option<OperatorTrait> {
        match op {
            BinaryOperator::BitAnd => Some(Self::BitAnd),
            BinaryOperator::BitOr => Some(Self::BitOr),
            BinaryOperator::BitXor => Some(Self::BitXor),
            BinaryOperator::Shl => Some(Self::Shl),
            BinaryOperator::Shr => Some(Self::Shr),
            BinaryOperator::Eq => Some(Self::Eq),
            BinaryOperator::Ne => Some(Self::Ne),
            BinaryOperator::Add => Some(Self::Add),
            BinaryOperator::Sub => Some(Self::Sub),
            BinaryOperator::Mul => Some(Self::Mul),
            BinaryOperator::Div => Some(Self::Div),
            BinaryOperator::Rem => Some(Self::Rem),
            BinaryOperator::LessThan => Some(Self::LessThan),
            BinaryOperator::LessEqual => Some(Self::LessEqual),
            BinaryOperator::GreaterThan => Some(Self::GreaterThan),
            BinaryOperator::GreaterEqual => Some(Self::GreaterEqual),
            _ => None,
        }
    }

    /// Whether the operator is one of `PartialEq` or `PartialOrd`, which give a `bool` for two operands of one type.
    fn is_comparison(self) -> bool {
        matches!(self.trait_item(), LanguageItem::PartialEq | LanguageItem::PartialOrd)
    }

    /// Whether the operator is `<<` or `>>`, whose right operand is an amount of its own type.
    fn is_shift(self) -> bool {
        matches!(self, Self::Shl | Self::Shr)
    }

    /// The library trait of the operator (H.10), whose name messages give.
    pub(super) fn trait_item(self) -> LanguageItem {
        match self {
            Self::BitAnd => LanguageItem::BitAnd,
            Self::BitOr => LanguageItem::BitOr,
            Self::BitXor => LanguageItem::BitXor,
            Self::Not => LanguageItem::Not,
            Self::Shl => LanguageItem::Shl,
            Self::Shr => LanguageItem::Shr,
            Self::Eq | Self::Ne => LanguageItem::PartialEq,
            Self::Add => LanguageItem::Add,
            Self::Sub => LanguageItem::Sub,
            Self::Mul => LanguageItem::Mul,
            Self::Div => LanguageItem::Div,
            Self::Rem => LanguageItem::Rem,
            Self::Neg => LanguageItem::Neg,
            Self::LessThan | Self::LessEqual | Self::GreaterThan | Self::GreaterEqual => LanguageItem::PartialOrd,
        }
    }

    /// The trait function the operator calls, as a library item (`BitAnd::bitand`).
    fn function_item(self) -> LanguageItem {
        match self {
            Self::BitAnd => LanguageItem::BitAndFunction,
            Self::BitOr => LanguageItem::BitOrFunction,
            Self::BitXor => LanguageItem::BitXorFunction,
            Self::Not => LanguageItem::NotFunction,
            Self::Shl => LanguageItem::ShlFunction,
            Self::Shr => LanguageItem::ShrFunction,
            Self::Eq => LanguageItem::EqualFunction,
            Self::Ne => LanguageItem::NotEqualFunction,
            Self::Add => LanguageItem::AddFunction,
            Self::Sub => LanguageItem::SubFunction,
            Self::Mul => LanguageItem::MulFunction,
            Self::Div => LanguageItem::DivFunction,
            Self::Rem => LanguageItem::RemFunction,
            Self::Neg => LanguageItem::NegFunction,
            Self::LessThan => LanguageItem::LessThanFunction,
            Self::LessEqual => LanguageItem::LessEqualFunction,
            Self::GreaterThan => LanguageItem::GreaterThanFunction,
            Self::GreaterEqual => LanguageItem::GreaterEqualFunction,
        }
    }

    /// The operator as written, for messages.
    pub(super) fn symbol(self) -> &'static str {
        match self {
            Self::BitAnd => "&",
            Self::BitOr => "|",
            Self::BitXor => "^",
            Self::Not => "!",
            Self::Shl => "<<",
            Self::Shr => ">>",
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Rem => "%",
            Self::Neg => "-",
            Self::LessThan => "<",
            Self::LessEqual => "<=",
            Self::GreaterThan => ">",
            Self::GreaterEqual => ">=",
        }
    }
}

impl ExpressionTyping<'_, '_> {
    /// The type of `whole`, the operator `operator` before `operand`, whose type is `found`: of the operand when the engine runs it, the
    /// `Out` of the call otherwise. `None` after a diagnostic, the operand's among them.
    pub(super) fn unary_operation(&mut self, whole: BodyExpressionId, operator: OperatorTrait, operand: BodyExpressionId, found: Option<CheckedType>) -> Option<CheckedType> {
        let ty = self.operand_read(operator, operand, found)?;
        if self.engine_takes(operator, &ty, None) { Some(ty) } else { self.operator_call(whole, operator, operand, &ty, None) }
    }

    /// The type of `whole`, `lhs operator rhs`. What the engine runs takes two operands of one type (a shift, an amount of any integer
    /// type), and the operand that says more of the type is typed first; everything else is the call of the `impl` or the bound, which
    /// the left operand's type gives.
    pub(super) fn binary_operation(&mut self, whole: BodyExpressionId, operator: OperatorTrait, lhs: BodyExpressionId, rhs: BodyExpressionId) -> Option<CheckedType> {
        let shift = operator.is_shift();
        let waits = !shift && self.operands_wait_for_use(whole, lhs, rhs);
        let (first, second) = if shift { (lhs, rhs) } else { self.in_typing_order(lhs, rhs) };
        let found = self.infer(first);
        let Some(first_type) = self.operand_read(operator, first, found) else {
            self.infer(second);
            return operator.is_comparison().then_some(CheckedType::Bool);
        };
        if first_type == CheckedType::Never {
            self.infer(second);
            return Some(first_type);
        }
        // the right operand chooses between the engine and an `impl`, unless the engine runs its type and the left one takes that type
        let (left, other, chooses) = if first == lhs {
            (first_type, rhs, Some(rhs))
        } else if self.engine_runs(operator, &first_type) {
            (first_type, lhs, None)
        } else {
            (self.left_beside(lhs, first_type)?, rhs, Some(rhs))
        };
        if !self.engine_takes(operator, &left, chooses) {
            return self.operator_call(whole, operator, lhs, &left, Some(rhs));
        }
        if shift {
            self.shift_amount(rhs);
            return Some(left);
        }
        self.check(other, &left);
        if operator.trait_item() == LanguageItem::PartialEq {
            self.trait_typing().reach_part_equal_functions(&left);
        }
        // beside an item read through a template the literal has the type of the item, which its module gives (§8.4.8): no default chooses it
        let operands = if waits || self.modules().is_open_type_of_an_item(&left) { left } else { self.operands_chosen_by_trait(operator, &left) };
        Some(if operator.is_comparison() { CheckedType::Bool } else { operands })
    }

    /// The type of the left operand `lhs`, typed after a right operand of the type `right` that the engine does not take: a literal has the
    /// type its digits say, and a form that waits for its type takes the one beside it.
    fn left_beside(&mut self, lhs: BodyExpressionId, right: CheckedType) -> Option<CheckedType> {
        if matches!(self.operand_type(lhs), OperandType::FloatLiteral | OperandType::IntegerLiteral) {
            return self.infer(lhs);
        }
        self.check(lhs, &right);
        Some(right)
    }

    /// The type `found` of `operand`, the first one `operator` reads. An item read through a template has the type its use wants (§8.4.8):
    /// where the operator says none, that is an `f64`, or a `bool` for an operator no float has.
    fn operand_read(&mut self, operator: OperatorTrait, operand: BodyExpressionId, found: Option<CheckedType>) -> Option<CheckedType> {
        if found.as_ref().is_some_and(|ty| self.engine_runs(operator, ty)) || self.modules().template_read_of(operand).is_none() {
            return found;
        }
        let wanted = if self.engine_runs(operator, &CheckedType::F64) { CheckedType::F64 } else { CheckedType::Bool };
        self.check(operand, &wanted);
        Some(wanted)
    }

    /// Whether the engine runs `operator` on two operands of the type `ty` (H.10 rule 3): an `impl` of its trait for `ty` leaves its body to
    /// the engine, or `ty` has the trait by its derive or its parts. The negation of an integer is `0 - x` (§1.5.20), so a type whose
    /// subtraction the engine runs has it with no `impl` of `Neg`. A library that declares no such trait has no `impl` to ask, and the
    /// engine's operator is the only one.
    fn engine_runs(&mut self, operator: OperatorTrait, ty: &CheckedType) -> bool {
        if self.state.design.language_items().declaration(operator.function_item()).is_none() {
            return true;
        }
        let functions = self.operator_functions(operator, ty);
        functions.into_iter().any(|function| self.is_run_by_the_engine(function))
            || DerivedTrait::of_item(operator.trait_item()).is_some_and(|which| self.trait_typing().has_by_parts(ty, which))
            || (operator == OperatorTrait::Neg && self.engine_runs(OperatorTrait::Sub, ty))
    }

    /// Whether the engine gives the body of `function` (`extern "intrinsic"`).
    fn is_run_by_the_engine(&self, function: DeclarationId) -> bool {
        self.state.design.declaration_data(function).kind.is_intrinsic()
    }

    /// Whether the engine, and no call, runs `operator` on a left operand of the type `ty` with `rhs` on its right. Where `ty` also has an
    /// `impl` with a body, for another `Rhs` (`impl BitAnd<Logic> for bool`), the type of the right operand chooses between the two (H.10
    /// rule 1). An exit computes nothing, so it is no call either.
    pub(super) fn engine_takes(&mut self, operator: OperatorTrait, ty: &CheckedType, rhs: Option<BodyExpressionId>) -> bool {
        if *ty == CheckedType::Never {
            return true;
        }
        if !self.engine_runs(operator, ty) {
            return false;
        }
        let functions = self.operator_functions(operator, ty);
        let written: Vec<DeclarationId> = functions.iter().copied().filter(|function| !self.is_run_by_the_engine(*function)).collect();
        let Some(rhs) = rhs.filter(|_| !written.is_empty()) else { return true };
        if written.len() == functions.len() {
            return self.parts_take(operator.trait_item(), ty, rhs);
        }
        // a bare literal is of the engine's own type, and is typed when it meets the operand beside it
        self.integer_literal_text(rhs).is_some() || !self.a_written_impl_takes(&written, ty, rhs)
    }

    /// Whether one of the `impl` functions `written` for `ty` takes `rhs`, whose type is not `ty` itself.
    fn a_written_impl_takes(&mut self, written: &[DeclarationId], ty: &CheckedType, rhs: BodyExpressionId) -> bool {
        let Some(found) = self.typed_arguments(&[rhs]).1.pop() else { return false };
        if found.fits(ty) && self.state.literals.admits(&found, ty) {
            return false;
        }
        !self.impls_taking_operands(written, ty, rhs).is_empty()
    }

    /// Of the `impl` functions `functions` of an operator, those that take a left operand of the type `lhs_ty` and `rhs` on its right. An
    /// integer literal on the left is weighed as an argument is (§1.4.9): by the `impl`s whose integer type holds its values, by its type
    /// alone when none that takes `rhs` does, and by the default `i32` when several take both.
    fn impls_taking_operands(&mut self, functions: &[DeclarationId], lhs_ty: &CheckedType, rhs: BodyExpressionId) -> Vec<ImplCandidate> {
        let found = std::slice::from_ref(lhs_ty);
        let taking = LiteralVariables::weighed_by_type_when_untaken(self, found, |this| {
            let receiving = this.receiving_impls(functions, lhs_ty);
            this.accepting_arguments(&receiving, &[rhs])
        }, |taking| !taking.is_empty());
        LiteralVariables::by_the_integer_default(self, found, taking, |this, defaulted, candidate| this.state.literals.takes_as(&defaulted[0], &candidate.own))
    }

    /// Of the `impl` functions `functions` of an operator, those that take a left operand of the type `lhs_ty`, each with the self type it
    /// reads the operand as: an impl for `G<f32>` takes a `G` whose field is an open float literal, one for `G<f64>` too, and one for
    /// `G<u8>` does not (§1.4.2).
    fn receiving_impls(&mut self, functions: &[DeclarationId], lhs_ty: &CheckedType) -> Vec<ImplCandidate> {
        functions.iter().filter_map(|function| {
            let own = self.receiver_taken_by(*function, lhs_ty)?;
            let entry = self.state.design.declaration_data(*function).parent.filter(|owner| matches!(self.state.design.declaration_data(*owner).kind, DeclarationKind::Impl(_)));
            Some(ImplCandidate { entry, function: *function, own })
        }).collect()
    }

    /// Whether the trait `item` that `ty` has by its derive or its parts takes `other` on its right: a derive is an `impl` with the type
    /// itself as `Rhs` (H.8 rules 2 and 3), so beside an `impl PartialEq<u8> for S` the type of the right operand chooses between them.
    pub(super) fn parts_take(&mut self, item: LanguageItem, ty: &CheckedType, other: BodyExpressionId) -> bool {
        let Some(which) = DerivedTrait::of_item(item) else { return false };
        if !self.trait_typing().has_by_parts(ty, which) {
            return false;
        }
        match self.typed_arguments(&[other]).1.first() {
            Some(found) => found.fits(ty) && self.state.literals.admits(found, ty),
            None => self.waiting_form(other).is_some_and(|form| form.fits(ty)),
        }
    }

    /// Checks `operand`, the left or only one of the operator `whole`, where a number of the type `expected` is wanted of the operator, with
    /// the operand on its right in `rhs`. `None` when the engine runs the operator on it: it is a number of that type, or its mismatch is
    /// reported. Else the type the operand has of its own, for the caller to call the operator on (`impl Neg<u8> for Grams`): the `Out` of
    /// the call, never the operand, meets what is expected, and with no `impl` it is refused (H.10 rules 1 and 5).
    pub(super) fn operand_of_an_impl(&mut self, operator: OperatorTrait, operand: BodyExpressionId, rhs: Option<BodyExpressionId>, expected: &CheckedType, code: &'static str) -> Option<CheckedType> {
        let node = self.state.design.expression_node(operand).clone();
        if let BodyExpressionKind::Parenthesized(inner) = node.kind {
            let own = self.operand_of_an_impl(operator, inner, rhs, expected, code);
            match &own {
                Some(own) => self.state.result.expressions[operand.index()] = Some(own.clone()),
                None => self.settle_checked(operand, Some(expected.clone()), expected),
            }
            return own;
        }
        if self.modules().template_read_of(operand).is_some() {
            self.check_as(operand, expected, code);
            return None;
        }
        let file = self.file_of_expression(operand);
        self.state.values.refused_operands.remove(&operand);
        let outer = self.state.values.offered_operand.replace(operand);
        let found = self.expected_flow(operand, &node, file, expected, code);
        self.state.values.offered_operand = outer;
        // an event read is a `bool` only where one is wanted, which its own diagnostic says (§13 rules 2 and 8)
        let reads_an_event = self.state.result.event_reads.contains(&operand);
        if let Some(own) = found.as_ref().filter(|own| !reads_an_event && !self.engine_takes(operator, own, rhs)) {
            self.state.result.expressions[operand.index()] = Some(own.clone());
            return Some(own.clone());
        }
        let refused = self.report_found_mismatch(operand, file, node.span, found.clone(), expected, code);
        if let Some(own) = found.clone().filter(|_| refused) {
            self.state.values.refused_operands.insert(operand, own);
        }
        self.settle_checked(operand, found, expected);
        None
    }

    /// `lhs || rhs` or `lhs && rhs` where `lhs` has the type `lhs_ty`, which is no `bool` and no `Event`: the call `LogicalOr::logical_or(lhs, || rhs)`
    /// (`LogicalAnd::logical_and` for `&&`) of the one `impl` for `lhs_ty`, whose `Rhs` the right operand is checked against and whose
    /// `Out` the expression has (H.10). `E0180` naming the trait when `lhs_ty` has no `impl`, and for a type parameter the bound to
    /// write; `None` after a diagnostic.
    pub(in crate::types) fn logical_operator_call(&mut self, whole: BodyExpressionId, is_and: bool, lhs_ty: &CheckedType, rhs: BodyExpressionId) -> Option<CheckedType> {
        let (file, span) = (self.file_of_expression(whole), self.state.design.expression_node(whole).span);
        let (trait_item, function_item, symbol) = if is_and { (LanguageItem::LogicalAnd, LanguageItem::LogicalAndFunction, "&&") } else { (LanguageItem::LogicalOr, LanguageItem::LogicalOrFunction, "||") };
        let trait_declaration = self.state.design.language_items().declaration(trait_item);
        let headers = match lhs_ty {
            CheckedType::Param(param) => self.bound_logical_headers(*param, function_item, trait_declaration),
            _ => self.state.traits.library_functions(function_item, lhs_ty).into_iter().filter_map(|function| {
                let owner = self.state.design.declaration_data(function).parent?;
                let (_, arguments) = BoundCheck::new(self).impl_header(owner, trait_declaration?, lhs_ty)?;
                Some((function, arguments))
            }).collect(),
        };
        // only the impls that take the receiver: a struct whose field is an open float literal is taken by the impl of each width
        let headers: Vec<(DeclarationId, Vec<GenericValue>)> = headers.into_iter().filter(|(function, _)| self.receiver_taken_by(*function, lhs_ty).is_some()).collect();
        let Some(rhs_ty) = self.infer(rhs) else { return None };
        let taking: Vec<&(DeclarationId, Vec<GenericValue>)> = headers.iter().filter(|(_, arguments)| matches!(arguments.first(), Some(GenericValue::Type(wanted)) if rhs_ty.fits(wanted) && self.state.literals.admits(&rhs_ty, wanted))).collect();
        let name = lhs_ty.source_name(self.state.design);
        let trait_name = self.state.design.language_items().declaration(trait_item).and_then(|decl| self.state.design.declaration_data(decl).name.as_ref()).map_or_else(String::new, |name| name.text.clone());
        match taking.as_slice() {
            [(function, arguments)] => {
                // the chosen impl settles the receiver's open widths, in the one write of a choice, as any operator's does
                if !matches!(lhs_ty, CheckedType::Param(_)) && let Some(own) = self.receiver_taken_by(*function, lhs_ty) {
                    self.receiver_settled(lhs_ty, own);
                }
                // the call the expression makes is the `impl`'s function, whose closure argument the lowering builds from `rhs`; through a
                // bound it is the trait's function, which the instance dispatches to the `impl` of its type (rule of every operator)
                let callee = if matches!(lhs_ty, CheckedType::Param(_)) { Callee::Bound { item: *function } } else { Callee::Method(*function) };
                self.state.result.callees.insert(whole, callee);
                self.reach(*function);
                // through a bound every `impl` of the trait function may be the one an instance picks, as for any method (`method_call_of`)
                if matches!(lhs_ty, CheckedType::Param(_)) {
                    let implementations = self.state.traits.implementations_of(*function);
                    implementations.into_iter().for_each(|item| self.reach(item));
                }
                match arguments.get(1) {
                    Some(GenericValue::Type(out)) => Some(out.clone()),
                    _ => Some(lhs_ty.clone()),
                }
            }
            [] => {
                let message = if matches!(lhs_ty, CheckedType::Param(_)) {
                    format!("mismatched types: `{name}` has no `{trait_name}`, so `{symbol}` does not apply to it: add `{name}: {trait_name}` to its bounds (Appendix H.10)")
                } else if headers.is_empty() {
                    format!("mismatched types: `{name}` has no `{trait_name}`, so `{symbol}` does not apply to it (Appendix H.10)")
                } else {
                    format!("mismatched types: no `impl {trait_name}` of `{name}` takes `{}` as its right operand (Appendix H.10)", rhs_ty.source_name(self.state.design))
                };
                self.coded(file, "E0180", span, message, "an operator no `impl` gives");
                None
            }
            several => {
                let functions: Vec<DeclarationId> = several.iter().map(|(function, _)| *function).collect();
                self.ambiguous_logical_operator(file, span, (symbol, &trait_name), lhs_ty, &functions);
                None
            }
        }
    }

    /// The function of the logical trait (`function_item`) with the arguments the bounds of the type parameter `param` give the trait
    /// (`Rhs`, `Out`, the defaults filled): what an `impl` header is for a concrete type, so an operator through a bound takes the
    /// bound's trait as every other operator does.
    fn bound_logical_headers(&mut self, param: DeclarationId, function_item: LanguageItem, trait_declaration: Option<DeclarationId>) -> Vec<(DeclarationId, Vec<GenericValue>)> {
        let design = self.state.design;
        let Some(name) = design.language_items().declaration(function_item).and_then(|function| design.declaration_data(function).name.as_ref().map(|name| name.text.clone())) else { return Vec::new() };
        let given = self.generics().trait_member_candidates(param, AssociatedName::function(&name));
        given.into_iter().filter(|(function, _)| self.trait_of_function(*function) == trait_declaration).filter_map(|(function, arguments)| Some((function, arguments?.values))).collect()
    }

    /// `E0181` for `symbol` on `lhs_ty`: the `impl` functions `functions` of `trait_name` all take the operands. Impls for two
    /// float widths of the receiver (`H<f32>` and `H<f64>`) are named by the self types they read it as (§1.4.2).
    fn ambiguous_logical_operator(&mut self, file: FileId, span: Span, (symbol, trait_name): (&str, &str), lhs_ty: &CheckedType, functions: &[DeclarationId]) {
        let owns: Vec<CheckedType> = functions.iter().filter_map(|function| self.receiver_taken_by(*function, lhs_ty)).collect();
        if owns.windows(2).all(|pair| pair[0] == pair[1]) {
            let name = lhs_ty.source_name(self.state.design);
            self.ambiguous_operator_named(file, span, symbol, &name, trait_name);
            return;
        }
        let named: Vec<String> = owns.iter().map(|own| format!("`{trait_name}` for `{}`", own.source_name(self.state.design))).collect();
        let message = format!("the impls {} each take the operands of `{symbol}`, whose float widths nothing fixes: the operator is ambiguous (§1.4.2)", named.join(" and "));
        self.coded(file, "E0181", span, message, "an operator two impls give");
    }

    /// `E0181` for `symbol` on `name`: two `impl`s of `trait_name` take the operands.
    fn ambiguous_operator_named(&mut self, file: FileId, span: Span, symbol: &str, name: &str, trait_name: &str) {
        self.coded(file, "E0181", span, format!("`{symbol}` on `{name}` is given by two `impl {trait_name}` that both take its operands, and nothing says which one is wanted (D-6)"), "an operator two impls give");
    }

    /// The functions of the trait of `operator` that the type `ty` has as a project's `impl`s.
    fn operator_functions(&mut self, operator: OperatorTrait, ty: &CheckedType) -> Vec<DeclarationId> {
        self.state.traits.library_functions(operator.function_item(), ty)
    }

    /// Whether a bound of the type parameter `param` (or a supertrait of one) is the trait of `operator`, which gives the
    /// function the operator calls.
    pub(super) fn bound_gives_operator(&mut self, param: DeclarationId, operator: OperatorTrait) -> bool {
        let design = self.state.design;
        let Some(name) = design.language_items().declaration(operator.function_item()).and_then(|function| design.declaration_data(function).name.as_ref().map(|name| name.text.clone())) else { return false };
        let own_trait = design.language_items().declaration(operator.trait_item());
        let given = self.generics().trait_member_candidates(param, AssociatedName::function(&name));
        given.iter().any(|(function, _)| self.trait_of_function(*function) == own_trait)
    }

    /// `lhs op rhs` where `lhs` has the type parameter `param`: the call `Tr::f(lhs, rhs)` of the trait its bounds give, the
    /// one call `lhs.f(rhs)` makes (D-10), so the bound's arguments pick the `impl` the instance runs. `E0180` naming the
    /// missing bound when no bound of `param` is the operator's trait.
    fn bound_operator_call(&mut self, whole: BodyExpressionId, operator: OperatorTrait, lhs: BodyExpressionId, param: DeclarationId, rhs: Option<BodyExpressionId>) -> Option<CheckedType> {
        let design = self.state.design;
        let file = self.file_of_expression(whole);
        let span = design.expression_node(whole).span;
        let name = design.language_items().declaration(operator.function_item()).and_then(|function| design.declaration_data(function).name.as_ref().map(|name| name.text.clone()))?;
        if !self.bound_gives_operator(param, operator) {
            self.operator_refused(file, span, operator, &CheckedType::Param(param), rhs, true);
            return None;
        }
        let args: Vec<BodyArgument> = rhs.map(|value| BodyArgument { name: None, forward: false, value, resolution: PomResolution::Unresolved, span: design.expression_node(value).span }).into_iter().collect();
        self.generics().parameter_method(param, &name, span, &args, file, (whole, lhs))
    }

    /// The type of `whole`, `lhs op rhs` (or `op lhs` when `rhs` is `None`), where `lhs` has the type
    /// `lhs_ty`: the result of the one `impl` function of the trait for `lhs_ty` and the type of `rhs`,
    /// recorded as the call `whole` makes. `E0180` when no `impl` serves the two operand types, `E0181` when two serve
    /// them (D-6); `None` after a diagnostic.
    pub(super) fn operator_call(&mut self, whole: BodyExpressionId, operator: OperatorTrait, lhs: BodyExpressionId, lhs_ty: &CheckedType, rhs: Option<BodyExpressionId>) -> Option<CheckedType> {
        let file = self.file_of_expression(whole);
        let span = self.state.design.expression_node(whole).span;
        if let CheckedType::Param(param) = lhs_ty {
            return self.bound_operator_call(whole, operator, lhs, *param, rhs);
        }
        let candidates = self.operator_functions(operator, lhs_ty);
        let receiving = match rhs {
            Some(rhs) if lhs_ty.is_open_integer() => self.impls_taking_operands(&candidates, lhs_ty, rhs),
            _ => self.receiving_impls(&candidates, lhs_ty),
        };
        let chosen = match (receiving.as_slice(), rhs) {
            ([only], _) => Some(only.clone()),
            ([], _) => None,
            (several, Some(rhs)) => {
                let accepting = self.accepting_arguments(several, &[rhs]);
                // two `impl`s that take the operands (a float literal whose width nothing fixed): neither is chosen
                if accepting.len() > 1 {
                    self.two_operator_impls(span, file, operator, lhs_ty, &accepting);
                    return None;
                }
                accepting.first().cloned()
            }
            // a unary operator two impls take the receiver of (`-G { v: 1.0 }` with `Neg` for `G<f32>` and `G<f64>`)
            (several, None) => {
                self.two_operator_impls(span, file, operator, lhs_ty, several);
                return None;
            }
        };
        let Some(ImplCandidate { function, own, .. }) = chosen else {
            // an impl the left operand's `let`-defaulted width keeps out is a later use that needs another float type
            if receiving.is_empty() && self.refused_by_a_let_default(lhs, lhs_ty, |this| candidates.iter().find_map(|function| this.receiver_taken_by(*function, lhs_ty))) {
                self.infer_right_operand(rhs);
                return None;
            }
            self.operator_refused(file, span, operator, lhs_ty, rhs, candidates.is_empty());
            return None;
        };
        // the chosen impl settles the receiver's open widths, in the one write of a choice
        let lhs_ty = &self.receiver_settled(lhs_ty, own);
        let args: Vec<BodyArgument> = rhs.map(|value| BodyArgument { name: None, forward: false, value, resolution: PomResolution::Unresolved, span: self.state.design.expression_node(value).span }).into_iter().collect();
        self.method_call_of(whole, lhs, lhs_ty, function, &args)
    }

    /// `ty`, the one type of the operands of a built-in `operator`, once its trait chooses among its `impl`s when `ty` is an
    /// integer literal whose sign nothing fixed (`3 + 1`): the operator is its trait's function (H.10), the `impl`s for
    /// `UInt<N>` and `Int<N>` both take the operands, and the default `i32` chooses `Int<N>`, which fixes the sign and leaves
    /// the width open (§1.4.2), by the one choice of a literal's type (`LiteralVariables::choose`). `ty` as it is otherwise.
    pub(super) fn operands_chosen_by_trait(&mut self, operator: OperatorTrait, ty: &CheckedType) -> CheckedType {
        let ty = self.resolved(ty);
        if !matches!(ty, CheckedType::OpenInteger(_)) {
            return ty;
        }
        let mut owns: Vec<CheckedType> = Vec::new();
        for function in self.operator_functions(operator, &ty) {
            let Some(owner) = self.state.design.declaration_data(function).parent else { continue };
            if let Some((own, _)) = BoundCheck::new(self).impl_takes(owner, &ty)
                && !owns.contains(&own)
            {
                owns.push(own);
            }
        }
        match self.state.literals.choose(&ty, owns) {
            WidthChoice::Chosen(read) => read,
            WidthChoice::Untaken(_) | WidthChoice::Several(_) => ty,
        }
    }

    /// Types the right operand after a refusal, so its own mistakes are still reported.
    fn infer_right_operand(&mut self, rhs: Option<BodyExpressionId>) {
        if let Some(rhs) = rhs {
            self.infer(rhs);
        }
    }

    /// The self type the `impl` whose function is `function` reads the receiver type `lhs_ty` as, when it takes it
    /// (`BoundCheck::impl_takes`): a struct or an enum whose arguments hold an open float literal is taken by the impl for each
    /// float width, and an integer literal by the impl for each integer type that holds its values. `lhs_ty` itself for any other receiver
    /// (a carrier, a node), whose impl the trait table already chose.
    pub(super) fn receiver_taken_by(&mut self, function: DeclarationId, lhs_ty: &CheckedType) -> Option<CheckedType> {
        if !matches!(lhs_ty, CheckedType::Struct(_) | CheckedType::Enum(_)) && !lhs_ty.is_open_integer() {
            return Some(lhs_ty.clone());
        }
        let owner = self.state.design.declaration_data(function).parent?;
        BoundCheck::new(self).impl_takes(owner, lhs_ty).map(|(own, _)| own)
    }

    /// The receiver type `lhs_ty` once the `impl` whose function is `function`, which reads it as `own`, is the one chosen: its
    /// open widths meet `own` in the one write of a choice (`LiteralVariables::choose`). The bounds of the impl's own parameters
    /// choose those it leaves generic in the one check of the call (`GenericsSolver::call_bounds_hold`), once the operands have
    /// met them. `lhs_ty` unchanged when nothing in it is open.
    pub(super) fn receiver_settled(&mut self, lhs_ty: &CheckedType, own: CheckedType) -> CheckedType {
        if self.state.literals.lookups(lhs_ty).is_none() {
            return lhs_ty.clone();
        }
        let WidthChoice::Chosen(read) = self.state.literals.choose(lhs_ty, vec![own]) else { return lhs_ty.clone() };
        self.state.literals.read_for_choice(&read)
    }

    /// Of the `receiving` candidates, those whose function's parameters after the receiver take the arguments `args`: the
    /// arguments meet the parameters before an impl is chosen, so an argument whose width is fixed chooses among impls the
    /// receiver alone leaves open (§1.4.2), for an operator's right operand, a method and a trait function called by its path
    /// alike. An argument that waits for the type its parameter gives (a closure, a variant such as `None` whose type
    /// arguments nothing gives) or has no type yet is not weighed: it takes its type from the choice the others make, and
    /// never vetoes it.
    pub(super) fn accepting_arguments(&mut self, receiving: &[ImplCandidate], args: &[BodyExpressionId]) -> Vec<ImplCandidate> {
        let (positions, given) = self.typed_arguments(args);
        self.candidates_taking(receiving, &given, &positions)
    }

    /// The arguments `args` a choice among impls weighs, each with its position: those with a type of their own. A closure
    /// takes its parameters' types from the type expected of it, the name of a generic function its arguments from there too
    /// (§1.4.4), and a form that waits for its type (`None`, whose type arguments nothing gives) takes it from the choice: none
    /// is typed ahead of the choice that gives it, nor vetoes it (a literal that waits is typed here as its own form, which
    /// `fitting` reads by every width it may take).
    pub(super) fn typed_arguments(&mut self, args: &[BodyExpressionId]) -> (Vec<usize>, Vec<CheckedType>) {
        let mut positions: Vec<usize> = Vec::new();
        let mut given: Vec<CheckedType> = Vec::new();
        for (position, arg) in args.iter().enumerate() {
            if self.closure_expression(*arg).is_some() || self.generic_function_named(*arg).is_some() || self.waiting_form(*arg).is_some_and(|form| form.needs_its_expected_type()) {
                continue;
            }
            if let Some(found) = self.infer(*arg) {
                positions.push(position);
                given.push(found);
            }
        }
        (positions, given)
    }

    /// `E0181`: the `accepting` `impl`s of the operator's trait for `lhs_ty`, each with the self type it reads `lhs_ty` as, take
    /// the operands, whose types nothing fixed (§1.4.4): each is named by its right operand's type, and by its self type when
    /// they differ (the receiver's open float width is what is ambiguous, §1.4.2).
    fn two_operator_impls(&mut self, span: Span, file: FileId, operator: OperatorTrait, lhs_ty: &CheckedType, accepting: &[ImplCandidate]) {
        let trait_name = self.operator_trait_name(operator);
        let one_self = accepting.windows(2).all(|pair| pair[0].own == pair[1].own);
        let design = self.state.design;
        let named: Vec<String> = accepting.iter().map(|ImplCandidate { function, own, .. }| {
            let rhs = self.declared_signature(*function).and_then(|(params, _)| params.get(1).map(|rhs| rhs.source_name(design)));
            let written = rhs.map_or_else(|| trait_name.clone(), |rhs| format!("{trait_name}<{rhs}>"));
            if one_self { format!("`{written}`") } else { format!("`{written}` for `{}`", own.source_name(design)) }
        }).collect();
        let message = if one_self {
            // named by the self type the impls are written for, never the receiver's default reading (`G<f64>` for an open `G`)
            let own = accepting.first().map_or_else(|| lhs_ty.clone(), |candidate| candidate.own.clone());
            format!("the impls {} of `{}` each take the right operand of `{}`, whose type nothing fixes: the operator is ambiguous (§1.4.4)", named.join(" and "), own.source_name(design), operator.symbol())
        } else if lhs_ty.is_open_integer() {
            format!("the impls {} each take the operands of `{}`, whose integer type nothing fixes: the operator is ambiguous (§1.4.9)", named.join(" and "), operator.symbol())
        } else {
            format!("the impls {} each take the operands of `{}`, whose float widths nothing fixes: the operator is ambiguous (§1.4.2)", named.join(" and "), operator.symbol())
        };
        self.coded(file, "E0181", span, message, "more than one `impl` takes it");
    }

    /// The name of the library trait of `operator`, for messages.
    fn operator_trait_name(&self, operator: OperatorTrait) -> String {
        self.state.design.language_items().declaration(operator.trait_item()).and_then(|decl| self.state.design.declaration_data(decl).name.as_ref()).map_or_else(|| format!("{:?}", operator.trait_item()), |name| name.text.clone())
    }

    /// `E0180`: no `impl` of the operator's trait serves the operands. `missing` is true when the left type has
    /// no `impl` of the trait at all, false when it has some for other right operands.
    fn operator_refused(&mut self, file: FileId, span: Span, operator: OperatorTrait, lhs_ty: &CheckedType, rhs: Option<BodyExpressionId>, missing: bool) {
        let name = lhs_ty.source_name(self.state.design);
        let trait_name = self.operator_trait_name(operator);
        let message = if missing && matches!(lhs_ty, CheckedType::Param(_)) {
            format!("mismatched types: `{name}` has no `{trait_name}`, so `{}` does not apply to it: add `{name}: {trait_name}` to its bounds (Appendix H.10 rule 1)", operator.symbol())
        } else if missing {
            format!("mismatched types: `{name}` has no `{trait_name}`, so `{}` does not apply to it (Appendix H.10 rule 1)", operator.symbol())
        } else {
            let found = rhs.and_then(|rhs| self.infer(rhs)).map_or_else(|| "the right operand".to_string(), |ty| ty.source_name(self.state.design));
            format!("mismatched types: no `impl {trait_name}` of `{name}` takes `{found}` as its right operand (Appendix H.10 rule 1)")
        };
        self.coded(file, "E0180", span, message, "an operator no `impl` gives");
        self.infer_right_operand(rhs);
    }
}
