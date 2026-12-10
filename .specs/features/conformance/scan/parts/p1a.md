# Conformance scan, part `p1a`: Part I §1 to §2 (values, expressions, patterns, control flow, `Repr`)

Coverage, notes and what was not covered. The findings of this part are entries of `../divergences.md` (CD) and `../self_contradictions.md` (SC):

| Finding | Entry | Title |
| --- | --- | --- |
| `p1a-1` | CD-1 | `place op= value` evaluates the place twice (an index with an effect runs twice, and the read and the write hit different elements) |
| `p1a-2` | CD-15 | float `%` is not implemented: `f64` is refused by `P0001`, `f32`/`f16`/`f128` reach an internal error `P0004` |
| `p1a-3` | CD-16 | `<`, `<=`, `>`, `>=` on `bool` and `str` are `E0180`; on `Option<bool>` an internal error; `() == ()` is `P0001` |
| `p1a-4` | CD-46 | an exhaustive `match` over an integer wider than 126 bits needs a `_` |
| `p1a-5` | CD-29 (merged) | a struct or enum that nothing names is not checked at all |
| `p1a-6` | CD-47 | `encode`/`decode` do not resolve on a concrete type, only through a generic `T: Repr` |
| `p1a-7` | CD-48 | a plain enum's explicit discriminants must fit `ceil(log2(V))` bits; negative ones and `#[repr(uN)]` with N > 64 are `P0001` |
| `p1a-8` | CD-49 | inference from uses (§1.4.4) works for an integer literal only: `None`, `[]` and a float literal do not wait for their uses |
| `p1a-9` | CD-17 | a wide integer (more than 64 bits) as an index or a const shift amount fails |
| `p1a-10` | CD-80 | `as` to the same type is `E0182` for every non-numeric type |
| `p1a-11` | CD-50 | `_` as a type is refused where §1.2.12 allows it, and is `P0001` where it is forbidden |
| `p1a-12` | CD-77 (merged) | items inside a block (§1.7.9) are refused |
| `p1a-13` | CD-51 | a string pattern and a unit-struct pattern are refused |
| `p1a-14` | CD-52 | a literal inside a generic struct or enum constructor defaults to `i32` against the required type |
| `p1a-15` | CD-81 | wrong code on forms the spec forbids or names (a cluster of `P0001` "not supported yet") |
| `p1a-16` | SC-14 | raw pointers: `E0101` by §1, `E0900` by Appendix B.3.6 |
| `p1a-17` | note (below, or in `../report.md`) | GAPS §5 entries G4 and G5 are stale |

Scope: `docs/spec/part_i_values.md` lines 1-903. Probes: `probes/p1a/` (the
bracketed names below, e.g. `[zd1]`, are `<name>.msl` there). Probe commands, unless a finding says otherwise:

    check: TMPDIR=<tmp> nice -n 15 taskset -c 0,1,3-11 piperine check <file>
    run:   ... piperine run <file> --analysis transient --stop 6e-9 --stream s

Run probes emit one record `s` from a clocked reaction (`on clk.rise()`), with operands read from signals
(run context) or from `const` items (const context). A one-line `fn ...` probe is that line plus
`module Bench() {}`.

## Coverage

