//! Scope: the section "Reference" of chapter 18, "The device ABI". Each table of the section is parsed from the Book's
//! text and held to what the crate `piperine-abi` does: the eleven tables are the fields of the shape, the thirteen
//! linkages and the twenty-eight aspects are its constants, the table of who may use an aspect is the table the
//! validator keeps, the statuses are the ones a call returns, and each of the nine rules refuses the shape that the
//! example under the table plants. Each table names the section of the specification (`ABI §`) it summarizes. Each
//! test opens with the inventory ids it holds, from `tests/book/inventory.tsv`.

use std::path::Path;

use piperine_abi::raw::{
    GROUND, List, RawContinuousPin, RawDiscretePin, RawEventPin, RawFunction, RawLimit, RawLinkage, RawPartial, RawRead, RawShape, RawTerm, RawWrite, SESSION_DEFAULT,
    ShapeField, ShapeLayout, SpecifiedConstants, SpecifiedStructs, Str, aspect, delay_interpolation, leaf, linkage_kind, term_operator,
};
use piperine_abi::validate::{AccessCell, AccessTable, AccessUser, Rule, ValidationRefusal, Validator};

use crate::abi::AbiChapter;
use crate::support;

use support::chapter::Chapter;
use support::rust_listing::HeldText;

/// The tables of the section "Reference", read from the Book's text.
pub(crate) struct ReferenceTables {
    /// The HTML of the section, from its heading to the next section of the chapter.
    html: String,
}

