//! Stage 4: each behavior block is bound to the module it names. The target
//! must be a module of the same file (`E0401`), not `extern` (`E0402`), and
//! the block's generic names must be the module's (`E0403`).

use std::collections::BTreeMap;

use super::super::body::{GenericArgumentNode, GenericArgumentsNode, BodyTypeKind};
use super::super::declaration::{BehaviorData, DeclarationKind};
use super::super::ids::DeclarationId;
use super::super::resolution::PomResolution;
use super::imports::{Prefer, WalkError};
use super::suggestion::Suggestion;
use super::{ResolveContext, Output};
use crate::msl::{Diagnostic, Span};

/// Binds the behavior blocks of one design to the modules they name.
pub(super) struct BehaviorBinding<'context, 'design> {
    context: &'context ResolveContext<'design>,
}

impl<'context, 'design> BehaviorBinding<'context, 'design> {
    /// The binding over `context`.
    pub(super) fn new(context: &'context ResolveContext<'design>) -> Self {
        BehaviorBinding { context }
    }

    /// The module each behavior block belongs to, by block. Records the
    /// resolution of every target path and reports the binding errors.
    pub(super) fn bind(&self, out: &mut Output) -> BTreeMap<DeclarationId, DeclarationId> {
        let design = self.context.design;
        let mut links = BTreeMap::new();
        for i in 0..design.declaration_count() {
            let id = DeclarationId(i as u32);
            let data = design.declaration_data(id);
            let DeclarationKind::Behavior(block) = &data.kind else { continue };
            let Some(ns) = self.context.parent_namespace(id) else { continue };
            let node = design.path_node(block.target);
            let walked = self.context.walk_in(&node.segments, ns, Prefer::Types, &mut Vec::new());
            for (index, res) in walked.resolution.iter().enumerate() {
                out.segments.push((block.target, index, *res));
            }
            let mut report = |diagnostic: Diagnostic| out.diagnostics.push((data.file, diagnostic));
            let target = match (walked.error, walked.resolution.last()) {
                (Some(WalkError::Missing { .. }), _) => None,
                (error, Some(PomResolution::Declaration(d))) => {
                    if let Some(private @ WalkError::Private { .. }) = error {
                        report(private.diagnostic(self.context.design, &node.segments, node.span));
                    }
                    Some(*d)
                }
                _ => None,
            };
            let text = node.segments.iter().map(|s| s.name.text.as_str()).collect::<Vec<_>>().join("::");
            let Some(target) = target else {
                let message = format!("cannot find a module `{text}` for this behavior block");
                let diagnostic = Diagnostic::new("E0401", message, node.span, "no such module");
                let modules = self.context.modules_of(ns);
                report(match (node.segments.as_slice(), Suggestion::near(&text, &modules)) {
                    ([_], Some(near)) => diagnostic.with_help(format!("did you mean `{near}`?")),
                    _ => diagnostic,
                });
                continue;
            };
            let DeclarationKind::Module(module) = &design.declaration_data(target).kind else {
                let message = format!("`{text}` is not a module");
                report(Diagnostic::new("E0401", message, node.span, "not a module"));
                continue;
            };
            if design.declaration_data(target).file != data.file {
                let message = format!("`{text}` is declared in another file: a module and its behavior blocks share one file (§3.4.3)");
                report(Diagnostic::new("E0401", message, node.span, "module in another file"));
                continue;
            }
            if module.abi.is_some() {
                let message = format!("`{text}` is an `extern` module and takes no behavior block");
                report(Diagnostic::new("E0402", message, node.span, "extern module"));
            }
            if !self.names_match(block, target) {
                let head = Span::new(data.span.start, node.span.end);
                let block_names = block.names.iter().map(|n| n.text.as_str()).collect::<Vec<_>>().join(", ");
                let module_names = self.generic_names(target).join(", ");
                let message = format!("the generic names of this block (`<{block_names}>`) are not those of module `{text}` (`<{module_names}>`)");
                report(Diagnostic::new("E0403", message, head, "generic names differ"));
            }
            links.insert(id, target);
        }
        links
    }

    /// Are the block's names, and the generic arguments of its target, exactly
    /// the generic parameters of `module`, in order?
    pub(super) fn names_match(&self, block: &BehaviorData, module: DeclarationId) -> bool {
        let design = self.context.design;
        let generics = self.generic_names(module);
        let names: Vec<&str> = block.names.iter().map(|n| n.text.as_str()).collect();
        if names != generics {
            return false;
        }
        let args = design.path_node(block.target).segments.last().and_then(|s| s.arguments.as_ref());
        let written: Option<Vec<&str>> = match args {
            None => Some(Vec::new()),
            Some(GenericArgumentsNode::Angle { arguments: args, .. }) => args
                .iter()
                .map(|a| match a {
                    GenericArgumentNode::Type(t) => match &design.type_node(*t).kind {
                        BodyTypeKind::Path(p) => match design.path_node(*p).segments.as_slice() {
                            [one] if one.arguments.is_none() => Some(one.name.text.as_str()),
                            _ => None,
                        },
                        _ => None,
                    },
                    GenericArgumentNode::Const(_) => None,
                })
                .collect(),
            Some(GenericArgumentsNode::Parenthesized { .. }) => None,
        };
        written.is_some_and(|w| w == generics)
    }

    /// The names of the generic parameters of `module`, in the order they are written.
    fn generic_names(&self, module: DeclarationId) -> Vec<&str> {
        let design = self.context.design;
        design
            .declaration_data(module)
            .children
            .iter()
            .map(|c| design.declaration_data(*c))
            .filter(|d| matches!(d.kind, DeclarationKind::GenericParam(_)))
            .filter_map(|d| d.name.as_ref().map(|n| n.text.as_str()))
            .collect()
    }
}
