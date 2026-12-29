# Census before host-analyses

Taken 2026-12-23 by reading, on the branch `hw-core`. No `cargo` ran: every "passes" below is left to the build lane and says so.

## 0. The head

`git log --oneline -1` at the time: `1fbb742c1 docs(specs): a batch over a firmware runs on one thread`. The branch was cut from `sc-10` and holds phase 0 (T1 to T11) and phase 1 (T13 to T20) of `sweeps-montecarlo-optimization`, not yet built. It does **not** hold `main` (`git merge-base --is-ancestor origin/main HEAD` fails): `mcu-cosim` and the later phases of `spec-closure` are merged below it afterwards, by the orchestrator's order.

## 1. The delivered rows

`git grep -n '<test name>' -- crates tests`, on this branch:

| Row | Found | State |
| --- | --- | --- |
| T53 (operating-point variables by path) | `crates/piperine-api/tests/session/operating_point_lets.rs`: `sm03_ac1_host_names_top_g_id_id_named`, `sm03_ac1_ac_noise_and_pss_give_the_variable_its_operating_point_value`, `sm03_ac1_a_let_of_every_type_with_repr_is_read_by_path` | written; its run is the build lane's |
| T731 (`<instance>.analog.<name>`) | nothing in `crates/piperine-api` reads the host path | missing here: it comes with the merge of `spec-closure` |
| T407 (`ttol`, `dt_min`) | `session::core03_ac3_where_run_key_ttol_dt_min_given` | written; its run is the build lane's |
| T382 (`--stream` against a signal name) | no test `strm01_ac4_stream_name_names_stream_also_name_signal`; `allowances/proof_ledger.tsv` lists it as naming no test | missing here: it comes with the merge of `spec-closure` |
| T423 (the twin of `four_diode`) | no `four_diode.msl` | missing here: lane `hw-library` wrote it (its T28), so T423 must not write it again |
| `HarmonicTable` | `crates/piperine-parity/src/spice/harmonics.rs:11` | present |

The task says a missing row stops the feature. **Ruling of the orchestrator's order, for the user's review**: the phase goes on, because the three rows are of `spec-closure` phases that merge below this branch later, and only T20 (the list of variables, for the path `<instance>.analog.<name>`) reads one of them.

## 2. The names of the day

- The request module: `crates/piperine-api/src/request.rs` (`RequestAnalysis`, `RunSpec`, `Keys`, `RUN_KEYS`, `ANALYSIS_KEYS`), `request/run_table.rs` (reads a `[run.<name>]`), `request/rules.rs` (`Rules`), `request/overrides.rs` (`RequestOverrides`), `request/options.rs`, `request/grid.rs` (`RequestGrid`).
- `Project`, `Verdict` (without `Api`, by T1 of the sibling), `CompiledDesign`, `CancelToken`.
- `pub fn run(&mut self, sink: &mut dyn RunSink) -> Result<Table, Failure>` (`crates/piperine-api/src/session.rs`).
- Helpers of `tests/analyses/analyses.rs`: `AnalysisRun` and its requests (`op`, `transient`, `dc`, `ac`, `small_signal`, `with_params`). `tests/session/metadata.rs` opens a session of a source text and reads `Session::metadata`. Sinks: `piperine_parity::sinks::{Ignore, Kept}`.

## 3. Where `docs/spec` lists run keys

`git grep -n 'run key' -- docs/spec`: `part_viii_host.md` §23 (the paragraph after the table of session options, which names the option keys) and `appendix_c_implementation.md` C.2 (the first paragraph) and C.2.1 (one row for each number a key changes). No list names the keys of an analysis (`from`, `sweep`, `input`): T29 of lane `hw-library` adds the ones of this feature.

## 4. ngspice

`ngspice --version`: ngspice-47. `ngspice -b sp_lpf.cir` (the deck of design.md, `sp dec 1 1e3 1e9`) gives 7 rows and the vectors `S_1_1`, `S_1_2`, `S_2_1`, `S_2_2` by `wrdata`, each as frequency, real and imaginary part. The first row: `1.00000000e+03  4.99999991e-01 -3.92699060e-05  1.00000000e+03  4.99999972e-01 -1.17809718e-04  1.00000000e+03  4.99999972e-01 -1.17809718e-04  1.00000000e+03  4.99999917e-01 -3.53429154e-04`.

## 5. The call sites of the four getters

`git grep -cE '\.(noise_report|run_timing|fusion_report)\(\)|session[^;]*\.statistics\(\)' -- crates src tests`: 40 lines.

