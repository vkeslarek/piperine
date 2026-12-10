# Conformance scan: report

Scan of 2026-12-10 of the MSL specification (`docs/spec/`, Parts I to VIII, Appendices A to I), the device ABI specification (`docs/abi/`) and the Book (`docs/book/content.html`) against the code at `49eb5ea95` (`feature/spice-models`: main plus `alias` §8.6 and `convolve` §14.14). Analysis only: no code, specification or test was changed.

## Result

- 2,159 rules were classified: 1,494 are implemented and held by a test, 161 are implemented with no test found, 74 are refused by name with a `GAPS.md` owner.
- 148 divergences are listed for decision in `divergences.md` (CD-1 to CD-148), 31 contradictions inside the specification in `self_contradictions.md` (SC-1 to SC-31).
- 13 divergences give a wrong result silently (CD-1 to CD-13). Each was run again after the scan and reproduces.
- The error-code tables are sound: every code of the specification is raised by a source and spelled in a test, or has an owner.

| Tier | Meaning | Entries | Count |
| --- | --- | --- | --- |
| 1 | wrong result (silent) | CD-1 to CD-13 | 13 |
| 2 | internal error or late failure (`P0004`, a `rustc` failure, a bind failure after `check` passed) | CD-14 to CD-24 | 11 |
| 3 | accepts what the specification forbids | CD-25 to CD-45 | 21 |
| 4 | missing feature: refused though the specification allows it, with no `GAPS.md` owner | CD-46 to CD-79 | 34 |
| 5 | wrong diagnostic (code, phase or mandated content) | CD-80 to CD-101 | 22 |
| 6 | wording only, specification against code | CD-102 to CD-120 | 19 |
| 7 | wording only, Book against specification | CD-121 to CD-148 | 28 |

Proposed owners of the 148: `spec-closure` 121 (28 of them the Book pass, 6 the ABI text), `conformance` 11, `spice-models` 6 (`alias` and `convolve`, before phase 10), a new ABI follow-up 7, `host-iii` 2, `host-analyses` 1.

## Files

| File | Content |
| --- | --- |
| `report.md` | this file |
| `divergences.md` | the decision list, CD-1 to CD-148, with an index table |
| `self_contradictions.md` | SC-1 to SC-31 |
| `matrix.tsv` | one line per classified rule: part, rule, class, code location, test, note |
| `parts/<tag>.md` | per part: the coverage table by section, notes, what was not covered, and the map from finding id to CD or SC number |

## Method

Fourteen scans ran in parallel, each over one slice, each with the same brief: walk the slice rule by rule (numbered rules, Resolutions, error-table rows, grammar productions, ABI tables), find the deciding code and a test that holds it, and classify. A divergence had to carry evidence the scan produced: a probe (a throwaway `.msl` run with a debug `piperine` built from this commit) or the deciding `path:line`. Each scan checked `GAPS.md`, `.specs/STATE.md`, Appendix G and the refusal table before reporting, so a known refusal is class `RG` and not a finding.

The orchestrating agent then merged duplicates (14 findings reported by two scans), ordered the list by severity, assigned owners, and ran every tier 1 probe again. It also ran `cargo test -p piperine-language --test spec_structure` (31 passed) and compared the error codes of the specification, the sources, the tests and the Book. Entries of tiers 2 to 7 were not run a second time; each carries the confidence its scan gave it.

Classes used in `matrix.tsv` and the coverage tables:

| Class | Meaning |
| --- | --- |
| `IT` | implemented and a test holds it (a test found by reading; the scans ran no test target) |
| `IU` | implemented, no test found that holds it |
| `RG` | refused by name, with a `GAPS.md` owner |
| `RN` | refused by name, with no `GAPS.md` row, though the specification allows the form |
| `DV` | the code does something else than the specification says |
| `AF` | the code accepts what the specification forbids |
| `SC` | the specification contradicts itself |
| `SS` | the specification is silent where the code decides |
| `NC` | not checked |

## Coverage