impl ReferenceTables {
    /// The headings of the tables of the section: what each names of the specification follows `(ABI`.
    const HEADINGS: [&'static str; 7] = ["The nine kinds", "The eleven tables", "The fourteen linkages", "The twenty-eight aspects", "Who may use an aspect", "The entry points", "The nine rules"];

    /// The tables of the text `html`, which starts at a heading.
    pub(crate) fn of(html: &str) -> ReferenceTables {
        ReferenceTables { html: html.to_string() }
    }

    /// The rows of the first table of the text, each a list of the cells' HTML.
    pub(crate) fn table_rows(&self) -> Vec<Vec<String>> {
        let body = &self.html[self.html.find("<tbody>").expect("a table") + 7..];
        let body = &body[..body.find("</tbody>").expect("a table closes")];
        body.split("<tr>").skip(1).map(|row| row.split("<td>").skip(1).map(|cell| cell[..cell.find("</td>").unwrap_or(cell.len())].to_string()).collect()).collect()
    }

    /// The section of the Book.
    fn read() -> ReferenceTables {
        let chapter = AbiChapter::html();
        let start = chapter.find("<h3>Reference</h3>").expect("the section Reference");
        let end = chapter[start..].find("<h3>Where does X go?</h3>").expect("the section after the reference") + start;
        ReferenceTables { html: chapter[start..end].to_string() }
    }

    /// The text of a cell: no tags, the entities of the Book decoded.
    pub(crate) fn plain(cell: &str) -> String {
        let mut text = String::new();
        let mut inside = false;
        for character in cell.chars() {
            match character {
                '<' => inside = true,
                '>' if inside => inside = false,
                _ if !inside => text.push(character),
                _ => {}
            }
        }
        text.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&").trim().to_string()
    }

    /// The heading that starts with `start`, whole, without its tags.
    fn heading(&self, start: &str) -> String {
        let at = self.html.find(&format!("<h4>{start}")).unwrap_or_else(|| panic!("the heading {start}"));
        Self::plain(&self.html[at..at + self.html[at..].find("</h4>").expect("a heading closes")])
    }

    /// The rows of the table under the heading that starts with `start`, each a list of plain cells.
    fn rows(&self, start: &str) -> Vec<Vec<String>> {
        let at = self.html.find(&format!("<h4>{start}")).unwrap_or_else(|| panic!("the heading {start}"));
        let rest = &self.html[at..];
        let body = &rest[rest.find("<tbody>").expect("a table") + 7..];
        let body = &body[..body.find("</tbody>").expect("a table closes")];
        body.split("<tr>").skip(1).map(|row| row.split("<td>").skip(1).map(|cell| Self::plain(&cell[..cell.find("</td>").unwrap_or(cell.len())])).collect()).collect()
    }
}

#[test]
fn each_reference_table_names_the_section_of_the_specification_it_summarizes() {
    // the headings of the seven tables carry `(ABI §n)`, and every section they cite is a section of `docs/abi`
    let tables = ReferenceTables::read();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/abi");
    let specification: String = ["part_i_packaging.md", "part_ii_tables.md", "part_iii_code.md", "part_iv_conformance.md"].iter().map(|file| std::fs::read_to_string(root.join(file)).expect("a part of the specification")).collect();
    for heading in ReferenceTables::HEADINGS {
        let full = tables.heading(heading);
        let cited: Vec<&str> = full.split('§').skip(1).map(|rest| rest.split(|character: char| !(character.is_ascii_digit() || character == '.')).next().unwrap_or_default()).collect();
        assert!(!cited.is_empty(), "{full}: the table names its ABI §");
        for section in cited {
            let found = specification.lines().any(|line| line.starts_with(&format!("## {section}.")) || line.starts_with(&format!("**{section} ")) || line.starts_with(&format!("### {section} ")));
            assert!(found, "{full}: the specification has no section {section}");
        }
    }
}

#[test]
fn the_tables_of_the_reference_are_the_tables_and_constants_of_the_crate() {
    // abi~ff1e7b28 (the nine kinds); the eleven tables are the fields of the shape after its size, in order; the
    // thirteen linkages and the twenty-eight aspects are the constants of the crate, each with its value; the four
    // statuses are the ones a call returns
    let tables = ReferenceTables::read();
    let shape = SpecifiedStructs::all().into_iter().find(|specified| specified.name == "Shape").expect("the shape");
    let fields: Vec<&str> = shape.fields.iter().skip(1).map(|(field, _)| *field).collect();
    let listed: Vec<String> = tables.rows("The eleven tables").iter().map(|row| row[0].clone()).filter(|cell| !cell.starts_with('(')).collect();
    assert_eq!(listed, fields, "the eleven tables, in the order of the shape");

    let groups = SpecifiedConstants::groups();
    let group = |name: &str| groups.iter().find(|group| group.name == name).unwrap_or_else(|| panic!("the group {name}")).constants.clone();
    let linkages: Vec<(String, u64)> = tables.rows("The fourteen linkages").iter().map(|row| (row[0].clone(), row[1].parse().expect("a number"))).collect();
    assert_eq!(linkages, group("linkage_kind").into_iter().map(|(name, value)| (name.to_string(), value)).collect::<Vec<_>>(), "the fourteen linkages");
    let aspects: Vec<(String, u64)> = tables.rows("The twenty-eight aspects").iter().map(|row| (row[0].clone(), row[1].parse().expect("a number"))).collect();
    assert_eq!(aspects, group("aspect").into_iter().map(|(name, value)| (name.to_string(), value)).collect::<Vec<_>>(), "the twenty-eight aspects");
    assert_eq!(aspects.len(), 28);
    assert_eq!(group("status"), [("OK", 1), ("FAULT", 2), ("RESHAPE", 3), ("FINISH", 4)], "the four statuses are numbered OK 1, FAULT 2, RESHAPE 3 and FINISH 4");
    assert_eq!(piperine_abi::raw::SYMBOL, "piperine_abi_1", "the one exported symbol");
}

#[test]
fn the_bytes_of_an_aspect_are_the_bytes_the_specification_gives_it() {
    // the column Bytes of the table of aspects begins as the column Bytes of ABI §7.1 does, row by row
    let tables = ReferenceTables::read();
    let part = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/abi/part_iii_code.md")).expect("part III");
    for row in tables.rows("The twenty-eight aspects") {
        let line = part.lines().find(|line| line.starts_with(&format!("| `{}` |", row[0]))).unwrap_or_else(|| panic!("{}: a row of ABI §7.1", row[0]));
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        let beginning = |text: &str| text.split_whitespace().next().unwrap_or_default().trim_matches(',').to_string();
        assert_eq!(beginning(&row[3]), beginning(cells[4]), "{}: the bytes of the aspect", row[0]);
        assert_eq!(row[1], cells[2], "{}: its value", row[0]);
    }
}

/// What a cell of the table "Who may use an aspect" says, as a cell of the validator's table.
struct UseCell;

impl UseCell {
    /// The cell `text` means: the conditions the text adds are held by the five conditions below the table.
    fn of(text: &str) -> AccessCell {
        let main = text.replace(", if it then writes only events", "").replace("; write", ", write").split(", on a").next().unwrap_or_default().to_string();
        match main.as_str() {
            "—" => AccessCell::NONE,
            "read" => AccessCell::READ,
            "write" => AccessCell::WRITE,
            "read, write" => AccessCell::READ_WRITE,
            "read; commit target" => AccessCell::READ_COMMIT,
            other => panic!("a cell the table does not use: {other}"),
        }
    }
}

#[test]
fn the_table_of_who_may_use_an_aspect_is_the_table_the_validator_keeps() {
    // each cell of the Book's table equals the validator's cell for each aspect the row names, for the analog
    // function, the digital function and the reaction; the five conditions are stated below the table
    let tables = ReferenceTables::read();
    let numbers: std::collections::BTreeMap<String, u32> = SpecifiedConstants::groups().iter().find(|group| group.name == "aspect").expect("aspects").constants.iter().map(|(name, value)| (name.to_string(), *value as u32)).collect();
    let mut covered = 0;
    for row in tables.rows("Who may use an aspect") {
        for name in row[0].split(", ") {
            covered += 1;
            let number = numbers[name];
            for (user, cell) in [(AccessUser::AnalogFunction, &row[1]), (AccessUser::DigitalFunction, &row[2]), (AccessUser::Reaction, &row[3])] {
                assert_eq!(AccessTable::cell(user, number), UseCell::of(cell), "{name} for {user:?}");
            }
        }
    }
    assert_eq!(covered, 28, "the table covers every aspect once");
    assert!(AbiChapter::html().contains("Five conditions complete the table."));
}

/// A shape with one pin under one linkage, to ask the validator whether a pin may be on that net.
struct PinUnderLinkage;

impl PinUnderLinkage {
    /// The layout of one byte.
    fn byte_layout() -> ShapeLayout<'static> {
        let field = ShapeField { name: Str::from_static("v"), leaf: leaf::BOOL, offset: 0, count: 1 };
        ShapeLayout { size: 1, align: 1, fields: List::from_slice(Vec::leak(vec![field])) }
    }

