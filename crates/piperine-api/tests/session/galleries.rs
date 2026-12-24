//! Scope: every fence of Appendices D, E and F run as a host runs it (U4): the fence, the models of its row and a harness
//! that places it, in one transient, each printed value held to the one derived from the model's equations or reactions.
//! That the fences parse, resolve and type-check is held by `piperine-language`'s `std::galleries`.

use piperine_language_fixtures::spec_corpus::{BlockClass, SpecCorpus};
use piperine_parity::contract::ToleranceContract;

use crate::gallery_runs::GalleryRun;

/// Every fence of Appendix D runs (U4). Each value is derived from the model's equations, never read off a run.
#[test]
fn every_fence_of_d_runs() {
    // D.1: straight segments through (0, 0), (1 us, 2 V), (3 us, 1 V); past the last point the source holds 1 V.
    // Halfway up the first segment is 1 V, halfway down the second 1.5 V.
    let pwl = GalleryRun::transient(&GalleryRun::program("D.1", 0, "d1"), 4e-6, 0.5e-6, &["sink"]);
    pwl.assert_reals("sink", &[(0.5e-6, 1.0), (1e-6, 2.0), (2e-6, 1.5), (3e-6, 1.0), (3.5e-6, 1.0)], 1e-6);

    // D.2: with no jitter the clock changes every half period, 0.5 us, from false at time 0
    let clock = GalleryRun::transient(&GalleryRun::program("D.2", 0, "d2"), 1.75e-6, 0.25e-6, &["clk"]);
    clock.assert_levels("clk", &[(0.25e-6, false), (0.75e-6, true), (1.25e-6, false), (1.75e-6, true)]);

    // D.3: v(vctl) = 0, so f = f0 = 1 GHz and the phase starts at 0 in [-0.5, 0.5). The clock is high from the start,
    // falls when the phase reaches 0.25 (0.25 ns) and rises when it reaches -0.25 after the wrap (0.75 ns)
    let vco = GalleryRun::transient(&GalleryRun::program("D.3", 0, "d3"), 1.75e-9, 0.125e-9, &["clk"]);
    vco.assert_levels("clk", &[(0.125e-9, true), (0.375e-9, false), (0.625e-9, false), (0.875e-9, true), (1.125e-9, true), (1.375e-9, false), (1.625e-9, false)]);

    // D.4: vref code / 256 is 0.25 V for 64 and 0.75 V for 192; the edge of 100 ps starts at 1 ns, so it is halfway at
    // 1.05 ns
    let dac = GalleryRun::transient(&GalleryRun::program("D.4", 0, "d4"), 1.5e-9, 50e-12, &["sink"]);
    dac.assert_reals("sink", &[(0.5e-9, 0.25), (1.05e-9, 0.5), (1.3e-9, 0.75)], 1e-6);

    // D.5: c dv(x)/dt = (v(vin) - fb) / r with v(vin) = 0 and fb = -vref or +vref, so x ramps at vref / (r c) = 1e7 V/s,
    // up while bit is false. The clock rises at 5 ns (x = 0.05 V, bit becomes true) and at 15 ns (x = -0.05 V, false)
    let modulator = GalleryRun::transient(&GalleryRun::program("D.5", 0, "d5"), 20e-9, 2e-9, &["q", "modulator.x"]);
    modulator.assert_levels("q", &[(4e-9, false), (6e-9, true), (14e-9, true), (16e-9, false)]);
    modulator.assert_reals("modulator.x", &[(4e-9, 0.04), (6e-9, 0.04), (10e-9, 0.0), (14e-9, -0.04), (16e-9, -0.04), (20e-9, 0.0)], 1e-4);

    // D.6: at the operating point every switch is off and cs holds v(vin) / 2 = 0.2 V. The first phi2 (at 50 ps) moves
    // that charge onto cf: cs / cf 0.2 V = 0.05 V. Each later period adds cs / cf v(vin) = 0.25 0.4 V = 0.1 V, at
    // phi2 (20.05 ns, 40.05 ns, 60.05 ns)
    let integrator = GalleryRun::transient(&GalleryRun::program("D.6", 0, "d6"), 70e-9, 2e-9, &["vout"]);
    integrator.assert_reals("vout", &[(8e-9, 0.05), (18e-9, 0.05), (28e-9, 0.15), (48e-9, 0.25), (68e-9, 0.35)], 1e-3);
}

