# Chapter 13, `packages`: notes for the tests

Touched from the old chapter 12. New and changed blocks were run with `/var/tmp/round4-check/piperine-r5` on 2026-12-25
and match. The steps of the `tuner` session that need the test's repository (`add --git`, `tree`, `update --locked`,
`update`, `check --locked --offline`, `check --offline`, `remove amps`, and the files they write) are **kept byte for
byte and were not re-run by the writer**: only the harness of `crates/piperine-cli/tests/book.rs` serves
`https://example.com/acme/amps.git`.

## Kept word for word

The three files and the manifest of `lowpass`, its run, the host box `project` (three tabs and output), the whole
`tuner` story (every listing and every paragraph from "Dependencies from the command line" to "Taking a dependency
out"), the manifest and lockfile listings of the ADC, the dependency-key table, the diagram, the lookup order.

## New and changed blocks

| Block | Command, where | Assert |
| --- | --- | --- |
| poles of `lowpass` | `piperine run op --analysis pz --input src --output vout`, project `lowpass` | one pole, `-6.283185e4` (2π × 10 kHz) |
| poles of `tuner` | the same command, project `tuner`, a step of the session `tuner` after its `piperine run` | `-1.288838e5` and `-3.063102e3`; the prose computes −128 884 and −3063 from τ₁τ₂s² + (τ₁ + 2τ₂)s + 1 = 0 |
| `diode_iv.tbl`, `measured.msl` | lone files in one directory (`<!-- cli-file: diode_iv.tbl -->` is a data file, not MSL: the reader of the tests must write it beside `measured.msl`) | `piperine check measured.msl` → `ok: measured (2 crates, 0 runs)` |
| op of `measured.msl` | `piperine run measured.msl --analysis op --print "i(v1)"` | `i(Bench.v1)  -5.500000e-3` |
| out of the table | `… --param v1.dc=0.9`, stderr, exit 1 | the `E0705` line as printed (instance, `x = 9e-1`, `[0e0, 8e-1]`, `measured.msl:6:39`) |
| `receiver` (three files) | `piperine check` in project `receiver` with `lowpass` beside it (`data-cli-session="receiver" data-cli-beside="lowpass"`), stderr, exit 1 | the `E0163` diagnostic with its help, `parse failed with 1 diagnostic(s)` |

## Claims without a block

- `receiver` repaired by the rename (`filters = { path = "../lowpass", package = "lowpass" }`, `use filters::filter::LowPass;`,
  `use lowpass::SECTIONS;`): `piperine check` → `ok: receiver (3 crates, 0 runs)`; `piperine tree` →
  `receiver v0.1.0` / `  filters: lowpass v0.1.0 (path ../lowpass)`.
- A local `fn lowpass() -> u8 { 2 }` beside `use lowpass::filter::LowPass;` → `ok: receiver (3 crates, 0 runs)`.
- `mod filters;` with no file → `E0161` "cannot find module `filters`: neither `…/src/filters.msl` nor
  `…/src/filters/mod.msl` exists"; both `parts.msl` and `parts/mod.msl` → `E0161` "module `parts` is ambiguous: both
  … exist". (The messages print absolute paths, so the chapter does not print them.)
- `[package]` with `authors` and `description` → `ok`.
- `include_str` as the default of a param, `module MeasuredDiode(…) { iv: [(f64, f64); 5] = parse_table(include_str("diode_iv.tbl")); }`
  with `table_model(v(a, k), iv, "1E")` → checks, and the op prints the same `-5.500000e-3`.
- `const ROM: [u8; 4] = parse_hex(include_str("boot.hex"));` with four lines `0a 1f ff 10` → `ok`.
- `[(f64, f64); 4]` on the five-row file → `E0614` "the text of `diode_iv.tbl` does not fit the type it is read at,
  row 5: the text has 5 rows, the type wants 4".

## The mistakes table, each row provoked on a copy of `lowpass`

| Row | Printed |
| --- | --- |
| private item | `E0161` "`Resistor` is private" |
| file name | `E0161` "cannot find module `filters`: neither … nor … exists" |
| behavior block elsewhere | `E0401` "`Resistor` is declared in another file: a module and its behavior blocks share one file (§3.4.3)" |
| two declarations | `E0162` "`Vdc` is defined more than once in this namespace" |
| `[dev-dependencies]` | `E0171` "unknown table or key `dev-dependencies` in the manifest", help "the manifest takes: package, dependencies, run" |
| `src/main.msl` only | `E0175` "the package `lowpass` has no crate root `…/src/lib.msl`" |
| `include_str(file)`, `file` a param (**row rewritten**; the old one, `include_str(pick())`, was not run) | `E0611` "the path of `include_str` admits at most `const`, and this expression is `param`: it reads `file` (Appendix B.2.1, row 6)" |
| a path from the wrong directory (**new row**) | `E0612` "the file `…/nope.tbl` cannot be read: No such file or directory (os error 2)" |

## "Try it" answers

1. `Vdc` moved to `src/sources.msl`, `pub mod sources;` and `use crate::sources::Vdc;` in the root:
   `ok: lowpass (2 crates, 1 runs)`, and the run prints the same two rows.
2. `measured.msl` with `"3E"`: `i(Bench.v1)  -8.821875e-4`.

## What changed against the old chapter

- **Goal:** three clauses; the contract ("a library used from a second project, with a locked dependency") is in it.
- **Deleted:** the Status box. The comparison "exactly like `name.rs` and `name/mod.rs`". The third statement of "a
  hardware module and all its behavior blocks must be in the same file" (it stays in the bullets of the first example
  and as the `E0401` row).