    /// The linkage of `kind`, at port 0.
    fn linkage(kind: u32) -> RawLinkage {
        RawLinkage { linkage_kind: kind, port_position: 0, flags: 0 }
    }

    /// Whether the validator refuses the linkage `kind` on a pin of `sort` as one a pin of that sort cannot have.
    fn refused(sort: &str, kind: u32) -> bool {
        let mut shape = RawShape::empty();
        let (name, origin) = (Str::from_static("pin"), Str::from_static("book.msl:1:1"));
        match sort {
            "continuous" => {
                let pin = RawContinuousPin { name, origin, unit: Str::from_static(""), linkage: Self::linkage(kind), present: 0, hold_potential: 0.0, potential_tolerance: 0.0, flow_tolerance: 0.0 };
                shape.continuous_pins = List::from_slice(Vec::leak(vec![pin]));
            }
            "discrete" => {
                let pin = RawDiscretePin {
                    name, origin, unit: Str::from_static(""), layout: Self::byte_layout(), linkage: Self::linkage(kind), present: 0, flags: 0, initial_value: piperine_abi::raw::Bytes::from_slice(&[]), element_count: 0,
                };
                shape.discrete_pins = List::from_slice(Vec::leak(vec![pin]));
            }
            _ => shape.event_pins = List::from_slice(Vec::leak(vec![RawEventPin { name, origin, linkage: Self::linkage(kind) }])),
        }
        Validator::check(&shape).is_err_and(|refusal| refusal.rule == Rule::LinkageNotAllowed)
    }
}

#[test]
fn a_linkage_is_allowed_on_the_pins_the_table_says() {
    // the column "Allowed on" of the table of linkages: "any pin", "a discrete pin" or "an event pin" is exactly what
    // the validator lets through, for a pin of each of the three sorts
    let tables = ReferenceTables::read();
    for row in tables.rows("The fourteen linkages") {
        let kind: u32 = row[1].parse().expect("a number");
        let allowed: Vec<bool> = ["continuous", "discrete", "event"].iter().map(|sort| !PinUnderLinkage::refused(sort, kind)).collect();
        let said = match row[3].as_str() {
            "any pin" => [true, true, true],
            "a discrete pin" => [false, true, false],
            "an event pin" => [false, false, true],
            other => panic!("{}: an allowance the table does not use: {other}", row[0]),
        };
        assert_eq!(allowed, said, "{}: continuous, discrete, event", row[0]);
    }
    assert_eq!(linkage_kind::PORT, 2);
}

/// The nine shapes the examples under the table of rules plant, each breaking one rule of a small valid shape.
struct PlantedShapes;