/// Every fence of Appendix E runs (U4). Each value is derived from the models' reactions, never read off a run; each
/// sample lies between two edges.
#[test]
fn every_fence_of_e_runs() {
    // E.1: `q` starts at `reset` (9). Edge at 10 ns takes d = 5; `rst_n` falls at 15 ns: 9; the edge at 30 ns under reset
    // keeps 9; releasing at 35 ns changes nothing; the edge at 50 ns takes d = 7
    let flop = GalleryRun::transient(&GalleryRun::program("E.1", 0, "e1"), 55e-9, 1e-9, &["q"]);
    flop.assert_integers("q", &[(5e-9, 9), (12e-9, 5), (17e-9, 9), (32e-9, 9), (37e-9, 9), (52e-9, 7)]);

    // E.2, the latch: `held` is None (shown 255) until `en` rises at 2 ns (d = 1), follows d to 2 at 3 ns and keeps it
    // once `en` falls at 4 ns. The set-reset latch: s at 1 ns gives qn = 0 at 1.01 ns and q = 1 at 1.02 ns; r at 3 ns
    // gives q = 0 at 3.01 ns and qn = 1 at 3.02 ns
    let latches = GalleryRun::transient(&GalleryRun::program("E.2", 0, "e2"), 6e-9, 5e-12, &["shown", "q", "qn"]);
    latches.assert_integers("shown", &[(0.5e-9, 255), (1.5e-9, 255), (2.5e-9, 1), (3.5e-9, 2), (4.5e-9, 2), (5.5e-9, 2)]);
    latches.assert_levels("q", &[(0.5e-9, false), (1.005e-9, false), (1.015e-9, false), (1.025e-9, true), (2.5e-9, true), (3.015e-9, false), (3.025e-9, false), (5.5e-9, false)]);
    latches.assert_levels("qn", &[(0.5e-9, true), (1.005e-9, true), (1.015e-9, false), (1.025e-9, false), (2.5e-9, false), (3.015e-9, false), (3.025e-9, true), (5.5e-9, true)]);

    // E.3: edges at 5, 15, 25, 35 and 45 ns. Operands (3, 4) then (-2, 5) are valid: the third edge accumulates 12, the
    // fourth 12 - 10 = 2, the fifth nothing. The delay line of three holds the d of edge k at edge k + 2
    let pipeline = GalleryRun::transient(&GalleryRun::program("E.3", 0, "e3"), 50e-9, 10e-9, &["acc", "valid_out", "shown"]);
    pipeline.assert_integers("acc", &[(20e-9, 0), (30e-9, 12), (40e-9, 2), (50e-9, 2)]);
    pipeline.assert_levels("valid_out", &[(20e-9, false), (30e-9, true), (40e-9, true), (50e-9, false)]);
    pipeline.assert_integers("shown", &[(20e-9, 255), (30e-9, 1), (40e-9, 2), (50e-9, 3)]);

    // E.4: the edge at 5 ns takes the byte, 15 ns drives the start bit, 25 to 95 ns the bits of 0x53 least significant
    // first (1 1 0 0 1 0 1 0), 105 ns the stop bit, where `busy` falls
    let transmitter = GalleryRun::transient(&GalleryRun::program("E.4", 0, "e4"), 120e-9, 10e-9, &["txd", "busy"]);
    let line = [true, false, true, true, false, false, true, false, true, false, true];
    let sent: Vec<(f64, bool)> = line.iter().enumerate().map(|(k, level)| (10e-9 * (k as f64 + 1.0), *level)).collect();
    transmitter.assert_levels("txd", &sent);
    transmitter.assert_levels("busy", &[(10e-9, true), (60e-9, true), (100e-9, true), (110e-9, false)]);

    // E.5: read before write. Edge 5 ns writes and reads the empty word, 15 ns reads the first value, 25 ns writes 7
    // and still reads the old value, 35 ns reads 7
    let memory = GalleryRun::transient(&GalleryRun::program("E.5", 0, "e5"), 40e-9, 10e-9, &["rdata"]);
    memory.assert_integers("rdata", &[(10e-9, 0), (20e-9, 0xDEAD_BEEF), (30e-9, 0xDEAD_BEEF), (40e-9, 7)]);

    // E.6: the beat at 5 ns loads 1, the one at 15 ns replaces it with 2 while the output beats; the consumer stalls
    // from 17 ns to 37 ns; `valid` of the producer falls at 42 ns, so the edge at 45 ns only empties the slice
    let slice = GalleryRun::transient(&GalleryRun::program("E.6", 0, "e6"), 50e-9, 10e-9, &["valid", "shown", "ready"]);
    slice.assert_levels("valid", &[(10e-9, true), (20e-9, true), (30e-9, true), (40e-9, true), (50e-9, false)]);
    slice.assert_integers("shown", &[(10e-9, 1), (20e-9, 2), (30e-9, 2), (40e-9, 2), (50e-9, 2)]);
    slice.assert_levels("ready", &[(10e-9, true), (20e-9, false), (30e-9, false), (40e-9, true), (50e-9, true)]);

    // E.7: edges at 10, 30, 50 and 70 ns sample the line: idle, request 0 (15 ns to 35 ns), idle, request 1 (55 ns)
    let interrupts = GalleryRun::transient(&GalleryRun::program("E.7", 0, "e7"), 80e-9, 20e-9, &["pending"]);
    interrupts.assert_levels("pending", &[(20e-9, false), (40e-9, true), (60e-9, false), (80e-9, true)]);
}

