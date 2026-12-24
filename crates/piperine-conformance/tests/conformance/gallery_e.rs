//! The walkthroughs of the digital gallery (Appendix E): the rows the closure's `every_fence_of_e_runs` does not reach, on the
//! gallery's models with a root module of their own. Every expected value is written from the row.

use piperine_api::{CompositeCell, Failure, RequestOverrides, TableCell};

use crate::gallery_d::{GalleryBench, GalleryReading};
use crate::gallery_f::WalkthroughRun;

/// The `Driven` value of an operating-point cell: the level as the host writes it and the name of its strength.
struct DrivenCell;

impl DrivenCell {
    /// Asserts that `cell` is the `Driven` value `level` at strength `strength`.
    fn assert(cell: &TableCell, level: &str, strength: &str) {
        let TableCell::Composite(composite) = cell else { panic!("a `Driven`, found {cell:?}") };
        let CompositeCell::Struct { fields, .. } = composite.as_ref() else { panic!("a `Driven`, found {cell:?}") };
        let [(_, CompositeCell::Scalar(TableCell::Text(found))), (_, CompositeCell::Variant { variant, .. })] = fields.as_slice() else {
            panic!("a `Driven`, found {fields:?}")
        };
        assert_eq!((found.as_str(), variant.as_str()), (level, strength));
    }
}

/// E.1: the flip-flop of `u8`.
struct FlipFlop;

impl FlipFlop {
    /// Two flip-flops on one clock: one whose `d` a timed reaction commits with the edge, one whose `d` a reaction of the
    /// edge commits.
    const SAME_MICROSTEP: &str = "\
module Stimulus(out clk: Bit = false, out d: Bit<u8> = 5) {}
digital for Stimulus {
    on at(10n) { clk <- true; d <- 6; }
    on at(12n) { clk <- false; }
    on at(20n) { clk <- true; }
}
module Counter(in clk: Bit, out n: Bit<u8> = 40) {}
digital for Counter { on clk.rise() { n <- n + 1; } }
module Gallery() {
    signal clk: Bit;
    signal same: Bit<u8>;
    signal reacted: Bit<u8>;
    signal q_same: Bit<u8>;
    signal q_reacted: Bit<u8>;
    signal held: Bit = true;
    let stimulus = Stimulus(clk, same);
    let counter = Counter(clk, reacted);
    let first = Dff::<u8>(clk, held, same, q_same) { reset: 9 };
    let second = Dff::<u8>(clk, held, reacted, q_reacted) { reset: 9 };
}
";
}

#[test]
fn e1_a_clock_that_starts_high_has_not_risen() {
    let root = "module Gallery() {\n    signal clk: Bit = true;\n    signal rst_n: Bit = true;\n    signal d: Bit<u8> = 5;\n    signal q: Bit<u8>;\n    let flop = Dff::<u8>(clk, rst_n, d, q) { reset: 9 };\n}\n";
    let point = GalleryBench::placed("E.1", root).operating_point(&["q"]);
    assert_eq!(point.value(0), &TableCell::Integer(9));
}

#[test]
fn e1_a_reset_low_from_the_start_changes_and_has_not_fallen() {
    let root = "module Listener(in rst_n: Bit, in q: Bit<u8>) {}\n\
                digital for Listener { on rst_n.changed() { emit(\"reset\", level: rst_n); } on rst_n.fall() { emit(\"fell\"); } on q.changed() { emit(\"out\", q: q); } }\n\
                module Gallery() {\n    signal clk: Bit = false;\n    signal rst_n: Bit = false;\n    signal d: Bit<u8> = 5;\n    signal q: Bit<u8>;\n    let flop = Dff::<u8>(clk, rst_n, d, q) { reset: 9 };\n    let listener = Listener(rst_n, q);\n}\n";
    let run = WalkthroughRun::transient(GalleryBench::placed("E.1", root).program(), 1e-9, &["q"]);
    assert_eq!(run.records("listener", "reset"), [(0, 0, "level=false".to_string())]);
    assert_eq!(run.records("listener", "out"), [(0, 0, "q=9".to_string())]);
    assert_eq!(run.records("listener", "fell"), []);
}

