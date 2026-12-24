//! Scope: chapter 33 of the Book, "Transmission lines" (`spice-lines`, Part 3, the SPICE model library). Each listing of the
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
fn a_mismatched_line_rings_and_a_matched_one_does_not() {
    // spice-lines#1 (run): `reflection.msl`, each run as its command boxes run it.
    // spice-lines~674b81fc "The driver's 10 &Omega; and the line's 50 &Omega; divide the 5 V step: 4.167 V enters the line."
    // spice-lines~4dfe5a72 "Five nanoseconds later it reaches the open end and doubles: 8.33 V on a receiver made for 5 V."
    // spice-lines~c923ee2b "The far end then steps to 2.78 V, to 6.48 V, to 4.01 V and on, each step two thirds of the on..."
    // spice-lines~32b5de53 "Only 2.5 V enters the line, it doubles to 5 V at the open end, and the wave that returns is a..."
    let chapter = Chapter::read();
    let reflection = chapter.lone("reflection.msl", &["spice-lines#1"]);
    let ran = reflection.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(6e-08), print_step: Some(5e-09), max_step: Some(1e-10), print: ["near", "far", "far_matched"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 13, &[(0, "Reflection.near", -0.0), (0, "Reflection.far", -0.0), (0, "Reflection.far_matched", -0.0), (6, "Reflection.near", 4.629676), (6, "Reflection.far", 6.480972), (6, "Reflection.far_matched", 4.99975), (12, "Reflection.near", 5.109628), (12, "Reflection.far", 4.56126), (12, "Reflection.far_matched", 4.99975)]);
    let ran = reflection.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(6e-08), print_step: Some(2.5e-10), max_step: Some(1e-10), print: ["near", "far", "far_matched"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 241, &[(0, "Reflection.near", -0.0), (0, "Reflection.far", -0.0), (0, "Reflection.far_matched", -0.0), (120, "Reflection.near", 4.629676), (120, "Reflection.far", 6.480972), (120, "Reflection.far_matched", 4.99975), (240, "Reflection.near", 5.109628), (240, "Reflection.far", 4.56126), (240, "Reflection.far_matched", 4.99975)]);
}

#[test]
fn a_long_motor_cable_nearly_doubles_the_voltage_at_the_motor() {
    // spice-lines#4 (run): `cable.msl`, each run as its command boxes run it.
    // spice-lines~9e0e53ae "The inverter steps to 400 V at 150 ns."
    // spice-lines~be62a212 "The motor terminal follows 120 ns later and stands at 764 V in the rows from 350 ns to 450 ns..."
    // spice-lines~0f5aa0fa "Then it swings down to 67 V and up again, with a period of four delays."
    let chapter = Chapter::read();
    let cable = chapter.lone("cable.msl", &["spice-lines#4"]);
    let ran = cable.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(1e-06), print_step: Some(5e-08), print: ["near", "motor"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 21, &[(0, "Cable.near", -0.0), (0, "Cable.motor", 0.0), (10, "Cable.near", 403.3884), (10, "Cable.motor", 596.6421), (20, "Cable.near", 402.8083), (20, "Cable.motor", 711.1802)]);
    let ran = cable.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(2e-06), print_step: Some(5e-09), print: ["motor"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 401, &[(0, "Cable.motor", 0.0), (200, "Cable.motor", 707.014), (400, "Cable.motor", 613.0811)]);
    let ran = cable.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(2e-06), print_step: Some(5e-09), print: ["motor"].map(str::to_string).to_vec(), params: vec![("cable.len".to_string(), 2.0)], ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 401, &[(0, "Cable.motor", 0.0), (200, "Cable.motor", 441.5426), (400, "Cable.motor", 400.3347)]);
}

#[test]
fn a_lossy_trace_delays_and_attenuates_an_edge() {
    // spice-lines#7 (run): `trace.msl`, each run as its command boxes run it.
    // spice-lines~dc39d0f1 "It arrives 1.8 ns after it was sent, the 0.3 m at 6 ns/m."
    // spice-lines~5c8a5f63 "The near end starts at 1.00 V, half of the source, as for a lossless line."
    // spice-lines~dc134b0d "Then both ends drift to where the 6 &Omega; of the trace's resistance puts them at DC: 1.057 ..."
    let chapter = Chapter::read();
    let trace = chapter.lone("trace.msl", &["spice-lines#7"]);
    let ran = trace.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(6e-09), print_step: Some(5e-10), print: ["a", "b"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 13, &[(0, "Trace.a", -0.0), (0, "Trace.b", 0.0), (6, "Trace.a", 1.038451), (6, "Trace.b", 0.9422771), (12, "Trace.a", 1.0566), (12, "Trace.b", 0.9433956)]);
}

#[test]
fn a_distributed_rc_line_is_faster_than_its_lumped_equivalent() {
    // spice-lines#10 (run): `rcline.msl`, each run as its command boxes run it.
    // spice-lines~191eef31 "Both circuits have 10 k&Omega; and 1 pF in total, a time constant of 10 ns, and the step come..."
    // spice-lines~9aeea37e "The single lump is the familiar exponential: 0.593 V at 10 ns."
    // spice-lines~3409bbc2 "The distributed line starts later, because the charge has to diffuse along it, and then rises..."
    // spice-lines~696bd1b0 "It crosses half of the step about 3.8 ns after the edge where the lump needs 6.9 ns."
    let chapter = Chapter::read();
    let rcline = chapter.lone("rcline.msl", &["spice-lines#10"]);
    let ran = rcline.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(2.1e-08), print_step: Some(2e-09), print: ["end", "lump"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 11, &[(0, "RcLine.end", -0.0), (0, "RcLine.lump", 0.0), (5, "RcLine.end", 0.861111), (5, "RcLine.lump", 0.5932191), (10, "RcLine.end", 0.9881325), (10, "RcLine.lump", 0.850356)]);
    let ran = rcline.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(2.1e-08), print_step: Some(1e-10), print: ["end", "lump"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 211, &[(0, "RcLine.end", -0.0), (0, "RcLine.lump", 0.0), (105, "RcLine.end", 0.8771686), (105, "RcLine.lump", 0.6130501), (210, "RcLine.end", 0.9907224), (210, "RcLine.lump", 0.8646015)]);
}