/// The two-capacitor filter of F.2 driven by one pulse of the charge pump: the closed form of `v(vc)`.
struct LoopFilter;

impl LoopFilter {
    /// The resistance of the zero, the capacitor in series with it and the capacitor at the pump's node (F.2), and the
    /// pump's current (`ChargePump`).
    const RESISTANCE: f64 = 10e3;
    const SERIES: f64 = 10e-12;
    const SHUNT: f64 = 1e-12;
    const CURRENT: f64 = 100e-6;

    /// `v(vc)` at `time` when the pump discharges the filter from `from` to `to` and carries no net current after.
    ///
    /// `c2 dv/dt = -I - (v - m) / r` and `c1 dm/dt = (v - m) / r` give, for `u = v - m` and
    /// `tau = r c1 c2 / (c1 + c2)`: `du/dt = -I / c2 - u / tau`, so `u = -(I / c2) tau (1 - exp(-t / tau))` while the
    /// current flows and `u exp(-t / tau)` after. The charge `c1 m + c2 v` is `-I` times the time the current flowed,
    /// hence `v = (charge + c1 u) / (c1 + c2)`.
    fn voltage(time: f64, from: f64, to: f64) -> f64 {
        let total = LoopFilter::SERIES + LoopFilter::SHUNT;
        let tau = LoopFilter::RESISTANCE * LoopFilter::SERIES * LoopFilter::SHUNT / total;
        let flowing = time.min(to) - from;
        let at_end = -(LoopFilter::CURRENT / LoopFilter::SHUNT) * tau * (1.0 - (-flowing / tau).exp());
        let difference = at_end * (-(time - time.min(to)) / tau).exp();
        (-LoopFilter::CURRENT * flowing + LoopFilter::SERIES * difference) / total
    }
}

