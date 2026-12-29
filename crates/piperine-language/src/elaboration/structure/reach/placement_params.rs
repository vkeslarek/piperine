//! The params a placement binds in its module (§8.1.16, edge case 5): the value the placement's param block (or its template) gives,
//! else the default over the params before it. One fold serves the two frames that read a placed module's params outside its own
//! body: a hoisted frame (`hoist.rs`) and a reach frame (`reach/fields.rs`), which reads a child's `let`s in
//! the parent's context (§8.2.25).
//!
//! The fold reports nothing itself: it returns what it folded, what it could not (`DeferredParam`), and what is wrong with the
//! placement (`ParamFault`). A hoisted frame reports the faults but a value over a param of the caller that does not fold, which it reads
//! in place, and is refused on any it reports. A reach frame stands for a child whose own
//! placement already reported them, so it reports none, and a param it could not fold (a value over a param of the reader that is
//! not a key, `Cell(a) { k: m * 2.0 }`) is read where a `let` of the child reads it, lowered in its place (`lower_deferred_param`).

use crate::elaboration::structure::StructureLowering;
use crate::elaboration::structure::deferred_where::DeferredCondition;
use std::collections::BTreeMap;

use piperine_ir::{TypeConstant, ExpressionId as LoweredExpr};

use crate::elaboration::constants::{Bindings, ConstFault};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::{Diagnostic, Span};
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyFieldInitializer, FileId, PomResolution};
use crate::types::Substitution;

/// A param of a placed module whose value does not fold to a constant: the expression it is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum DeferredParam {
    /// The value the placement gives, written in the caller: lowered in the frame of the caller.
    Given(BodyExpressionId),
    /// The default of the param, over a param before it that did not fold: lowered in the frame of the placed module.
    Default(BodyExpressionId),
}

/// What is wrong with the params a placement binds, in the order the fold met it.
#[derive(Debug, Clone)]
pub(in crate::elaboration) enum ParamFault {
    /// A given value or a default that does not fold to a constant, and what was being folded.
    NotFolded(ConstFault, &'static str),
    /// A required param the placement leaves out, by name (`E0319`).
    Required(String),
    /// A param whose `where` is false for the placement, by name (`E0317`).
    WhereFalse(String),
}

/// The params a placement binds in its module.
#[derive(Debug, Clone, Default)]
pub(in crate::elaboration) struct PlacementParams {
    /// The params that fold, each to its constant.
    pub(in crate::elaboration) values: BTreeMap<DeclarationId, TypeConstant>,
    /// The params that fold for the initial values of the module alone, each to its constant: they are among `deferred` too, since any
    /// other read is in place (`structure/initial_params.rs`).
    pub(in crate::elaboration) initial: BTreeMap<DeclarationId, TypeConstant>,
    /// The params that do not fold, each to the expression it is read as.
    pub(in crate::elaboration) deferred: BTreeMap<DeclarationId, DeferredParam>,
    /// Why each of them does not.
    pub(in crate::elaboration) unfolded: BTreeMap<DeclarationId, ConstFault>,
    /// The `where` of each param whose condition reads a param that does not fold: it cannot be judged here, and a hoisted placement
    /// checks it when the run starts (`StructureLowering::lower_deferred_conditions`).
    pub(in crate::elaboration) deferred_conditions: Vec<DeferredCondition>,
    /// What is wrong with the placement.
    pub(in crate::elaboration) faults: Vec<ParamFault>,
    /// The params that hold what a host's run param bound, not what the placement gives.
    pub(in crate::elaboration) from_host: std::collections::BTreeSet<DeclarationId>,
}

/// Where a placement is written: the param block (or the template) it gives its module, and the constants and generic arguments of
/// the caller its given values fold over.
pub(in crate::elaboration) struct PlacementSite<'a> {
    /// The fields of the placement's param block.
    pub(in crate::elaboration) fields: &'a [BodyFieldInitializer],
    /// The template the placement is written through: it fixes every param the block does not bind again (P5.5).
    pub(in crate::elaboration) template: Option<&'a crate::elaboration::structure::templates::TemplateValue>,
    /// The caller's constants: its params that fold, its loop variables.
    pub(in crate::elaboration) caller: &'a Bindings,
    /// The caller's generic arguments.
    pub(in crate::elaboration) caller_substitution: &'a Substitution,
    /// The path of the instance placed, where a host's run params reach the fold.
    pub(in crate::elaboration) host: Option<&'a str>,
}

