//! One program per position of the specification's placement table (Appendix B.2.1) and per form it forbids (Appendix B.3.6).
//!
//! What a program must give is read from the table's own cells, handed in as text: this file holds only how a position is written in a model. A
//! `PlacementHole` is a program with one hole, an `f64` expression; a `Construct` fills it: an expression of each stage, an `emit`, a placement.
//!
//! | Column | Construct | Accepted when | Else |
//! | ------ | --------- | ------------- | ---- |
//! | Admits | an expression of a stage | the stage is at most the one admitted; a param too in a row marked † | the row's code, `E0323` for an `analysis` read where the cell names it |
//! | Emits | a function that emits a trace | the cell begins with `yes` | `E0601` (the text under the table) |
//! | Places | a placement of a module whose result is a constant | the cell is `yes`, or says so of the stage of the parameter | the code of the cell, or the row's own when it gives none |
//!
//! A row that admits "what the call site admits" has sites that call it, each naming the row of its caller. The row of the staged parameters admits
//! "`S`", the stage the parameter is declared with, so each of its sites names its parameter and that stage. A row or a form no program is written
//! for is a fault that names it.

/// The stages of a value, from the earliest to the latest (Part I §3).
pub const STAGES: [&str; 7] = ["const", "param", "analysis", "discrete", "solve", "continuous", "linearized"];

/// A program made from a row of a table, and what the row says of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedProgram {
    /// The row and what stands in it, for a report.
    pub name: String,
    /// The text of the program.
    pub text: String,
    /// The code it is refused with; `None` when it is accepted.
    pub refused: Option<String>,
    /// Whether the code is the one diagnostic of the program: B.3.6 says "once each", B.2.1 gives a code for what stands in a position and leaves open
    /// what else is said of it.
    pub alone: bool,
}

impl GeneratedProgram {
    /// How the program differs from its row when the front end gives the codes `given`, `None` when it does what the row says.
    pub fn difference(&self, given: &[String]) -> Option<String> {
        let held = match &self.refused {
            None => given.is_empty(),
            Some(code) if self.alone => given == [code.clone()],
            Some(code) => given.contains(code),
        };
        (!held).then(|| format!("{}: wanted {}, given {given:?}\n{}", self.name, self.refused.as_deref().unwrap_or("no diagnostic"), self.text))
    }
}

/// One body row of B.2.1, as the specification writes its cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacementRow {
    number: String,
    position: String,
    admits: String,
    emits: String,
    places: String,
    codes: String,
}

impl PlacementRow {
    /// The row of these cells.
    pub fn of_cells(cells: &[String]) -> Result<PlacementRow, String> {
        match cells {
            [number, position, admits, emits, places, codes] => {
                Ok(PlacementRow { number: number.clone(), position: position.clone(), admits: admits.clone(), emits: emits.clone(), places: places.clone(), codes: codes.clone() })
            }
            _ => Err(format!("a row of B.2.1 has six cells: `{}`", cells.join(" | "))),
        }
    }

    /// The parameter `site` is an argument of when the row admits the stage it is declared with, `None` for a row that names its stage.
    fn staged_parameter(&self, site: &PlacementHole) -> Option<StagedParameter> {
        site.given.filter(|_| self.admits == "`S`")
    }

    /// Whether a param read at `site` is structural, and so admitted: every site of a row marked †, and the argument of a `#[stage(const)]` parameter
    /// that is no stream.
    fn is_structural(&self, site: &PlacementHole) -> bool {
        self.position.contains('†') || self.staged_parameter(site).is_some_and(|parameter| parameter.stage == "const" && !parameter.stream)
    }

    /// The place of the latest stage the row admits at `site` in `STAGES`.
    fn latest_stage(&self, site: &PlacementHole) -> Result<usize, String> {
        let admitted = self.staged_parameter(site).map_or_else(|| self.admits.clone(), |parameter| format!("`{}`", parameter.stage));
        STAGES.iter().position(|stage| admitted == format!("`{stage}`")).ok_or_else(|| format!("row {}: `{admitted}` names no stage", self.number))
    }

    /// The first code written in `text` between backticks.
    fn first_code(text: &str) -> Option<String> {
        text.split('`').skip(1).step_by(2).find(|word| PlacementRow::is_code(word)).map(str::to_string)
    }

    /// Whether `word` is an error code, `E` and four digits.
    fn is_code(word: &str) -> bool {
        word.len() == 5 && word.starts_with('E') && word[1..].bytes().all(|byte| byte.is_ascii_digit())
    }
}

/// What fills the hole of a site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Construct {
    /// An expression of the stage at this place of `STAGES`.
    Stage(usize),
    /// A call of a function that emits a trace.
    Emission,
    /// A placement of a module whose result is a constant.
    Placement,
}

