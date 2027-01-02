//! The result table of a check, and the entry point that makes it.

mod evaluated_instances;
mod folded_lengths;
mod placements;
mod type_parts;
pub(in crate::types) mod instance_impls;

use std::collections::{BTreeMap, BTreeSet};

use crate::msl::{Diagnostic, Span};
use crate::pom::{DeclarationId, DeclarationKind, Design, DesignDiagnostic, BodyExpressionId, BodyExpressionKind, BodyWalk, FileId, FnData, LanguageItem, LiteralKind, Reflect, BodyTypeId};

use super::check;
use super::crate_check::CrateCheck;
use super::callee::{Builtin, Callee};
use super::carrier::event_sources::EventSources;
use crate::pom::CalleeMethod;
use super::{GenericBound, GenericInstances, GenericValue, Nominal, CheckedType, Length, Substitution};

/// One instantiation of a generic item: the item and the arguments it is given, in the order of its
/// parameters (§3.8.10: two uses with equal arguments are one instance).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Instantiation {
    /// The generic struct, enum or function.
    pub item: DeclarationId,
    /// The argument for each parameter, defaults filled in.
    pub arguments: Vec<GenericValue>,
}

/// One field argument of a call of a function that declares a named variadic (§3.2.12, §3.2.15), in the order written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordArgument {
    /// `name: value`, or a bare identifier `name` that means `name: name`.
    Field {
        /// The field's name.
        name: String,
        /// The field's value.
        value: BodyExpressionId,
    },
    /// `..name`: every field of the named variadic `variadic` of the function the call stands in.
    Forward {
        /// The named variadic parameter forwarded.
        variadic: DeclarationId,
    },
}

/// An argument passed through a `lift` (§3.2.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LiftedArgument {
    /// The `lift` function, with the arguments of its `impl`.
    pub(super) lift: Instantiation,
    /// The type it gives: the type of the parameter.
    pub(super) given: CheckedType,
}

/// The types of everything one top module reaches.
///
/// Equality compares the tables, not the borrowed design.
#[derive(Debug, Clone)]
pub struct Types<'d> {
    pub(super) design: &'d Design,
    /// The traits and `impl`s of the design (§3.7), the check's own table.
    pub(super) traits: std::rc::Rc<super::ImplTable<'d>>,
    pub(super) expressions: Vec<Option<CheckedType>>,
    pub(super) locals: BTreeMap<DeclarationId, CheckedType>,
    pub(super) methods: BTreeMap<BodyExpressionId, CalleeMethod>,
    pub(super) callees: BTreeMap<BodyExpressionId, Callee>,
    /// The calls that place a module because the type of their head is a module's, which the POM classifies as no placement
    /// (§8.4.1), each with the module of the design it stands in (`placements.rs`).
    pub(super) typed_placements: BTreeMap<BodyExpressionId, DeclarationId>,
    /// The templates applied to a value of module type whose module the text does not name (`one { r: 1k }`), with the params
    /// their blocks bind, linked (`placements.rs`).
    pub(super) typed_templates: BTreeMap<BodyExpressionId, super::placements::TypedTemplate>,
    pub(super) bindings: BTreeMap<BodyExpressionId, Vec<Option<BodyExpressionId>>>,
    pub(super) reached: Vec<DeclarationId>,
    /// The `omitted` function each parameter left out of a call takes its value from (§3.2.2), by the call and the slot.
    pub(super) omissions: BTreeMap<(BodyExpressionId, usize), Instantiation>,
    /// The `lift` function each argument that did not unify with its parameter is passed through (§3.2.3), by the argument.
    pub(super) lifts: BTreeMap<BodyExpressionId, LiftedArgument>,
    pub(super) carriers: BTreeMap<DeclarationId, CheckedType>,
    /// The reads of a signal's own name inside its `where` (§5.1.11): each is the value being committed.
    pub(super) committed_reads: BTreeSet<BodyExpressionId>,
    /// The array carriers whose element drives only the elaborator can judge, per instance (`DeferredCoverage`).
    pub(super) deferred_coverage: super::carrier::coverage::DeferredCoverage,
    pub(super) builtins: BTreeMap<BodyExpressionId, Builtin>,
    pub(super) event_reads: BTreeSet<BodyExpressionId>,
    /// The receivers of `changed()` and `prev()` that are a field or an element of the value a discrete carrier holds (§5.1.7).
    pub(super) part_histories: BTreeSet<BodyExpressionId>,
    /// The `if`s that choose, by what the run computes, the node a probe reads: each probe of one is the probe of either arm.
    pub(super) probe_choices: BTreeSet<BodyExpressionId>,
    pub(super) widths: BTreeMap<BodyExpressionId, u32>,
    /// The type whose level count each `WIDTH` path that reads a parameter gives (`Option::<T>::WIDTH`).
    pub(super) open_widths: BTreeMap<BodyExpressionId, CheckedType>,
    /// The integer literals whose type has a width of the enclosing generic item (`Int<N>`), by file and span, each with
    /// whether it is the operand of a unary `-`: the check cannot judge their range, each instance does (§1.4.9, `E0909`).
    pub(super) generic_width_literals: std::collections::HashMap<(FileId, Span), bool>,
    /// The typed fields of every struct and every enum variant the check reached.
    pub(super) layouts: BTreeMap<DeclarationId, Vec<super::FieldType>>,
    /// The tag of every enum the check reached.
    pub(super) enum_tags: BTreeMap<DeclarationId, super::EnumTag>,
    pub(super) written: BTreeMap<BodyTypeId, CheckedType>,
    pub(super) obligations: BTreeMap<DeclarationId, Vec<super::Obligation>>,
    /// What each module owes in every body it is lowered to: the lengths over its params.
    pub(super) body_obligations: BTreeMap<DeclarationId, Vec<super::Obligation>>,
    /// The lengths each value given to a param or a port of a module owes where the module is placed, by the value.
    pub(super) given_obligations: BTreeMap<BodyExpressionId, Vec<super::Obligation>>,
    /// What each module reads through an instance it places: the lengths of the types of `c.t`, by the module that reads them.
    pub(super) placed_terms: BTreeMap<DeclarationId, Vec<super::PlacedTerm>>,
    /// The lengths wanted of each value given to a param or a port of a module, by the value: an argument inferred from one has its value
    /// where the module is placed.
    pub(super) given_terms: BTreeMap<BodyExpressionId, Vec<super::PlacedTerm>>,
    /// The parameters of the functions of the check that are handles, and the `let`s that are bound references (`references.rs`).
    pub(super) handles: super::reference_handles::ReferenceHandles,
    /// The `impl Resolve` each value written to a resolved carrier picked: by the value expression (`nature.rs`).
    pub(super) drive_impls: BTreeMap<BodyExpressionId, DeclarationId>,
    /// The `impl Resolve`s the drives of each carrier of a resolved nature picked, in source order.
    pub(super) carrier_drive_impls: BTreeMap<DeclarationId, Vec<DeclarationId>>,
    /// The typed `impl Resolve`s of each resolved nature a carrier of which was typed.
    pub(super) resolve_tables: BTreeMap<DeclarationId, Vec<super::analog::nature::ResolveImpl>>,
    /// The arguments of the trait bound each call through a bound names, types and constants, the defaults filled (`bounds.rs`).
    pub(super) bound_arguments: BTreeMap<BodyExpressionId, TraitArguments>,
    /// How each read of a trait's constant through a type (`W::NAME`, `Self::NAME`, `S::NAME`) is dispatched (`associated.rs`).
    pub(super) associated_reads: BTreeMap<BodyExpressionId, AssociatedRead>,
    /// The constant of an inherent `impl` each read through a primitive type (`u8::MAX`, `f64::EPSILON`) names, with what the
    /// type gives the `impl`'s parameters (`associated.rs`).
    pub(super) inherent_constants: BTreeMap<BodyExpressionId, InherentConstant>,
    /// The item of an inherent `impl` each path through `Self` with open parameters names (`Self::k()` in `impl<T> G<T>`): the
    /// instance's own arguments choose the `impl` (`associated_items.rs`).
    pub(super) inherent_dispatches: BTreeMap<BodyExpressionId, InherentDispatch>,
    /// The locals each closure reads from the body around it, which it captures by value where it is written (§1.5.14,
    /// `closures.rs`).
    pub(super) closure_captures: BTreeMap<BodyExpressionId, std::collections::BTreeSet<DeclarationId>>,
    /// The arguments each trait bound with written arguments gives its trait, read (`generics.rs`).
    pub(super) bound_values: Vec<BoundValues>,
    /// The header of each trait `impl` the check judged: its self type and its trait's arguments (`coherence.rs`).
    pub(super) impl_headers: BTreeMap<DeclarationId, ImplHeader>,
    pub(super) instantiations: BTreeMap<BodyExpressionId, Instantiation>,
    /// The arguments each call of a generic method gives the method's own parameters, after those of its `impl` (§3.8.5).
    pub(super) method_arguments: BTreeMap<BodyExpressionId, Vec<GenericValue>>,
    /// The field arguments of each call of a function that declares a named variadic (§3.2.12).
    pub(super) record_arguments: BTreeMap<BodyExpressionId, Vec<RecordArgument>>,
    /// The type the context gave each read of an item of a child placed through a template (§8.4.8, `template_items.rs`).
    pub(super) template_items: BTreeMap<BodyExpressionId, CheckedType>,
    /// The stage of each typed expression and of each value read through (`stage/inference.rs`).
    pub(super) stages: super::stage::StageTable,
    /// The params a read at a † row of T1 makes structural (§8.1.2, `stage/structural.rs`).
    pub(super) structural_params: BTreeSet<DeclarationId>,
    /// Those of `structural_params` of which no such row reads more than the variant of its enum (§8.1.2).
    pub(super) variant_structural_params: BTreeSet<DeclarationId>,
    /// The parameters of functions that choose structure where the function is written out (`stage/structural_arguments.rs`).
    pub(super) structural_arguments: BTreeSet<DeclarationId>,
    /// The params the head of a placement through a template reads, those of the block of the template included (`stage/structural.rs`).
    pub(super) template_params: BTreeSet<DeclarationId>,
    /// The connections of placements through a template that name a field of a bundle by a handle of it (`c(p.ready)`), which is
    /// read-only (§7 rule 13).
    pub(super) bundle_handle_connections: BTreeSet<BodyExpressionId>,
    /// What the positions that need a constant read of placed instances (§8.2.8, `stage/structural.rs`).
    pub(super) instance_reads: super::stage::InstanceReads,
    /// The locals some assignment of a checked body writes (§1.5.12): the elaborator makes exactly these assignable.
    pub(super) assigned: BTreeSet<DeclarationId>,
    /// What the literal variables a type of the table still holds are read as while the check runs (§1.4.4); empty once it is done.
    pub(super) settled_literals: Substitution,
    /// The const expressions evaluated since the check ended (`folded_lengths.rs`).
    pub(super) folded_lengths: super::folded_lengths::FoldedLengths,
    /// The instances of generic functions the evaluator ran (`evaluated_instances.rs`).
    pub(super) evaluated_instances: super::evaluated_instances::EvaluatedInstances,
    /// The parts of the types counted (`type_parts.rs`).
    pub(super) counted_parts: super::type_parts::CountedParts,
    /// The warnings of the check (§0.2).
    pub(super) warnings: Vec<DesignDiagnostic>,
}