#[test]
fn e1_the_edge_reads_what_its_microstep_settled() {
    // `d` committed for the edge's own microstep is read; `d` committed by a reaction of that microstep is read at the next
    let run = GalleryBench::placed("E.1", FlipFlop::SAME_MICROSTEP).transient(30e-9, Some(2e-9), &["q_same", "q_reacted"]);
    let first = run.row_at(12e-9, 1e-15);
    assert_eq!((run.cell(first, 1), run.cell(first, 2)), (&TableCell::Integer(6), &TableCell::Integer(40)));
    assert_eq!(run.cell(run.row_at(22e-9, 1e-15), 2), &TableCell::Integer(41));
}

#[test]
fn e2_a_change_of_d_reaches_q_one_microstep_later() {
    // at 3 ns `d` and `mark` are committed together and apply at microstep n + 1, where the latch commits `q <- d`: a reaction
    // of that microstep still reads the old `q`, one of the next reads the new
    let root = "module Stimulus(out en: Bit = true, out d: Bit<Option<u8>>, out mark: Bit = false) {}\n\
                digital for Stimulus { on at(1n) { d <- Some(1); } on at(3n) { d <- Some(2); mark <- true; } }\n\
                module Probe(in mark: Bit, in held: Bit<Option<u8>>, out first: Bit<u8> = 0, out second: Bit<u8> = 0) { signal again: Bit = false; }\n\
                digital for Probe { on mark.rise() { first <- held.unwrap_or(255); again <- true; } on again.rise() { second <- held.unwrap_or(255); } }\n\
                module Gallery() {\n    signal en: Bit;\n    signal d: Bit<Option<u8>>;\n    signal mark: Bit;\n    signal held: Bit<Option<u8>>;\n    signal first: Bit<u8>;\n    signal second: Bit<u8>;\n    let stimulus = Stimulus(en, d, mark);\n    let latch = DLatch::<Option<u8>>(en, d, held);\n    let probe = Probe(mark, held, first, second);\n}\n";
    let run = GalleryBench::placed("E.2", root).transient(4e-9, Some(1e-9), &["first", "second"]);
    let row = run.row_at(4e-9, 1e-15);
    assert_eq!((run.cell(row, 1), run.cell(row, 2)), (&TableCell::Integer(1), &TableCell::Integer(2)));
}

/// E.2: the latch and the set-reset latch.
struct Latches;

impl Latches {
    /// The set-reset latch alone, driven by the statements `stimulus`.
    fn set_reset(stimulus: &str) -> GalleryBench {
        let root = format!(
            "module Stimulus(out s: Bit = false, out r: Bit = false) {{}}\ndigital for Stimulus {{ {stimulus} }}\n\
             module Gallery() {{\n    signal s: Bit;\n    signal r: Bit;\n    signal q: Bit;\n    signal qn: Bit;\n    let stimulus = Stimulus(s, r);\n    let gates = SrLatch(s, r, q, qn);\n}}\n"
        );
        GalleryBench::placed("E.2", &root)
    }

    /// Asserts the levels `(q, qn)` of the run `run` at each of `samples`.
    fn assert_outputs(run: &GalleryReading, samples: &[(f64, bool, bool)]) {
        for &(time, q, qn) in samples {
            let row = run.row_at(time, 1e-15);
            assert_eq!((run.cell(row, 1), run.cell(row, 2)), (&TableCell::Bool(q), &TableCell::Bool(qn)), "at {time:e} s");
        }
    }

    /// The root that shows the latch of `Option<u8>` as a `u8`, with the statements `rest`.
    fn shown(rest: &str) -> GalleryBench {
        let root = format!("module Show(in x: Bit<Option<u8>>, out y: Bit<u8>) {{ y = x.unwrap_or(255); }}\n{rest}");
        GalleryBench::placed("E.2", &root)
    }
}