/// Every fence of Appendix F runs, `Dram1T1C` with its `analog` block (U4, SC-23). Each value is derived from the
/// models' equations, never read off a run.
#[test]
fn proof02_ac2_feature_merges_buck_s_s1_3_3() {
    // F.1: 0.7 V is 179.2 / 256, so the search ends on 179. The clock rises at 5 ns (trial 128, start high) and the
    // comparisons at 15 to 85 ns keep 128, drop 192, keep 160 and 176, drop 184 and 180, keep 178 and 179
    let converter = GalleryRun::transient(&GalleryRun::program("F.1", 0, "f1"), 90e-9, 10e-9, &["code", "done", "adc.vdac"]);
    let codes = [128, 192, 160, 176, 184, 180, 178, 179, 179];
    let trials: Vec<(f64, i128)> = codes.iter().enumerate().map(|(k, code)| (10e-9 * (k as f64 + 1.0), *code)).collect();
    converter.assert_integers("code", &trials);
    converter.assert_levels("done", &[(80e-9, false), (90e-9, true)]);
    converter.assert_reals("adc.vdac", &[(90e-9, 179.0 / 256.0)], 1e-4);

    // F.2: the oscillator runs at 1 GHz while v(vc) = 0, so the clock rises at 0, 0.75, 1.75 and 2.75 ns and the divider
    // by 8 raises `fdiv` there; `dn` follows. The reference rises at 4 ns, `up` follows and both are reset 50 ps later;
    // the two currents cancel while both are high, so the pump discharges the filter from 2.75 ns to 4 ns only
    let loop_run = GalleryRun::transient(&GalleryRun::program("F.2", 0, "f2"), 5.5e-9, 0.5e-9, &["pll.up", "pll.dn", "pll.fdiv", "pll.vc"]);
    loop_run.assert_levels("pll.up", &[(2.5e-9, false), (3.5e-9, false), (4.5e-9, false)]);
    loop_run.assert_levels("pll.dn", &[(2.5e-9, false), (3.5e-9, true), (4.5e-9, false)]);
    loop_run.assert_levels("pll.fdiv", &[(2.5e-9, false), (3.5e-9, true)]);
    let filtered: Vec<(f64, f64)> = [3.5e-9, 4.5e-9, 5.5e-9].iter().map(|&time| (time, LoopFilter::voltage(time, 2.75e-9, 4e-9))).collect();
    loop_run.assert_reals("pll.vc", &[(2.5e-9, 0.0)], 1e-3);
    loop_run.assert_reals("pll.vc", &filtered, 1e-3);

    // F.3: the bit line is precharged to 0.5 V until 1 ns; the word line rises at 2 ns and the 100 fF line shares its
    // charge with the empty 30 fF cell: 0.5 * 100 / 130 V, about 20 time constants before 4.5 ns. The word line not
    // raised keeps its cell at 0 V. The behavioural cell holds `false` and drives its line to 0 V through 2 kohm
    // (0.2 ns with 100 fF)
    let array = GalleryRun::transient(&GalleryRun::program("F.3", 0, "f3"), 6e-9, 0.5e-9, &["dram.bl[0]", "dram.bank.cells[0][0].sn", "dram.bank.cells[1][0].sn", "line[0]", "q[0]"]);
    let shared = 0.5 * 100.0 / 130.0;
    array.assert_reals("dram.bl[0]", &[(0.5e-9, 0.5), (4.5e-9, shared)], 1e-3);
    array.assert_reals("dram.bank.cells[0][0].sn", &[(0.5e-9, 0.0), (4.5e-9, shared)], 1e-3);
    array.assert_reals("dram.bank.cells[1][0].sn", &[(4.5e-9, 0.0)], 1e-3);
    array.assert_reals("line[0]", &[(0.5e-9, 0.5), (4.5e-9, 0.0)], 1e-3);
    array.assert_levels("q[0]", &[(6e-9, false)]);

    // F.4.1: a wired AND of the two requests: low as soon as one source pulls
    let wired = GalleryRun::transient(&GalleryRun::program("F.4", 0, "f4_wired_and"), 3e-9, 0.5e-9, &["board.irq_n"]);
    wired.assert_levels("board.irq_n", &[(0.5e-9, true), (1.5e-9, false), (2.5e-9, false)]);

    // F.4.2: the pull-up alone, then a strong 0 of one pin, then of both
    let open_drain = GalleryRun::transient(&GalleryRun::program("F.4", 1, "f4_open_drain"), 3e-9, 0.5e-9, &["bus.sda"]);
    open_drain.assert_drives("bus.sda", &[(0.5e-9, "1", "Pull"), (1.5e-9, "0", "Strong"), (2.5e-9, "0", "Strong")]);

    // F.4.3 and F.4.4: the keeper before any drive, one buffer, none (the kept level), the other, both in conflict,
    // both agreeing
    let tri_state = GalleryRun::transient(&GalleryRun::program("F.4", 2, "f4_tri_state"), 6e-9, 0.5e-9, &["bus.line"]);
    tri_state.assert_drives(
        "bus.line",
        &[(0.5e-9, "x", "Weak"), (1.5e-9, "1", "Strong"), (2.5e-9, "1", "Weak"), (3.5e-9, "0", "Strong"), (4.5e-9, "x", "Strong"), (5.5e-9, "1", "Strong")],
    );

    // F.4, the typed bus, a fragment with no module: no driver is `Free`, one is its byte, two are `Contended`
    let typed = SpecCorpus::corpus()
        .into_iter()
        .find(|block| block.file.starts_with("appendix_f") && block.class == BlockClass::Fragment && block.text.contains("pub nature DataBus"))
        .expect("the typed bus of F.4");
    let typed_program = format!("{}\n{}", typed.text, GalleryRun::harness("f4_typed_bus"));
    let bus = GalleryRun::transient(&typed_program, 3e-9, 0.5e-9, &["bus"]);
    bus.assert_variants("bus", &[(0.5e-9, "Free", None), (1.5e-9, "Byte", Some(7)), (2.5e-9, "Contended", None)]);

    // F.5: 1 pF at 1 V and 3 pF at 0 V keep their voltages until the switch closes at 1 ns, then share 1 pC over 4 pF
    let sharing = GalleryRun::transient(&GalleryRun::program("F.5", 0, "f5"), 2e-9, 0.5e-9, &["charge.a", "charge.b"]);
    sharing.assert_reals("charge.a", &[(0.5e-9, 1.0), (2e-9, 0.25)], 1e-4);
    sharing.assert_reals("charge.b", &[(0.5e-9, 0.0), (2e-9, 0.25)], 1e-4);
}