impl Construct {
    /// What a report calls it.
    fn name(self) -> String {
        match self {
            Construct::Stage(stage) => format!("an expression of stage `{}`", STAGES[stage]),
            Construct::Emission => "an `emit`".to_string(),
            Construct::Placement => "a placement".to_string(),
        }
    }
}

/// Where the text of a site stands in its program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SitePart {
    /// Among the items of the file: no param, carrier or node of a module is in scope.
    Items,
    /// Between the ports and the body of `Top`.
    Header,
    /// In the body of `Top`.
    Body,
    /// In the `digital` block of `Top`.
    Digital,
    /// In the `analog` block of `Top`.
    Analog,
}

/// A parameter declared `#[stage(S)]`, at whose argument a site of the row that admits "`S`" stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StagedParameter {
    /// The parameter and its callee, for a report.
    name: &'static str,
    /// The stage it is declared with.
    stage: &'static str,
    /// Whether it is the stream of a record, where a param read is not structural.
    stream: bool,
}

/// One position of a row, as a program with a hole.
#[derive(Clone, Copy, Debug)]
pub struct PlacementHole {
    /// The number of the row.
    row: &'static str,
    /// The words of the row's "Position" cell the site stands for.
    position: &'static str,
    /// The words of the row's "Code when exceeded" cell that give this position's code; empty for the first code of the cell.
    coded: &'static str,
    /// The row of the caller, for the body of a function; empty for any other row.
    caller: &'static str,
    /// The parameter whose argument the site is, for the row that admits the stage of a parameter; `None` for any other row.
    given: Option<StagedParameter>,
    /// Where the text stands.
    part: SitePart,
    /// The text; `{e}` is the hole.
    text: &'static str,
}

impl PlacementHole {
    /// A site whose code is the first of its row.
    const fn new(row: &'static str, position: &'static str, part: SitePart, text: &'static str) -> PlacementHole {
        PlacementHole { row, position, coded: "", caller: "", given: None, part, text }
    }

    /// A site whose code stands in the words `coded` of its row.
    const fn coded(row: &'static str, position: &'static str, coded: &'static str, part: SitePart, text: &'static str) -> PlacementHole {
        PlacementHole { row, position, coded, caller: "", given: None, part, text }
    }

    /// The body of a function, called at a position of the row `caller`.
    const fn called(position: &'static str, caller: &'static str, part: SitePart, text: &'static str) -> PlacementHole {
        PlacementHole { row: "24", position, coded: "", caller, given: None, part, text }
    }

    /// The argument of the parameter `name`, declared `#[stage(stage)]`.
    const fn staged(name: &'static str, stage: &'static str, part: SitePart, text: &'static str) -> PlacementHole {
        PlacementHole { row: "5", position: "argument of a parameter declared `#[stage(S)]`", coded: "", caller: "", given: Some(StagedParameter { name, stage, stream: false }), part, text }
    }

    /// The stream of the record `name` writes, a `#[stage(const)]` parameter where a param read is not structural.
    const fn stream(name: &'static str, part: SitePart, text: &'static str) -> PlacementHole {
        PlacementHole { row: "5", position: "in a stream name not", coded: "", caller: "", given: Some(StagedParameter { name, stage: "const", stream: true }), part, text }
    }