#[test]
fn e2_the_latch_is_transparent_from_the_start() {
    let root = "module Gallery() {\n    signal en: Bit = true;\n    signal d: Bit<Option<u8>> = Some(1);\n    signal held: Bit<Option<u8>>;\n    signal shown: Bit<u8>;\n    let latch = DLatch::<Option<u8>>(en, d, held);\n    let show = Show(held, shown);\n}\n";
    assert_eq!(Latches::shown(root).operating_point(&["shown"]).value(0), &TableCell::Integer(1));
}

#[test]
fn e2_the_latch_follows_while_open_and_keeps_when_it_closes_as_d_changes() {
    // `d` reaches `q` at 1 ns while `en` is high; at 4 ns `en` falls in the microstep `d` changes to 3, which is not taken
    let root = "module Stimulus(out en: Bit = true, out d: Bit<Option<u8>>) {}\ndigital for Stimulus { on at(1n) { d <- Some(1); } on at(4n) { en <- false; d <- Some(3); } }\n\
                module Gallery() {\n    signal en: Bit;\n    signal d: Bit<Option<u8>>;\n    signal held: Bit<Option<u8>>;\n    signal shown: Bit<u8>;\n    let stimulus = Stimulus(en, d);\n    let latch = DLatch::<Option<u8>>(en, d, held);\n    let show = Show(held, shown);\n}\n";
    let run = Latches::shown(root).transient(6e-9, Some(1e-9), &["shown"]);
    for time in [1e-9, 3e-9, 4e-9, 6e-9] {
        assert_eq!(run.cell(run.row_at(time, 1e-15), 1), &TableCell::Integer(1), "at {time:e} s");
    }
}

#[test]
fn e2_both_high_then_released_oscillates_at_twice_the_delay() {
    let run = Latches::set_reset("on at(1n) { s <- true; r <- true; } on at(2n) { s <- false; r <- false; }").transient(2.1e-9, Some(5e-12), &["q", "qn"]);
    Latches::assert_outputs(&run, &[(1.5e-9, false, false), (2.015e-9, true, true), (2.025e-9, false, false), (2.035e-9, true, true), (2.045e-9, false, false)]);
}

#[test]
fn e2_a_pulse_shorter_than_the_delay_propagates() {
    // `s` is high for 5 ps, half of `tpd`: `qn` is low for the same 5 ps, `tpd` later
    let run = Latches::set_reset("on at(1n) { s <- true; } on at(1.005n) { s <- false; }").transient(1.03e-9, Some(5e-12), &["q", "qn"]);
    Latches::assert_outputs(&run, &[(1.005e-9, false, true), (1.01e-9, false, false), (1.015e-9, false, true), (1.02e-9, true, true)]);
}

#[test]
fn e2_a_dc_sweep_never_brings_the_delayed_commits_due() {
    let root = "module Gallery() {\n    signal s: Bit = true;\n    signal r: Bit = false;\n    signal q: Bit;\n    signal qn: Bit;\n    let gates = SrLatch(s, r, q, qn);\n}\n";
    let swept = GalleryBench::placed("E.2", root).sweep("Gallery.gates.tpd", 1e-11, 3e-11, 1e-11, &["q", "qn"]);
    assert_eq!(swept.len(), 3);
    for row in 0..swept.len() {
        assert_eq!((swept.cell(row, 1), swept.cell(row, 2)), (&TableCell::Bool(false), &TableCell::Bool(true)), "point {row}");
    }
}

#[test]
fn e2_a_logic_latch_starts_at_x() {
    let root = "module Gallery() {\n    signal en: Bit = false;\n    signal d: Bit<Logic<8>>;\n    d = Logic::<8>::from(3u8);\n    signal q: Bit<Logic<8>>;\n    let latch = DLatch::<Logic<8>>(en, d, q);\n}\n";
    let point = GalleryBench::placed("E.2", root).operating_point(&["q"]);
    let held = format!("{:?}", point.value(0));
    assert!(held.contains("xxxxxxxx"), "`q` holds {held}");
}

