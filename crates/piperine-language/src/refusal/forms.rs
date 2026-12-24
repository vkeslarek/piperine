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
    /// a call of `{}` in a closure that is called through its value: the limiter of a `limit`, the kernel of a `convolve`
    SiteCallInFunctionValue,
    /// a call of `{}` in a loop whose trip count is not known at elaboration
    SiteCallInUncountedLoop,
    /// a `let` that holds a call of `{}`, is read in such a loop and may not be evaluated ahead of it
    SiteLetReadInUncountedLoop,
    /// a commit at a run-time index that chooses among `{}` elements of a value
    CommitAmongManyElements,
}

impl ValueForm {
    /// Every form of the family, in declaration order.
    pub const ALL: &[ValueForm] = &[
        ValueForm::CallOfFunctionWithNoBodyExtern,
        ValueForm::CallOfGenericExternFunction,
        ValueForm::ExternFunction,
        ValueForm::ExternModule,
        ValueForm::SiteCallInFunctionValue,
        ValueForm::SiteCallInUncountedLoop,
        ValueForm::SiteLetReadInUncountedLoop,
        ValueForm::CommitAmongManyElements,
    ];

    /// The rows of the family, one per form in declaration order.
    const ROWS: &[RefusalRow] = &[
        RefusalRow { form: RefusedForm::Value(ValueForm::CallOfFunctionWithNoBodyExtern), text: "a call of a function with no body (an `extern` function) that must be inlined", owner: RefusalOwner::Feature("foreign-models") },
        RefusalRow { form: RefusedForm::Value(ValueForm::CallOfGenericExternFunction), text: "a call of the generic `extern` function `{}`", owner: RefusalOwner::Feature("foreign-models") },
        RefusalRow { form: RefusedForm::Value(ValueForm::ExternFunction), text: "`extern` function", owner: RefusalOwner::Feature("foreign-models") },
        RefusalRow { form: RefusedForm::Value(ValueForm::ExternModule), text: "`extern {} module`", owner: RefusalOwner::Feature("foreign-models") },
        RefusalRow { form: RefusedForm::Value(ValueForm::SiteCallInFunctionValue), text: "a call of `{}` in a closure that is called through its value", owner: RefusalOwner::Gap("L122") },
        RefusalRow { form: RefusedForm::Value(ValueForm::SiteCallInUncountedLoop), text: "a call of `{}` in a loop whose trip count is not known at elaboration", owner: RefusalOwner::Gap("L123") },
        RefusalRow { form: RefusedForm::Value(ValueForm::SiteLetReadInUncountedLoop), text: "a `let` that holds a call of `{}`, whose value can fault or writes a record, read in a loop whose trip count is not known at elaboration", owner: RefusalOwner::Gap("L123") },
        RefusalRow { form: RefusedForm::Value(ValueForm::CommitAmongManyElements), text: "a commit at a run-time index that chooses among {} elements of a value", owner: RefusalOwner::Gap("L121") },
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
