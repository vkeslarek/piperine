# Live Param Defaults Specification

**Approved**: not approved yet. The product decision is the user's of 2026-11-24 ("ROADMAP `live-param-defaults` is option 2", `.specs/features/generics/tasks-d.md`, fix round 7); the rules below that go beyond that sentence are planner defaults, listed under "Assumptions & Open Questions" and marked **PARA REVISÃO**.

## Problem Statement

A param default may read the params declared before it (`g: f64 = 1.0 / r`, §8.1.16). The default is folded once, when the design is elaborated, so a host `set` of `r` would leave `g` at its old value. On 2026-11-24 the user chose option 1 as the stop-gap ("Vamos ficar com opção 1", `docs/spec/part_iii_structure.md`, resolution of §8.1.2): every param a later default reads is structural, and a `set` of it is `E0803`. The cost was written down the same day (`.specs/features/generics/verification-d.md`, line 259): an ordinary electrical param becomes structural, every sweep of it elaborates and compiles once per value, and the param that feeds it from the parent becomes structural too. With trunk `all-join` 7d89d69d7, `piperine info` of the first example below prints `structural true` for `Top.k`, `Top.fed.r` and `Top.fed.g`.

Option 2 is this feature: the default is recomputed when the host sets a param it reads, through the machinery that already recomputes a param a placement derives (`Params`, `Derive`, MD-69), so both params stay live.

## Goals

- [ ] A param read by the default of a later param is structural only when that later param is itself fixed at elaboration. `piperine info` of example 1 prints `structural false` for `Top.k`, `Top.fed.r`, `Top.fed.g` and `Top.both.r`.
- [ ] A host write (`--param`, a manifest param, `Session::set` now or timed, a `dc` sweep point, a batch point, an optimizer candidate) of a param gives every param that holds a default reading it the value a new elaboration with that write would give, in the same write.
- [ ] No path leaves a stale value: every case where the recomputed value cannot reach a reader is refused by name (`E0803`, `E0802`, `P0010`).
- [ ] No change to the device ABI, to `piperine_derive_3` or to either sub-solver.

## The rules, each with its example

Every example below is checked with `/var/tmp/trunk-check/piperine check` (trunk 7d89d69d7): each is accepted today; `info` shows what the feature changes.

**Example 1** (rules R1 to R5, R8):

```msl
module R(a: Electrical) {
    r: f64 = 2.0 where r > 0.0;
    g: f64 = 1.0 / r where g < 10.0;
    g2: f64 = 2.0 * g;
}
analog for R { i(a, gnd) +> v(a, gnd) * g2; }

module Top() {
    k: f64 = 4.0;
    signal x: Electrical;
    let fed = R(x) { r: k };
    let own = R(x) { g: 0.25 };
    let both = R(x);
}
analog for Top { i(x, gnd) +> -1.0; }
```

