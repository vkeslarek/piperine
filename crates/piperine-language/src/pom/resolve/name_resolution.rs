//! The whole of name resolution: the stages that run after lowering, in order.

use super::super::Design;
use super::behaviors::BehaviorBinding;
use super::classify::Classifier;
use super::leaves::LeafResolution;
use super::members::MemberResolution;
use super::names::Names;
use super::alias_cycles::AliasCycles;
use super::shape::DeclarationShapeCheck;
use super::{ResolveContext, Output};

/// Name resolution over one freshly lowered design.
pub(in super::super) struct NameResolution<'design> {
    design: &'design mut Design,
}

impl<'design> NameResolution<'design> {
    /// The resolution that writes into `design`.
    pub(in super::super) fn new(design: &'design mut Design) -> Self {
        NameResolution { design }
    }

    /// Run every resolution stage over the freshly lowered design.
    pub(in super::super) fn run(&mut self) {
        let design = &mut *self.design;
        let out = {
            let mut ctx = ResolveContext::new(design);
            let mut out = Output::default();
            out.diagnostics.extend(ctx.scopes.diagnostics(design));
            out.diagnostics.extend(super::reserved::ReservedName::diagnostics(design));
            ctx.resolve_imports(&mut out);
            ctx.links = BehaviorBinding::new(&ctx).bind(&mut out);
            ctx.impls = ctx.collect_impls();
            Names::resolve_all(&ctx, &mut out);
            out.links = ctx.links;
            out
        };
        for (path, index, res) in out.segments {
            design.set_segment_resolution(path, index, res);
        }
        for (pat, res) in out.patterns {
            design.set_pattern_resolution(pat, res);
        }
        for (behavior, module) in out.links {
            design.bind_behavior(behavior, module);
        }
        for (file, diagnostic) in out.diagnostics {
            design.push_diagnostic(file, diagnostic);
        }
        AliasCycles::new(design).report();
        let classified = Classifier::new(design).run();
        for (port, kind) in classified.port_kinds {
            design.set_port_kind(port, kind);
        }
        for (decl, bundle) in classified.bundles {
            design.set_bundle(decl, bundle);
        }
        for facts in classified.structs {
            design.set_struct(facts.expression, facts.class, &facts.fields);
        }
        for (pat, index, res) in classified.pattern_fields {
            design.set_pattern_field(pat, index, res);
        }
        for facts in classified.calls {
            design.set_call(facts.expression, facts.class, &facts.arguments, &facts.params);
        }
        for (path, index, res) in classified.segments {
            design.set_segment_resolution(path, index, res);
        }
        for (module, expr) in classified.instances {
            design.push_instance(module, expr);
        }
        for (alias, names) in classified.alias_bindings {
            design.set_alias_bindings(alias, &names);
        }
        for (file, diagnostic) in classified.diagnostics {
            design.push_diagnostic(file, diagnostic);
        }
        LeafResolution::new(design).run();
        // once, after the last step that adds expressions: the leaves and the constants written as a lone name bring some
        design.fill_parents();
        // A fresh context over the resolved design: stage 7 asks it which traits are in scope.
        let members = {
            let ctx = ResolveContext::new(design);
            MemberResolution::new(design, &|from, tr| ctx.trait_in_scope(from, tr)).resolve()
        };
        for (expr, res) in members.resolution {
            design.set_member(expr, res);
        }
        for (file, diagnostic) in members.diagnostics {
            design.push_diagnostic(file, diagnostic);
        }
        for (file, diagnostic) in DeclarationShapeCheck::new(design).run() {
            design.push_diagnostic(file, diagnostic);
        }
        design.sort_diagnostics();
        design.index = super::super::index::IndexBuilder::new(design).build();
        design.forget_implementations();
    }
}