```
crates/piperine-api/src/session/transient.rs:1
crates/piperine-api/tests/buck_accuracy/buck_accuracy.rs:2
crates/piperine-api/tests/buck_accuracy/power_stage_bench.rs:1
crates/piperine-api/tests/buck_long.rs:1
crates/piperine-api/tests/digital_bench/measure.rs:1
crates/piperine-api/tests/params/noise.rs:3
crates/piperine-api/tests/session/fusion.rs:14
crates/piperine-api/tests/session/session.rs:5
crates/piperine-cli/src/commands/run.rs:1
crates/piperine-parity/src/digital_session.rs:2
crates/piperine-parity/src/scenario/run.rs:1
crates/piperine-parity/tests/source_behavior/noise_density.rs:1
crates/piperine-parity/tests/source_io/noise.rs:2
crates/piperine-parity/tests/source_io/traces.rs:1
crates/piperine-parity/tests/source_stdlib/standard_library_generic.rs:1
crates/piperine-python/src/session.rs:2
tests/scenarios.rs:1
```

## 6. `four_diode.msl`

`ls tests/e2e/twins/four_diode*`: `four_diode.cir` alone on this branch. Lane `hw-library` adds `four_diode.msl` and `four_diode.command`.

## 7. The bytes of the twins

`sha256sum tests/e2e/twins/*.stdout`, the reference of C71:

```
26cffa16128cdfafbe4cd3824b95cf1dea8b4bffc952f88d53dfed298e727eea  tests/e2e/twins/ac_rc.stdout
9dcfe13db3e914d5884c37c4f5447d4d72b373005443c4df5505206f91152972  tests/e2e/twins/delay_tline.stdout
80b4053906e160474c0bdb7de71cacf4c988fe8a915b79483fda92f62f677627  tests/e2e/twins/diode_iv.stdout
d5200f3fe9cc2bd5e710540018e9ffe6bcecced627f2b8ca6b06ca9aabea8c21  tests/e2e/twins/diode_rev.stdout
62ac731c2b3a79cfe12ee233aee5faf8cc545419208c2e861e5228d9d7c47065  tests/e2e/twins/diode_rs.stdout
ad0e01999ffc0ebdf07c86455e564e2b38d7413648bd45dcb7849df5a4fd25e1  tests/e2e/twins/diode_series.stdout
15cb5f55c960df274a5baa91a270200a9f815e403ca43bf53b13531a5f96368d  tests/e2e/twins/divider.stdout
a181d0a5223bbf9e388c74acaa313e791ebe28bf21e57ecff2931a5e27a5a821  tests/e2e/twins/isrc_r.stdout
486159d23a7643449be94534165bb0f55574194c32c1d64190ccccf4d4b7361d  tests/e2e/twins/noise_diode.stdout
9ca3eeb7fb7b2d411389635b2527517f4be5e010fa4a6420f41a82140edb0704  tests/e2e/twins/noise_rc.stdout
8328a454bb17d5e2ee87a706f2b64aa40e8c2c175f7620ec2998d257faadc9d4  tests/e2e/twins/noise_switch.stdout
634d75008f5b38bfdaecf5da79eb2104a5aa698415f952e1fefa9f655a582581  tests/e2e/twins/pss_rc.stdout
2470e1072b9c6e2c150688cd2d7b93da91829bfc1be67c7b6cea9eaf82ac1d5d  tests/e2e/twins/pz_lowpass.stdout
9adf7c3c1ce3e1a34c137e50008e2b4c757538213a7c600e5cb40cf348d07175  tests/e2e/twins/sens_divider.stdout
f40816a768a364afc7e6b64e80c559cfebbe390a115c0e706c3b2263bed49ca1  tests/e2e/twins/temp_res.stdout
f8e9b37123f5eb68e616f376be4354a4d03eab25bfc1296b1d668a52522f845b  tests/e2e/twins/tf_current.stdout
f615665be66b530eb6b3f3275a0c11aec974a3ad4cfb7dd9d344355acbb82347  tests/e2e/twins/tf_divider.stdout
15279cea5a91222ada9601fb6656d67e192dc674d2a25a0749f067b6fc5d4c29  tests/e2e/twins/tnom_res.stdout
b3d0191b3c150914b9d986f990f3ac61be3f7985e4037041410b8516b771a232  tests/e2e/twins/tran_corner.stdout
b4f7a0841a054ef5e12f75337d5654c78e46ed8fe71008b05cc39c4b6906057c  tests/e2e/twins/tran_dq.stdout
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  tests/e2e/twins/tran_floor.stdout
5a29f305fea668456eda77d2f454c8ab47950cf2e0798d2d02f3a30fc5c80c72  tests/e2e/twins/tran_jump.stdout
00f654cc50d7e4f01b9f47e49ba999a7b4551d9c6a91013240e41605b5097245  tests/e2e/twins/tran_rc.stdout
582a9b0b8b6eea7746533ab1cf364723414e6b3ffd629212e832617768b89a72  tests/e2e/twins/uic_rc.stdout
```