/// The arguments a trait bound written on a type parameter gives its trait, read: what the elaborator asks of an `impl` the
/// bound of a blanket `impl` is met by (`T: P<u8>` asks `[u8]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundValues {
    /// The bound, as written.
    pub bound: GenericBound,
    /// Its trait's arguments, the defaults filled with `Self` as the parameter.
    pub values: Vec<GenericValue>,
    /// The generic parameters of the item the bound is written in, which its arguments may read.
    pub parameters: Vec<DeclarationId>,
}

/// The arguments a bound gives a trait, or a supertrait clause gives it under the arguments of the trait that requires it
/// (§3.7.3), with what the parameters of the traits whose clauses were read stand for there: `{ M + 1 }` of
/// `trait B<const M: usize>: A<{ M + 1 }, u8>`, reached through `trait C<const K: usize>: B<K>`, reads `M` as `K`, and folds once
/// the instance gives `K` its value.
#[derive(Debug, Clone, Default, Eq)]
pub struct TraitArguments {
    /// The trait's arguments, types and constants by position, the defaults filled.
    pub values: Vec<GenericValue>,
    /// What the parameters of each trait whose clause was read on the way stand for.
    pub through: Substitution,
}

/// Two readings of a trait's arguments are one when their values are one: what the parameters of the clauses read on the way stand
/// for only says how the values were reached, so a trait reached by two routes (`Ord` and `Repr` both require `PartialEq`) with the
/// same values is one instance of it.
impl PartialEq for TraitArguments {
    /// Whether the two give the trait the same values.
    fn eq(&self, other: &Self) -> bool {
        self.values == other.values
    }
}

