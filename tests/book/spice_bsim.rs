//! Scope: chapter 31 of the Book, "MOSFETs: BSIM" (Part 3, the SPICE model library), its BSIM3 sections: the BSIM3 transistor of
//! `std::spice::bsim` placed with its defaults, from the card of the BSIM3v3.3 test suite as an `alias`, through a binning
//! function, at two corners and with a mismatch offset; the selectors, and the refusal of a value the model does not
//! define; the earlier releases; the ring oscillator and the `gm/id` sweep; the operating-point values read back by
//! their path. The reference table of `Bsim3` is held to the module's `///` texts, the table of reported values to the
//! module's named `let`s, and the chapter's tone to the Book's list of refused phrases. Each test opens with the
//! inventory ids it holds, from `tests/book/inventory.tsv`.

use crate::listing_guard::ListingGuard;
use crate::support;

use std::path::Path;

use piperine::RequestOverrides;
use support::book::Book;
use support::chapter::Chapter;
use support::model::{Model, Ran};
use support::records::Fields;
use support::refusal::Refusal;

/// The runs of the chapter's "Run it" boxes.
struct Runs;

impl Runs {
    /// `--analysis op --print <each of values>` of the top `Top`.
    fn operating_point(values: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some("op".to_string()), top: Some("Top".to_string()), print: values.iter().map(|value| value.to_string()).collect(), ..RequestOverrides::default() }
    }

    /// `piperine run gmid.msl --analysis dc --sweep vg.dc --from 0 --to 1.8 --step 0.05 --print m1.id --print m1.gm`.
    fn gate_sweep() -> RequestOverrides {
        RequestOverrides {
            analysis: Some("dc".to_string()),
            top: Some("Top".to_string()),
            sweep: Some("vg.dc".to_string()),
            from: Some(0.0),
            to: Some(1.8),
            step: Some(0.05),
            print: vec!["m1.id".to_string(), "m1.gm".to_string()],
            ..RequestOverrides::default()
        }
    }

    /// `piperine run ring.msl --analysis transient --stop 5e-9 --stream rise`.
    fn ring() -> RequestOverrides {
        RequestOverrides { analysis: Some("transient".to_string()), top: Some("Ring".to_string()), stop: Some(5e-9), streams: vec!["rise".to_string()], ..RequestOverrides::default() }
    }
}

/// The chapter's models: a listing of its own, or a listing beside `cards.msl`, the card listing `spice-bsim#3`.
struct Bench;

impl Bench {
    /// The block holding `cards.msl`.
    const CARDS: &'static str = "spice-bsim#3";

    /// The lone file `file_name` holding the block `id`, with `cards.msl` beside it.
    fn with_cards(chapter: &Chapter, file_name: &str, id: &str) -> Model {
        chapter.lone(file_name, &[id]).with_source("cards.msl", &chapter.text(Self::CARDS))
    }

    /// The lone file `file_name` holding `text`, with `cards.msl` beside it.
    fn written_with_cards(chapter: &Chapter, file_name: &str, text: &str) -> Model {
        Model::written(file_name, text).with_source("cards.msl", &chapter.text(Self::CARDS))
    }

    /// The value `value` (an instance's operating-point variable, `m1.id`) of the top `Top` in `ran`.
    fn value(ran: &Ran, value: &str) -> f64 {
        ran.signal(&format!("Top.{value}"))
    }
}

/// The values the chapter states, each read from a run of its listing.
struct Stated;

impl Stated {
    /// The threshold of the default process, V: `m1.vth` of the operating point of `first.msl` (spice-bsim#1).
    const DEFAULT_THRESHOLD: f64 = 1.814021;

    /// The drain current of the default process at the bias of `first.msl`, A: `m1.id` of its operating point (spice-bsim#1).
    const DEFAULT_DRAIN_CURRENT: f64 = 3.299460e-4;

