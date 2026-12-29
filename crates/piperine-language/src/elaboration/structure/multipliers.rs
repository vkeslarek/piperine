//! The instances whose number of copies (`InstanceMultiplicity`, §8.5.6) multiplies the code of a body.
//!
//! The multiplicity of an instance is the product of `count` over itself and its ancestors. The code of the module of a body and
//! of the operators it holds is lowered in one body, so their params are at hand. The ancestors have bodies of their own: a body
//! placed under one that implements the trait takes the params of that ancestor after its own ([`ParamProvenance::Multiplier`]), each given by the
//! body that places it, so `count` is computed where it is used and a param it reads stays settable. The ancestors are part of the
//! key of the body ([`Multiplier`]): a module placed under none keeps the body it has.

use piperine_ir::{BodyParam, ChildValue, Expression, ExpressionId as LoweredExpr, IrOrigin, TypeConstant, ValueType};

use super::children::ChildPlan;
use super::StructureLowering;
use crate::elaboration::constants::{AssociatedItem, Bindings};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::functions::instances::FunctionInstance;
use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind, LanguageItem};
use crate::types::{CheckedType, GenericSignature, Nominal, Substitution};

/// An instance that implements `InstanceMultiplicity`, above the body that is lowered.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::elaboration) struct Multiplier {
    /// Its module.
    pub(in crate::elaboration) module: DeclarationId,
    /// The arguments of the instance of a generic module; `None` for a module as written.
    pub(in crate::elaboration) instance: Option<FunctionInstance>,
}

/// Where the body that places a child reads the params of a multiplier of the child.
#[derive(Debug, Clone, Copy)]
pub(in crate::elaboration) enum MultiplierSource {
    /// It is an ancestor of the body too: the params the body itself takes.
    Inherited,
    /// It is the instance of the body.
    Body,
    /// It is an operator the body holds: its frame, and its place among the operators around the child, the outermost first.
    Operator { frame: usize, depth: usize },
}

/// The instance the `self` of a `count` stands for.
#[derive(Debug, Clone, Copy)]
pub(in crate::elaboration) enum InstanceReceiver {
    /// The module of the frame.
    Frame(usize),
    /// An ancestor of `module`, whose params the body takes from the index `first` on.
    Ancestor { module: DeclarationId, first: u32 },
}

/// One factor of a multiplicity: the instance, and the generic arguments its module is read under.
pub(in crate::elaboration) struct MultiplicityFactor {
    /// The instance the count is of.
    pub(in crate::elaboration) receiver: InstanceReceiver,
    /// Its module.
    pub(in crate::elaboration) module: DeclarationId,
    /// Its generic arguments.
    pub(in crate::elaboration) substitution: Substitution,
}

