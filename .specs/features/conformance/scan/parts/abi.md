# Conformance scan, part `abi`: The device ABI specification (`docs/abi/`) against `piperine-abi`

Coverage, notes and what was not covered. The findings of this part are entries of `../divergences.md` (CD) and `../self_contradictions.md` (SC):

| Finding | Entry | Title |
| --- | --- | --- |
| `abi-1` | CD-98 | the owner reads the field name `known` of a layout as data, and the specification has no such rule |
| `abi-2` | CD-24 | a whole-array read of `DISCRETE_PIN_CHANGED` is one byte and receives a byte of the view struct |
| `abi-3` | CD-79 | the Rust thunk refuses an every-element value of an array parameter, which §2.5 allows |
| `abi-4` | CD-99 | `Shape.size` and the `size` of the two frames are never read |
| `abi-5` | CD-100 | an infinite crossing value fails the solve without `E0507` |
| `abi-6` | CD-112 | the caller does not zero `message` before `evaluate` and `react` |
| `abi-7` | CD-101 | the default shape is interpreted without being validated |
| `abi-8` | CD-45 | a second writer of a crossing, an operating-point variable, a limit or a delay is accepted, last one wins |
| `abi-9` | CD-113 | no rule gives the length of a single value's `initial_value` |
| `abi-10` | CD-114 | a function that writes nothing is checked by V4 too |
| `abi-11` | CD-115 | a shape refused against the default shape names the parameter, not its number |
| `abi-12` | CD-116 | citations and names that point nowhere |
| `abi-13` | CD-117 | the encodability of session nets is wider and less stated than §5.3 |

Read-and-compare only: no cargo, no probe run (a raw shape cannot be fed through the CLI). Every finding cites the
deciding code. Paths are relative to `<repo>`.

## Coverage

| Section | Rules | IT | IU | DV | SS | NC |
| --- | --- | --- | --- | --- | --- | --- |
| index.md (status, counts, citations) | 3 | 2 | 0 | 1 | 0 | 0 |
| §1 Conventions | 9 | 8 | 0 | 0 | 1 | 0 |
| §2 Library and device type | 8 | 6 | 0 | 2 | 0 | 0 |
| §3 The shape | 5 | 3 | 1 | 0 | 0 | 1 |
| §4 Pins | 13 | 12 | 0 | 0 | 1 | 0 |
| §5 Linkage | 10 | 8 | 0 | 1 | 1 | 0 |
| §6 Analog tables | 18 | 16 | 0 | 0 | 1 | 1 |
| §7 Code and aspects | 24 | 22 | 0 | 2 | 0 | 0 |
| §8 Entry points | 14 | 11 | 1 | 2 | 0 | 0 |
| §9 Execution rules | 7 | 5 | 0 | 1 | 0 | 1 |
| §10 Validation (V1 to V9, order, counts, bind) | 12 | 12 | 0 | 0 | 0 | 0 |
| §11 Versioning | 4 | 2 | 1 | 0 | 0 | 1 |
| §12 Threading | 4 | 3 | 1 | 0 | 0 | 0 |
| §13 Error reporting | 6 | 5 | 0 | 1 | 0 | 0 |
| Annex C, D (informative) | 7 | 4 | 0 | 0 | 1 | 2 |
| Annex E (normative for the two crates) | 6 | 6 | 0 | 0 | 0 | 0 |
| Annex F (claims of what changed) | 3 | 2 | 0 | 1 | 0 | 0 |

Totals in `abi.tsv`: IT 127, IU 4, DV 11, SS 5, NC 6 (153 rows; the table above is those rows counted by section).

What holds exactly, checked number by number: every struct's field order, offset and size (32 structs,
`src/raw/specified.rs` against the listings, pinned by `tests/contract/layout.rs` and `src/raw.rs:51`); every
enumeration value, including `term_operator::CONVOLUTION` 4 and `aspect::TERM_KERNEL_LAG` 25 to `TERM_RESPONSE` 28;
`Term` at 64 bytes with the two compaction fields at 52 and 56; the fifteen rows of the access table of §7.3 cell by
cell (`validate/access.rs:83-112`); conditions 4 and 5; the nine rules in their order; the loader's `size` and
`minor` refusals; the seventeen attributes and the ten error messages of Annex E.


## Not covered

- No probe was run: the CLI takes MSL, not a raw shape, and cargo is out of bounds; every finding is from the
  deciding code. abi-2 in particular should be confirmed by a planted raw shape in `tests/contract`.
- The producers (`piperine-plan`, `piperine-transpile` and its `runtime/`) were read only where a finding led
  (the `known` layout, the load path, the default-shape comparison); that the shapes they emit use each table as
  §4 to §7 say is held by `tests/book/abi_msl_rows.rs` and was not re-derived.
- Annex C row by row and most of Annex D (the transient step, the landing rule, horizon repetition, the zero-width
  solve, AC and noise, observation): informative, sampled only (20 rounds, the Illinois rule, the cone check and
  the kernel calls were found where the annex says).
- The convolution weights of §6.1.1 were not re-derived against `device/convolution.rs`; the tests of
  `analog-solver/tests/boundary/convolution.rs` hold the RC equivalence.
- §6.6 rule 3 (a trace record survives a rejection) and what a digital function's write of an array pin carries
  (`Write` has no element; §9.2 speaks of "per element") were not traced.
- Fused units change how the engine lands a unit's commits (`digital-solver/src/fused.rs`, `run.rs:1165-1196`);
  MD-91 rule 2 keeps that out of `docs/abi` on purpose, so it is noted, not reported. `BytesMut` in `raw` belongs to
  `piperine_derive_3`, which §2.1 puts outside the specification.
