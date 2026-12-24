//! Scope: chapter 31 of the Book, "MOSFETs: BSIM" (`spice-bsim`, Part 3, the SPICE model library). Each listing of the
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
fn a_bsim4_transistor_runs_from_its_default_process() {
    // spice-bsim#17 (run): `bsim4.msl`, each run as its command boxes run it.
    // spice-bsim~43d1eed7 "The threshold of the default process is 0.211 V, and the transistor carries 1.282 mA."
    // spice-bsim~294fc57d "The second transistor carries less, 1.211 mA: the model computes the effective width of each ..."
    // spice-bsim~0a41661d "At 0 V the transistor still carries 6.2 nA, the subthreshold leakage of a low threshold, and ..."
    let chapter = Chapter::read();
    let bsim4 = chapter.lone("bsim4.msl", &["spice-bsim#17"]);
    let ran = bsim4.run(RequestOverrides { analysis: Some("op".to_string()), print: ["m1.id", "m1.vth", "m1.gm", "m1.gds", "m2.id", "m2.igb", "m2.igcs"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("Top.m1.id", 0.001281817), ("Top.m1.vth", 0.2113342), ("Top.m1.gm", 0.002502559), ("Top.m1.gds", 0.0001235819), ("Top.m2.id", 0.001210896), ("Top.m2.igb", 2.889401e-15), ("Top.m2.igcs", 1.615583e-16)]);
    let ran = bsim4.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vg.dc".to_string()), from: Some(0.0), to: Some(1.2), step: Some(0.2), print: ["m1.id", "m1.gm"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 7, &[(0, "Top.m1.id", 6.200694e-09), (0, "Top.m1.gm", 2.117594e-07), (3, "Top.m1.id", 0.0004144749), (3, "Top.m1.gm", 0.001749383), (6, "Top.m1.id", 0.001804473), (6, "Top.m1.gm", 0.002706817)]);
}

#[test]
fn the_four_bsim4_releases_agree_on_the_default_process() {
    // spice-bsim#22 (run): `bsim4_versions.msl`, each run as its command boxes run it.
    // spice-bsim~b60a6e7f "On the default process at this bias the three latest releases give the same current, 1.2818 m..."
    let chapter = Chapter::read();
    let bsim4_versions = chapter.lone("bsim4_versions.msl", &["spice-bsim#22"]);
    let ran = bsim4_versions.run(RequestOverrides { analysis: Some("op".to_string()), print: ["m48.id", "m47.id", "m46.id", "m45.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("Top.m48.id", 0.001281817), ("Top.m47.id", 0.001281817), ("Top.m46.id", 0.001281817), ("Top.m45.id", 0.001281797)]);
}

#[test]
fn a_bsim1_card_gives_its_transfer_curve() {
    // spice-bsim#25 (run): `bsim1.msl`, each run as its command boxes run it.
    // spice-bsim~1780d2f1 "The transistor turns on between 0.5 V and 1 V and carries 1.73 mA with 5 V on the gate."
    let chapter = Chapter::read();
    let bsim1 = chapter.lone("bsim1.msl", &["spice-bsim#25"]);
    let ran = bsim1.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vg.dc".to_string()), from: Some(0.0), to: Some(5.0), step: Some(0.5), print: ["m1.cd", "m1.gm"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 11, &[(0, "Top.m1.cd", 3.117199e-12), (0, "Top.m1.gm", 3.022574e-14), (5, "Top.m1.cd", 0.0003176889), (5, "Top.m1.gm", 0.0003684651), (10, "Top.m1.cd", 0.001728253), (10, "Top.m1.gm", 0.0007694411)]);
}

#[test]
fn a_bsim2_card_gives_its_transfer_curve() {
    // spice-bsim#28 (run): `bsim2.msl`, each run as its command boxes run it.
    // spice-bsim~85149fc5 "This process is a newer one than BSIM1's, with half the oxide thickness, and the same size of..."
    let chapter = Chapter::read();
    let bsim2 = chapter.lone("bsim2.msl", &["spice-bsim#28"]);
    let ran = bsim2.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vg.dc".to_string()), from: Some(0.0), to: Some(5.0), step: Some(0.5), print: ["m1.cd", "m1.gm"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 11, &[(0, "Top.m1.cd", 3.119881e-12), (0, "Top.m1.gm", 1.005933e-13), (5, "Top.m1.cd", 0.0007307142), (5, "Top.m1.gm", 0.0007489402), (10, "Top.m1.cd", 0.003125067), (10, "Top.m1.gm", 0.001070923)]);
}