#[test]
fn e2_without_the_delays_the_definitions_are_a_loop() {
    let root = "module Gallery() {\n    signal s: Bit = false;\n    signal r: Bit = false;\n    signal q: Bit;\n    signal qn: Bit;\n    let gates = SrLatch(s, r, q, qn);\n}\n";
    let looped = GalleryBench::placed("E.2", root)
        .replacing("out q: Bit = false, out qn: Bit = true", "out q: Bit, out qn: Bit")
        .replacing("q = !(r | qn) after tpd;", "q = !(r | qn);")
        .replacing("qn = !(s | q) after tpd;", "qn = !(s | q);");
    let (code, message) = looped.failure_of(GalleryBench::request("op", &["q"]));
    assert_eq!(code, "E0339", "{message}");
}

#[test]
fn e2_a_u8_has_no_default_for_the_latch() {
    let root = "module Gallery() {\n    signal en: Bit = false;\n    signal d: Bit<u8> = 0;\n    signal q: Bit<u8>;\n    let latch = DLatch::<u8>(en, d, q);\n}\n";
    let (code, message) = GalleryBench::placed("E.2", root).failure_of(GalleryBench::request("op", &["q"]));
    assert_eq!(code, "E0187", "{message}");
}

#[test]
fn e3_the_accumulator_wraps_at_forty_levels() {
    // each product is 2^30; the 512th accumulation, at the edge of 5135 ns, reaches 2^39, which is -2^39 in `i40`
    let root = "module Stimulus(out clk: Bit = false, out a: Bit<i16> = -32768, out b: Bit<i16> = -32768, out valid: Bit = true) {}\ndigital for Stimulus { on clk.changed() { clk <- !clk after 5n; } }\n\
                module Gallery() {\n    signal clk: Bit;\n    signal a: Bit<i16>;\n    signal b: Bit<i16>;\n    signal valid: Bit;\n    signal acc: Bit<i40>;\n    signal valid_out: Bit;\n    let stimulus = Stimulus(clk, a, b, valid);\n    let pipe = MacPipe(clk, a, b, valid, acc, valid_out);\n}\n";
    let run = GalleryBench::placed("E.3", root).transient(5150e-9, Some(10e-9), &["acc"]);
    assert_eq!(run.cell(run.row_at(5130e-9, 1e-15), 1), &TableCell::Integer(511 << 30));
    assert_eq!(run.cell(run.row_at(5140e-9, 1e-15), 1), &TableCell::Integer(-(1 << 39)));
}

#[test]
fn e3_the_delay_line_settles_before_the_reactions_of_its_microstep() {
    // `tick` is committed by the edge that commits `r`: the reaction it wakes reads the `q` of the new `r[2]`, `None` (255)
    // after two edges and the first `d` after the third
    let root = "module Clock(out clk: Bit = false) {}\ndigital for Clock { on clk.changed() { clk <- !clk after 5n; } }\n\
                module Probe(in clk: Bit, in q: Bit<Option<u8>>, out seen: Bit<u8> = 0) { signal tick: Bit = false; }\n\
                digital for Probe { on clk.rise() { tick <- !tick; } on tick.changed() { seen <- q.unwrap_or(255); } }\n\
                module Gallery() {\n    signal clk: Bit;\n    signal d: Bit<Option<u8>> = Some(1);\n    signal q: Bit<Option<u8>>;\n    signal seen: Bit<u8>;\n    let clock = Clock(clk);\n    let delay = Delay::<Option<u8>, 3>(clk, d, q);\n    let probe = Probe(clk, q, seen);\n}\n";
    let run = GalleryBench::placed("E.3", root).transient(30e-9, Some(10e-9), &["seen"]);
    assert_eq!(run.cell(run.row_at(20e-9, 1e-15), 1), &TableCell::Integer(255));
    assert_eq!(run.cell(run.row_at(30e-9, 1e-15), 1), &TableCell::Integer(1));
}

#[test]
fn e3_a_u8_has_no_default_for_the_delay_line() {
    let root = "module Gallery() {\n    signal clk: Bit = false;\n    signal d: Bit<u8> = 0;\n    signal q: Bit<u8>;\n    let delay = Delay::<u8, 3>(clk, d, q);\n}\n";
    let (code, message) = GalleryBench::placed("E.3", root).failure_of(GalleryBench::request("op", &["q"]));
    assert_eq!(code, "E0187", "{message}");
}

