//! Scope: chapter 29 of the Book, "JFETs, MESFETs and HFETs" (`spice-jfet`, Part 3, the SPICE model library). Each listing of the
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
fn a_jfet_saturates_at_beta_times_the_square_of_its_overdrive() {
    // spice-jfet#1 (run): `jfet.msl`, each run as its command boxes run it.
    // spice-jfet~ea747a93 "With the gate at 0 V the transistor carries 2.16 mA at 2 V: beta times the square of 1.4 V."
    // spice-jfet~331ee956 "At −0.4 V it carries 1.10 mA, at −0.8 V 0.40 mA, and at −1.2 V, 0.2 V from pinch-off, 44 µA: ..."
    // spice-jfet~093841ca "From 2 V to 10 V each current rises by 1.8 %, the 8 V times lambda."
    let chapter = Chapter::read();
    let jfet = chapter.lone("jfet.msl", &["spice-jfet#1"]);
    let ran = jfet.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vd.dc".to_string()), from: Some(0.0), to: Some(10.0), step: Some(2.0), print: ["j1.id", "j2.id", "j3.id", "j4.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 6, &[(0, "Curves.j1.id", -8.077202e-30), (0, "Curves.j2.id", 5.999273e-13), (0, "Curves.j3.id", 9.999909e-13), (0, "Curves.j4.id", 1.399997e-12), (3, "Curves.j1.id", 0.002178933), (3, "Curves.j2.id", 0.001112694), (3, "Curves.j3.id", 0.0004009277), (3, "Curves.j4.id", 4.458731e-05), (5, "Curves.j1.id", 0.002198644), (5, "Curves.j2.id", 0.001122769), (5, "Curves.j3.id", 0.0004045612), (5, "Curves.j4.id", 4.499175e-05)]);
    let ran = jfet.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vd.dc".to_string()), from: Some(0.0), to: Some(10.0), step: Some(0.1), print: ["j1.id", "j2.id", "j3.id", "j4.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 101, &[(0, "Curves.j1.id", -8.077202e-30), (0, "Curves.j2.id", 5.999273e-13), (0, "Curves.j3.id", 9.999909e-13), (0, "Curves.j4.id", 1.399997e-12), (50, "Curves.j1.id", 0.002174005), (50, "Curves.j2.id", 0.001110175), (50, "Curves.j3.id", 0.0004000194), (50, "Curves.j4.id", 4.44862e-05), (100, "Curves.j1.id", 0.002198644), (100, "Curves.j2.id", 0.001122769), (100, "Curves.j3.id", 0.0004045612), (100, "Curves.j4.id", 4.499175e-05)]);
}

#[test]
fn a_jfet_with_a_source_resistor_regulates_its_current() {
    // spice-jfet#4 (run): `regulator.msl`, each run as its command boxes run it.
    // spice-jfet~87aca6bb "From 4 V to 20 V the current moves from 0.640 mA to 0.648 mA: 1.3 % for a supply five times l..."
    // spice-jfet~dbd7cc8b "The source sits at 0.64 V, so the gate is 0.64 V below it, and the square law gives nearly th..."
    let chapter = Chapter::read();
    let regulator = chapter.lone("regulator.msl", &["spice-jfet#4"]);
    let ran = regulator.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("v1.dc".to_string()), from: Some(0.0), to: Some(20.0), step: Some(4.0), print: ["s", "j1.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 6, &[(0, "Regulator.s", 0.0), (0, "Regulator.j1.id", 0.0), (3, "Regulator.s", 0.6440036), (3, "Regulator.j1.id", 0.0006440036), (5, "Regulator.s", 0.6482274), (5, "Regulator.j1.id", 0.0006482274)]);
}

#[test]
fn every_model_of_the_family_conducts_at_its_defaults() {
    // spice-jfet#7 (run): `gaas.msl`, each run as its command boxes run it.
    // spice-jfet~8b5ab6db "The Statz MESFET carries 6.25 mA, which you can check by hand: its default beta, 2.5 mA/V², t..."
    let chapter = Chapter::read();
    let gaas = chapter.lone("gaas.msl", &["spice-jfet#7"]);
    let ran = gaas.run(RequestOverrides { analysis: Some("op".to_string()), print: ["parker.id", "statz.cd", "mesa2.cd", "mesa3.cd", "mesa4.cd", "hfet1.cd", "hfet2.cd"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("Gaas.parker.id", 0.000377931), ("Gaas.statz.cd", 0.00625), ("Gaas.mesa2.cd", 0.002343272), ("Gaas.mesa3.cd", 0.01424492), ("Gaas.mesa4.cd", 0.002228084), ("Gaas.hfet1.cd", 0.001096228), ("Gaas.hfet2.cd", 0.00109622)]);
}