| Part | Scope | Rules | IT | IU | RG | RN | DV | AF | SC | SS | NC |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `p1a` | Part I §1 to §2 | 173 | 123 | 14 | 1 | 6 | 19 | 2 | 1 | 3 | 4 |
| `p1b` | Part I §3 to §3.9 | 161 | 117 | 7 | 4 | 2 | 7 | 11 | 2 | 1 | 10 |
| `p2` | Part II | 124 | 93 | 1 | 1 | 3 | 5 | 5 | 4 | 1 | 11 |
| `p3` | Part III | 189 | 116 | 0 | 14 | 0 | 10 | 6 | 4 | 0 | 39 |
| `p4` | Part IV | 191 | 131 | 24 | 7 | 1 | 13 | 4 | 2 | 0 | 9 |
| `p5` | Part V, Appendix C | 196 | 144 | 14 | 8 | 0 | 12 | 0 | 4 | 0 | 14 |
| `p6` | Parts VI and VIII, `index.md`, Appendix G | 147 | 68 | 6 | 36 | 0 | 6 | 1 | 18 | 3 | 9 |
| `s1` | Part VII §22 to §22.2 | 148 | 112 | 12 | 1 | 0 | 12 | 1 | 6 | 0 | 4 |
| `s2` | Part VII §22.3 to §22.13, Appendices H and I | 331 | 271 | 15 | 1 | 5 | 4 | 4 | 2 | 7 | 22 |
| `ab` | Appendices A and B | 229 | 192 | 3 | 1 | 5 | 3 | 15 | 6 | 1 | 3 |
| `gal` | Appendices D, E, F | 77 | 0 | 61 | 0 | 1 | 2 | 0 | 5 | 0 | 8 |
| `abi` | `docs/abi/` | 153 | 127 | 4 | 0 | 0 | 11 | 0 | 0 | 5 | 6 |
| `bk1` | Book chapters 1 to 10 (findings only) | 15 | 0 | 0 | 0 | 0 | 12 | 0 | 3 | 0 | 0 |
| `bk2` | Book chapters 11 to 23 (findings only) | 25 | 0 | 0 | 0 | 0 | 18 | 0 | 4 | 3 | 0 |
| Total | | 2,159 | 1,494 | 161 | 74 | 23 | 134 | 49 | 61 | 24 | 139 |

The counts are lines of `matrix.tsv`. One finding can take several lines (the 19 `DV` lines of `p1a` are 11 findings), and a finding two scans reported is one entry, so the class counts are larger than the 148 and 31 entries. The Book rows count findings only; the Book's prose and tables were read whole, its listings were not run again (each is held by `tests/book/`).

## What the scan found, by area

**Execution (Part V, §19).** The order of an instant (solve, then react) matches the owner protocol; GAPS X1 is closed in §15 and §15.2 but two places still show the old order (SC-1). The divergences are at the edges: the first solve of an operating point runs before the definitions settle (CD-5), a host `dc` sweep restarts the discrete side at each point (CD-6), a hold against a potential source is accepted (CD-7), `at(now)` fires in `op` and `dc` (CD-9), an instant at a clamped tick reads a solution up to one tick early (CD-8), and commits of two reactions to one carrier are ordered by statement index (CD-4). A `cover` that misses once fails the run (CD-10), and a module placed inside an expression has no instance path of its own (CD-11).

**Values and functions (Part I).** G4 and G5 are now stated by the specification and the code agrees in const and run contexts. `place op= value` evaluates its place twice (CD-1). Several rules are not enforced at all: private fields and `impl` items (CD-25), `const fn` (CD-26), the orphan rule for inherent `impl`s (CD-27), a trait in scope for a method call (CD-30). Declarations nothing uses are not checked (CD-29, five scans reported it).

**Carriers and structure (Parts II, III).** A generic over `N: Nature` is not checked per instantiation, so a flow probe reads 0 silently (CD-2); a parent reads a `pub let` of a generation arm that was not elaborated (CD-3); a host `--param` can break a `where` (CD-13). `alias` holds its keyword rule, `E0381`, `E0383`, the binding order and the template behaviour; it misses `E0380` for a core primitive (CD-33), the check of an unused block (CD-34), the check of generic arguments (CD-35), and a value over its own const generic (CD-62).

**Behaviour (Part IV).** `convolve` conforms by run probe in `op`, transient, the sweep, `ddx` and its `E0507`; `E0452` and `E0458` miss two forms that then fail at build (CD-21). Where `ddx`, `ac_stim` and `bound_step` may be written is stated three ways by the specification (CD-64).

**Standard library and Appendix H.** All 26 fences of §22 to §22.2 are verbatim in `std/`, the 75 method rows of H.1 to H.7 equal the declarations, and 80 unlisted Rust method names all give `E0161`. The const evaluator lacks 24 `f64` methods and five others (CD-72, CD-73); `clamp` of a NaN returns the lower bound (CD-12).

**Grammar.** Keywords, SI suffixes, the 21 rows of B.3.6, precedence and the stated ambiguities hold. The parser accepts about a dozen forms no production derives (CD-37 to CD-44).

**Galleries.** All 21 fences now pass `piperine check` and run under a bench; 39 trace claims match the run. No test elaborates or runs gallery text, so every row is `IU`.

**ABI.** The 32 structs, every enumeration value (`CONVOLUTION` = 4, aspects 25 to 28), the access table and V1 to V9 match number for number. The divergences are checks the text asks for that no code makes (CD-98 to CD-101) and one latent wrong read (CD-24).

**Book.** `alias` and `convolve` are presented and agree with the specification. Ten claims teach something the binary refuses or does not do (CD-121 to CD-130); the rest is wording, the "no type aliases" rows beside `alias` among it (CD-132).