    /// The drain currents of `m1` and `m2` of `bench.msl` (spice-bsim#4), A, of its operating point.
    const CARD_CURRENTS: [f64; 2] = [1.009837e-4, 1.470748e-4];

    /// The drain currents of the short `m1` and the long `m2` of `binning.msl` (spice-bsim#6), A, of its operating point.
    const BIN_CURRENTS: [f64; 2] = [2.241367e-4, 3.752145e-6];

    /// The drain currents of `slow`, `typical` and `fast` of `corners.msl` (spice-bsim#7), A, of its operating point.
    const CORNER_CURRENTS: [f64; 3] = [1.953690e-4, 2.270342e-4, 2.585422e-4];

    /// The drain currents of `m1` and the offset `m2` of `mismatch.msl` (spice-bsim#8), A, of its operating point.
    const MISMATCH_CURRENTS: [f64; 2] = [1.009837e-4, 9.698187e-5];

    /// The ring's period with its 10 fF loads and with 20 fF loads, s: the last spacing of the `rise` records of `ring.msl`
    /// (spice-bsim#12) and of its 20 fF copy.
    const RING_PERIODS: [f64; 2] = [4.25763e-10, 6.18510e-10];

    /// `gm/id` of `gmid.msl` (spice-bsim#14) at a gate of 0 V and of 1.8 V, 1/V: the first and the last row of its sweep.
    const GM_OVER_ID_ENDS: [f64; 2] = [24.724, 1.6209];

    /// The relative closeness a value read from a run holds to the value the text states: the text prints three or four digits.
    const PRECISION: f64 = 2e-3;

    /// Whether `value` is within `PRECISION` of `stated`.
    fn close(value: f64, stated: f64) -> bool {
        (value - stated).abs() <= Self::PRECISION * stated.abs()
    }
}

/// The refusal of `spice-bsim#10`.
struct Refused;

impl Refused {
    /// The message of the `E0317` that `capmod: 4` raises, as the refusal of `refused.msl` (spice-bsim#10) prints it.
    const MESSAGE: Option<&'static str> = Some("the `where` of the param `Top.m1.capmod` is false for the value 4");

    /// The message; panics when the constant holds none.
    fn message() -> &'static str {
        Self::MESSAGE.unwrap_or_else(|| panic!("Refused::MESSAGE holds no value of spice-bsim#10"))
    }
}

/// The ring oscillator's `rise` records.
struct Ring;

impl Ring {
    /// The fewest periods the ring gives in its 5 ns: the run of `ring.msl` (spice-bsim#12) writes 12 `rise` records.
    const MINIMUM_PERIODS: Option<usize> = Some(11);

    /// The relative difference the last two periods stay within once the ring is steady: the run's last two spacings differ
    /// by less than one part in 100 000.
    const STEADY_SPREAD: f64 = 1e-3;

    /// The fewest periods the ring gives; panics when the constant holds none.
    fn minimum_periods() -> usize {
        Self::MINIMUM_PERIODS.unwrap_or_else(|| panic!("Ring::MINIMUM_PERIODS holds no value of spice-bsim#12"))
    }

    /// The periods between successive `rise` records of `ran`, in order.
    fn periods(ran: &Ran) -> Vec<f64> {
        let times: Vec<f64> = ran.stream("rise").iter().map(|record| Fields::real(record, "t")).collect();
        times.windows(2).map(|pair| pair[1] - pair[0]).collect()
    }

    /// The last period of `ran`; panics when the ring gave fewer than two records.
    fn last_period(ran: &Ran) -> f64 {
        *Self::periods(ran).last().unwrap_or_else(|| panic!("the ring gave fewer than two rise records: {:?}", ran.stream("rise")))
    }
}

/// The `gm/id` sweep of `gmid.msl`.
struct GateSweep;

impl GateSweep {
    /// The row of the sweep (50 mV a row from 0 V) from which `gm/id` falls at every step: row 16, a gate of 0.8 V, above the
    /// card's threshold.
    const STRONG_INVERSION_ROW: Option<usize> = Some(16);

