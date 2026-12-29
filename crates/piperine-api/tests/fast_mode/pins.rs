//! LF-F6: a run that gives no fast step is, bit for bit, the run of the commit before the fast transient. The numbers were
//! taken on that commit.

use crate::circuit::Circuit;

#[test]
fn a_normal_run_keeps_its_steps_rejections_table_and_records() {
    let pins = [
        (Circuit::BUCK, (10715, 14, 0), 12268012480816243314),
        (Circuit::RING, (1792, 0, 0), 11208374355168240982),
        (Circuit::TANK, (1796, 1, 0), 13735190129253139515),
    ];
    let taken: Vec<_> = pins.iter().map(|(circuit, ..)| circuit.run()).map(|ran| (ran.steps(), ran.fingerprint())).collect();
    assert_eq!(taken, pins.map(|(_, steps, fingerprint)| (steps, fingerprint)));
}
