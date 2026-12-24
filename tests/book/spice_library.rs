//! Scope: chapter 24 of the Book, "Using the SPICE library" (`spice`, Part 3, the SPICE model library). Each listing of the
//! chapter is written as the lone file the text names and run through `piperine::` with the overrides of its command
//! boxes; each value the run printed when the chapter was written (the text states those values) is asserted to
//! `Stated::CLOSENESS`: every row of an operating point, and the first, the middle and the last row of a table. Each
//! test opens with the inventory ids it holds, from `tests/book/inventory.tsv`.

use crate::support;

use piperine::RequestOverrides;
use support::chapter::Chapter;
use support::model::Ran;

/// The values the chapter's runs printed when the text was written, held to a run of today.
struct Stated;

impl Stated {
    /// The relative closeness a value of today holds to the printed one: the text states three or four digits.
    const CLOSENESS: f64 = 1e-3;

    /// The bound on a value the run printed as exactly zero.
    const ZERO: f64 = 1e-9;

    /// Whether `value` is the printed `stated`.
    fn close(value: f64, stated: f64) -> bool {
        if stated == 0.0 { value.abs() <= Self::ZERO } else { (value - stated).abs() <= Self::CLOSENESS * stated.abs() }
    }

    /// Holds every row `(signal, value)` of an operating point.
    fn point(ran: &Ran, rows: &[(&str, f64)]) {
        for (name, stated) in rows {
            let value = ran.signal(name);
            assert!(Self::close(value, *stated), "{name}: {value:e} against the printed {stated:e}");
        }
    }

    /// Holds the number of rows of a table and the cells `(row, column, value)` of it.
    fn table(ran: &Ran, rows: usize, cells: &[(usize, &str, f64)]) {
        assert_eq!(ran.table.rows.len(), rows, "the rows of the table");
        for (row, column, stated) in cells {
            let value = ran.real(*row, column);
            assert!(Self::close(value, *stated), "row {row}, {column}: {value:e} against the printed {stated:e}");
        }
    }
}

#[test]
fn the_buck_deck_settles_below_the_ideal_output_by_the_diode_drop() {
    // spice#2 (run): `buck.msl`, each run as its command boxes run it.
    // spice~03529d58 "The output rings at the resonance of the filter and settles at 4.485 V."
    // spice~2d8c0905 "An ideal buck stage gives the input times the duty cycle, 12 V times 0.4, which is 4.8 V."
    // spice~794b6490 "The run gives less because the diode, while it conducts, holds the switch node about 0.4 V be..."
    let chapter = Chapter::read();
    let buck = chapter.lone("buck.msl", &["spice#2"]);
    let ran = buck.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(0.002), print_step: Some(0.0002), print: ["load", "i(l1)"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 11, &[(0, "Buck.load", 2.399819e-05), (0, "i(Buck.l1)", 1.199909e-05), (5, "Buck.load", 4.481918), (5, "i(Buck.l1)", 1.566347), (10, "Buck.load", 4.485302), (10, "i(Buck.l1)", 1.574138)]);
    let ran = buck.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(0.0012), print_step: Some(2e-06), print: ["load", "i(l1)"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 601, &[(0, "Buck.load", 2.399819e-05), (0, "i(Buck.l1)", 1.199909e-05), (300, "Buck.load", 4.431111), (300, "i(Buck.l1)", 1.495738), (600, "Buck.load", 4.48448), (600, "i(Buck.l1)", 1.571807)]);
}

#[test]
fn a_card_of_a_card_and_a_placement_replace_what_they_bind() {
    // spice#5 (run): `cards.msl`, each run as its command boxes run it.
    // spice~9ca8948f "The card's diode drops 395.2 mV at 1 A."
    // spice~ed9652de "The large one drops 352.0 mV: three times the area is three times the saturation current and ..."
    // spice~2c29b4da "The third drops 380.2 mV, 15 mV less than the first, which is exactly the 15 m&Omega; taken o..."
    // spice~8fae942c "The conductance is 36.8 S, the slope of the junction's current at this point: 1 A over the em..."
    let chapter = Chapter::read();
    let cards = chapter.lone("cards.msl", &["spice#5"]);
    let ran = cards.run(RequestOverrides { analysis: Some("op".to_string()), print: ["a1", "a2", "a3"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("Cards.a1", 0.395204), ("Cards.a2", 0.3520345), ("Cards.a3", 0.380204)]);
    let ran = cards.run(RequestOverrides { analysis: Some("op".to_string()), print: ["d1.id", "d1.gd", "d1.p"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("Cards.d1.id", 1.000004), ("Cards.d1.gd", 36.82154), ("Cards.d1.p", 0.3952058)]);
}

#[test]
fn a_diode_follows_the_run_temperature_unless_it_has_its_own() {
    // spice#8 (run): `temperature.msl`, each run as its command boxes run it.
    // spice~14f0e01b "At 27 °C the diode ambient drops 655.1 mV. warmer, 40 K above it, drops 583.5 mV: a silicon j..."
    // spice~b92b23f2 "At 85 °C the first two move and the third does not: warmer is now at 125 °C too, and reads th..."
    let chapter = Chapter::read();
    let temperature = chapter.lone("temperature.msl", &["spice#8"]);
    let ran = temperature.run(RequestOverrides { analysis: Some("op".to_string()), print: ["a1", "a2", "a3"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("Temperature.a1", 0.655118), ("Temperature.a2", 0.5834966), ("Temperature.a3", 0.4775168)]);
    let ran = temperature.run(RequestOverrides { analysis: Some("op".to_string()), temp: Some(85.0), print: ["a1", "a2", "a3"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("Temperature.a1", 0.5508611), ("Temperature.a2", 0.4775168), ("Temperature.a3", 0.4775168)]);
}

#[test]
fn four_in_parallel_carry_four_times_the_current_until_something_else_limits() {
    // spice#13 (run): `parallel.msl`, each run as its command boxes run it.
    // spice~1b5dba48 "The four resistors carry four times the current of one, 4 mA against 1 mA."
    // spice~5ee38e2b "The four diodes do not: 29.3 mA against 26.1 mA, because the 10 &Omega; resistor in series, w..."
    // spice~6e5903a6 "The values a device reports, like id here, are those of all its copies together."
    let chapter = Chapter::read();
    let parallel = chapter.lone("parallel.msl", &["spice#13"]);
    let ran = parallel.run(RequestOverrides { analysis: Some("op".to_string()), print: ["r1.i", "r4.i", "d1.id", "d4.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("Parallel.r1.i", 0.001), ("Parallel.r4.i", 0.004), ("Parallel.d1.id", 0.02605568), ("Parallel.d4.id", 0.02933516)]);
}
