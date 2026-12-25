//! Scope: chapter 30 of the Book, "MOSFETs: the classic levels and the power MOSFET" (`spice-mos`, Part 3, the SPICE model library). Each listing of the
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
fn a_level_1_transistor_follows_the_square_law() {
    // spice-mos#1 (run): `mos1.msl`, each run as its command boxes run it.
    // spice-mos~a1140839 "With the gate at 2 V, 1 V above the threshold, the current at a drain voltage of 1 V is 50 µA..."
    // spice-mos~9458f9fc "With the gate at 5 V and the drain at 5 V, it is 500 µA/V² times 16 V² times 1.1: 8.80 mA."
    // spice-mos~eb61c045 "The transistor with the gate at 5 V leaves the linear region only at 4 V, which is why its cu..."
    let chapter = Chapter::read();
    let mos1 = chapter.lone("mos1.msl", &["spice-mos#1"]);
    let ran = mos1.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vd.dc".to_string()), from: Some(0.0), to: Some(5.0), step: Some(1.0), print: ["m1.id", "m2.id", "m3.id", "m4.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 6, &[(0, "Curves.m1.id", 0.0), (0, "Curves.m2.id", 0.0), (0, "Curves.m3.id", 0.0), (0, "Curves.m4.id", 0.0), (3, "Curves.m1.id", 0.00053), (3, "Curves.m2.id", 0.00212), (3, "Curves.m3.id", 0.00477), (3, "Curves.m4.id", 0.00795), (5, "Curves.m1.id", 0.00055), (5, "Curves.m2.id", 0.0022), (5, "Curves.m3.id", 0.00495), (5, "Curves.m4.id", 0.0088)]);
    let ran = mos1.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vd.dc".to_string()), from: Some(0.0), to: Some(5.0), step: Some(0.05), print: ["m1.id", "m2.id", "m3.id", "m4.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 101, &[(0, "Curves.m1.id", 0.0), (0, "Curves.m2.id", 0.0), (0, "Curves.m3.id", 0.0), (0, "Curves.m4.id", 0.0), (50, "Curves.m1.id", 0.000525), (50, "Curves.m2.id", 0.0021), (50, "Curves.m3.id", 0.00459375), (50, "Curves.m4.id", 0.00721875), (100, "Curves.m1.id", 0.00055), (100, "Curves.m2.id", 0.0022), (100, "Curves.m3.id", 0.00495), (100, "Curves.m4.id", 0.0088)]);
}

#[test]
fn a_cmos_inverter_switches_at_half_the_supply() {
    // spice-mos#4 (run): `inverter.msl`, each run as its command boxes run it.
    // spice-mos~d22421aa "The output is at 5 V while the input is below the N-channel threshold, and at 0 V once the in..."
    // spice-mos~b1997161 "In between both transistors conduct: the output crosses 2.5 V with the input at 2.5 V, where ..."
    let chapter = Chapter::read();
    let inverter = chapter.lone("inverter.msl", &["spice-mos#4"]);
    let ran = inverter.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vin.dc".to_string()), from: Some(0.0), to: Some(5.0), step: Some(0.5), print: ["y", "mn.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 11, &[(0, "Inverter.y", 5.0), (0, "Inverter.mn.id", 5.01e-12), (5, "Inverter.y", 2.5), (5, "Inverter.mn.id", 0.00118125), (10, "Inverter.y", 1.2525e-09), (10, "Inverter.mn.id", 5.010001e-12)]);
}

#[test]
fn the_later_levels_carry_less_current_in_a_short_channel() {
    // spice-mos#7 (run): `levels.msl`, each run as its command boxes run it.
    // spice-mos~8f4c5e58 "At 5 V level 1 gives 2.51 mA, level 2 gives 1.93 mA and level 3 gives 1.50 mA."
    // spice-mos~4bbdcca6 "Level 9 gives the same current as level 3 to every digit: it has level 3's equation for the d..."
    let chapter = Chapter::read();
    let levels = chapter.lone("levels.msl", &["spice-mos#7"]);
    let ran = levels.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vd.dc".to_string()), from: Some(0.0), to: Some(5.0), step: Some(1.0), print: ["m1.id", "m2.id", "m3.id", "m9.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 6, &[(0, "Levels.m1.id", 0.0), (0, "Levels.m2.id", 0.0), (0, "Levels.m3.id", 0.0), (0, "Levels.m9.id", 0.0), (3, "Levels.m1.id", 0.002506982), (3, "Levels.m2.id", 0.001682238), (3, "Levels.m3.id", 0.001349998), (3, "Levels.m9.id", 0.001349998), (5, "Levels.m1.id", 0.002506982), (5, "Levels.m2.id", 0.001934339), (5, "Levels.m3.id", 0.001502703), (5, "Levels.m9.id", 0.001502703)]);
}

