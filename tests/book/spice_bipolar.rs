//! Scope: chapter 24 of the Book, "Bipolar transistors", the first chapter of Part 3, the SPICE model library: the
//! sections on VBIC, HICUM level 2 and self-heating (`spice-models` phase 13). Each listing runs through `piperine::` and
//! each value the text states is asserted: the two transistors at their defaults (the collector current, the gain and
//! the transconductance, whose hand derivation the text gives), the VBIC card in a common-emitter stage and in saturation, the
//! HICUM card's transit frequency against the bias, and the three transistors of the self-heating listing. The two
//! reference tables are held to the library's own `///` texts (`std/spice/bipolar/vbic.msl`, `hicum2.msl`): a param, a
//! type, a default or a meaning that differs fails the test. Every number the text states comes from a run: until the
//! listings run, the text marks it `TODO(run: ...)` and its expected value here is a `NAN` constant whose doc says
//! `TODO(run)`, so the test fails until a run fills both in. Each test opens with the inventory ids it holds, from
//! `tests/book/inventory.tsv`.

use std::path::Path;

use crate::support;

use piperine::{RequestOverrides, TableCell};
use piperine_language::pom::{Design, Reflect};
use support::chapter::Chapter;
use support::model::Ran;

/// The runs the chapter's command boxes make, as host overrides.
struct Runs;

impl Runs {
    /// An operating point of the top `top` that prints `prints` (node names and operating-point variables).
    fn operating_point(top: &str, prints: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some("op".to_string()), top: Some(top.to_string()), print: prints.iter().map(|print| print.to_string()).collect(), ..RequestOverrides::default() }
    }

    /// `--analysis ac --from 1e3 --to 1e10 --per-decade 10 --print c` of the top `CommonEmitter`.
    fn common_emitter_sweep() -> RequestOverrides {
        RequestOverrides {
            analysis: Some("ac".to_string()),
            top: Some("CommonEmitter".to_string()),
            from: Some(1e3),
            to: Some(1e10),
            per_decade: Some(10),
            print: vec!["c".to_string()],
            ..RequestOverrides::default()
        }
    }

    /// `--analysis dc --sweep vbe --from 0.7 --to 1.05 --step 0.025 --print q1.ic_ --print q1.gmi --print q1.cpii --print
    /// q1.cpix --print q1.cmui --print q1.cmux` of `TransitFrequency`.
    fn transit_frequency_sweep() -> RequestOverrides {
        RequestOverrides {
            analysis: Some("dc".to_string()),
            top: Some("TransitFrequency".to_string()),
            sweep: Some("vbe".to_string()),
            from: Some(0.7),
            to: Some(1.05),
            step: Some(0.025),
            print: ["q1.ic_", "q1.gmi", "q1.cpii", "q1.cpix", "q1.cmui", "q1.cmux"].map(str::to_string).to_vec(),
            ..RequestOverrides::default()
        }
    }
}

/// The numbers the text works out by hand from the defaults of the two models.
struct HandValues;

impl HandValues {
    /// The thermal voltage `k T / q` at 27 °C with the constants the VBIC code writes as literals, V.
    const VBIC_THERMAL_VOLTAGE: f64 = 1.380662e-23 * 300.15 / 1.602189e-19;

    /// The thermal voltage at 27 °C with ngspice's `CONSTboltz` and `CHARGE`, which HICUM reads, V.
    const HICUM_THERMAL_VOLTAGE: f64 = 1.38064852e-23 * 300.15 / 1.6021766208e-19;

    /// The default transport saturation current of both models: VBIC's `is`, HICUM's `c10 / qp0`, A.
    const SATURATION_CURRENT: f64 = 1e-16;

    /// The base voltage of the two placing listings, V.
    const BASE_VOLTAGE: f64 = 0.7;

    /// The collector current the text states for VBIC at its defaults, A. TODO(run): take from `q1.ic` of `vbic_bias.msl`
    /// (bipolar#1) once it runs.
    const STATED_COLLECTOR_CURRENT: f64 = f64::NAN;

    /// The transconductance the text states for VBIC at its defaults, S. TODO(run): take from `q1.gm` of `vbic_bias.msl`
    /// (bipolar#1) once it runs.
    const STATED_TRANSCONDUCTANCE: f64 = f64::NAN;