    /// The first row of strong inversion; panics when the constant holds none.
    fn strong_inversion_row() -> usize {
        Self::STRONG_INVERSION_ROW.unwrap_or_else(|| panic!("GateSweep::STRONG_INVERSION_ROW holds no value of spice-bsim#14"))
    }
}

/// The reference table of a module's params: the rows the Book prints, and the rows the module's `///` texts make by
/// the rule the Book's table was written with (name, type, default or a dash, the text with its backticks as code).
struct ParamReference;

impl ParamReference {
    /// The rows the library makes for the module `module` of the file `file` under `std`, one per param, in order.
    fn library_rows(file: &str, module: &str) -> Vec<String> {
        let text = LibrarySource::text(file);
        let opening = format!("pub module {module}(");
        let mut rows = Vec::new();
        let mut documentation: Vec<String> = Vec::new();
        for line in Self::whole_declarations(text.lines().skip_while(|line| !line.starts_with(&opening)).skip(1).take_while(|line| *line != "}")) {
            let line = line.as_str();
            if let Some(words) = line.strip_prefix("    ///") {
                documentation.push(words.trim().to_string());
                continue;
            }
            if let Some(row) = Self::row(line, &documentation.join(" ")) {
                rows.push(row);
            }
            documentation.clear();
        }
        rows
    }

    /// The lines of a module, a declaration the formatter wrapped at its `where` made one line again, up to its `;`.
    fn whole_declarations<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<String> {
        let mut whole: Vec<String> = Vec::new();
        let mut open = false;
        for line in lines {
            match whole.last_mut() {
                Some(declaration) if open => {
                    declaration.push(' ');
                    declaration.push_str(line.trim());
                }
                _ => whole.push(line.to_string()),
            }
            let opens_a_condition = line.starts_with("    ") && !line.trim_start().starts_with("//") && line.contains(" where ");
            open = (open || opens_a_condition) && !line.ends_with(';');
        }
        whole
    }

    /// The row of the param declared on `line` with the text `documentation`, or `None` when the line declares none.
    fn row(line: &str, documentation: &str) -> Option<String> {
        let declaration = line.strip_prefix("    ")?.strip_suffix(';')?;
        let (name, rest) = declaration.split_once(": ")?;
        let named = name.starts_with(|character: char| character.is_ascii_lowercase() || character == '_') && name.chars().all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_');
        if !named {
            return None;
        }
        let declared = rest.split(" where ").next().unwrap_or(rest);
        let (kind, default) = match declared.split_once(" = ") {
            Some((kind, default)) => (kind, format!("<code>{}</code>", Self::escape(default))),
            None => (declared, "—".to_string()),
        };
        Some(format!("<tr><td><code>{name}</code></td><td><code>{}</code></td><td>{default}</td><td>{}</td></tr>", Self::escape(kind), Self::code_spans(&Self::escape(documentation))))
    }

    /// `text` with `&`, `<` and `>` written as the Book's entities.
    fn escape(text: &str) -> String {
        text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    }

    /// `text` with each pair of backticks made a `<code>` element.
    fn code_spans(text: &str) -> String {
        let mut spans = String::new();
        for (index, part) in text.split('`').enumerate() {
            if index > 0 {
                spans.push_str(if index % 2 == 1 { "<code>" } else { "</code>" });
            }
            spans.push_str(part);
        }
        spans
    }

    /// The body rows of the Book's table opened by `<table data-params="<module>">`.
    fn book_rows(module: &str) -> Vec<String> {
        BookTable::rows(&format!("<table data-params=\"{module}\">"))
    }
}

/// A table of the Book's HTML, found by its opening tag.
struct BookTable;