## Error codes

| Check | Result |
| --- | --- |
| codes with a row in an error table of `docs/spec/` | 190 |
| of those, raised by no source | 9 (`E0123 E0124 E0371 E0372 E0373 E0374 E0807 E0808 E0809`), each with an owner in `code_owners.tsv` |
| of those, raised by a source and spelled in no test | 0 |
| codes the specification mentions only as retired | `E0102 E0150 E0151 E0331 E0456 E0701 E0906 E0908`; no source raises one |
| codes a source raises that the specification does not define | `P0003 P0004 P0010 P0011` (`P0001` is mentioned, not defined): CD-118 |
| codes in the Book that are in neither | `E0308`, a `rustc` code in a quoted compiler listing |
| codes in `docs/abi/` | `E0507` only |

Conditions raised under a code the table does not give them are the entries of tier 5 (CD-80 to CD-101) and CD-105.

## Tracking documents the scan found stale

These are not divergences; the owner of each file should update it.

| Statement | Today |
| --- | --- |
| `GAPS.md` §5 G4 and G5 (spec holes) | the specification states both (§1.4.5, §1.5.21) and the code agrees |
| `GAPS.md` §4.8 D3 (`E0333` raised as `P0002`) | `E0333` is raised as `E0333`; no source spells `P0002` |
| `GAPS.md` §8 U4, §9 "D, E, F galleries 0 % proven", `appendix_g_scope.md:294` | all 21 fences check and run; no test holds it; the three places count 18, 20 and 21 fences |
| `GAPS.md` §8 U6 | record order (§19 rule 8), `E0506`, a rejected step leaving no record and T2 to T4 are now tested; `E0502` is unit-tested only and the sweep-point crossing is held at the solver only |
| `GAPS.md` X1 closed | two places still show the old order (SC-1) |
| `GAPS.md` L92 | its row describes `Option<Option<T>>` params only; the form also refuses a bundle field of `Bit<Option<T>>` (CD-78) |
| the 496 `Unswept` rows of `refusal/forms.rs` | some refuse a form the specification allows, with no `GAPS.md` row: CD-15, CD-50, CD-51, CD-57, CD-59 to CD-62, CD-67, CD-76, CD-77 name the rows; `spec-closure` owns the sweep |

## Overlap with work in flight

- `front-end-scaling` amends the `let` rows of Appendix C.1.1 and C.1.2; SC-8 leaves those rows to it and lists only the other stale rows.
- `spice-models` phases 1 to 17: the device library of §22.13 and Appendix I is future work and was not scanned beyond what the text says exists today (it does). CD-21, CD-33 to CD-35, CD-62 and CD-67 concern `alias` and `convolve` and are best closed before phase 10 builds on them.
- `conformance` already plans tests for Part V (CONF-08 to CONF-10); CD-5 to CD-9 are defects those tests would meet. CONF-10 AC 4 (a Schmitt trigger swept by `dc`) cannot pass before CD-6.
- `spec-closure` SC-01 and SC-02 (G4, G5) are already done in the text.

## Rules with no test found (`IU`)

161 lines. The clusters, each listed in its part file:

- Part V: I1, I4, §15.2 rules 3, 5, 7, 8, §16.1.4, §17.3 rule 5, §18 rules 2, 6, 7 (`parts/p5.md`).
- Part IV: 24 rules, mostly the per-solve values of the primitives in `ac` and in reactions; they probe right (`parts/p4.md`).
- Part I: evaluation order (§1.5.18, §1.5.3, §1.2.14, §1.8.15) and NaN patterns; they probe right (`parts/p1a.md`).
- Standard library: `last_crossing`, `fetlim` and `limvds` values, `AckWithin`, `TribufDelayed`, no `ac` test of the library (`parts/s1.md`, `parts/s2.md`).
- Galleries: all 61 rows.

## Not covered

- No test target was run by the scans; `IT` means a test that names the rule or runs the form was found by reading. Only `spec_structure` was run.
- Dynamic rules of Part III (39 `NC` lines): they need runs the scan did not make.
- Host actions that need a Rust host (`E0803` to `E0806`, timed `set`, drives): read in `session/host.rs` and its tests only. The Python host was not scanned.
- Periodic analyses, sensitivities, noise through `convolve`, `ac` and noise rows of the galleries, time-point and jump rows (the command line prints on a grid).
- Everything behind a known refusal: `extern "C" fn` (L12), `extern` modules (L33), L73 to L75, L102, L103.
- Git dependencies and the lockfile against a real repository (code and tests read, no network).
- The ABI producers beyond the load path, most of Annex C and Annex D, the bit-exact rounding of `f16` and `f128` (held by `piperine-numbers` tests).
- The "yes" cells of the placement matrix B.2.2 and B.2.3, and B.1.2 row by row.
- The fused path (kept out of `docs/abi/` by MD-91) and long runs (the buck).
