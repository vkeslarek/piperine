//! Visibility of a member at its use (part I §3.4.13): a field of a struct, and a function or constant of an inherent `impl`,
//! is visible in the namespace that declares the struct or the `impl` and in every namespace nested in it, and elsewhere
//! only when written `pub`. The one rule every use of a member asks: a field read, written in a struct expression or named
//! in a struct pattern, a method called, an associated function or constant named by a path. The variants of an enum and the
//! items of a trait, and the items of a trait `impl`, are as visible as the enum or the trait, so they are never private.

use crate::msl::Span;
use crate::pom::{DeclarationId, DeclarationKind, Design, FileId};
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
        Some(format!("the field {} is private: without `pub` it is visible only in the namespace that declares it (§3.4.13)", self.describe(member)))
    }

    /// How a message names `member`: its name, or for a positional field its position and the struct that holds it.
    fn describe(&self, member: DeclarationId) -> String {
        let data = self.design.declaration_data(member);
        if let Some(name) = &data.name {
            return format!("`{}`", name.text);
        }
        let owner = data.parent.map(|parent| self.design.declaration_data(parent));
        let position = owner.map_or(0, |owner| owner.children.iter().take_while(|child| **child != member).filter(|child| matches!(self.design.declaration_data(**child).kind, DeclarationKind::Field(_))).count());
        let holder = owner.and_then(|owner| owner.name.as_ref()).map_or("a tuple struct", |name| name.text.as_str());
        format!("`{position}` of `{holder}`")
    }

    /// `E0161` at `span` of `file` when `member` is private to the declaration `user` that uses it (§3.4.13). Whether it was visible.
    pub(in crate::types) fn require(checker: &mut Checker<'d>, member: DeclarationId, user: DeclarationId, file: FileId, span: Span) -> bool {
        let Some(message) = MemberVisibility::of(checker.state.design).message_when_private(member, user) else { return true };
        checker.coded(file, "E0161", span, message, "private member");
        false
    }
}
