# cheatsheet (chapter 39, "Cheat sheet"): notes for the tests

Base: `content.html` lines 10424-10568 (old chapter 16), the keyword table of old chapter 2 (lines 505-514) and "The
hardware constructs: eleven concepts" of old chapter 5 (lines 1718-1738). Program: `/var/tmp/round4-check/piperine-r5`
(2e9c801a9), 2026-12-25. A reference chapter: no Goal box, no "Try it", no host box (contract row "reference: no task").

## Blocks
- The fifteen `<pre>` blocks are the old ones in the old order, byte for byte, with one change:
  **"Many runs from one"** (the TOML block, old cheatsheet#15) lost its first line
  `# one more key in a run: chapters 11 and 26` (a stale chapter number inside a listing; the pointer is now the line
  under the card's title). Its fingerprint changes; the block has no test of its own (`shown`).
- Every card gained one `<p>` under its title: what the construct is for and the chapter that teaches it (rubric RR).
  No `<pre>` was added, so the block numbers `cheatsheet#1` to `#15` do not move.
- The card "Where names come from" has no `<pre>`; its prose changed (see below).

## New or changed claims, and what holds each
- "`gnd` is the one keyword that names a value ... No module, port, signal, param, `let` or function may be called
  `gnd` (E0457). A field or an enum variant may": spec A.1 table and rule 6. `module K() { signal gnd: Bit = false; }`
  → `piperine check` prints `E0457`.
- "These seven, and no other word, have a raw form" and "`r#type` or `r#in` is E0900, and the message lists the
  seven": A.1 rule 5. `signal r#type: Bit = false;` → `E0900 … accepted only for `module`, `nature`, `signal`, `on`,
  `out`, `flip`, `after``.
- "A name that the parser refuses ... E0903, and it names the word": `signal out: Bit = false;` → `E0903 `out` is a
  reserved keyword and cannot be used as an identifier`; `let type = 1;` → the same for `type`.
- "`unsafe`, `async`, `await` and `dyn` are reported as E0101, the others as E0903": A.1 resolution.
  `fn f(x: f64) -> f64 { unsafe { x } }` → `E0101 `unsafe` is not part of the language`; `let mut x = 0;` → `E0903`.
- The value-keyword and reserved-word rows are the rows of the A.1 table, word for word.
- Operator table: the levels 2 to 15 of spec §1.5. "`a < b < c` is a parse error": the program prints `E0900
  unexpected `<``. "write `(a as u8) < b`": §1.5.7; `a as u8 < 3` → `E0900 unexpected `}`, expected `,` or `>``.
  `x?` on an `Option`: `fn f(a: Option<i32>) -> Option<i32> { let b = a?; Some(b + 1) }` printed `v=Some(2) w=None`.
- "Named by path, never implied: `std::spice` and `std::mcu`": `std/lib.msl`, `std/prelude.msl`.
- The eleven-concepts table: the old rows; row 11 reworded to the order of spec §0.5 ("the analog side is solved once,
  and then microsteps run"); the chapter column is by id.
- "Who writes what, and when": the old table plus a chapter column and the two sentences of spec §0.6 rules 3 and 4.

## What disagreed
- Old card "Where names come from" said "`gnd`, the one reserved name" and listed it apart from the keywords. The
  spec (A.1) makes `gnd` a contextual keyword, and `std/lib.msl` says "the one keyword that names a value". Fixed.
- Old keyword table (chapter 2) put `in` and `extern` under "hardware" and named seven of nine as having a raw form
  in prose only; the spec's classes are used now. It also listed five reserved words "among them"; all 23 are listed.
- Old "Many runs from one" pointed to "chapters 11 and 26" (the review's stale reference). Fixed by id.

## Needs from others
- The row "reserved, unused" points to appendix B by `href="#coming-from"`; `order.txt` needs that id (see
  `coming-from.notes.md`).

## The table "Every error code of the Book" (added at the coordinator's request; chapter 12 promises it)
- One row per code that a chapter's "Common mistakes" table names, sorted by code: what happened, the usual fix, the
  chapters that show it. 73 rows on 2026-12-25, taken from the mistakes tables of the chapter files that exist
  (`part1a`: welcome, language, values, natures, modules, types; `part1b`: analog, mixed; `part1c`: analyses, errors;
  `part2`: slopes; `part5`: types-depth) and, for chapters not yet rewritten, from `content.html` (digital,
  simulation, packages, generics, cli, core-std). The rows of the unwritten chapters are checked again before the
  hand-back; the source data is the list in this section's history (regenerate by reading every
  `<table class="codes">`).
- A test must assert: every code of every `<table class="codes">` of the Book is a row here, each row's chapter links
  are chapters whose table names the code, and every code is in appendix E of the spec's error list.
- The sentence on the first two digits (`01` values and names … `09` the source text) is the part of the spec that
  owns each range (Parts I to VIII and Appendix A); `P` codes are §0.3 rule 7.
- **Codes that change this week** (rows to re-pin when the checker lands): the codes of an argument that is later than
  the stage its position admits give way to `E0188` (Appendix B.2.1 rows 1 and 5). `E0452` is not a row here; its
  kin that are rows: `E0458` (a `convolve` kernel that reads the solve), `E0611` (a path of `include_str` that is
  not constant), `E0340` (a generation range that is not constant), `E0442` (`at` over a probe). `E0187` for "no
  first value" and `E0161` are the spec's current codes; chapter rows that still carry older ones were not copied.
- **Second pass, 2026-12-25: 92 rows.** Read again against every chapter file on `part1a`, `part1b`, `part1c`, `part2`,
  `part3`, `part5`, `part6b` and this branch. Added from mistakes tables: `E0127`, `E0403` (generics), `E0382`
  (templates), `E0612` (packages), `E0810` (cli). Added because a chapter names the code in its text or prints it:
  `E0104`, `E0105`, `E0901` (core-std), `E0172`, `E0176`, `E0614`, `E0705` (packages), `E0251` (types), `E0511`
  (solver), `P0001`, `P0003`, `P0004` (pom, section `compiler`), `P0013`, `P0014` (simulation). The "Shown in" links of
  the rows that chapters 40 to 45 and appendix B name were widened (`E0187`, `E0801`, `E0802`, `P0010`, `P0011`,
  `E0170`, `P0012`, and the rows of chapter 40). A chapter that names a code only in prose makes the first clause of
  the test above too narrow: assert instead that every code named anywhere in a chapter is a row.
- Appendix B added `E0183` and `E0315`, and its other codes link to it; `E0380` and `E0381` (an alias of something
  that is no module, an alias of itself) are named by no chapter now and are not rows. 94 rows.