impl PlantedShapes {
    /// A real of eight bytes.
    fn real() -> ShapeLayout<'static> {
        let field = ShapeField { name: Str::from_static("v"), leaf: leaf::F64, offset: 0, count: 1 };
        ShapeLayout { size: 8, align: 8, fields: List::from_slice(Vec::leak(vec![field])) }
    }

    /// A continuous pin on port `position`.
    fn pin(name: &'static str, origin: &'static str, position: u32) -> RawContinuousPin<'static> {
        let linkage = RawLinkage { linkage_kind: linkage_kind::PORT, port_position: position, flags: 0 };
        RawContinuousPin { name: Str::from_static(name), origin: Str::from_static(origin), unit: Str::from_static("V"), linkage, present: 0, hold_potential: 0.0, potential_tolerance: 0.0, flow_tolerance: 0.0 }
    }

    /// The parameter `r`, a real.
    fn parameter(name: &'static str, origin: &'static str) -> RawDiscretePin<'static> {
        let linkage = RawLinkage { linkage_kind: linkage_kind::PARAMETER, port_position: 0, flags: 0 };
        RawDiscretePin {
            name: Str::from_static(name), origin: Str::from_static(origin), unit: Str::from_static(""), layout: Self::real(), linkage, present: 0, flags: 0,
            initial_value: piperine_abi::raw::Bytes::from_slice(&[]), element_count: 0,
        }
    }

    /// A function that reads the pin `p` and the parameter `r`, writes the term, and declares the term's partial against `p`.
    fn function(writes: Vec<RawWrite>, reads: Vec<RawRead>) -> RawFunction<'static> {
        let partial = RawPartial { write: 0, write_offset: 0, read: 0, read_offset: 0 };
        RawFunction {
            name: Str::from_static("current"), origin: Str::from_static("book.msl:9:1"), flags: 0, reads: List::from_slice(Vec::leak(reads)), writes: List::from_slice(Vec::leak(writes)),
            partials: List::from_slice(Vec::leak(vec![partial])),
        }
    }

    /// The small valid shape: two ports, a parameter `r`, a term `i`, a limit `x`, and the function `current`.
    fn valid() -> RawShape<'static> {
        let term = RawTerm {
            name: Str::from_static("i"), origin: Str::from_static("book.msl:7:1"), operator: term_operator::DIRECT, positive: 0, negative: GROUND, state_tolerance: SESSION_DEFAULT,
            maximum_delay: SESSION_DEFAULT, compaction_relative_tolerance: SESSION_DEFAULT, compaction_absolute_tolerance: SESSION_DEFAULT,
            interpolation: delay_interpolation::LINEAR,
        };
        let limit = RawLimit { name: Str::from_static("x"), origin: Str::from_static("book.msl:8:1") };
        let reads = vec![RawRead { aspect: aspect::CONTINUOUS_PIN_VALUE, index: 0, element: 0 }, RawRead { aspect: aspect::DISCRETE_PIN_VALUE, index: 0, element: 0 }];
        let mut shape = RawShape::empty();
        shape.continuous_pins = List::from_slice(Vec::leak(vec![Self::pin("p", "book.msl:1:1", 0), Self::pin("n", "book.msl:2:1", 1)]));
        shape.discrete_pins = List::from_slice(Vec::leak(vec![Self::parameter("r", "book.msl:3:1")]));
        shape.terms = List::from_slice(Vec::leak(vec![term]));
        shape.limits = List::from_slice(Vec::leak(vec![limit]));
        shape.functions = List::from_slice(Vec::leak(vec![Self::function(vec![RawWrite { aspect: aspect::TERM_VALUE, index: 0 }], reads)]));
        shape
    }

    /// The shape of `rule`, broken in one place.
    fn breaking(rule: Rule) -> RawShape<'static> {
        let mut shape = Self::valid();
        match rule {
            Rule::UnreadableList => {
                // SAFETY: the same live pointer and length as before, read with a stride that is smaller than an element; the validator refuses it before it reads one.
                shape.terms = unsafe { List::from_raw_parts(shape.terms.as_pointer(), shape.terms.len(), 8) };
            }
            Rule::UnrecognizedConstant => shape.terms = List::from_slice(Vec::leak(vec![RawTerm { operator: 9, ..*shape.terms.iter().next().expect("a term") }])),
            Rule::IndexOutOfRange => shape.terms = List::from_slice(Vec::leak(vec![RawTerm { positive: 7, ..*shape.terms.iter().next().expect("a term") }])),
            Rule::NotApplicable => shape.continuous_pins = List::from_slice(Vec::leak(vec![RawContinuousPin { hold_potential: 1.0, ..Self::pin("p", "book.msl:1:1", 0) }, Self::pin("n", "book.msl:2:1", 1)])),
            Rule::LinkageNotAllowed => {
                let wrong = RawContinuousPin { linkage: RawLinkage { linkage_kind: linkage_kind::PARAMETER, port_position: 0, flags: 0 }, ..Self::pin("p", "book.msl:1:1", 0) };
                shape.continuous_pins = List::from_slice(Vec::leak(vec![wrong, Self::pin("n", "book.msl:2:1", 1)]));
            }
            Rule::LinkageRepeated => shape.discrete_pins = List::from_slice(Vec::leak(vec![Self::parameter("r", "book.msl:3:1"), Self::parameter("r", "book.msl:4:1")])),
            Rule::ValueNotAsRequired => {
                let mut function = *shape.functions.iter().next().expect("a function");
                function.partials = List::from_slice(Vec::leak(vec![RawPartial { write: 0, write_offset: 4, read: 0, read_offset: 0 }]));
                shape.functions = List::from_slice(Vec::leak(vec![function]));
            }
            Rule::AccessNotAllowed => {
                let function = *shape.functions.iter().next().expect("a function");
                let mut reads: Vec<RawRead> = function.reads.iter().copied().collect();
                reads.push(RawRead { aspect: aspect::DISCRETE_PIN_CHANGED, index: 0, element: 0 });
                shape.functions = List::from_slice(Vec::leak(vec![RawFunction { reads: List::from_slice(Vec::leak(reads)), ..function }]));
            }
            Rule::LimitCorrection => {
                let function = *shape.functions.iter().next().expect("a function");
                let writes = vec![RawWrite { aspect: aspect::TERM_VALUE, index: 0 }, RawWrite { aspect: aspect::LIMIT_PROPOSED, index: 0 }];
                shape.functions = List::from_slice(Vec::leak(vec![RawFunction { writes: List::from_slice(Vec::leak(writes)), ..function }]));
            }
        }
        shape
    }

    /// The refusals of the nine shapes, one line each, in the order of the rules.
    fn refusals() -> Vec<ValidationRefusal> {
        Rule::ALL.iter().map(|rule| Validator::check(&Self::breaking(*rule)).expect_err("a planted shape is refused")).collect()
    }
}