    /// What a report calls the site.
    fn name(&self) -> &'static str {
        self.given.map_or(self.position, |parameter| parameter.name)
    }

    /// The positions a program is written for. Each row of the table has at least one; row 21, which takes a reference and no expression, has its own.
    const ALL: [PlacementHole; 58] = [
        PlacementHole::new("1", "initializer of a `const`", SitePart::Items, "const K: f64 = {e};"),
        PlacementHole::new("1", "array length", SitePart::Body, "let held = [0.0; ({e}) as usize];"),
        PlacementHole::new("1", "array length", SitePart::Body, "held: [f64; ({e}) as usize] = [1.0];"),
        PlacementHole::new("1", "bound of a range index", SitePart::Body, "let part = TAPS[..({e}) as usize];"),
        PlacementHole::new("1", "const generic argument", SitePart::Body, "let sized = wide::<{ ({e}) as usize }>();"),
        PlacementHole::new("1", "discriminant", SitePart::Items, "#[repr(u8)]\nenum Numbered { A = ({e}) as u8, B }"),
        PlacementHole::new("1", "`where` of a `fn`", SitePart::Items, "fn bounded() -> f64 where ({e}) > 0.5 { 1.0 }"),
        PlacementHole::new("2", "integer or float width", SitePart::Body, "sized: UInt<{ ({e}) as usize }> = 1;"),
        PlacementHole::new("2", "integer or float width", SitePart::Body, "sized: Float<{ ({e}) as usize * 16 }> = 1.0;"),
        PlacementHole::new("3", "condition of a `for`/`if` at the statement level of a module body", SitePart::Body, "if ({e}) > 0.5 { signal made: Bit = false; }"),
        PlacementHole::new("3", "range or condition of a `for`/`if` at the statement level of a module body", SitePart::Body, "for k in 0..(({e}) as usize) { signal made: Bit = false; }"),
        PlacementHole::new("3", "or of a `digital` block", SitePart::Digital, "if ({e}) > 0.5 { on init() { } }"),
        PlacementHole::coded("4", "the template at the head of a placement", "`E0362` (template)", SitePart::Body, "let placed = (if ({e}) > 0.5 { Leaf } else { Leaf { gain: 2.0 } })(a);"),
        PlacementHole::coded("4", "a connection", "`E0188` (an index that does not fold)", SitePart::Body, "let placed = Leaf(nodes[({e}) as usize]);"),
        PlacementHole::coded("4", "a connection", "`E0133` (a condition or a call)", SitePart::Body, "let placed = Leaf(if ({e}) > 0.5 { a } else { b });"),
        PlacementHole::coded("4", "a definition", "`E0188` (an index that does not fold)", SitePart::Body, "signal bus: [Bit<f64>; 4] = [0.0; 4]; bus[({e}) as usize] = 1.0 after 1n;"),
        PlacementHole::coded("4", "the target of a contribution", "`E0188` (an index that does not fold)", SitePart::Analog, "i(nodes[({e}) as usize]) +> 1.0;"),
        PlacementHole::coded("4", "an event head", "`E0188` (an index that does not fold)", SitePart::Digital, "on lines[({e}) as usize].changed() { }"),
        PlacementHole::staged("argument of `simparam`", "const", SitePart::Body, "let given = simparam(if ({e}) > 0.5 { \"one\" } else { \"two\" });"),
        PlacementHole::stream("stream name of `emit`", SitePart::Analog, "emit(if ({e}) > 0.5 { \"one\" } else { \"two\" }, v: 1.0);"),
        PlacementHole::staged("argument of `include_str`", "const", SitePart::Body, "let text = include_str(if ({e}) > 0.5 { \"one.txt\" } else { \"two.txt\" });"),
        PlacementHole::staged("argument of `at`", "discrete", SitePart::Digital, "on at(({e}) * 1n) { }"),
        PlacementHole::staged("`td` of `delay`", "analysis", SitePart::Analog, "let late = delay(a, ({e}) * 1p);"),
        PlacementHole::staged("`max` of `delay_within`", "analysis", SitePart::Analog, "let late = delay_within(a, 1p, ({e}) * 1n);"),
        PlacementHole::staged("`ttol` of `cross`", "param", SitePart::Digital, "on cross(a, ttol: ({e}) * 1p) { }"),
        PlacementHole::staged("`etol` of `cross`", "param", SitePart::Digital, "on cross(a, etol: ({e}) * 1u) { }"),
        PlacementHole::staged("`steady` of `convolve`", "analysis", SitePart::Analog, "let folded = convolve(a, |t: f64| t, {e}, |f: f64| (1.0, 0.0));"),
        PlacementHole::staged("`second_integral` of `convolve`", "analysis", SitePart::Analog, "let folded = convolve(a, if ({e}) > 0.5 { |t: f64| t } else { |t: f64| t * 2.0 }, 1.0, |f: f64| (1.0, 0.0));"),
        PlacementHole::staged("`reltol` of `convolve`", "analysis", SitePart::Analog, "let folded = convolve(a, |t: f64| t, 1.0, |f: f64| (1.0, 0.0), reltol: ({e}) * 1m);"),
        PlacementHole::new("7", "default of a param", SitePart::Body, "later: f64 = {e};"),
        PlacementHole::new("8", "a placement's block", SitePart::Body, "let placed = Leaf { gain: {e} }(a);"),
        PlacementHole::new("8", "an alias's block", SitePart::Items, "alias Fast = Leaf { gain: {e} };"),
        PlacementHole::new("8", "a template", SitePart::Body, "let held = Leaf { gain: {e} }; let placed = held(a);"),
        PlacementHole::new("9", "`where` of a param", SitePart::Body, "later: f64 = 1.0 where later > ({e}) - 1M;"),
        PlacementHole::coded("9", "`where` of a module", "module: `E0304`", SitePart::Header, "where ({e}) > 0.5"),
        PlacementHole::new("10", "a signal", SitePart::Body, "signal held: Bit<f64> = {e};"),
        PlacementHole::new("10", "a node", SitePart::Body, "signal node: Electrical = {e};"),
        PlacementHole::new("10", "a port", SitePart::Items, "module Ported(out q: Bit<f64> = {e}) { }"),
        PlacementHole::new("10", "a bundle field", SitePart::Items, "struct Wires { out level: Bit<f64> = {e} }\nmodule Wired(in held: Bit) { signal wires: Wires; }"),
        PlacementHole::new("11", "`where` of a signal", SitePart::Body, "signal held: Bit<f64> = 1.0 where held > ({e}) - 1M;"),
        PlacementHole::new("12", "definition", SitePart::Body, "signal held: Bit<f64>; held = {e};"),
        PlacementHole::new("12", "the delay of its `after`", SitePart::Body, "signal held: Bit<f64> = 0.0; held = s after ({e}) * 1n;"),
        PlacementHole::new("13", "argument of an `in` port", SitePart::Body, "let placed = Reader({e});"),
        PlacementHole::new("16", "selector of a contribution", SitePart::Analog, "if ({e}) > 0.5 { v(a, gnd) +> 1.0; } else { i(a, gnd) +> 1.0; }"),
        PlacementHole::new("18", "trip count of a loop", SitePart::Analog, "for k in 0..(({e}) as usize) { i(a) +> 1.0; }"),
        PlacementHole::new("20", "body `let`", SitePart::Body, "let named = {e};"),
        PlacementHole::new("20", "operand of a module with a result", SitePart::Body, "let named = Twice({e});"),
        PlacementHole::new("20", "result expression", SitePart::Items, "module Resulting() -> f64 { {e} }"),
        PlacementHole::new("20", "the operands of the core modules", SitePart::Body, "let named = noise({e});"),
        PlacementHole::new("22", "statements", SitePart::Digital, "on s.changed() { let named = {e}; }"),
        PlacementHole::new("22", "guard", SitePart::Digital, "on s.changed() && (({e}) > 0.5) { }"),
        PlacementHole::new("22", "the value and the `after` of a commit", SitePart::Digital, "on s.changed() { r <- {e}; }"),
        PlacementHole::new("22", "`after` of a commit", SitePart::Digital, "on s.changed() { r <- 1.0 after ({e}) * 1n; }"),
        PlacementHole::new("22", "the field values of an `emit`", SitePart::Digital, "on s.changed() { emit(\"trace\", v: {e}); }"),
        PlacementHole::new("23", "statements", SitePart::Analog, "let named = {e};"),
        PlacementHole::new("23", "the right side of `+>`", SitePart::Analog, "i(a) +> {e};"),
        PlacementHole::called("body of a `fn`", "1", SitePart::Items, "fn body() -> f64 { {e} }\nconst K: f64 = body();"),
        PlacementHole::called("a closure", "23", SitePart::Analog, "let named = (|x: f64| x + ({e}))(1.0);"),
    ];

    /// The hole filled with `construct`, `None` when the scope of the site has no name to write it with.
    fn filling(&self, construct: Construct) -> Option<&'static str> {
        const IN_A_MODULE: [&str; 7] = ["ONE", "p", "temperature().unwrap_or(1.0)", "s", "(now() + 1.0)", "v(a)", "ac_stim(1.0)"];
        const OUTSIDE: [Option<&str>; 7] = [Some("ONE"), None, Some("temperature().unwrap_or(1.0)"), None, Some("(now() + 1.0)"), Some("v(gnd)"), Some("ac_stim(1.0)")];
        match construct {
            Construct::Emission => Some("note(1.0)"),
            Construct::Placement => Some("One()"),
            Construct::Stage(stage) if self.part == SitePart::Items => OUTSIDE[stage],
            // the `where` of a module reads its params and const generics alone: a carrier of the body is not in its scope
            Construct::Stage(3) if self.part == SitePart::Header => None,
            Construct::Stage(5) if self.part == SitePart::Header => OUTSIDE[5],
            Construct::Stage(stage) => Some(IN_A_MODULE[stage]),
        }
    }

    /// The program with the hole filled with `value`.
    fn program(&self, value: &str) -> String {
        let text = self.text.replace("{e}", value);
        let at = |part: SitePart| if self.part == part { text.as_str() } else { "" };
        format!(
            "{PRELUDE}{}\nmodule Top() {} {{\n    p: f64 = 1.0;\n    signal a: Electrical; signal b: Electrical; signal nodes: [Electrical; 4];\n    signal s: Bit<f64> = 1.0; \
             signal r: Bit<f64> = 0.0; signal lines: [Bit; 4] = [false; 4];\n    {}\n}}\ndigital for Top {{ {} }}\nanalog for Top {{ {} }}\n",
            at(SitePart::Items), at(SitePart::Header), at(SitePart::Body), at(SitePart::Digital), at(SitePart::Analog),
            PRELUDE = PlacementHole::PRELUDE,
        )
    }

    /// The items every program begins with: a constant, a function that emits, a module whose result is a constant, and what the sites place.
    const PRELUDE: &'static str = "const ONE: f64 = 1.0;\nconst TAPS: [f64; 4] = [1.0, 2.0, 3.0, 4.0];\nfn note(x: f64) -> f64 { emit(\"trace\", v: x); x }\nfn wide<const N: usize>() -> f64 { 1.0 }\n\
        module One() -> f64 { 1.0 }\nmodule Twice(x: f64) -> f64 { x * 2.0 }\nmodule Leaf(n: Electrical) { gain: f64 = 1.0; }\nmodule Reader(in x: Bit<f64>) { }\n";
}

