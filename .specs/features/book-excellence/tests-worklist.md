# book-excellence: the work list of the tests

Made from the tree of `book-excellence/join` and `tests/book/inventory.tsv`: a block is **kept** when its text has the
fingerprint of an inventory row (`old -> new` when its id changes), **changed** when a new text is like the old one of a
row, **new** when no row has it, **dropped** when the row's text is nowhere. The pairing of changed blocks is by likeness:
check it against the chapter's notes. What a test must assert, the "Try it" answers and why a listing was dropped are in
`docs/book/chapters/<id>.notes.md`; this list does not repeat them. No test is written yet.

## Not in this list
- Part 4 (`mcu-*`, chapters 29 to 33) is not for the three writers: see the fourth list at the end.
- The numbers may still move with the simplification wave.

## How three writers share it without touching one file
- Each writer owns the chapters and the files of `tests/book/` listed under their name. No module is in two lists.
- **`tests/book/inventory.tsv` is edited by nobody in parallel.** Each writer writes their new and changed rows to
  `.specs/features/book-excellence/rows-<A|B|C>.tsv` (the seven columns of the inventory) and lists the ids to remove
  there as `remove<TAB><id>` lines; one integration step applies the three files.
- Before the three start, one commit: the empty modules that do not exist and their `mod` lines in `tests/book/main.rs`;
  then `PIPERINE_BOOK_MOVES=write cargo test -p piperine --test book moves` writes the ids of the blocks that only moved.
- Kept for the integration step alone: `main.rs`, `inventory.tsv`, `host.rs` (its `SCENARIOS` list and the generic host
  tests cross every chapter), `support/`, `rubric_allowances.tsv`, `crates/piperine-cli/tests/book.rs` (its test of every
  command listing holds new `data-cli-output` blocks without an edit).

Totals: 585 kept, 84 changed, 691 new, 85 dropped blocks; 90 claim rows moved chapter, 500 claim rows whose sentence is gone.

## Writer A

Chapters: `welcome`, `values`, `natures`, `types`, `digital`, `errors`, `spice-diode`, `bipolar`, `spice-jfet`, `spice-mos`, `types-depth`, `nets`, `cheatsheet`, `solver`, `pom`, `structure`, `abi`.

Modules: `abi.rs`, `cheat_sheet.rs`, `digital.rs`, `errors.rs`, `natures.rs`, `nets.rs` (new), `pom.rs`, `solver.rs`, `spice_bipolar.rs`, `spice_diode.rs`, `spice_gummel_poon.rs`, `spice_jfet.rs`, `spice_mos.rs`, `structure.rs`, `types.rs`, `types_depth.rs` (new), `values.rs`, `welcome.rs`.

### `welcome` -> `welcome.rs`

28 kept, 0 changed, 0 new, 0 dropped; claim rows: 6 gone, 0 moved in. Notes: `docs/book/chapters/welcome.notes.md`.

- Kept, same id: 28 rows, no edit.
- Claim rows gone: welcome~6e662db9, welcome~e7b611bc, welcome~556d80ab, welcome~f37e42d1

### `values` -> `values.rs`

10 kept, 0 changed, 7 new, 5 dropped; claim rows: 30 gone, 0 moved in. Notes: `docs/book/chapters/values.notes.md`.

- Kept, same id: 1 rows, no edit.
- Kept, new id (no test, verdict shown): values#3 -> values#2, values#5 -> values#4, values#8 -> values#12
- Kept, new id (held by the command-line test): values#4 -> values#3, values#6 -> values#5
- Kept, new id (held by `values.rs`): values#7 -> values#11
- Kept, new id (held by `host.rs`): values#9 -> values#13, values#10 -> values#14, values#11 -> values#15
- New: sh: values#6, values#9; text: values#7, values#10; msl: values#8, values#16; diag: values#17
- Dropped, row to remove (no test, verdict shown): values#2, values#15, values#19
- Dropped, row to remove (held by `values.rs`): values#12
- Dropped, row to remove (no test, verdict fragment): values#13
- Claim rows gone: values~a0e60609, values~2bf57b76, values~4938c15f, values~a84ec54b, values~d0e86096, values~8ad56d03, values~6ecca079, values~2648fe25, values~4171063a, values~9edb5fd7, values~896984e6, values~8bf2170e, values~35ba1385, values~23c03fc8, values~2bbc575e, values~c30bad4d, values~14a2d197, values~34ab1b88, values~13ffaea6

### `natures` -> `natures.rs`

7 kept, 1 changed, 16 new, 1 dropped; claim rows: 17 gone, 0 moved in. Notes: `docs/book/chapters/natures.notes.md`.

- Kept, new id (held by `natures.rs`): natures#8 -> natures#14 (moved by the section "A function may take a node")
- Kept, new id (held by `natures.rs`): natures#1 -> natures#7, natures#2 -> natures#24, natures#3 -> natures#21, natures#7 -> natures#1
- Kept, new id (no test, verdict shown): natures#5 -> natures#22
- Kept, new id (held by the command-line test): natures#6 -> natures#23
- Changed (old row no test, verdict shown): cli#13 -> natures#3
- New: msl: natures#2, natures#8, natures#9, natures#12, natures#15, natures#19; text: natures#4, natures#6, natures#11, natures#17; sh: natures#5, natures#10, natures#16; diag: natures#13, natures#18, natures#20
- Dropped, row to remove (no test, verdict shown): natures#4
- Claim rows gone: natures~b91f6505, natures~cd4205d5, natures~c82d9d81, natures~5c7f5269, natures~5e977c14, natures~a5975eb5, natures~9201f85e, natures~8c0221b3, natures~91c3bffe, natures~262000c3, natures~058686a3, natures~bed9fa40

### `types` -> `types.rs`

6 kept, 0 changed, 9 new, 11 dropped; claim rows: 8 gone, 4 moved in. Notes: `docs/book/chapters/types.notes.md`.

- Kept, new id (held by `values.rs`): values#14 -> types#1, values#18 -> types#13
- Kept, new id (no test, verdict shown): values#16 -> types#2, values#20 -> types#14
- Kept, new id (held by the command-line test): values#17 -> types#3, values#21 -> types#15
- New: sh: types#4, types#7, types#11; diag: types#5, types#9; msl: types#6, types#10; text: types#8, types#12
- Dropped, row to remove (held by `types.rs`): types#1, types#6, types#7, types#8, types#12, types#13, types#16, types#17
- Dropped, row to remove (held by the command-line test): types#3, types#10, types#15
- Claim rows gone: types~b5963568, types~d5d7690f, types~4b156a2d, types~a1ff299b, types~10cb5d87, types~1c8de7ec, types~e23ea6a6, types~5628120b
- Claim rows to move here: values~a546713b, values~4f830aa0, values~37a548f2, values~37a548f2

### `digital` -> `digital.rs`

11 kept, 9 changed, 41 new, 10 dropped; claim rows: 31 gone, 7 moved in. Notes: `docs/book/chapters/digital.notes.md`.

- Kept, new id (held by `values.rs`): values#22 -> digital#50
- Kept, new id (held by `natures.rs`): natures#9 -> digital#55
- Kept, new id (no test, verdict shown): digital#9 -> digital#27, digital#12 -> digital#30, digital#15 -> digital#43, digital#16 -> digital#45
- Kept, new id (held by the command-line test): digital#10 -> digital#28, digital#13 -> digital#31, digital#17 -> digital#46
- Kept, new id (held by `host.rs`): digital#18 -> digital#47, digital#20 -> digital#49
- Changed (old row no test, verdict shown): values#23 -> digital#51, digital#4 -> digital#9
- Changed (old row held by the command-line test): values#24 -> digital#52
- Changed (old row held by `digital.rs`): digital#6 -> digital#21, digital#7 -> digital#24, digital#11 -> digital#29, digital#14 -> digital#35, digital#27 -> digital#14
- Changed (old row held by `host.rs`): digital#19 -> digital#48
- New: msl: digital#1, digital#5, digital#6, digital#11, digital#17, digital#32, digital#36, digital#53, digital#56, digital#59; sh: digital#2, digital#7, digital#12, digital#15, digital#18, digital#22, digital#25, digital#33, digital#37, digital#39, digital#57, digital#60; text: digital#3, digital#4, digital#8, digital#10, digital#13, digital#16, digital#19, digital#23, digital#26, digital#34, digital#38, digital#40, digital#41, digital#44, digital#58, digital#61; diag: digital#20, digital#54; toml: digital#42
- Dropped, row to remove (held by `digital.rs`): digital#1, digital#3, digital#5, digital#21, digital#23, digital#24, digital#25, digital#26
- Dropped, row to remove (no test, verdict shown): digital#2, digital#8
- Claim rows gone: digital~ce04e7a4, digital~c92f9704, digital~107c5906, digital~7b9de27c, digital~a0ca3f9d, digital~4830dc9c, digital~6406776a, digital~9d7f8cfe, digital~7f3906df, digital~0727161d, digital~11d9312b, digital~1a88b553, digital~f719cb83, digital~4b2beb4c, digital~62def8e9, digital~7043b74c, digital~5b9db6d2, digital~3342854e, digital~0566fbc2
- Claim rows to move here: values~c57e558e, values~a662dfff, values~18ae081b, natures~52790298, values~c57e558e, values~a662dfff, values~18ae081b