#[test]
fn e4_at_the_start_the_line_is_idle_high_and_not_busy() {
    let point = GalleryBench::harnessed("E.4", "e4").operating_point(&["txd", "busy"]);
    assert_eq!((point.value(0), point.value(1)), (&TableCell::Bool(true), &TableCell::Bool(false)));
}

#[test]
fn e4_busy_changes_at_the_start() {
    let root = "module Listener(in busy: Bit) {}\ndigital for Listener { on busy.changed() { emit(\"busy\", level: busy); } }\n\
                module Gallery() {\n    signal clk: Bit = false;\n    signal tick: Bit = false;\n    signal start: Bit = false;\n    signal byte: Bit<u8> = 0;\n    signal txd: Bit;\n    signal busy: Bit;\n    let tx = UartTx(clk, tick, start, byte, txd, busy);\n    let listener = Listener(busy);\n}\n";
    let run = WalkthroughRun::transient(GalleryBench::placed("E.4", root).program(), 1e-9, &["txd"]);
    assert_eq!(run.records("listener", "busy"), [(0, 0, "level=false".to_string())]);
}

#[test]
fn e4_edges_without_the_baud_tick_hold_and_the_stop_bit_lasts_a_full_bit() {
    // a tick one clock in four, `start` held: the start bit is driven at 45 ns and held over three edges with no tick; the
    // stop bit is driven at 405 ns, the next byte is accepted at 415 ns and pulls `txd` low only at the tick of 445 ns
    let root = "module Stimulus(out clk: Bit = false, out tick: Bit = false, out start: Bit = true, out byte: Bit<u8> = 0x53) { signal edges: Bit<u8> = 0; }\n\
                digital for Stimulus { on clk.changed() { clk <- !clk after 5n; } on clk.fall() { edges <- edges + 1; tick <- (edges % 4) == 3; } }\n\
                module Gallery() {\n    signal clk: Bit;\n    signal tick: Bit;\n    signal start: Bit;\n    signal byte: Bit<u8>;\n    signal txd: Bit;\n    signal busy: Bit;\n    let stimulus = Stimulus(clk, tick, start, byte);\n    let tx = UartTx(clk, tick, start, byte, txd, busy);\n}\n";
    let run = GalleryBench::placed("E.4", root).transient(470e-9, Some(10e-9), &["txd", "busy"]);
    for (time, txd) in [(40e-9, true), (50e-9, false), (60e-9, false), (80e-9, false), (400e-9, false), (410e-9, true), (440e-9, true), (450e-9, false)] {
        assert_eq!(run.cell(run.row_at(time, 1e-15), 1), &TableCell::Bool(txd), "`txd` at {time:e} s");
    }
    for (time, busy) in [(10e-9, true), (410e-9, false), (420e-9, true)] {
        assert_eq!(run.cell(run.row_at(time, 1e-15), 2), &TableCell::Bool(busy), "`busy` at {time:e} s");
    }
}

#[test]
fn e4_busy_rises_in_the_microstep_where_the_state_applies() {
    // `tick` is committed by the edge that commits `st`: the reaction it wakes reads `busy` already high
    let root = "module Stimulus(out clk: Bit = false, out tick: Bit = false, out start: Bit = true, out byte: Bit<u8> = 0x53) {}\n\
                digital for Stimulus { on at(5n) { clk <- true; } }\n\
                module Probe(in clk: Bit, in busy: Bit, out seen: Bit = false) { signal tick: Bit = false; }\n\
                digital for Probe { on clk.rise() { tick <- true; } on tick.rise() { seen <- busy; } }\n\
                module Gallery() {\n    signal clk: Bit;\n    signal tick: Bit;\n    signal start: Bit;\n    signal byte: Bit<u8>;\n    signal txd: Bit;\n    signal busy: Bit;\n    signal seen: Bit;\n    let stimulus = Stimulus(clk, tick, start, byte);\n    let tx = UartTx(clk, tick, start, byte, txd, busy);\n    let probe = Probe(clk, busy, seen);\n}\n";
    let run = GalleryBench::placed("E.4", root).transient(10e-9, Some(5e-9), &["seen"]);
    assert_eq!(run.cell(run.row_at(10e-9, 1e-15), 1), &TableCell::Bool(true));
}

