//! A force of the host's over a net of the engine: its writers, a rewind, an element, a cycle (feature `host-iii`).

use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};
use piperine_digital_solver::store::Store;

/// A net of two bytes.
const PAIR: DigitalNetId = DigitalNetId(0);
/// An array net of four elements of one byte, each 5 at first.
const LINES: DigitalNetId = DigitalNetId(1);

/// The stores the tests of the overlay write.
struct ForcedStore;

impl ForcedStore {
    /// A store of `PAIR`, holding `[1, 2]`, and `LINES`, in the microstep after.
    fn store() -> Store {
        let lines = DigitalNetSpec { initial_value: vec![5], ..DigitalNetSpec::array("lines", 1, 1, 4) };
        let mut store = Store::new(&[DigitalNetSpec::discrete("pair", 2, 1), lines]);
        assert!(store.write(PAIR, 0, &[1, 2]));
        store.begin_microstep();
        store
    }

    /// Forces `net`, or its `element`, to `bytes`, over what its writers gave it.
    fn force(store: &mut Store, net: DigitalNetId, element: Option<u64>, bytes: &[u8]) {
        let under = store.lift_force(net, element).unwrap_or_else(|| store.value_at(net, element).to_vec());
        match element {
            Some(element) => store.write_element(net, element, 0, bytes),
            None => store.write(net, 0, bytes),
        };
        store.lay_force(net, element, under);
    }
}

#[test]
fn a_write_under_a_force_reports_no_change() {
    let mut store = ForcedStore::store();
    ForcedStore::force(&mut store, PAIR, None, &[8, 9]);
    assert_eq!((store.value(PAIR), store.previous(PAIR)), (&[8u8, 9][..], &[1u8, 2][..]), "the force is a change of the net");
    assert_eq!(store.written(PAIR, None), [1, 2], "what the writers gave is under it");

    store.begin_microstep();
    assert!(!store.write(PAIR, 1, &[7]), "a write under the force is no change");
    assert!(!store.changed(PAIR));
    assert_eq!(store.value(PAIR), [8, 9], "nor is it read");
    assert_eq!(store.written(PAIR, None), [1, 7], "the byte not written keeps the writers' value, not the forced one");

    assert_eq!(store.lift_force(PAIR, None), Some(vec![1, 7]));
    assert_eq!(store.lift_force(PAIR, None), None, "one release ends the force");
    assert!(store.write(PAIR, 0, &[1, 7]), "and a write is a change again");
    assert_eq!(store.previous(PAIR), [8, 9]);
}

#[test]
fn a_rewind_takes_back_a_force() {
    let mut store = ForcedStore::store();
    let clean = store.clone();
    // a force and a write under it
    let mark = store.mark();
    ForcedStore::force(&mut store, PAIR, None, &[8, 9]);
    store.write(PAIR, 0, &[3]);
    store.rewind(&mark);
    store.release(mark);
    assert_eq!(store, clean, "no force is left");
    assert!(store.write(PAIR, 0, &[4]), "a write is seen");

    // a write under a force made before the mark, a second force and the release
    ForcedStore::force(&mut store, PAIR, None, &[8, 9]);
    let forced = store.clone();
    let mark = store.mark();
    store.begin_microstep();
    store.write(PAIR, 0, &[3]);
    ForcedStore::force(&mut store, PAIR, None, &[6, 6]);
    assert_eq!(store.lift_force(PAIR, None), Some(vec![3, 2]));
    store.rewind(&mark);
    store.release(mark);
    assert_eq!(store, forced, "the first force lies over the net again");
    assert_eq!((store.value(PAIR), store.written(PAIR, None)), (&[8u8, 9][..], &[4u8, 2][..]));
}

#[test]
fn one_element_is_forced_alone() {
    let mut store = ForcedStore::store();
    ForcedStore::force(&mut store, LINES, Some(2), &[1]);
    assert_eq!(store.element_value(LINES, 2), [1]);
    assert_eq!(store.written(LINES, Some(2)), [5], "the element's initial value is under it");
    store.begin_microstep();
    assert!(!store.write_element(LINES, 2, 0, &[7]), "the forced element does not move");
    assert!(!store.element_changed(LINES, 2));
    assert!(store.write_element(LINES, 1, 0, &[7]), "its neighbour does");
    assert_eq!([0, 1, 2, 3].map(|element| store.element_value(LINES, element)[0]), [5, 7, 1, 5]);
    assert_eq!(store.lift_force(LINES, Some(2)), Some(vec![7]));
}
