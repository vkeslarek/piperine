//! Scope: chapter 13 of the Book, "Core and standard library": the
//! tour modules that run (`Tour`, `VT_300K`, `Rc`, `Latch`, `DacRamp`, `Pad`, `Probe`, the `convolve` low-pass, a crate's own
//! `vt`), the ones refused today (`Reg` with its `Setup`, the watchdog's integer
//! param, asserted refused with their diagnostics), the statements the chapter makes about the core, the
//! monitors and the intrinsic items, and the seven mistakes of its table, run through `piperine::`. Each
//! test opens with the inventory ids it holds, from `tests/book/inventory.tsv`.

use crate::support;

use piperine::{RecordField, RequestOverrides};
use support::chapter::Chapter;
use support::faulty::Faulty;
use support::model::Model;
use support::printed::Printed;
use support::records::{DrivenCells, Fields, Rows};
use support::refusal::Refusal;
use support::standard_library::StandardLibrary;

/// Parts the small designs of the chapter hang their module on.
struct Bench;

impl Bench {
    /// A resistor and a DC source, each with its behavior.
    const PARTS: &'static str = "module R(p: Electrical, n: Electrical) { r: f64 = 1k; }\nanalog for R { i(p, n) +> v(p, n) / r; }\nmodule Vdc(p: Electrical) { dc: f64 = 1.0; }\nanalog for Vdc { v(p) +> dc; }\n";
}