#[test]
fn e5_a_read_port_without_a_clock_follows_the_address() {
    // the word written at 10 ns is read at once; the address moves to an unwritten word at 20 ns and back at 30 ns
    let root = "module AsyncRam(in clk: Bit, in we: Bit, in addr: Bit<u8>, in wdata: Bit<u32>, out rdata: Bit<u32>) { signal mem: [Bit<u32>; 256] = [0; 256]; rdata = mem[addr]; }\n\
                digital for AsyncRam { on clk.rise() { if we { mem[addr] <- wdata; } } }\n\
                module Stimulus(out clk: Bit = false, out we: Bit = true, out addr: Bit<u8> = 3, out wdata: Bit<u32> = 9) {}\n\
                digital for Stimulus { on at(10n) { clk <- true; } on at(20n) { addr <- 4; } on at(30n) { addr <- 3; } }\n\
                module Gallery() {\n    signal clk: Bit;\n    signal we: Bit;\n    signal addr: Bit<u8>;\n    signal wdata: Bit<u32>;\n    signal rdata: Bit<u32>;\n    let stimulus = Stimulus(clk, we, addr, wdata);\n    let ram = AsyncRam(clk, we, addr, wdata, rdata);\n}\n";
    let run = GalleryBench::placed("E.5", root).transient(40e-9, Some(5e-9), &["rdata"]);
    for (time, word) in [(5e-9, 0), (15e-9, 9), (25e-9, 0), (35e-9, 9)] {
        assert_eq!(run.cell(run.row_at(time, 1e-15), 1), &TableCell::Integer(word), "`rdata` at {time:e} s");
    }
}

#[test]
fn e5_a_word_never_written_reads_the_initial_value_of_the_array() {
    // the fence with every word starting at 5: the edge at 5 ns reads the word it writes before it is written
    let bench = GalleryBench::harnessed("E.5", "e5").replacing("[0; 256]", "[5; 256]");
    let run = bench.transient(40e-9, Some(10e-9), &["rdata"]);
    assert_eq!(run.cell(run.row_at(10e-9, 1e-15), 1), &TableCell::Integer(5));
}

#[test]
fn e6_the_ready_of_a_chain_settles_in_one_microstep() {
    // `ready` and `mark` are committed together at 32 ns with both slices full: the reaction `mark` wakes reads `up.ready`
    // already true, through the two definitions
    let root = "module Clock(out clk: Bit = false) {}\ndigital for Clock { on clk.changed() { clk <- !clk after 5n; } }\n\
                module Consumer(out ready: Bit = false, out mark: Bit = false) {}\ndigital for Consumer { on at(32n) { ready <- true; mark <- true; } }\n\
                module Probe(in mark: Bit, in ready: Bit) {}\ndigital for Probe { on mark.rise() { emit(\"seen\", ready: ready); } }\n\
                module Gallery() {\n    signal clk: Bit;\n    signal up: Stream<Option<u8>>;\n    signal mid: Stream<Option<u8>>;\n    signal down: Stream<Option<u8>>;\n    signal ready: Bit;\n    signal mark: Bit;\n    up.valid = true;\n    up.data = Some(1);\n    down.ready = ready;\n    let first = Slice::<Option<u8>>(clk, up, mid);\n    let second = Slice::<Option<u8>>(clk, mid, down);\n    let clock = Clock(clk);\n    let consumer = Consumer(ready, mark);\n    let probe = Probe(mark, up.ready);\n}\n";
    let run = WalkthroughRun::transient(GalleryBench::placed("E.6", root).program(), 40e-9, &["mark"]);
    assert_eq!(run.records("probe", "seen"), [(32_000_000, 1, "ready=true".to_string())]);
}

#[test]
fn e6_at_the_start_the_slice_is_empty_and_ready() {
    let point = GalleryBench::harnessed("E.6", "e6").operating_point(&["valid", "ready", "shown"]);
    assert_eq!((point.value(0), point.value(1), point.value(2)), (&TableCell::Bool(false), &TableCell::Bool(true), &TableCell::Integer(255)));
}