impl StructureLowering<'_, '_, '_> {
    /// What a host's run param at the path `host` binds the param `param` of `module` to, and the value the defaults after it
    /// read in place of `value`: a key param's recomputes them on the device too; any other is written after they are read.
    fn host_bound(&mut self, module: DeclarationId, host: Option<&str>, name: &str, param: DeclarationId, value: TypeConstant) -> (Option<TypeConstant>, TypeConstant) {
        let bound = host.and_then(|path| self.host_constant(path, name, param, value));
        (bound, bound.filter(|_| self.state.structure.keys.is_key(module, param)).unwrap_or(value))
    }

    /// The constant of the default `expr` over the params before it, `earlier`, which the lengths in it are written over too.
    fn default_param_constant(&mut self, expr: BodyExpressionId, earlier: &Bindings) -> Result<TypeConstant, ConstFault> {
        let outer = self.state.constants.set_frame_params(earlier.clone());
        let constant = self.param_constant(expr, earlier, None);
        self.state.constants.set_frame_params(outer);
        constant
    }

    /// The params a placement of `module` at `site` binds, reporting nothing (see the module documentation).
    pub(in crate::elaboration) fn fold_placement_params(&mut self, module: DeclarationId, site: &PlacementSite) -> PlacementParams {
        let params: Vec<DeclarationId> = self.state.design.declaration_data(module).children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Param(_))).collect();
        let mut bindings = Bindings::new();
        let mut folded = PlacementParams::default();
        let template_values = match site.template.map(|template| self.template_constants(template)).transpose() {
            Ok(values) => values.unwrap_or_default(),
            Err(fault) => {
                folded.faults.push(ParamFault::NotFolded(fault, "a param value of a template"));
                return folded;
            }
        };
        for param in &params {
            let data = self.state.design.declaration_data(*param).clone();
            let DeclarationKind::Param(declared) = &data.kind else { continue };
            let fixed = template_values.iter().find(|(bound, _, _)| bound == param).map(|(_, value, _)| *value);
            let given = site.fields.iter().find(|field| field.resolution == PomResolution::Declaration(*param)).map(|field| field.value);
            let name = data.name.as_ref().map_or("", |n| n.text.as_str()).to_string();
            let value = match given.or(declared.default) {
                // a template folded the value already
                _ if given.is_none() && let Some(fixed) = fixed => fixed,
                // a given value reads the caller's constants (its params, its loop variables); a default the params before it
                Some(expr) => {
                    let constant = if given.is_some() { self.param_constant(expr, site.caller, Some(site.caller_substitution)) } else { self.default_param_constant(expr, &bindings) };
                    match constant {
                        Ok(value) => value,
                        Err(fault) => {
                            let deferred = if given.is_some() { DeferredParam::Given(expr) } else { DeferredParam::Default(expr) };
                            folded.deferred.insert(*param, deferred);
                            let initial = if given.is_some() { self.param_constant(expr, &site.caller.for_initial_values(), Some(site.caller_substitution)) } else { self.default_param_constant(expr, &bindings.for_initial_values()) };
                            if let Ok(value) = initial {
                                folded.initial.insert(*param, value);
                                self.bind_initial_param(&mut bindings, *param, value);
                            }
                            folded.unfolded.insert(*param, fault.clone());
                            folded.faults.push(ParamFault::NotFolded(fault, "a param value of a placed module"));
                            continue;
                        }
                    }
                }
                // a param left out is the `omitted()` of its type (§8.1.17), as for a placement that keeps its body
                None if let Some(omitted) = self.omitted_param(declared) => omitted,
                None => {
                    folded.faults.push(ParamFault::Required(name));
                    continue;
                }
            };
            let (bound, read_by_defaults) = self.host_bound(module, site.host, &name, *param, value);
            self.bind_param(&mut bindings, *param, read_by_defaults);
            if bound.is_some() {
                folded.from_host.insert(*param);
            }
            folded.values.insert(*param, bound.unwrap_or(value));
        }
        self.judge_where_conditions(&params, &bindings, &mut folded);
        folded
    }

    /// Judges the `where` condition of each param of a placement under its folded values: a false one is a fault, one
    /// that reads a deferred param is kept to be judged later.
    fn judge_where_conditions(&mut self, params: &[DeclarationId], bindings: &Bindings, folded: &mut PlacementParams) {
        for param in params {
            let data = self.state.design.declaration_data(*param).clone();
            let DeclarationKind::Param(declared) = &data.kind else { continue };
            let Some(condition) = declared.where_ else { continue };
            match self.state.constants.value(condition, bindings) {
                Ok(TypeConstant::Bool(false)) => folded.faults.push(ParamFault::WhereFalse(data.name.as_ref().map_or("", |n| n.text.as_str()).to_string())),
                Err(ConstFault::UnboundParam { .. }) if !folded.deferred.is_empty() => folded.deferred_conditions.push(DeferredCondition { param: *param, condition }),
                _ => {}
            }
        }
    }

    /// The params of a hoisted placement of `module` (`hoist.rs`): a param whose value reads a param of the caller that does not fold
    /// (`laplace_nd::<1, 2>(x) { den: [1.0, tau] }`, `tau` a body `let` over the caller's params; §8.1.19) is deferred and read in place,
    /// as a reach frame reads it; every other fault is reported at `span` of `file`. `None` after a diagnostic.
    pub(in crate::elaboration) fn hoisted_placement_params(&mut self, module: DeclarationId, site: &PlacementSite, file: FileId, span: Span) -> Option<PlacementParams> {
        let mut folded = self.fold_placement_params(module, site);
        let faults = std::mem::take(&mut folded.faults);
        let reported = faults.iter().filter(|fault| !matches!(fault, ParamFault::NotFolded(ConstFault::UnboundParam { .. }, _))).count();
        for fault in faults {
            match fault {
                ParamFault::NotFolded(ConstFault::UnboundParam { .. }, _) => {}
                ParamFault::NotFolded(fault, position) => self.const_fault(&fault, position),
                ParamFault::Required(name) => self.report(file, Diagnostic::new("E0319", format!("the placement leaves the required param `{name}` unbound"), span, "required param not bound")),
                ParamFault::WhereFalse(name) => self.report(file, Diagnostic::new("E0317", format!("the `where` of the param `{name}` is false for this placement"), span, "`where` is false")),
            }
        }
        (reported == 0).then_some(folded)
    }

    /// The param `decl` of the frame `scope.frame` that its placement left to be read in place (`DeferredParam`): the given value
    /// lowered in the caller's frame, the default in the frame itself. `None` for a param the frame does not defer.
    pub(in crate::elaboration) fn lower_deferred_param(&mut self, scope: &mut ElaboratorScope, decl: DeclarationId) -> Option<LoweredExpr> {
        match self.state.structure.frames.get(scope.values.frame)?.deferred_params.get(&decl).copied()? {
            DeferredParam::Given(expr) => self.in_caller(scope, |this, scope| this.values().lower_expression(scope, expr)),
            DeferredParam::Default(expr) => self.values().lower_expression(scope, expr),
        }
    }
}
