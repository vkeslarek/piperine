//! Scope: chapter 27 of the Book, "Diodes" (`spice-diode`, Part 3, the SPICE model library). Each listing of the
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
fn a_junction_carries_more_current_at_the_same_voltage_when_hot() {
    // spice-diode#1 (run): `forward.msl`, each run as its command boxes run it.
    // spice-diode~ade638fe "At 0.7 V the diode carries 11.2 mA at 27 °C, 0.61 mA at −40 °C and 86 mA at 125 °C."
    let chapter = Chapter::read();
    let forward = chapter.lone("forward.msl", &["spice-diode#1"]);
    let ran = forward.run(RequestOverrides { analysis: Some("op".to_string()), print: ["cool.id", "room.id", "hot.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("Forward.cool.id", 0.0006148198), ("Forward.room.id", 0.01119763), ("Forward.hot.id", 0.08599342)]);
    let ran = forward.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("v1.dc".to_string()), from: Some(0.3), to: Some(1.0), step: Some(0.02), print: ["cool.id", "room.id", "hot.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 36, &[(0, "Forward.cool.id", 7.20807e-09), (0, "Forward.room.id", 1.887818e-06), (0, "Forward.hot.id", 0.0002474169), (18, "Forward.cool.id", 0.0001986768), (18, "Forward.room.id", 0.005005857), (18, "Forward.hot.id", 0.05773428), (35, "Forward.cool.id", 0.1776402), (35, "Forward.room.id", 0.2819831), (35, "Forward.hot.id", 0.4411269)]);
}

#[test]
fn a_zener_diode_holds_its_breakdown_voltage_while_the_supply_moves() {
    // spice-diode#4 (run): `zener.msl`, each run as its command boxes run it.
    // spice-diode~0e5aa2ba "At 6 V the divider gives 4.51 V, below the breakdown, and the diode carries nothing."
    // spice-diode~8c4489b2 "From 9 V up the diode conducts and the load stays near 5.1 V: it moves from 5.160 V at 12 V t..."
    let chapter = Chapter::read();
    let zener = chapter.lone("zener.msl", &["spice-diode#4"]);
    let ran = zener.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("v1.dc".to_string()), from: Some(6.0), to: Some(24.0), step: Some(3.0), print: ["load", "d1.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 7, &[(0, "Regulator.load", 4.511278), (0, "Regulator.d1.id", -5.162634e-12), (3, "Regulator.load", 5.190387), (3, "Regulator.d1.id", -0.02469976), (6, "Regulator.load", 5.263361), (6, "Regulator.d1.id", -0.05152409)]);
}

#[test]
fn a_junction_capacitance_falls_with_the_reverse_voltage() {
    // spice-diode#7 (run): `junction.msl`, each run as its command boxes run it.
    // spice-diode~c99de59d "At 20 V the abrupt junction is down to 55.2 pF and the graded one to 98.1 pF."
    let chapter = Chapter::read();
    let junction = chapter.lone("junction.msl", &["spice-diode#7"]);
    let ran = junction.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("v1.dc".to_string()), from: Some(0.0), to: Some(20.0), step: Some(5.0), print: ["abrupt.cd", "graded.cd"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 5, &[(0, "Junction.abrupt.cd", 3e-10), (0, "Junction.graded.cd", 3e-10), (2, "Junction.abrupt.cd", 7.673233e-11), (2, "Junction.graded.cd", 1.219851e-10), (4, "Junction.abrupt.cd", 5.516773e-11), (4, "Junction.graded.cd", 9.811454e-11)]);
    let ran = junction.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("v1.dc".to_string()), from: Some(0.0), to: Some(30.0), step: Some(1.0), print: ["abrupt.cd", "graded.cd"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 31, &[(0, "Junction.abrupt.cd", 3e-10), (0, "Junction.graded.cd", 3e-10), (15, "Junction.abrupt.cd", 6.334618e-11), (15, "Junction.graded.cd", 1.074872e-10), (30, "Junction.abrupt.cd", 4.53003e-11), (30, "Junction.graded.cd", 8.614854e-11)]);
}

#[test]
fn a_stored_charge_keeps_a_diode_conducting_in_reverse() {
    // spice-diode#10 (run): `recovery.msl`, each run as its command boxes run it.
    // spice-diode~82360ab4 "The diode without stored charge blocks as soon as the source reverses: it carries its leakage..."
    // spice-diode~98ac0dfa "The diode with tt of 100 ns does not."
    // spice-diode~a216e799 "It carries 2.09 A in reverse, the full −20 V over the 10 &Omega;, for about 70 ns, while its ..."
    // spice-diode~92bc777c "That time is the storage time, and the model gives it the textbook value: tt · ln(1 + If / Ir..."
    // spice-diode~2d3a6956 "With it, the stored charge no longer follows the current at once but with a delay of vp · tt,..."
    let chapter = Chapter::read();
    let recovery = chapter.lone("recovery.msl", &["spice-diode#10"]);
    let ran = recovery.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(3e-07), print_step: Some(2e-08), max_step: Some(5e-10), print: ["ideal.id", "hard.id", "soft.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 16, &[(0, "Recovery.ideal.id", 2.00137), (0, "Recovery.hard.id", 2.00137), (0, "Recovery.soft.id", 2.00137), (8, "Recovery.ideal.id", -1.02e-09), (8, "Recovery.hard.id", -2.0804), (8, "Recovery.soft.id", -0.6713255), (15, "Recovery.ideal.id", -1.02e-09), (15, "Recovery.hard.id", -1.02e-09), (15, "Recovery.soft.id", -0.04074863)]);
    let ran = recovery.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(4e-07), print_step: Some(1e-09), max_step: Some(5e-10), print: ["ideal.id", "hard.id", "soft.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 401, &[(0, "Recovery.ideal.id", 2.00137), (0, "Recovery.hard.id", 2.00137), (0, "Recovery.soft.id", 2.00137), (200, "Recovery.ideal.id", -1.02e-09), (200, "Recovery.hard.id", -1.02e-09), (200, "Recovery.soft.id", -0.3012892), (400, "Recovery.ideal.id", -1.02e-09), (400, "Recovery.hard.id", -1.02e-09), (400, "Recovery.soft.id", -0.005514265)]);
}

#[test]
fn a_diode_warms_by_its_power_times_its_thermal_resistance() {
    // spice-diode#13 (run): `heating.msl`, each run as its command boxes run it.
    // spice-diode~2b44f05e "The diode carries about 4.07 A and drops 0.927 V at the end, so it dissipates 3.77 W, and its..."
    // spice-diode~9803d5ec "It gets there with a time constant of rth0 · cth0, 0.1 s."
    // spice-diode~3becd037 "The forward drop falls as the junction warms, from 0.972 V at 50 ms to 0.927 V, by the same l..."
    let chapter = Chapter::read();
    let heating = chapter.lone("heating.msl", &["spice-diode#13"]);
    let ran = heating.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(0.8), from: Some(0.1), print_step: Some(0.1), print: ["a", "rise", "d1.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 8, &[(0, "Heating.a", 0.9536837), (0, "Heating.rise", 46.13003), (0, "Heating.d1.id", 4.046316), (3, "Heating.a", 0.9277021), (3, "Heating.rise", 74.25983), (3, "Heating.d1.id", 4.072298), (7, "Heating.a", 0.9265751), (7, "Heating.rise", 75.46793), (7, "Heating.d1.id", 4.073425)]);
}
