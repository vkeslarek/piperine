//! The position table as data (Part I §3, Appendix B.2.1, P4): the rows of T1, one `PositionRow` each, written as the spec
//! writes them. A row says what its position admits (the latest stage), whether `emit` and a placement may stand there, and
//! which code reports an expression that exceeds it. The table is data only: one judge (`judge.rs`) reads them,
//! and a guard (`stages::the_position_table_is_the_spec_table`) holds it to the spec's
//! table, cell by cell. The `E0231` of row 11 is not the judge's: the run and the elaborator report it (§5.1.11), the judge
//! reports the row's first code.

use super::Stage;
use crate::pom::LanguageItem;

/// What a position admits: the latest stage an expression there may have (the "Admits" column).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admits {
    /// An expression of this stage or an earlier one.
    Stage(Stage),
    /// A reference to a carrier or a node, by identity only; its value is never read.
    Reference,
    /// What the call site admits (a body of a `fn`, a method or a closure): every stage, `linearized` included where the call
    /// site admits it.
    CallSite,
    /// The stage `S` the `#[stage(S)]` of the parameter writes: the row of the arguments of staged parameters, whose clauses
    /// ([`PositionRow::staged`]) each admit one stage. No site stands at it.
    Declared,
}

/// Whether `emit` may stand in a position (the "Emits" column).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Emits {
    /// It may not.
    No,
    /// The question does not arise.
    NotApplicable,
    /// It may.
    Allowed,
    /// It may, as a trace: never on `sim` or `checks` (`E0603`).
    Trace,
    /// It may when the call site may.
    AsCallSite,
}

/// Whether an instance may be placed in a position (the "Places" column).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstancePlacement {
    /// It may not, and no code of its own says so.
    No,
    /// It may not, and this code says so, with the note the table adds after the code (empty when it adds none).
    Refused(&'static str, &'static str),
    /// It may.
    Allowed,
    /// The question does not arise.
    NotApplicable,
}

/// One row of T1: a position and what it admits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionRow {
    /// The row's number in B.2.1, from 1.
    pub number: u8,
    /// The position, in the words of the table.
    pub position: &'static str,
    /// Whether a param read here is structural (the † of the table, §8.1.2).
    pub structural: bool,
    /// The latest stage an expression here may have.
    pub admits: Admits,
    /// Whether `emit` may stand here.
    pub emits: Emits,
    /// Whether an instance may be placed here.
    pub places: InstancePlacement,
    /// The codes the "Code when exceeded" cell names, in the order it writes them; the first is the row's own.
    pub codes: &'static [&'static str],
    /// The code of the cell for an excess of stage `analysis` exactly, when the cell names one apart from the row's own.
    pub analysis_code: Option<&'static str>,
    /// Whether the judge reports the stage of what stands here: false where elaboration alone knows it, per placement and per
    /// iteration.
    pub judged: bool,
    /// Whether what reads the position calls the function values that stand there: a function that emits is then an `emit` of
    /// the position, as it is where a call names it.
    pub calls_content: bool,
}