/// F.3: a word line that starts low has not fallen at `(0, 0)`, so the behavioural cell keeps `bit = false` although
/// its bit line is precharged above `vdd / 2`: once selected at 2 ns it drives the line to 0 V, not to `vdd`.
#[test]
fn a_bit_line_above_half_the_supply_at_time_zero_stores_nothing_in_the_behavioural_cell() {
    let program = GalleryRun::program("F.3", 0, "f3");
    assert!(program.contains("v(p) +> 0.5;"), "the harness precharges the line");
    let array = GalleryRun::transient(&program.replace("v(p) +> 0.5;", "v(p) +> 0.9;"), 6e-9, 0.5e-9, &["line[0]"]);
    let bound = ToleranceContract::TRAN_VOLTAGE.abstol() + ToleranceContract::TRAN_VOLTAGE.reltol() * 0.9;
    array.assert_reals("line[0]", &[(0.5e-9, 0.9), (4.5e-9, 0.0)], bound);
}

/// F.3: with the declaration of `Dram1T1C` alone, without the block the appendix gives its behaviour in, the storage
/// nodes float and the operating point fails.
#[test]
fn f3_without_the_behaviour_of_its_cell_is_e0503() {
    let program = GalleryRun::program("F.3", 0, "f3");
    let start = program.find("/// The analog behavior of the cell").expect("the block of `Dram1T1C`");
    let end = start + program[start..].find("\n}\n").expect("the block ends") + 3;
    let bare = format!("{}{}", &program[..start], &program[end..]);
    let failure = GalleryRun::attempt(&bare, 6e-9, 0.5e-9, &["q[0]"]).expect_err("the storage node floats");
    assert_eq!(failure.code().map(|code| code.as_str().to_string()), Some("E0503".to_string()), "{failure}");
    assert!(failure.to_string().contains("cells[0][0].sn"), "{failure}");
}