/// The programs of B.2.1.
#[derive(Clone, Debug)]
pub struct PlacementTable {
    rows: Vec<PlacementRow>,
}

impl PlacementTable {
    /// The table of these body rows.
    pub fn of_rows(rows: &[Vec<String>]) -> Result<PlacementTable, String> {
        Ok(PlacementTable { rows: rows.iter().map(|cells| PlacementRow::of_cells(cells)).collect::<Result<_, _>>()? })
    }

    /// Every program of the table, or one fault per row that has none and per site whose words the table no longer has.
    pub fn programs(&self) -> Result<Vec<GeneratedProgram>, Vec<String>> {
        let (mut programs, mut faults) = (Vec::new(), Vec::new());
        for row in &self.rows {
            match self.programs_of(row) {
                Ok(made) if made.is_empty() => faults.push(format!("row {} (`{}`) has no program", row.number, row.position)),
                Ok(made) => programs.extend(made),
                Err(fault) => faults.push(fault),
            }
        }
        if faults.is_empty() { Ok(programs) } else { Err(faults) }
    }

    /// The programs of one row.
    fn programs_of(&self, row: &PlacementRow) -> Result<Vec<GeneratedProgram>, String> {
        if row.admits.starts_with("a reference") {
            return ReferenceSite::programs(row);
        }
        let mut programs = Vec::new();
        for site in PlacementHole::ALL.iter().filter(|site| site.row == row.number) {
            if !row.position.contains(site.position) {
                return Err(format!("row {}: the position `{}` is no longer in `{}`", row.number, site.position, row.position));
            }
            let constructs = (0..STAGES.len()).map(Construct::Stage).chain([Construct::Emission, Construct::Placement]);
            for construct in constructs {
                let Some(value) = site.filling(construct) else { continue };
                let Some(refused) = self.expected(row, site, construct)? else { continue };
                programs.push(GeneratedProgram { name: format!("row {}, {}: {}", row.number, site.name(), construct.name()), text: site.program(value), refused: refused.0, alone: false });
            }
        }
        Ok(programs)
    }