- **R1, what stays live.** A param read by the default of a later param is structural if and only if the later param is fixed at elaboration: it is structural by any rule of §8.1.2 (this one included, so the rule closes over a chain), or it is of an elaboration-value type (§8.1.19: a `str`, a module, a function type, or a composite that holds one). Here `g` and `g2` choose no structure, so `r`, `g` and `k` are not structural.
- **R2, a param holds its default.** A param of an instance *holds its default* when nothing bound it: no placement block, no alias block, no template, and no host value. Its value is then its default over the values the earlier params of the same instance hold. `Top.both.g` and `Top.fed.g` hold their default; `Top.own.g` does not (the placement wrote `0.25`).
- **R3, a default that reads a param of the parent.** A default reads only the params of its own module (§8.1.16), so it reaches a parent's param through a placement: `Top.fed.r` is `k`, and `Top.fed.g` is `1.0 / r`. `set Top.k = 8` writes `Top.fed.r = 8`, `Top.fed.g = 0.125` and `Top.fed.g2 = 0.25` in one write. The order is fixed: an instance before its children, and inside an instance the params a placement gives, then the params that hold their default, in declaration order.
- **R4, a chain.** `g2` reads `g`, which reads `r`. `set Top.both.r = 4` writes `r = 4`, `g = 0.25`, `g2 = 0.5`, each read from the values already recomputed.
- **R5, an explicit value is never overwritten.** A param the author bound does not hold its default: `set Top.own.r = 4` leaves `Top.own.g` at `0.25`, and `Top.own.g2` at `0.5`. A param the host gave (as a request param before the run, or by a `set`) stops holding its default from that write on, until the session ends: after `set Top.both.g = 1.0`, `set Top.both.r = 4` leaves `g` at `1.0`, and `g2`, which still holds its default, stays `2.0`. Params given in one write are judged as one: `r = 4` and `g = 1.0` given together leave `g = 1.0`, in either order. Unlike a param a placement derives from an expression (refused, `E0802`: "set that param instead"), a param that holds its default may be set: the default is what stands when nothing else was given (§8.1.17).
- **R5a, a part given is that part alone.** Amended 2027-01-02 (verdict of `verification-060.md`, F1; PARA REVISÃO). With `p: P = P { a: r, b: 2.0 * r }`, giving `p.a = 7` and `r = 5.5` gives `p = { 7, 11 }`, in one write or two, in either order, and a later `r = 6` gives `{ 7, 12 }`. The same for an element of an array, a field at any depth and the payload of a variant, through a parent's param, and in sweeps, draws, candidates and timed sets of the params the default reads: each is the source with the values written in. A part of a variant the value does not hold stands again when the value holds it. A param given whole follows its default no longer. This replaces "a param the host gave stops holding its default" for a composite param given by parts.
- **R8, a `where` the recomputed value breaks.** `set Top.both.r = 0.05` would give `g = 20`, and `g < 10.0` is false: the write is refused with `E0802`, the message names `Top.both.r`, its value and the `where` of `g`, and nothing is written: `r`, `g` and `g2` are what they were (§23.1 rule 6). A timed `set` that would break it is refused when it is scheduled, as a timed `set` of a param a placement derives from is today.

**Example 2** (rule R6, a default that reaches a structural use):

```msl
module Bank(a: Electrical) {
    k: i32 = 2;
    n: i32 = 2 * k;
    signal taps: [Electrical; n];
}
analog for Bank { i(a, gnd) +> v(a, gnd); }

module Top() {
    signal x: Electrical;
    let b = Bank(x);
}
analog for Top { i(x, gnd) +> -1.0; }
```

- **R6.** `n` is an array length, so `n` is structural, and by R1 so is `k`. `set Top.b.k = 3` during a run is `E0803` naming `Top.b.k`; given as a request param before `open` it elaborates anew and `n` is 6, as today. Nothing changes for this design.

**Example 3** (rule R7, a reader that took the value at elaboration):

```msl
module R(a: Electrical) {
    pub r: f64 = 2.0;
    pub g: f64 = 1.0 / r;
}
analog for R { i(a, gnd) +> v(a, gnd) * g; }

module Top() {
    signal x: Electrical;
    let u = R(x);
}
analog for Top { i(x, gnd) +> -1.0 * u.g; }
```

- **R7.** `Top` reads `u.g`, a default param of its child, and takes it at its value at elaboration (§8.2.8). A write of `Top.u.g` after the session opened is already `E0803` naming the reader `Top`. A write of `Top.u.r` would move `u.g` in the child and not in the reader, so it is `E0803` naming the reader as well. Before `open`, a request param of either reaches every reader.

**Example 4** (a default over a default, of another type):

