# Conformance scan, part `p1b`: Part I §3 to §3.9 (functions, `impl`, calls, files, crates, packages, traits, generics, constants)

Coverage, notes and what was not covered. The findings of this part are entries of `../divergences.md` (CD) and `../self_contradictions.md` (SC):

| Finding | Entry | Title |
| --- | --- | --- |
| `p1b-1` | CD-14 | a method called with a dot does not get the call rule of §3.2 for an `Option` parameter (internal error P0004) |
| `p1b-2` | CD-25 | private struct fields and private `impl` items are readable from anywhere, other crates included |
| `p1b-3` | CD-26 | `const fn` has no meaning: a const expression calls any function, and a `const fn` body is not held to §3.9.3 |
| `p1b-4` | CD-27 | an inherent `impl` is accepted in a crate that does not declare the type, and on the built-in types |
| `p1b-5` | CD-53 | `impl ForeignTrait for LocalModule` is refused with `E0187` |
| `p1b-6` | CD-28 | a named argument in a call through a closure or a function value is accepted and its name ignored |
| `p1b-7` | CD-54 | an array length or const generic argument accepts only literals, const names and arithmetic; `if`, a block, a `const fn` call are refused |
| `p1b-8` | CD-55 | a `const` item's name is refused as a const generic argument ("found a type") |
| `p1b-9` | CD-29 | several definition errors are reported only when the item is used |
| `p1b-10` | CD-30 | a trait method is found by `x.f()` without the trait being in scope |
| `p1b-11` | CD-18 | two traits that give one type a function of the same name cannot be built (transpiler refusal, no GAPS row) |
| `p1b-12` | CD-56 | `v(a, gnd)` inside a function is `E0450` |
| `p1b-13` | CD-31 | `impl Nature for T` / `impl Fn for T` and a repeated generic name are accepted |
| `p1b-14` | SC-2 | §3.3.4 and §8.1.17 / H.8 disagree on what starts with `Default` |
| `p1b-15` | CD-57 | `Default::default()` (a trait function with no `self`, by the trait's path) is `P0001` under an Unswept form |
| `p1b-16` | CD-82 | small diagnostics and wording (one line each) |

Scope: `docs/spec/part_i_values.md` lines 904-1831. Probes: `probes/p1b/` (lone files `a*.msl` .. `k*.msl`,
projects `proj/` (app + util), `pk/` (package rules), `stem/`). Probe command, unless said otherwise:
`TMPDIR=<tmp> nice -n 15 taskset -c 0,1,3-11 piperine check <file>`
(`run <file> --analysis op` where a value is quoted; `check --project <dir>` for projects). All probes share the tail
`module Top() { signal n: Electrical; }` + `analog for Top { v(n, gnd) +> <expr>; }` unless shown.

## Coverage

| Section | Rules | IT | IU | RG | RN | DV | AF | SC | SS | NC |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| §3 Functions (class table, rules 0-16, 8 error rows) | 26 | 15 | 2 | 4 | 0 | 1 | 0 | 0 | 0 | 4 |
| §3.1 impl (10 rules, 2 resolutions, 4 error rows) | 16 | 15 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 |
| §3.2 Parameters and calls (17 rules, 1 resolution, 6 error rows) | 24 | 17 | 1 | 0 | 0 | 2 | 1 | 0 | 1 | 2 |
| §3.3 Uncertainty and absence (9 rules + the `Default::default()` form) | 10 | 5 | 1 | 0 | 1 | 0 | 0 | 1 | 0 | 2 |
| §3.4 Files and imports (16 rules, 3 error rows) | 19 | 17 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 1 |
| §3.5 Crates (11 rules, 1 error row) | 12 | 10 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| §3.6 Packages (14 rules, 7 error rows) | 21 | 19 | 1 | 0 | 0 | 1 | 0 | 0 | 0 | 0 |
| §3.7 Traits (13 rules, 1 split, E0187 row) | 15 | 10 | 0 | 0 | 1 | 1 | 3 | 0 | 0 | 0 |
| §3.8 Generics and bounds (10 rules) | 10 | 6 | 1 | 0 | 0 | 1 | 2 | 0 | 0 | 0 |
| §3.9 Constants (7 rules, E0188 row) | 8 | 3 | 0 | 0 | 0 | 1 | 4 | 0 | 0 | 0 |
| Total | 161 | 117 | 7 | 4 | 2 | 7 | 11 | 2 | 1 | 10 |

(One row of the TSV per rule; a rule with a finding carries the finding's class even when its main path is held.)
