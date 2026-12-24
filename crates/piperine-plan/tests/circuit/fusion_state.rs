//! The flat state of a fused domain (design.md §8.2): internal nets as aligned slots of `registers` and `derived`, a
//! previous slot where a member reads `PREVIOUS`, the initial block, and the nets and params that cross the edge.

use piperine_plan::{BoundarySource, FusedSlot, SlotWriter};

use crate::fusion_source::{CLOCK, DpwmSource, FusionSource, SOURCE};

/// A registered stage with one combinational definition, and a reader that stays out (its commit waits 1 ns).
const STAGES: &str = "module Stage(in clk: Bit, in d: Bit<u32>, out q: Bit<u32> = 0) {\n    signal x: Bit<u32>;\n    x = (d ^ (d >> 3)) + 7;\n}\n\
digital for Stage {\n    on clk.rise() {\n        q <- x;\n    }\n}\n\
module Late(in clk: Bit, in d: Bit<u32>, out q: Bit<u32> = 0) {}\ndigital for Late {\n    on clk.rise() {\n        q <- d after 1n;\n    }\n}\n\n";

/// A counter that remembers whether its last edge moved it, from `q.prev()`.
const EDGE: &str = "module Edge(in clk: Bit, out q: Bit<u8> = 3, out moved: Bit = false) {\n    signal wide: Bit<u32> = 57005;\n}\n\
digital for Edge {\n    on clk.rise() {\n        q <- q + 1;\n        moved <- q.prev() != q;\n        wide <- wide + 1;\n    }\n}\n\n";

/// Reads the slots of a state.
struct Slots;

impl Slots {
    /// The names of `slots`.
    fn names(slots: &[FusedSlot]) -> Vec<&str> {
        slots.iter().map(|slot| slot.name.as_str()).collect()
    }

    /// `(offset, length, align)` of every item of a pin's layout, checked to lie inside `size`, aligned and apart.
    fn assert_laid_apart(items: &[(u32, u32, u32)], size: u32, pin: &str) {
        for (offset, length, align) in items {
            assert_eq!(offset % align, 0, "{pin}: offset {offset} at alignment {align}");
            assert!(offset + length <= size, "{pin}: {offset}+{length} past the size {size}");
        }
        for (i, a) in items.iter().enumerate() {
            for b in &items[i + 1..] {
                assert!(a.0 + a.1 <= b.0 || b.0 + b.1 <= a.0, "{pin}: {a:?} and {b:?} overlap");
            }
        }
    }
}

#[test]
fn an_internal_net_is_a_slot_and_a_net_read_outside_is_a_boundary_pin() {
    let source = format!(
        "{CLOCK}{SOURCE}{STAGES}module Top() {{\n    signal clk: Bit;\n    signal s0: Bit<u32>;\n    signal s1: Bit<u32>;\n    signal s2: Bit<u32>;\n    signal z: Bit<u32>;\n\
         \x20   let osc = Osc(clk);\n    let src = Src(clk, s0);\n    let st1 = Stage(clk, s0, s1);\n    let st2 = Stage(clk, s1, s2);\n    let late = Late(clk, s2, z);\n}}\n"
    );
    let design = FusionSource::of(&source, "Top");
    let (domain, boundary, state) = design.only_domain();
    assert_eq!(design.member_paths(&[domain]), [vec!["Top.src", "Top.st1", "Top.st2"]]);
    assert_eq!(Slots::names(&state.registers), ["Top.s0", "Top.s1"]);
    assert!(state.registers.iter().all(|slot| slot.writer == SlotWriter::Register && slot.length == 4));
    assert_eq!(Slots::names(&state.derived), ["Top.st1.x", "Top.st2.x"]);
    assert!(state.derived.iter().all(|slot| slot.writer == SlotWriter::Definition));
    let outputs: Vec<(&str, SlotWriter)> = boundary.outputs.iter().map(|o| (o.name.as_str(), o.writer)).collect();
    assert_eq!(outputs, [("Top.s2", SlotWriter::Register)], "`late` reads s2");
    let inputs: Vec<&str> = boundary.inputs.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(inputs, ["Top.clk"]);
    assert!(boundary.inputs[0].aspects.value && boundary.inputs[0].aspects.changed, "an edge reads the clock's value and change");
    // a slot is internal, and no boundary net is a slot
    assert!(state.slot(&boundary.outputs[0].net).is_none());
    // one trigger byte per member reaction, one mask bit per register
    assert_eq!(state.triggers.len(), 3);
    assert_eq!(state.mask.1, 1);
}