```msl
enum Mode { Fast, Slow }
module Stage(a: Electrical) {
    r: f64 = 2.0;
    label: str = "stage";
    mode: Mode = if r > 1.0 { Mode::Fast } else { Mode::Slow };
    gain: f64 = match mode { Mode::Fast => 2.0 / r, Mode::Slow => 1.0 / r };
}
analog for Stage { i(a, gnd) +> v(a, gnd) * gain; }
module Top() { signal x: Electrical; let s = Stage(x); }
analog for Top { i(x, gnd) +> -1.0; }
```

- `mode` and `gain` choose no structure: `r` and `mode` stop being structural. `set Top.s.r = 0.5` writes `mode = Slow` and `gain = 2.0`. `label` is a `str`, fixed at elaboration as today.

**Example 5** (a module with a result; done already):

```msl
module Scale(x: f64) -> f64 {
    r: f64 = 2.0;
    g: f64 = 1.0 / r;
    x * g
}
module Top() {
    k: f64 = 4.0;
    signal a: Electrical;
    let y = Scale(v(a, gnd)) { r: k };
}
analog for Top { i(a, gnd) +> y - 1.0; }
```

- The params of `Top.y` are fixed at elaboration (§8.3, a `set` of one is `E0803`) and the host moves them through `Top.k`. Trunk already prints `Top.k structural false`: the default `g` is lowered in the placer's code over `k` (`DeferredParam::Default`, `crates/piperine-language/src/elaboration/structure/reach/placement_params.rs:119`). This feature adds no code here and pins it with a run.

**The other host paths:**