### `errors` -> `errors.rs`

6 kept, 3 changed, 24 new, 3 dropped; claim rows: 14 gone, 0 moved in. Notes: `docs/book/chapters/errors.notes.md`.

- Kept, new id (held by `errors.rs`): errors#5 -> errors#19
- Kept, new id (no test, verdict shown): errors#6 -> errors#20
- Kept, new id (held by the command-line test): errors#7 -> errors#21
- Kept, new id (held by `host.rs`): errors#8 -> errors#22, errors#9 -> errors#23, errors#10 -> errors#24
- Changed (old row no test, verdict shown): types#14 -> errors#26, cli#46 -> errors#17
- Changed (old row held by `values.rs`): values#25 -> errors#4
- New: msl: errors#1, errors#7, errors#10, errors#25, errors#28, errors#31; sh: errors#2, errors#5, errors#8, errors#11, errors#13, errors#15, errors#29, errors#32; text: errors#3, errors#6, errors#9, errors#12, errors#14, errors#16, errors#18, errors#27, errors#30, errors#33
- Dropped, row to remove (held by `errors.rs`): errors#1, errors#2, errors#3
- Claim rows gone: errors~ed0997b0, errors~1f3eeee4, errors~d6787e9a, errors~a1afa480, errors~2db98d22, errors~3a745a24, errors~aa280b8e, errors~4263fe89, errors~e692f0c1, errors~64ee8a1d, errors~cc8e3f8d, errors~385c354c

### `spice-diode` -> `spice_diode.rs`

15 kept, 1 changed, 9 new, 0 dropped; claim rows: 5 gone, 0 moved in. Notes: `docs/book/chapters/spice-diode.notes.md`.

- Kept, same id: 12 rows, no edit.
- Kept, new id (held by `spice_diode.rs`): spice-diode#13 -> spice-diode#20
- Kept, new id (no test, verdict shown): spice-diode#14 -> spice-diode#21, spice-diode#15 -> spice-diode#22
- Changed (old row no test, verdict shown): cli#58 -> spice-diode#24
- New: sh: spice-diode#13, spice-diode#18; python: spice-diode#14; rust: spice-diode#15; text: spice-diode#16, spice-diode#19, spice-diode#25; msl: spice-diode#17, spice-diode#23
- Claim rows gone: spice-diode~92bc777c, spice-diode~74ef33eb, spice-diode~e159c583, spice-diode~3becd037, spice-diode~91d36eed

### `bipolar` -> `spice_bipolar.rs`, `spice_gummel_poon.rs`

11 kept, 11 changed, 24 new, 3 dropped; claim rows: 48 gone, 0 moved in. Notes: `docs/book/chapters/bipolar.notes.md`.

- Kept, new id (held by `spice_gummel_poon.rs`): bipolar#1 -> bipolar#2, bipolar#4 -> bipolar#7, bipolar#7 -> bipolar#17
- Kept, new id (no test, verdict shown): bipolar#2 -> bipolar#3, bipolar#3 -> bipolar#4, bipolar#5 -> bipolar#8, bipolar#6 -> bipolar#9, bipolar#8 -> bipolar#18, bipolar#19 -> bipolar#34, bipolar#21 -> bipolar#36, bipolar#25 -> bipolar#43
- Changed (old row no test, verdict shown): bipolar#9 -> bipolar#19, bipolar#11 -> bipolar#26, bipolar#15 -> bipolar#29, bipolar#17 -> bipolar#32, bipolar#23 -> bipolar#39, bipolar#27 -> bipolar#45
- Changed (old row held by `spice_bipolar.rs`): bipolar#10 -> bipolar#25, bipolar#12 -> bipolar#28, bipolar#20 -> bipolar#35, bipolar#22 -> bipolar#38, bipolar#26 -> bipolar#44
- New: text: bipolar#1, bipolar#6, bipolar#12, bipolar#13, bipolar#14, bipolar#16, bipolar#20, bipolar#22, bipolar#24, bipolar#27, bipolar#30, bipolar#31, bipolar#33, bipolar#37, bipolar#42, bipolar#46; sh: bipolar#5, bipolar#11, bipolar#15, bipolar#21, bipolar#23; msl: bipolar#10; python: bipolar#40; rust: bipolar#41
- Dropped, row to remove (no test, verdict shown): bipolar#13
- Dropped, row to remove (held by `spice_bipolar.rs`): bipolar#14, bipolar#16
- Claim rows gone: bipolar~0264dd30, bipolar~33697eff, bipolar~c0ce05c6, bipolar~87f8ee4e, bipolar~a7337d34, bipolar~96b65146, bipolar~e5c280c5, bipolar~30ef0e05, bipolar~0adde632, bipolar~b6494d7f, bipolar~e95d9413, bipolar~b80822e4, bipolar~6a779214, bipolar~258710ca, bipolar~bb51ea4f, bipolar~85dc5e80, bipolar~2fbe8f11, bipolar~c776aaf0, bipolar~b5dd719b, bipolar~810cd079, bipolar~e76f23e1, bipolar~13a594dd, bipolar~b3240d03, bipolar~bd097521, bipolar~a83e2669, bipolar~67397b7a, bipolar~c07ca636, bipolar~762752a7, bipolar~13dedb0e, bipolar~64acdbc1, bipolar~637e5da7, bipolar~25409b4d, bipolar~020d9ca4, bipolar~4bba2124, bipolar~c63769df, bipolar~33000bbf, bipolar~fef8c7d6, bipolar~8a20e25b, bipolar~6b2dd566, bipolar~afb5ca5a, bipolar~ad89744e, bipolar~9f7d165a, bipolar~3a942137, bipolar~96e50985, bipolar~d0280b5c, bipolar~9ec04f6c, bipolar~485f5e59, bipolar~e5361cce

### `spice-jfet` -> `spice_jfet.rs`

9 kept, 0 changed, 15 new, 0 dropped; claim rows: 2 gone, 0 moved in. Notes: `docs/book/chapters/spice-jfet.notes.md`.

- Kept, new id (held by `spice_jfet.rs`): spice-jfet#1 -> spice-jfet#2, spice-jfet#4 -> spice-jfet#5, spice-jfet#7 -> spice-jfet#22
- Kept, new id (no test, verdict shown): spice-jfet#2 -> spice-jfet#3, spice-jfet#3 -> spice-jfet#4, spice-jfet#5 -> spice-jfet#6, spice-jfet#6 -> spice-jfet#7, spice-jfet#8 -> spice-jfet#23, spice-jfet#9 -> spice-jfet#24
- New: text: spice-jfet#1, spice-jfet#9, spice-jfet#12, spice-jfet#13, spice-jfet#16, spice-jfet#17, spice-jfet#20, spice-jfet#21; sh: spice-jfet#8, spice-jfet#15, spice-jfet#19; python: spice-jfet#10; rust: spice-jfet#11; msl: spice-jfet#14, spice-jfet#18
- Claim rows gone: spice-jfet~9e29a58a, spice-jfet~8b5ab6db

### `spice-mos` -> `spice_mos.rs`

25 kept, 1 changed, 12 new, 0 dropped; claim rows: 1 gone, 0 moved in. Notes: `docs/book/chapters/spice-mos.notes.md`.

- Kept, new id (held by `spice_mos.rs`): spice-mos#1 -> spice-mos#2, spice-mos#4 -> spice-mos#5, spice-mos#7 -> spice-mos#8, spice-mos#10 -> spice-mos#12, spice-mos#17 -> spice-mos#19, spice-mos#21 -> spice-mos#31, spice-mos#24 -> spice-mos#34
- Kept, new id (no test, verdict shown): spice-mos#2 -> spice-mos#3, spice-mos#3 -> spice-mos#4, spice-mos#5 -> spice-mos#6, spice-mos#6 -> spice-mos#7, spice-mos#8 -> spice-mos#9, spice-mos#9 -> spice-mos#10, spice-mos#11 -> spice-mos#13, spice-mos#12 -> spice-mos#14, spice-mos#13 -> spice-mos#15, spice-mos#14 -> spice-mos#16, spice-mos#15 -> spice-mos#17, spice-mos#16 -> spice-mos#18, spice-mos#18 -> spice-mos#20, spice-mos#19 -> spice-mos#21, spice-mos#20 -> spice-mos#22, spice-mos#22 -> spice-mos#32, spice-mos#23 -> spice-mos#33, spice-mos#25 -> spice-mos#35
- Changed (old row no test, verdict shown): spice-mos#26 -> spice-mos#36
- New: text: spice-mos#1, spice-mos#11, spice-mos#24, spice-mos#27, spice-mos#30, spice-mos#38; sh: spice-mos#23, spice-mos#29, spice-mos#37; python: spice-mos#25; rust: spice-mos#26; msl: spice-mos#28
- Claim rows gone: spice-mos~2046ca61