/// A read of a trait's constant through a type, judged as the call of a trait function with no parameter is (§3.7.1, §3.7.8):
/// the instance reads the item of the one `impl` of the item's trait for the receiver whose arguments fit those the read gives
/// the trait, or the trait's default instantiated for that `impl`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssociatedRead {
    /// The constant as its trait declares it.
    pub item: DeclarationId,
    /// The type it is read through, before the instance's substitution: a type parameter, a trait's own `Self`, or a type.
    pub receiver: CheckedType,
    /// The arguments the read gives the item's trait, before the instance's substitution: a bound's, a supertrait clause's under
    /// them, an `impl`'s header; empty when the read writes none.
    pub arguments: TraitArguments,
    /// The `impl` the check chose, when the read names one alone (`S::NAME` of a type with one `impl` of the trait, `Self::NAME`
    /// of an item in an `impl` of the trait); `None` when the instance chooses it by `arguments`.
    pub implementation: Option<DeclarationId>,
}

/// The constant of an inherent `impl` that a read through a primitive type names (`u8::MAX` is the `MAX` of `impl<const N: usize>
/// UInt<N>`, with `N = 8`): the instance reads it under these bindings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InherentConstant {
    /// The `const` the `impl` writes.
    pub item: DeclarationId,
    /// What the type read through gives the parameters of the `impl`.
    pub bindings: Substitution,
}

/// An item of an inherent `impl` named through `Self` whose arguments are still parameters (`Self::k()` in `impl<T> G<T>`, `k`
/// written by `impl G<f32>` and `impl G<f64>`): the instance's `Self` chooses the one `impl` whose self type it fits (§3.7.8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InherentDispatch {
    /// The type `Self` is, its parameters those of the `impl` the path is written in.
    pub receiver: CheckedType,
    /// The name the path reads.
    pub name: String,
    /// Each inherent `impl` that writes the name, with the item it writes and the type it is written for.
    pub candidates: Vec<InherentCandidate>,
    /// Rank 2 (§3.7.8): each trait `impl` for the type whose trait gives the name, read through it when no inherent `impl`
    /// fits the instance's `Self`.
    pub trait_reads: Vec<AssociatedRead>,
}

/// One inherent `impl` an [`InherentDispatch`] may choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InherentCandidate {
    /// The `impl`.
    pub entry: DeclarationId,
    /// The item it writes.
    pub item: DeclarationId,
    /// The type it is written for.
    pub self_type: CheckedType,
}

/// The header of a trait `impl` as the check reads it (§3.7.6): what an `impl` is chosen by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplHeader {
    /// The type the `impl` is written for.
    pub self_type: CheckedType,
    /// The arguments of its trait, types and constants by position, the defaults filled with `Self` as the self type.
    pub trait_arguments: Vec<GenericValue>,
}

impl PartialEq for Types<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.expressions == other.expressions && self.locals == other.locals && self.methods == other.methods && self.callees == other.callees && self.bindings == other.bindings && self.reached == other.reached && self.omissions == other.omissions && self.lifts == other.lifts && self.carriers == other.carriers && self.builtins == other.builtins && self.event_reads == other.event_reads && self.part_histories == other.part_histories && self.probe_choices == other.probe_choices && self.widths == other.widths && self.open_widths == other.open_widths && self.layouts == other.layouts && self.enum_tags == other.enum_tags && self.written == other.written && self.assigned == other.assigned
    }
}

impl Types<'_> {
    /// Replaces every literal variable (§1.4.4) the tables hold by the width it settled to, through `settled`: once the
    /// check is done no variable is left, and the elaborator reads float types alone.
    pub(super) fn settle_float_widths(&mut self, settled: &Substitution) {
        for ty in self.expressions.iter_mut().flatten() {
            *ty = settled.apply(ty);
        }
        let types = self.locals.values_mut().chain(self.carriers.values_mut()).chain(self.written.values_mut()).chain(self.template_items.values_mut()).chain(self.lifts.values_mut().map(|lifted| &mut lifted.given));
        for ty in types {
            *ty = settled.apply(ty);
        }
        let instantiations = self.instantiations.values_mut().chain(self.lifts.values_mut().map(|lifted| &mut lifted.lift)).chain(self.omissions.values_mut());
        for instantiation in instantiations {
            instantiation.arguments = instantiation.arguments.iter().map(|argument| settled.apply_value(argument)).collect();
        }
        for arguments in self.method_arguments.values_mut() {
            *arguments = arguments.iter().map(|argument| settled.apply_value(argument)).collect();
        }
        for arguments in self.bound_arguments.values_mut() {
            Self::settle_trait_arguments(arguments, settled);
        }
        for read in self.associated_reads.values_mut() {
            read.receiver = settled.apply(&read.receiver);
            Self::settle_trait_arguments(&mut read.arguments, settled);
        }
    }

    /// [`Types::settle_float_widths`] of the arguments a bound or a read gives a trait.
    fn settle_trait_arguments(arguments: &mut TraitArguments, settled: &Substitution) {
        arguments.values = arguments.values.iter().map(|value| settled.apply_value(value)).collect();
        arguments.through = arguments.through.settled_by(settled);
    }
}