#[test]
fn each_of_the_nine_rules_refuses_the_example_under_the_table() {
    // abi#12 (held): the block under the table of rules is the refusal of each of the nine planted shapes, in the
    // order of the rules, and each refusal names the rule the example plants; abi~e2ef8291: the shape is refused at the
    // first rule it breaks, so the rules are checked in the order of the table and a shape that breaks two is
    // refused by the earlier one
    let tables = ReferenceTables::read();
    let names: Vec<String> = tables.rows("The nine rules").iter().map(|row| row[0].clone()).collect();
    assert_eq!(names, Rule::ALL.iter().map(|rule| format!("{rule:?}")).collect::<Vec<_>>(), "the rules, in the order they are checked");
    assert!(Validator::check(&PlantedShapes::valid()).is_ok(), "the shape the examples change is valid");
    let refusals = PlantedShapes::refusals();
    for (rule, refusal) in Rule::ALL.iter().zip(&refusals) {
        assert_eq!(refusal.rule, *rule, "{refusal}");
    }
    let mut both = PlantedShapes::breaking(Rule::LimitCorrection);
    both.terms = List::from_slice(Vec::leak(vec![RawTerm { operator: 9, ..*both.terms.iter().next().expect("a term") }]));
    assert_eq!(Validator::check(&both).expect_err("refused").rule, Rule::UnrecognizedConstant, "a shape that breaks V2 and V9 is refused by V2");

    let chapter = Chapter::read();
    let printed = chapter.text("abi#12");
    let wanted: Vec<String> = refusals.iter().map(ToString::to_string).collect();
    assert_eq!(printed.lines().map(str::to_string).collect::<Vec<_>>(), wanted, "the block is what the validator says");
    HeldText::read_line_in(Path::new(env!("CARGO_MANIFEST_DIR")), "tests/book/listings/validation_refusals.txt", &printed).unwrap_or_else(|message| panic!("{message}"));
}