### `types-depth` -> `types_depth.rs`

4 kept, 0 changed, 10 new, 0 dropped; claim rows: 0 gone, 2 moved in. Notes: `docs/book/chapters/types-depth.notes.md`.

- Kept, new id (held by `types.rs`): types#4 -> types-depth#10, types#11 -> types-depth#12
- Kept, new id (no test, verdict fragment): types#5 -> types-depth#11
- Kept, new id (no test, verdict shown): cli#5 -> types-depth#13
- New: msl: types-depth#1, types-depth#3; toml: types-depth#2; sh: types-depth#4, types-depth#6, types-depth#8; text: types-depth#5, types-depth#7, types-depth#9; diag: types-depth#14
- Claim rows to move here: types~61763362, types~e26b60ff

### `nets` -> `nets.rs`

0 kept, 2 changed, 9 new, 0 dropped; claim rows: 0 gone, 0 moved in. Notes: `docs/book/chapters/nets.notes.md`.

- Changed (old row no test, verdict shown): generics#7 -> nets#2
- Changed (old row held by `digital.rs`): digital#22 -> nets#1
- New: text: nets#3, nets#7, nets#10; diag: nets#4, nets#11; msl: nets#5, nets#8; sh: nets#6, nets#9

### `cheatsheet` -> `cheat_sheet.rs`

14 kept, 1 changed, 0 new, 0 dropped; claim rows: 1 gone, 37 moved in. Notes: `docs/book/chapters/cheatsheet.notes.md`.

- Kept, same id: 14 rows, no edit.
- Changed (old row no test, verdict shown): cheatsheet#15 -> cheatsheet#15
- Claim rows gone: cheatsheet~0c4c4497
- Claim rows to move here: welcome~80317c1d, types~39acbe1d, types~39acbd1d, types~39acbf1d, types~399f441d, generics~399f441d, generics~8031801d, generics~80317e1d, values~80317c1d, values~399bbd1d, modules~80317e1d, analog~5c44ee1d, analog~39ba351d, errors~80317c1d, errors~39a5cf1d, errors~39a5ce1d, errors~39acbe1d, errors~42ae751d, errors~42ae761d, errors~4bcf1b1d, errors~4bcf1a1d, errors~4bd60d1d, errors~39a2cc1d, errors~39a2c81d, errors~4bc81c1d, errors~4bcf191d, errors~4bd9101d, errors~54ec4a1d, errors~64ee8d1d, errors~5c44f01d, errors~5c44ed1d, errors~5c44ec1d, errors~5c44ee1d, errors~5c44e91d, errors~39ba351d, analog~39ba351d, errors~39ba351d

### `solver` -> `solver.rs`

17 kept, 4 changed, 3 new, 1 dropped; claim rows: 22 gone, 0 moved in. Notes: `docs/book/chapters/solver.notes.md`.

- Kept, new id (no test, verdict shown): solver#2 -> solver#4, solver#4 -> solver#6, solver#6 -> solver#8, solver#8 -> solver#10, solver#10 -> solver#12, solver#12 -> solver#14, solver#14 -> solver#16, solver#19 -> solver#22, solver#20 -> solver#23
- Kept, new id (held by the command-line test): solver#3 -> solver#5, solver#5 -> solver#7, solver#7 -> solver#9, solver#9 -> solver#11, solver#11 -> solver#13, solver#13 -> solver#15, solver#15 -> solver#17, solver#21 -> solver#24
- Changed (old row no test, verdict shown): cli#54 -> solver#20, solver#17 -> solver#18
- Changed (old row held by `solver.rs`): solver#1 -> solver#3
- Changed (old row held by the command-line test): solver#18 -> solver#19
- New: sh: solver#1; text: solver#2, solver#21
- Dropped, row to remove (held by `solver.rs`): solver#16
- Claim rows gone: solver~611c58a3, solver~fe59ce49, solver~83cb975b, solver~73d81a62, solver~81105bea, solver~53123473, solver~ce518374, solver~4d1bc10b, solver~c2aa698e, solver~dbaf149d, solver~7c9343cf, solver~452e0c7b, solver~95b86a7c, solver~6826722d, solver~e5a88955, solver~bfc62286, solver~e8f12a9b, solver~08030107, solver~95d8c226, solver~921f6266, solver~def1ed2e

### `pom` -> `pom.rs`

3 kept, 0 changed, 4 new, 0 dropped; claim rows: 1 gone, 0 moved in. Notes: `docs/book/chapters/pom.notes.md`.

- Kept, same id: 2 rows, no edit.
- Kept, new id (no test, verdict shown): pom#3 -> pom#7
- New: msl: pom#3; sh: pom#4; text: pom#5; rust: pom#6
- Claim rows gone: pom~d65bb809

### `structure` -> `structure.rs`

0 kept, 0 changed, 0 new, 0 dropped; claim rows: 3 gone, 0 moved in. No notes file.

- Claim rows gone: structure~8857f878, structure~69c2ac4e, structure~ac48f55c

### `abi` -> `abi.rs`

8 kept, 0 changed, 11 new, 4 dropped; claim rows: 15 gone, 0 moved in. Notes: `docs/book/chapters/abi.notes.md`.

- Kept, same id: 4 rows, no edit.
- Kept, new id (held by `abi.rs`): abi#5 -> abi#12
- Kept, new id (held by `abi_structures.rs`): abi#7 -> abi#15, abi#11 -> abi#16
- Kept, new id (held by `abi_reference.rs`): abi#12 -> abi#17
- New: msl: abi#5, abi#8; sh: abi#6, abi#9, abi#13, abi#18; text: abi#7, abi#10, abi#11, abi#14, abi#19
- Dropped, row to remove (held by `abi_structures.rs`): abi#6, abi#8, abi#9, abi#10
- Claim rows gone: abi~f4c47309, abi~a5680dbb, abi~1fcfffb5, abi~b9bb04be, abi~76fec9c3, abi~e25039a7, abi~63bad3a6, abi~6fea3994, abi~d89a0261, abi~0e38c94c, abi~389343fe, abi~531e4327, abi~1a2e91e3, abi~7d8ba977, abi~5d4f9a29

## Writer B

Chapters: `mixed`, `packages`, `exploring`, `slopes`, `sizing`, `tolerances`, `converter`, `spice`, `spice-passive`, `spice-sources`, `spice-bsim`, `compiler`, `coming-from`.

Modules: `coming_from.rs` (new), `compiler.rs`, `mixed_design.rs`, `packages.rs`, `sizing.rs`, `spice_bsim.rs`, `spice_bsim_family.rs`, `spice_library.rs`, `spice_passive.rs`, `spice_sources.rs`.

### `mixed` -> `mixed_design.rs`

11 kept, 2 changed, 30 new, 5 dropped; claim rows: 32 gone, 0 moved in. Notes: `docs/book/chapters/mixed.notes.md`.

- Kept, new id (held by `mixed_design.rs`): mixed#1 -> mixed#4, mixed#2 -> mixed#5, mixed#11 -> mixed#16, mixed#14 -> mixed#26
- Kept, new id (no test, verdict shown): mixed#4 -> mixed#6, mixed#6 -> mixed#8, mixed#15 -> mixed#24
- Kept, new id (held by the command-line test): mixed#5 -> mixed#7
- Kept, new id (held by `host.rs`): mixed#7 -> mixed#9, mixed#8 -> mixed#10, mixed#9 -> mixed#11
- Changed (old row held by `mixed_design.rs`): mixed#18 -> mixed#34
- Changed (old row held by `sizing.rs`): converter#1 -> mixed#17
- New: msl: mixed#1, mixed#12, mixed#18, mixed#21, mixed#29, mixed#35; sh: mixed#2, mixed#13, mixed#19, mixed#22, mixed#27, mixed#30, mixed#32, mixed#36, mixed#38, mixed#40, mixed#42; text: mixed#3, mixed#14, mixed#20, mixed#23, mixed#25, mixed#28, mixed#31, mixed#33, mixed#37, mixed#39, mixed#41, mixed#43; json: mixed#15
- Dropped, row to remove (no test, verdict shown): mixed#3, mixed#13
- Dropped, row to remove (held by `mixed_design.rs`): mixed#10, mixed#19
- Dropped, row to remove (held by the command-line test): mixed#17
- Claim rows gone: mixed~ba1dc599, mixed~26ab40fd, mixed~827e671b, mixed~b62fd2ca, mixed~a450dbb4, mixed~67cd15b4, mixed~c38f7ab4, mixed~8ab17f2d, mixed~117bf721, mixed~6430a6c6, mixed~90621efb, mixed~41a87153, mixed~b52d3509, mixed~306eca43, mixed~758eca03, mixed~3bce4014, mixed~9d07c4b9, mixed~ac0aefe3, mixed~e5a35079, mixed~a879bf2a, mixed~9d92e73f, mixed~eab5e274