impl<'d> Types<'d> {
    /// The traits and `impl`s of the design, read once for the check, the evaluator and the elaborator alike.
    pub(crate) fn impl_table(&self) -> std::rc::Rc<super::ImplTable<'d>> {
        std::rc::Rc::clone(&self.traits)
    }

    /// The empty table of a check of `design`, which the check fills as it goes.
    pub(super) fn empty(design: &'d Design, traits: std::rc::Rc<super::ImplTable<'d>>) -> Self {
        Types {
            design,
            traits,
            expressions: vec![None; design.expression_count()],
            locals: BTreeMap::new(),
            methods: BTreeMap::new(),
            callees: BTreeMap::new(),
            typed_placements: BTreeMap::new(),
            typed_templates: BTreeMap::new(),
            bindings: BTreeMap::new(),
            reached: Vec::new(),
            omissions: BTreeMap::new(),
            lifts: BTreeMap::new(),
            carriers: BTreeMap::new(),
            committed_reads: BTreeSet::new(),
            deferred_coverage: super::carrier::coverage::DeferredCoverage::default(),
            builtins: BTreeMap::new(),
            event_reads: BTreeSet::new(),
            part_histories: BTreeSet::new(),
            probe_choices: BTreeSet::new(),
            widths: BTreeMap::new(),
            open_widths: BTreeMap::new(),
            generic_width_literals: std::collections::HashMap::new(),
            layouts: BTreeMap::new(),
            enum_tags: BTreeMap::new(),
            written: BTreeMap::new(),
            obligations: BTreeMap::new(),
            body_obligations: BTreeMap::new(),
            given_obligations: BTreeMap::new(),
            placed_terms: BTreeMap::new(),
            given_terms: BTreeMap::new(),
            handles: super::reference_handles::ReferenceHandles::default(),
            drive_impls: BTreeMap::new(),
            carrier_drive_impls: BTreeMap::new(),
            resolve_tables: BTreeMap::new(),
            bound_arguments: BTreeMap::new(),
            associated_reads: BTreeMap::new(),
            inherent_constants: BTreeMap::new(),
            inherent_dispatches: BTreeMap::new(),
            closure_captures: BTreeMap::new(),
            bound_values: Vec::new(),
            impl_headers: BTreeMap::new(),
            instantiations: BTreeMap::new(),
            method_arguments: BTreeMap::new(),
            record_arguments: BTreeMap::new(),
            template_items: BTreeMap::new(),
            stages: super::stage::StageTable::default(),
            structural_params: BTreeSet::new(),
            variant_structural_params: BTreeSet::new(),
            structural_arguments: BTreeSet::new(),
            template_params: BTreeSet::new(),
            bundle_handle_connections: BTreeSet::new(),
            instance_reads: super::stage::InstanceReads::default(),
            assigned: BTreeSet::new(),
            settled_literals: Substitution::new(),
            folded_lengths: super::folded_lengths::FoldedLengths::default(),
            evaluated_instances: super::evaluated_instances::EvaluatedInstances::default(),
            counted_parts: super::type_parts::CountedParts::default(),
            warnings: Vec::new(),
        }
    }

    /// Check `top`, a module of the root crate, and everything it reaches.
    ///
    /// A design that already holds diagnostics gives them back and nothing is checked; so does
    /// a top that is not a module of the root crate (one diagnostic naming it).
    pub fn check(design: &'d Design, top: &str) -> Result<Types<'d>, Vec<DesignDiagnostic>> {
        if !design.diagnostics().is_empty() {
            return Err(design.diagnostics().to_vec());
        }
        let Some(module) = design.module(top).filter(|m| m.owning_crate().is_root()) else {
            let diagnostic = Diagnostic::new("P0003", format!("`{top}` is not a module of the root crate"), Span::new(0, 0), "no such top module");
            return Err(vec![DesignDiagnostic { file: FileId(0), diagnostic }]);
        };
        piperine_ir::CompileStack::run(|| check::Checker::new(design).run(module.declaration().id()))
    }

    /// Check every module, function, `const` and `impl` function of every crate, `std` included, reached
    /// from a top or not, and give back only the diagnostics (S3): the table of a top is
    /// [`Types::check`]'s. A design that already holds diagnostics gives them back.
    pub fn check_model(design: &Design) -> Result<(), Vec<DesignDiagnostic>> {
        Self::review_model(design).map(drop)
    }

    /// [`Types::check_model`] with the warnings it found: the warnings when the design has no error.
    pub fn review_model(design: &Design) -> Result<Vec<DesignDiagnostic>, Vec<DesignDiagnostic>> {
        if !design.diagnostics().is_empty() {
            return Err(design.diagnostics().to_vec());
        }
        piperine_ir::CompileStack::run(|| CrateCheck::new(design).run())
    }

    /// The warnings of the check of the top, in source order (§0.2).
    pub fn warnings(&self) -> &[DesignDiagnostic] {
        &self.warnings
    }

    /// The design the table was built over.
    pub fn design(&self) -> &'d Design {
        self.design
    }

    /// Whether some assignment of a checked body writes the local `decl` (§1.5.12).
    pub fn is_assigned(&self, decl: DeclarationId) -> bool {
        self.assigned.contains(&decl)
    }

    /// The type of an expression; `None` outside the reachable set.
    pub fn value_type(&self, expr: BodyExpressionId) -> Option<&CheckedType> {
        self.expressions.get(expr.index())?.as_ref()
    }

    /// The integer type an integer literal of the reachable set was given: its suffix, the type
    /// its position expects, else `i32` (§1 rule 7). `None` for any other expression.
    pub fn literal(&self, expr: BodyExpressionId) -> Option<&CheckedType> {
        let is_integer_literal = matches!(&self.design.expression_node(expr).kind, BodyExpressionKind::Literal(lit) if matches!(&lit.kind, LiteralKind::Integer(text) if !crate::msl::lexer::NumberLiteral::new(text).has_double_suffix()));
        self.value_type(expr).filter(|ty| is_integer_literal && ty.is_integer())
    }

    /// The `lift` function the argument `expr` is passed through (§3.2.3), with the arguments of its `impl` when that is
    /// generic: `None` for an argument passed as it is.
    pub fn lifted(&self, expr: BodyExpressionId) -> Option<&Instantiation> {
        self.lifts.get(&expr).map(|lifted| &lifted.lift)
    }

    /// The type of what the `lift` of the argument `expr` gives; `None` for an argument passed as it is.
    pub fn lifted_type(&self, expr: BodyExpressionId) -> Option<&CheckedType> {
        self.lifts.get(&expr).map(|lifted| &lifted.given)
    }

    /// The value of the slot `slot` of the call `call` that the call leaves out (§3.2.2): the `omitted` function of the
    /// parameter's `Omittable` impl, with the arguments of that `impl` when it is generic. `None` for a slot the call binds.
    pub fn omitted(&self, call: BodyExpressionId, slot: usize) -> Option<&Instantiation> {
        self.omissions.get(&(call, slot))
    }

    /// The arguments the call `call` of a generic method gives the method's own parameters, in their order; `None` for a call
    /// of a method that has none.
    pub fn method_arguments(&self, call: BodyExpressionId) -> Option<&[GenericValue]> {
        self.method_arguments.get(&call).map(Vec::as_slice)
    }

    /// The catalogue row a `Deferred` method call resolved to.
    pub fn method(&self, expr: BodyExpressionId) -> Option<CalleeMethod> {
        self.methods.get(&expr).copied()
    }

    /// The built-in a method call resolved to (`prev`, `cast`, ..), set only when the name
    /// resolved to the stdlib's own item.
    pub fn builtin(&self, expr: BodyExpressionId) -> Option<Builtin> {
        self.builtins.get(&expr).copied()
    }

    /// Whether `expr`, an `Event` in a guard or a reaction body, is read as a `bool` that says
    /// whether it fired in the microstep (§13 rules 2 and 9). Its type is `bool`.
    pub fn event_read(&self, expr: BodyExpressionId) -> bool {
        self.event_reads.contains(&expr)
    }

    /// Whether `expr`, the receiver of a `changed()` or a `prev()`, is a part of the value a carrier holds, which has a
    /// history of its own (§5.1.7).
    pub fn is_part_history(&self, expr: BodyExpressionId) -> bool {
        self.part_histories.contains(&expr)
    }

    /// Whether `expr` is an `if` that chooses at run time the node a probe reads (§1.4.7): the probe dispatches on it.
    pub fn is_probe_choice(&self, expr: BodyExpressionId) -> bool {
        self.probe_choices.contains(&expr)
    }

    /// The value of the const expression `expr` of a generic item for an instantiation: `values` gives each
    /// const parameter its argument, and each type parameter whose constants it reads its type. `None` when it
    /// has none (a division by zero, a value below zero) or the check did not type it.
    pub fn fold_with(&self, expr: BodyExpressionId, values: super::FoldValues) -> Option<u128> {
        if let Some(number) = super::value::lengths::WrittenNumber::of(self.design, expr) {
            return Some(number);
        }
        self.value_type(expr)?;
        let given = |read| values.number(read).and_then(|number| i128::try_from(number).ok());
        self.folded_once(expr, given, || crate::elaboration::ConstEval::over_numbers(self.design, self, &values).counted(expr))
    }

    /// What the literal variables a type of the table still holds are read as.
    pub(crate) fn settled_literals(&self) -> &Substitution {
        &self.settled_literals
    }

    /// The level count a `T::WIDTH` path of the reachable set reads (§2, §22.1): 1 for `bool`, `N`
    /// for `uN` and `iN`, 64 for `f64`, the tag width of an enum. `None` for any other expression.
    pub fn width(&self, expr: BodyExpressionId) -> Option<u32> {
        self.widths.get(&expr).copied()
    }

    /// The type the `WIDTH` path `expr` reads the level count of, when that type reads a parameter an instance gives.
    pub fn open_width(&self, expr: BodyExpressionId) -> Option<&CheckedType> {
        self.open_widths.get(&expr)
    }

    /// The structs and enums the check reached, in declaration order of the design: the types a
    /// value of the design may have.
    pub fn aggregate_types(&self) -> Vec<DeclarationId> {
        let structs = self.layouts.keys().copied().filter(|d| matches!(self.design.declaration_data(*d).kind, crate::pom::DeclarationKind::Struct(_)));
        let mut all: Vec<DeclarationId> = structs.chain(self.enum_tags.keys().copied()).collect();
        all.sort();
        all
    }

    /// Every instance of a generic struct or enum a type of the check holds, with all its arguments given, each after
    /// the instances inside its arguments: the arena entries the bodies that are not generic need.
    pub fn generic_instances(&self) -> GenericInstances {
        let mut found = GenericInstances::default();
        self.expressions.iter().flatten().chain(self.locals.values()).chain(self.written.values()).for_each(|ty| ty.generic_instances(&mut found));
        found
    }

    /// The fields of `owner` (a generic struct, or one of its variants) as the instance `nominal` has them: the
    /// declared field types with the instance's arguments put in the place of the parameters, and what they decide folded.
    pub fn instance_fields(&self, owner: DeclarationId, nominal: &Nominal) -> Vec<super::FieldType> {
        let substitution = super::Substitution::of(&super::GenericSignature::of(self.design, nominal.declaration), &nominal.arguments);
        self.fields(owner).unwrap_or(&[]).iter().map(|field| super::FieldType { value_type: substitution.instantiate(self, &field.value_type), ..field.clone() }).collect()
    }

    /// The typed fields of the struct or enum variant `owner`, in declaration order.
    pub fn fields(&self, owner: DeclarationId) -> Option<&[super::FieldType]> {
        self.layouts.get(&owner).map(Vec::as_slice)
    }

    /// The tag of the enum `decl`.
    pub fn enum_tag(&self, decl: DeclarationId) -> Option<&super::EnumTag> {
        self.enum_tags.get(&decl)
    }

    /// Whether the struct or enum `decl` writes `#[derive(.., Tr, ..)]` where `Tr` is the library trait `item`.
    pub fn derives(&self, decl: DeclarationId, item: LanguageItem) -> bool {
        super::ImplTable::is_derived(self.design, decl, item)
    }

    /// The stage of an expression of the reachable set (Part I §3, P4.1): the latest stage of its parts and of what it names
    /// or calls; `None` outside it.
    pub fn stage(&self, expr: BodyExpressionId) -> Option<super::Stage> {
        self.stages.stage(expr)
    }

    /// How many decisions the stage inference took, one taken again included: its work, linear in the design.
    pub fn stage_decisions(&self) -> u64 {
        self.stages.decisions()
    }

    /// The content stage of an expression of the reachable set (P2.6): the later of its stage and of what a call of
    /// a function value it holds reads (a closure's body, its parameters `const`, over what it captures; one chosen by a
    /// selector or held in an aggregate); `None` outside it.
    pub fn content_stage(&self, expr: BodyExpressionId) -> Option<super::Stage> {
        super::stage::ContentStage::new(&self.stages).of(expr)
    }

    /// The chain from `expr` to what sets its content stage, outermost first, as [`stage_chain`](Self::stage_chain) gives it.
    pub fn content_chain(&self, expr: BodyExpressionId) -> Vec<super::StageLink> {
        super::stage::ContentStage::new(&self.stages).chain(expr)
    }

    /// Whether `param` is structural by the position table (§8.1.2, Appendix B.2.1): some read of it stands at a row marked †.
    /// No other read marks a param; a param that alone selects the kind of a branch (§11 rule 3) is marked by elaboration.
    pub fn is_structural_param(&self, param: DeclarationId) -> bool {
        self.structural_params.contains(&param)
    }

    /// Whether `param` is structural by the position table for its variant alone (§8.1.2).
    pub fn is_variant_structural_param(&self, param: DeclarationId) -> bool {
        self.variant_structural_params.contains(&param)
    }

    /// Whether the parameter `parameter` of a function chooses structure where the function is written out: the index of a node or the
    /// trip count of a loop that builds reads it (Appendix B.2.1, rows 4 and 18), so its argument is folded there.
    pub fn is_structural_argument(&self, parameter: DeclarationId) -> bool {
        self.structural_arguments.contains(&parameter)
    }

    /// Whether elaboration folds `param` with the template at the head of a placement: the head reads it, or the block of a template
    /// the head reaches does (`let t = M { g: gain }; t(s)`), whose values are constants of the template held.
    pub fn is_folded_with_a_template(&self, param: DeclarationId) -> bool {
        self.template_params.contains(&param)
    }

    /// Whether the connection `argument` of a placement through a template names a field of a bundle by a handle of it: no port of the
    /// module placed may drive it (§7 rule 13).
    pub fn is_given_through_a_bundle_handle(&self, argument: BodyExpressionId) -> bool {
        self.bundle_handle_connections.contains(&argument)
    }

    /// Whether a position that needs a constant reads `param` through an instance (`g.n`, §8.2.8).
    pub fn is_read_through_an_instance(&self, param: DeclarationId) -> bool {
        self.instance_reads.params.contains(&param)
    }

    /// The reads of an item of an instance that `module` writes and a position that needs a constant reaches.
    pub fn instance_reads(&self, module: DeclarationId) -> &[BodyExpressionId] {
        self.instance_reads.reads.get(&module).map_or(&[], Vec::as_slice)
    }

    /// Whether `expr` has the effect *emits* (P4.2): it calls `emit`, or a function, method or closure whose body does.
    pub fn expression_emits(&self, expr: BodyExpressionId) -> bool {
        self.stages.emission(expr).is_some()
    }

    /// The chain from `expr` to the call of `emit` it reaches, outermost first: each function read through, then the leaf
    /// (the call of `emit` itself). Empty for an expression that does not emit.
    pub fn emit_chain(&self, expr: BodyExpressionId) -> Vec<super::StageLink> {
        self.stages.emit_chain(expr)
    }

    /// The chain from `expr` to what sets its stage, outermost first: each `let`, `const`, function or module read through,
    /// then the expression that names or calls the declaration carrying the stage. Empty for a `const` expression.
    pub fn stage_chain(&self, expr: BodyExpressionId) -> Vec<super::StageLink> {
        self.stages.chain(expr)
    }

    /// Whether the body of the function `function` of `design` holds an expression that emits (part VI §19), by whatever
    /// call it reaches `emit`: a function, a method, a bound or a function value.
    pub fn function_emits(&self, design: &Design, function: DeclarationId) -> bool {
        let DeclarationKind::Fn(FnData { body: Some(body), .. }) = &design.declaration_data(function).kind else { return false };
        let walk = BodyWalk::new(design);
        let mut inside = Vec::new();
        for expression in walk.block_expressions(body) {
            walk.descendants_depth_first(expression, &mut inside);
        }
        inside.into_iter().any(|expression| self.expression_emits(expression))
    }

    /// The type of a discrete port or signal declaration, `CheckedType::Carrier`; `None` for a node, a
    /// param or a declaration outside the reachable set.
    pub fn carrier(&self, decl: DeclarationId) -> Option<&CheckedType> {
        self.carriers.get(&decl)
    }

    /// Whether the elements of the carrier `decl` no initial value covers are judged per instance (`E0187`): a length is
    /// not known yet and a constant element names some of them, or a drive is written inside generation.
    pub fn defers_missing_initial_value(&self, decl: DeclarationId) -> bool {
        self.deferred_coverage.missing_initial.contains(&decl)
    }

    /// Whether the array carrier `decl` has an initial value and an `out` port of a child holds some of its elements, with a
    /// length not known yet: `E0223` is judged per instance, once every element is handed.
    pub fn defers_handed_initial_value(&self, decl: DeclarationId) -> bool {
        self.deferred_coverage.handed_initial.contains(&decl)
    }

    /// Whether the array carrier `decl` has an initial value and undelayed definitions name some of its elements, with a
    /// length not known yet: `E0338` is judged per instance, once every element is defined.
    pub fn defers_defined_initial_value(&self, decl: DeclarationId) -> bool {
        self.deferred_coverage.defined_initial.contains(&decl)
    }

    /// Whether a drive of the carrier `decl` reaches elements only the elaborator folds (a generic level, a generation
    /// index, a drive written inside generation): two definitions sharing an element (`E0335`), a definition and a commit
    /// sharing one (`E0221`) and a second drive of an element handed to an `out` port (`E0220`) are judged per instance.
    pub fn defers_drive_overlaps(&self, decl: DeclarationId) -> bool {
        self.deferred_coverage.overlaps.contains(&decl)
    }

    /// Whether the carrier `decl` (or each carrier of an array of them) has a one-driver nature (§5.2): a loop of
    /// definitions through it is an error, where one through resolved carriers only settles by relaxation (§8.2.3).
    pub fn is_one_driver(&self, decl: DeclarationId) -> bool {
        match self.carriers.get(&decl).map(CheckedType::innermost) {
            Some(CheckedType::Carrier { nature, value }) => super::analog::nature_rules::NatureRules::of_carrier(&self.traits, *nature, value).one_driver,
            _ => false,
        }
    }

    /// The nature of the carrier type `ty` (or of each carrier of an array of them) when a carrier of it combines the drives of
    /// several modules: its nature has an `impl Resolve` for what it holds (§4 rule 8), or is a parameter whose bound says so.
    pub fn resolved_nature(&self, ty: &CheckedType) -> Option<DeclarationId> {
        match ty.innermost() {
            CheckedType::Carrier { nature, value } if super::analog::nature_rules::NatureRules::of_carrier(&self.traits, *nature, value).resolved => Some(*nature),
            _ => None,
        }
    }

    /// The type of a port or signal declared as an array of discrete carriers (`[Bit<u8>; 4]`, nested included): an
    /// array whose innermost element is a `CheckedType::Carrier`.
    pub fn carrier_array(&self, decl: DeclarationId) -> Option<&CheckedType> {
        self.carriers.get(&decl).filter(|ty| matches!(ty, CheckedType::Array(..)) && matches!(ty.innermost(), CheckedType::Carrier { .. }))
    }

    /// The type of a port or signal declared as an array of nodes (`[Electrical; 4]`): an array whose innermost
    /// element is a `CheckedType::Node`.
    pub fn node_array(&self, decl: DeclarationId) -> Option<&CheckedType> {
        self.carriers.get(&decl).filter(|ty| matches!(ty, CheckedType::Array(..)) && match ty.innermost() {
            CheckedType::Node(_) => true,
            // an array of a nature parameter is an array of the nodes of the nature a placement gives it
            CheckedType::Param(param) => super::generics::generics::GenericSignature::is_nature_parameter(self.design, *param),
            _ => false,
        })
    }

    /// Whether the integer literal at `span` of `file` has a width of its generic item, which each instance judges its range in:
    /// `Some` with whether it is the operand of a unary `-`, `None` for a literal the check judged (§1.4.9).
    pub fn generic_width_literal(&self, file: FileId, span: Span) -> Option<bool> {
        self.generic_width_literals.get(&(file, span)).copied()
    }

    /// What every written `impl` of the trait of the function `item` gives for it: what a call through a bound, or a derived
    /// operator over a type's parts, may run.
    pub fn implementations_of(&self, item: DeclarationId) -> Vec<DeclarationId> {
        self.traits.implementations_of(item)
    }

    /// What a call or a placement refers to.
    pub fn callee(&self, expr: BodyExpressionId) -> Option<Callee> {
        self.callees.get(&expr).copied()
    }

    /// The calls of the checked design that place a `cross` or an `at` (Part IV §13 rule 10).
    pub(crate) fn event_sources(&self) -> EventSources<'_, 'd> {
        EventSources::new(self.design, &self.callees)
    }

    /// The language item of the core module or core function of `std/core.msl` (§14) the call or placement `expr` calls; `None`
    /// for any other callee.
    pub fn core_item(&self, expr: BodyExpressionId) -> Option<LanguageItem> {
        match self.callee(expr)? {
            Callee::Core(item) => Some(item),
            Callee::Function(_) | Callee::Module(_) | Callee::Method(_) | Callee::Bound { .. } => None,
        }
    }

    /// The arguments of a call of a function, one slot per parameter in order: the argument bound
    /// to it, or `None` for an optional parameter left out (§3.2).
    pub fn binding(&self, expr: BodyExpressionId) -> Option<&[Option<BodyExpressionId>]> {
        self.bindings.get(&expr).map(Vec::as_slice)
    }

    /// The type the context gave the read `read` of an item of a child placed through a template (`c0.cs`, §8.4.8): the
    /// elaborator checks the concrete item has it. `None` for a node read or any other expression.
    pub fn template_item(&self, read: BodyExpressionId) -> Option<&CheckedType> {
        self.template_items.get(&read)
    }

    /// The instantiation a call of a generic function of the reachable set makes: the function and
    /// the argument of each parameter, inferred or written, defaults filled in.
    pub fn instantiation(&self, call: BodyExpressionId) -> Option<&Instantiation> {
        self.instantiations.get(&call)
    }

    /// The field arguments of the call `call` of a function that declares a named variadic, in the order written
    /// (§3.2.12); `None` for any other call.
    pub fn record_arguments(&self, call: BodyExpressionId) -> Option<&[RecordArgument]> {
        self.record_arguments.get(&call).map(Vec::as_slice)
    }

    /// The arguments the bound writes for its trait in the call `call` of a method through a bound (`C: Convert<f64>`
    /// gives `[f64]`, `X: A<3, u8>` gives `[3, u8]`), the defaults filled; empty for a trait with none. The call's `impl` is
    /// the one whose arguments fit that list.
    pub fn bound_arguments(&self, call: BodyExpressionId) -> &[GenericValue] {
        self.bound_arguments.get(&call).map_or(&[], |arguments| arguments.values.as_slice())
    }

    /// What the parameters of the traits whose supertrait clauses gave the call `call` through a bound its arguments stand for
    /// (`TraitArguments::through`); empty for a bound that names the trait itself.
    pub fn bound_supertraits(&self, call: BodyExpressionId) -> Option<&Substitution> {
        self.bound_arguments.get(&call).map(|arguments| &arguments.through)
    }

    /// How the read `expr` of a trait's constant through a type is dispatched; `None` for any other expression.
    pub fn associated_read(&self, expr: BodyExpressionId) -> Option<&AssociatedRead> {
        self.associated_reads.get(&expr)
    }

    /// Takes the `impl` headers and bound values `other` recorded that this table lacks: what a checker that
    /// read every `impl` of the design adds to the table of the top.
    pub(super) fn adopt_impl_headers(&mut self, other: Types<'_>) {
        for expression in other.header_constants() {
            self.adopt_constant(&other, expression);
        }
        for (declaration, header) in other.impl_headers {
            self.impl_headers.entry(declaration).or_insert(header);
        }
        for written in other.bound_values {
            if !self.bound_values.contains(&written) {
                self.bound_values.push(written);
            }
        }
    }

    /// The const expressions the headers and the bounds recorded here hold, which an instantiation evaluates.
    fn header_constants(&self) -> Vec<BodyExpressionId> {
        let types = self.impl_headers.values().map(|header| GenericValue::Type(header.self_type.clone()));
        let arguments = self.impl_headers.values().flat_map(|header| &header.trait_arguments).chain(self.bound_values.iter().flat_map(|written| &written.values));
        let found = std::cell::RefCell::new(Vec::new());
        for value in types.chain(arguments.cloned()) {
            value.replacing_terms(&|term| {
                found.borrow_mut().extend(term.expressions());
                None
            });
        }
        found.into_inner()
    }

    /// Takes what `other` knows of the const expression `expression` and its operands, where this table has no type for them.
    fn adopt_constant(&mut self, other: &Types<'_>, expression: BodyExpressionId) {
        if self.expressions[expression.index()].is_none() {
            self.expressions[expression.index()] = other.expressions[expression.index()].clone();
            self.callees.extend(other.callees.get(&expression).map(|callee| (expression, callee.clone())));
            self.methods.extend(other.methods.get(&expression).map(|method| (expression, *method)));
            self.bindings.extend(other.bindings.get(&expression).map(|binding| (expression, binding.clone())));
            self.instantiations.extend(other.instantiations.get(&expression).map(|instantiation| (expression, instantiation.clone())));
        }
        for operand in crate::pom::BodyWalk::new(self.design).expression_children(&self.design.expression_node(expression).kind) {
            self.adopt_constant(other, operand);
        }
    }

    /// What the trait bound `bound`, written with arguments, gives its trait; `None` for a bound written with none.
    pub fn bound_values(&self, bound: &GenericBound) -> Option<&BoundValues> {
        self.bound_values.iter().find(|written| &written.bound == bound)
    }

    /// The inherent constant the read `expr` through a primitive type names; `None` for any other expression.
    pub fn inherent_constant(&self, expr: BodyExpressionId) -> Option<&InherentConstant> {
        self.inherent_constants.get(&expr)
    }

    /// How the path `expr` through `Self` with open parameters chooses its inherent item in each instance; `None` for any other.
    pub fn inherent_dispatch(&self, expr: BodyExpressionId) -> Option<&InherentDispatch> {
        self.inherent_dispatches.get(&expr)
    }

    /// The locals, params and ports of the body around the closure `expr` that it reads, so captures by value (§1.5.14);
    /// `None` for an expression that is no closure the check typed.
    pub fn closure_captures(&self, expr: BodyExpressionId) -> Option<&std::collections::BTreeSet<DeclarationId>> {
        self.closure_captures.get(&expr)
    }

    /// The header of the trait `impl` `declaration`: its self type and its trait's arguments; `None` for one the check did not judge.
    pub fn impl_header(&self, declaration: DeclarationId) -> Option<&ImplHeader> {
        self.impl_headers.get(&declaration)
    }

    /// The `impl Resolve<X, V> for N` a definition or a commit to a carrier of the resolved nature `N`
    /// picked through the type of its value `value` (§5.2.15); `None` for any other expression.
    pub fn drive_impl(&self, value: BodyExpressionId) -> Option<DeclarationId> {
        self.drive_impls.get(&value).copied()
    }

    /// The `impl Resolve`s the definitions and commits of the carrier `carrier` (a port or a signal of a resolved
    /// nature) of one module picked, in source order: what its drive is typed as (§5.2.15).
    pub fn carrier_drive_impls(&self, carrier: DeclarationId) -> &[DeclarationId] {
        self.carrier_drive_impls.get(&carrier).map_or(&[], Vec::as_slice)
    }

    /// The `impl Resolve`s of the resolved nature `nature` as they are written, in declaration order; empty for a nature no
    /// carrier of which the check reached. [`ResolveImpl::at`](super::ResolveImpl::at) gives one for the arguments of a carrier.
    pub fn resolve_impls(&self, nature: DeclarationId) -> &[super::analog::nature::ResolveImpl] {
        self.resolve_tables.get(&nature).map_or(&[], Vec::as_slice)
    }

    /// Whether the function parameter `param` is a handle: it stands for the carrier the caller passes (§3.1.5).
    pub fn handle(&self, param: DeclarationId) -> bool {
        self.handles.contains(&param)
    }

    /// Whether the parameter `param` takes a discrete reference that may be left out (§3.2.8): its body reads an optional value.
    pub fn optional_reference(&self, param: DeclarationId) -> bool {
        self.handles.contains_optional(&param)
    }

    /// Whether the array `array` written in place is one of references to params (§3.1.6, §3.7.7), not of the values they hold.
    pub fn is_param_array(&self, array: BodyExpressionId) -> bool {
        self.handles.contains_param_array(array)
    }

    /// What the definition of the generic function `item` defers to each instantiation: its
    /// `where`, the lengths it could only accept and its const expressions (Q1 (c)).
    pub fn obligations(&self, item: DeclarationId) -> &[super::Obligation] {
        self.obligations.get(&item).map_or(&[], Vec::as_slice)
    }

    /// What `module` defers to each body it is lowered to: the lengths that read its params (§8.1.2).
    pub fn body_obligations(&self, module: DeclarationId) -> &[super::Obligation] {
        self.body_obligations.get(&module).map_or(&[], Vec::as_slice)
    }

    /// The lengths `module` reads through the instances it places, each known in the bodies it is lowered to.
    pub fn placed_terms(&self, module: DeclarationId) -> &[super::PlacedTerm] {
        self.placed_terms.get(&module).map_or(&[], Vec::as_slice)
    }

    /// The lengths wanted of `value`, given to a param or a port of a module.
    pub fn given_terms(&self, value: BodyExpressionId) -> &[super::PlacedTerm] {
        self.given_terms.get(&value).map_or(&[], Vec::as_slice)
    }

    /// What `value`, given to a param or a port of a module, defers to the placement: the lengths wanted over that module's params.
    pub fn given_obligations(&self, value: BodyExpressionId) -> &[super::Obligation] {
        self.given_obligations.get(&value).map_or(&[], Vec::as_slice)
    }

    /// The instantiation a type node of the reachable set writes when it is a use of a generic
    /// struct or enum (`Pair<f64>`); `None` for any other type.
    pub fn written_instantiation(&self, ty: BodyTypeId) -> Option<Instantiation> {
        match self.written.get(&ty)? {
            CheckedType::Struct(Nominal { declaration: decl, arguments }) | CheckedType::Enum(Nominal { declaration: decl, arguments }) if !arguments.is_empty() => Some(Instantiation { item: *decl, arguments: arguments.clone() }),
            _ => None,
        }
    }

    /// The type a type node of the reachable set writes (a signature, an annotation, a cast).
    pub fn written(&self, ty: BodyTypeId) -> Option<&CheckedType> {
        self.written.get(&ty)
    }

    /// Whether the written type `ty` is the name of a nature parameter of a generic item: a node of the nature a use gives.
    pub fn is_nature_parameter_type(&self, design: &Design, ty: BodyTypeId) -> bool {
        matches!(self.written.get(&ty), Some(CheckedType::Param(param)) if super::generics::generics::GenericSignature::is_nature_parameter(design, *param))
    }

    /// The type of a `Binding` declaration.
    pub fn local(&self, binding: DeclarationId) -> Option<&CheckedType> {
        self.locals.get(&binding)
    }

    /// The arguments of the generic `impl` that holds the method `function`, found from the receiver's type
    /// `receiver` by taking the `impl`'s self type apart (`impl<T: Shape> Describe for T` meeting `Sq` gives `T = Sq`,
    /// `impl<T> Window<T>` meeting `Window<f64>` gives `T = f64`), in the order of the `impl`'s parameters. `None` when
    /// the method is not of a generic `impl` or a parameter stays open.
    pub fn impl_arguments(&self, function: DeclarationId, receiver: &CheckedType) -> Option<Vec<GenericValue>> {
        let owner = self.design.declaration_data(function).parent.filter(|owner| matches!(self.design.declaration_data(*owner).kind, crate::pom::DeclarationKind::Impl(_)) && self.design.declaration_data(*owner).generics_span.is_some())?;
        let first = self.design.declaration_data(function).children.iter().copied().find(|child| matches!(self.design.declaration_data(*child).kind, crate::pom::DeclarationKind::FnParam(_)))?;
        let signature = super::GenericSignature::of(self.design, owner);
        let mut inference = super::generics::inference::Inference::new(&signature);
        inference.unify(self.local(first)?, receiver);
        signature.parameters().iter().map(|parameter| inference.found().get(parameter.declaration).cloned()).collect()
    }

    /// The modules, functions and constants checked, in first-reach order.
    pub fn reached(&self) -> &[DeclarationId] {
        &self.reached
    }
}

