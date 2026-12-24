# Baseline

The census the lanes start from. Decided by the coordinator on 2026-12-24: phase 1 starts before `spec-closure` is on
`main`; what is not true yet is written "missing on the base" and the census is repeated at the end of the feature.

## 1. The base

`git log -1 --oneline all-join`: `7d89d69d7` of 2026-12-24, merged with the plan into `8bdfb0c7a`. **Missing on the base**: `spec-closure` is
not closed and not on `main`; its `verification-phase-*.md` go up to phase 3.

## 2. The line with `spec-closure`

`grep -rn "fn <name>" crates tests` for the name each row gives. No test was run for this section: the full gate of the base is the closure's.

| Subject | On the base |
| ------- | ----------- |
| U1, the twins of the fixtures | `crates/piperine-parity/tests/parity/corpus.rs` (`proof02_ac1_…`) |
| U4, galleries | `crates/piperine-api/tests/session/galleries.rs` (`every_fence_of_d_runs`, `every_fence_of_e_runs`, `proof02_ac2_…`), harnesses in `crates/piperine-api/tests/fixtures/gallery_runs/` |
| U6, the rules of Part V | `crates/piperine-parity/tests/source_execution/part_v_rules.rs` (`proof02_ac3_…`) |
| U8, `ac` and `dc` with a digital part | `crates/piperine-api/tests/analyses/mixed_analyses.rs` (`proof02_ac4_…`) |
| §15.1, the trace of `Front` | `crates/piperine-parity/tests/source_execution/trace_15_1.rs` (`proof03_ac3_…`) |
| Error codes | `crates/piperine-language/tests/spec_structure/codes.rs` and `new_codes.rs` (`code01_ac2_…`, `code01_ac3_…`) |
| C.2.3 and G.38 per item | `crates/piperine-language/tests/support/per_item.tsv` |
| Casts and shifts | `crates/piperine-parity/tests/source_values/old_spec.rs` |
| U2, U4, U9 as rows of `GAPS.md` §8 | **Missing on the base**: §8 "Unproven" says none, so there is no row to take over or to retire |

## 3. The items

Counted by the forms of design.md; `SpecInventory` holds the same numbers in its test. The walkthrough tables of Appendices D, E and F have 95, 63 and 83 rows. Appendices G and I have no item of these forms. Duplicates:
`B.3.7/10`, `H.10/1`, `H.10/2` and `H.10/3` appear twice; the second is `#2`.

| File | Rules | Notes | Codes |
| ---- | ----- | ----- | ----- |
| `appendix_a_lexical.md` | 56 | 11 | 9 |
| `appendix_b_grammar.md` | 44 | 12 | 0 |
| `appendix_c_implementation.md` | 14 | 1 | 0 |
| `appendix_d_gallery_analog.md` | 0 | 3 | 0 |
| `appendix_e_gallery_digital.md` | 0 | 1 | 0 |
| `appendix_f_gallery_mixed.md` | 0 | 5 | 0 |
| `appendix_h_library.md` | 72 | 3 | 0 |
| `index.md` | 20 | 1 | 0 |
| `part_i_values.md` | 262 | 28 | 43 |
| `part_ii_carriers.md` | 88 | 12 | 25 |
| `part_iii_structure.md` | 130 | 31 | 49 |
| `part_iv_behavior.md` | 166 | 24 | 27 |
| `part_v_execution.md` | 105 | 25 | 12 |
| `part_vi_io.md` | 34 | 6 | 11 |
| `part_vii_stdlib.md` | 301 | 18 | 5 |
| `part_viii_host.md` | 44 | 10 | 15 |
| **Total** | **1336** | **191** | **196** |

`docs/abi/`: 59 bold numbered paragraphs, 5 sections of chapter 8 (8.2 to 8.6) and the rows V1 to V9 in Parts I to IV: 73 items. The numbered lists inside a paragraph
are part of it.

### How an id is written

| In the text | Id |
| ----------- | -- |
| `- **§8.2.3**` | `8.2.3` |
| `- **§1 rule 8.**` | `1/8` |
| `8. ` at the start of a line under `## B.3.7` | `B.3.7/8` |
| `- **T2.**`, `- **4a.**` under `## 15` | `15/T2`, `23.3/4a` (always with its section) |
| `> **Resolution.**` | `note 8.2/1`, counted in its section |
| `` | `E0318` | … `` | `E0318` |
| a walkthrough row of a gallery | `D.1/w1`, counted in its section |

## 4. The names of the day

`TestTargets`, `ProofLedger`, `SourceTree` (`piperine-repository-guards`), `SpecTables`, `SpecCorpus`, `GalleryText` (`piperine-language-fixtures`),
`CompileCache` (`piperine-parity`), `ExternalLibrary` (`piperine-transpile`), `Validator`, `VerifyVerdict` (`piperine-abi`) exist under these names.
The kit's report line is `ConformanceLine`: `CheckLine` is a type of the guards crate, and a product type name is declared once.

## 5. Tools

`verilator --version`: 5.032. `ngspice --version`: 47, and `digital.cm` loads (an `adc_bridge`, `d_inverter`, `dac_bridge` deck ran). `cc --version`: Debian 14.2.0-19.

## 6. Space

`df -h /var/tmp`: 27 GB free, under the 35 GB of the plan; accepted by the coordinator.

## 7. The binary of the lanes

`/var/tmp/trunk-check/piperine`. The `COMMIT` file beside it says `9f3c23f7f`, an ancestor of the base `7d89d69d7` six files behind it (`git diff --stat`). Use it as

```sh
PIPERINE_CACHE_DIR=/var/tmp/piperine-cache-conformance-<lane> nice -n 19 /var/tmp/trunk-check/piperine check <case>.msl
PIPERINE_CACHE_DIR=/var/tmp/piperine-cache-conformance-<lane> nice -n 19 /var/tmp/trunk-check/piperine run <case>.msl --analysis op --all-checks
```

`run` exits 0 when a `require` fails (it does not judge): read `pass=` of every line. See `findings/census.md`.

## 8. The first build

`cargo test -p piperine-conformance -p piperine-abi-conformance`: green, no warning. `cargo test -p piperine-transpile --test compile external_library`: green.
`cargo check -p piperine-cli --all-targets`: no warning. The guards are red on the base itself in 8 targets; of the failures, these are this feature's:

| Guard | Why | Until |
| ----- | --- | ----- |
| `workspace_shape::instructions_list_the_kept_crates` | the two crates have no row in the table of `CLAUDE.md` | the user answers Question D |
| `every_proof_names_a_test_that_exists` | the "Checks" of `tasks.md` name the tests the lanes write | the merge of the lanes |
