# Verification of `chore/short-parity` (1e3e8e8bb against 13fa96c0c)

**FAIL**: two findings to repair (P1, P2), one small one (P3). The pss commits (`pss.rs`, `history_period.rs`) are judged elsewhere.

## Findings

**P1. Eight public modules of `std::spice` have no value compared in the gate any more, and nothing says so.** A `Feature`
of `CoveringSet` does not tell one library module from another, so the covering set of a smoke matrix keeps 2 to 4 cells and
drops terminal lists, which were what those matrices walked (`every_terminal_list_of_…`). Compared on main, not on the branch:

- placed by no gate test at all: `Bsim3SoiFdBodyNode`, `Bsim3SoiFdBodyNodeSelfHeating`, `Bsim3SoiPdBodyNodeSelfHeating`,
  `HisimHv1Substrate`, `HisimHv1SubstrateSelfHeating`, `HisimHv2SubstrateSelfHeating`;
- solved by `self_heating_off` with no value compared: `Bsim3SoiPdSelfHeating`, `Bsim3SoiFdSelfHeating`.

Each such module is its own list of params forwarded to the device, one of the places where a slip is likely. Mutation: `w: 2.0 * w` in the
forward of `HisimHv1SubstrateSelfHeating` doubles its drain current (7.98 mA to 15.95 mA); the two kept cells (`nmos_plain`,
`pmos_self_heating`) give the same values to the last digit.
Repair: a `Feature` for the placed module brings the eight back, at some 20 to 60 s a cell under load; or, far cheaper, one
test of `piperine-language` that reads each variant from the POM and holds that every param has the default of the plain
module and is forwarded under its own name (it holds the forwarding for every variant, not only these; not the terminals' order).

**P2. An array written at a port loses the codes of the specification** (`351dd8303`). Part III has `E0251` for an
incompatible nature and `E0313` for another shape (§8.1.10); main gave them, the branch gives `E0180`, once for each element:

| program | main | branch |
|---|---|---|
| `E2([odd, odd])`, `E2([hot, hot])`, `V2([hot, hot])` | `E0251` | `E0180` twice |
| `Nest([e3, e3])`, `Nest([[e, e, e], [e, e, e]])` at `[[VSignal; 2]; 2]` | `E0313` | `E0180` twice |
| the same nodes named (`E2(oo)`) | `E0251` | `E0251` |

**P3. The lossy line: the RC line is compared in dc alone.** The 20 features the author counts do not matter: 17 are the MOSFETs
and stimuli of the inverter decks (held by the `mos1` matrix, `ld` by `mos2` and `mos6`), one is the stage count (`inverter_three_lines` of
`single_lossy` keeps a nonlinear driver on a line), one the analysis, one `rel`. What matters is not counted, for no feature
tells the RC, RG, LC and RLC arms apart. Kept: `lc_ac`, `rc_dc`, `rg_divider`, `rlc_controls`, `rlc_step`. The comment of
`each_case_of_the_lossy_line_runs_a_step_response` ("the values are held by the matrix cells") is false now for `rc_step` and
`rg_step`. Cheap cell: **`rc_ac`** (0.5 s) for the small signal of the RC arm; its transient needs `rc_step` (about as long as
`rlc_step`, 21 s in the walk; it could take the place of the RC row of the smoke test, which solves the same twin).

## Mutations (scratch copies of the twins and models)

| defect | effect | seen by the gate |
|---|---|---|
| RC arm, own kernel in time `1.1 * cbyr` | `rc_step` 8.2 mV of 0.98 V (bound 1 mV) | **no**: `rc_dc` unchanged, smoke level 0.5 V passed |
| RC arm, `rc_h2_response` of `1.1 * len` | `rc_ac` 4.7 % | **no**: `rc_dc` unchanged |
| LC arm, sign of the seed `i2` | `lc_initial_conditions` 50 mV | **no**: `lc_ac` unchanged; the seeded test runs the RLC arm |
| `HisimHv1SubstrateSelfHeating`, width doubled | drain current twice | **no** (P1) |
| control: RLC arm, own kernel `1.1 * alpha` | `rlc_step` 5.8 mV of 0.84 V | yes |

The mutated twins were solved by the CLI and compared with the unmutated ones; "seen" is whether a cell the gate keeps, or
its smoke level, moves beyond its bound. The gate's tests themselves were run on the unmutated library only.

## What passes

- **`99f0e892c`, the remembered panic.** 27 programs (other instance, other params, given params, presence probes, generic
  arguments, panics in functions and loops, unread branches and `match` arms, the call depth of 1 024), main's CLI against the
  branch's: the same output, code, place and count in all. The memo is keyed by the substitution, the given levels, the
  bindings and the frame's params, and keeps nothing under a probe. `cpl_refused` is one `E0104` in 12 s; main did not
  finish it in 290 s, so its text was not compared with main's.
- **`67fc97a4a`, `351dd8303`, what is accepted.** 33 programs of arrays: mixed compatible nodes, `gnd` first or alone, rows named or written,
  a const length read from the array are accepted now; an incompatible element, a wrong length, a bit, a number, `gnd` for a
  row stay refused. No unsound program was accepted. Only the codes of P2 are wrong.
- **Named losses**: the rings, the inverter chains and decks, the coupled matrix against ngspice, and the coupled transient
  after 3.8 ns (reflections, fall, settling) are said in the sources and stay in `measurements`.
- `self_heating_off`, `call_matrix` and `fixes` compare what they did, over one load. `contract.rs` and the twins are not touched.
- `measurements` compiles, its `--no-run` line stands in `examples/buck/README.md`; every `uncited_tests.tsv` row of the
  crate names a test that exists. The guards of the suite's hygiene, of its report and of the ledger pass (24 tests); the rest of
  the guards was not run to its end here.
- Run by filter: 8 tests of the lines, HiSIM_HV1 and BSIM3SOI-FD smoke, all green in 148 s on a loaded machine.

# Verdict 2 (2026-12-29, over `6f9f0b7d1`)

**PASS, with two repairs made here.** P1, P2 and P3 are closed.

- **Arrays at ports.** 87 spellings (nested, mixed, repeated, named and written rows, alias, const lengths, arrays in a struct,
  `gnd`, numbers, bits) against a binary with main's typing. One regression found and repaired (`48374fdac`): a port of two const
  lengths, `[[VSignal; N]; M]`, given `[[a, b], [b, a]]`, which main takes, was `P0004`: the inner length was left a
  parameter. Every open length is now taken from the rows written; a test elaborates it. An array wrong as a whole has main's
  code (`E0251`, `E0313`). A mixture of natures is `E0180` on each wrong element, where main also said `E0251` or `E0313` for
  the first; `gnd` for a row is `E0180`, `E0112` on main. Nothing wrong was accepted.
  Left open, small: a row written as a repeat is not looked into. `Nest([[h; 2], [h; 2]])` and `Nest([[v1; 3], [v1; 3]])` give two
  `E0180` where main gives one `E0251` and one `E0313`, and `Nest([[e1; 2], vv])` is refused (`E0180`, as on main) though
  `[[e1, e1], vv]` connects. `written_in_shape`, `type_as_written` and `element_meets` need the case of a repeat.
- **The variant test.** It could pass wrongly in one way that matters: a constant flag (`body`, `body_port`, `substrate_port`,
  `cosubnode`, `thermal_port`) was read by nothing for the variants no cell places. Repaired (`47d17c950`): each flag must follow
  from the variant's terminals, and every param of the device must be bound, so no default of the inner device is ever read (`vbsusr_evaluation`, which the
  device gives to its own copy, is the one named exception). Seen to fail for a width doubled, a param left out, two flags
  turned, a body kind changed and two terminals swapped. A variant left out changes the pinned 7 devices and 35 variants.
- **The four mutations of verdict 1** are all seen by the gate's own tests, run by filter: `rc_step`, `rc_ac` and
  `lc_initial_conditions` fail in the covering set of the lossy line, the doubled width in the variant test. Sources put back:
  the covering set passes (114 s on a loaded machine).
- **The removed smoke test** alone held that the RLC step runs from 10 ns to 47 ns without failing. It compared no value
  there: its level, 0.1 V, is reached before 10 ns. The other three cases ran as long as their cells do.

Run: the 18 tests of `carrier_arrays`, the variant test, the covering set of the lossy line, the repository guards. Not run: the
whole parity target, the rest of the language suites after `48374fdac`.