#[test]
fn every_slot_is_aligned_and_none_overlap() {
    let design = FusionSource::of(&DpwmSource::design(), "Top");
    let (_, _, state) = design.only_domain();
    assert!(state.registers.len() >= 6, "the DPWM's registers: {:?}", Slots::names(&state.registers));
    let mut registers: Vec<(u32, u32, u32)> = state.registers.iter().chain(&state.register_previous).map(|s| (s.offset, s.length, s.align)).collect();
    registers.push((state.mask.0, state.mask.1, 1));
    Slots::assert_laid_apart(&registers, state.registers_size, "registers");
    let mut derived: Vec<(u32, u32, u32)> = state.derived.iter().chain(&state.derived_previous).map(|s| (s.offset, s.length, s.align)).collect();
    derived.extend(state.changed.iter().map(|b| (b.offset, 1, 1)));
    derived.extend(state.triggers.iter().map(|b| (b.offset, 1, 1)));
    Slots::assert_laid_apart(&derived, state.derived_size, "derived");
    assert_eq!(state.mask.1, (state.registers.len() as u32).div_ceil(8));
}

#[test]
fn a_register_whose_previous_is_read_has_a_previous_slot() {
    let source = format!("{CLOCK}{EDGE}module Top() {{\n    signal clk: Bit;\n    signal q: Bit<u8>;\n    signal moved: Bit;\n    let osc = Osc(clk);\n    let edge = Edge(clk, q, moved);\n}}\n");
    let design = FusionSource::of(&source, "Top");
    let (_, _, state) = design.only_domain();
    assert_eq!(Slots::names(&state.registers), ["Top.q", "Top.moved", "Top.edge.wide"]);
    assert_eq!(Slots::names(&state.register_previous), ["Top.q"], "only `q` is read through `prev()`");
    let (q, previous) = (&state.registers[0], &state.register_previous[0]);
    assert_eq!((previous.length, previous.align), (q.length, q.align));
    assert_ne!(previous.offset, q.offset);
}

#[test]
fn the_initial_block_holds_each_members_initial_value() {
    let source = format!("{CLOCK}{EDGE}module Top() {{\n    signal clk: Bit;\n    signal q: Bit<u8>;\n    signal moved: Bit;\n    let osc = Osc(clk);\n    let edge = Edge(clk, q, moved);\n}}\n");
    let design = FusionSource::of(&source, "Top");
    let (_, _, state) = design.only_domain();
    let block = state.initial_registers();
    assert_eq!(block.len() as u32, state.registers_size);
    let at = |slot: &FusedSlot| block[slot.offset as usize..(slot.offset + slot.length) as usize].to_vec();
    assert_eq!(at(&state.registers[0]), [3], "q = 3");
    assert_eq!(at(&state.registers[1]), [0], "moved = false");
    assert_eq!(at(&state.registers[2]), 57005u32.to_le_bytes(), "wide = 57005");
    assert_eq!(at(&state.register_previous[0]), [3], "before its first change, q's previous value is its initial one");
    assert_eq!(block[state.mask.0 as usize], 0, "the mask starts clear");
}

#[test]
fn a_members_param_is_a_boundary_input() {
    let source = format!(
        "{CLOCK}module Add(in clk: Bit, out q: Bit<u32> = 0) {{\n    step: u32 = 2;\n}}\ndigital for Add {{\n    on clk.rise() {{\n        q <- q + step;\n    }}\n}}\n\
         module Top() {{\n    signal clk: Bit;\n    signal q: Bit<u32>;\n    let osc = Osc(clk);\n    let add = Add(clk, q) {{ step: 5 }};\n}}\n"
    );
    let design = FusionSource::of(&source, "Top");
    let (_, boundary, _) = design.only_domain();
    let add = design.instance("Top.add");
    let param = boundary.inputs.iter().find(|i| i.source == BoundarySource::Param { instance: add, param: 0 }).expect("the param `step` is an input");
    assert_eq!(param.name, "Top.add.step");
    assert!(param.aspects.value && !param.aspects.changed);
}

#[test]
fn a_net_that_starts_at_a_param_crosses_the_edge_with_that_param() {
    // `q` of each counter would be a register slot, whose start is bytes of the unit's shape; it starts at a param of the member
    let source = format!(
        "{CLOCK}module Count(in clk: Bit, in d: Bit<u32>, out q: Bit<u32> = first) {{\n    first: u32 = 0;\n}}\n\
         digital for Count {{\n    on clk.rise() {{\n        q <- d + 1;\n    }}\n}}\n\
         module Top() {{\n    signal clk: Bit;\n    signal a: Bit<u32>;\n    signal b: Bit<u32>;\n    let osc = Osc(clk);\n\
         \x20   let one = Count(clk, b, a) {{ first: 5 }};\n    let two = Count(clk, a, b) {{ first: 9 }};\n}}\n"
    );
    let design = FusionSource::of(&source, "Top");
    let (_, boundary, state) = design.only_domain();
    assert_eq!(Slots::names(&state.registers), Vec::<&str>::new());
    let outputs: Vec<&str> = boundary.outputs.iter().map(|output| output.name.as_str()).collect();
    assert_eq!(outputs, ["Top.a", "Top.b"]);
    let params: Vec<&str> = boundary.inputs.iter().filter(|input| matches!(input.source, BoundarySource::Param { .. })).map(|input| input.name.as_str()).collect();
    assert_eq!(params, ["Top.one.first", "Top.two.first"]);
}