    /// What the table says of `construct` at `site`; `None` where a cell says the question does not arise.
    fn expected(&self, row: &PlacementRow, site: &PlacementHole, construct: Construct) -> Result<Option<RowAnswer>, String> {
        let judge = if site.caller.is_empty() { row } else { self.rows.iter().find(|other| other.number == site.caller).ok_or_else(|| format!("the table has no row {}", site.caller))? };
        match construct {
            Construct::Stage(stage) => PlacementTable::of_stage(judge, site, stage).map(Some),
            Construct::Emission => {
                let cell = if row.emits == "if the call site does" { &judge.emits } else { &row.emits };
                Ok(match cell.as_str() {
                    "n/a" => None,
                    "no" => Some(RowAnswer(Some("E0601".to_string()))),
                    cell if cell.starts_with("yes") => Some(RowAnswer(None)),
                    cell => return Err(format!("row {}: the cell `{cell}` of \"Emits\" is not understood", row.number)),
                })
            }
            // a function places nothing, whoever calls it: the cell is its own row's
            Construct::Placement => Ok(match row.places.as_str() {
                "n/a" => None,
                "yes" => Some(RowAnswer(None)),
                "no" => Some(RowAnswer(Some(PlacementTable::own_code(row, site)?))),
                cell if cell.ends_with("where `S` is `const`, else yes)") && row.staged_parameter(site).is_some_and(|parameter| parameter.stage != "const") => Some(RowAnswer(None)),
                cell if cell.starts_with("no (") => Some(RowAnswer(PlacementRow::first_code(cell))),
                cell => return Err(format!("row {}: the cell `{cell}` of \"Places\" is not understood", row.number)),
            }),
        }
    }

    /// What `row` says of an expression of the stage at `stage`.
    fn of_stage(row: &PlacementRow, site: &PlacementHole, stage: usize) -> Result<RowAnswer, String> {
        let latest = row.latest_stage(site)?;
        if stage <= latest || (STAGES[stage] == "param" && row.is_structural(site)) {
            return Ok(RowAnswer(None));
        }
        if STAGES[stage] == "analysis" && row.codes.contains("`E0323`") {
            return Ok(RowAnswer(Some("E0323".to_string())));
        }
        PlacementTable::own_code(row, site).map(|code| RowAnswer(Some(code)))
    }

    /// The code the row gives a site.
    fn own_code(row: &PlacementRow, site: &PlacementHole) -> Result<String, String> {
        if !row.codes.contains(site.coded) {
            return Err(format!("row {}: the words `{}` are no longer in `{}`", row.number, site.coded, row.codes));
        }
        let words = if site.coded.is_empty() { row.codes.as_str() } else { site.coded };
        PlacementRow::first_code(words).ok_or_else(|| format!("row {}: `{words}` gives no code", row.number))
    }
}

/// What a row says of a program: the code it is refused with, or none.
struct RowAnswer(Option<String>);