impl Types<'_> {
    /// The number of levels of `ty`'s derived `Repr` (§2 rules 2 to 6): the scalars, a tuple, an array and an `Option` from
    /// their parts, a struct its fields end to end, an enum its tag then its widest payload; for a layout written by hand, the
    /// `WIDTH` of its `impl`, at any depth. `None` for a type with no `Repr` among the types the check reached.
    pub fn repr_levels(&self, ty: &CheckedType) -> Option<u32> {
        let sum = |parts: &[CheckedType]| parts.iter().try_fold(0u32, |total, part| total.checked_add(self.repr_levels(part)?));
        match ty {
            CheckedType::Tuple(items) => sum(items),
            CheckedType::Array(element, Length::Fixed(length)) => u32::try_from(*length).ok()?.checked_mul(self.repr_levels(element)?),
            CheckedType::Struct(_) | CheckedType::Enum(_) if let Some(entry) = self.traits.hand_written_repr(ty) => crate::elaboration::ConstEval::new(self.design, self).written_levels(entry.declaration, ty),
            CheckedType::Struct(nominal) if self.fields(nominal.declaration).is_none() => None,
            CheckedType::Struct(nominal) => sum(&self.instance_fields(nominal.declaration, nominal).into_iter().map(|field| field.value_type).collect::<Vec<_>>()),
            CheckedType::Enum(nominal) => {
                let tag = self.enum_tag(nominal.declaration)?.tag_levels;
                let variants = self.design.declaration_data(nominal.declaration).children.iter().copied().filter(|child| matches!(self.design.declaration_data(*child).kind, DeclarationKind::Variant(_)));
                let widest = variants.map(|variant| sum(&self.instance_fields(variant, nominal).into_iter().map(|field| field.value_type).collect::<Vec<_>>())).try_fold(0u32, |widest, payload| Some(widest.max(payload?)))?;
                tag.checked_add(widest)
            }
            other => other.levels(),
        }
    }
}
