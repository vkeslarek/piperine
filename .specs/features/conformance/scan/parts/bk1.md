# Conformance scan, part `bk1`: The Book, chapters 1 to 10, against the specification

Coverage, notes and what was not covered. The findings of this part are entries of `../divergences.md` (CD) and `../self_contradictions.md` (SC):

| Finding | Entry | Title |
| --- | --- | --- |
| `bk1-1` | CD-121 | "The instant" (chapter 10) describes solve-after-quiet; the spec and the binary solve first and fire a located crossing at (t, 0) |
| `bk1-2` | SC-1 (merged) | the spec's own §15.1 trace fires the located crossing at (10 ns, 2), against the §15 event table ((t, 0)) |
| `bk1-3` | CD-122 | a non-exhaustive `match` is `E0184`, the Book's mistakes table says `E0180` |
| `bk1-4` | CD-123 | the "Try it" of chapter 4 gives a header with the bound `Copy`, which does not resolve |
| `bk1-5` | CD-124 | "a module takes none [impl] either" contradicts §3.1.4 and the Book's own chapter 7 |
| `bk1-6` | SC-26 | `PartialOrd` "derived, or written": §1.3.10/§1.5.5 allow a written impl, H.10 rule 5 and the binary order only a derived one |
| `bk1-7` | CD-68 (merged) | "the second number in every record's instant" - the binary's record carries no microstep |
| `bk1-8` | CD-132 | "no type aliases" rows and the keyword paragraph read confusingly beside `alias` (§8.6) |
| `bk1-9` | CD-133 | record fields written `name = value` in prose, the syntax is `name: value` |
| `bk1-10` | CD-134 | the stream name "must be a string literal"; the spec asks for a `str` known at elaboration |
| `bk1-11` | CD-135 | "Fields are not assigned one at a time from outside" against §1.5.12 (a field of a place is a place) |
| `bk1-12` | CD-136 | `clk.rise()`, `clk.fall()` called "an IEEE 1364 posedge / negedge" |
| `bk1-13` | CD-137 | the events table lists bare `settle`; the event is `settle()` |
| `bk1-14` | CD-138 | two lexical simplifications: float literal forms; `cross` "from negative to positive" |
| `bk1-15` | SC-27 | `let a: u8 = 300;` is `E0909` by §1 rule 7 and the binary; the `E0909` row of A.6 does not cover it |

Scope: prose claims and tables of `docs/book/content.html` lines 1-5285 (Welcome, Language basics, Your own
types, Traits and generics, Values in hardware, Natures and carriers, Modules and hierarchy, Analog behavior,
Digital behavior, Mixed-signal) against `docs/spec/`. Listings were not re-run (they are held by
`tests/book/`); doubtful claims were probed with the prebuilt CLI. Probes are in
`probes/bk1/` and are run as
`TMPDIR=<tmp> nice -n 15 taskset -c 0,1,3-11 piperine <check|run> <file>`.

## Coverage

Claims examined is an approximate count of distinct checkable statements (rules, table rows, error-code rows).
"ok" means the claim agrees with the spec section it was read against.

| Chapter (content.html lines) | Claims examined | ok | DV | DV wording only | SC | SS |
| --- | --- | --- | --- | --- | --- | --- |
| 1 Welcome (11-457) | 30 | 28 | 0 | 2 (bk1-10, bk1-14) | 0 | 0 |
| 2 Language basics (459-804) | 45 | 41 | 0 | 2 (bk1-8, bk1-14) | 1 (bk1-15) | 0 |
| 3 Your own types (806-1211) | 40 | 36 | 2 (bk1-3, bk1-5) | 2 (bk1-8, bk1-11) | 0 | 0 |
| 4 Traits and generics (1213-1524) | 35 | 32 | 1 (bk1-4) | 1 (bk1-8) | 1 (bk1-6) | 0 |
| 5 Values in hardware (1526-2103) | 45 | 43 | 0 | 2 (bk1-9, bk1-10) | 0 | 0 |
| 6 Natures and carriers (2105-2342) | 35 | 35 | 0 | 0 | 0 | 0 |
| 7 Modules and hierarchy (2344-2730) | 45 | 45 | 0 | 0 | 0 | 0 |
| 8 Analog behavior (2732-3163) | 45 | 45 | 0 | 0 | 0 | 0 |
| 9 Digital behavior (3165-3676) | 50 | 46 | 1 (bk1-7) | 2 (bk1-12, bk1-13) | 0 | 0 |
| 10 Mixed-signal (3678-5285) | 35 | 32 | 1 (bk1-1) | 0 | 1 (bk1-2) | 0 |

`alias` (§8.6) is presented (content.html:2606-2688) and agrees with §8.6.1-§8.6.15 and §21 rules 11-12 (binding
order, replace, `name: None`, template use, origins, `E0319`, `E0380`-`E0382`). Not mentioned, one line each: `E0383`
(an alias in a module body, a block or a function), alias generics (§8.6.12), and that `alias` is a contextual
keyword (A.1) (see bk1-8). `convolve` (§14.14) is presented in two tables (content.html:3093, 3113), consistently
with §14 and §16.2 (signature shortened to `convolve(x, K, steady, response)`, the per-solve row equal to §16.2);
its `reltol`/`abstol` and `E0458` are not mentioned (chapter 13 is referred to).