/// A connection of a carrier or a node port (row 21), which takes a reference and no expression.
struct ReferenceSite;

impl ReferenceSite {
    /// The connections, each with the words of the "Code when exceeded" cell that refuse it, empty for one that is accepted.
    const ALL: [(&'static str, &'static str, &'static str); 6] = [
        ("a node at a node port", "", "let placed = Leaf(a);"),
        ("a signal at an `out` port", "", "signal t: Bit<f64>; let placed = Writer(t);"),
        ("a value at an `out` port", "an expression at an `out` port `E0314`", "let placed = Writer(1.0);"),
        ("a value at a node port", "at a carrier port that is no `in` port `E0315`", "let placed = Leaf(1.0);"),
        ("a probe at a node port", "at a carrier port that is no `in` port `E0315`", "let placed = Leaf(v(a));"),
        ("two nodes and a condition of the run", "`E0133`", "let placed = Leaf(if v(b) > 0.5 { a } else { b });"),
    ];

    /// The programs of the row.
    fn programs(row: &PlacementRow) -> Result<Vec<GeneratedProgram>, String> {
        let program = |(name, coded, text): (&str, &str, &str)| {
            if !row.codes.contains(coded) {
                return Err(format!("row {}: the words `{coded}` are no longer in `{}`", row.number, row.codes));
            }
            let site = PlacementHole::new("21", "", SitePart::Body, "{e}");
            let text = format!("module Writer(out q: Bit<f64> = 0.0) {{ }}\n{}", site.program(text));
            Ok(GeneratedProgram { name: format!("row {}: {name}", row.number), text, refused: PlacementRow::first_code(coded), alone: false })
        };
        ReferenceSite::ALL.into_iter().map(program).collect()
    }
}

/// The programs of B.3.6, the forms that are not part of the language.
#[derive(Clone, Debug)]
pub struct ForbiddenForms {
    rows: Vec<Vec<String>>,
}

impl ForbiddenForms {
    /// The table of these body rows.
    pub fn of_rows(rows: &[Vec<String>]) -> ForbiddenForms {
        ForbiddenForms { rows: rows.to_vec() }
    }

    /// The forms of the table: the words its first cell begins with, then each program with the words of its "Reported as" cell that give the code,
    /// empty for the first code of the cell.
    const PROGRAMS: [(&'static str, &'static [(&'static str, &'static str)]); 22] = [
        ("type aliases", &[("", "type T = f64;")]),
        ("associated types", &[("", "trait Tr { type X; }"), ("", "struct S { x: f64 }\ntrait Tr { }\nimpl Tr for S { type X = f64; }")]),
        ("`static` items", &[("", "static K: f64 = 1.0;")]),
        ("trait-bound `where` clauses", &[
            ("", "fn f<T>(x: T) -> T where T: PartialEq { x }"), ("", "struct S<T> where T: PartialEq { x: T }"), ("", "enum E<T> where T: PartialEq { A(T) }"),
            ("", "trait Tr<T> where T: PartialEq { }"), ("", "struct S<T> { x: T }\nimpl<T> S<T> where T: PartialEq { }"),
        ]),
        ("`impl Trait` types", &[("", "fn f(x: impl PartialEq) -> f64 { 1.0 }"), ("", "fn f() -> impl PartialEq { 1.0 }")]),
        ("qualified paths", &[("", "const K: u8 = <u8 as Zero>::ZERO;")]),
        ("restricted visibility", &[("", "pub(crate) fn f() { }"), ("", "pub(super) fn f() { }")]),
        ("loop labels", &[("", "fn f() { 'a: loop { break; } }"), ("", "fn f() { loop { break 'a; } }")]),
        ("references and borrows", &[
            ("", "fn f(x: &f64) -> f64 { 1.0 }"), ("", "fn f(x: &mut f64) -> f64 { 1.0 }"), ("", "fn f(x: f64) -> f64 { let y = &x; 1.0 }"), ("", "fn f(x: f64) -> f64 { let y = &&x; 1.0 }"),
            ("", "fn f(x: f64) -> f64 { *x }"), ("", "fn f(x: f64) -> f64 { match x { &p => 1.0 } }"), ("", "struct S { x: f64 }\nimpl S { fn f(&self) -> f64 { 1.0 } }"),
            ("", "struct S { x: f64 }\nimpl S { fn f(&mut self) -> f64 { 1.0 } }"), ("", "fn f() -> f64 { unsafe { 1.0 } }"), ("", "async fn f() -> f64 { 1.0 }"),
            ("", "fn f(x: f64) -> f64 { x.await }"), ("", "fn f(x: dyn PartialEq) -> f64 { 1.0 }"),
        ]),
        ("pattern parameters", &[("", "fn f((a, b): (u8, u8)) -> u8 { 1 }")]),
        ("the markers `mut`, `ref` and `move`", &[
            ("", "fn f() -> f64 { let mut x = 1.0; x }"), ("", "fn f(x: f64) -> f64 { match x { ref y => 1.0 } }"), ("", "fn f(x: f64) -> f64 { let g = move |y: f64| x + y; g(1.0) }"),
        ]),
        ("half-open range patterns", &[("", "fn f(x: u8) -> u8 { match x { ..3 => 1, _ => 2 } }")]),
        ("a leading `::`", &[("", "const K: f64 = ::std::constants::PI;"), ("", "use ::std::constants::PI;")]),
        ("inner attributes", &[("", "#![doc]\nfn f() { }")]),
        ("the never type", &[("", "fn f() -> ! { loop { } }")]),
        ("raw-pointer types", &[("", "fn f(x: *const f64) -> f64 { 1.0 }"), ("", "fn f(x: *mut f64) -> f64 { 1.0 }")]),
        ("named function-pointer parameters", &[("", "fn f(g: fn(x: f64) -> f64) -> f64 { g(1.0) }")]),
        ("attributes and doc comments on a generic parameter", &[
            ("`E0900` (the first two)", "fn f<#[a] T>() { }"), ("`E0900` (the first two)", "struct S { x: f64 }\nfn f() -> S { S { #[a] x: 1.0 } }"),
            ("`E0900` (the first two)", "fn f(\n    /// a comment\n    x: f64\n) -> f64 { x }"), ("`E0904` (the attribute)", "fn f(#[doc] x: f64) -> f64 { x }"),
            ("`E0904` (the attribute)", "module M(#[derive(Repr)] in x: Bit) { }"), ("`E0904` (the attribute)", "struct S { x: f64 }\nimpl S { fn f(#[stage(const)] self) -> f64 { 1.0 } }"),
        ]),
        ("`union` items", &[("", "union U { a: f64 }")]),
        ("`extern` blocks", &[("", "extern \"C\" { fn f(x: f64) -> f64; }")]),
        ("`extern crate` items", &[("", "extern crate other;")]),
        ("`const fn`", &[("", "const fn f() -> f64 { 1.0 }")]),
    ];

