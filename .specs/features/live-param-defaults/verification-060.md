# Verdict on `v060/live-param-defaults` (faf695660), joined with 0.5.1

Judge: an agent that wrote none of it. Base of comparison: `main` b064c8bd1 (0.5.1). Nothing was repaired. Every measure: three
processors, other lanes on the machine (load 10 to 16 on 12 threads); the comparisons of time are between two builds of the same kind.

| Item | Verdict |
| ---- | ------- |
| 1. What merged without a conflict | **FAIL**: nothing of 0.5.0/0.5.1 was lost, and the conformance suite is red (2 tests) |
| 2. The rule | **FAIL**: one silent wrong value, which 0.5.1 gives right (F1); every other case holds |
| 3. The two choices of reading | first: the spec supports the reading `join.md` says, and the build does the other; second: **PASS** |
| 4. Cost | **PASS** for a real design; a long chain of defaults in one module grows with the square (F3, item 5) |
| 5. The session target | **FAIL** on one test (1.1 s became 127 s); the target as a whole was as slow before |

## 1. What merged without a conflict: FAIL

No file of `main` is missing and no source line of 0.5.0/0.5.1 came back older: the whole difference to `main` was read, and every line
it takes away is replaced by the feature. No test of `main` is gone; the assertions changed are the re-pins the design lists. No
L-number and no MD-number is used twice. Passing here: `piperine-repository-guards`, `piperine-ir`, `piperine-plan`,
`piperine-language` (3 449 tests), `host::live_defaults` (22), `piperine-api --lib` (290), its `session` (749), `piperine-transpile --test print` (59), the two command line tests of the feature, the Book (506).

**F2. `piperine-conformance` is red, and `join.md` does not say it was not run.** `cargo test -p piperine-conformance --no-fail-fast`, 150 pass, 2 fail:

- `ledger::every_row_is_fresh_and_proven`: eight rules were reworded and their rows were not read again: `23.1/6`, `23.1/8`
  (`library_2.tsv`), `8.1.2`, `8.1.16`, `8.1.17`, `note 8.1/4`, `8.1.23`, `8.2.8` (`structure.tsv`).
- `ledger::every_finding_is_closed_or_owned`: GAPS L126 no longer names `live-param-defaults` as its owner, and the ledger's finding 61 does.

No case of the suite gives another result: what is red is the book-keeping.

Small: three census rows of `uncited_tests.tsv` (`a_live_default_of_another_type_is_named` and the two of `text`) compare with tests of the
rider that was left out (`a_live_start_…`, `a_carrier_that_starts_…`). `tasks.md` has no box ticked and the specification's table says
"Pending" for all 19 requirements.

## 2. The rule

Each case was run three ways: a `set` on an open session, the same values as request params, and the source with the values written in.
Compared: every param of the metadata and every cell, as the shortest text that reads back (bit for bit).

**F1, FAIL. A part of a composite param given together with a param its default reads keeps the other parts at the old value. Silent, and a
regression: 0.5.1 gives the right number.**

```msl
struct P { a: f64, b: f64 }
module R(a: Electrical) { r: f64 = 2.0; p: P = P { a: r, b: 2.0 * r }; g: f64 = p.a + 10.0 * p.b; }
analog for R { i(a, gnd) +> v(a, gnd) * g; }
module Top() { signal x: Electrical; let u = R(x); }
analog for Top { i(x, gnd) +> -1.0; }
```

`piperine run bench.msl --top Top --analysis op --param u.r=5.5 --param u.p.a=7.0 --print x --print u.r --print u.g`

| | `u.p.b` | `u.g` | `x` |
| - | - | - | - |
| 0.5.1, and the source with the values written in | 11 | 117 | 8.547e-3 |
| the join | **4** (twice the `r` that never stood) | **47** | **2.128e-2** |

In either order of the two `--param`; the same for an element of an array (`t[0]` of `t = [r, r * 2.0]`), for a param the parent feeds
(`k` with `u.p.a`), beside a structural param that elaborates anew, and in a sweep of `r` and `p.a`. In a session, `set r` and then
`set p.a` gives the right 117: so the one write of §23.1 rule 6 and §8.1.23 ("given together … are written together") gives another
result than the two. Cause: `HostWrite::give` puts each given value in its working table with nothing derived from it, and the bytes of the
part's param are taken from that table, whose `p` is still the one of the old `r`.

To decide with it: a sweep of `r` with `p.a` in the request holds `p.b` at 4 for every `r`. That follows from A4 if a part given makes the
whole param the host's, and the specification does not say that it does.