impl PositionRow {
    /// The row numbered `number` in B.2.1. The numbers are the table's own, written where a position is lowered; one
    /// outside the table is a bug of the caller, never of a model.
    pub fn numbered(number: u8) -> &'static PositionRow {
        let rows: &'static [PositionRow] = &POSITIONS;
        &rows[rows.partition_point(|row| row.number < number)]
    }

    /// The clause of row 5 for an argument of a parameter of `item` declared `#[stage(stage)]`: the code is the one the item's
    /// section gives, `E0188` when it gives none. `None` for a stage another row holds (the `t` of `at`, row 14).
    pub(in crate::types) fn staged(item: Option<LanguageItem>, stage: Stage) -> Option<&'static PositionRow> {
        match (item, stage) {
            (_, Stage::Const) => Some(&Self::STAGED_CONST),
            (Some(LanguageItem::Cross), Stage::Param) => Some(&Self::STAGED_CROSS),
            (Some(LanguageItem::Convolve), Stage::Analysis) => Some(&Self::STAGED_CONVOLVE),
            _ => None,
        }
    }

    /// The clause of row 5 for a `const` parameter whose item gives no code of its own.
    const STAGED_CONST: PositionRow = PositionRow::clause(Stage::Const, true, InstancePlacement::Refused("E0352", ""), &["E0188"]);
    /// The clause of row 5 for the `ttol` and `etol` of `cross`.
    const STAGED_CROSS: PositionRow = PositionRow::clause(Stage::Param, false, InstancePlacement::No, &["E0444", "E0510"]);
    /// The clause of row 5 for the kernel inputs of `convolve`.
    const STAGED_CONVOLVE: PositionRow = PositionRow::clause(Stage::Analysis, false, InstancePlacement::No, &["E0458"]);
    /// The clause of row 5 for the stream name of `emit`, which elaboration judges: no site of the judge stands at it.
    pub(crate) const STREAM_NAME: PositionRow = PositionRow::clause(Stage::Const, false, InstancePlacement::No, &["E0602", "E0607"]);

    /// One clause of row 5: what a parameter of `stage` admits.
    const fn clause(stage: Stage, structural: bool, places: InstancePlacement, codes: &'static [&'static str]) -> PositionRow {
        PositionRow { number: 5, position: "argument of a parameter declared `#[stage(S)]`", structural, admits: Admits::Stage(stage), emits: Emits::No, places, codes, analysis_code: None, judged: true, calls_content: true }
    }

    /// The code that reports an expression exceeding the row; `None` for a row that admits every stage and so reports none (the
    /// `analog` block, a body `let`, the body of a `fn`).
    pub fn code(&self) -> Option<&'static str> {
        self.codes.first().copied()
    }

    /// The "Admits" cell as the table writes it.
    pub fn admits_cell(&self) -> String {
        match self.admits {
            Admits::Stage(stage) => format!("`{}`", stage.spelling()),
            Admits::Reference => "a reference (identity only)".to_string(),
            Admits::CallSite => "what the call site admits".to_string(),
            Admits::Declared => "`S`".to_string(),
        }
    }

    /// The "Emits" cell as the table writes it.
    pub fn emits_cell(&self) -> &'static str {
        match self.emits {
            Emits::No => "no",
            Emits::NotApplicable => "n/a",
            Emits::Allowed => "yes",
            Emits::Trace => "yes, a trace: never `sim`, `checks` (`E0603`)",
            Emits::AsCallSite => "if the call site does",
        }
    }

    /// The "Places" cell as the table writes it.
    pub fn places_cell(&self) -> String {
        match self.places {
            InstancePlacement::No => "no".to_string(),
            InstancePlacement::Refused(code, note) if note.is_empty() => format!("no (`{code}`)"),
            InstancePlacement::Refused(code, note) => format!("no (`{code}`, {note})"),
            InstancePlacement::Allowed => "yes".to_string(),
            InstancePlacement::NotApplicable => "n/a".to_string(),
        }
    }

    /// The "Position" cell as the table writes it, the † included.
    pub fn position_cell(&self) -> String {
        if self.structural { format!("{} †", self.position) } else { self.position.to_string() }
    }
}