### `packages` -> `packages.rs`

42 kept, 4 changed, 13 new, 1 dropped; claim rows: 3 gone, 0 moved in. Notes: `docs/book/chapters/packages.notes.md`.

- Kept, same id: 7 rows, no edit.
- Kept, new id (no test, verdict shown): packages#8 -> packages#10, packages#12 -> packages#14, packages#14 -> packages#16, packages#15 -> packages#17, packages#16 -> packages#18, packages#18 -> packages#20, packages#21 -> packages#23, packages#23 -> packages#27, packages#25 -> packages#29, packages#28 -> packages#32, packages#31 -> packages#35, packages#33 -> packages#37, packages#35 -> packages#39, packages#37 -> packages#41, packages#39 -> packages#43, errors#4 -> packages#55
- Kept, new id (held by `host.rs`): packages#9 -> packages#11, packages#10 -> packages#12, packages#11 -> packages#13
- Kept, new id (held by `packages.rs`): packages#13 -> packages#15, packages#17 -> packages#19, packages#24 -> packages#28, packages#30 -> packages#34
- Kept, new id (held by the command-line test): packages#19 -> packages#21, packages#20 -> packages#22, packages#22 -> packages#24, packages#26 -> packages#30, packages#27 -> packages#31, packages#29 -> packages#33, packages#32 -> packages#36, packages#34 -> packages#38, packages#36 -> packages#40, packages#38 -> packages#42, packages#40 -> packages#44, packages#41 -> packages#45
- Changed (old row held by `packages.rs`): packages#43 -> packages#54
- Changed (old row no test, verdict shown): packages#44 -> packages#57, cli#44 -> packages#8
- Changed (old row no test, verdict fragment): packages#45 -> packages#59
- New: text: packages#9, packages#26, packages#46, packages#49, packages#51, packages#56; sh: packages#25, packages#48, packages#50; msl: packages#47, packages#53, packages#58; toml: packages#52
- Dropped, row to remove (held by `packages.rs`): packages#42
- Claim rows gone: packages~5018120b, packages~62e1271f, packages~31625632

### `exploring` -> `sizing.rs`

19 kept, 3 changed, 9 new, 0 dropped; claim rows: 4 gone, 1 moved in. Notes: `docs/book/chapters/exploring.notes.md`.

- Kept, new id (held by `host.rs`): simulation#9 -> exploring#1, simulation#10 -> exploring#2, simulation#14 -> exploring#6, simulation#15 -> exploring#7, simulation#16 -> exploring#8
- Kept, new id (no test, verdict shown): simulation#11 -> exploring#3, simulation#12 -> exploring#4, exploring#4 -> exploring#12, exploring#5 -> exploring#13, exploring#9 -> exploring#22, exploring#11 -> exploring#29, exploring#12 -> exploring#30
- Kept, new id (held by the command-line test): simulation#13 -> exploring#5, exploring#6 -> exploring#14, exploring#10 -> exploring#23, exploring#13 -> exploring#31
- Kept, new id (held by `sizing.rs`): exploring#1 -> exploring#9, exploring#2 -> exploring#10, exploring#3 -> exploring#11
- Changed (old row no test, verdict shown): exploring#7 -> exploring#15, exploring#8 -> exploring#17, exploring#14 -> exploring#24
- New: text: exploring#16, exploring#18, exploring#21, exploring#25, exploring#28; python: exploring#19, exploring#26; rust: exploring#20, exploring#27
- Claim rows gone: exploring~2fbf59b5, exploring~f0d352f0, exploring~80803cd6, exploring~bb22b95d
- Claim rows to move here: simulation~c90e5e1b

### `slopes` -> `sizing.rs`

12 kept, 1 changed, 11 new, 0 dropped; claim rows: 6 gone, 0 moved in. Notes: `docs/book/chapters/slopes.notes.md`.

- Kept, same id: 1 rows, no edit.
- Kept, new id (no test, verdict shown): slopes#3 -> slopes#5, slopes#7 -> slopes#12, slopes#8 -> slopes#13, slopes#10 -> slopes#15, slopes#12 -> slopes#17
- Kept, new id (held by the command-line test): slopes#4 -> slopes#6, slopes#9 -> slopes#14, slopes#11 -> slopes#16, slopes#13 -> slopes#18
- Kept, new id (held by `host.rs`): slopes#5 -> slopes#10, slopes#6 -> slopes#11
- Changed (old row no test, verdict shown): slopes#2 -> slopes#23
- New: text: slopes#2, slopes#4, slopes#9, slopes#22, slopes#24; sh: slopes#3, slopes#21; python: slopes#7; rust: slopes#8; msl: slopes#19; toml: slopes#20
- Claim rows gone: slopes~7609fc64, slopes~196ee337, slopes~a10c6501, slopes~242a7677, slopes~80a6500d, slopes~a0b28344

### `sizing` -> `sizing.rs`

43 kept, 2 changed, 8 new, 0 dropped; claim rows: 4 gone, 5 moved in. Notes: `docs/book/chapters/sizing.notes.md`.

- Kept, new id (held by `host.rs`): simulation#24 -> sizing#1, simulation#28 -> sizing#5, simulation#29 -> sizing#6, simulation#30 -> sizing#7, sizing#5 -> sizing#12, sizing#9 -> sizing#16, sizing#30 -> sizing#41, sizing#31 -> sizing#42, sizing#32 -> sizing#43
- Kept, new id (no test, verdict shown): simulation#25 -> sizing#2, simulation#26 -> sizing#3, sizing#2 -> sizing#9, sizing#3 -> sizing#10, sizing#7 -> sizing#14, sizing#10 -> sizing#17, sizing#11 -> sizing#18, sizing#13 -> sizing#22, sizing#14 -> sizing#23, sizing#16 -> sizing#28, sizing#17 -> sizing#29, sizing#19 -> sizing#31, sizing#21 -> sizing#33, sizing#22 -> sizing#34, sizing#24 -> sizing#36, sizing#25 -> sizing#37, sizing#27 -> sizing#39, sizing#33 -> sizing#48, sizing#34 -> sizing#49, sizing#36 -> sizing#51, sizing#37 -> sizing#52
- Kept, new id (held by the command-line test): simulation#27 -> sizing#4, sizing#4 -> sizing#11, sizing#8 -> sizing#15, sizing#12 -> sizing#19, sizing#15 -> sizing#24, sizing#18 -> sizing#30, sizing#20 -> sizing#32, sizing#23 -> sizing#35, sizing#26 -> sizing#38, sizing#28 -> sizing#40, sizing#35 -> sizing#50, sizing#38 -> sizing#53
- Kept, new id (no test, verdict fragment): sizing#1 -> sizing#8
- Changed (old row held by `host.rs`): sizing#6 -> sizing#13
- Changed (old row no test, verdict shown): sizing#29 -> sizing#44
- New: sh: sizing#20, sizing#26, sizing#46; text: sizing#21, sizing#27, sizing#45, sizing#47; toml: sizing#25
- Claim rows gone: sizing~70a5730f, sizing~07182cac, sizing~010248c8, sizing~53b6c6a3
- Claim rows to move here: simulation~358165c7, simulation~706651f0, simulation~ff2fb7ce, simulation~1cf5a0d5, simulation~e3b7cc18

### `tolerances` -> `sizing.rs`

22 kept, 1 changed, 10 new, 0 dropped; claim rows: 25 gone, 2 moved in. Notes: `docs/book/chapters/tolerances.notes.md`.

