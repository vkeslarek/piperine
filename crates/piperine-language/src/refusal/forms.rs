//! The refusal table: every form the front end refuses by name, grouped by family, with the words a user reads and who
//! owns closing it. Generated once from the sites that refused in free text; a new form is one variant, one row (in the same order) of
//! `ROWS` and one entry of `ALL`.

use super::{RefusalOwner, RefusalRow, RefusedForm};

/// The value forms the front end refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueForm {
    /// a call of a function with no body (an `extern` function) that must be inlined
    CallOfFunctionWithNoBodyExtern,
    /// a call of the generic `extern` function `{}`
    CallOfGenericExternFunction,
    /// `extern` function
    ExternFunction,
    /// an `extern` module whose ABI string does not run: `extern "osdi" module` (owner `foreign-models`, GAPS L33), and an
    /// `extern "intrinsic"` module of `std` that is no core module
    ExternModule,
    /// a node a function may be left without (`H?`, a parameter of it), read in its body
    OptionalNodeHeldByFunction,
    /// a reference bound to a value whose carriers are not known where it is bound
    ReferenceOfUnknownCarriers,
}

impl ValueForm {
    /// Every form of the family, in declaration order.
    pub const ALL: &[ValueForm] = &[
        ValueForm::CallOfFunctionWithNoBodyExtern,
        ValueForm::CallOfGenericExternFunction,
        ValueForm::ExternFunction,
        ValueForm::ExternModule,
        ValueForm::OptionalNodeHeldByFunction,
        ValueForm::ReferenceOfUnknownCarriers,
    ];

    /// The rows of the family, one per form in declaration order.
    const ROWS: &[RefusalRow] = &[
        RefusalRow { form: RefusedForm::Value(ValueForm::CallOfFunctionWithNoBodyExtern), text: "a call of a function with no body (an `extern` function) that must be inlined", owner: RefusalOwner::Feature("foreign-models") },
        RefusalRow { form: RefusedForm::Value(ValueForm::CallOfGenericExternFunction), text: "a call of the generic `extern` function `{}`", owner: RefusalOwner::Feature("foreign-models") },
        RefusalRow { form: RefusedForm::Value(ValueForm::ExternFunction), text: "`extern` function", owner: RefusalOwner::Feature("foreign-models") },
        RefusalRow { form: RefusedForm::Value(ValueForm::ExternModule), text: "`extern {} module`", owner: RefusalOwner::Feature("foreign-models") },
        RefusalRow { form: RefusedForm::Value(ValueForm::OptionalNodeHeldByFunction), text: "a node a function may be left without (`H?`, a parameter of it), read in its body", owner: RefusalOwner::Gap("L119") },
        RefusalRow { form: RefusedForm::Value(ValueForm::ReferenceOfUnknownCarriers), text: "a reference bound to a value whose carriers are not known where it is bound", owner: RefusalOwner::Task("T279") },
    ];

    /// The row of the form: its words and its owner.
    pub fn row(self) -> &'static RefusalRow {
        &Self::ROWS[self as usize]
    }
}

impl From<ValueForm> for RefusedForm {
    fn from(form: ValueForm) -> RefusedForm {
        RefusedForm::Value(form)
    }
}
