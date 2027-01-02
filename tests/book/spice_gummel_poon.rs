//! Scope: chapter 28 of the Book, "Bipolar transistors" (`bipolar`, Part 3, the SPICE model library). Each listing of the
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
fn the_gummel_poon_parameters_bend_the_ebers_moll_curves() {
    // bipolar#2 (run): `gp_first.msl`, each run as its command boxes run it.
    // bipolar~c0ce05c6 "The simple transistor carries 0.820 mA with a base current of 4.10 µA: a gain of 200, its bf."
    // bipolar~87f8ee4e "The second has the same base current and 0.878 mA in its collector, 7 % more: the 5 V on its ..."
    let chapter = Chapter::read();
    let gp_first = chapter.lone("gp_first.msl", &["bipolar#2"]);
    let ran = gp_first.run(RequestOverrides { analysis: Some("op".to_string()), print: ["simple.ic", "simple.ib", "real.ic", "real.ib", "real.gm", "real.go"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("First.simple.ic", 0.0008204764), ("First.simple.ib", 4.102378e-06), ("First.real.ic", 0.0008776843), ("First.real.ib", 4.102378e-06), ("First.real.gm", 0.0333864), ("First.real.go", 1.614875e-05)]);
}

#[test]
fn the_2n2222_output_curves_rise_with_the_early_voltage() {
    // bipolar#7 (run): `gp_card.msl`, each run as its command boxes run it.
    // bipolar~725b5b07 "At 2 V on the collector the four transistors carry 18.0 mA, 35.5 mA, 51.8 mA and 67.1 mA: a g..."
    // bipolar~a7337d34 "Each curve rises with the collector voltage, by 10.6 % from 2 V to 10 V on the first: the Ear..."
    let chapter = Chapter::read();
    let gp_card = chapter.lone("gp_card.msl", &["bipolar#7"]);
    let ran = gp_card.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vc.dc".to_string()), from: Some(0.0), to: Some(10.0), step: Some(2.0), print: ["q1.ic", "q2.ic", "q3.ic", "q4.ic"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 6, &[(0, "Curves.q1.ic", -9.373013e-05), (0, "Curves.q2.ic", -0.000183926), (0, "Curves.q3.ic", -0.0002704452), (0, "Curves.q4.ic", -0.0003534622), (3, "Curves.q1.ic", 0.01890954), (3, "Curves.q2.ic", 0.03734885), (3, "Curves.q3.ic", 0.05454562), (3, "Curves.q4.ic", 0.07063732), (5, "Curves.q1.ic", 0.01986326), (5, "Curves.q2.ic", 0.03923303), (5, "Curves.q3.ic", 0.05729773), (5, "Curves.q4.ic", 0.07420169)]);
    let ran = gp_card.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vc.dc".to_string()), from: Some(0.0), to: Some(10.0), step: Some(0.1), print: ["q1.ic", "q2.ic", "q3.ic", "q4.ic"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 101, &[(0, "Curves.q1.ic", -9.373013e-05), (0, "Curves.q2.ic", -0.000183926), (0, "Curves.q3.ic", -0.0002704452), (0, "Curves.q4.ic", -0.0003534622), (50, "Curves.q1.ic", 0.01867111), (50, "Curves.q2.ic", 0.03687781), (50, "Curves.q3.ic", 0.0538576), (50, "Curves.q4.ic", 0.06974623), (100, "Curves.q1.ic", 0.01986326), (100, "Curves.q2.ic", 0.03923303), (100, "Curves.q3.ic", 0.05729773), (100, "Curves.q4.ic", 0.07420169)]);
}

#[test]
fn a_saturated_switch_turns_off_after_its_storage_time() {
    // bipolar#17 (run): `gp_switch.msl`, each run as its command boxes run it.
    // bipolar~9172fbdf "The drive rises at 100 ns and the collector is down at 0.22 V by 200 ns."
    // bipolar~867fcb34 "The drive falls at 610 ns, and the collector does not move: at 800 ns it is still at 0.22 V, ..."
    // bipolar~96b65146 "Those 300 ns are the storage time."
    // bipolar~e5c280c5 "The card's tr, 46.9 ns, sets it, together with how hard the base was driven: the base current..."
    let chapter = Chapter::read();
    let gp_switch = chapter.lone("gp_switch.msl", &["bipolar#17"]);
    let ran = gp_switch.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(1.2e-06), print_step: Some(1e-07), print: ["c", "b"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 13, &[(0, "Switch.c", 12.0), (0, "Switch.b", 1.200234e-08), (6, "Switch.c", 0.1831497), (6, "Switch.b", 0.8240637), (12, "Switch.c", 12.0), (12, "Switch.b", 0.0003696799)]);
    let ran = gp_switch.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(1.2e-06), print_step: Some(5e-09), print: ["c", "drive"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 241, &[(0, "Switch.c", 12.0), (0, "Switch.drive", 0.0), (120, "Switch.c", 0.1831497), (120, "Switch.drive", 5.0), (240, "Switch.c", 12.0), (240, "Switch.drive", 0.0)]);
}