- Kept, new id (held by `host.rs`): simulation#17 -> tolerances#1, simulation#21 -> tolerances#5, simulation#22 -> tolerances#6, simulation#23 -> tolerances#7
- Kept, new id (no test, verdict shown): simulation#18 -> tolerances#2, simulation#19 -> tolerances#3, tolerances#1 -> tolerances#8, tolerances#2 -> tolerances#11, tolerances#4 -> tolerances#13, tolerances#6 -> tolerances#15, tolerances#7 -> tolerances#16, tolerances#9 -> tolerances#18, tolerances#10 -> tolerances#19, tolerances#12 -> tolerances#21, tolerances#14 -> tolerances#29
- Kept, new id (held by the command-line test): simulation#20 -> tolerances#4, tolerances#3 -> tolerances#12, tolerances#5 -> tolerances#14, tolerances#8 -> tolerances#17, tolerances#11 -> tolerances#20, tolerances#13 -> tolerances#22, tolerances#15 -> tolerances#30
- Changed (old row no test, verdict shown): tolerances#16 -> tolerances#9
- New: text: tolerances#10, tolerances#25, tolerances#28, tolerances#33; python: tolerances#23, tolerances#26, tolerances#31; rust: tolerances#24, tolerances#27, tolerances#32
- Claim rows gone: tolerances~01544185, tolerances~e5c9e368, tolerances~e4da883d, tolerances~3d0156e1, tolerances~ecaa413d, tolerances~efe5c1e1, tolerances~46844fe1, tolerances~ca049d3d, tolerances~c640669d, tolerances~d777e6c7, tolerances~cb8765cd, tolerances~a9e299d0, tolerances~4e487d18, tolerances~c167c034, tolerances~831aa576, tolerances~3eb4e5d9, tolerances~31e76e92, tolerances~20715fc9, tolerances~b4e4bcb6, tolerances~6342c915, tolerances~13587099, tolerances~7022d1f2, tolerances~2347f93e, tolerances~913ade5c, tolerances~84a4d371
- Claim rows to move here: simulation~0aa2a0b3, simulation~5495a5fc

### `converter` -> `sizing.rs`

31 kept, 3 changed, 3 new, 0 dropped; claim rows: 6 gone, 0 moved in. Notes: `docs/book/chapters/converter.notes.md`.

- Kept, same id: 29 rows, no edit.
- Kept, new id (no test, verdict shown): converter#33 -> converter#36
- Kept, new id (held by the command-line test): converter#34 -> converter#37
- Changed (old row held by `mixed_design.rs`): mixed#12 -> converter#1
- Changed (old row held by `sizing.rs`): converter#2 -> converter#2
- Changed (old row held by the command-line test): converter#26 -> converter#26
- New: python: converter#33; rust: converter#34; text: converter#35
- Claim rows gone: converter~a1ebfea6, converter~bf7f934d, converter~3af3df7d, converter~4daf2809, converter~59af4870, converter~03722da1

### `spice` -> `spice_library.rs`

17 kept, 1 changed, 12 new, 0 dropped; claim rows: 1 gone, 0 moved in. Notes: `docs/book/chapters/spice.notes.md`.

- Kept, same id: 17 rows, no edit.
- Changed (old row held by the command-line test): cli#10 -> spice#24
- New: sh: spice#18, spice#23, spice#28; python: spice#19; rust: spice#20; text: spice#21, spice#25, spice#26, spice#29, spice#30; msl: spice#22, spice#27
- Claim rows gone: spice~7aab1e05

### `spice-passive` -> `spice_passive.rs`

15 kept, 0 changed, 15 new, 0 dropped; claim rows: 1 gone, 0 moved in. Notes: `docs/book/chapters/spice-passive.notes.md`.

- Kept, same id: 6 rows, no edit.
- Kept, new id (held by `spice_passive.rs`): spice-passive#7 -> spice-passive#15, spice-passive#10 -> spice-passive#18, spice-passive#13 -> spice-passive#24
- Kept, new id (no test, verdict shown): spice-passive#8 -> spice-passive#16, spice-passive#9 -> spice-passive#17, spice-passive#11 -> spice-passive#19, spice-passive#12 -> spice-passive#20, spice-passive#14 -> spice-passive#25, spice-passive#15 -> spice-passive#26
- New: sh: spice-passive#7, spice-passive#12, spice-passive#22, spice-passive#28; python: spice-passive#8; rust: spice-passive#9; text: spice-passive#10, spice-passive#13, spice-passive#14, spice-passive#23, spice-passive#29, spice-passive#30; msl: spice-passive#11, spice-passive#21, spice-passive#27
- Claim rows gone: spice-passive~a968161f

### `spice-sources` -> `spice_sources.rs`

14 kept, 1 changed, 12 new, 0 dropped; claim rows: 0 gone, 0 moved in. Notes: `docs/book/chapters/spice-sources.notes.md`.

- Kept, same id: 3 rows, no edit.
- Kept, new id (held by `spice_sources.rs`): spice-sources#4 -> spice-sources#6, spice-sources#7 -> spice-sources#15, spice-sources#10 -> spice-sources#18
- Kept, new id (no test, verdict shown): spice-sources#5 -> spice-sources#7, spice-sources#6 -> spice-sources#8, spice-sources#8 -> spice-sources#16, spice-sources#9 -> spice-sources#17, spice-sources#11 -> spice-sources#19, spice-sources#12 -> spice-sources#20, spice-sources#14 -> spice-sources#26, spice-sources#15 -> spice-sources#27
- Changed (old row held by `spice_sources.rs`): spice-sources#13 -> spice-sources#25
- New: sh: spice-sources#4, spice-sources#10, spice-sources#13, spice-sources#21; text: spice-sources#5, spice-sources#11, spice-sources#14, spice-sources#24; msl: spice-sources#9, spice-sources#12; python: spice-sources#22; rust: spice-sources#23

### `spice-bsim` -> `spice_bsim.rs`, `spice_bsim_family.rs`

27 kept, 4 changed, 42 new, 0 dropped; claim rows: 21 gone, 0 moved in. Notes: `docs/book/chapters/spice-bsim.notes.md`.

- Kept, new id (held by `spice_bsim.rs`): spice-bsim#1 -> spice-bsim#2, spice-bsim#4 -> spice-bsim#6, spice-bsim#6 -> spice-bsim#9, spice-bsim#7 -> spice-bsim#12, spice-bsim#8 -> spice-bsim#15, spice-bsim#10 -> spice-bsim#34, spice-bsim#11 -> spice-bsim#37, spice-bsim#12 -> spice-bsim#40, spice-bsim#14 -> spice-bsim#43
- Kept, new id (no test, verdict shown): spice-bsim#2 -> spice-bsim#3, spice-bsim#5 -> spice-bsim#7, spice-bsim#16 -> spice-bsim#58, spice-bsim#18 -> spice-bsim#61, spice-bsim#19 -> spice-bsim#62, spice-bsim#20 -> spice-bsim#63, spice-bsim#21 -> spice-bsim#64, spice-bsim#23 -> spice-bsim#66, spice-bsim#24 -> spice-bsim#67, spice-bsim#26 -> spice-bsim#69, spice-bsim#27 -> spice-bsim#70, spice-bsim#29 -> spice-bsim#72, spice-bsim#30 -> spice-bsim#73
- Kept, new id (no test, verdict fragment): spice-bsim#3 -> spice-bsim#5
- Kept, new id (held by `spice_bsim_family.rs`): spice-bsim#17 -> spice-bsim#60, spice-bsim#22 -> spice-bsim#65, spice-bsim#25 -> spice-bsim#68, spice-bsim#28 -> spice-bsim#71
- Changed (old row no test, verdict shown): bipolar#24 -> spice-bsim#13, spice-bsim#13 -> spice-bsim#41, spice-bsim#15 -> spice-bsim#44
- Changed (old row held by `spice_bsim.rs`): spice-bsim#9 -> spice-bsim#18
- New: text: spice-bsim#1, spice-bsim#4, spice-bsim#8, spice-bsim#11, spice-bsim#14, spice-bsim#17, spice-bsim#20, spice-bsim#21, spice-bsim#23, spice-bsim#24, spice-bsim#26, spice-bsim#27, spice-bsim#29, spice-bsim#30, spice-bsim#32, spice-bsim#33, spice-bsim#36, spice-bsim#39, spice-bsim#42, spice-bsim#45, spice-bsim#47, spice-bsim#50, spice-bsim#52, spice-bsim#55, spice-bsim#57, spice-bsim#59; sh: spice-bsim#10, spice-bsim#16, spice-bsim#19, spice-bsim#22, spice-bsim#25, spice-bsim#28, spice-bsim#31, spice-bsim#35, spice-bsim#38, spice-bsim#46, spice-bsim#51, spice-bsim#54, spice-bsim#56; python: spice-bsim#48; rust: spice-bsim#49; msl: spice-bsim#53
- Claim rows gone: spice-bsim~19b3da58, spice-bsim~da88921f, spice-bsim~2741ba80, spice-bsim~9cbfde1d, spice-bsim~3d397ae4, spice-bsim~be24244e, spice-bsim~54732827, spice-bsim~689dd7bc, spice-bsim~f6bedcbc, spice-bsim~cbd1ca0f, spice-bsim~aa56a6e6, spice-bsim~4bf7c53d, spice-bsim~a98d5ac2, spice-bsim~0a745432, spice-bsim~0bf48cf3, spice-bsim~060771fe, spice-bsim~c7d50335, spice-bsim~958d4acd, spice-bsim~2d52ceca, spice-bsim~d8436ae5, spice-bsim~b8ef1e6a

