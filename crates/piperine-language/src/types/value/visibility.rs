//! Visibility of a member at its use (part I §3.4.13): a field of a struct, and a function or constant of an inherent `impl`,
//! is visible in the namespace that declares the struct or the `impl` and in every namespace nested in it, and elsewhere
//! only when written `pub`. The one rule every use of a member asks: a field read, written in a struct expression or named
//! in a struct pattern, a method called, an associated function or constant named by a path. The variants of an enum and the
//! items of a trait, and the items of a trait `impl`, are as visible as the enum or the trait, so they are never private.

use crate::msl::Span;
use crate::pom::{BodyTypeKind, DeclarationData, DeclarationId, DeclarationKind, Design, FileId, FnParamData};
use crate::types::check::Checker;


/// The visibility rule of §3.4.13, asked of a design.
pub(in crate::types) struct MemberVisibility<'d> {
    /// The design whose declarations are asked.
    design: &'d Design,
}

impl<'d> MemberVisibility<'d> {
    /// The rule over `design`.
    pub(in crate::types) fn of(design: &'d Design) -> MemberVisibility<'d> {
        MemberVisibility { design }
    }

    /// The declaration that bounds the visibility of `member` when it is not `pub`: the namespace declaring its struct or its inherent
    /// `impl`, `Some(None)` for the root of the crate. `None` for a member the rule does not restrict (a variant field, an item of a
    /// trait or of a trait `impl`).
    fn declaring_namespace(&self, member: DeclarationId) -> Option<Option<DeclarationId>> {
        let owner = self.design.declaration_data(member).parent?;
        let restricted = match (&self.design.declaration_data(member).kind, &self.design.declaration_data(owner).kind) {
            (DeclarationKind::Field(_), DeclarationKind::Struct(_)) => true,
            (DeclarationKind::Fn(_) | DeclarationKind::Const(_), DeclarationKind::Impl(data)) => data.trait_.is_none(),
            _ => false,
        };
        if !restricted {
            return None;
        }
        Some(std::iter::successors(Some(owner), |at| self.design.declaration_data(*at).parent).find(|at| matches!(self.design.declaration_data(*at).kind, DeclarationKind::Namespace(_))))
    }

    /// Whether the declaration `user` is inside `namespace`, or inside the crate of `member` when that is the root.
    fn is_inside(&self, user: DeclarationId, namespace: Option<DeclarationId>, member: DeclarationId) -> bool {
        match namespace {
            Some(namespace) => self.design.is_declared_within(user, namespace),
            None => self.design.file_data(self.design.declaration_data(user).file).crate_id == self.design.file_data(self.design.declaration_data(member).file).crate_id,
        }
    }

    /// The sentence that says `member` is private to the use written in the declaration `user`, or `None` when it is visible there.
    pub(in crate::types) fn message_when_private(&self, member: DeclarationId, user: DeclarationId) -> Option<String> {
        let data = self.design.declaration_data(member);
        if data.public {
            return None;
        }
        let namespace = self.declaring_namespace(member)?;
        if self.is_inside(user, namespace, member) {
            return None;
        }
        Some(format!("the {} is private: without `pub` it is visible only in the namespace that declares it (§3.4.13)", self.describe(member)))
    }

    /// How a message names `member`: its kind and name and the type that owns it (`the method `hidden` of `S``); a positional
    /// field by its position.
    fn describe(&self, member: DeclarationId) -> String {
        let data = self.design.declaration_data(member);
        let owner = data.parent.map(|parent| self.design.declaration_data(parent));
        let holder = owner.map_or_else(|| "its type".to_string(), |owner| self.holder_name(owner));
        let name = match &data.name {
            Some(name) => format!("`{}`", name.text),
            None => format!("`{}`", owner.map_or(0, |owner| owner.children.iter().take_while(|child| **child != member).filter(|child| matches!(self.design.declaration_data(**child).kind, DeclarationKind::Field(_))).count())),
        };
        let kind = match &data.kind {
            DeclarationKind::Field(_) => "field",
            DeclarationKind::Const(_) => "associated constant",
            _ if self.takes_self(member) => "method",
            _ => "associated function",
        };
        format!("{kind} {name} of `{holder}`")
    }

    /// Whether the function `member` has a `self` parameter.
    fn takes_self(&self, member: DeclarationId) -> bool {
        self.design.declaration_data(member).children.iter().any(|child| matches!(self.design.declaration_data(*child).kind, DeclarationKind::FnParam(FnParamData::SelfValue)))
    }

    /// The name of the type that owns a member: a struct's own, or the last segment of the type an `impl` is written for.
    fn holder_name(&self, owner: &DeclarationData) -> String {
        if let Some(name) = &owner.name {
            return name.text.clone();
        }
        let DeclarationKind::Impl(data) = &owner.kind else { return "its type".to_string() };
        match &self.design.type_node(data.self_value_type).kind {
            BodyTypeKind::Path(path) => self.design.path_node(*path).segments.last().map_or_else(|| "its type".to_string(), |segment| segment.name.text.clone()),
            _ => "its type".to_string(),
        }
    }

    /// `E0161` at `span` of `file` when `member` is private to the declaration `user` that uses it (§3.4.13). Whether it was visible.
    pub(in crate::types) fn require(checker: &mut Checker<'d>, member: DeclarationId, user: DeclarationId, file: FileId, span: Span) -> bool {
        let Some(message) = MemberVisibility::of(checker.state.design).message_when_private(member, user) else { return true };
        checker.coded(file, "E0161", span, message, "private member");
        false
    }
}