    /// The current gain the text states for VBIC at its defaults. TODO(run): take from `q1.beta` of `vbic_bias.msl`
    /// (bipolar#1) once it runs.
    const STATED_GAIN: f64 = f64::NAN;

    /// The collector current the text states for HICUM at its defaults, A. TODO(run): take from `q1.ic_` of
    /// `hicum_bias.msl` (bipolar#11) once it runs.
    const STATED_HICUM_COLLECTOR_CURRENT: f64 = f64::NAN;

    /// The current gain the text states for HICUM at its defaults. TODO(run): take from `q1.betadc` of `hicum_bias.msl`
    /// (bipolar#11) once it runs.
    const STATED_HICUM_GAIN: f64 = f64::NAN;

    /// The internal transconductance the text states for HICUM at its defaults, S. TODO(run): take from `q1.gmi` of
    /// `hicum_bias.msl` (bipolar#11) once it runs.
    const STATED_HICUM_TRANSCONDUCTANCE: f64 = f64::NAN;

    /// How close HICUM's collector current and gain at the defaults come to the hand values `c10 / qp0 · exp(vbe / vt)`
    /// and `c10 / (qp0 · ibeis)`: the hole charge is close to `qp0`, not equal to it (ngspice-47 differs from the hand
    /// values by 1.3e-3), so the bound holds the three digits the text derives.
    const HICUM_HAND_CLOSENESS: f64 = 2e-3;

    /// The ideal transport current `is · exp(vbe / vt)` at the thermal voltage `thermal`.
    fn ideal_current(thermal: f64) -> f64 {
        Self::SATURATION_CURRENT * (Self::BASE_VOLTAGE / thermal).exp()
    }

    /// Whether `value` is within `relative` of `expected`.
    fn close(value: f64, expected: f64, relative: f64) -> bool {
        (value - expected).abs() <= relative * expected.abs()
    }
}

/// The values the text states for the card listings, each read from a run of its listing.
struct RunValues;

impl RunValues {
    /// The collector voltage of `CommonEmitter` at its operating point, V. TODO(run): take from `c` of the operating point
    /// of `vbic_card.msl` (bipolar#7) once it runs.
    const COMMON_EMITTER_COLLECTOR: f64 = f64::NAN;

    /// The low-frequency gain of `CommonEmitter` over `gm` times its 1 kOhm load. TODO(run): take from the first row of
    /// `mag(CommonEmitter.c)` of the AC sweep of `vbic_card.msl` (bipolar#7) over `q1.gm` times 1 kOhm, once it runs.
    const GAIN_OVER_GM_LOAD: f64 = f64::NAN;

    /// The substrate current of the forward transistor of `Saturation`, A. TODO(run): take from `active.is_` of the
    /// operating point of `vbic_card.msl` (bipolar#7) once it runs.
    const FORWARD_SUBSTRATE_CURRENT: f64 = f64::NAN;

    /// The substrate current of the saturated transistor of `Saturation`, A. TODO(run): take from `deep.is_` of the
    /// operating point of `vbic_card.msl` (bipolar#7) once it runs.
    const SATURATED_SUBSTRATE_CURRENT: f64 = f64::NAN;

    /// The rise of the thermal node `junction` of `Heating`, K. TODO(run): take from `junction` of the operating point of
    /// `heating.msl` (bipolar#17) once it runs.
    const SELF_HEATING_RISE: f64 = f64::NAN;

    /// The self-heating rise of the HICUM transistor `inside` of `Heating`, K. TODO(run): take from `inside.dtsh` of the
    /// operating point of `heating.msl` (bipolar#17) once it runs.
    const HICUM_SELF_HEATING_RISE: f64 = f64::NAN;

    /// The collector current of `warm` over that of `cool` in `Heating`. TODO(run): take from `warm.ic` over `cool.ic` of
    /// the operating point of `heating.msl` (bipolar#17) once it runs.
    const WARM_OVER_COOL: f64 = f64::NAN;

    /// The relative closeness a value read from a run holds to the value the text states, which the text gives to the
    /// digits it prints. TODO(run): set to the precision of the numbers written in the text once they are written.
    const STATED_PRECISION: f64 = f64::NAN;
}

