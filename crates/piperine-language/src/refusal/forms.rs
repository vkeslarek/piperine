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

/// The analog forms the front end refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalogForm {
    /// a parent's read of an `analog` `let` in code that stands alone, whose computation binds a local
    AnalogLetBindingLocalReadAlone,
    /// a parent's read of an `analog` `let` whose value places a module, a noise source or an `ac_stim`
    AnalogLetPlacingModuleOrSource,
    /// a parent's read of an `analog` `let` whose value reads a branch flow or `inflow()`
    AnalogLetReadingBranchFlow,
    /// a function or a closure that holds `emit`, `ac_stim`, `bound_step` or a function over a carrier used as a value
    SiteFunctionUsedAsValue,
    /// a trace that reads the flow of a branch that a later trace's statement adds to
    FlowContributionMovesAheadOfEffect,
    /// a `ddx` in a closure held as a value that reads a local of the code around it
    DdxInClosureValueThatCapturesLocal,
    /// a `ddx` that reads a signal where the value contributed to the signal is not known
    DdxThroughSignalOutOfReach,
}

impl AnalogForm {
    /// Every form of the family, in declaration order.
    pub const ALL: &[AnalogForm] = &[
        AnalogForm::AnalogLetBindingLocalReadAlone,
        AnalogForm::AnalogLetPlacingModuleOrSource,
        AnalogForm::AnalogLetReadingBranchFlow,
        AnalogForm::SiteFunctionUsedAsValue,
        AnalogForm::FlowContributionMovesAheadOfEffect,
        AnalogForm::DdxInClosureValueThatCapturesLocal,
        AnalogForm::DdxThroughSignalOutOfReach,
    ];

    /// The rows of the family, one per form in declaration order.
    const ROWS: &[RefusalRow] = &[
        RefusalRow { form: RefusedForm::Analog(AnalogForm::AnalogLetBindingLocalReadAlone), text: "a parent's read of the `analog` `let` `{}` in code that stands alone, whose computation binds a local that code has nowhere to hold", owner: RefusalOwner::Gap("L116") },
        RefusalRow { form: RefusedForm::Analog(AnalogForm::AnalogLetPlacingModuleOrSource), text: "a parent's read of the `analog` `let` `{}`, whose value places a module, a noise source or an `ac_stim`, which the reader would place a second time", owner: RefusalOwner::Gap("L116") },
        RefusalRow { form: RefusedForm::Analog(AnalogForm::AnalogLetReadingBranchFlow), text: "a parent's read of the `analog` `let` `{}`, whose value reads a branch flow or `inflow()`, which in the reader is the flow of the reader's own branch", owner: RefusalOwner::Gap("L116") },
        RefusalRow { form: RefusedForm::Analog(AnalogForm::SiteFunctionUsedAsValue), text: "a function or a closure that holds `emit`, `ac_stim`, `bound_step` or a function over a carrier used as a value other than in a call of it or as the argument of a function", owner: RefusalOwner::Gap("L113") },
        RefusalRow { form: RefusedForm::Analog(AnalogForm::FlowContributionMovesAheadOfEffect), text: "a trace that reads the flow of a branch without a potential contribution, before a later trace whose statement adds to it", owner: RefusalOwner::Gap("L107") },
        RefusalRow { form: RefusedForm::Analog(AnalogForm::DdxInClosureValueThatCapturesLocal), text: "a `ddx` in a closure held as a value that reads a local of the code around it", owner: RefusalOwner::Gap("L117") },
        RefusalRow { form: RefusedForm::Analog(AnalogForm::DdxThroughSignalOutOfReach), text: "a `ddx` that reads a signal where the value contributed to the signal is not known", owner: RefusalOwner::Gap("L118") },
    ];

    /// The row of the form: its words and its owner.
    pub fn row(self) -> &'static RefusalRow {
        &Self::ROWS[self as usize]
    }
}

impl From<AnalogForm> for RefusedForm {
    fn from(form: AnalogForm) -> RefusedForm {
        RefusedForm::Analog(form)
    }
}

/// The structure forms the front end refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureForm {
    /// a parent's read of an `analog` `let` of a child placed through a callable param
    AnalogLetThroughTemplate,
}

impl StructureForm {
    /// Every form of the family, in declaration order.
    pub const ALL: &[StructureForm] = &[
        StructureForm::AnalogLetThroughTemplate,
    ];

    /// The rows of the family, one per form in declaration order.
    const ROWS: &[RefusalRow] = &[
        RefusalRow { form: RefusedForm::Structure(StructureForm::AnalogLetThroughTemplate), text: "a parent's read of an `analog` `let` of a child placed through a callable param", owner: RefusalOwner::Gap("L116") },
    ];

    /// The row of the form: its words and its owner.
    pub fn row(self) -> &'static RefusalRow {
        &Self::ROWS[self as usize]
    }
}

impl From<StructureForm> for RefusedForm {
    fn from(form: StructureForm) -> RefusedForm {
        RefusedForm::Structure(form)
    }
}