### `compiler` -> `compiler.rs`

1 kept, 1 changed, 5 new, 1 dropped; claim rows: 5 gone, 0 moved in. No notes file.

- Kept, new id (held by `compiler.rs`): compiler#2 -> compiler#7
- Changed (old row no test, verdict shown): compiler#3 -> compiler#6
- New: sh: compiler#1, compiler#4; diag: compiler#2; msl: compiler#3; text: compiler#5
- Dropped, row to remove (held by `compiler.rs`): compiler#1
- Claim rows gone: compiler~0f9a1fec, compiler~931761f9, compiler~a97392bb, compiler~05f756b4

### `coming-from` -> `coming_from.rs`

0 kept, 1 changed, 9 new, 0 dropped; claim rows: 0 gone, 0 moved in. Notes: `docs/book/chapters/coming-from.notes.md`.

- Changed (old row held by the command-line test): cli#41 -> coming-from#10
- New: msl: coming-from#1, coming-from#4, coming-from#8; sh: coming-from#2, coming-from#5, coming-from#9; text: coming-from#3, coming-from#6, coming-from#7

## Writer C

Chapters: `language`, `modules`, `analog`, `simulation`, `analyses`, `spice-soi`, `spice-lines`, `generics`, `templates`, `device-authoring`, `core-std`, `cli`, `host`.

Modules: `analog.rs`, `analyses.rs` (new), `cli.rs`, `core_std.rs`, `device_authoring.rs`, `generics.rs`, `host_reference.rs` (new), `language.rs`, `modules.rs`, `simulation.rs`, `spice_lines.rs`, `spice_soi.rs`, `templates.rs` (new).

### `language` -> `language.rs`

9 kept, 4 changed, 0 new, 0 dropped; claim rows: 4 gone, 0 moved in. Notes: `docs/book/chapters/language.notes.md`.

- Kept, same id: 7 rows, no edit.
- Kept, new id (no test, verdict shown): language#11 -> language#12
- Kept, new id (held by `language.rs`): language#13 -> language#10
- Changed (old row held by `language.rs`): language#1 -> language#1, language#10 -> language#11
- Changed (old row held by the command-line test): language#3 -> language#3, language#12 -> language#13
- Claim rows gone: language~bb3267a4, language~b0e5f677, language~2c6d293e, language~84715108

### `modules` -> `modules.rs`

6 kept, 2 changed, 16 new, 10 dropped; claim rows: 22 gone, 0 moved in. Notes: `docs/book/chapters/modules.notes.md`.

- Kept, same id: 1 rows, no edit.
- Kept, new id (held by `modules.rs`): modules#2 -> modules#8, modules#6 -> modules#15, modules#9 -> modules#19
- Kept, new id (no test, verdict shown): modules#4 -> modules#2
- Kept, new id (held by the command-line test): modules#5 -> modules#3
- Changed (old row held by the command-line test): cli#18 -> modules#18
- Changed (old row no test, verdict shown): bipolar#18 -> modules#23
- New: sh: modules#4, modules#9, modules#11, modules#13, modules#17, modules#21; text: modules#5, modules#10, modules#12, modules#14, modules#22, modules#24; msl: modules#6, modules#7, modules#16, modules#20
- Dropped, row to remove (no test, verdict shown): modules#3
- Dropped, row to remove (held by `modules.rs`): modules#7, modules#8, modules#10, modules#12, modules#14, modules#19
- Dropped, row to remove (no test, verdict fragment): modules#11, modules#13, modules#15
- Claim rows gone: modules~e1c9cfba, modules~9df7d4b2, modules~b53307eb, modules~87ce6f6e, modules~3f8e84ba, modules~f355ab23, modules~93efd115, modules~b26ce4bf, modules~d3ff187c, modules~1a89f2ad, modules~ffc45e3f, modules~679d2d12, modules~06c45cc0, modules~2d8de0b9, modules~99aef071

### `analog` -> `analog.rs`

8 kept, 5 changed, 26 new, 4 dropped; claim rows: 26 gone, 4 moved in. Notes: `docs/book/chapters/analog.notes.md`.

- Kept, new id (held by `analog.rs`): analog#2 -> analog#4, analog#3 -> analog#5
- Kept, new id (no test, verdict shown): analog#5 -> analog#6, analog#7 -> analog#10
- Kept, new id (held by the command-line test): analog#6 -> analog#7
- Kept, new id (held by `host.rs`): analog#8 -> analog#11, analog#9 -> analog#12, analog#10 -> analog#13
- Changed (old row held by `analog.rs`): analog#11 -> analog#14, analog#13 -> analog#28, analog#16 -> analog#22
- Changed (old row no test, verdict shown): cli#40 -> analog#34
- Changed (old row held by `cli.rs`): cli#53 -> analog#33
- New: msl: analog#1, analog#20, analog#25, analog#30; sh: analog#2, analog#8, analog#15, analog#17, analog#23, analog#26, analog#31, analog#36, analog#38; text: analog#3, analog#9, analog#16, analog#18, analog#19, analog#24, analog#27, analog#32, analog#35, analog#37, analog#39; diag: analog#21, analog#29
- Dropped, row to remove (held by `analog.rs`): analog#1, analog#17
- Dropped, row to remove (no test, verdict shown): analog#4, analog#12
- Claim rows gone: analog~8f90421c, analog~750ad45d, analog~bc430e16, analog~c91537fe, analog~53c7822c, analog~a6eeb69c, analog~72e8923f, analog~1466dc01, analog~9e74b878, analog~239192ff, analog~7b3efc50, analog~f8d4880c, analog~a8e493ee, analog~c7df80fe, analog~11b129c4, analog~79b9858a
- Claim rows to move here: errors~54e5381d, errors~54e53c1d, errors~64ee8b1d, errors~5c44f21d

### `simulation` -> `simulation.rs`

21 kept, 3 changed, 5 new, 0 dropped; claim rows: 11 gone, 10 moved in. Notes: `docs/book/chapters/simulation.notes.md`.

- Kept, same id: 8 rows, no edit.
- Kept, new id (held by `simulation.rs`): simulation#31 -> simulation#9
- Kept, new id (no test, verdict shown): simulation#32 -> simulation#10, simulation#34 -> simulation#12, simulation#36 -> simulation#22
- Kept, new id (held by the command-line test): simulation#33 -> simulation#11, simulation#35 -> simulation#13, simulation#37 -> simulation#23
- Kept, new id (held by `host.rs`): host#1 -> simulation#16, host#2 -> simulation#17, host#3 -> simulation#18, host#4 -> simulation#19, host#5 -> simulation#20, host#6 -> simulation#21
- Changed (old row no test, verdict shown): mixed#16 -> simulation#25, cli#21 -> simulation#14
- Changed (old row held by the command-line test): cli#14 -> simulation#15
- New: sh: simulation#24; text: simulation#26, simulation#29; python: simulation#27; rust: simulation#28
- Claim rows gone: simulation~20d19489, simulation~700ac9f6, simulation~6b298c51, simulation~e29202af, simulation~691320f6, simulation~03689a15, simulation~d967a27c, simulation~417bb2f8, simulation~e434c548, simulation~f1352d4d, simulation~2c8529bb
- Claim rows to move here: host~d7e0cbf7, host~950db861, host~1cbc3fc9, host~21de2f0f, host~34f5710a, host~4913d29d, host~0e8fe412, host~829664ec, host~a8c9379c, host~256baabf

### `analyses` -> `analyses.rs`

0 kept, 4 changed, 51 new, 0 dropped; claim rows: 0 gone, 2 moved in. Notes: `docs/book/chapters/analyses.notes.md`.