/// The transit frequency of the HICUM card against the bias, formed from the sweep's columns as the text forms it.
struct TransitPeak;

impl TransitPeak {
    /// The row of the sweep (25 mV a row from 0.7 V) at which `gmi / (2π · (cpii + cpix + cmui + cmux))` is highest.
    /// TODO(run): take from the sweep of `hicum_card.msl` (bipolar#13) once it runs; the text's `TODO(run: ...)` says
    /// whether the peak is inside the sweep.
    const ROW: Option<usize> = None;

    /// The row of the peak; panics while the constant is not yet taken from a run.
    fn row() -> usize {
        Self::ROW.unwrap_or_else(|| panic!("TODO(run): TransitPeak::ROW is taken from a run of bipolar#13"))
    }

    /// `gmi / (2π · (cpii + cpix + cmui + cmux))` at row `row` of the sweep `ran`, Hz.
    fn transit_frequency(ran: &Ran, row: usize) -> f64 {
        let capacitance: f64 = ["cpii", "cpix", "cmui", "cmux"].iter().map(|name| ran.real(row, &format!("TransitFrequency.q1.{name}"))).sum();
        ran.real(row, "TransitFrequency.q1.gmi") / (2.0 * std::f64::consts::PI * capacitance)
    }
}

/// The value of the row `name` of an operating point `ran` of the top `top`: a node or an operating-point variable.
struct Point;

impl Point {
    /// `top.name` of the operating point.
    fn read(ran: &Ran, top: &str, name: &str) -> f64 {
        ran.signal(&format!("{top}.{name}"))
    }
}

/// A reference table of the chapter, `<table data-generated="std::spice::bipolar::<Module>">`, against the params of
/// the module as the library declares them.
struct GeneratedTable;

impl GeneratedTable {
    /// The cell a param without a default shows.
    const NO_DEFAULT: &'static str = "—";

    /// The Book's HTML.
    fn book() -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/book/content.html");
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    /// The rows of the generated table of `module`, each as its four cells in plain text. Panics naming the module when
    /// the Book has no such table.
    fn rows_in_book(html: &str, module: &str) -> Vec<Vec<String>> {
        let opening = format!("<table data-generated=\"std::spice::bipolar::{module}\">");
        let start = html.find(&opening).unwrap_or_else(|| panic!("the Book has no generated table of `{module}`"));
        let table = html[start..].split_once("</table>").map_or("", |(table, _)| table);
        table.lines().filter(|line| line.starts_with("<tr><td>")).map(|line| line.split("</td>").filter(|cell| !cell.starts_with("</tr>")).map(Self::plain).collect()).collect()
    }

