//! Scope: chapter 25 of the Book, "Passive elements" (`spice-passive`, Part 3, the SPICE model library). Each listing of the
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
fn a_copper_trace_gains_resistance_with_temperature_and_a_strip_is_its_squares() {
    // spice-passive#1 (run): `resistors.msl`, each run as its command boxes run it.
    // spice-passive~4b850f12 "At 27 °C both carry 100 A."
    // spice-passive~2ce09858 "At 100 °C the copper one carries 77.84 A: 73 K times 0.0039 raises its resistance by 28.5 %."
    // spice-passive~e12d8f20 "The polysilicon strip is 100 µm long and, after the 0.1 µm etched from each side, 1.8 µm wide..."
    let chapter = Chapter::read();
    let resistors = chapter.lone("resistors.msl", &["spice-passive#1"]);
    let ran = resistors.run(RequestOverrides { analysis: Some("op".to_string()), print: ["plain.i", "copper.i", "poly.i", "copper.power"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("Resistors.plain.i", 100.0), ("Resistors.copper.i", 100.0), ("Resistors.poly.i", 0.00072), ("Resistors.copper.power", 100.0)]);
    let ran = resistors.run(RequestOverrides { analysis: Some("op".to_string()), temp: Some(100.0), print: ["plain.i", "copper.i", "poly.i", "copper.power"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("Resistors.plain.i", 100.0), ("Resistors.copper.i", 77.83918), ("Resistors.poly.i", 0.00072), ("Resistors.copper.power", 77.83918)]);
}

#[test]
fn a_capacitor_starts_at_its_initial_voltage_and_a_plate_is_its_area_over_its_oxide() {
    // spice-passive#15 (run): `capacitors.msl`, each run as its command boxes run it.
    // spice-passive~a1de4185 "The node starts at the 5 V of ic, with no source in the circuit, and decays with the time con..."
    // spice-passive~34bc76db "The plate reports its capacitance, 34.53 pF: a square of 100 µm over 10 nm of silicon dioxide..."
    let chapter = Chapter::read();
    let capacitors = chapter.lone("capacitors.msl", &["spice-passive#15"]);
    let ran = capacitors.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(0.003), print_step: Some(0.0005), print: ["a", "plate.capacitance"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 7, &[(0, "Capacitors.a", 5.0), (0, "Capacitors.plate.capacitance", 3.453133e-11), (3, "Capacitors.a", 1.11563), (3, "Capacitors.plate.capacitance", 3.453133e-11), (6, "Capacitors.a", 0.248909), (6, "Capacitors.plate.capacitance", 3.453133e-11)]);
}

#[test]
fn an_inductor_current_rises_with_l_over_r_and_a_coil_is_its_turns_and_size() {
    // spice-passive#18 (run): `inductors.msl`, each run as its command boxes run it.
    // spice-passive~d5e06f72 "Both currents head for 12 V over 0.5 &Omega;, 24 A."
    // spice-passive~c6e75278 "The 100 µH inductor gets there with a time constant of l / r, 200 µs, and is at 23.83 A after..."
    // spice-passive~edf26fb2 "The coil reports 10.09 µH for its 50 turns, so its time constant is ten times shorter and it ..."
    // spice-passive~a968161f "An inductor in a circuit like this one saturates long before 24 A; the model does not know th..."
    let chapter = Chapter::read();
    let inductors = chapter.lone("inductors.msl", &["spice-passive#18"]);
    let ran = inductors.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(0.001), print_step: Some(0.0001), print: ["i(l1)", "i(coil)", "coil.inductance"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 11, &[(0, "i(Inductors.l1)", 0.0), (0, "i(Inductors.coil)", 0.0), (0, "Inductors.coil.inductance", 1.009334e-05), (5, "i(Inductors.l1)", 21.92837), (5, "i(Inductors.coil)", 24.0), (5, "Inductors.coil.inductance", 1.009334e-05), (10, "i(Inductors.l1)", 23.83004), (10, "i(Inductors.coil)", 24.0), (10, "Inductors.coil.inductance", 1.009334e-05)]);
}

#[test]
fn a_transformer_passes_its_turns_ratio_between_its_two_corners() {
    // spice-passive#24 (run): `transformer.msl`, each run as its command boxes run it.
    // spice-passive~33e6fd23 "In the middle of the band the secondary carries 0.247 V for 1 V in: a quarter, less the drop ..."
    // spice-passive~e84e951b "Below about 100 Hz the output falls, because the primary's own inductance, the magnetizing in..."
    // spice-passive~6ecb865a "Above about 1 MHz it falls again: the leakage inductance, the 1 % of the flux that is not sha..."
    let chapter = Chapter::read();
    let transformer = chapter.lone("transformer.msl", &["spice-passive#24"]);
    let ran = transformer.run(RequestOverrides { analysis: Some("ac".to_string()), from: Some(10.0), to: Some(10000000.0), per_decade: Some(1), print: ["secondary"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 7, &[(0, "mag(Transformer.secondary)", 0.02488012), (0, "phase(Transformer.secondary)", 84.22365), (3, "mag(Transformer.secondary)", 0.2472033), (3, "phase(Transformer.secondary)", 0.2095212), (6, "mag(Transformer.secondary)", 0.03918723), (6, "phase(Transformer.secondary)", -80.87893)]);
    let ran = transformer.run(RequestOverrides { analysis: Some("ac".to_string()), from: Some(10.0), to: Some(10000000.0), per_decade: Some(20), print: ["secondary"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 121, &[(0, "mag(Transformer.secondary)", 0.02488012), (0, "phase(Transformer.secondary)", 84.22365), (60, "mag(Transformer.secondary)", 0.2472033), (60, "phase(Transformer.secondary)", 0.2095212), (120, "mag(Transformer.secondary)", 0.03918723), (120, "phase(Transformer.secondary)", -80.87893)]);
}