| Section | Rules | IT | IU | RG | RN | DV | AF | SC | SS | NC |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| §1 rules 1-14, Resolutions, constants | 21 | 17 | 2 | 0 | 0 | 0 | 0 | 1 | 0 | 1 |
| §1 error rows (E0101, E0103, E0104, E0105) | 4 | 3 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 |
| §1.1 scalar types (1.1.1-1.1.8) | 8 | 6 | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 0 |
| §1.2 composite types (1.2.1-1.2.14) | 14 | 10 | 2 | 0 | 1 | 1 | 0 | 0 | 0 | 0 |
| §1.3 structs and enums (1.3.1-1.3.11, E0186) | 12 | 9 | 0 | 0 | 0 | 1 | 2 | 0 | 0 | 0 |
| §1.4 typing (1.4.1-1.4.8, 7 `as` rows, E0180-E0183) | 19 | 13 | 1 | 0 | 0 | 5 | 0 | 0 | 0 | 0 |
| §1.5 expressions (table, 1.5.1-1.5.27) | 28 | 16 | 4 | 0 | 2 | 6 | 0 | 0 | 0 | 0 |
| §1.6 patterns (grammar, 1.6.1-1.6.14, E0184) | 16 | 12 | 1 | 0 | 2 | 0 | 0 | 0 | 1 | 0 |
| §1.7 statements (1.7.1-1.7.11) | 11 | 8 | 1 | 0 | 1 | 0 | 0 | 0 | 1 | 0 |
| §1.8 control flow (1.8.1-1.8.16, E0185) | 17 | 15 | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 0 |
| §2 `Repr` (trait, rules 1-11, 8 layout rows, E0110-E0112) | 23 | 14 | 1 | 1 | 0 | 3 | 0 | 0 | 1 | 3 |
| Total | 173 | 123 | 14 | 1 | 6 | 19 | 2 | 1 | 3 | 4 |

The counts are rows of `p1a.tsv` (one class per rule: the worst that applies). A finding may touch several
rules, so 19 DV rows come from 11 DV findings; a rule marked DV/RN is otherwise implemented.

Known holes G4 and G5 (GAPS.md §5): the spec NOW states both (§1.4.5 float-to-integer row and its Resolution
"total: no conversion panics"; §1.5.21 and its Resolution), and the code agrees with the text in BOTH
contexts, for narrow and wide integers and every float width (probes `[a1]` `[b1]` `[b2]`): `5000.7 as u10`
= 1023, `-300.7 as u8` = 0, `300.7 as i8` = 127, NaN = 0, `inf as u64` = max, `1e300 as Int<200>` = max,
`1u8 << 9` = 0, `-1i8 >> 9` = -1, `(1u200 << 199) << 1` = 0, negative amount = `E0104` (const) / `E0105`
(run). Only the GAPS entries are stale (finding p1a-17).


## Not covered
- §2 rule 11 (all-zero bytes of the byte form) and rule 7 (behavior never depends on the encoding): ABI
  level, not reachable by a source probe; NC.
- The `Option<T>` row of the `Repr` table by value: an `Option` passed to a generic `T: Repr` function is
  `P0001` ("an expression the type checker gave no value type", owner L86; "this form of an `Option` value"),
  so the layout could not be read from source; the transpiler's print tests cite §2 rule 6.
- Exact rounding of `f16`/`f128` arithmetic and of integer-to-float ties: only const-versus-run agreement
  was probed (`[zg1]` all `true`; `[v1]`); the bit-exact oracle is `piperine-numbers` and its fixtures,
  which I did not run (no cargo).
- §1.4.7 (node chosen at elaboration, `E0133`): tests exist (`types_carriers/handles.rs`,
  `elab_structure/handles.rs`, `templates/choices.msl`); not probed, it belongs with Part II/III.
- `analog`-context evaluation of the value rules (§1 rule 10 "at every iterate"): only the digital
  reaction, `fn` and const contexts were probed. The interpreter backend was not exercised (CLI runs the
  compiled one).
- §1.5.10 lookup order against user `impl`s and traits, §1.3.4 visibility, §1.5.27 library operators:
  left to the §3/Appendix H scans.

## Note `p1a-17`: GAPS §5 entries G4 and G5 are stale

- **Class**: SC (tracking document against the spec; not a code divergence)
- **Spec**: §1.4.5 row "a float type | an integer type | the value truncated toward zero, then clamped to the
  range of the target; NaN gives 0" + Resolution; §1.5.21 + Resolution. `GAPS.md:316-319` still says
  "§1 rule 1 says 'truncates or extends, as in Rust'", "G5 ... No rule" and "A negative amount panics in
  compiled code (a fault, F-B9)"; `evaluator/numbers.rs:489` still carries a "G5:" comment.
- **Evidence**: probes `[a1]` `[b1]` `[b2]` `[c3]` `[d3]` (values in the Coverage note): code and text agree.
- **Recommendation**: close G4 and G5 in GAPS.