    /// `html` with its tags removed, the five entities of the Book decoded and the whitespace collapsed.
    fn plain(html: &str) -> String {
        let mut text = String::new();
        let mut in_tag = false;
        for character in html.chars() {
            match character {
                '<' => in_tag = true,
                '>' => in_tag = false,
                _ if !in_tag => text.push(character),
                _ => {}
            }
        }
        let decoded = text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
        decoded.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The library with the four modules of the chapter reached.
    fn library() -> Design {
        Design::builder().source("top.msl", "use std::spice::bipolar::{Hicum2, Hicum2SelfHeating, Vbic, VbicSelfHeating};\n").build()
    }

    /// The rows the params of `std::spice::bipolar::<file>::<module>` give: name, type, default (or `—`), and the
    /// `///` text with its backticks removed.
    fn rows_of_library(design: &Design, file: &str, module: &str) -> Vec<Vec<String>> {
        let path = format!("spice::bipolar::{file}::{module}");
        let found = design.std_crate().find(&path).and_then(|declaration| declaration.as_module()).unwrap_or_else(|| panic!("the library has no module `{path}`"));
        let collapse = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        found
            .params()
            .into_iter()
            .map(|param| {
                let documentation: Vec<String> = param.docs().iter().filter(|doc| !doc.inner).map(|doc| doc.text.trim().to_string()).collect();
                let default = param.default().map_or_else(|| Self::NO_DEFAULT.to_string(), |value| collapse(&value.text().to_string()));
                vec![param.name().expect("a param has a name").to_string(), collapse(&param.value_type().text().to_string()), default, collapse(&documentation.join(" ").replace('`', ""))]
            })
            .collect()
    }
}

#[test]
fn vbic_at_its_defaults_carries_the_ideal_transport_current_with_a_gain_of_100() {
    // bipolar#1 (run): `VbicBias`, a `Vbic` with every param at its default, base at 0.7 V, collector at 2 V; the
    // command of bipolar#2 prints `q1.ic`, `q1.ib`, `q1.beta`, and that of bipolar#9 `q1.gm`.
    // bipolar~e95d9413 "Two sources hold the base at 0.7 V and the collector at 2 V; ...";
    // bipolar~cba3b066 "The collector current is TODO(run: ...) and the base current TODO(run: ...), so beta is TODO(run: ...).";
    // bipolar~6a779214 "... the collector current is the ideal transport current, is · exp(vbe / vt): the default is of
    // 10−16 A times exp(0.7 / 0.025865), where 0.025865 V is the thermal voltage k·T/q at 27 °C.";
    // bipolar~258710ca "The base current is the same exponential with ibei, 10−18 A, in place of is.";
    // bipolar~530560e5 "On the first listing, q1.gm is TODO(run: ...): the collector current divided by the thermal voltage, ..."
    let chapter = Chapter::read();
    let model = chapter.lone("vbic_bias.msl", &["bipolar#1"]);
    let ran = model.run(Runs::operating_point("VbicBias", &["b", "c", "q1.ic", "q1.ib", "q1.beta", "q1.gm"])).unwrap_or_else(|failure| panic!("{failure}"));
    assert!(HandValues::close(Point::read(&ran, "VbicBias", "b"), 0.7, 1e-9), "the base is held at 0.7 V");
    assert!(HandValues::close(Point::read(&ran, "VbicBias", "c"), 2.0, 1e-9), "the collector is held at 2 V");
    let thermal = HandValues::VBIC_THERMAL_VOLTAGE;
    assert!(HandValues::close(thermal, 0.025865, 1e-4), "the thermal voltage the text states: {thermal}");
    let collector = Point::read(&ran, "VbicBias", "q1.ic");
    let base = Point::read(&ran, "VbicBias", "q1.ib");
    assert!(HandValues::close(collector, HandValues::ideal_current(thermal), 1e-3), "is · exp(vbe / vt): {collector:e}");
    assert!(HandValues::close(collector, HandValues::STATED_COLLECTOR_CURRENT, RunValues::STATED_PRECISION), "the stated collector current: {collector:e}");
    assert!(HandValues::close(base, 1e-18 * (HandValues::BASE_VOLTAGE / thermal).exp(), 1e-3), "ibei · exp(vbe / vt): {base:e}");
    let gain = Point::read(&ran, "VbicBias", "q1.beta");
    assert!(HandValues::close(gain, 1e-16 / 1e-18, 1e-3), "beta is is / ibei: {gain}");
    assert!(HandValues::close(gain, HandValues::STATED_GAIN, RunValues::STATED_PRECISION), "the stated gain: {gain}");
    let transconductance = Point::read(&ran, "VbicBias", "q1.gm");
    assert!(HandValues::close(transconductance, collector / thermal, 1e-3), "gm is ic / vt: {transconductance:e}");
    assert!(HandValues::close(transconductance, HandValues::STATED_TRANSCONDUCTANCE, RunValues::STATED_PRECISION), "the stated gm: {transconductance:e}");
}

#[test]
fn the_vbic_card_amplifies_by_nearly_gm_times_its_load_and_feeds_the_substrate_in_saturation() {
    // bipolar#3, bipolar#5 and bipolar#7 (run): the file `vbic_card.msl` the Book assembles, the alias `Npn` and the two
    // tops `CommonEmitter` and `Saturation`; the commands of bipolar#6 and bipolar#8.
    // bipolar~b5dd719b "The card's transistor amplifies between a 1 kΩ load and a 5 V supply, its base held at 0.75 V ...";
    // bipolar~bbdfbd5a "At the operating point, the collector sits at TODO(run: ...), between the supply and the base, ...";
    // bipolar~be1f8d9f "... the magnitude of c at low frequency is the voltage gain, and it comes out at TODO(run: ...) of
    // gm times the 1 kΩ load ...";
    // bipolar~b3240d03 "Two copies of the card share one base voltage; one has its collector at 3 V, in the forward
    // region, the other at 0.1 V, saturated, ...";
    // bipolar~b6ab3429 "The substrate current is_ of the forward transistor is a leakage, TODO(run: ...)."; bipolar~c1e8e4dd
    // "In saturation it is TODO(run: ...), larger by a factor of TODO(run: ...): ..."
    let chapter = Chapter::read();
    let model = chapter.marked("vbic_card.msl", "bipolar#7");
    let point = model.run(Runs::operating_point("CommonEmitter", &["supply", "b", "c", "q1.ic", "q1.gm"])).unwrap_or_else(|failure| panic!("{failure}"));
    assert!(HandValues::close(Point::read(&point, "CommonEmitter", "supply"), 5.0, 1e-9), "a 5 V supply");
    assert!(HandValues::close(Point::read(&point, "CommonEmitter", "b"), 0.75, 1e-9), "the base held at 0.75 V");
    let collector = Point::read(&point, "CommonEmitter", "c");
    assert!(collector > 0.75 && collector < 5.0, "the collector sits between the supply and the base: {collector}");
    assert!(HandValues::close(collector, RunValues::COMMON_EMITTER_COLLECTOR, RunValues::STATED_PRECISION), "the stated collector voltage: {collector}");
    let transconductance = Point::read(&point, "CommonEmitter", "q1.gm");
    let sweep = model.run(Runs::common_emitter_sweep()).unwrap_or_else(|failure| panic!("{failure}"));
    let gain = match sweep.cell(0, "mag(CommonEmitter.c)") {
        TableCell::Real(magnitude) => *magnitude,
        other => panic!("a magnitude: {other:?}"),
    };
    let ratio = gain / (transconductance * 1e3);
    assert!(HandValues::close(ratio, RunValues::GAIN_OVER_GM_LOAD, RunValues::STATED_PRECISION), "the stated share of gm times the 1 kOhm load: gain {gain}, gm {transconductance:e}");
    let last = sweep.table.rows.len() - 1;
    let rolled_off = match sweep.cell(last, "mag(CommonEmitter.c)") {
        TableCell::Real(magnitude) => *magnitude,
        other => panic!("a magnitude: {other:?}"),
    };
    assert!(rolled_off < gain, "the gain rolls off at high frequency: {rolled_off} against {gain}");
    let saturation = model.run(Runs::operating_point("Saturation", &["high", "low", "active.is_", "deep.is_"])).unwrap_or_else(|failure| panic!("{failure}"));
    assert!(HandValues::close(Point::read(&saturation, "Saturation", "high"), 3.0, 1e-9), "the forward collector at 3 V");
    assert!(HandValues::close(Point::read(&saturation, "Saturation", "low"), 0.1, 1e-9), "the saturated collector at 0.1 V");
    let forward = Point::read(&saturation, "Saturation", "active.is_").abs();
    let saturated = Point::read(&saturation, "Saturation", "deep.is_").abs();
    assert!(HandValues::close(forward, RunValues::FORWARD_SUBSTRATE_CURRENT, RunValues::STATED_PRECISION), "the stated forward leakage: {forward:e}");
    assert!(HandValues::close(saturated, RunValues::SATURATED_SUBSTRATE_CURRENT, RunValues::STATED_PRECISION), "the stated saturated current: {saturated:e}");
    assert!(saturated > forward, "larger in saturation: {saturated:e} against {forward:e}");
}

#[test]
fn hicum_at_its_defaults_gives_the_same_current_and_gain_as_vbic() {
    // bipolar#11 (run): `HicumBias`, a `Hicum2` with every param at its default, biased as `VbicBias`; the commands of
    // bipolar#12 and bipolar#15.
    // bipolar~28510001 "The answer is TODO(run: ...) of collector current and a current gain of TODO(run: ...), close to
    // VBIC's at its defaults but not equal to it."; bipolar~4bba2124 "At low current every charge but qp0 is small, so the
    // transfer current is close to c10 / qp0 · exp(vbe / vt), and the defaults c10 of 2·10−30 A²s and qp0 of 2·10−14 C make
    // c10 / qp0 10−16 A, ..."; bipolar~c63769df "The base current has ibeis, 10−18 A, as its saturation current, and the gain is
    // again close to the ratio."; bipolar~7f08ff69 "On the placing listing, q1.gmi is TODO(run: ...): close to the collector
    // current over the thermal voltage, as for VBIC, but below it, ..."
    let chapter = Chapter::read();
    let model = chapter.lone("hicum_bias.msl", &["bipolar#11"]);
    let ran = model.run(Runs::operating_point("HicumBias", &["q1.ic_", "q1.ib", "q1.betadc", "q1.gmi", "q1.it"])).unwrap_or_else(|failure| panic!("{failure}"));
    let thermal = HandValues::HICUM_THERMAL_VOLTAGE;
    let collector = Point::read(&ran, "HicumBias", "q1.ic_");
    assert!(HandValues::close(collector, HandValues::ideal_current(thermal), HandValues::HICUM_HAND_CLOSENESS), "close to c10 / qp0 · exp(vbe / vt): {collector:e}");
    assert!(HandValues::close(collector, HandValues::STATED_HICUM_COLLECTOR_CURRENT, RunValues::STATED_PRECISION), "the stated collector current: {collector:e}");
    assert!(HandValues::close(Point::read(&ran, "HicumBias", "q1.ib"), 1e-18 * (HandValues::BASE_VOLTAGE / thermal).exp(), 1e-3), "ibeis · exp(vbe / vt)");
    let gain = Point::read(&ran, "HicumBias", "q1.betadc");
    assert!(HandValues::close(gain, 2e-30 / (2e-14 * 1e-18), HandValues::HICUM_HAND_CLOSENESS), "close to c10 / (qp0 · ibeis): {gain}");
    assert!(HandValues::close(gain, HandValues::STATED_HICUM_GAIN, RunValues::STATED_PRECISION), "the stated gain: {gain}");
    let transconductance = Point::read(&ran, "HicumBias", "q1.gmi");
    assert!(transconductance > 0.0 && transconductance < collector / thermal, "gmi is below ic / vt: {transconductance:e}");
    assert!(HandValues::close(transconductance, HandValues::STATED_HICUM_TRANSCONDUCTANCE, RunValues::STATED_PRECISION), "the stated gmi: {transconductance:e}");
}

#[test]
fn the_hicum_card_transit_frequency_rises_peaks_and_falls_against_the_bias() {
    // bipolar#13 (run): `hicum_card.msl`, the alias `QaNpn` and the top `TransitFrequency`, swept as bipolar#14 does.
    // bipolar~afb5ca5a "For a small signal it is the transconductance over 2π times the capacitance the base must charge,
    // gmi / (2π · (cpii + cpix + cmui + cmux)), ..."; bipolar~4fe86334 "On this card the run gives TODO(run: ...)."
    let chapter = Chapter::read();
    let ran = chapter.marked("hicum_card.msl", "bipolar#13").run(Runs::transit_frequency_sweep()).unwrap_or_else(|failure| panic!("{failure}"));
    let points = ran.table.rows.len();
    assert_eq!(points, 15, "0.7 V to 1.05 V by 25 mV");
    let currents: Vec<f64> = (0..points).map(|row| ran.real(row, "TransitFrequency.q1.ic_")).collect();
    let frequencies: Vec<f64> = (0..points).map(|row| TransitPeak::transit_frequency(&ran, row)).collect();
    assert!(currents.windows(2).all(|pair| pair[1] > pair[0]), "the collector current grows with the base voltage: {currents:?}");
    let peak = frequencies.iter().enumerate().max_by(|left, right| left.1.total_cmp(right.1)).map(|(at, _)| at).expect("a sweep has points");
    assert_eq!(peak, TransitPeak::row(), "the transit frequency peaks at the row the text states: {frequencies:?}");
}

#[test]
fn self_heating_raises_the_junction_by_the_power_times_rth() {
    // bipolar#17 (run): `Heating`, a `Vbic`, a `VbicSelfHeating` on the thermal node `junction` and a `Hicum2` with
    // `flsh: 1`, all with `rth` 10 kK/W; the command of bipolar#18.
    // bipolar~fa27dbe2 "The node junction reads the rise of warm in kelvin, and it equals warm.p times the 10 000 K/W of
    // rth. warm carries TODO(run: ...) times the collector current of cool, ... inside.dtsh is the same product for the HICUM
    // transistor, inside.p times its rth."; bipolar~9ec04f6c "Hicum2 can also heat itself with its thermal node kept inside, when flsh
    // is 1 or 2 and rth is above zero, and reports the rise as dtsh."; bipolar~3b5f5052 "With a thermal resistance of
    // 10 000 K/W the loop of heating and current settles TODO(run: ...) up; ..."
    let chapter = Chapter::read();
    let prints = ["junction", "warm.p", "cool.ic", "warm.ic", "inside.dtsh", "inside.p"];
    let ran = chapter.lone("heating.msl", &["bipolar#17"]).run(Runs::operating_point("Heating", &prints)).unwrap_or_else(|failure| panic!("{failure}"));
    let thermal_resistance = 1e4;
    let rise = Point::read(&ran, "Heating", "junction");
    assert!(HandValues::close(rise, Point::read(&ran, "Heating", "warm.p") * thermal_resistance, 1e-2), "the rise is p · rth: {rise}");
    assert!(HandValues::close(rise, RunValues::SELF_HEATING_RISE, RunValues::STATED_PRECISION), "the stated rise: {rise}");
    let cool = Point::read(&ran, "Heating", "cool.ic");
    let warm = Point::read(&ran, "Heating", "warm.ic");
    assert!(warm > cool, "the warm transistor carries more current: {warm:e} against {cool:e}");
    assert!(HandValues::close(warm / cool, RunValues::WARM_OVER_COOL, RunValues::STATED_PRECISION), "the stated ratio: {warm:e} against {cool:e}");
    assert!(HandValues::close(cool, HandValues::ideal_current(HandValues::VBIC_THERMAL_VOLTAGE), 1e-3), "the rth of `Vbic` changes nothing");
    let inside = Point::read(&ran, "Heating", "inside.dtsh");
    assert!(inside > 0.0, "the HICUM transistor heats itself: {inside}");
    assert!(HandValues::close(inside, RunValues::HICUM_SELF_HEATING_RISE, RunValues::STATED_PRECISION), "the stated dtsh: {inside}");
    assert!(HandValues::close(inside, Point::read(&ran, "Heating", "inside.p") * thermal_resistance, 1e-2), "dtsh is p · rth: {inside}");
}

#[test]
fn the_reference_tables_are_the_library_s_own_documentation() {
    // The two generated tables of the chapter equal the params of `Vbic` and `Hicum2` as the library declares them, row
    // for row, and the self-heating modules have the same params. bipolar~bb51ea4f "VBIC's 122 parameters fall into
    // groups, ..."; bipolar~fef8c7d6 "HICUM level 2 has 144 parameters."; bipolar~33000bbf "Its 86 values are grouped as
    // the parameter groups below are:" (the bindings of the alias `QaNpn` of bipolar#13)
    let html = GeneratedTable::book();
    let design = GeneratedTable::library();
    for (file, module, twin, count) in [("vbic", "Vbic", "VbicSelfHeating", 122), ("hicum2", "Hicum2", "Hicum2SelfHeating", 144)] {
        let library = GeneratedTable::rows_of_library(&design, file, module);
        assert_eq!(library.len(), count, "the params of `{module}`");
        assert_eq!(GeneratedTable::rows_in_book(&html, module), library, "the Book's table of `{module}` is generated from the library; regenerate it");
        assert_eq!(GeneratedTable::rows_of_library(&design, file, twin), library, "`{twin}` has the params of `{module}`, row for row");
    }
    let card = Chapter::read().text("bipolar#13");
    let alias = card.split_once("alias QaNpn = Hicum2 {").and_then(|(_, rest)| rest.split_once("};")).map_or("", |(body, _)| body);
    let bindings = alias.lines().map(|line| line.split("//").next().unwrap_or("")).flat_map(|line| line.split(',')).filter(|binding| binding.contains(':')).count();
    assert_eq!(bindings, 86, "the values of the HICUM card");
}