impl StructureLowering<'_, '_, '_> {
    /// The `count` of the `impl InstanceMultiplicity` of `module` under the generic arguments `substitution`; `None` for a module
    /// that does not implement it, whose instance is one copy.
    pub(in crate::elaboration) fn count_of(&self, module: DeclarationId, substitution: &Substitution) -> Option<AssociatedItem> {
        let signature = GenericSignature::of(self.state.design, module);
        let arguments = signature.parameters().iter().map(|parameter| substitution.get(parameter.declaration).cloned()).collect::<Option<Vec<_>>>()?;
        self.state.constants.written_item(LanguageItem::InstanceMultiplicityCount, &CheckedType::Module(Nominal { declaration: module, arguments }))
    }

    /// The factors of the multiplicity of the module of the frame `frame`, the outermost ancestor first; empty for an instance that is
    /// one copy.
    pub(in crate::elaboration) fn multiplicity_factors(&self, frame: usize) -> Vec<MultiplicityFactor> {
        let mut factors = Vec::new();
        let mut first = self.params_of(self.state.structure.frames[0].module).len() as u32;
        for multiplier in self.inherited_multipliers() {
            let substitution = self.multiplier_substitution(&multiplier);
            factors.push(MultiplicityFactor { receiver: InstanceReceiver::Ancestor { module: multiplier.module, first }, module: multiplier.module, substitution });
            first += self.handed_params(multiplier.module).len() as u32;
        }
        for at in self.frames_around(frame) {
            let held = &self.state.structure.frames[at];
            if self.count_of(held.module, &held.substitution).is_some() {
                factors.push(MultiplicityFactor { receiver: InstanceReceiver::Frame(at), module: held.module, substitution: held.substitution.clone() });
            }
        }
        factors
    }

    /// The frames from the body's own module to `frame`, the outermost first.
    fn frames_around(&self, frame: usize) -> Vec<usize> {
        let mut around = vec![frame];
        while let Some(parent) = around.last().and_then(|at| self.state.structure.frames[*at].parent) {
            around.push(parent);
        }
        around.reverse();
        around
    }

    /// The multipliers above the body being lowered.
    pub(super) fn inherited_multipliers(&self) -> Vec<Multiplier> {
        self.state.structure.lowering.as_ref().map(|key| key.multipliers.clone()).unwrap_or_default()
    }

    /// The generic arguments the code of `multiplier` is read under.
    fn multiplier_substitution(&self, multiplier: &Multiplier) -> Substitution {
        multiplier.instance.as_ref().map_or_else(Substitution::new, |instance| self.instance_substitution(instance.item, &instance.arguments))
    }

    /// The params of `module` a multiplier hands down: every one that has a value in a run. A `str` and a template exist at elaboration
    /// only, so a `count` that reads one is computed in the body of its own module alone and refused in a body below.
    pub(super) fn handed_params(&self, module: DeclarationId) -> Vec<DeclarationId> {
        let has_a_value = |param: &DeclarationId| match &self.state.design.declaration_data(*param).kind {
            DeclarationKind::Param(declared) => !self.is_template_param(*param) && !matches!(self.typed_written(declared.value_type), Some(CheckedType::Str)),
            _ => false,
        };
        self.params_of(module).into_iter().filter(has_a_value).collect()
    }

    /// The type of a value of the param `param` of `multiplier`. `None` after a diagnostic.
    fn handed_type(&mut self, multiplier: &Multiplier, param: DeclarationId) -> Option<ValueType> {
        let DeclarationKind::Param(declared) = &self.state.design.declaration_data(param).kind else { return None };
        let written = declared.value_type;
        let outer = self.elaboration.state.constants.set_substitution(self.multiplier_substitution(multiplier));
        let value_type = self.typed_written(written).and_then(|ty| self.value_type(&ty));
        self.state.constants.set_substitution(outer);
        if value_type.is_none() {
            self.internal_error("a param an instance under a multiplicity reads has no value type");
        }
        value_type
    }

    /// The params the body being lowered takes from its multipliers, after its own.
    pub(super) fn inherited_params(&mut self) -> Vec<BodyParam> {
        let mut params = Vec::new();
        for (position, multiplier) in self.inherited_multipliers().iter().enumerate() {
            for (index, param) in self.handed_params(multiplier.module).into_iter().enumerate() {
                let Some(value_type) = self.handed_type(multiplier, param) else { continue };
                let origin = self.state.locator.declaration(param);
                params.push(BodyParam { name: BodyParam::inherited_name(position, index), value_type, default: None, check: None, check_label: None, structure: Default::default(), source: piperine_ir::ParamProvenance::Multiplier, origin });
            }
        }
        params
    }

    /// The multipliers of a child placed in the frame `scope` reads, the outermost first, each with where the body reads its params.
    /// `None` after a diagnostic.
    pub(super) fn child_multipliers(&mut self, scope: &ElaboratorScope) -> Option<Vec<(Multiplier, MultiplierSource)>> {
        let mut chain: Vec<(Multiplier, MultiplierSource)> = self.inherited_multipliers().into_iter().map(|multiplier| (multiplier, MultiplierSource::Inherited)).collect();
        for (position, frame) in self.frames_around(scope.values.frame).into_iter().enumerate() {
            let held = &self.state.structure.frames[frame];
            let module = held.module;
            if self.count_of(module, &held.substitution).is_none() {
                continue;
            }
            let instance = if self.is_generic_module(module) { Some(self.instance_of_frame(scope, frame)?) } else { None };
            let source = if position == 0 { MultiplierSource::Body } else { MultiplierSource::Operator { frame, depth: position - 1 } };
            chain.push((Multiplier { module, instance }, source));
        }
        Some(chain)
    }

    /// The instance of a generic module the frame `frame` is. `None` after a diagnostic.
    fn instance_of_frame(&mut self, scope: &ElaboratorScope, frame: usize) -> Option<FunctionInstance> {
        let held = &self.state.structure.frames[frame];
        let (module, placed) = (held.module, held.call.zip(held.parent));
        let Some((call, parent)) = placed else {
            return self.state.structure.lowering.as_ref().and_then(|key| key.instance.clone());
        };
        let mut placer = ElaboratorScope::sub_scope(scope);
        let entry = self.enter_frame(&mut placer, parent);
        let instance = self.placement_instance(&placer, call, module);
        self.leave_frame(&mut placer, entry);
        instance
    }

    /// Gives the child of index `child`, whose own params are `own` in number, the params of its multipliers `chain`: a constant one
    /// is added to `constants`, any other is an expression over the params of this body. `None` after a diagnostic.
    pub(super) fn give_multipliers(&mut self, scope: &ElaboratorScope, (child, own): (u32, usize), chain: &[(Multiplier, MultiplierSource)], constants: &mut Vec<(u32, TypeConstant)>) -> Option<()> {
        if chain.is_empty() {
            return Some(());
        }
        let origin = self.state.locator.declaration(self.state.structure.frames[0].module);
        let mut inherited = self.params_of(self.state.structure.frames[0].module).len() as u32;
        let mut index = own as u32;
        let mut placer = ElaboratorScope::sub_scope(scope);
        for (multiplier, source) in chain {
            for param in self.handed_params(multiplier.module) {
                let value_type = self.handed_type(multiplier, param)?;
                let value = match source {
                    MultiplierSource::Inherited => {
                        inherited += 1;
                        self.emit(Expression::Param(inherited - 1), value_type, origin.clone())
                    }
                    MultiplierSource::Body => self.lower_frame_param(&mut placer, 0, param, value_type, origin.clone())?,
                    MultiplierSource::Operator { frame, .. } => match self.state.structure.frames[*frame].params.get(&param).copied() {
                        Some(constant) => {
                            constants.push((index, constant));
                            index += 1;
                            continue;
                        }
                        None => self.lower_frame_param(&mut placer, *frame, param, value_type, origin.clone())?,
                    },
                };
                self.state.digital.structure.child_params.push((child, index, ChildValue::Expression(value)));
                index += 1;
            }
        }
        Some(())
    }

    /// The param `param` of the module of the frame `frame` as a value of the body: a param of the body, the constant its placement
    /// bound, or the value its placement gives over the params of its placer.
    fn lower_frame_param(&mut self, scope: &mut ElaboratorScope, frame: usize, param: DeclarationId, value_type: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        if frame == 0 {
            let index = self.params_of(self.state.structure.frames[0].module).iter().position(|own| *own == param)?;
            return Some(self.emit(Expression::Param(index as u32), value_type, origin));
        }
        self.record_frozen_params(frame, param);
        if let Some(value) = self.state.structure.frames[frame].params.get(&param).copied() {
            return Some(self.values().constant_expression(value, value_type, origin));
        }
        let entry = self.enter_frame(scope, frame);
        let lowered = self.lower_deferred_param(scope, param);
        self.leave_frame(scope, entry);
        lowered
    }

    /// The read `read` of the param named `name` of the instance `receiver`, as a value of the body. `None` after a diagnostic: a param
    /// that has no value in a run (a `str`, a template) is not handed down to a body below its own.
    pub(in crate::elaboration) fn lower_receiver_param(&mut self, scope: &mut ElaboratorScope, receiver: InstanceReceiver, (read, name): (BodyExpressionId, &str), value_type: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let params = match receiver {
            InstanceReceiver::Frame(frame) => self.params_of(self.state.structure.frames[frame].module),
            InstanceReceiver::Ancestor { module, .. } => self.handed_params(module),
        };
        let Some(position) = params.iter().position(|param| self.written_name(*param) == name) else {
            let span = self.state.design.expression_node(read).span;
            self.report(scope.values.file, crate::msl::Diagnostic::new("E0161", format!("no param `{name}` in the module this instance is of"), span, "no such item"));
            return None;
        };
        match receiver {
            InstanceReceiver::Frame(frame) => self.lower_frame_param(scope, frame, params[position], value_type, origin),
            InstanceReceiver::Ancestor { first, .. } => Some(self.emit(Expression::Param(first + position as u32), value_type, origin)),
        }
    }

    /// The values the child `child` takes from its multipliers in an instance of the body whose params hold `own` and which took
    /// `inherited` from its own multipliers. `None` after a diagnostic.
    pub(super) fn multiplier_values(&mut self, child: &ChildPlan, own: &Bindings, inherited: &[TypeConstant]) -> Option<Vec<TypeConstant>> {
        let mut above = inherited.iter().copied();
        let mut values = Vec::new();
        for (multiplier, source) in &child.multipliers {
            let params = self.handed_params(multiplier.module);
            let bound = match source {
                MultiplierSource::Inherited => {
                    values.extend(above.by_ref().take(params.len()));
                    continue;
                }
                MultiplierSource::Body => own.clone(),
                MultiplierSource::Operator { depth, .. } => self.values_in_frames(own, &child.frames[..=*depth])?,
            };
            for param in params {
                let Some(value) = bound.get(param) else {
                    self.internal_error("a param an instance under a multiplicity reads has no value");
                    return None;
                };
                values.push(value);
            }
        }
        Some(values)
    }
}