/// The bench of core-std#6.
impl Bench {
    /// A watched copy of the board of the listing, the listing's own `Board`, and the stimulus.
    const IRQ_BENCH: &'static str = "\
module LineLook(irq_n: IrqLine) {}
digital for LineLook { on irq_n.changed() { emit(\"line\", level: irq_n.v, strength: irq_n.s); } }
module Watched(in req0: Bit, in req1: Bit) {
    signal irq_n: IrqLine;
    let pu = Pullup(irq_n);
    let s0 = IrqSource(req0, irq_n);
    let s1 = IrqSource(req1, irq_n);
    let look = LineLook(irq_n);
}
module Top() {
    signal r0: Bit = false;
    signal r1: Bit = false;
    let w = Watched(r0, r1);
    let board = Board(r0, r1);
}
digital for Top { on at(1u) { r0 <- true; } on at(2u) { r1 <- true; } on at(3u) { r0 <- false; r1 <- false; } }
";
}

/// The runs the chapter's models need.
struct Commands;

impl Commands {
    /// An operating point of the top `Top`.
    fn operating_point() -> RequestOverrides {
        Faulty::operating_point_of("Top")
    }

    /// A transient of the top `Top` to `stop`, printing every `print_step` seconds when given.
    fn transient(stop: f64, print_step: Option<f64>) -> RequestOverrides {
        RequestOverrides { print_step, ..Faulty::transient_of_top(stop, None) }
    }
}

#[test]
fn a_panic_fails_the_run_with_its_message() {
    // core-std~dcd47b1a, core-std~a1e1672e: `panic(message)` ends the run with the message it was given; one not reached does nothing
    let design = |limit: &str| format!("module Top() {{}}\ndigital for Top {{ on at(1u) {{ if 2.0 > {limit} {{ panic(\"the supply is over its limit\"); }} }} }}\n");
    let failure = Model::written("over.msl", &design("1.5")).run(Commands::transient(3e-6, None)).err().expect("the panic is reached");
    let said = format!("{failure:#}");
    assert!(said.contains("E0105") && said.contains("the supply is over its limit"), "{said}");
    Model::written("under.msl", &design("2.5")).run(Commands::transient(3e-6, None)).unwrap_or_else(|failure| panic!("{failure}"));
}

#[test]
fn the_tour_module_runs_its_analog_and_digital_blocks() {
    // core-std#1 (run): `Tour`, one module with an `analog` block that contributes zero current and a
    // reaction on `clk.rise()` that emits `seen`; the names it uses (Electrical, Bit, now, emit) need no
    // import: the prelude
    let chapter = Chapter::read();
    let after = format!("{}module Top() {{ signal a: Electrical; signal clk: Bit = false; let t = Tour(a, clk); let r = R(a, gnd); }}\ndigital for Top {{ on at(1u) {{ clk <- true; }} }}\n", Bench::PARTS);
    let ran = chapter.wrapped("tour.msl", "", "core-std#1", &after).run(Commands::transient(3e-6, None)).unwrap_or_else(|failure| panic!("{failure}"));
    let seen = ran.stream("seen");
    assert_eq!(seen.len(), 1, "one rising edge");
    Printed::holds("1.000000e-6", Fields::real(seen[0], "t"), "the edge");
}

#[test]
fn a_constant_of_std_constants_is_the_thermal_voltage_at_300_kelvin() {
    // core-std#2 (run): `const VT_300K: f64 = BOLTZMANN_CONSTANT * 300.0 / ELEMENTARY_CHARGE;` from `std::constants`, read in `analog`
    let chapter = Chapter::read();
    let after = "module Top() { signal a: Electrical; }\nanalog for Top { v(a) +> VT_300K; }\n";
    let ran = chapter.wrapped("constant.msl", "", "core-std#2", after).run(Commands::operating_point()).unwrap_or_else(|failure| panic!("{failure}"));
    Printed::holds("2.585200e-2", ran.signal("Top.a"), "kT/q at 300 K");
}

#[test]
fn the_rc_module_of_the_carriers_part_runs() {
    // core-std#3 (run): `Rc`, a resistor into a capacitor through its own `mid` node: at DC the capacitor
    // is open and the source's 1 V is across it
    let chapter = Chapter::read();
    let after = format!("{}module Top() {{ signal a: Electrical; let s = Vdc(a); let x = Rc(a, gnd); }}\n", Bench::PARTS);
    let ran = chapter.wrapped("rc.msl", "", "core-std#3", &after).run(Commands::operating_point()).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(ran.signal("Top.a"), 1.0);
}

#[test]
fn the_latch_takes_its_input_at_the_rising_edge() {
    // core-std#4 (run): `Latch`, `q <- d` on `clk.rise()` (replaces
    // `the_latch_takes_its_input_at_the_rising_edge_or_zero_when_unknown`, whose `known_or(0)` and unknown
    // input are gone): the input is latched at the edge, and before it `q` keeps its initial value
    let chapter = Chapter::read();
    let after = |data: &str| format!("module Top() {{ signal clk: Bit = false; signal d: Bit<u8>{data}; signal q: Bit<u8>; let l = Latch(clk, d, q); }}\ndigital for Top {{ on at(1u) {{ clk <- true; }} }}\n");
    let ran = chapter.wrapped("latch.msl", "", "core-std#4", &after(" = 5")).run(Commands::transient(3e-6, Some(1e-6))).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(ran.table.rows[0][3], piperine::TableCell::Integer(0), "before the edge, the initial value");
    assert_eq!(ran.table.rows.last().expect("a last row")[3], piperine::TableCell::Integer(5), "after it, the input");
}

#[test]
fn the_dac_ramp_scales_its_code_by_the_reference() {
    // core-std#5 (run): `DacRamp`: `transition(vref * (code as f64) / 256.0, ..)`: code 64 and a 1 V reference
    // give 0.25 V
    let chapter = Chapter::read();
    let after = format!("module Top() {{ signal c: Bit<u8> = 64; signal v: Electrical; let d = DacRamp(c, v); let r = R(v, gnd); }}\n{}", Bench::PARTS);
    let ran = chapter.wrapped("dac.msl", "", "core-std#5", &after).run(Commands::operating_point()).unwrap_or_else(|failure| panic!("{failure}"));
    assert!((ran.signal("Top.v") - 0.25).abs() < 1e-9, "64 / 256 of 1 V: {}", ran.signal("Top.v"));
}

#[test]
fn the_resolved_line_runs_on_its_nature() {
    // core-std#6 (run): `IrqLine`, a nature the model declares with `impl Resolve<Driven>`, `IrqSource` and a `Board` with a
    // `Pullup`. A top's `in` port has no value until it is given one (`bool` has no `Default`, §3.3.4), so the bench gives the
    // inputs their first value; its own copy of the board writes the line, which `Board` keeps to itself: released, the
    // pull-up wins (1 at Pull); one source drives strong 0; the second changes nothing
    let chapter = Chapter::read();
    let ran = chapter.wrapped("board.msl", "", "core-std#6", Bench::IRQ_BENCH).run(Commands::transient(4e-6, None)).unwrap_or_else(|failure| panic!("{failure}"));
    let rows = Rows::of(&ran.stream("line"), &["level", "strength"]);
    assert_eq!(rows, ["0 1 Pull", "1000 0 Strong", "3000 1 Pull"].map(str::to_string), "released, one request, the second request changes nothing, released again");
    let listed = chapter.wrapped("board.msl", "", "core-std#6", Bench::IRQ_BENCH).run(RequestOverrides { print_step: Some(0.5e-6), print: vec!["board.irq_n".to_string()], ..Commands::transient(4e-6, Some(0.5e-6)) }).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(
        DrivenCells::column(&listed.table, "Top.board.irq_n"),
        ["1 Pull", "1 Pull", "0 Strong", "0 Strong", "0 Strong", "0 Strong", "1 Pull", "1 Pull", "1 Pull"].map(str::to_string),
        "the listing's own `Board` holds its line as its watched copy does: every half microsecond from 0 to 4 us"
    );
}

#[test]
fn the_pad_drives_its_node_and_reads_it_back() {
    // core-std#7 (run): `Pad`: a `D2A` and an `A2D` on one node: a high `d` puts the supply on the node and
    // `q` reads high; a low `d` at 1 us takes both down
    let chapter = Chapter::read();
    let after = format!("{}module Top() {{ signal d: Bit = true; signal q: Bit; signal n: Electrical; signal vdd: Electrical; let s = Vdc(vdd) {{ dc: 2.0 }}; let p = Pad(d, q, n, vdd); }}\ndigital for Top {{ on at(1u) {{ d <- false; }} }}\n", Bench::PARTS);
    let ran = chapter.wrapped("pad.msl", "", "core-std#7", &after).run(Commands::transient(4e-6, Some(1e-6))).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(ran.real(0, "Top.n"), 2.0, "high drives the supply");
    assert_eq!(ran.table.rows[0][2], piperine::TableCell::Bool(true), "and `q` reads it high");
    let last = ran.table.rows.len() - 1;
    assert!(ran.real(last, "Top.n").abs() < 1e-6, "low drives zero");
    assert_eq!(ran.table.rows[last][2], piperine::TableCell::Bool(false), "and `q` follows it");
}

#[test]
fn the_register_with_a_setup_check_runs() {
    // core-std#8 (run, after T116): `Reg` places `Setup(clk, d, late) { ts: 100p }`, the generic monitor `Setup<T: Repr>`
    // at `bool`. The clock rises at 1 us. With `d` last changed at 0.5 us it was stable 0.5 us >= 100 ps: the `setup`
    // check passes. With `d` changed 50 ps before the edge it was stable 50 ps < 100 ps: the check fails
    let chapter = Chapter::read();
    let ts = 100e-12_f64;
    for (changed_at, text) in [(0.5e-6_f64, "0.5u"), (1e-6 - 50e-12, "1u - 50p")] {
        let after = format!("module Top() {{ signal clk: Bit = false; signal d: Bit = false; signal q: Bit; let r = Reg(clk, d, q); }}\ndigital for Top {{ on at({text}) {{ d <- true; }} on at(1u) {{ clk <- true; }} }}\n");
        let ran = chapter.wrapped("reg.msl", "", "core-std#8", &after).run(Commands::transient(3e-6, None)).unwrap_or_else(|failure| panic!("{:?}", Refusal::of(Err(failure), "core-std#8")));
        let checks = ran.stream("checks");
        assert_eq!(checks.len(), 1, "the check runs at the one rising edge: {text}");
        assert_eq!(Fields::of(checks[0], "name"), &RecordField::Text("setup".to_string()));
        let age = 1e-6 - changed_at;
        assert_eq!(Fields::of(checks[0], "pass"), &RecordField::Bool(age >= ts), "`d` was stable {age:e} s before the edge: {text}");
    }
}

#[test]
fn the_probe_writes_a_check_and_a_log_record() {
    // core-std#9 (run): `Probe`: `require("ok_at_edge", ok)` and `log(Severity::Info, "edge")` on the rising
    // edge: a `checks` record that passes and a `log` record with severity `Info` and the message
    let chapter = Chapter::read();
    let after = "module Top() { signal clk: Bit = false; signal ok: Bit = true; let p = Probe(clk, ok); }\ndigital for Top { on at(1u) { clk <- true; } }\n";
    let ran = chapter.wrapped("probe.msl", "", "core-std#9", after).run(Commands::transient(3e-6, None)).unwrap_or_else(|failure| panic!("{failure}"));
    let checks = ran.stream("checks");
    assert_eq!(checks.len(), 1);
    assert_eq!(Fields::of(checks[0], "name"), &RecordField::Text("ok_at_edge".to_string()));
    assert_eq!(Fields::of(checks[0], "pass"), &RecordField::Bool(true));
    let logs = ran.stream("log");
    assert_eq!(logs.len(), 1);
    assert_eq!(Fields::of(logs[0], "msg"), &RecordField::Text("edge".to_string()));
    assert_eq!(Fields::of(logs[0], "severity"), &RecordField::Variant("Info".to_string()), "Severity::Info is read by its name (CV-22)");
}

#[test]
fn the_watchdog_builds_with_its_u16_param() {
    // core-std#10 (run, L28 closed by params-and-io PI-01): `Watchdog`, with `limit: u16 = 1000`, builds from the
    // Book's own text and runs. The button is held and a 100 MHz clock rises at 5 ns and every 10 ns after: the first 1000
    // edges count and the 1001st, at 10.005 us, finds `run` at the limit
    let chapter = Chapter::read();
    let watchdog = chapter.text("core-std#10");
    let clock = chapter.text("values#1");
    let clock = clock.split_once("/// Counts rising edges").expect("the clock comes first").0;
    let source = format!("{watchdog}\n{clock}\nmodule Top() {{ signal clk: Bit; signal busy: Bit = true; let o = Osc(clk) {{ f: 100M }}; let w = Watchdog(clk, busy); }}\n");
    let ran = Model::written("watchdog.msl", &source).run(Commands::transient(11e-6, None)).unwrap_or_else(|failure| panic!("the watchdog builds with its integer param: {failure:#}"));
    let stuck = ran.stream("stuck");
    assert_eq!(stuck.len(), 1, "the limit of 1000 edges trips");
    Printed::holds("1.000500e-5", stuck[0].time.expect("a time"), "the 1001st rising edge");
    assert_eq!(Fields::of(stuck[0], "edges"), &RecordField::Integer(1000), "the count");
}

#[test]
fn the_watchdog_ends_the_run_at_the_fourth_edge_with_the_button_held() {
    // The watchdog of core-std#10 with `limit` bound to 3 at its placement (the exercise's `limit: 3`): the
    // exercise of the chapter, "the fourth edge with the button down: the first three count, the fourth
    // finds run at 3". The `stuck` record carries the time and the count, `fatal` ends the run at that
    // instant and marks it failed
    let chapter = Chapter::read();
    let watchdog = chapter.text("core-std#10");
    assert!(watchdog.contains("    limit: u16 = 1000;\n") && watchdog.contains("run >= limit"), "the Book's text");
    let clock = chapter.text("values#1");
    let clock = clock.split_once("/// Counts rising edges").expect("the clock comes first").0;
    let source = format!("{watchdog}\n{clock}\nmodule Top() {{ signal clk: Bit; signal busy: Bit = true; let o = Osc(clk) {{ f: 1M }}; let w = Watchdog(clk, busy) {{ limit: 3 }}; }}\n");
    let ran = Model::written("watchdog.msl", &source).run(Commands::transient(10e-6, None)).unwrap_or_else(|failure| panic!("{failure}"));
    let stuck = ran.stream("stuck");
    assert_eq!(stuck.len(), 1);
    Printed::holds("3.500000e-6", stuck[0].time.expect("a time"), "the fourth rising edge of a 1 MHz clock");
    assert_eq!(Fields::of(stuck[0], "edges"), &RecordField::Integer(3), "the count");
    let fatal = ran.stream("sim");
    assert_eq!(fatal.len(), 1, "one `sim` record");
    assert_eq!(Fields::of(fatal[0], "failed"), &RecordField::Bool(true), "fatal marks the end as failed");
    assert_eq!(Fields::of(fatal[0], "msg"), &RecordField::Text("busy was never released".to_string()));
    Printed::holds("3.500000e-6", ran.real(ran.table.rows.len() - 1, "time"), "the run ends at that instant");
}

#[test]
fn the_convolve_low_pass_follows_its_ramp_and_its_rc_response() {
    // core-std#11 (run): `Lowpass`, the first-order low-pass written as a `convolve`; core-std~be29c0f5: "With tau = 1m
    // and a ramp of 1000 V/s at a, b follows ... 1000·(t − tau·(1 − exp(−t/tau))), 0.368 V at 1 ms"; core-std~bf666c08:
    // "In an AC sweep at 1/(2π·tau), about 159 Hz, its gain is 1/√2 and its phase −45°"
    let chapter = Chapter::read();
    let after = "module Top() { signal a: Electrical; signal b: Electrical; let f = Lowpass { tau: 1m }(a, b); }\nanalog for Top { v(a) +> 1000.0 * now() + ac_stim(1.0); }\n";
    let model = chapter.wrapped("lowpass.msl", "", "core-std#11", after);
    let ran = model.run(Commands::transient(1e-3, Some(0.25e-3))).unwrap_or_else(|failure| panic!("{failure}"));
    let last = ran.table.rows.len() - 1;
    Printed::holds("1.000000e-3", ran.real(last, "time"), "the run ends at 1 ms");
    let exact = 1000.0 * (1e-3 - 1e-3 * (1.0 - (-1.0f64).exp()));
    assert!((ran.real(last, "Top.b") - exact).abs() < 1e-6, "one time constant late: {} against {exact}", ran.real(last, "Top.b"));
    assert!((ran.real(last, "Top.b") - 0.368).abs() < 5e-4, "0.368 V at 1 ms");
    let corner = 1.0 / (2.0 * std::f64::consts::PI * 1e-3);
    let sweep = model.run(RequestOverrides { analysis: Some("ac".to_string()), top: Some("Top".to_string()), from: Some(corner), to: Some(10.0 * corner), per_decade: Some(1), ..RequestOverrides::default() }).unwrap_or_else(|failure| panic!("{failure}"));
    assert!((sweep.real(0, "freq") - 159.15).abs() < 0.01, "the corner, about 159 Hz: {}", sweep.real(0, "freq"));
    assert!((sweep.real(0, "mag(Top.b)") - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9, "the gain at the corner: {}", sweep.real(0, "mag(Top.b)"));
    assert!((sweep.real(0, "phase(Top.b)") + 45.0).abs() < 1e-7, "the phase at the corner: {}", sweep.real(0, "phase(Top.b)"));
}

#[test]
fn a_varying_convolve_is_e0458_and_a_late_kernel_looks_back_its_lag() {
    // core-std~54d7bc1d: "E0458 convolve(a, |lag| lag + now(), 1.0, r)", and core-std~8a52b690: "A closure that reads
    // now(), or a steady that reads a voltage, is error E0458. convolve adds no time point of its own: a kernel that is
    // zero until a lag T looks back exactly T": each refused at its argument; `K(lag) = max(lag - T, 0)` with `T` 0.25 ms
    // on the ramp `1000 * now()` reads 0.75 V at 1 ms, the ramp as it was 0.25 ms before
    let design = |kernel: &str, steady: &str| format!("module Top() {{ signal a: Electrical; signal b: Electrical; let y = convolve(a, {kernel}, {steady}, |f| (1.0, 0.0)); }}\nanalog for Top {{ v(a) +> 1000.0 * now(); v(b) +> y; }}\n");
    let timed = Faulty::elaborating("core-std~54d7bc1d", &design("|lag| lag + now()", "1.0"), "Top");
    // re-pinned by T227: the checker's position judge says it (row 19, by the content stage), its message naming the position,
    // the stage admitted, the stage read and what is read, in place of the elaborator's message naming the input and the module
    assert_eq!(timed.first("E0458").message, "an input of `convolve` fixed once per analysis admits at most `analysis`, and this expression is `solve`: it reads `now` (Appendix B.2.1, row 19)");
    let probed = Faulty::elaborating("core-std~8a52b690", &design("|lag| lag", "v(a)"), "Top");
    assert_eq!(probed.first("E0458").message, "an input of `convolve` fixed once per analysis admits at most `analysis`, and this expression is `continuous`: it reads `potential` through `v` (Appendix B.2.1, row 19)");
    let late = Model::written("late.msl", &design("|lag| (lag - 0.25m).max(0.0)", "1.0")).run(Commands::transient(1e-3, Some(0.25e-3))).unwrap_or_else(|failure| panic!("{failure}"));
    let last = late.table.rows.len() - 1;
    Printed::holds("1.000000e-3", late.real(last, "time"), "the run ends at 1 ms");
    assert!((late.real(last, "Top.b") - 0.75).abs() < 1e-9, "the ramp 0.25 ms back: {}", late.real(last, "Top.b"));
}

#[test]
fn a_crates_own_vt_replaces_the_library_one() {
    // core-std#12 (run): `pub fn vt(t: f64) -> f64 { 0.0259 }`: "Declare an item with the same name in your own
    // namespace and yours is the one the names in that scope find; the library's stays untouched": a node
    // driven to `vt(300.15)` reads 25.9 mV where the library's reads 25.86 mV at the default temperature
    let chapter = Chapter::read();
    let after = "module Top() { signal a: Electrical; }\nanalog for Top { v(a) +> vt(300.15); }\n";
    let own = chapter.wrapped("vt.msl", "", "core-std#12", after).run(Commands::operating_point()).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(own.signal("Top.a"), 0.0259, "this crate's vt");
    let library = Model::written("vt.msl", after).run(Commands::operating_point()).unwrap_or_else(|failure| panic!("{failure}"));
    Printed::holds("2.586493e-2", library.signal("Top.a"), "the library's vt, kT/q at 300.15 K");
}

#[test]
fn the_probes_have_the_short_names_the_nature_gives() {
    // core-std~c59252de: "Probes: potential, flow, inflow ... Your nature gives them their short names, v and
    // i": on `Electrical`, `v(a)` is `potential(a)`, so a source written either way gives the same node
    let write = |probe: &str| format!("module Top() {{ signal a: Electrical; }}\nanalog for Top {{ {probe}(a) +> 1.5; }}\n");
    let short = Model::written("short.msl", &write("v")).run(Commands::operating_point()).unwrap_or_else(|failure| panic!("{failure}"));
    let long = Model::written("long.msl", &write("potential")).run(Commands::operating_point()).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!((short.signal("Top.a"), long.signal("Top.a")), (1.5, 1.5), "`v` and `potential` write the same branch");
}

#[test]
fn the_library_declares_the_noise_sources_and_the_monitors_only_report() {
    // core-std~e4393c2d: "white_noise, flicker_noise, noise_table: noise sources with a flat, a 1/f and a
    // tabulated spectrum": `std/analog.msl` declares the three (each is refused when placed: `noise` is
    // L45); core-std~96074bac "Monitors only report: each is a module that calls require when the property it
    // watches fails": a `Never` records a failed check when `bad` is high at an edge, and no monitor of
    // `std/monitor.msl` has an `out` port but `Setup`'s own `viol`
    let analog = StandardLibrary::normalized(&["analog.msl"]);
    for declared in ["module white_noise(psd: f64", "module flicker_noise(k: f64, exp: f64", "module noise_table<const N: usize>"] {
        assert!(analog.contains(declared), "std::analog declares `{declared}`");
    }
    let monitors = StandardLibrary::normalized(&["monitor.msl"]);
    let outputs: Vec<&str> = monitors.match_indices(" out ").map(|(at, _)| monitors[at..].split(|character| character == ',' || character == ')').next().unwrap_or("")).collect();
    assert_eq!(outputs, [" out viol: Bit = false"], "`Setup` drives its own `viol`, which it does not watch");
    let source = "module Top() { signal clk: Bit = false; signal bad: Bit = true; let m = Never(clk, bad); }\ndigital for Top { on at(1u) { clk <- true; } }\n";
    let ran = Model::written("never.msl", source).run(Commands::transient(3e-6, None)).unwrap_or_else(|failure| panic!("{failure}"));
    let checks = ran.stream("checks");
    assert_eq!(checks.len(), 1);
    assert_eq!(Fields::of(checks[0], "pass"), &RecordField::Bool(false), "the property failed and the monitor reports it");
}

#[test]
fn e0457_a_core_name_cannot_be_redefined() {
    // core-std~7ba6d22f and core-std~54d7c51d: "It needs no import and cannot be redefined: an
    // item or a binding with that name is error E0457"; "E0457 fn gnd() { ... }"
    // re-pinned by T145: `gnd` is the one reserved name, so its message names the reference node, not a core primitive
    let faulty = Faulty::elaborating("core-std~54d7c51d", "fn gnd() {}\nmodule Top() { }\n", "Top");
    assert_eq!(faulty.first("E0457").message, "`gnd` is the reference node and cannot be redefined (§14 rule 1)");
}

#[test]
fn e0125_only_std_declares_an_engine_item() {
    // core-std~2d426657 and core-std~39983c1d: "Only std may declare one; the same line in your crate is error
    // E0125"; "E0125 extern \"intrinsic\" fn my_parse(text: &str) -> f64;"
    let faulty = Faulty::elaborating("core-std~39983c1d", "extern \"intrinsic\" fn my_parse(text: &str) -> f64;\nmodule Top() { }\n", "Top");
    assert_eq!(faulty.first("E0125").message, "`extern \"intrinsic\"` is accepted only in the standard library");
    assert_eq!(faulty.first("E0125").help.as_deref(), Some("only the standard library declares intrinsic functions; write a body or use `extern \"C\"`"));
}

#[test]
fn e0603_the_reserved_streams_take_records_from_reactions_only() {
    // core-std~64ee8b1d: "E0603 require(...), finish() or fatal(...) in analog": here `finish()`
    let faulty = Faulty::elaborating("core-std~64ee8b1d", "module Top() { signal a: Electrical; }\nanalog for Top { finish(); }\n", "Top");
    assert_eq!(faulty.first("E0603").message, "a site reached from `analog` writes the stream `sim`: only a reaction decides what the host reads there (§19 rules 4 and 14)");
}

#[test]
fn e0603_an_emit_to_a_reserved_stream_is_refused() {
    // values~bc5b0266: "You do not write to them with emit, which refuses them (E0603)." and the Common mistakes row
    // of the chapter, `emit("checks", name: 3);`: the reserved streams are `finish`'s and `check`'s
    let source = "module Top() { }\ndigital for Top { on at(1u) { emit(\"checks\", name: 3); } }\n";
    let faulty = Faulty::running("core-std~common-mistakes", source, Commands::transient(2e-6, None));
    assert_eq!(faulty.first("E0603").message, "`emit` writes the stream `checks`, which only `finish` and `check` write (§19 rule 4)");
}

#[test]
fn e0161_the_inherited_library_is_a_closed_list() {
    // core-std~39a5d01d: "E0161 x.recip(), or another Rust method the library does not list": write 1.0 / x, which runs and
    // gives the reciprocal (core-std~f5903eef; `cbrt` was the example until T142 declared it, H.2 rule 13)
    let faulty = Faulty::elaborating("core-std~39a5d01d", "module Top() { signal a: Electrical; }\nanalog for Top { let x = 8.0; v(a) +> x.recip(); }\n", "Top");
    assert_eq!(faulty.first("E0161").message, "no method `recip` on `f64`");
    let fixed = "module Top() { signal a: Electrical; }\nanalog for Top { let x = 8.0; v(a) +> 1.0 / x; }\n";
    let ran = Model::written("fixed.msl", fixed).run(Commands::operating_point()).unwrap_or_else(|failure| panic!("{failure}"));
    assert!((ran.signal("Top.a") - 0.125).abs() < 1e-9, "the reciprocal of 8");
}

#[test]
fn e0702_is_raised_for_a_pattern_with_another_character_or_another_length() {
    // core-std~6e04c51d: "E0702 logic(\"10q1\"): a pattern holds only 0, 1, x and z, one character per level of the type"
    // (§22.1.4 rule 2). `q` is no level, and a pattern of three characters has no place in a `Logic<4>`: each is `E0702`
    // at the pattern, naming it
    let character = Faulty::elaborating("core-std~6e04c51d", "module Top() { signal a: Bit<Logic<4>> = logic(\"10q1\"); }\n", "Top");
    assert!(character.first("E0702").message.contains("`q`"), "{}", character.first("E0702").message);
    assert_eq!(character.pointed_at("E0702"), "\"10q1\"");
    let length = Faulty::elaborating("core-std~6e04c51d", "module Top() { signal a: Bit<Logic<4>> = logic(\"101\"); }\n", "Top");
    assert!(length.first("E0702").message.contains("3 characters"), "{}", length.first("E0702").message);
}

#[test]
fn a_carrier_port_left_out_is_e0312_as_the_old_register_listing_was() {
    // core-std#8 amended (T116, BA1): the old listing placed `Setup(clk, d)` and left the `out` carrier port
    // `viol` unconnected; §8.1.8 "a carrier port is never optional", so the form is refused on a plain module.
    let source = "module Check(in clk: Bit, in d: Bit, out viol: Bit = false) { ts: f64 = 1n; }\nmodule Reg(in clk: Bit, in d: Bit, out q: Bit = false) { let chk = Check(clk, d) { ts: 100p }; }\nmodule Top() { signal clk: Bit; signal d: Bit; signal q: Bit; let r = Reg(clk, d, q); }\n";
    let faulty = Faulty::elaborating("core-std#8", source, "Top");
    faulty.first("E0312");
}
