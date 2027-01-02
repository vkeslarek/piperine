//! Scope: chapter 32 of the Book, "MOSFETs: silicon on insulator, and HiSIM" (`spice-soi`, Part 3, the SPICE model library). Each listing of the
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
fn a_floating_body_carries_more_current_than_a_tied_one() {
    // spice-soi#1 (run): `pd.msl`, each run as its command boxes run it.
    // spice-soi~56f56ac1 "The body of the floating transistor follows the drain up: 0.10 V at a drain voltage of 0.2 V,..."
    // spice-soi~36b73ac7 "A positive body lowers the threshold, and the floating transistor carries 0.871 mA at 1 V whe..."
    // spice-soi~beaa134f "The floating one is what an SOI layout gives you unless you spend area on a contact."
    let chapter = Chapter::read();
    let pd = chapter.lone("pd.msl", &["spice-soi#1"]);
    let ran = pd.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vd.dc".to_string()), from: Some(0.0), to: Some(1.0), step: Some(0.2), print: ["floating.device.ids", "tied.device.ids", "floating.device.vbs"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 6, &[(0, "Top.floating.device.ids", 0.0), (0, "Top.tied.device.ids", 0.0), (0, "Top.floating.device.vbs", 0.0), (3, "Top.floating.device.ids", 0.0007295395), (3, "Top.tied.device.ids", 0.0005615905), (3, "Top.floating.device.vbs", 0.30015), (5, "Top.floating.device.ids", 0.0008711668), (5, "Top.tied.device.ids", 0.0006408765), (5, "Top.floating.device.vbs", 0.4966005)]);
}

#[test]
fn an_soi_transistor_heats_itself_and_loses_current() {
    // spice-soi#10 (run): `soi3.msl`, each run as its command boxes run it.
    // spice-soi~86e72418 "In the first table the current falls as the drain voltage rises, from 0.406 mA at 1 V to 0.35..."
    // spice-soi~f2092da5 "In the second table, held at ambient, the same transistor rises from 0.440 mA to 0.491 mA."
    // spice-soi~7c18e3ad "The heating costs it 28 % of its current at 5 V."
    let chapter = Chapter::read();
    let soi3 = chapter.lone("soi3.msl", &["spice-soi#10"]);
    let ran = soi3.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vd.dc".to_string()), from: Some(1.0), to: Some(5.0), step: Some(1.0), print: ["floating.device.id", "tied.device.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 5, &[(0, "Top.floating.device.id", 0.0004061821), (0, "Top.tied.device.id", 0.0003676714), (2, "Top.floating.device.id", 0.0003773501), (2, "Top.tied.device.id", 0.0003492301), (4, "Top.floating.device.id", 0.0003534402), (4, "Top.tied.device.id", 0.000335063)]);
    let ran = soi3.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vd.dc".to_string()), from: Some(1.0), to: Some(5.0), step: Some(1.0), print: ["floating.device.id", "tied.device.id"].map(str::to_string).to_vec(), params: vec![("floating.rt".to_string(), piperine::HostValue::Text("0.0".to_string())), ("tied.rt".to_string(), piperine::HostValue::Text("0.0".to_string()))], ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 5, &[(0, "Top.floating.device.id", 0.0004396416), (0, "Top.tied.device.id", 0.0003869017), (2, "Top.floating.device.id", 0.0004686563), (2, "Top.tied.device.id", 0.0004020701), (4, "Top.floating.device.id", 0.0004914421), (4, "Top.tied.device.id", 0.0004172239)]);
}

#[test]
fn a_bsimsoi4_transistor_runs_from_its_default_process() {
    // spice-soi#17 (run): `b4soi.msl`, each run as its command boxes run it.
    // spice-soi~c69b291c "The default process has a threshold of 1.21 V."
    // spice-soi~7745ffee "Above it the two transistors are close, 0.189 mA against 0.187 mA with 2 V on the gate."
    // spice-soi~08068bcb "Below it the floating body shows: with 1 V on the gate the floating transistor leaks 23.3 nA ..."
    let chapter = Chapter::read();
    let b4soi = chapter.lone("b4soi.msl", &["spice-soi#17"]);
    let ran = b4soi.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vg.dc".to_string()), from: Some(0.0), to: Some(2.5), step: Some(0.5), print: ["floating.device.ids", "tied.device.ids", "floating.device.vth"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 6, &[(0, "Top.floating.device.ids", 9.94113e-19), (0, "Top.tied.device.ids", 2.968864e-19), (0, "Top.floating.device.vth", 1.212073), (3, "Top.floating.device.ids", 5.990136e-05), (3, "Top.tied.device.ids", 5.740275e-05), (3, "Top.floating.device.vth", 1.212073), (5, "Top.floating.device.ids", 0.0003138268), (5, "Top.tied.device.ids", 0.0003114889), (5, "Top.floating.device.vth", 1.212073)]);
}

#[test]
fn a_hisim2_transistor_runs_from_its_default_process() {
    // spice-soi#20 (run): `hisim2.msl`, each run as its command boxes run it.
    // spice-soi~0ce87cf8 "The 0.1 µm transistor carries 3.88 mA with 1 V on the gate, and its transconductance flattens..."
    // spice-soi~6e5e86d6 "Hisim2 reports its values on the instance, as m1.ids."
    let chapter = Chapter::read();
    let hisim2 = chapter.lone("hisim2.msl", &["spice-soi#20"]);
    let ran = hisim2.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vg.dc".to_string()), from: Some(0.0), to: Some(1.5), step: Some(0.25), print: ["m1.ids", "m1.gm"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 7, &[(0, "Top.m1.ids", 2.392206e-09), (0, "Top.m1.gm", 7.45602e-08), (3, "Top.m1.ids", 0.002048349), (3, "Top.m1.gm", 0.007022336), (6, "Top.m1.ids", 0.007616058), (6, "Top.m1.gm", 0.007299177)]);
}

#[test]
fn a_high_voltage_transistor_holds_its_current_to_forty_volts() {
    // spice-soi#23 (run): `hv.msl`, each run as its command boxes run it.
    // spice-soi~6e8ba00f "With 5 V on the gate the transistor saturates below 5 V of drain voltage at 0.245 mA and hold..."
    // spice-soi~fbdc2e8d "With 10 V on the gate it carries 4.6 mA."
    let chapter = Chapter::read();
    let hv = chapter.lone("hv.msl", &["spice-soi#23"]);
    let ran = hv.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vd.dc".to_string()), from: Some(0.0), to: Some(40.0), step: Some(5.0), print: ["m1.device.ids"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 9, &[(0, "Top.m1.device.ids", 0.0), (4, "Top.m1.device.ids", 0.0002474766), (8, "Top.m1.device.ids", 0.0002495837)]);
    let ran = hv.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vd.dc".to_string()), from: Some(0.0), to: Some(40.0), step: Some(10.0), print: ["m1.device.ids"].map(str::to_string).to_vec(), params: vec![("vg.dc".to_string(), piperine::HostValue::Text("10.0".to_string()))], ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 5, &[(0, "Top.m1.device.ids", 0.0), (2, "Top.m1.device.ids", 0.004605589), (4, "Top.m1.device.ids", 0.004636082)]);
}