#[test]
fn a_power_mosfet_card_gives_its_datasheet_curves() {
    // spice-mos#10 (run): `vdmos.msl`, each run as its command boxes run it.
    // spice-mos~e39df63e "With 4.5 V on the gate, 1 V above the threshold, the transistor saturates at about 11 A."
    // spice-mos~753fcf54 "With 10 V it never saturates in this sweep: it is a resistor, and carries 213 A at 10 V."
    // spice-mos~9be2ac9e "At 25 °C the transistor carries 11.67 A at 0.5 V: 42.8 m&Omega;, of which 35 m&Omega; are rd ..."
    // spice-mos~ae2fc99e "At 125 °C it carries 7.12 A: 70.2 m&Omega;, 1.64 times as much."
    let chapter = Chapter::read();
    let vdmos = chapter.lone("vdmos.msl", &["spice-mos#10"]);
    let ran = vdmos.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vd.dc".to_string()), from: Some(0.0), to: Some(10.0), step: Some(2.0), print: ["m1.id", "m2.id", "m3.id", "m4.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 6, &[(0, "Curves.m1.id", 0.0), (0, "Curves.m2.id", 0.0), (0, "Curves.m3.id", 0.0), (0, "Curves.m4.id", 0.0), (3, "Curves.m1.id", 11.23022), (3, "Curves.m2.id", 23.50309), (3, "Curves.m3.id", 57.33524), (3, "Curves.m4.id", 133.7523), (5, "Curves.m1.id", 11.60856), (5, "Curves.m2.id", 24.26165), (5, "Curves.m3.id", 59.06582), (5, "Curves.m4.id", 213.1646)]);
    let ran = vdmos.run(RequestOverrides { analysis: Some("dc".to_string()), sweep: Some("vd.dc".to_string()), from: Some(0.0), to: Some(10.0), step: Some(0.1), print: ["m1.id", "m2.id", "m3.id", "m4.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 101, &[(0, "Curves.m1.id", 0.0), (0, "Curves.m2.id", 0.0), (0, "Curves.m3.id", 0.0), (0, "Curves.m4.id", 0.0), (50, "Curves.m1.id", 11.13518), (50, "Curves.m2.id", 23.31223), (50, "Curves.m3.id", 56.89878), (50, "Curves.m4.id", 112.3665), (100, "Curves.m1.id", 11.60856), (100, "Curves.m2.id", 24.26165), (100, "Curves.m3.id", 59.06582), (100, "Curves.m4.id", 213.1646)]);
    let ran = vdmos.run(RequestOverrides { analysis: Some("op".to_string()), temp: Some(25.0), print: ["m4.id"].map(str::to_string).to_vec(), params: vec![("vd.dc".to_string(), piperine::HostValue::Text("0.5".to_string()))], ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("Curves.m4.id", 11.67278)]);
    let ran = vdmos.run(RequestOverrides { analysis: Some("op".to_string()), temp: Some(125.0), print: ["m4.id"].map(str::to_string).to_vec(), params: vec![("vd.dc".to_string(), piperine::HostValue::Text("0.5".to_string()))], ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::point(&ran, &[("Curves.m4.id", 7.12417)]);
}

#[test]
fn a_gate_waits_on_its_plateau_while_the_drain_swings() {
    // spice-mos#17 (run): `switching.msl`, each run as its command boxes run it.
    // spice-mos~22639b66 "The drive rises at 50 ns."
    // spice-mos~ab59bfa8 "The gate climbs to 5.7 V by 70 ns and is still there at 80 ns, while the drain falls from 48 ..."
    // spice-mos~7297ae64 "Only when the drain is down does the gate go on to 10 V."
    // spice-mos~bff6141e "Turn-off is the mirror image: the drive falls at 455 ns, the gate drops to a plateau near 3.4..."
    // spice-mos~97d1ee3c "The two plateaus differ at the pin, 5.7 V and 3.4 V, though the transistor needs the same 4.4..."
    let chapter = Chapter::read();
    let switching = chapter.lone("switching.msl", &["spice-mos#17"]);
    let ran = switching.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(6e-07), print_step: Some(1e-08), print: ["g", "d", "m1.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 61, &[(0, "Switching.g", 0.0), (0, "Switching.d", 48.63328), (0, "Switching.m1.id", 8.24421e-32), (30, "Switching.g", 9.988961), (30, "Switching.d", 0.4326271), (30, "Switching.m1.id", 10.00062), (60, "Switching.g", 0.02536826), (60, "Switching.d", 48.53774), (60, "Switching.m1.id", 1.464695e-31)]);
    let ran = switching.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(6e-07), print_step: Some(1e-09), print: ["g", "d", "m1.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 601, &[(0, "Switching.g", 0.0), (0, "Switching.d", 48.63328), (0, "Switching.m1.id", 8.24421e-32), (300, "Switching.g", 9.988961), (300, "Switching.d", 0.4326271), (300, "Switching.m1.id", 10.00062), (600, "Switching.g", 0.02536826), (600, "Switching.d", 48.53774), (600, "Switching.m1.id", 1.464695e-31)]);
}

#[test]
fn a_body_diode_adds_its_recovery_to_the_turn_on_current() {
    // spice-mos#21 (run): `bridge.msl`, each run as its command boxes run it.
    // spice-mos~99f23f71 "Before the edge the middle node is 0.84 V below ground: the low transistor's body diode carri..."
    // spice-mos~587bac46 "The high transistor turns on and the supply current i(l1) rises, but it does not stop at 10 A."
    // spice-mos~5600d778 "At 80 ns it is 26.8 A, because the diode is now conducting 8.3 A in reverse and the snubber i..."
    // spice-mos~42d1cc7c "The middle node overshoots the 48 V supply to 60 V at 90 ns and settles as the diode's revers..."
    let chapter = Chapter::read();
    let bridge = chapter.lone("bridge.msl", &["spice-mos#21"]);
    let ran = bridge.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(2e-07), print_step: Some(1e-08), print: ["mid", "i(l1)", "low.idio"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 21, &[(0, "Bridge.mid", -0.8361417), (0, "i(Bridge.l1)", 5.892211e-11), (0, "Bridge.low.idio", 10.00008), (10, "Bridge.mid", 53.12364), (10, "i(Bridge.l1)", 15.14979), (10, "Bridge.low.idio", -4.486632), (20, "Bridge.mid", 47.72961), (20, "i(Bridge.l1)", 10.36141), (20, "Bridge.low.idio", -0.3735835)]);
    let ran = bridge.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(3e-07), print_step: Some(1e-09), print: ["mid", "i(l1)", "low.idio"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 301, &[(0, "Bridge.mid", -0.8361417), (0, "i(Bridge.l1)", 5.892211e-11), (0, "Bridge.low.idio", 10.00008), (150, "Bridge.mid", 48.13517), (150, "i(Bridge.l1)", 11.26515), (150, "Bridge.low.idio", -1.30424), (300, "Bridge.mid", 47.58089), (300, "i(Bridge.l1)", 10.02964), (300, "Bridge.low.idio", -0.03064634)]);
}

#[test]
fn a_power_mosfet_on_resistance_climbs_as_it_heats() {
    // spice-mos#24 (run): `heating.msl`, each run as its command boxes run it.
    // spice-mos~8cf8a698 "The transistor turns on into 7.7 A."
    // spice-mos~901cd0a7 "In the row at 0.25 s its drain is at 0.416 V; at 1.5 s it is at 0.490 V, with the current alm..."
    // spice-mos~ecf815df "The dissipation at the end, 0.490 V times 7.67 A, is 3.76 W, and 3.76 W times the 21 K/W of t..."
    let chapter = Chapter::read();
    let heating = chapter.lone("heating.msl", &["spice-mos#24"]);
    let ran = heating.run(RequestOverrides { analysis: Some("transient".to_string()), stop: Some(1.5), print_step: Some(0.25), print: ["d", "junction", "case", "m1.id"].map(str::to_string).to_vec(), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    Stated::table(&ran, 7, &[(0, "Heating.d", 12.0), (0, "Heating.junction", 5.544e-09), (0, "Heating.case", 5.28e-09), (0, "Heating.m1.id", 6.21228e-32), (3, "Heating.d", 0.4751831), (3, "Heating.junction", 71.8283), (3, "Heating.case", 68.40791), (3, "Heating.m1.id", 7.683211), (6, "Heating.d", 0.4903652), (6, "Heating.junction", 78.53866), (6, "Heating.case", 74.79872), (6, "Heating.m1.id", 7.67309)]);
}