**Holds, identical in the three ways** (where the design refuses a `set` on an open session by name, the other two are compared)**:** a diamond; the middle of a chain given; an alias that gives the source, one that gives the
middle; instances made by generation, one of them or the param that feeds all; 401 instances; a const generic and a generic law;
a struct's field, a struct and an array as the default; an enum and a `match` on it; an `Option` whose default changes variant; a value equal
to the default (it stays when the source moves); `u8`, `i8`, `UInt<12>`, `f32`, `u64`, `i128` with their wrapping; a default through a
function with a loop, a block with a `let`; a required param; a default that fails at the module's own values and not at the placement's;
a module with a result; a template's inner param; a child fed by a default; two instances of a module with different values;
a transient of a clock whose period is a default, with an RC; the temperature beside defaults; a digital counter.

One difference that is none of the feature's: the metadata shows a `u64` over 2^53 that the source gives rounded (…712 for …715) in both versions; what runs is exact.

**During a run:** sets given out of time order, and the same made at pauses (`now`): the same rows. A `set` of the middle ends its following, and a `now` before a later timed one is followed
up to that one. A `where` broken only by two timed sets together is refused when the second is given, naming both.

**`where`:** of the param, of a later default, of the module: `E0802` with the values that failed, nothing written. A default that panics
(division by zero, an index outside) is `E0802`.

**Batches:** both ends of a chain varied, the middle and the source in either order, then the source alone: each point starts from the
elaborated values. Monte Carlo of the source, of source and middle, of `R::r` with `R::c`: the rest follows each draw. A param drawn
with its source is drawn around its value in the design, not around what the drawn source would give it.

**Gradients:** eleven `sens` entries agree with central differences of cold runs to 1e-6 or better, among them through a placement, an alias, a module with a
result, a composite, and with the middle given by the host. What has none is refused by name (`E0809`).

**No stale read found:** a value the parent took from the child, through a `pub let`, two of them, a grandchild, one of an array, a
function, a reaction: the `set` of the source is `E0803` with the reader's name; the other instances of the array are still taken. Where the
parent's own param feeds the child, its read follows.

Not run: the Python tests of the feature (`maturin` is not installed here), the optimizer. There is no host action that takes a `set` back (R12).

## 3. The two choices of reading

**First: "a default of a param that is structural only by its variant fixes only the variant of what it reads (one rule with every other
position)". The specification supports it, and the build does not do it.** §8.1.2: a param "is structural by the part that is read", what the
variant carries "stays a value of the run", and `if k { Some(w) } else { Some(w * 2.0) }` makes "`k` structural and not `w`". On the join:

```msl
module R(a: Electrical) { w: f64 = 2.0; p: f64? = Some(w); }     // only `p.is_some()` chooses structure
```

`p` is listed by its variant and `w` **whole**: `set w` is `E0803`. Written at a placement, `R(x) { p: Some(o) }`, `o` is free and its `set` is
taken. The same for `p = o`, `o.map(..)`, `(w > 1.0).then_some(w)` and the `if k` of the specification's own text. Cause:
`add_keys_that_feed_keys` (`structural.rs`) adds what the default of a key reads as `ParamPart::Whole`; the checker tells the two apart.
It is a refusal by name, no wrong value, and 0.5.1 refused it too: a claim that is not so, and a rule not reached.

**Second: a param read by the default of an initial key is an initial key too. Supported, word for word** (the amendment after §8.1.2): it "may be
swept by a `Dc` analysis and `set` during a run; neither commits the initial value again", and a `set` between the elaboration and the start
"is refused with `E0803`". All four were run: the sweep of `r` with `g = 1 / r` and `signal q = g` holds `q` at the first point's value, as the same
design with no default between does. 0.5.1 refused that sweep.

Not new, seen on the way: a param handed straight to an optional param read by its variant (`R(x) { p: o }`) is refused before the run
with "an initial value reads `Top.o`", and no initial value does.

## 4. Cost: PASS

Release builds of the command line (LTO off in both), cold cache but for the runtime, the same results in both.