/// The rows of T1, in the order of B.2.1. Rows 17 and 19 are retired (row 5 holds them) and their numbers are not reused.
pub const POSITIONS: [PositionRow; 22] = [
    PositionRow {
        number: 1,
        position: "initializer of a `const`; array length; bound of a range index; const generic argument; discriminant; `where` of a `fn`",
        structural: true,
        admits: Admits::Stage(Stage::Const),
        emits: Emits::No,
        places: InstancePlacement::Refused("E0352", ""),
        codes: &["E0188", "E0127"],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 2,
        position: "integer or float width",
        structural: true,
        admits: Admits::Stage(Stage::Const),
        emits: Emits::No,
        places: InstancePlacement::No,
        codes: &["E0103"],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 3,
        position: "range or condition of a `for`/`if` at the statement level of a module body or of a `digital` block (generation)",
        structural: true,
        admits: Admits::Stage(Stage::Const),
        emits: Emits::No,
        places: InstancePlacement::No,
        codes: &["E0340"],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 4,
        position: "the template at the head of a placement; a condition, index or call that chooses structure: a connection, the target of a contribution or a definition, an event head",
        structural: true,
        admits: Admits::Stage(Stage::Const),
        emits: Emits::No,
        places: InstancePlacement::No,
        codes: &["E0362", "E0188", "E0133"],
        analysis_code: None,
        judged: false,
        calls_content: false,
    },
    PositionRow {
        number: 5,
        position: "argument of a parameter declared `#[stage(S)]` (a param read there is structural where `S` is `const`, in a stream name not)",
        structural: false,
        admits: Admits::Declared,
        emits: Emits::No,
        places: InstancePlacement::Refused("E0352", "where the code is `E0188`"),
        codes: &["E0188", "E0602", "E0607", "E0444", "E0510", "E0458"],
        analysis_code: None,
        judged: true,
        calls_content: true,
    },
    PositionRow {
        number: 6,
        position: "argument of `include_str`",
        structural: false,
        admits: Admits::Stage(Stage::Const),
        emits: Emits::No,
        places: InstancePlacement::No,
        codes: &["E0611"],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 7,
        position: "default of a param",
        structural: true,
        admits: Admits::Stage(Stage::Const),
        emits: Emits::No,
        places: InstancePlacement::Refused("E0352", ""),
        codes: &["E0321", "E0323"],
        analysis_code: Some("E0323"),
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 8,
        position: "bound param value (a placement's block, an alias's block, a template)",
        structural: false,
        admits: Admits::Stage(Stage::Param),
        emits: Emits::No,
        places: InstancePlacement::Refused("E0352", ""),
        codes: &["E0321", "E0323"],
        analysis_code: Some("E0323"),
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 9,
        position: "`where` of a param (this param and earlier ones); `where` of a module (const generics and params)",
        structural: false,
        admits: Admits::Stage(Stage::Param),
        emits: Emits::No,
        places: InstancePlacement::No,
        codes: &["E0318", "E0304", "E0802"],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 10,
        position: "initial value `= expr` of a signal, a port, a bundle field, a node",
        structural: false,
        admits: Admits::Stage(Stage::Param),
        emits: Emits::No,
        places: InstancePlacement::No,
        codes: &["E0210", "E0323"],
        analysis_code: Some("E0323"),
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 11,
        position: "`where` of a signal (the committed value, and what a param `where` reads)",
        structural: false,
        admits: Admits::Stage(Stage::Param),
        emits: Emits::No,
        places: InstancePlacement::No,
        codes: &["E0318", "E0231"],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 12,
        position: "definition, anonymous definition, the delay of its `after`",
        structural: false,
        admits: Admits::Stage(Stage::Discrete),
        emits: Emits::No,
        places: InstancePlacement::Allowed,
        codes: &["E0336"],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 13,
        position: "argument of an `in` port",
        structural: false,
        admits: Admits::Stage(Stage::Discrete),
        emits: Emits::No,
        places: InstancePlacement::Allowed,
        codes: &["E0316"],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 14,
        position: "argument of `at`",
        structural: false,
        admits: Admits::Stage(Stage::Discrete),
        emits: Emits::No,
        places: InstancePlacement::Allowed,
        codes: &["E0442"],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 15,
        position: "`td` of `delay` when `max` is left out; `max` of `delay` (whether it is given: †, §8.1.2)",
        structural: false,
        admits: Admits::Stage(Stage::Analysis),
        emits: Emits::No,
        places: InstancePlacement::Allowed,
        codes: &["E0452"],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 16,
        position: "selector of a contribution to a branch that has a potential contribution (§11 rule 3)",
        structural: false,
        admits: Admits::Stage(Stage::Solve),
        emits: Emits::No,
        places: InstancePlacement::NotApplicable,
        codes: &["E0414", "E0415", "E0418"],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 18,
        position: "trip count of a loop whose body places or contributes",
        structural: true,
        admits: Admits::Stage(Stage::Const),
        emits: Emits::No,
        places: InstancePlacement::NotApplicable,
        codes: &["E0416"],
        analysis_code: None,
        judged: false,
        calls_content: false,
    },
    PositionRow {
        number: 20,
        position: "body `let`; operand of a module with a result; result expression; event head of `on`; the operands of the core modules; the arguments of a function over a carrier (`ddt`, `delay`, `last_accepted`, `convolve`) other than the carrier and other than those rows 5 and 15 name (`td` when `max` is given)",
        structural: false,
        admits: Admits::Stage(Stage::Linearized),
        emits: Emits::No,
        places: InstancePlacement::Allowed,
        codes: &[],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 21,
        position: "connection of a carrier or node port",
        structural: false,
        admits: Admits::Reference,
        emits: Emits::No,
        places: InstancePlacement::No,
        codes: &["E0133", "E0314", "E0315"],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 22,
        position: "reaction body: guard, statements, the value and the `after` of a commit, the field values of an `emit`",
        structural: false,
        admits: Admits::Stage(Stage::Continuous),
        emits: Emits::Allowed,
        places: InstancePlacement::Refused("E0350", "an event source included"),
        codes: &["E0450"],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 23,
        position: "`analog` block: statements, the right side of `+>`, the field values of an `emit`",
        structural: false,
        admits: Admits::Stage(Stage::Linearized),
        emits: Emits::Trace,
        places: InstancePlacement::Allowed,
        codes: &[],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
    PositionRow {
        number: 24,
        position: "body of a `fn`, a method, a closure",
        structural: false,
        admits: Admits::CallSite,
        emits: Emits::AsCallSite,
        places: InstancePlacement::Refused("E0350", ""),
        codes: &[],
        analysis_code: None,
        judged: true,
        calls_content: false,
    },
];
