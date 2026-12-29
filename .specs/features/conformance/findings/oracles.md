# Findings of the lane `oracles`

One section per finding: the item, the smallest program, what the rule says, what happens. The case stays as the rule says. Run with
`/var/tmp/lanes/piperine-conformance-bin`.

## 1. SILENT WRONG VALUE: the initial value of an `out` port is lost under a signal whose type has a `Default`

- **Items**: 5.2.3, 5.2.6, 3.3.4.
- **Program**:
  ```
  module Source(out d: Bit<Logic> = Logic::H) {}
  digital for Source { on at(10n) { d <- Logic::L; } }
  module Twin() { signal d: Bit<Logic>; let s = Source(d); }
  ```
- **The rule**: the instance holds the drive, so the port's `= value` is the carrier's first commit; the parent's signal may give none (`E0223`).
  `d` is 1 from time 0 to 10 ns.
- **Seen**: `d` is `x`, the `Default` of `Logic`, until 10 ns. `Bit<Option<u8>> = Some(1)` starts at `None` in the same way, and another instance that
  reads the signal reads `None`. Right: `Bit<u8> = 7` (a type with no `Default`), and a signal of the module that drives it.
- **Shown by**: `oracle_digital::pipeline_equals_its_record`, net `shown`, which should be 1 at 25 ns (Verilator) and stays 255; the test will fail until
  this is fixed. The harness `gallery_runs/e3.msl` run with the binary gives 255 at 30 ns where `galleries::every_fence_of_e_runs` expects 1.
- **Cause**: not looked for.

## 2. The thin margins of `diode_iv` and `tran_rc`

No defect. The experiment was run with the command line and is in the headers of `crates/piperine-parity/tests/parity/dc.rs` and `tran.rs`. What is left
for the build phase: nothing changed in either test, so only that both still pass. The command line prints seven digits, which is under 0.001 of the bound.
| Input changed | Worst share of the bound |
| ------------- | ------------------------ |
| `diode_iv`, none | 0.369 at 0.75 V |
| `diode_iv`, ngspice `reltol` 1e-6 | 0.008 |
| `diode_iv`, ngspice `abstol` 1e-15; `vntol` 1e-9 | 0.369; 0.369 |
| `diode_iv`, ngspice `gmin` 1e-15; 1e-11 | 0.998; 8.9, both at -1 V |
| `diode_iv`, Piperine `reltol` 1e-6 | 0.369 |
| `tran_rc`, none | 0.51 at 0.2 us |
| `tran_rc`, ngspice maximum step 10 ns | 0.12 |
| `tran_rc`, Piperine maximum step 1 ns | 0.57 |
| `tran_rc`, both at 1 ns | 0.001 |
| `tran_rc`, ngspice `reltol` 1e-6; `trtol` 0.01 | 1.09; 1.45 |
