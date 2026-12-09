//! The fired and boundary changes of a microstep come from a list of the nets that moved (DP-P4 AC 4): the store
//! lists the nets written with a change, the array nets an element of which changed and the event nets fired, in id
//! order and each once, whatever the number of nets; a new microstep starts the list empty and a rewind takes back
//! what it undoes.

use piperine_abi::layout::{HIGH, LOW};
use piperine_digital_solver::net::{DigitalNetId, DigitalNetSpec};
use piperine_digital_solver::store::Store;

/// A store of many nets, a few of each kind at known ids.
struct ManyNets;

/// How many one-byte nets the store holds before the event and the array.
const BITS: u32 = 1000;
/// The event net.
const EVENT: DigitalNetId = DigitalNetId(BITS);
/// The array net of eight one-byte elements.
const ARRAY: DigitalNetId = DigitalNetId(BITS + 1);

impl ManyNets {
    /// The store, in its first microstep after the one it starts in.
    fn store() -> Store {
        let mut specs: Vec<DigitalNetSpec> = (0..BITS).map(|i| DigitalNetSpec::discrete(&format!("b{i}"), 1, 1)).collect();
        specs.push(DigitalNetSpec::event("e"));
        specs.push(DigitalNetSpec::array("arr", 1, 1, 8));
        let mut store = Store::new(&specs);
        store.begin_microstep();
        store
    }

    /// The nets the store lists as moved in its microstep.
    fn changed(store: &Store) -> Vec<DigitalNetId> {
        let mut nets = vec![DigitalNetId(7)];
        store.changed_nets_into(&mut nets);
        nets
    }
}

#[test]
fn the_changes_of_a_microstep_come_from_the_changed_nets() {
    let mut store = ManyNets::store();
    assert_eq!(ManyNets::changed(&store), [], "nothing moved yet; the list it fills is emptied first");
    store.write(DigitalNetId(900), 0, &HIGH);
    store.write(DigitalNetId(3), 0, &HIGH);
    store.write(DigitalNetId(3), 0, &LOW);
    store.write(DigitalNetId(42), 0, &LOW);
    store.fire(EVENT);
    store.fire(EVENT);
    store.write_element(ARRAY, 5, 0, &HIGH);
    assert_eq!(
        ManyNets::changed(&store),
        [DigitalNetId(3), DigitalNetId(900), EVENT, ARRAY],
        "in id order, each once; net 42 kept its zero bytes, so it is no change"
    );
    store.begin_microstep();
    assert_eq!(ManyNets::changed(&store), [], "a new microstep starts the list empty");
    store.write(DigitalNetId(900), 0, &HIGH);
    assert_eq!(ManyNets::changed(&store), [], "the same bytes again are no change");
    store.write(DigitalNetId(900), 0, &LOW);
    assert_eq!(ManyNets::changed(&store), [DigitalNetId(900)]);
}

#[test]
fn a_rewound_microstep_leaves_no_changed_net() {
    let mut store = ManyNets::store();
    store.write(DigitalNetId(10), 0, &HIGH);
    let mark = store.mark();
    store.write(DigitalNetId(20), 0, &HIGH);
    store.fire(EVENT);
    assert_eq!(ManyNets::changed(&store), [DigitalNetId(10), DigitalNetId(20), EVENT]);
    store.begin_microstep();
    store.write(DigitalNetId(30), 0, &HIGH);
    store.write_element(ARRAY, 1, 0, &HIGH);
    assert_eq!(ManyNets::changed(&store), [DigitalNetId(30), ARRAY], "the marked span keeps the earlier microstep's");
    store.rewind(&mark);
    assert_eq!(ManyNets::changed(&store), [DigitalNetId(10)], "back at the mark: what it undid is gone, what came before stays");
    store.begin_microstep();
    assert_eq!(ManyNets::changed(&store), []);
    store.release(mark);
}

#[test]
fn a_released_mark_leaves_only_the_current_microstep_listed() {
    // a run that marks every step and releases it keeps the lists of one microstep, not of the whole run
    let mut store = ManyNets::store();
    for step in 0..100u32 {
        let mark = store.mark();
        store.begin_microstep();
        store.write(DigitalNetId(step % 50), 0, if step < 50 { &HIGH } else { &LOW });
        store.fire(EVENT);
        store.release(mark);
    }
    assert_eq!(store.listed_nets(), 2, "the net written and the event fired in the last microstep");
    assert_eq!(ManyNets::changed(&store), [DigitalNetId(49), EVENT]);
}

#[test]
fn an_array_net_written_again_after_a_rewind_is_listed_again() {
    // a look-ahead that lands rewinds its instant, and the owner runs the instant again: the same element is written
    // in the microstep of the same number, and the array net is a changed net of it as it was the first time
    let mut store = ManyNets::store();
    let mark = store.mark();
    store.begin_microstep();
    store.write_element(ARRAY, 5, 0, &HIGH);
    store.write(DigitalNetId(3), 0, &HIGH);
    assert_eq!(ManyNets::changed(&store), [DigitalNetId(3), ARRAY]);
    store.rewind(&mark);
    assert!(!store.changed(ARRAY), "the rewind takes the array net's change back with its element");
    store.begin_microstep();
    assert!(!store.changed(ARRAY), "the microstep run again starts with no change of the array net");
    store.write_element(ARRAY, 5, 0, &HIGH);
    store.write(DigitalNetId(3), 0, &HIGH);
    assert_eq!(ManyNets::changed(&store), [DigitalNetId(3), ARRAY], "the element written again lists its net again");
    store.release(mark);
}
