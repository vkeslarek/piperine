//! Scope: chapter 26 of the Book, "Sources and switches" (`spice-sources`, Part 3, the SPICE model library). Each listing of the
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
fn the_waveforms_take_the_values_their_parameters_say() {
    // spice-sources#1 (run): `waveforms.msl`, each run as its command boxes run it.
    // spice-sources~291bef2d "The pulse is at 1 V from 150 µs to 350 µs: its delay plus its rise time, then its width."
    // spice-sources~b213e065 "The sine waits at its offset, 0.5 V, for the 100 µs of its delay."
    // spice-sources~ee0e16bf "The piecewise-linear source is halfway up its first line, at 0.625 V, in the row at 125 µs."
    let chapter = Chapter::read();
    let waveforms = chapter.lone("waveforms.msl", &["spice-sources#1"]);
    let ran = waveforms.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(0.001), print_step: Some(0.000125), print: ["a[0]", "a[1]", "a[2]", "a[3]"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 9, &[(0, "Waveforms.a[0]", 0.0), (0, "Waveforms.a[1]", 0.5), (0, "Waveforms.a[2]", 0.0), (0, "Waveforms.a[3]", 0.0), (4, "Waveforms.a[0]", 0.0), (4, "Waveforms.a[1]", 0.5), (4, "Waveforms.a[2]", 0.9932621), (4, "Waveforms.a[3]", 0.25), (8, "Waveforms.a[0]", 0.0), (8, "Waveforms.a[1]", 0.5), (8, "Waveforms.a[2]", 0.03566099), (8, "Waveforms.a[3]", 0.25)]);
    let ran = waveforms.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(0.001), print_step: Some(4e-06), max_step: Some(4e-06), print: ["a[0]", "a[1]", "a[2]", "a[3]"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 251, &[(0, "Waveforms.a[0]", 0.0), (0, "Waveforms.a[1]", 0.5), (0, "Waveforms.a[2]", 0.0), (0, "Waveforms.a[3]", 0.0), (125, "Waveforms.a[0]", 0.0), (125, "Waveforms.a[1]", 0.5), (125, "Waveforms.a[2]", 0.9932621), (125, "Waveforms.a[3]", 0.25), (250, "Waveforms.a[0]", 0.0), (250, "Waveforms.a[1]", 0.5), (250, "Waveforms.a[2]", 0.03566099), (250, "Waveforms.a[3]", 0.25)]);
}

#[test]
fn a_constant_power_load_draws_more_current_from_a_lower_voltage() {
    // spice-sources#6 (run): `behavioral.msl`, each run as its command boxes run it.
    // spice-sources~ad3931b9 "At 12 V the load draws 1.802 A and the bus is at 11.10 V."
    // spice-sources~36919426 "At 24 V it draws less than half of that."
    let chapter = Chapter::read();
    let behavioral = chapter.lone("behavioral.msl", &["spice-sources#6"]);
    let ran = behavioral.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("v1.dc".to_string()), from: Some(12.0), to: Some(24.0), step: Some(4.0), print: ["bus", "i(v1)"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 4, &[(0, "ConstantPower.bus", 11.09902), (0, "i(ConstantPower.v1)", -1.801961), (2, "ConstantPower.bus", 19.48683), (2, "i(ConstantPower.v1)", -1.026334), (3, "ConstantPower.bus", 23.57584), (3, "i(ConstantPower.v1)", -0.8483262)]);
}

#[test]
fn a_transresistance_and_an_ideal_amplifier_scale_the_load_current() {
    // spice-sources#15 (run): `controlled.msl`, each run as its command boxes run it.
    // spice-sources~2552b951 "The load is at the full 12 V: the sensing branch drops nothing."
    // spice-sources~a5d59f36 "It carries 3 A, so sensed is at 0.3 V, and the amplifier gives 2.9997 V, ten times that less ..."
    let chapter = Chapter::read();
    let controlled = chapter.lone("controlled.msl", &["spice-sources#15"]);
    let ran = controlled.run(RequestOverrides { analysis: Some("op".to_string()), print: ["load", "sensed", "minus", "reading"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("Sense.load", 12.0), ("Sense.sensed", 0.3), ("Sense.minus", 0.29997), ("Sense.reading", 2.9997)]);
}

#[test]
fn a_switch_with_hysteresis_makes_a_relaxation_oscillator() {
    // spice-sources#18 (run): `switches.msl`, each run as its command boxes run it.
    // spice-sources~304d37b2 "The capacitor charges toward 5 V through the 10 k&Omega; and is at 2.97 V in the row at 0.9 ms."
    // spice-sources~4232987e "Before the next row the switch has closed and emptied it through its 100 &Omega;, and at 1 V ..."
    // spice-sources~5c41ffe0 "Each later charge, from 1 V to 3 V, takes 0.69 ms: the time constant of 1 ms times the natura..."
    let chapter = Chapter::read();
    let switches = chapter.lone("switches.msl", &["spice-sources#18"]);
    let ran = switches.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(0.002), print_step: Some(0.0001), print: ["ramp"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 21, &[(0, "Relaxation.ramp", 0.0), (10, "Relaxation.ramp", 1.2795), (20, "Relaxation.ramp", 2.23162)]);
    let ran = switches.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(0.003), print_step: Some(5e-06), max_step: Some(5e-06), print: ["ramp"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 601, &[(0, "Relaxation.ramp", 0.0), (300, "Relaxation.ramp", 2.743302), (600, "Relaxation.ramp", 2.939926)]);
}

#[test]
fn a_current_switch_flags_an_over_current() {
    // spice-sources#13 (run): `trip.msl`, each run as its command boxes run it.
    // spice-sources~8853c771 "The flag is high from the row at 0.8 ms, where the load is at 12 V and carries 2.4 A, to the ..."
    let chapter = Chapter::read();
    let trip = chapter.lone("trip.msl", &["spice-sources#13"]);
    let ran = trip.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(0.0022), print_step: Some(0.0002), print: ["load", "flag"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 12, &[(0, "Trip.load", -0.0), (0, "Trip.flag", 0.00049995), (6, "Trip.load", 15.0), (6, "Trip.flag", 4.9995), (11, "Trip.load", -0.0), (11, "Trip.flag", 0.00049995)]);
}