| Design | 0.5.1 cold | join cold | run again, 0.5.1 / join | Rust, kB |
| ------ | ---------- | --------- | ----------------------- | -------- |
| board, 500 parts of 12 kinds, 8 derived defaults each, values of their own | **77.8 s** | **4.4 s** | 1.39 / 1.01 s | 2 927 / 263 |
| the same, every part at its defaults | 4.5 s | 4.7 s | 0.85 / 0.83 s | 241 / 265 |
| 20 inverters of `Bsim4`, `wp = wn * 2.5` | 28.1 s | 31.7 s | 2.86 / 3.50 s | 1 829 / 1 829 |
| the same with no derived default | 28.6 s | 28.9 s | 3.55 / 3.50 s | same source, byte for byte |
| 2 000 counters with derived defaults | 5.0 s | 4.5 s | 3.00 / 2.94 s | 46 / 30 |
| the same with none | 4.3 s | 3.9 s | 3.12 / 2.68 s | same source, byte for byte |
| 100 modules of 20 chained defaults | 24.8 s | 32.1 s | 1.19 / 1.21 s | 890 / 1 253 |
| a chain of 50, 250, 500 | 1.1, 1.2, 1.5 s | 1.4, 2.1, 3.6 s | the same | |
| a chain of 2 000 | 1.7 s | 14.0 s | 0.41 / 0.67 s | 281 / 632 |

- A real design does not feel it, and a board gains: 0.5.1 made one body for each set of values of a param that a default reads, and the join makes one.
- The price is about 4 to 6 ms of `rustc` for each **different** default in the source, once, whatever the number of instances, and is
  `rustc`'s. Before it, the work grows with the square of the defaults of **one** module: nothing at 500, about 2 s at 2 000, a minute at 10 000 (F3).
- The models of the standard library declare no default over another param, so `Bsim4` pays nothing by itself. The 3.6 s of the inverters with
  one default are noise: two more pairs gave 19.3 and 28.4 s for 0.5.1, 29.2 and 24.8 s for the join (the sources differ by 0.3 kB).
- Should it ever matter: the function of a default is given every param of the instance, so `p7 + 1.0` and `p8 + 1.0` are two functions. Given only what
  it reads, a whole chain would be one.

## 5. The session target

`cargo test -p piperine-api --test session` from an empty compile cache, three processors, time of the tests alone (the build of the target is apart):

| | 0.5.1 | join |
| - | ----- | ---- |
| cold | 746 pass, **1 147 s** | 749 pass, **1 091 s** |
| warm | 262 s | 441 s and 311 s, two runs |

**As a whole it was so: the feature does not make a cold run slower.** A warm one is longer by F3; the rest of the
difference did not repeat on the same tests from one run to the next, so it is the machine. The three greatest causes, in the 0.5.1 run:

1. **About 1 540 libraries are compiled for 746 tests.** Of the 3 440 processor seconds the run was given at most, the test process used about 950; most of
   the rest is `rustc` and the linker, near 1.6 s a library.
2. **`bound_dispatch` alone is 27 % of the test time** (933 of 3 430 s; the join 807 of 3 179): `assert_in_every_position` builds four designs for each expression, and is written at 75 places,
   some in a loop. `assert_rows_in_every_position`, beside it, holds many expressions in two designs.
3. **The front end in a build without optimization**: those 950 s, half of them (503 s) there with a full cache too. With the largest models in it, `gradient_corners::the_large_models_keep_their_numbers` (74 s) and
   `small_threads` (111 s) are the longest single things.

**F3, FAIL. One test is about a hundred times slower by the feature:** `small_threads::a_chain_of_ten_thousand_params_compiles_from_a_small_thread`, 1.1 s on 0.5.1 (1.5 s warm),
**126.6 s** on the join (151.9 and 88.7 s warm), now the longest of the target. It passes, so nothing says so. `join.md` measured such a chain with `check`, which does not elaborate the
top and shows nothing (1.9 s and 1.7 s here). `info`, in release:

| defaults in one module | 500 | 1 000 | 2 000 | 5 000 | 10 000 |
| - | - | - | - | - | - |
| 0.5.1 | 0.37 s | 0.38 s | 0.48 s | 1.10 s | 2.17 s |
| join | 0.36 s | 0.53 s | 0.94 s | 5.22 s | 13.32 s |

Three loops go over every param of the instance for each default, seen by sampling the process: `ParamWays::derive` (`piperine-plan/src/gradient.rs:147`),
`Derivation::binding` (`piperine-plan/src/derive.rs:126`) and, the greatest, `DerivePrinter::function` (`piperine-transpile/src/print/derive.rs:79` to 88), which makes the Rust name of
every param for every function: near a minute of a `run` of 10 000 in release. Each needs only the params the default reads.


## Done against claimed