- Changed (old row no test, verdict shown): cli#42 -> analyses#14, cli#49 -> analyses#6, cli#51 -> analyses#8
- Changed (old row held by the command-line test): cli#45 -> analyses#15
- New: msl: analyses#1, analyses#18, analyses#34; sh: analyses#2, analyses#4, analyses#10, analyses#12, analyses#16, analyses#20, analyses#22, analyses#24, analyses#26, analyses#28, analyses#30, analyses#32, analyses#35, analyses#37, analyses#39, analyses#41, analyses#43, analyses#45, analyses#49, analyses#51; text: analyses#3, analyses#5, analyses#7, analyses#9, analyses#11, analyses#13, analyses#17, analyses#19, analyses#21, analyses#23, analyses#25, analyses#27, analyses#29, analyses#31, analyses#33, analyses#36, analyses#38, analyses#40, analyses#42, analyses#44, analyses#46, analyses#48, analyses#50, analyses#52, analyses#55; toml: analyses#47; python: analyses#53; rust: analyses#54
- Claim rows to move here: cli~1038f101, cli~ae28d5e2

### `spice-soi` -> `spice_soi.rs`

19 kept, 0 changed, 15 new, 0 dropped; claim rows: 0 gone, 0 moved in. Notes: `docs/book/chapters/spice-soi.notes.md`.

- Kept, same id: 3 rows, no edit.
- Kept, new id (held by `spice_soi.rs`): spice-soi#4 -> spice-soi#10, spice-soi#9 -> spice-soi#17, spice-soi#12 -> spice-soi#20, spice-soi#15 -> spice-soi#23
- Kept, new id (no test, verdict shown): spice-soi#5 -> spice-soi#13, spice-soi#6 -> spice-soi#14, spice-soi#7 -> spice-soi#15, spice-soi#8 -> spice-soi#16, spice-soi#10 -> spice-soi#18, spice-soi#11 -> spice-soi#19, spice-soi#13 -> spice-soi#21, spice-soi#14 -> spice-soi#22, spice-soi#16 -> spice-soi#24, spice-soi#17 -> spice-soi#25, spice-soi#18 -> spice-soi#26, spice-soi#19 -> spice-soi#27
- New: sh: spice-soi#4, spice-soi#6, spice-soi#11, spice-soi#28, spice-soi#31, spice-soi#33; text: spice-soi#5, spice-soi#9, spice-soi#12, spice-soi#29, spice-soi#32, spice-soi#34; python: spice-soi#7; rust: spice-soi#8; msl: spice-soi#30

### `spice-lines` -> `spice_lines.rs`

11 kept, 1 changed, 13 new, 0 dropped; claim rows: 14 gone, 0 moved in. Notes: `docs/book/chapters/spice-lines.notes.md`.

- Kept, new id (held by `spice_lines.rs`): spice-lines#1 -> spice-lines#2, spice-lines#4 -> spice-lines#9, spice-lines#7 -> spice-lines#17, spice-lines#10 -> spice-lines#23
- Kept, new id (no test, verdict shown): spice-lines#2 -> spice-lines#3, spice-lines#3 -> spice-lines#4, spice-lines#5 -> spice-lines#10, spice-lines#6 -> spice-lines#11, spice-lines#8 -> spice-lines#18, spice-lines#11 -> spice-lines#24, spice-lines#12 -> spice-lines#25
- Changed (old row no test, verdict shown): spice-lines#9 -> spice-lines#19
- New: text: spice-lines#1, spice-lines#7, spice-lines#8, spice-lines#13, spice-lines#16, spice-lines#22; msl: spice-lines#5, spice-lines#14, spice-lines#20; sh: spice-lines#6, spice-lines#12, spice-lines#15, spice-lines#21
- Claim rows gone: spice-lines~674b81fc, spice-lines~4dfe5a72, spice-lines~c923ee2b, spice-lines~32b5de53, spice-lines~f896ab9d, spice-lines~b19c04fc, spice-lines~0624839f, spice-lines~dc39d0f1, spice-lines~5c8a5f63, spice-lines~dc134b0d, spice-lines~191eef31, spice-lines~696bd1b0, spice-lines~c3eea41b, spice-lines~fa78e4a1

### `generics` -> `generics.rs`

0 kept, 1 changed, 13 new, 8 dropped; claim rows: 10 gone, 0 moved in. Notes: `docs/book/chapters/generics.notes.md`.

- Changed (old row no test, verdict shown): types#2 -> generics#10
- New: msl: generics#1, generics#2, generics#3, generics#9, generics#12; sh: generics#4, generics#13; text: generics#5, generics#11, generics#14; diag: generics#6, generics#7, generics#8
- Dropped, row to remove (held by `generics.rs`): generics#1, generics#2, generics#4, generics#5, generics#6, generics#9
- Dropped, row to remove (no test, verdict fragment): generics#3
- Dropped, row to remove (held by the command-line test): generics#8
- Claim rows gone: generics~872b633d, generics~f43d6021, generics~7b1ada2a, generics~3a14da6c, generics~c212674a, generics~e60a0a07, generics~a6fd5a57, generics~76d9eeda, generics~8faad162

### `templates` -> `templates.rs`

5 kept, 0 changed, 18 new, 0 dropped; claim rows: 0 gone, 16 moved in. Notes: `docs/book/chapters/templates.notes.md`.

- Kept, new id (held by `modules.rs`): modules#16 -> templates#1, modules#17 -> templates#4, modules#18 -> templates#8
- Kept, new id (held by `analog.rs`): analog#14 -> templates#18, analog#15 -> templates#15
- New: sh: templates#2, templates#5, templates#9, templates#12, templates#16, templates#20, templates#22; text: templates#3, templates#6, templates#10, templates#13, templates#17, templates#21, templates#23; diag: templates#7, templates#14; msl: templates#11, templates#19
- Claim rows to move here: modules~93b75231, modules~7f3a2810, modules~604243b3, modules~f388a41b, modules~2ac8d9a4, modules~e7bd7c48, modules~e6180adf, modules~93b75231, modules~7f3a2810, modules~604243b3, modules~f388a41b, modules~2ac8d9a4, modules~e7bd7c48, modules~e6180adf, analog~bccb0f78, analog~89fe4a05

### `device-authoring` -> `device_authoring.rs`

24 kept, 1 changed, 2 new, 0 dropped; claim rows: 2 gone, 0 moved in. Notes: `docs/book/chapters/device-authoring.notes.md`.

- Kept, same id: 11 rows, no edit.
- Kept, new id (held by `device_authoring.rs`): device-authoring#13 -> device-authoring#15, device-authoring#14 -> device-authoring#16, device-authoring#15 -> device-authoring#17, device-authoring#16 -> device-authoring#18, device-authoring#17 -> device-authoring#19, device-authoring#18 -> device-authoring#20, device-authoring#19 -> device-authoring#21, device-authoring#20 -> device-authoring#22, device-authoring#21 -> device-authoring#23, device-authoring#22 -> device-authoring#24, device-authoring#23 -> device-authoring#25
- Kept, new id (held by the command-line test): device-authoring#24 -> device-authoring#26, device-authoring#25 -> device-authoring#27
- Changed (old row held by `device_authoring.rs`): device-authoring#12 -> device-authoring#13
- New: rust: device-authoring#12, device-authoring#14
- Claim rows gone: device-authoring~8c51fda4, device-authoring~d943f78b

### `core-std` -> `core_std.rs`

11 kept, 1 changed, 28 new, 1 dropped; claim rows: 29 gone, 0 moved in. Notes: `docs/book/chapters/core-std.notes.md`.

- Kept, same id: 1 rows, no edit.
- Kept, new id (held by `core_std.rs`): core-std#2 -> core-std#6, core-std#3 -> core-std#10, core-std#4 -> core-std#11, core-std#5 -> core-std#15, core-std#7 -> core-std#24, core-std#8 -> core-std#25, core-std#9 -> core-std#26, core-std#10 -> core-std#27, core-std#11 -> core-std#19, core-std#12 -> core-std#40
- Changed (old row no test, verdict shown): types#9 -> core-std#32
- New: msl: core-std#2, core-std#7, core-std#12, core-std#16, core-std#20, core-std#28, core-std#31, core-std#34, core-std#37; sh: core-std#3, core-std#8, core-std#13, core-std#17, core-std#21, core-std#29, core-std#35, core-std#38; text: core-std#4, core-std#5, core-std#9, core-std#14, core-std#18, core-std#22, core-std#23, core-std#30, core-std#33, core-std#36, core-std#39
- Dropped, row to remove (held by `core_std.rs`): core-std#6
- Claim rows gone: core-std~4a623316, core-std~b042f295, core-std~46850319, core-std~c59252de, core-std~e4393c2d, core-std~96074bac, core-std~2d426657, core-std~8ed1df2a, core-std~a0661a34, core-std~eb1a03d8, core-std~36c3bd57, core-std~693b618d, core-std~be29c0f5, core-std~bf666c08, core-std~dcd47b1a, core-std~a1e1672e, core-std~71e1a500