    /// Every program of the table, or one fault per row that has none and per program whose words the table no longer has.
    pub fn programs(&self) -> Result<Vec<GeneratedProgram>, Vec<String>> {
        let made: Vec<Result<Vec<GeneratedProgram>, String>> = self.rows.iter().map(|cells| ForbiddenForms::programs_of(cells)).collect();
        let faults: Vec<String> = made.iter().filter_map(|made| made.as_ref().err().cloned()).collect();
        if faults.is_empty() { Ok(made.into_iter().flatten().flatten().collect()) } else { Err(faults) }
    }

    /// The programs of one row.
    fn programs_of(cells: &[String]) -> Result<Vec<GeneratedProgram>, String> {
        let [form, reported, ..] = cells else { return Err(format!("a row of B.3.6 has three cells: `{}`", cells.join(" | "))) };
        let (_, programs) = ForbiddenForms::PROGRAMS.iter().find(|(words, _)| form.starts_with(words)).ok_or_else(|| format!("the form `{form}` has no program"))?;
        let made = |(number, (coded, text)): (usize, &(&str, &str))| {
            if !reported.contains(coded) {
                return Err(format!("the form `{form}`: the words `{coded}` are no longer in `{reported}`"));
            }
            let words = if coded.is_empty() { reported.as_str() } else { coded };
            let code = PlacementRow::first_code(words).ok_or_else(|| format!("the form `{form}`: `{words}` gives no code"))?;
            Ok(GeneratedProgram { name: format!("form `{form}`, program {}", number + 1), text: format!("{text}\nmodule Top() {{ }}\n"), refused: Some(code), alone: true })
        };
        programs.iter().enumerate().map(made).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows of the tests.
    struct Planted;

    impl Planted {
        /// The cells of a row written `a | b | c`.
        fn cells(row: &str) -> Vec<String> {
            row.split(" | ").map(str::to_string).collect()
        }

        /// The programs of the table of these rows whose name holds `named`, as `(name, code)`.
        fn expected(rows: &[&str], named: &str) -> Vec<(String, Option<String>)> {
            let table = PlacementTable::of_rows(&rows.iter().map(|row| Planted::cells(row)).collect::<Vec<_>>()).expect("six cells a row");
            let programs = table.programs().expect("a program per row");
            programs.into_iter().filter(|program| program.name.contains(named)).map(|program| (program.name, program.refused)).collect()
        }

        /// The codes a row gives, in the order of the constructs.
        fn codes(rows: &[&str], named: &str) -> Vec<String> {
            Planted::expected(rows, named).into_iter().map(|(_, code)| code.unwrap_or_else(|| "accepted".to_string())).collect()
        }
    }

    #[test]
    fn a_program_expects_what_the_cells_of_its_row_say() {
        let row = "7 | default of a param † | `const` | no | no (`E0352`) | `E0321`; `E0323` when the excess is an `analysis`-stage read";
        assert_eq!(Planted::codes(&[row], ""), ["accepted", "accepted", "E0323", "E0321", "E0321", "E0321", "E0321", "E0601", "E0352"]);
        // the same position under other cells: the expectation is the text's, never this file's
        let other = "7 | default of a param | `solve` | yes | yes | `E0903`";
        assert_eq!(Planted::codes(&[other], ""), ["accepted", "accepted", "accepted", "accepted", "accepted", "E0903", "E0903", "accepted", "accepted"]);
        let unmarked = "7 | default of a param | `const` | n/a | no | `E0903`";
        assert_eq!(Planted::codes(&[unmarked], ""), ["accepted", "E0903", "E0903", "E0903", "E0903", "E0903", "E0903", "E0903"]);
    }

    #[test]
    fn a_function_is_judged_at_its_caller() {
        let rows = [
            "1 | initializer of a `const`; array length; bound of a range index; const generic argument; discriminant; `where` of a `fn` | `const` | no | no (`E0352`) | `E0188`",
            "23 | `analog` block: statements, the right side of `+>` | `linearized` | yes, a trace | yes | none",
            "24 | body of a `fn`, a method, a closure | what the call site admits | if the call site does | no (`E0350`) | at the call",
        ];
        assert_eq!(Planted::codes(&rows, "row 24, body of a `fn`"), ["accepted", "E0188", "E0188", "E0188", "E0188", "E0601", "E0350"]);
        assert_eq!(Planted::codes(&rows, "row 24, a closure"), ["accepted", "accepted", "accepted", "accepted", "accepted", "accepted", "accepted", "accepted", "E0350"]);
    }

    #[test]
    fn an_argument_is_judged_by_the_stage_of_its_parameter() {
        let row = "5 | argument of a parameter declared `#[stage(S)]` (a param read there is structural where `S` is `const`, in a stream name not) | `S` | no | no (`E0352`, where `S` is `const`, else yes) | `E0903`";
        assert_eq!(Planted::codes(&[row], "argument of `include_str`"), ["accepted", "accepted", "E0903", "E0903", "E0903", "E0903", "E0903", "E0601", "E0352"]);
        assert_eq!(Planted::codes(&[row], "stream name of `emit`"), ["accepted", "E0903", "E0903", "E0903", "E0903", "E0903", "E0903", "E0601", "E0352"]);
        assert_eq!(Planted::codes(&[row], "argument of `at`"), ["accepted", "accepted", "accepted", "accepted", "E0903", "E0903", "E0903", "E0601", "accepted"]);
    }

    #[test]
    fn a_row_the_programs_do_not_know_is_named() {
        let fault = |row: &str| PlacementTable::of_rows(&[Planted::cells(row)]).expect("six cells").programs().expect_err("no program can be made");
        assert_eq!(fault("25 | a place nobody wrote | `const` | no | no | `E0903`"), ["row 25 (`a place nobody wrote`) has no program"]);
        assert_eq!(fault("7 | the start of a param | `const` | no | no | `E0321`"), ["row 7: the position `default of a param` is no longer in `the start of a param`"]);
        assert_eq!(fault("7 | default of a param | `late` | no | no | `E0321`"), ["row 7: ``late`` names no stage"]);
        assert_eq!(ForbiddenForms::of_rows(&[Planted::cells("goto | `E0900` | a loop")]).programs(), Err(vec!["the form `goto` has no program".to_string()]));
    }

    #[test]
    fn a_program_that_does_not_do_what_its_row_says_is_a_difference() {
        let program = |refused: Option<&str>, alone: bool| GeneratedProgram { name: "row 1".to_string(), text: String::new(), refused: refused.map(str::to_string), alone };
        let given = |codes: &[&str]| codes.iter().map(|code| code.to_string()).collect::<Vec<_>>();
        assert_eq!(program(None, false).difference(&[]), None);
        assert_eq!(program(None, false).difference(&given(&["E0188"])).as_deref(), Some("row 1: wanted no diagnostic, given [\"E0188\"]\n"));
        assert!(program(Some("E0601"), false).difference(&given(&["E0188", "E0601"])).is_none());
        assert!(program(Some("E0601"), false).difference(&given(&["E0188"])).is_some());
        assert!(program(Some("E0601"), false).difference(&[]).is_some());
        assert!(program(Some("E0900"), true).difference(&given(&["E0900"])).is_none());
        assert!(program(Some("E0900"), true).difference(&given(&["E0900", "E0900"])).is_some());
    }

    #[test]
    fn a_forbidden_form_expects_the_code_of_its_row() {
        let programs = ForbiddenForms::of_rows(&[Planted::cells("`static` items | `E0903` | a `const` item")]).programs().expect("a program");
        assert_eq!(programs.iter().map(|program| program.refused.as_deref()).collect::<Vec<_>>(), [Some("E0903")]);
    }
}