The 19 requirements: 18 hold. LPD-04 and LPD-07 hold for whole params and not for a part of one (F1): LPD-04 ("every printed signal SHALL equal that of a
session opened with the request param") is counted as not met.

Claims of `join.md` that are not so: "a default of a param that is structural only by its variant fixes only the variant of what it reads" (item 3); "`check`, a chain of
10 000 defaults, 1.1 s to 1.4 s" as the cost of a chain (F3). What it says of `Bsim4`, of a placement of many params and of the chain of 2 000 is what was found here.

## To repeat

- Conformance: `cargo test -p piperine-conformance --no-fail-fast`.
- F1: the design and the command of item 2; `main` prints `Top.u.g 1.170000e2`.
- F3: `cargo test -p piperine-api --test session ten_thousand_params`, on `main` and here.
- Item 3: the module `R` above with `analog for R { if p.is_some() { v(a, gnd) +> p.unwrap_or(0.0); } else { i(a, gnd) +> v(a, gnd); } }`, then `Session::set("Top.u.w", …)`.
- Item 4: a module with eight defaults over `r`, `w`, `l`, placed 500 times with values of its own; `piperine run` with an empty `PIPERINE_CACHE_DIR`.

# Second judgement, on 6da7c7903

2027-01-02, the same judge, only what the first one failed. Release build of the command line and development builds of the tests, beside
another lane's gate (load 10 to 14). The branch stands on 0.5.1.

| Item | Verdict |
| ---- | ------- |
| F1, a part of a composite given with the param its default reads | **PASS** |
| F2, the conformance ledger | **PASS**: 152 of 152, the ledger's unit tests 67 of 67 |
| F3, a chain of 10 000 defaults | **PASS**: the work grows with what is read |
| Reading 1 (a default structural by its variant) | **PASS**: the text now says what the build does |

LPD-04 and LPD-07 hold; with them all 19 requirements. Left: one sentence of the specification (below).

**F1.** The design of the first verdict gives 117 and 8.547e-3 V in either order of the two `--param`, in a sweep of `r` with the part in the
request (117, 127) and in a sweep of both, either axis first. Beyond the lane's tests, against a model written apart, on a
design with a nested struct, an array of structs, an enum of three variants, an `Option` of a struct, a struct of mixed widths, a composite
whose default reads another composite, and a child fed by both; one instance by its own `r`, one by the top's param:

- 1 000 random `set`s over 40 sessions, every param compared after each one and the operating point at the end: none differs. 39 gave a part of a variant
  not held at that moment; each stood when its variant came back.
- 150 sessions opened with one to seven random values in random order, some given twice: none differs.
- 60 transients with up to seven writes, `r` at times given out of order and parts before the run: every cell of every row is right. A part at a later time is
  refused by name (`E0806`), as before.
- Beside a structural param that elaborates anew, also swept; through a parent's param, also swept; a Monte Carlo of `r` with the part held; the
  gradient to `r` with the part held (-1.461027e-3, closed form -1.461027e-3): right.

**F3.** `info`, release: 0.32, 0.63, 1.42 and 2.90 s for 500, 2 000, 5 000 and 10 000 defaults (the first verdict: 0.36, 0.94, 5.22, 13.32). The test of 10 000 alone takes 2.2 s, where it took 126.6. A cold `run` of 2 000 takes 11.6 s (14.0), which is `rustc`'s. Its guard counts
the params visited and no time, so it does not depend on the machine.

**Nothing weakened.** `bound_dispatch` puts many expressions in one design for each order of its items, where it made four for each: the same
positions, orders and expected values.

Green here besides: `small_threads` and `bound_dispatch` (121), the gradient tests of `session` (44), `host live_` (32), `piperine-plan`, `piperine-transpile --test print`
(59), the repository guards, the `info` and default tests of the command line (13). Not run: the whole `session` target, Python, the Book.

**To correct in the text.** §8.1.17 still says "A param the host gave, before the run or by a `set`, no longer holds its default", and §8.1.23 now says that
a composite given by parts does. §8.1.17 should say "a param the host gave whole".

**Seen.**
- `small_threads::a_chain_of_ten_thousand_lets_compiles_from_a_small_thread` takes 70 s alone. This feature does not touch `let`s; it was not compared with 0.5.1.
- `vary` takes no part of a composite (`u.p.a`: `E0801`, "no instance of that path"), while `sweeps` does. The sentence does not say why.
- L126 is not judged: it is not built here, and GAPS names its owner.
- Joining with 0.5.2 conflicts in `STATE.md`, `CHANGELOG.md`, the two lists of `code-clarity`, `info.rs` of the command line tests and `library_2.tsv`, all
  texts, tests and lists. The fingerprints of `23.1/*` have to be taken again after it.