### `cli` -> `cli.rs`

39 kept, 3 changed, 5 new, 17 dropped; claim rows: 64 gone, 0 moved in. Notes: `docs/book/chapters/cli.notes.md`.

- Kept, new id (no test, verdict shown): cli#2 -> cli#4, cli#8 -> cli#5, cli#11 -> cli#6, cli#17 -> cli#11, cli#19 -> cli#12, cli#23 -> cli#14, cli#25 -> cli#16, cli#27 -> cli#18, cli#29 -> cli#20, cli#34 -> cli#25, cli#36 -> cli#27, cli#38 -> cli#29, cli#56 -> cli#33, cli#65 -> cli#37, cli#67 -> cli#39, cli#69 -> cli#41, cli#70 -> cli#42, cli#72 -> cli#44, cli#73 -> cli#45, cli#79 -> cli#47
- Kept, new id (held by the command-line test): cli#6 -> cli#3, cli#12 -> cli#7, cli#20 -> cli#13, cli#24 -> cli#15, cli#26 -> cli#17, cli#28 -> cli#19, cli#30 -> cli#21, cli#35 -> cli#26, cli#37 -> cli#28, cli#66 -> cli#38, cli#68 -> cli#40, cli#71 -> cli#43
- Kept, new id (held by `host.rs`): cli#31 -> cli#22, cli#32 -> cli#23, cli#33 -> cli#24, cli#61 -> cli#34, cli#62 -> cli#35, cli#63 -> cli#36
- Kept, new id (held by `cli.rs`): cli#39 -> cli#32
- Changed (old row held by `cli.rs`): cli#15 -> cli#8
- Changed (old row held by the command-line test): cli#57 -> cli#31, cli#74 -> cli#46
- New: text: cli#1, cli#10; sh: cli#2, cli#9, cli#30
- Dropped, row to remove (no test, verdict shown): cli#1, cli#7, cli#60, cli#64, cli#76
- Dropped, row to remove (held by `cli.rs`): cli#3, cli#4
- Dropped, row to remove (no test, verdict fragment): cli#16
- Dropped, row to remove (held by the command-line test): cli#22, cli#43, cli#47, cli#50, cli#52, cli#55, cli#59, cli#78
- Dropped, row to remove (no test, verdict run): cli#75
- Claim rows gone: cli~ead29641, cli~3cd92481, cli~253dec67, cli~7e41462d, cli~57fa9eec, cli~868f4e5f, cli~418fd42b, cli~22d81a5c, cli~2745b4e8, cli~21724a6d, cli~44d9339c, cli~bd53c05f, cli~18bf4b5d, cli~c1b61958, cli~cee54a4e, cli~67917c72, cli~d3235913, cli~271fd4c4, cli~bdc8428b, cli~05818106, cli~1c685364, cli~00319f47, cli~3bb4a4a0, cli~f6eae41a, cli~9ed0890c, cli~00f6bb32, cli~662c11ca, cli~3d1453da, cli~6acf516c, cli~9c4b6fcf, cli~57d761cd, cli~5010f432, cli~76428b9c, cli~e1afdf04, cli~eb7d875e, cli~02df5422, cli~174c5d51, cli~58465614, cli~5eca54dd, cli~90f29435, cli~9b8119c8, cli~bfe1b57b, cli~5a4e0d8a, cli~0cb4981a, cli~fbedeea3, cli~342b7a5c, cli~c7fd2d35, cli~c9c476b5, cli~295e68fa, cli~24ca7a90, cli~87d94ef8, cli~a277f6e1, cli~7df5589c, cli~c3b58268, cli~e09d67b3

### `host` -> `host_reference.rs`

4 kept, 0 changed, 4 new, 0 dropped; claim rows: 6 gone, 0 moved in. Notes: `docs/book/chapters/host.notes.md`.

- Kept, new id (held by `cli.rs`): cli#48 -> host#5
- Kept, new id (held by `host.rs`): host#7 -> host#6, host#8 -> host#7, host#9 -> host#8
- New: msl: host#1; python: host#2; rust: host#3; text: host#4
- Claim rows gone: host~2c50fa3c, host~7cfd2eb2, host~47fbff4c, host~cf031d09, host~af78276c, host~4ae24398

## Fourth list: chapters 29 to 33 (not for the three writers)

Every output of these chapters comes from `origin/mcu/join` b63ed4b70, run with the firmware kit `/var/tmp/book-kit-mcu`. None can be a test until `mcu-cosim` is in the tree; then every one runs again. Their old tests are on `mcu/join` (`tests/book/mcu_*.rs`) and are not in this tree; no row of `tests/book/inventory.tsv` here belongs to them. Their listings and commands must not be given rows before that.

### `mcu-first` -> `mcu_first.rs`

13 blocks. Notes: `docs/book/chapters/mcu-first.notes.md`.

- rust: #1, #2, #8, #10; msl: #3, #11; sh: #4, #12; text: #5, #6, #9, #13; python: #7

### `mcu-measure` -> `mcu_measure.rs`

44 blocks. Notes: `docs/book/chapters/mcu-measure.notes.md`.

- rust: #1, #2, #6, #10, #11, #12, #18, #19, #22, #24, #27, #29, #33, #34, #38, #40, #41; msl: #3, #13, #42; sh: #4, #8, #16, #20, #31, #35, #43; text: #5, #9, #15, #17, #21, #23, #25, #26, #28, #30, #32, #36, #39, #44; toml: #7, #14; python: #37

### `mcu-buses` -> `mcu_buses.rs`

17 blocks. Notes: `docs/book/chapters/mcu-buses.notes.md`.

- rust: #1, #2, #12, #14, #17; msl: #3, #4, #5; toml: #6; sh: #7, #9, #15; text: #8, #10, #13, #16; python: #11

### `mcu-time` -> `mcu_time.rs`

32 blocks. Notes: `docs/book/chapters/mcu-time.notes.md`.

- rust: #1, #4, #5, #6, #7, #11, #12, #16, #27, #31; sh: #2, #9, #14, #18, #24, #29; text: #3, #10, #15, #19, #21, #25, #28, #30, #32; msl: #8, #13, #17, #20, #22; toml: #23; python: #26

### `mcu-targets` -> `mcu_targets.rs`

18 blocks. Notes: `docs/book/chapters/mcu-targets.notes.md`.

- rust: #1, #3, #6, #11; text: #2, #8, #10, #13, #15, #17, #18; msl: #4; toml: #5; sh: #7, #9, #12, #14, #16

## Blocks that nothing classifies yet

The rubric lets only a file tree be `shown`. `rubric::only_file_trees_are_shown_in_a_chapter_held_to_the_rubric` is red on the blocks below (those with no inventory row and those whose row says `shown`; a row is found by the block's text) and no allowance holds them: each writer classifies every block of their chapters (run, holds, refused or diag) until the count of the chapter is zero.

| chapter | not classified | writer |
|---|---|---|
| `welcome` | 12 | A |
| `language` | 8 | C |
| `values` | 10 | A |
| `natures` | 18 | A |
| `modules` | 19 | C |
| `types` | 10 | A |
| `analog` | 33 | C |
| `digital` | 54 | A |
| `mixed` | 35 | B |
| `simulation` | 13 | C |
| `analyses` | 55 | C |
| `errors` | 28 | A |
| `packages` | 34 | B |
| `exploring` | 19 | B |
| `slopes` | 18 | B |
| `sizing` | 30 | B |
| `tolerances` | 22 | B |
| `converter` | 26 | B |
| `spice` | 26 | B |
| `spice-passive` | 26 | B |
| `spice-sources` | 23 | B |
| `spice-diode` | 20 | A |
| `bipolar` | 43 | A |
| `spice-jfet` | 21 | A |
| `spice-mos` | 31 | A |
| `spice-bsim` | 59 | B |
| `spice-soi` | 29 | C |
| `spice-lines` | 21 | C |
| `mcu-first` | 13 | fourth list |
| `mcu-measure` | 43 | fourth list |
| `mcu-buses` | 17 | fourth list |
| `mcu-time` | 32 | fourth list |
| `mcu-targets` | 17 | fourth list |
| `types-depth` | 11 | A |
| `generics` | 13 | C |
| `templates` | 18 | C |
| `nets` | 11 | A |
| `device-authoring` | 3 | C |
| `cheatsheet` | 5 | A |
| `core-std` | 29 | C |
| `cli` | 27 | C |
| `host` | 4 | C |
| `solver` | 16 | A |
| `pom` | 6 | A |
| `compiler` | 6 | B |
| `abi` | 11 | A |
| `coming-from` | 10 | B |
| total | 1035 | |