#[test]
fn e6_ready_runs_up_a_chain_of_slices_as_it_changes() {
    // the consumer is not ready until 32 ns: two edges fill both slices and `up.ready` falls; it rises with `down.ready`
    let root = "module Clock(out clk: Bit = false) {}\ndigital for Clock { on clk.changed() { clk <- !clk after 5n; } }\n\
                module Consumer(out ready: Bit = false) {}\ndigital for Consumer { on at(32n) { ready <- true; } }\n\
                module Gallery() {\n    signal clk: Bit;\n    signal up: Stream<Option<u8>>;\n    signal mid: Stream<Option<u8>>;\n    signal down: Stream<Option<u8>>;\n    signal ready: Bit;\n    up.valid = true;\n    up.data = Some(1);\n    down.ready = ready;\n    let first = Slice::<Option<u8>>(clk, up, mid);\n    let second = Slice::<Option<u8>>(clk, mid, down);\n    let clock = Clock(clk);\n    let consumer = Consumer(ready);\n}\n";
    let run = GalleryBench::placed("E.6", root).transient(40e-9, Some(1e-9), &["up.ready", "down.ready"]);
    for (time, ready) in [(3e-9, (true, false)), (31e-9, (false, false)), (33e-9, (true, true))] {
        let row = run.row_at(time, 1e-15);
        assert_eq!((run.cell(row, 1), run.cell(row, 2)), (&TableCell::Bool(ready.0), &TableCell::Bool(ready.1)), "at {time:e} s");
    }
}

#[test]
fn e6_a_u8_has_no_default_for_the_slice() {
    let root = "module Gallery() {\n    signal clk: Bit = false;\n    signal up: Stream<u8>;\n    signal down: Stream<u8>;\n    up.valid = false;\n    up.data = 0;\n    down.ready = true;\n    let slice = Slice::<u8>(clk, up, down);\n}\n";
    let overrides: RequestOverrides = GalleryBench::request("op", &["clk"]);
    match GalleryBench::placed("E.6", root).attempt(overrides) {
        Err(Failure::Diagnostics { found, .. }) => {
            assert!(found.iter().any(|refusal| refusal.diagnostic.code == "E0187" && refusal.diagnostic.message.contains("in `Slice`")), "{found:?}");
        }
        other => panic!("a refusal, found {other:?}"),
    }
}

/// E.7: the open-drain line.
struct InterruptLine;

impl InterruptLine {
    /// The board with its clock low and the requests `req0` and `req1` held.
    fn board(req0: bool, req1: bool) -> GalleryBench {
        let root = format!(
            "module Gallery() {{\n    signal clk: Bit = false;\n    signal req0: Bit = {req0};\n    signal req1: Bit = {req1};\n    signal pending: Bit;\n    let board = Board(clk, req0, req1, pending);\n}}\n"
        );
        GalleryBench::placed("E.7", &root)
    }
}

#[test]
fn e7_released_sources_leave_the_pull_up_to_hold_the_line() {
    let point = InterruptLine::board(false, false).operating_point(&["board.irq_n", "pending"]);
    DrivenCell::assert(point.value(0), "1", "Pull");
    assert_eq!(point.value(1), &TableCell::Bool(false));
}

#[test]
fn e7_the_line_settles_and_changes_at_the_start() {
    let root = "module Listener(irq_n: IrqLine) {}\ndigital for Listener { on irq_n.changed() { emit(\"line\", low: irq_n.v.is_low()); } }\n\
                module Gallery() {\n    signal quiet: Bit = false;\n    signal irq_n: IrqLine;\n    let pu = Pullup(irq_n);\n    let s0 = IrqSource(quiet, irq_n);\n    let s1 = IrqSource(quiet, irq_n);\n    let listener = Listener(irq_n);\n}\n";
    let run = WalkthroughRun::transient(GalleryBench::placed("E.7", root).program(), 1e-9, &["quiet"]);
    assert_eq!(run.records("listener", "line"), [(0, 0, "low=false".to_string())]);
}

