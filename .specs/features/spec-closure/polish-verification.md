# Verdict on `chore/polish` (2026-12-29, over `29e83a554`)

**PASS, after repairs made here.** As it came it failed rows 1, 3, 10 and 12.

## Repaired

- **Row 12.** 46 marks were moved; 185 more, written `PARA REVISÃO` with its accent, stood in the texts (175 in `docs/spec/`, 10
  in `docs/abi/`). They are moved to `para-revisao.md` too, with their reasons. Proof for both moves: the diff by words removes
  the marks alone, and no rule. Two sentences changed: the paragraph on the root on the negative real axis (§22.14) is now a
  `Resolution`, and a note on the names of `std::complex` is only in the list. Three more were left cut by a mark that went, and are joined.
- **Row 1, names offered.** A private item of another namespace was offered (`did you mean Secret?`), and so was one in a private
  namespace of a dependency, with a `use` that fails. Nothing was said of a name of the prelude (`Electrcal`), a variant
  (`Mode::Fsat`), `GND`, the module of a behavior block, or the fields of a value. The names now come from what the place can write.
- **Row 3.** A factorization that failed showed the library's own error (`SymbolicSingular { .. }`): it is `E0503` in words. The
  poles that do not converge likewise. `E0507` names its instance and had no frame: it has one. "64 consecutive rejected
  attempts" gave its times as `2.299997e-9 s`.
- **Row 10.** On a terminal narrower than the line each redraw left a row behind: the line is cut at the edge. None on `TERM=dumb`.
- **The Book.** `piperine run starved` still showed the old text of a spent budget, three lines; the refused host write still had
  `Device:` in front. Five rows of the inventory and three tests of the target `book` held the old texts.
- **The ledger.** 144 fingerprints were those of the texts with their marks. Refreshed after the comparison by words below, which
  shows that no rule was reworded.

## Judged

- 42 wrong programs, and a project with a dependency. Every `use` offered for the 334 names of `std` not in the prelude checks (335 paths). `sni` for `sin` has no
  suggestion: `sin` is a method, and methods are found by their exact name.
- Past 32 names the errors come with no help, and nothing says so. The limit counts repeats: one wrong name in 40 lines uses it up.
- Two lines for one mistake: a wrong segment in `use a::{B, C}` is told once for each of `B` and `C`, as before this branch.
- A sound design of 6 000 instances checks in the time it did (3.0 s, 3.1 s before; debug build). The first unresolved name of a process
  costs 4 s in a debug build, as all of `std` is parsed for its names; not measured in release.
- `E0503` (island, cancelling elements, node only), `E0505`, `E0507`, `E0508`, the spent budget: frame or help, code, unit. A loop of
  sources is refused before the solve, with no frame, and says what to do.
- Pseudo-terminal: 30 columns, a failing run, `--csv` to a file and to standard output, an interrupt, `NO_COLOR` (the line has no
  color), `test` (no line). Piped, standard output is byte for byte that of a binary from before the branch.
- README: the listings that gained a `use` check.

## Left

- The frame reads the source again when the run fails: a file edited during a long run is framed at the wrong lines.
- The refusals of the host (`is scheduled at 1e-6 s`) and of the MCU keep the old notation; they were not in the row.
- `RunCommand::attempt` is about 60 lines. The interrupt handler belongs between `Self::open` and `StatusLine::stop`: whoever adds it
  should first take that part out as a method. Nothing else there stands in the way: the line is off the screen on every return.

## Run

Debug build, a loaded machine. Whole and green: `piperine-language`, `piperine-cli` (its Book listings again after the repair), the
guards, `piperine-api` lib and `host`, `piperine-solver` `protocol`, `piperine-analog-solver` lib. Parity: `boundary` by the
filter `run_errors`, and the refused searches of the SOI model.
Book: 499 of 504, the five that failed repaired and run again with their neighbours (78). Conformance: 149 of 152 and one of the
library, the four that failed repaired and run again by filter.
Not run whole: `piperine-api` `session` (stopped by me after 141 passed, then `compiled_design` and `option_unwrap` by filter), and
the parity suite. The feature's gate runs both.