- **R9, a warm session.** A session that has run and is set again follows the same rules: the table of the session holds which params the host gave (`Params::host_set`), and nothing else is remembered.
- **R10, a sweep point, a draw, a candidate.** Each point is one write and goes through R3 to R8. A `dc` sweep of `Top.both.r` gives, at each point, the columns a cold run with `--param both.r=<v>` gives; the sweep no longer needs one elaboration per value. A point of a batch opens from the elaborated values, so a param one point gave is not host-given in the next.
- **R11, a gradient.** `sens` differentiates by a finite difference that writes one param of one instance. `wrt` of a param from which another derives is refused today with `P0010` naming the derived params (`crates/piperine-api/src/session.rs:725`); a param that holds a default reading the `wrt` param is named the same way. The feature `gradients` (spec only, not built) owns the derivative through a derived param.
- **R12, `clear` or reset of a `set`.** The host has no such action today, in `docs/spec/part_viii_host.md` or in `piperine-api`, and this feature adds none: a param the host gave stays host-given until the session ends, and its origin in the metadata is `host`. A new session starts from the elaborated values. When a session binds its circuit again (`Session::never_ran`, a continuation, an analysis at a transient's last instant) it writes the table as it stands, so a recomputed default is never lost.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| A host action that returns a param to its default (`clear`) | New host surface in Rust, Python, the CLI and §23; a product decision (open question Q1) |
| The derivative through a derived or defaulted param | Owned by `gradients`; refused by name here (R11) |
| A default of a param of an elaboration-value type, live | Such a param has no pin and is fixed at elaboration (§8.1.19); R1 keeps its readers structural |
| Params of an instance of a module with a result, settable | §8.3 fixes them at elaboration; they move through the placer's param (example 5) |
| The Book | It names only generation, an array length and a const generic argument as what makes a param structural (`docs/book/content.html:2411`), which stays true |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Option 2 over option 1 | Build it | user, 2026-11-24: "ROADMAP `live-param-defaults` is option 2" | y |
| Q1: a `clear` of a host `set` | None is added; host-given until the session ends (R12) | No such action exists; adding one is new surface | n - PARA REVISÃO |
| Q2: a host `set` of a param that holds its default | Allowed, and the param becomes host-given (R5) | §8.1.17: the host is the last binder; a default is not a binding of the author | n - PARA REVISÃO |
| Q3: `sens` over a param with dependants | Refused, `P0010`, naming them (R11) | Same rule as a placement-derived param today; a silent partial derivative is the alternative | n - PARA REVISÃO |
| Q4: a write of a param whose defaulted dependant a parent took at elaboration | `E0803` naming the reader (R7) | §8.2.8 already refuses the write of the dependant itself | n - PARA REVISÃO |
| Q5: the amendments to `docs/spec/` (design.md, "Amendments") are applied by task T19 with the mark PARA REVISÃO | Applied when the coordinator dispatches T19 | The guard `POSITIONS` against Appendix B.2.1 fails until row 7 changes; the user's ruling of 2026-11-24 covers the direction | n - PARA REVISÃO |
| The value `BodyParam::default` holds for a live default | The constant it folds to over the defaults of the params before it; `None` when one of them has none | It is what stands when nothing binds any of them | n - planner |
| One derive function per expression, not per instance | Built here | A module with a live default placed 100 000 times would print 100 000 functions | n - planner |

**Open questions:** Q1 to Q5 above, each with the default this plan builds on. None blocks the build.

---

## User Stories

### P1: A param read by a default stays live ⭐ MVP

**User Story**: As a designer, I want to set or sweep `r` on a compiled design when `g: f64 = 1.0 / r` reads it, so that an ordinary electrical param does not cost an elaboration per value.

**Why P1**: It is the feature.

**Acceptance Criteria**:

1. WHEN a module declares `r: f64 = 2.0; g: f64 = 1.0 / r;` and neither chooses structure THEN the elaborator SHALL mark neither `r` nor `g` structural in the IR (LPD-01)
2. WHEN example 1 is elaborated THEN the system SHALL mark `Top.k`, `Top.fed.r`, `Top.fed.g` and `Top.both.r` not structural, where trunk marks each structural (LPD-01)
3. WHEN the later param is structural (example 2) THEN the checker and the elaborator SHALL both mark the param its default reads structural (LPD-02)
4. WHEN the later param is of an elaboration-value type THEN the system SHALL mark the params its default reads structural (LPD-02)
5. WHEN a default reads a structural param and a param that is not THEN the system SHALL fold the structural one per body and keep the other live (LPD-02)
6. WHEN a session of example 1 sets `Top.both.r = 4` THEN the system SHALL write `Top.both.g = 0.25` and `Top.both.g2 = 0.5` in the same write (LPD-03)
7. WHEN a session of example 1 sets `Top.k = 8` THEN the system SHALL write `Top.fed.r = 8`, `Top.fed.g = 0.125` and `Top.fed.g2 = 0.25` in the same write (LPD-03)
8. WHEN `r` is set to `v` on a session and an operating point is solved THEN every printed signal SHALL equal that of a session opened with the request param `r = v` (LPD-04)
9. WHEN a session of example 4 sets `Top.s.r = 0.5` THEN the system SHALL write `mode = Slow` and `gain = 2.0` (LPD-03)
10. The system SHALL print one derive function for each distinct default or placement expression of a body, whatever the number of instances (LPD-05)
11. The system SHALL keep the symbol `piperine_derive_3` and its signature (LPD-05)
12. WHEN a design has no default that reads a live param THEN its printed IR and its generated source SHALL be byte for byte what trunk prints (LPD-06)

**Independent Test**: `piperine info` of example 1 prints `structural false` for the four params; a session `set` of `both.r` followed by `op` gives the node voltage of a cold run with that `r`.

---

### P1: An explicit value is never overwritten ⭐ MVP

**User Story**: As a designer, I want a `g` I bound, in the source or from the host, to stay what I gave, whatever `r` becomes.

**Why P1**: Without it the feature writes over the author.

**Acceptance Criteria**:

1. WHEN a placement, an alias block or a template binds `g` and the host sets `r` THEN the system SHALL leave `g` as bound (LPD-07)
2. WHEN the host has set `g` and then sets `r` THEN the system SHALL leave `g` at the host's value and recompute `g2` from it only if `g2` reads a changed param (LPD-07)
3. WHEN `r` and `g` are given in one write THEN the system SHALL leave `g` at the given value, in either order of the two (LPD-07)
4. WHEN `g` is given as a request param before `open` THEN the system SHALL treat it as host-given for the whole session (LPD-07)
5. WHEN the host sets a param that holds its default THEN the system SHALL accept the write and report the param's origin as `host` (LPD-08)
6. WHILE a param holds its default the metadata SHALL report its origin as `default` and its value as the one the run uses (LPD-08)

**Independent Test**: on example 1, `set own.r = 4` leaves `own.g = 0.25`; `set both.g = 1` then `set both.r = 4` leaves `both.g = 1`.

---

### P1: No stale value ⭐ MVP

**User Story**: As a designer, I want every case the recomputed value cannot reach to be an error that names the param, never a run on the old value.

**Why P1**: The reason option 1 was chosen was exactness; option 2 must keep it.

**Acceptance Criteria**:

1. IF a `set` of `r` makes the `where` of a param that holds a default reading it false THEN the system SHALL refuse the write with `E0802` naming the set param, its value and that `where`, and SHALL write nothing (LPD-09)
2. IF a timed `set` would do the same at its time THEN the system SHALL refuse it with `E0802` when it is scheduled (LPD-09)
3. IF a `set` during a run names a param that R1 leaves structural (example 2, `Top.b.k`) THEN the system SHALL refuse it with `E0803` naming the param (LPD-10)
4. IF a `set` after `open` names a param read by the default of a param a reader took at elaboration (example 3, `Top.u.r`) THEN the system SHALL refuse it with `E0803` naming the reader (LPD-11)
5. WHEN `sens` names in `wrt` a param that a default of a param holding it reads THEN the derivative SHALL be the whole one, through the default (LPD-12). Amended 2026-12-25: `sens` gives the derivatives of `gradients` since the trunk's `46ee4c164`, so the refusal of Q3 (`P0010`) lost its reason (PARA REVISÃO)
6. IF a design that was not compiled is asked for a param that holds a default reading a request param THEN the system SHALL refuse with `E0802` naming that param, as for a placement-derived one (LPD-13)
7. WHEN the IR lists a live default whose expression reads a later param, a carrier, a node, a probe or the environment THEN `Ir::check` SHALL report it (LPD-14)

**Independent Test**: each refusal by its code and the names in its message.

---

### P2: Sweeps, draws, candidates and warm sessions

**User Story**: As a designer running a batch, I want each point to behave as a cold run with its values.

**Why P2**: The paths reuse the P1 write; they need their own proofs.

**Acceptance Criteria**:

1. WHEN a `dc` run sweeps `both.r` THEN each point's columns SHALL equal those of an `op` run with the request param `both.r` at that value (LPD-15)
2. WHEN a `dc` sweep of `both.r` runs THEN the system SHALL elaborate and compile once (LPD-15)
3. WHEN a batch has a point that gives `both.g` and a later point that gives only `both.r` THEN the later point SHALL hold `both.g = 1.0 / both.r` (LPD-16)
4. WHEN timed `set`s of `r` at 0.5 us and of `g` at 1 us are scheduled, and a `set` of `r` at 1.5 us THEN `g` SHALL follow `r` at 0.5 us and SHALL keep the host's value at 1.5 us (LPD-17)
5. WHEN a session that has run is set again THEN the system SHALL apply the same rules over the session's table (LPD-17)
6. WHEN an analysis at a transient's last instant sweeps `both.r` and ends THEN `both.g` and `both.g2` SHALL hold the values they had before it (LPD-18)
7. WHEN example 5 runs with `--param k=8` THEN the result SHALL be that of `g = 0.125` (LPD-19)

**Independent Test**: a `dc` sweep table compared row by row with cold `op` runs.

---

## Edge Cases

- WHEN a module with a live default is generic THEN each instance's default SHALL be lowered under that instance's arguments (LPD-03).
- WHEN the top module itself has a live default and a request param sets the param it reads THEN the default SHALL be recomputed by the write before the run (LPD-04).
- WHEN a param of a composite type (a struct, an array, an `Option`) holds a default over a live param THEN it SHALL be recomputed as its whole value (LPD-03).
- IF a default reads the param itself or a later one THEN the system SHALL report `E0321`, as today (LPD-02).
- WHEN a param is left out and its type is `Omittable` with no written default THEN it SHALL hold `omitted()` and follow nothing (LPD-07).

**Implicit-requirement dimensions:** input validation: `where` (LPD-09), `Ir::check` (LPD-14). Failure states: a refused write changes nothing (LPD-09). Idempotency: a `set` of the value already held writes nothing new (`changes_together` drops an unchanged derived param, kept). Concurrency and ordering: R3's order (LPD-03), timed sets in time order (LPD-17). Data lifecycle: host-given until the session ends (R12). State-transition integrity: LPD-07, LPD-18. Observability: metadata (LPD-08). Auth, rate limits, external dependencies: N/A because the feature is in-process.

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| LPD-01 | P1 live | Tasks | Holds (`verification-060.md`) |
| LPD-02 | P1 live | Tasks | Holds (`verification-060.md`) |
| LPD-03 | P1 live | Tasks | Holds (`verification-060.md`) |
| LPD-04 | P1 live | Tasks | Fixed after the verdict (F1), to be judged |
| LPD-05 | P1 live | Tasks | Holds (`verification-060.md`) |
| LPD-06 | P1 live | Tasks | Holds (`verification-060.md`) |
| LPD-07 | P1 explicit | Tasks | Fixed after the verdict (F1), to be judged |
| LPD-08 | P1 explicit | Tasks | Holds (`verification-060.md`) |
| LPD-09 | P1 no stale | Tasks | Holds (`verification-060.md`) |
| LPD-10 | P1 no stale | Tasks | Holds (`verification-060.md`) |
| LPD-11 | P1 no stale | Tasks | Holds (`verification-060.md`) |
| LPD-12 | P1 no stale | Tasks | Holds (`verification-060.md`) |
| LPD-13 | P1 no stale | Tasks | Holds (`verification-060.md`) |
| LPD-14 | P1 no stale | Tasks | Holds (`verification-060.md`) |
| LPD-15 | P2 batches | Tasks | Holds (`verification-060.md`) |
| LPD-16 | P2 batches | Tasks | Holds (`verification-060.md`) |
| LPD-17 | P2 batches | Tasks | Holds (`verification-060.md`) |
| LPD-18 | P2 batches | Tasks | Holds (`verification-060.md`) |
| LPD-19 | P2 batches | Tasks | Holds (`verification-060.md`) |

**Coverage:** 19 total, 19 mapped to tasks, 0 unmapped.

---

## Sources

- `.specs/features/generics/tasks-d.md`, fix rounds 2 and 7 (2026-11-24) - option 1 built, option 2 sent to the roadmap by the user.
- `.specs/features/generics/verification-d.md:259` - the cost of option 1.
- `docs/spec/part_iii_structure.md` §8.1.2, §8.1.16, §8.1.17, §8.1.23, §8.2.8; `docs/spec/part_viii_host.md` §23.1 rules 6 and 7; `docs/spec/appendix_b_grammar.md` B.2.1 row 7 - the rules amended.
- `.specs/STATE.md` MD-69 - a host `set` recomputes what derives from it, through generated functions.
- `ROADMAP.md:106` - the row of this feature.

---

## Success Criteria

- [ ] `piperine info` of example 1 prints `structural false` for `Top.k`, `Top.fed.r`, `Top.fed.g`, `Top.both.r`, `Top.both.g`.
- [ ] A `dc` sweep of `both.r` compiles once and matches cold runs row by row.
- [ ] Every refusal of "No stale value" is proven by code and by name.
- [ ] `cargo test --workspace` and the buck stage are green with no tolerance touched.