#[test]
fn e7_a_second_request_changes_nothing() {
    for (req0, req1) in [(true, false), (true, true)] {
        let point = InterruptLine::board(req0, req1).operating_point(&["board.irq_n"]);
        DrivenCell::assert(point.value(0), "0", "Strong");
    }
}

#[test]
fn e7_a_third_source_pulls_the_line_like_any_other() {
    let root = "module Gallery() {\n    signal quiet: Bit = false;\n    signal third: Bit = true;\n    signal irq_n: IrqLine;\n    let pu = Pullup(irq_n);\n    let s0 = IrqSource(quiet, irq_n);\n    let s1 = IrqSource(quiet, irq_n);\n    let s2 = IrqSource(third, irq_n);\n}\n";
    DrivenCell::assert(GalleryBench::placed("E.7", root).operating_point(&["irq_n"]).value(0), "0", "Strong");
}

#[test]
fn e7_the_controller_samples_the_line_as_settled_in_the_microstep_of_the_edge() {
    // the request and the clock edge are committed together: the line is low in the microstep where the controller reads it
    let root = "module Stimulus(out clk: Bit = false, out req0: Bit = false) {}\ndigital for Stimulus { on at(10n) { clk <- true; req0 <- true; } }\n\
                module Gallery() {\n    signal clk: Bit;\n    signal req0: Bit;\n    signal req1: Bit = false;\n    signal pending: Bit;\n    let stimulus = Stimulus(clk, req0);\n    let board = Board(clk, req0, req1, pending);\n}\n";
    let run = GalleryBench::placed("E.7", root).transient(20e-9, Some(5e-9), &["pending"]);
    assert_eq!(run.cell(run.row_at(15e-9, 1e-15), 1), &TableCell::Bool(true));
}

#[test]
fn e7_the_order_of_the_drives_changes_nothing() {
    // the same three drives (pull 1, strong 0, Z) with their instance paths, and their declarations, in both orders
    let line = |instances: &str| {
        let root = format!(
            "module Gallery() {{\n    signal low: Bit = true;\n    signal quiet: Bit = false;\n    signal irq_n: IrqLine;\n    {instances}\n}}\n"
        );
        GalleryBench::placed("E.7", &root).operating_point(&["irq_n"]).value(0).clone()
    };
    let forward = line("let a = Pullup(irq_n);\n    let b = IrqSource(low, irq_n);\n    let c = IrqSource(quiet, irq_n);");
    let backward = line("let a = IrqSource(quiet, irq_n);\n    let b = IrqSource(low, irq_n);\n    let c = Pullup(irq_n);");
    assert_eq!(forward, backward);
    DrivenCell::assert(&forward, "0", "Strong");
}

#[test]
fn e7_with_no_pull_up_an_undriven_line_raises_no_interrupt() {
    let root = "module Stimulus(out clk: Bit = false) {}\ndigital for Stimulus { on at(10n) { clk <- true; } }\n\
                module Gallery() {\n    signal clk: Bit;\n    signal quiet: Bit = false;\n    signal irq_n: IrqLine;\n    signal pending: Bit;\n    let stimulus = Stimulus(clk);\n    let s0 = IrqSource(quiet, irq_n);\n    let ic = IrqController(clk, irq_n, pending);\n}\n";
    let bench = GalleryBench::placed("E.7", root);
    DrivenCell::assert(bench.operating_point(&["irq_n"]).value(0), "z", "HighZ");
    let run = bench.transient(20e-9, Some(5e-9), &["pending"]);
    assert_eq!(run.cell(run.row_at(15e-9, 1e-15), 1), &TableCell::Bool(false));
}

#[test]
fn the_operating_points_and_sweeps_of_gallery_e() {
    e1_a_clock_that_starts_high_has_not_risen();
    e2_the_latch_is_transparent_from_the_start();
    e2_a_dc_sweep_never_brings_the_delayed_commits_due();
    e4_at_the_start_the_line_is_idle_high_and_not_busy();
    e6_at_the_start_the_slice_is_empty_and_ready();
    e7_released_sources_leave_the_pull_up_to_hold_the_line();
    e7_a_second_request_changes_nothing();
    e7_a_third_source_pulls_the_line_like_any_other();
}