- **Lead sentences** for "A bigger project on disk", "Namespaces", "The manifest", "The lockfile", "No search paths…",
  "The standard library and the prelude", "When names collide": each opens with its question.
- **`include_str`:** the old listing (`IV`, `ROM`, `MeasuredDiode` with `"3E"`, none of it run) is **dropped** and
  replaced by `diode_iv.tbl` + `measured.msl`, which run. The sentence "It is allowed only in a `const` initializer"
  is replaced by the spec's rule (Part VI §20 rule 1: legal wherever an expression is; a path later than `const` is
  `E0611`).
- **Collision:** the two-line `util` sketch and its two fixes are replaced by the project `receiver`, with the
  diagnostic the program prints. The old sketches (`mod util; use util::cells::Cell;`, the `utilx` manifest line,
  `use crate::util::cells::Cell;`) are dropped.
- **References by id:** `welcome`, `analyses`, `errors`, `cli` (the `[run]` table), `core-std`, `exploring`.
- The host paragraph after the `project` box is split in two at a sentence (it was over 130 words).

## Findings about the program

1. **A table bound by `let` is refused by `table_model`.** In an `analog` block,
   `let iv: [(f64, f64); 5] = parse_table(include_str("diode_iv.tbl")); i(a, k) +> table_model(v(a, k), iv, "1E");`
   type-checks and then fails elaboration with `E0321` "the table of a `table_model` is not an expression over params
   and constants: it reads a name with no value yet". The `let` reads only a literal path, so its value is as constant
   as the `const` form. Either the stage of a `let` of a `const` expression should carry through, or the message
   should say that a `let` is the obstacle. The chapter uses the `const` and the param default, which both work.
2. **`table_model(x, parse_table(include_str("…")), "1E")` written inline cannot be typed** (`E0181`: neither `N` nor
   `Row` can be inferred). This follows from the signatures and is no defect, but the message's advice,
   "write it as `table_model::<..>`", is a hard thing to ask of a beginner; "give the table a name with a type" would
   serve.
3. **The cubic spline (`"3E"`) through five points of an exponential undershoots** (0.882 mA between 1 mA and 10 mA).
   That is what a spline does and is no defect; the spec asks that the end conditions be documented (§22.2.15 rule 8,
   G.64), and the reference chapter is the place.
4. `E0161` for a missing or double module file prints absolute paths of the machine, where every other diagnostic
   prints a path relative to the project. A listing of it cannot be pinned as text.