impl BookTable {
    /// The lines of the table opened by `opening` that are body rows (`<tr><td>`), in order. Panics when the Book has
    /// no such table.
    fn rows(opening: &str) -> Vec<String> {
        let html = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/book/content.html")).expect("the Book is readable");
        let (_, after) = html.split_once(opening).unwrap_or_else(|| panic!("the Book has no table `{opening}`"));
        let (table, _) = after.split_once("</table>").expect("the table closes");
        table.lines().filter(|line| line.starts_with("<tr><td>")).map(str::to_string).collect()
    }

    /// The names in `<code>` in the first cell of each body row of the table opened by `opening`.
    fn first_cell_names(opening: &str) -> Vec<String> {
        let mut names = Vec::new();
        for row in Self::rows(opening) {
            let first = row.trim_start_matches("<tr><td>").split("</td>").next().unwrap_or("").to_string();
            for piece in first.split("<code>").skip(1) {
                names.push(piece.split("</code>").next().unwrap_or("").to_string());
            }
        }
        names
    }
}

/// The library's source files under `crates/piperine-language/std`.
struct LibrarySource;

impl LibrarySource {
    /// The text of `file` under `std`; panics naming the file when it cannot be read.
    fn text(file: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/piperine-language/std").join(file);
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    /// The text of the `analog for <module>` block of `file`, to the end of the file.
    fn analog_block(file: &str, module: &str) -> String {
        let text = Self::text(file);
        let opening = format!("analog for {module} {{");
        let (_, block) = text.split_once(&opening).unwrap_or_else(|| panic!("{file} has no `{opening}`"));
        block.to_string()
    }
}

#[test]
fn a_transistor_with_the_default_process_is_on_and_in_saturation() {
    // spice-bsim#1 (run): `first.msl`, one `Bsim3` with every model param at its default; spice-bsim~a29a34ba "the drain is
    // at 3.3 V and the gate at 3 V, above the threshold of the default process, so the transistor is on and in
    // saturation"; spice-bsim~9cbfde1d "The drain current is 329.9 µA, positive, flowing into the drain; the threshold is
    // below the gate's 3 V" (the values of the Run it box, spice-bsim#2, read by path: SC3); spice-bsim~2741ba80 "the defaults
    // describe a generic process with an oxide of 15 nm and a high threshold, its value"
    // (the same box closes with spice-bsim~3d397ae4 "The section on reading it back lists every value a BSIM3 transistor
    // reports", held by its table's own test below)
    let chapter = Chapter::read();
    let ran = chapter.lone("first.msl", &["spice-bsim#1"]).run(Runs::operating_point(&["m1.id", "m1.vth", "m1.gm", "m1.vdsat"])).unwrap_or_else(|failure| panic!("{failure}"));
    let current = Bench::value(&ran, "m1.id");
    let threshold = Bench::value(&ran, "m1.vth");
    assert!(current > 0.0, "the drain current flows into the drain: {current:e}");
    assert!(Stated::close(current, Stated::DEFAULT_DRAIN_CURRENT), "the stated drain current: {current:e}");
    assert!(threshold > 0.0 && threshold < 3.0, "an n-channel threshold below the gate's 3 V: {threshold}");
    assert!(Stated::close(threshold, Stated::DEFAULT_THRESHOLD), "the stated threshold: {threshold}");
    assert!(Bench::value(&ran, "m1.gm") > 0.0, "an on transistor has a positive transconductance");
    let saturation = Bench::value(&ran, "m1.vdsat");
    assert!(saturation > 0.0 && saturation < 3.3, "in saturation: the drain's 3.3 V is above vdsat {saturation}");
}

#[test]
fn the_operating_point_values_are_read_back_by_the_instance_path() {
    // spice-bsim#1 (run), the values of spice-bsim#16 read back: spice-bsim~a290fea4 "A BSIM3 transistor reports its
    // operating point as values of the instance, read by the instance's path: m1.vth for the threshold of m1" (SC3). In
    // saturation the output conductance is positive and small against the transconductance; spice-bsim~060771fe "cgg, the
    // gate's charge against its own voltage, is positive, and cgs, the gate's charge against the source voltage, is
    // negative, ..."
    let chapter = Chapter::read();
    let ran = chapter.lone("first.msl", &["spice-bsim#1"]).run(Runs::operating_point(&["m1.vth", "m1.vdsat", "m1.gm", "m1.gds", "m1.cgg", "m1.cgs", "m1.cgd"])).unwrap_or_else(|failure| panic!("{failure}"));
    let output = Bench::value(&ran, "m1.gds");
    assert!(output > 0.0 && output < Bench::value(&ran, "m1.gm"), "gds {output:e} is positive and below gm in saturation");
    assert!(Bench::value(&ran, "m1.cgg") > 0.0, "the gate's own capacitance is positive");
    assert!(Bench::value(&ran, "m1.cgs") < 0.0, "the gate's charge falls as the source voltage rises: cgs is negative");
    assert!(Bench::value(&ran, "m1.vdsat") > 0.0, "the saturation voltage is read back");
}

#[test]
fn the_card_places_through_its_alias_and_a_placement_replaces_its_threshold() {
    // spice-bsim#4 (run) with spice-bsim#3 (fragment: `cards.msl`, the `Nch` and `Pch` aliases of the test-suite card):
    // `m1` binds the sizes the card left, `m2` also replaces `vth0` with 0.6; "With the lower threshold,
    // m2 carries more current than m1 at the same bias: its value" (the Run it box spice-bsim#5)
    let chapter = Chapter::read();
    let ran = Bench::with_cards(&chapter, "bench.msl", "spice-bsim#4").run(Runs::operating_point(&["m1.id", "m2.id"])).unwrap_or_else(|failure| panic!("{failure}"));
    let card = Bench::value(&ran, "m1.id");
    let lowered = Bench::value(&ran, "m2.id");
    assert!(card > 0.0, "the card's transistor conducts at 0.9 V of gate: {card:e}");
    assert!(lowered > card, "the lower threshold carries more current: {lowered:e} against {card:e}");
    assert!(Stated::close(card, Stated::CARD_CURRENTS[0]) && Stated::close(lowered, Stated::CARD_CURRENTS[1]), "the stated currents: {card:e}, {lowered:e}");
}

#[test]
fn the_binning_function_places_the_short_and_the_long_bin() {
    // spice-bsim#6 (run): `nch(l, w)` returns the alias of the bin that holds `l` with the size bound, and the caller
    // places it; "The shorter transistor, m1, carries more current than m2 at the same bias: its value"
    let chapter = Chapter::read();
    let ran = Bench::with_cards(&chapter, "binning.msl", "spice-bsim#6").run(Runs::operating_point(&["m1.id", "m2.id"])).unwrap_or_else(|failure| panic!("{failure}"));
    let short = Bench::value(&ran, "m1.id");
    let long = Bench::value(&ran, "m2.id");
    assert!(long > 0.0, "the long bin conducts: {long:e}");
    assert!(short > long, "the short bin carries more current: {short:e} against {long:e}");
    assert!(Stated::close(short, Stated::BIN_CURRENTS[0]) && Stated::close(long, Stated::BIN_CURRENTS[1]), "the stated currents: {short:e}, {long:e}");
}

#[test]
fn the_slow_corner_carries_least_and_the_fast_corner_most() {
    // spice-bsim#7 (run): two corners, each an alias of the typical alias; "At the same bias the slow
    // transistor carries the least current and the fast one the most: its value"
    let chapter = Chapter::read();
    let ran = Bench::with_cards(&chapter, "corners.msl", "spice-bsim#7").run(Runs::operating_point(&["typical.id", "slow.id", "fast.id"])).unwrap_or_else(|failure| panic!("{failure}"));
    let typical = Bench::value(&ran, "typical.id");
    let slow = Bench::value(&ran, "slow.id");
    let fast = Bench::value(&ran, "fast.id");
    assert!(slow > 0.0 && slow < typical && typical < fast, "slow {slow:e} < typical {typical:e} < fast {fast:e}");
    for (value, stated) in [slow, typical, fast].into_iter().zip(Stated::CORNER_CURRENTS) {
        assert!(Stated::close(value, stated), "the stated corner current: {value:e}");
    }
}

#[test]
fn a_threshold_offset_and_a_lower_mobility_lower_the_current() {
    // spice-bsim#8 (run): `m2` carries `delvto: 5m` and `mulu0: 0.98`; "... m2 carries less current than m1: its value"
    let chapter = Chapter::read();
    let ran = Bench::with_cards(&chapter, "mismatch.msl", "spice-bsim#8").run(Runs::operating_point(&["m1.id", "m2.id"])).unwrap_or_else(|failure| panic!("{failure}"));
    let matched = Bench::value(&ran, "m1.id");
    let offset = Bench::value(&ran, "m2.id");
    assert!(offset > 0.0 && offset < matched, "the offset transistor carries less: {offset:e} against {matched:e}");
    assert!(Stated::close(matched, Stated::MISMATCH_CURRENTS[0]) && Stated::close(offset, Stated::MISMATCH_CURRENTS[1]), "the stated currents: {matched:e}, {offset:e}");
}

#[test]
fn the_selectors_choose_their_equations() {
    // spice-bsim#9 (run): `mobmod: 3`, `capmod: 2`, `noimod: 2` set at the placement; the transistor runs and conducts
    let chapter = Chapter::read();
    let ran = chapter.lone("selectors.msl", &["spice-bsim#9"]).run(Runs::operating_point(&["m1.id"])).unwrap_or_else(|failure| panic!("{failure}"));
    assert!(Bench::value(&ran, "m1.id") > 0.0, "the transistor conducts under the third mobility model");
}

#[test]
fn an_undefined_charge_model_is_refused_by_its_where() {
    // spice-bsim#10 (refused): `capmod: 4`; spice-bsim~0822492a "Where ngspice has no branch for a value and would compute with
    // values it never set, the selector refuses the value by its where." and spice-bsim~aa56a6e6 "The run stops with E0317, the code of a param value that
    // fails its where, and names Top.m1.capmod and the value 4"
    let chapter = Chapter::read();
    let model = chapter.lone("refused.msl", &["spice-bsim#10"]);
    let message = Refused::message();
    assert!(message.contains("Top.m1.capmod") && message.contains('4'), "the message names the param and the value: {message}");
    Refusal::expect(model.run(Runs::operating_point(&[])), "spice-bsim#10", "E0317", message);
}

#[test]
fn each_earlier_release_places_with_its_defaults() {
    // spice-bsim#11 (run): `Bsim3V32` at its revision 3.2.2, `Bsim3V1` and `Bsim3V0`, each with every model param at its
    // default, at one bias; each conducts
    let chapter = Chapter::read();
    let ran = chapter.lone("versions.msl", &["spice-bsim#11"]).run(Runs::operating_point(&["m32.id", "m31.id", "m30.id"])).unwrap_or_else(|failure| panic!("{failure}"));
    for release in ["m32", "m31", "m30"] {
        let current = Bench::value(&ran, &format!("{release}.id"));
        assert!(current > 0.0, "{release} conducts at 3 V of gate: {current:e}");
    }
}

#[test]
fn the_ring_oscillates_with_a_steady_period() {
    // spice-bsim#12 (run): the ring of three inverters of the card (the Run it box spice-bsim#13); "The rise stream writes
    // one record each time n1 rises through half the supply" and spice-bsim~a98d5ac2 "After the first cycle the records
    // come at a steady spacing: that spacing is the period, its value"
    let chapter = Chapter::read();
    let ran = Bench::with_cards(&chapter, "ring.msl", "spice-bsim#12").run(Runs::ring()).unwrap_or_else(|failure| panic!("{failure}"));
    let periods = Ring::periods(&ran);
    assert!(periods.len() >= Ring::minimum_periods(), "the ring oscillates over 5 ns: {periods:?}");
    let last = periods[periods.len() - 1];
    let before = periods[periods.len() - 2];
    assert!(((last - before) / last).abs() < Ring::STEADY_SPREAD, "a steady period: {before:e} then {last:e}");
    assert!(Stated::close(last, Stated::RING_PERIODS[0]), "the stated period: {last:e}");
}

#[test]
fn a_heavier_load_lengthens_the_period() {
    // spice-bsim#12 with its three loads at 20 fF: spice-bsim~0a745432 "Change the three loads to c: 20f and the period
    // grows, to its value: each stage has more charge to move"
    let chapter = Chapter::read();
    let listing = chapter.text("spice-bsim#12");
    let heavier = listing.replace("{ c: 10f }", "{ c: 20f }");
    assert_eq!(heavier.matches("{ c: 20f }").count(), 3, "the three loads are replaced");
    let light = Bench::with_cards(&chapter, "ring.msl", "spice-bsim#12").run(Runs::ring()).unwrap_or_else(|failure| panic!("{failure}"));
    let heavy = Bench::written_with_cards(&chapter, "ring.msl", &heavier).run(Runs::ring()).unwrap_or_else(|failure| panic!("{failure}"));
    assert!(Ring::last_period(&heavy) > Ring::last_period(&light), "20 fF loads oscillate slower than 10 fF ones");
    assert!(Stated::close(Ring::last_period(&heavy), Stated::RING_PERIODS[1]), "the stated period with 20 fF loads");
}

#[test]
fn the_gm_over_id_ratio_is_highest_in_weak_inversion() {
    // spice-bsim#14 (run), swept as spice-bsim#15 asks: spice-bsim~faa86979 "it is highest in weak inversion, where the
    // current is exponential in the gate voltage and gm/id reaches 1 / (n·Vt). As the gate voltage rises into strong
    // inversion it falls"; and spice-bsim~0bf48cf3 "The ratio is flat and high at the low gate voltages, its value,
    // and falls once the gate passes the threshold". The slope factor n is at least 1, so the ratio never passes 1 / Vt at 27 °C
    let chapter = Chapter::read();
    let ran = Bench::with_cards(&chapter, "gmid.msl", "spice-bsim#14").run(Runs::gate_sweep()).unwrap_or_else(|failure| panic!("{failure}"));
    assert!(ran.table.rows.len() >= 36, "one row per 50 mV from 0 to 1.8 V: {} rows", ran.table.rows.len());
    let ratios: Vec<f64> = (0..ran.table.rows.len()).map(|row| ran.real(row, "Top.m1.gm") / ran.real(row, "Top.m1.id")).collect();
    let thermal_voltage = 1.380649e-23 * 300.15 / 1.602176634e-19;
    for (row, ratio) in ratios.iter().enumerate() {
        assert!(*ratio > 0.0 && *ratio < 1.0 / thermal_voltage, "row {row}: gm/id {ratio} lies between 0 and 1/Vt");
    }
    assert!(ratios[6] > ratios[30], "gm/id at 0.3 V ({}) above gm/id at 1.5 V ({})", ratios[6], ratios[30]);
    let ends = [ratios[0], ratios[ratios.len() - 1]];
    assert!(Stated::close(ends[0], Stated::GM_OVER_ID_ENDS[0]) && Stated::close(ends[1], Stated::GM_OVER_ID_ENDS[1]), "the stated gm/id at 0 V and 1.8 V: {ends:?}");
    for row in GateSweep::strong_inversion_row()..ratios.len() - 1 {
        assert!(ratios[row + 1] < ratios[row], "gm/id falls in strong inversion: row {row} {} then {}", ratios[row], ratios[row + 1]);
    }
}

#[test]
fn the_table_of_reported_values_is_every_operating_point_variable_of_bsim3() {
    // spice-bsim~3d397ae4 "The section on reading it back lists every value a BSIM3 transistor reports": the names of the
    // table `data-reported="Bsim3"` are the 30 quantities of ngspice's `b3ask.c` (the interface page of the family), each a
    // named `let` at the top of `analog for Bsim3` (an operating-point variable, spec §11 rule 6)
    let names = BookTable::first_cell_names("<table data-reported=\"Bsim3\">");
    let mut sorted = names.clone();
    sorted.sort();
    let mut expected = ["gmbs", "gm", "gds", "vdsat", "vth", "id", "vbs", "vgs", "vds", "ibd", "ibs", "gbd", "gbs", "qb", "cqb", "qg", "cqg", "qd", "cqd", "cgg", "cgd", "cgs", "cdg", "cdd", "cds", "cbg", "cbd", "cbs", "capbd", "capbs"].map(str::to_string).to_vec();
    expected.sort();
    assert_eq!(sorted, expected, "the table names every reported quantity once");
    let block = LibrarySource::analog_block("spice/bsim/bsim3.msl", "Bsim3");
    for name in &names {
        assert!(block.contains(&format!("\n    let {name} = ")), "`{name}` is a named let at the top of the analog block");
    }
}

#[test]
fn the_noise_sources_have_the_names_the_book_gives() {
    // spice-bsim~b35f5851 "The noise analysis reports each source of a transistor by its name: rd and rs, the thermal noise
    // of the drain and source resistances; id, the thermal noise of the channel; and 1overf, its flicker noise": each name
    // is the name of a noise contribution of `analog for Bsim3`
    let block = LibrarySource::analog_block("spice/bsim/bsim3.msl", "Bsim3");
    for (name, source) in [("rd", "white_noise("), ("rs", "white_noise("), ("id", "white_noise("), ("1overf", "noise(")] {
        let named = format!("\"{name}\"");
        assert!(block.contains(&named), "a noise source named {named}");
        assert!(block.contains(source), "the block writes `{source}`");
    }
}

#[test]
fn the_reference_table_of_bsim3_equals_the_texts_of_the_library() {
    // The table `data-params="Bsim3"` of the reference chapter (`spice-reference`), which the chapter points at: row for
    // row what the module's declarations and `///` texts make, so the Book cannot drift from the source
    let library = ParamReference::library_rows("spice/bsim/bsim3.msl", "Bsim3");
    let book = ParamReference::book_rows("Bsim3");
    assert!(library.len() > 400, "the module declares its params: {}", library.len());
    for (index, (printed, made)) in book.iter().zip(&library).enumerate() {
        assert_eq!(printed, made, "row {} of the reference table", index + 1);
    }
    assert_eq!(book.len(), library.len(), "one row per param");
}

#[test]
fn the_chapter_uses_no_refused_phrase_and_names_no_manual() {
    // The chapter is self-contained and respectful: no phrase of the Book's list (`ListingGuard::PHRASES`), and nothing
    // said "as in ngspice" or left to another simulator's manual
    let book = Book::read();
    let refused: Vec<&str> = ListingGuard::PHRASES.iter().copied().chain(["as in ngspice", "ngspice manual", "ngspice's manual", "see the manual"]).collect();
    let mut found = Vec::new();
    for sentence in book.sentences("spice-bsim") {
        let lower = sentence.text().to_lowercase();
        found.extend(refused.iter().filter(|phrase| lower.contains(**phrase)).map(|phrase| format!("\"{phrase}\" in: {}", sentence.text())));
    }
    for block in book.blocks().iter().filter(|block| block.id().chapter == "spice-bsim") {
        let lower = block.text().to_lowercase();
        found.extend(refused.iter().filter(|phrase| lower.contains(**phrase)).map(|phrase| format!("\"{phrase}\" in {}", block.id())));
    }
    assert!(found.is_empty(), "the chapter says:\n  {}", found.join("\n  "));
}
