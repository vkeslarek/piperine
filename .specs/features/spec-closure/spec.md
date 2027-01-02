# Spec Closure Specification

**Status: Approved by the user on 2026-12-11** ("Ok, estou de acordo e aprovo. Assim que terminar, pode pausar o spice models, começar essa e tocar ela", after the review doc "spec-closure — o que muda na linguagem" and this task breakdown; the answers to the 27 questions and the amendments of 2026-12-11 are applied). **Amendment A4** (devices, operands, constants, instance multiplicity, natures by capability) was decided on 2026-12-11 by the orchestrator under the user's delegation ("Tu está no comando") and is applied here; it is recorded under "The user's amendments of 2026-12-11". Implementation in progress on `feature/spec-closure`.

This text **replaces** the spec of this feature approved on 2026-11-18 (four questions Q1 to Q4, thirteen requirements
SC-01 to SC-13). What that approval covered and what becomes of each item is in "The spec this one replaces", below.
The approval line of the old text is not carried over: it approved another document.

Written from the converged model `/var/tmp/spec-closure/rounds/model-v9.md` (nine adversarial rounds; the last critic's
verdict is SATISFACTORY, `critique-v9.md`) with that critique's listed edits applied. The design is `design.md` beside
this file. A review summary in Portuguese is `/var/tmp/spec-closure/resumo-pt.md`.

## Problem Statement

The conformance scan found 179 places where the spec, the code, the ABI document and the Book disagree (CD-1 to CD-148,
SC-1 to SC-31); the user decided each one on 2026-12-10. `GAPS.md` holds 83 open rows, and
`crates/piperine-language/src/refusal/forms.rs` refuses 522 forms the grammar derives with `P0001`, 496 of them with
no owner. The user's mandate is binding: "Tem muita coisa tentando ser jogada para os gaps. Eu não aceito isso, tem que
desenvolver e matar o máximo de coisas agora", and "Temos casos especiais demais na elaboração e na definição da
linguagem". A census counted 96 special cases in the spec and 68 in the code, in 14 clusters. Fixing the 179 one by one
would add special cases; this feature replaces the clusters with five principles and then closes every row inside
them. `spice-models` is blocked on eighteen of these forms today.

## Goals

- [ ] The language is stated by five principles, three tables and eleven listed exceptions; the 96 spec and 68 code special cases of the census are each subsumed, kept as grammar or a definition, listed as one of the eleven, or outside (design, "Exceptions").
- [ ] Each of the 179 decisions is implemented as decided, made a spec error with a code, or removed from the language by amendment; none is deferred (Coverage).
- [ ] The 48 `GAPS.md` rows in scope are closed; the 35 outside rows each carry the roadmap feature that owns them.
- [ ] `refusal/forms.rs` ends with no `Unswept` row and no row owned by this feature; four rows stay, owned by `foreign-models`; `unswept_count.txt` reads 0.
- [ ] The eighteen needs of `spice-models` (SM-SC1 to SM-SC17 and SM-SC21) and H4 run by the end of phase 3, before the redesign of the front end.
- [ ] Every change to a program accepted on `main` c4cb78069 is listed in this spec and pinned by a test; nothing else changes outcome.
- [ ] `BUILTINS`, `CORE_NAMES`, `CARRIER_METHOD_NAMES`, `FunctionClass`, the constant evaluator, the five inliners and the hoisting rules are deleted.

## Out of Scope

The user's rule is that nothing in the language, its elaboration, `std`, the diagnostics and the core semantics is
deferred. What stays out is what belongs to another roadmap feature of v1 or later; each row keeps or is given that
owner in `GAPS.md` (PROOF-04). 35 rows.

| Feature | Reason |
| ------- | ------ |
| `host-iii`: H1, H19, H6 | `force`/`release`, waiting for an event, reads at an instant, host sequences, resumable transients: host capabilities, ordered after this feature by the user |
| `host-analyses`: H2, H14 | S-parameters, Fourier, distortion, more sweep axes; `i(<instance>)` in `transient`, `ac`, `sens` (the `pss` half of H14: `periodic-small-signal`). New analyses, not a read of a value the language defines. In `op`, `dc` and a transient, a model that names the flow in a `let` is read by SM-03 |
| `sweeps-montecarlo-optimization`: H7, L61 | Monte Carlo and optimization; one elaboration per value of a structural param after `open`. `E0803` is the spec's code today, so nothing is refused wrongly. Which params are structural (CD-65) stays in |
| `gradients`: H8 | gradients, with `E0807` to `E0809` |
| `foreign-models`: L12, L33 | `extern "C"` functions and `extern` modules, with `E0123`, `E0124`, `E0371` to `E0374` and the four refusal rows that stay |
| `lang-server`: B3 | editor tooling |
| `python-host` (PYH-16): B4 | a binding of H1 and H6, which are `host-iii` |
| `spice-models`: L100, §4.9-distortion, §4.9-port, §4.9-drive | test tooling of a test-only crate; library params of `std::spice` whose capabilities are H2 and H1 |
| none, excluded by design: §4.9-D6, §4.9-D7 | third-party device and block libraries (decisions D6, D7); the rows move to Appendix I as scope |
| `surrogate-models`: V13 | not in v1 |
| `periodic-small-signal`: V16, H15 | not in v1 |
| `device-plugins`: V17 | a bench |
| `digital-performance` follow-up: V18 | memory only; the output is correct |
| `front-end-scaling`: V19, V27, V28, V29, V30 | performance |
| `fusion-widening`: V20, V21, V22, V23, V24, V25 | fusion, after v1 |
| `cli-packages`: H10 | tooling |
| `extern "C" fn` with `#[derivative]`, `extern` modules | moved out with L12 and L33 |
| `tasks.md` of this feature | not written until the user approves this spec and the design |

---

## Assumptions & Open Questions

Defaults taken where a source settles the point, or where the orchestrator resolved an ambiguous decision in the brief.
A product decision that is the user's is not here: it is in "Open questions for the user".

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| An empty "Decisão" in the decisions doc | It takes the entry's recommendation (25 entries: CD-142, SC-8 to SC-31) | The user's rule, recorded in `decisions.md` | y - user (rule) |
| A recommendation staged "refuse now, implement later" (CD-2, 11, 14, 15, 51, 54, 108, SC-5) | The implementing option; the interim refusal is dropped | The user on CD-77: "Implementar TUDO. Sem GAPS." | y - user (CD-77) |
| Scope boundary | The language, its elaboration, `std`, diagnostics and core semantics are in; the host capabilities H1, H2, H6, H7, H8, H19 and L12, L33, V22, V23, H15 are out | Orchestrator's decisions after rounds 1 and 2 (`BRIEF.md`) | n - orchestrator |
| H4 moves in | The host reads an operating-point variable by path (SM-03) | It blocks every device's reported-quantity proof; it is a read of a value the language defines | n - orchestrator |
| T2's "no `= expr`" column | Stated per drive, with the three exemptions the spec keeps: an undelayed definition needs none (§3.3.4), a module with no drive of a resolved carrier gives none (§5.2.3), an `Option<T>` param is `None` (§8.1.17) | `critique-v9` minor 1: the model's cell abbreviated three rules; read literally it refuses programs that run (probes `t1.msl`, `rs1.msl`, `t3.msl`) | n - critic v9, applied |
| Who gives a param its value | The last of default, alias, placement, host | §21 rule 11; the model's cell had "the placement's block, else an alias, else the host" | n - critic v9, applied |
| A top `in` port with `= value` and a host value | `= value`, else the host's value, else `Default`, else `E0187` | §23.1 rule 9, unchanged | n - critic v9, applied |
| `E0605` | Fields of the same name have the same type at every site; sites with disjoint field names are legal | §19 rule 12 and the `E0605` row; the model said "agree on its fields" | n - critic v9, applied |
| "An instance has its own streams" | Struck: an instance has its path, params and items, and its records carry its path | By F4 there is no stream of an instance | n - critic v9, applied |
| The initial value of a signal with a `where` | Checked at elaboration (`E0231`); when a host `set` changes a param it reads, the first commit of the analysis is checked like any commit (`E0231`, run) | Old Q2 AC 3 asked for elaboration; the initial value is the first commit (`critique-v9` minor 8) | n - planner |
| `NamedArgumentOfConstructor` | `E0140` | P5.1 binds a constructor (`critique-v9` minor 5) | n - critic v9, applied |
| `E0210` to `E0323` for an `analysis`-stage read in an initial value | Listed among the diagnostics whose code moves | `critique-v9` minor 8 | n - critic v9, applied |
| Requirement ids | New ids by subject (`NAME-`, `ELAB-`, `EVAL-`, …); the old `SC-01` to `SC-13` are retired | They collide with the decision ids SC-1 to SC-31 | n - planner |
| Old Q3 (a negative shift panics) | Kept: `E0105` in a run, `E0104` in a required evaluation (EVAL-07) | Approved 2026-11-18; the code already does it | y - user (2026-11-18) |
| Old Q4 (stale documents) | Superseded by what was done: the LRM was deleted too; the twelve bare `VAMS x.y` citations name the edition (PROOF-03) | `gaps.md` §4.2: the files are gone; no file is left to link | n - planner |
| Names and signatures of A1 | `LogicalOr<Rhs = Self, Out = Self>` and `LogicalAnd<Rhs = Self, Out = Self>`, functions `logical_or`, `logical_and`, right operand `F: Fn() -> Rhs`; `a \|\| b` is `LogicalOr::logical_or(a, \|\| b)` | The six operator traits of `std/traits.msl` (`BitOr`, `Not`, …) name the operation and carry `Out` as a parameter (MSL has no associated type, B.3.6). A closure makes short-circuit a property of `bool`'s impl body, written in MSL, and gives `ev && c` its "evaluated in the microstep it fires" | n - planner (amendment A1) |
| Shape of `Try` (A2) | `Try<T, R> { fn branch(self) -> ControlFlow<T, R>; }` with `enum ControlFlow<C, B> { Continue(C), Break(B) }`; `R` is the result type of the enclosing function | No associated types; `R` from the expected type (P5.2). `?` outside a function stays `E0185` as `return` there; a result type with no impl is `E0180` | n - planner (amendment A2) |
| Names and scope of A3 | `Omittable { fn omitted() -> Self; }` and `Lift<U> { fn lift(x: U) -> Self; }`; `Lift` consulted only at the argument of a call, a connection and a param-block value, after unification fails, one step, never at a bare type parameter | `Default` was not reused for omission: an omitted argument of every type with `Default` (a derived struct) would turn a missing argument into a silent value. `From` was not reused for lifting: every `From` impl would become an implicit conversion | n - planner (amendment A3) |
| Positional rule of A3 | As today (§3.2.4, §3.2.7, §3.2.9): the optional parameters are the maximal trailing run whose type implements `Omittable`; only they may be named or left out; a named one may skip earlier ones | The spec's rule, restated over the trait instead of the type `Option` | n - planner (amendment A3) |
| `x as T?` | The `?` is the operator applied to `x as T` | It is what the parser does today; `As<Option<T>>` has no impl, so the other reading could never check | n - planner (amendment A3) |
| `spice-models` needs SC10 to SC17 and SC21 | Folded in as SM-10 to SM-18, delivered in phases 1 to 3; SC18 is fixed on `main`, SC19 was withdrawn, SC20 stays in `spice-models` (a parity choice of T92) | The orchestrator's decision of 2026-12-11, delegated by the user | n - orchestrator |
| SC21: a new capability, not a recorded deviation | `last_accepted(x: f64) -> f64?`, an intrinsic module of `std::core`, result stage `solve`; `None` where no accepted time point precedes; tangent 0; no direct dependence on its input | A module because it keeps state between points, as `delay` does; an `Option` because "no previous point" is a value and the model chooses its start (`c · v` for Meyer); the stage `solve` makes the feedback of §8.3.5 legal by P5.4 with no rule of its own. `f64` because term histories hold `f64` | n - orchestrator (capability), planner (form) |
| Project decisions of this feature | Recorded as `MD` entries in `.specs/STATE.md` after approval, never before (last today: MD-92) | The skill's rule: a decision the user did not give is not written | n - planner |

**Open questions:** none. The 27 of the model's "to confirm" list were answered by the user on 2026-12-11 (question 6
after it was asked again); each answer is recorded in the next section, and the requirements follow it. The user's
three amendments of the same day are recorded there too.

**Implicit-requirement dimensions** (Complex scope: every dimension resolves).

| Dimension | Resolution |
| --------- | ---------- |
| Input validation and bounds | DIAG-01 (the grammar is the boundary), POS-01 to POS-04 (one code per position), EVAL-07 (three limits of C.2) |
| Failure and partial failure | EVAL-03 and EVAL-07 (`E0104` at elaboration, `E0105` in a run), DIAG-02 (elaboration does not run after a failed check), CORE-05 (a named solver error, never a panic) |
| Idempotency, retry, duplicates | N/A because the toolchain is a pure function of its sources; the compile cache is keyed by hash and unchanged here |
| Auth boundaries and rate limits | N/A because there is no principal; the one privilege is `std`'s (`E0125`, NAME-01, NAME-03) |
| Concurrency and ordering | CORE-01 (source order of commits, definitions settle before the first solve), STRM-01 (a stream is time-ordered) |
| Data lifecycle | N/A because nothing is stored beyond the compile cache, which this feature does not change |
| Observability | STRM-02 (`t`, `n`, path in every record), DIAG-03 (warnings as `sim` records), SM-03 (operating-point variables by path) |
| External-dependency failure | N/A because the only external tool is `rustc`; SM-01 AC 2 forbids generated code it rejects |
| State-transition integrity | OWN-01, OWN-02 (who drives, what the first value is), CHK-01 (a `where` at every commit and every `set`) |

---

## Open questions for the user

Every row is **answered 2026-12-11**; the last column records the answer. "Default" is what the requirements
followed before the answer came.

| # | Question | Options | Recommendation | Answer |
| - | -------- | ------- | -------------- | ------ |
| 1 | CD-11: the path name of an anonymous instance. Your text asked for `<module>[<k>]` "pois # é permitido em nomes"; the lexer does not allow `#` in an identifier (`msl/lexer.rs:380`), and plain brackets collide with a generated array `let idt` and with `a::Filter`/`b::Filter` | (a) `<module>#[<k>]`, `k` the position as written (default). (b) Keep the spec's `<module>#<k>`, same counting, fix the code's `$`. (c) Plain `<module>[<k>]`; then a `let`, port, param or signal with the module's name in that body is `E0162` (`let delay = delay(x, td);` beside an anonymous `delay(..)` breaks) | (a): the array reading you asked for, with no collision | Answered 2026-12-11: (a), `<module>#[<k>]` |
| 2 | Reverse five kept decisions to go from fifteen exceptions to ten? Each is a rule the principles already give | Per item, keep (default) or reverse: CD-102 (`None`/`Some(n)` for an optional reference); CD-33 (`alias D = ddt {};`, accepted today, so keeping it is the break); CD-64 (a `fn` called in `analog` may hold `ddx`); SC-9 (`gnd` an ordinary prelude name a local may shadow, `E0457` gone, no break); CD-2 (a generic over `N: Nature` writes its bound and is checked in its definition) | Keep all five as decided. If you want fewer exceptions, CD-33 and CD-102 are the cheapest to reverse; CD-2 is your own text and is not recommended | Answered 2026-12-11: keep all five |
| 3 | The orchestrator's readings of your ambiguous decisions | Confirm or correct each: CD-16 `str` ordered, `bool` and `Option<bool>` not, `() == ()` valid; CD-26 only the keyword `const fn` goes, `const` items and const generics stay; CD-32 wins over CD-87 and SC-2 (`= value` on an `in` port legal everywhere, discarded when connected); CD-35 an `alias` is a named item that takes `impl` and attributes; CD-49/50 `_` in a `let` and a closure, the type required where ambiguous; CD-51 string-literal and unit-struct patterns implemented (Rust has both); CD-81 `u8::MAX` implemented; CD-80/100 one warning channel; CD-92 `Option::expect` removed everywhere, `unwrap` stays | Confirm all nine | Answered 2026-12-11: all nine confirmed |
| 4 | `gnd`: which declarations named `gnd` are refused (`E0457`). SC-9's list (port, signal, `let`, param) all check today and break | (a) Any item and any binding of a value: also a function or closure parameter, a loop variable, a pattern binding (default). (b) SC-9's four kinds exactly, a list in the rule | (a): one sentence, and a binding that hides the literal has no honest use | Answered 2026-12-11: (a) |
| 5 | Method lookup and who writes an `impl` on a nature | Confirm each: (a) two trait functions of one name for one receiver are `E0164`, an inherent function wins; (b) CD-27 covers natures, so `impl Bit<bool> { .. }` in a user crate becomes a trait of that crate (breaks the spec's `impl Thermal` example and the handle tests), or natures stay exempt and `E0131` stays (sixteen exceptions); (c) a trait impl is a candidate only in a crate that can see it; (d) two overlapping inherent `impl`s with one function name are `E0162`, or keep today's silent link | All four as modelled | Answered 2026-12-11: "whatever is logically simplest"; the orchestrator took all four as modelled: (a) `E0164`, an inherent function wins; (b) CD-27 covers natures, `E0131` retired with no exemption; (c) a trait impl is a candidate only in a crate that sees it; (d) `E0162` |
| 6 | SC-12: the code for `multiplicity()` in a param default | (a) `E0323` at any depth (default; one position, one code). (b) The recorded default: keep `E0321` and `E0323` and fix the message | (a) | Answered 2026-12-11, after it was re-asked: (a), `E0323` at any depth |
| 7 | Operator traits: may a model implement them? SC-26's recorded default was "`PartialOrd` derived only" | (a) User-implementable: `Add` … `Neg`, `PartialOrd` with functions; H.10 rule 5 reversed (default). (b) Declared in `std` but intrinsic: impls in `std` alone | (a); question 8 depends on it | Answered 2026-12-11: (a) |
| 8 | Old Q1: fixed point. Approved 2026-11-18 as a core type with a literal and `as` | (a) `SFix`/`UFix` as a `std` library written in MSL, `from(0.75)` and `to_f64()`, no literal, no `as` (default). (b) The core type as approved | (a): no compiler rule at all; needs 7 (a) | Answered 2026-12-11: (a), the recommendation |
| 9 | CD-22: a dot in a stream name, "apenas como identificação". With streams global the defect that opened CD-22 is gone either way | (a) Refused, `E0607` (default, the recorded option 1). (b) Allowed as a flat name with a separator (`mylib.trace`): one lexical rule | (b): a global name space needs a convention against collisions | Answered 2026-12-11: (b), the recommendation: a dot is allowed as a flat separator; `E0607` stays for a name that is not identifiers joined by dots |
| 10 | CD-79: ABI §2.5's long form (one value per element of an array parameter) | (a) Implement it in the thunk (default). (b) Strike it from the ABI if the task shows no owner path can produce it | (a), falling to (b) only on that evidence | Answered 2026-12-11: (a), falling to (b) only on the task's evidence |
| 11 | CD-15's survey of Rust: integers `abs_diff`, `wrapping_{add,sub,mul}`, `leading_zeros`, `trailing_zeros`, `count_ones`, `rotate_left`, `rotate_right`, `div_euclid`; floats `copysign`, `mul_add`, `to_degrees`, `to_radians`, `div_euclid`, `cbrt`, `exp_m1`, `ln_1p` | (a) All (default). (b) A subset you name. (c) None | (a): each is one `std` declaration with an intrinsic body and a derivative row | Answered 2026-12-11: (a), the recommendation |
| 12 | CD-82 item 5: is `log(1.0, a: 2.0, q)` valid, a bare identifier after named fields? | (a) No: §3.2.12 says the bare identifier comes before the named fields, as the parser has it (default, text only). (b) Yes: the parser accepts it anywhere | (a) | Answered 2026-12-11: (a), the recommendation |
| 13 | SC-23: the `analog for Dram1T1C` block the entry proposes for Appendix F.3 (`/var/tmp/piperine-conf-doc/sc.md`, SC-23) | (a) That body is the model you meant (default). (b) You give another body | (a), after you read the body | Answered 2026-12-11: (a), the recommendation |
| 14 | Four codes retired with no decision behind them, each removing an exception, and the relaxations of P2 | Accept or keep each: `E0131` (the four carrier-method names free in any `impl`; sound only with 5 (b)); `E0443` (a `cross` or `at` placed in `analog`); `E0132`, `E0134` (an `impl` on a nature or a bundle like any). Relaxations: references, iterators, closures, templates and events passed, returned, bound and named as types; a node chosen at run time probed; a text chosen at run time emitted; a run-time recursion in `analog` | Accept all; keeping one puts its exception back | Answered 2026-12-11: accept all, the recommendation |
| 15 | CD-60: `v(gnd)` | (a) Reads `0.0`, as you wrote (default). (b) Its own error | (a) | Answered 2026-12-11: (a), the recommendation |
| 16 | Types of width 0 (`()`, a unit struct, a single-variant enum, `[T; 0]`) as a carried type and a record field. Three of the four run today | (a) All four legal (default). (b) Keep `E0112` and `E0606` for `()` | (a) | Answered 2026-12-11: (a), the recommendation |
| 17 | A `const` `if`/`match` over structure elaborates one arm: the instance of the arm not taken no longer exists or runs, and adding a `const` read of a param elsewhere in the module can prune an unrelated `if`. Related: `xs[7] <- 7;` moves from `E0104` to a panic in the run | (a) Accept (default). (b) Accept, plus a warning for a literal index past the end of a commit target. (c) Keep today's behaviour | (a); (b) if you want the old diagnostic back as a warning | Answered 2026-12-11: (a), the recommendation |
| 18 | CD-32: warn (`W0301`) when a connected `in` port discards its `= value`? | (a) No warning (default, as modelled). (b) Warn | (b): the entry's own recommendation attached "at least a warning" to option 2 | Answered 2026-12-11: (b), the recommendation: `W0301` warns |
| 19 | New codes | `E0106`, `E0164`, `E0189`, `E0231`, `E0459`, `E0607`, `W0101`, `W0501`; `W0301` only with 18 (b). All free in the spec, the ABI and the code | Confirm the numbers | Answered 2026-12-11: the numbers confirmed, `W0301` included (18 (b)); `E0440` is retired by the amendment of 2026-12-11 |
| 20 | H4: which `let`s the host sees | The named `let`s at the top level of a module body and of an `analog` block whose type has `Repr`; a name bound twice is listed once with its last binding; nested and elaboration-value `let`s are not listed. Collision (added from critique v9): an `analog` `let` that shadows a param, port, signal or body `let` (`let rs = rs / m;`) is (a) not listed, the body item keeps the path (default), or (b) an error of metadata | (a): device models write such lines | Answered 2026-12-11: (a), the recommendation |
| 21 | Five small host rows kept in: H3 (`ttol` run key), H5 (CD-13), H16 (`dt_min` run key), H17 (stream against signal name), H18 (a root file whose stem is a keyword) | Keep or move out each. H18's fix (changed from the model, whose raw-identifier fix cannot work: `r#extern` is `E0900`): (a) amend §3.6.4, the crate is named `<stem>_` with no error (default); (b) close H18 by statement, `E0171` being what the spec says | Keep all five; H18 (a) | Answered 2026-12-11: keep all five; H18 (a) |
| 22 | The stream `log` | (a) Not reserved: `emit("log", ..)` stays legal, and being one stream for the design every site, the Book's included, agrees on the type of same-named fields (default). (b) Reserve `log` for `std`'s `log(..)` | (a) | Answered 2026-12-11: (a), the recommendation |
| 23 | A seventh stage, `solve` (`now()`, `is_static()`, `freq()`, `gmin()`, `source_scale()`), below a probe | Confirm. Nothing a model writes changes; it lets T1 state §11 rule 3 | Confirm | Answered 2026-12-11: confirmed |
| 24 | GAPS rows U2 and U9 ("no second implementation") | (a) Closed by statement: one implementation is the design since `interpreter-removal` (MD-92); EVAL-09's test is the standing cross-check (default). (b) Kept open under `conformance` | (a) | Answered 2026-12-11: (a), the recommendation |
| 25 | CD-104: the default `etol` of `cross(e)` | (a) The `abstol` of the quantity of the probes `e` reads when they are all of one quantity, else the session default (default). (b) The entry's wording: the probe when `e` is `probe − constant`, a rule on the shape of an argument | (a) | Answered 2026-12-11: (a), the recommendation |
| 26 | A text chosen at run time as a record field | (a) Add a text leaf to the ABI's record fields and an index to `EmitField::Text` (default; in the IR the index is an `EmitField::Value` of `ValueType::Text`, PARA REVISAO 2026-12-22). (b) Refuse a text with more than one leaf at an `emit` (`E0606`) | (a) | Answered 2026-12-11: (a), the recommendation |
| 27 | `ddx` through a captured value differentiates (`let k = v(a) * 3.0; let f = \|x: f64\| x * k; ddx(f(2.0), v(a))` is 6). `P0001` today, so nothing moves | Confirm | Confirm | Answered 2026-12-11: confirmed. The user's note: "ddx é operador analógico" (it agrees with exception 12, `ddx` written in `analog`) |

### The user's amendments of 2026-12-11

Given with the answers. The guiding sentence is the user's: "tudo seja types nessa linguagem … types e capabilities é
a abstração correta". Each amendment removes rules the compiler stated for one form and states them as `std` traits.

| # | The user's words | What it changes | Requirements |
| - | ---------------- | --------------- | ------------ |
| A1 | "quando temos o \|\| ou &&, o ideal se pensarmos em um Rust like, seria se o tipo Event implementasse o Or e And trait e respondesse Event … dá para matar uma exceção a mais" | `\|\|` and `&&` are the functions of the `std` traits `LogicalOr` and `LogicalAnd`, whose right operand is passed as a closure; `bool` and `Event` implement them. The event forms are no longer an exception (design exception 1 of the earlier draft) and `E0440` is retired | NAME-11, NAME-06 |
| A2 | "O açúcar do option com ? no final vai entrar aqui?" | The `?` operator is the call of the `std` trait `Try`, which `Option` implements in MSL; "`?` needs a function that returns an `Option`" is no longer a definition of the language | NAME-12 |
| A3 | "Option como tipo normal, que é Repr com 1 bit a mais do elemento embedado … ele viraria de novo exceção no caso de usar um Type? dentro do solver", then "tudo seja types … types e capabilities é a abstração correta" | `Option<T>` is an ordinary `std` enum the compiler knows nothing about; `T?` is type syntax for it, valid in every type position; leaving a parameter out is the capability `Omittable` of the parameter's type, and passing `x` for an `Option<T>` parameter is the capability `Lift<T>` of `Option<T>`. The `Option` sugar is no longer an exception (exception 2 of the earlier draft) | NAME-13, CALL-01, OWN-02 |

### Amendment A4, decided under the user's delegation on 2026-12-11

The draft of record is `amendment/a4-devices-and-instances.md`; its sections 8 and 9.9 hold each decision with its
reasoning. The user was away and had delegated ("Tu está no comando"), so **every decision below was taken by the
orchestrator on 2026-12-11; the user reviewed and approved them all the same day: "Ok, aceito tudo"** (this also
approves the V-3 ruling of phase 1a, the reversal of CD-2 and the restated default `etol` of CORE-05 AC 1). The user's
sentences that started it:

- "Eu não consigo pensar que ele seja um f64 … tudo é tipo e x + v(a, b) não é um número afinal das contas!"
- "É mais fácil a entrada não permitir o f64 e sim permitir uma Fn(a, b, c) -> f64 … apenas natures podem entrar na lista de ports e o closure vira um param".
- "Pq não ter o tipo Electrical e poder aplicar apenas em impl AnalogNature ou algo assim?"
- "Aí eu passo o Electrical para dentro do closure, ele usa o ddt(a). A mesma coisa para as funções, não pode usar ddt no f64 mas pode em natures".
- "Cara, ddt sob nature é o que faz sentido. Pensa comigo: na definição da nossa linguagem, nature é quem carrega histórico. Signals carregam natures saca? Então meio que não precisa de entradas na matriz se o estado já está lá".
- "o ddt é só derivação numérica sob histórico... Era isso que eu tinha falado que tudo é tipo e que operações são sob tipos".
- "Se for elegante o suficiente, englobe em todos os lugares ok? Eliminar casos de exceção é maravilhoso."

| # | Decision | Requirements |
| - | -------- | ------------ |
| A4.1 | A module with no result is placed and its port list names carriers only; a value type there is `E0324`. A module with a result is called and takes operands after its carrier ports, typed and staged as a function's parameters. "Value input" is now "operand" | CALL-06, CALL-07, CALL-04, SM-10, SM-11 |
| A4.2 | An expression enters a device as a param of closure type; the closure takes carriers and probes them inside (a read through a parameter is not content). The behavioural sources take this form; the independent sources take a waveform template | ELAB-12, ELAB-13, ELAB-09, SM-19, SM-20 |
| A4.3 | The constants of `std` have full-word names and CODATA 2018 digits; the math constants are associated constants of the float types; `std::spice::constants` keeps ngspice's digits only. `Q`, `K_B`, `EPS0` and `E` are removed at once | NAME-14, SM-21 |
| A4.4 | Multiplicity is the `std` trait `InstanceMultiplicity` a module implements; the simulator applies it. No trait for temperature, and no trait gives a module params | INST-01, SM-22 |
| A4.5 | A nature is declared `nature N;` and its capabilities are impls of `Discrete<V>`, `Potential<Q>` and `Flow<Q>`; `v`, `i`, `temp`, `pwr` are bounded `std` functions and `access:` is gone; `potential` and `flow` carry bounds | NAME-16, NAME-15, NAME-03, NAME-04, EXC-01 |
| A4.6 | **CD-2 is reversed.** A generic over a nature is checked in its definition, by its bounds; exception 10 is deleted and twelve remain. The user's sentence of 2026-12-11 ("aplicar apenas em impl AnalogNature") is later than CD-2 and explicit, so it wins | NAME-04, NAME-15, EXC-01 |
| A4.7 | **A value has no memory; a carrier has (decided 2026-12-11 by the orchestrator under the user's delegation; this reverses the "not adopted" this row first recorded).** The user reopened the point, and the sentence "não pode usar ddt no f64 mas pode em natures" is adopted as written. `ddt`, `delay`, `convolve`, `last_accepted`, `cross`, `above`, `absdelta`, `last_crossing` and `limit` take a carrier or a branch, never an `f64`; the six of `std::core` are functions bounded by `N: Continuous`, so a `fn` or a closure that receives a carrier may call them. An expression kept over time is a signal: a signal-flow node whose one potential contribution does not read the node is *explicit* and has no unknown. `idt`, `idtmod`, `slew`, `transition` and the filters keep their operands, each holding its state in a signal of its own. A reaction may read `ddt(q)`. The draft's section 12 holds the reasoning and the scores (Q1 and Q2 answered yes) | HIST-01, HIST-02, SM-18, SM-19, CALL-07, CORE-05 |
| A4.8 | Not adopted: a type `Analog<T>`, the trait form `impl Analog<Output = T>`, `analog for M` as `impl Analog for M`, a struct as a carrier type | none |
| A4.9 | Not adopted, each for the reason of the draft's section 12.8: quantities with a dimension (`v(a) * i(b)` of type `Power`), a feature of its own; `+>` as a trait on branch kinds, the statement stays; a noise source as a contributed value of its own type, recorded as the first candidate of a later amendment | none |

**Phase 3b (the orchestrator's ruling of 2026-12-12, for the user's review).** The user saw `BehavioralCurrentSource(p, n, value: f64)` in `std::spice` and said "Isso não deveria nem compilar". A module with a result bound where `F: Fn(..) -> f64` is asked already compiles and runs (draft section 9.4). So `E0324` (CALL-06), the independent sources (SM-20), and the behavioural sources with a module bound to `value` (SM-19 AC 4, ELAB-13 AC 3) land in a phase 3b after the merge point, ahead of phase 7. What needs a closure stays in phases 6f and 7c: SM-19 AC 1 to 3, the sensing sources, and ELAB-13 AC 1, 2 and 4. No criterion changes.

**A4.7 and the criteria written before it.** Sub-phase 7d makes the change of A4.7, late in the plan. A criterion of phases 1 to 7c that says "the input of a `ddt`" (or of `delay`, `convolve`, `cross`, `limit`), or writes one of them over an expression, states its rule for the form the language has when its task lands. After 7d the same sentence is read of the signal that carries the expression, and the tests are re-pinned by the tasks of 7d with no assertion changed. Three outcomes change at 7d and are stated in their final form by HIST-01: `ddt` and `cross` over a carrier in a `fn` or a closure are legal (ELAB-06 AC 4 and POS-04 refuse them as placements until then), `ddt` takes no tolerance, and no call of the nine is an instance with a path.

---

## The spec this one replaces

The spec approved on 2026-11-18 had four questions and thirteen requirements. None had a task or a commit.

| Old item | Approved answer | In this spec |
| -------- | --------------- | ------------ |
| Q1 (G1) | A core type `SFix<N, F>`/`UFix<N, F>` with `as` | **Changed** by the answer to open question 8 (2026-12-11): a `std` library written in MSL (FIX-01) |
| Q2 (G2) | `where` on a signal, fault `E0230` | Kept as approved (CHK-01). The code is `E0231`: `E0230` was taken since by "`prev()` or `changed()` on a node" |
| Q3 (G5) | A negative shift amount is a panic | Kept as approved (EVAL-07 AC 5) |
| Q4 (H13) | Delete the stale documents, move the LRM | Subsumed by what was done: every file is gone, the LRM included. What is left is PROOF-03 AC 4 (the twelve citations name the edition) |
| SC-01, SC-02 (G4, G5) | The `as` and shift rules in Part I, probes on both backends | The text exists (§1.4.5, §1.5). The probes and edge cases are PROOF-03 AC 1, AC 2 and Edge Cases |
| SC-03 | G1, G2 recorded in Appendix G and one MD | PROOF-04 AC 2 |
| SC-04 | Fixed point | FIX-01 (as a library) |
| SC-05 | Only if Q2 was declined | Superseded |
| SC-06 | `where` on a signal | CHK-01 |
| SC-07, SC-08 (X1) | §15 rewritten, tests from source | §15 was rewritten by `fix/idtmod-wrap`; §15.1's trace and `index.md` §0.5 were not (SC-1): PROOF-03 AC 3 |
| SC-09 (X2) | C.2.3 and G.38 per item | PROOF-03 AC 4 (with SC-8 and SC-5 item 9) |
| SC-10 to SC-12 (H13) | ROADMAP, STATE, files of earlier eras | Done by other features; PROOF-03 AC 4 closes the remainder |
| SC-13 | GAPS and ROADMAP no longer list the rows | PROOF-04 AC 1 |

---

## User Stories

Every acceptance criterion is one EARS sentence on one line. "The system" is the toolchain: `piperine check`,
elaboration, the transpiler, the solvers and the host. A code in an AC is the code the diagnostic carries; "run" after
a code means a failure of the analysis, not of `check`. Probe names (`q3.msl`, `rs1.msl`) are the critic's programs
cited by the model; each becomes a test. The principle or fix each requirement states is in its heading (P1.5, T1, F4).

### P1: The device library is unblocked ⭐ MVP

**User Story**: As the author of `std::spice`, I want the eighteen forms `spice-models` needs to run, so that the device
families of phases 10 to 16 stop waiting on the language.

**Why P1**: `spice-models` is blocked today (its `tasks.md`, "Needs from spec-closure"). These land in phases 1 to 3,
before the redesign of the front end, and their tests are final: a later phase may replace the lowering, never the test.

**SM-01. A `noise` density is an expression like any (SM-SC1; P3.6).**

**Acceptance Criteria**:
1. WHEN the `psd` of a `noise` calls a `fn`, reads a `let` that calls one, binds an `Option` with `if let`, or reads `multiplicity()` THEN the system SHALL check, elaborate and run the module, and the `noise` analysis SHALL give the density the same expression gives written inline.
2. The system SHALL compile every design of AC 1 without a `rustc` error and without `P0001`.

**SM-02. `ddx` through a `limit`; a result is read many times (SM-SC2; P5.4, P3.9).**

**Acceptance Criteria**:
1. WHEN `ddx(e, p)` is taken of an `e` that reads the result of a `limit` THEN the system SHALL give the derivative with `limit` transparent, and SHALL NOT report `P0004`.
2. WHEN the result of one instance is read by two expressions of its placer THEN both reads SHALL be the same value and `Ir::check` SHALL accept the body.

**SM-03. The host reads an operating-point variable by path (SM-SC3, H4; F7.2).**

**Acceptance Criteria**:
1. WHEN the host names `Top.g.id` and `id` is a named `let` at the top level of the body or of the `analog` block of `g`, of a type with `Repr` THEN `--print`, a table column and a record SHALL give its value at the accepted solution.
2. IF the path names a `let` of a nested block or a `let` of an elaboration-value type THEN the system SHALL report `E0801`.
3. WHEN an `analog` `let` has the name of a param, a port, a signal or a body `let` of its module THEN the path SHALL name the item of the body and the shadowing `let` SHALL be listed only under `<instance>.analog.<name>` (amended by SM-24, the coordinator's ruling of 2026-12-22).
4. WHEN one block binds a name twice THEN the metadata SHALL list it once, with the value of its last binding.

**SM-04. An array param of a placed module reads a param (SM-SC4, L101; T1).**

**Acceptance Criteria**:
1. WHEN a placement binds an array param with a value that reads a param or a body `let` of the placer (`den: [1.0, r * c]`) THEN the system SHALL elaborate and run it, the value fixed at stage `param`.
2. IF a bound param value reads anything later than `param` THEN the system SHALL report `E0321`, or `E0323` when what it reads is an `analysis`-stage function.

**SM-05. `ddx` through a `fn` with a loop (SM-SC5, L74; P3.9).**

**Acceptance Criteria**:
1. WHEN `ddx` is taken through a `fn` whose body has `while`, `loop`, `break`, `continue`, an early `return`, a pattern `let`, `if let`, or a field or element assignment THEN the system SHALL give the forward tangent of the computation as it ran, equal to the closed form the test states.
2. WHEN that `fn` emits a record THEN the record SHALL be written once per evaluation, not once more for the derivative.

**SM-06. An array length over const generics (SM-SC6; P3.5).**

**Acceptance Criteria**:
1. WHEN a module with a const generic `N` declares `c: [f64; N * (N + 1) / 2]` and is placed with `N = 3` and six values THEN the system SHALL elaborate and run it.
2. IF the placement of AC 1 gives five values THEN the system SHALL report `E0180` naming both lengths.
3. WHILE a length is read inside a generic definition the system SHALL hold two lengths to be the same type only when they are the same expression token for token.

**SM-07. A param's derivative through a convolution (SM-SC7, L102; F9).**

**Acceptance Criteria**:
1. WHEN `sens` asks the derivative of a param through an instance with a `CONVOLUTION` term THEN the analog solver SHALL return it, equal to the finite difference within `ToleranceContract`, and SHALL NOT fail naming L102.

**SM-08. A closure or an `Option` in a `convolve` input (SM-SC8, L103; P3.6, P2.6).**

**Acceptance Criteria**:
1. WHEN the input `x` or the `steady` of a `convolve` calls a closure or binds an `Option` THEN the system SHALL check, elaborate and run it.
2. IF the `second_integral`, the `steady` or the `response` of a `convolve` has a content stage later than `analysis` THEN the system SHALL report `E0458`.

**SM-09. A carrier's initial value by `match` over an enum param (SM-SC9, L97; T1).**

**Acceptance Criteria**:
1. WHEN the initial value of a carrier is a `match` over an enum param THEN the carrier SHALL start at the value of the arm the param selects.
2. WHEN an initial value written in generation reads both the loop variable and a param THEN each element SHALL start at its own value.

**SM-10. A flow probe read as a value in an operand (SM-SC10; P5.4, P3.9; amendment A4).**

**Acceptance Criteria**:
1. WHEN an operand of a module with a result reads a flow probe of a branch of the placer (`ddt(l * i(p, n))`, a user operator `scaled(2000.0 * i(vin, mid))`) THEN the system SHALL check, elaborate and run it, and `op`, `dc` and a transient SHALL give the closed-form values the test states.
2. WHEN `ac` runs such a design THEN the expression SHALL be linearized in the sensed flow, its small-signal gain equal to the closed form.

**SM-11. An independent source and an operator bound by a `let` are instances the host reads (SM-SC11; P5.3; amendment A4).**

**Acceptance Criteria**:
1. WHEN `let v1 = VoltageSource { dc: Some(1.0) }(a, gnd, None);` is placed THEN the host SHALL read `i(v1)`, sweep `v1.dc` in a `dc` analysis and name `v1` as the input of a transfer, as for any other module (SM-20 AC 2 restates this for the source's final signature).
2. The system SHALL keep the path and the branch currents of an operator bound by a `let`, and of a device that still lists a value type before CALL-06 lands, in the metadata whatever the plan fuses, and SHALL NOT report `E0801` for them.

**SM-12. An array carrier read in `analog`, and an element assignment (SM-SC12; P3.6).**

**Acceptance Criteria**:
1. WHEN `signal history: Bit<[f64; 4]>` is read as `history[k]` in an `analog` block THEN the system SHALL compile the design without a `rustc` error and give the element's value.
2. WHEN `r#out[k] = x;` is written in a `fn` with `r#out` a local array (`out` is a reserved word) THEN the system SHALL assign the element and SHALL NOT report `E0900`.

**SM-13. A `ddt` input under an `if` over a body `let` (SM-SC13; P3.6).**

**Acceptance Criteria**:
1. WHEN the input of a `ddt` is under an `if` whose condition or arms read a body `let` that calls a function or binds an `Option` THEN the system SHALL check, elaborate and run it, and the result SHALL equal the same expression written inline.

**SM-14. `unwrap` with no guard (SM-SC14; NAME-13).**

**Acceptance Criteria**:
1. WHEN `p.unwrap()` is called on an `Option` param or local with no guard in the same expression THEN the system SHALL compile it without a `rustc` error and give the payload of `Some`.
2. IF the value is `None` in a run THEN the run SHALL fail with `E0105` naming the instance and the time.

**SM-15. Value forms in the argument of `at` (SM-SC15; P3.6).**

**Acceptance Criteria**:
1. WHEN the argument of `at(..)` holds a `let`, an `if` or a `match` over discrete values THEN the system SHALL arm `at` at the value of that expression and re-arm it as §13 rule 4 states.

**SM-16. `%` on floats (SM-SC16; P1.11).**

**Acceptance Criteria**:
1. WHEN `a % b` is computed on `f64` in `analog`, in a reaction and in a const context THEN the system SHALL give the truncated remainder, equal in the three, and under `ddx` the derivative `∂a − ∂b · trunc(a / b)`.

**SM-17. A method in a param value and in a `const` (SM-SC17; P3.5).**

**Acceptance Criteria**:
1. WHEN the value bound to a param of a placed module, or a `const`, calls a library function that calls an `f64` method (`.sin()`, `.ln()`) THEN the system SHALL evaluate it at elaboration, bit for bit equal to the same call in a run (EVAL-09).

**SM-18. The value at the last accepted time point (SM-SC21; P4.1, P5.4, P3.9).**

**Acceptance Criteria**:
1. The system SHALL declare in `std::core` the intrinsic function `last_accepted<N: Continuous>(a: N, b: N?) -> f64?` with `#[stage(solve)]` on its result: the potential of the branch at the last accepted time point (amendment A4: a function over a carrier; until sub-phase 7d it is the intrinsic module `last_accepted(x: f64) -> f64?`).
2. WHEN the analysis has no time (`op`, `dc`, `ac`, `noise`, `sens`) or a transient solves its operating point THEN `last_accepted(x)` SHALL be `None`.
3. WHEN a transient solves its time point `n ≥ 1` THEN `last_accepted(x)` SHALL be `Some` of the value `x` had at the last solution of point `n − 1`, the operating point being point 0 (so the first step reads the DC solution).
4. WHEN a step is rejected and retried, or the integrator takes its internal TR stage THEN the value SHALL stay that of the last accepted point, and reading it SHALL NOT make a jump or restart the integrator (§15.2).
5. WHEN `ddx` is taken of an expression that reads `last_accepted(x)` THEN its tangent SHALL be 0 against every leaf, and its result SHALL have no direct dependence on `x` (§8.3.5), so a charge defined from its own last value (`charge(q) +> f(last_accepted(q), ..);`) is legal feedback.
*AC 6 (the sensitivity of `last_accepted(x)` along a transient trajectory, §23.3) moved to the `gradients` feature (ROADMAP) with H8, because a sensitivity along a transient trajectory is that feature's analysis (the orchestrator's ruling of 2026-12-11 under the user's delegation, for the user's review); AC 7 and AC 8 keep their numbers.*
7. IF `last_accepted` is called with an `f64` expression in the place of the carrier THEN the system SHALL report `E0187`, and WHEN a `fn` or a closure that receives a carrier calls it THEN the system SHALL accept it.
8. WHEN `Mos1`'s Meyer charge is written `q = q₋ + (v − v₋)(c + c₋)/2` with `last_accepted` of the charge signal, of the branch and of the capacitance signal, starting at `c · v` when it is `None` THEN the `gate_charging` cell of T68 SHALL match ngspice (`mos1load.c` 778-822) within `ToleranceContract`.

**SM-19. The behavioural sources take a closure over their control nets (amendment A4).**

**Acceptance Criteria**:
1. The system SHALL declare `BehavioralVoltageSource` and `BehavioralCurrentSource` with the ports `p`, `n`, `controls: [Electrical; V]` and the param `value: F`, `F: Fn([Electrical; V], BehavioralEnvironment) -> f64`, and `SensingBehavioralVoltageSource` and `SensingBehavioralCurrentSource` with `controls`, `sense_p`, `sense_n` and `F: Fn([Electrical; V], [Electrical; I], [Electrical; I], BehavioralEnvironment) -> f64`, each sensing branch a short the device owns.
2. WHEN `SensingBehavioralVoltageSource(y, gnd, [], [s], [t]) { value: |[], [sp], [sn], _| 2000.0 * i(sp, sn) }` is placed THEN `op`, `dc` and a transient SHALL give the closed-form values of SM-10's test, and `ac` its small-signal gain.
3. WHEN `BehavioralVoltageSource(y, gnd, [a, b]) { value: |[a, b], _| 2.0 * v(a, b) }` is placed THEN the system SHALL infer `V = 2`, type the closure's parameters from the bound, and force `2 (v(a) − v(b))`.
4. WHEN a twin of the `B` family runs THEN it SHALL match ngspice within `ToleranceContract`, `tc1`, `tc2`, `reciproctc`, `m` and `reciprocm` included.
5. WHEN `BehavioralVoltageSource(y, gnd, [a]) { value: |[a], _| 1n * ddt(a) }` runs a transient THEN the result SHALL match ngspice's `B` source with `ddt(v(a))` within `ToleranceContract`, and the design SHALL hold no instance for the `ddt`.

**SM-20. The independent sources take a waveform template (amendment A4).**

**Acceptance Criteria**:
1. The system SHALL declare `VoltageSource` and `CurrentSource` with two ports and the template param `waveform`, left out meaning none.
2. WHEN `let v1 = VoltageSource(a, gnd) { dc: Some(1.0) };` is placed THEN the host SHALL read `i(v1)`, sweep `v1.dc` and name `v1` as the input of a transfer.
3. WHEN `VoltageSource(a, gnd) { waveform: pulse { v1: 0.0, v2: 1.0, tr: 1n, tf: 1n } }` runs a transient THEN the result SHALL equal, sample for sample, the result of `VoltageSource {}(a, gnd, pulse { v1: 0.0, v2: 1.0, tr: 1n, tf: 1n }())` on `main`.

**SM-21. `std::spice::constants` holds ngspice's digits only (amendment A4).**

**Acceptance Criteria**:
1. The system SHALL keep in `std::spice::constants` exactly `CHARGE`, `BOLTZMANN`, `PLANCK`, `VACUUM_PERMEABILITY`, `VACUUM_PERMITTIVITY`, `SILICON_DIOXIDE_RELATIVE_PERMITTIVITY`, `SILICON_DIOXIDE_PERMITTIVITY`, `REFERENCE_TEMPERATURE`, `BOLTZMANN_OVER_CHARGE` and `VT0`.
2. WHEN a constant that left `std::spice::constants` (`PI`, `EULER_NUMBER`, `ROOT_TWO`, `LOG10_E`, `LOG2_E`, `SPEED_OF_LIGHT`, `CELSIUS_TO_KELVIN`) is compared with ngspice-47's literal for it THEN the `std` value SHALL equal it bit for bit as `f64`.
3. WHEN the parity suite runs after the move THEN no number SHALL move.

**SM-22. The devices of `std::spice` adopt `InstanceMultiplicity` where ngspice's rule is the parallel rule (amendment A4).**

**Acceptance Criteria**:
1. WHEN `Bjt`, `Capacitor`, `SemiconductorCapacitor`, `VoltageControlledCurrentSource`, `CurrentSource` or a resistor is run at `m = 3` THEN its twin SHALL match ngspice within `ToleranceContract`.
2. The system SHALL hold, for every device of `std::spice` that does not implement `InstanceMultiplicity`, a row of §22.13 rule 11 with the reason.
3. WHEN the parity suite runs at `m = 1` after the adoption THEN no number SHALL move.

**SM-23. The analog intrinsics stand wherever a run-time value of the module is computed (SM-SC24; user-approved 2026-12-22).**

The user's words: "ddx no let do corpo analog é ok!" and "os métodos intrinsec analog são permitidos em qualquer lugar do método". One rule replaces exception 12 of §14.2.1: the stage `linearized` (`ddx`, `ac_stim`, `bound_step`) is admitted wherever the module computes a run-time value, so rows 20 and 24 of Appendix B.2.1 admit it as row 23 does. A reaction body (row 22) still refuses it (`E0450`): a reaction runs at an event instant of a transient or an equilibrium, on a solution already solved, and no small-signal sweep exists at an event instant, so `ac_stim` has no value there and `ddx` and `bound_step` have no linearization to belong to *(PARA REVISÃO: the one position kept; accepted by the coordinator on that reason, 2026-12-22)*. The modules of `std::core::structure` in a `fn` or a closure are amendment A4.7's (HIST-01, sub-phase 7d) and are not restated here.

**Acceptance Criteria**:
1. WHEN `ddx(e, probe)` stands in a module-body `let` THEN the system SHALL check and elaborate it without `E0450`, and its value SHALL be the partial derivative of `e` against `probe` at the present iterate, equal to the same `ddx` written in the `analog` block.
2. WHEN a body `let` that `last_accepted` carries reads such a `let` THEN the system SHALL accept it, and WHEN an outer `ddx` differentiates a value that reads it THEN the result SHALL be the second partial derivative.
3. WHEN a `fn` whose body calls `ddx` against a probe of a carrier it receives is called from the `analog` block or from a body `let` THEN the system SHALL accept it and give the value the call written inline gives.
4. WHEN a reaction reads an expression of stage `linearized`, written there or reached through a function or a `let` THEN the system SHALL report `E0450`.
5. WHEN a module of `std::core::structure` or another placement stands in an arm of a conditional `if` or `match` whose condition is a body `let` THEN the system SHALL place it whatever the condition, which SHALL not be structural, and a generation `if` over a structural param SHALL place its arm alone (§8.3.4, the coordinator's relay of lane c, 2026-12-22, PARA REVISÃO).
6. WHEN a function or a closure that holds `ac_stim` or `bound_step` is used as a value, and not only called or given as a function argument, THEN the system SHALL accept it and give the value and the sites that its call written inline gives.
7. WHEN an `Option` argument of a module of `std::core` is written `Some(x)` or `None` THEN the system SHALL read it as it reads that argument given bare or left out: the `ac_stim` phase, the `ddt` abstol and the `limit` seed.

**SM-24. A reported quantity that shares a param's name is read under `analog` (SM-SC22; the coordinator's ruling of 2026-12-22, PARA REVISÃO).**

**Acceptance Criteria**:
1. WHEN a top-level `let` of an `analog` block has the name of a param, a port, a signal or a body `let` of its module THEN the host SHALL read it at `<instance>.analog.<name>` (`--print`, a table column, a record), and `<instance>.<name>` SHALL still name the item of the body.
2. WHEN a top-level `let` of an `analog` block shadows nothing THEN `<instance>.analog.<name>` and `<instance>.<name>` SHALL give the same value.
3. WHEN a path names `<instance>.analog.<name>` and no `analog` block of the instance's module binds a top-level `let` `name` THEN the host SHALL report `E0801`.

**SM-25. `delay` reads its history by the order the model names (SM-SC25).**

**Acceptance Criteria**:
1. The system SHALL declare in `std::core` the enum `DelayInterpolation { Linear, Quadratic, Mixed }` and give `delay` the fourth parameter `#[stage(const)] order: Option<DelayInterpolation>`, left out `Linear`, the rule of `main`.
2. WHEN `delay(x, td, max, Some(DelayInterpolation::Quadratic))` reads a time between accepted points THEN its value SHALL be the quadratic through the two neighbouring points and the point before them, so a quadratic input is read back exactly.
3. WHEN the order is `Mixed` THEN the value SHALL be the quadratic one unless it leaves the range of the three points, and the linear one then.
4. WHEN a `delay` leaves the order out, or gives `Linear` THEN no number SHALL move.

**SM-26. A `convolve` kernel may have an unbounded first integral at lag 0 (SM-SC26).**

**Acceptance Criteria**:
1. WHEN `second_integral` is continuous on `[0, ∞)` with `K(0) = 0`, its derivative `K'` (the unit step response) integrable at 0 but unbounded there, such as `K(τ) = 2 sqrt(τ / π)`, and `steady = K'(∞)` THEN the system SHALL accept it and run a transient.
2. WHEN such a kernel convolves a ramp of slope 1 that starts at the operating point THEN the result at `t` SHALL be `K(t)`.

**SM-27. A general complex number type in `std` (SM-SC27).**

**Acceptance Criteria**:
1. The system SHALL declare in `std::complex`, re-exported by the prelude, the struct `Complex { re: f64, im: f64 }` with impls of `Add`, `Sub`, `Mul`, `Div` and `Neg`, the methods `new`, `from_polar`, `conj`, `abs`, `arg`, `scale`, `exp`, `ln` and `sqrt`, and the functions `matrix_product`, `matrix_inverse`, `matrix_square_root` and `matrix_exponential`.
2. WHEN a model computes with the operators and the methods of `Complex`, on a value of the run or on one the elaborator folds THEN each result SHALL be the complex arithmetic of its operands, on the principal branch for `ln` and `sqrt`.
3. WHEN a model calls the matrix functions THEN `matrix_inverse` SHALL give the inverse, or `None` for a singular matrix, `matrix_product` the product, `matrix_square_root` the principal square root (§22.14), and `matrix_exponential` the exponential.

**SM-28. A module tells the operating point from a point of a DC sweep (SM-SC28).**

**Acceptance Criteria**:
1. WHEN a model reads `is_operating_point()` in the operating point of `op` THEN it SHALL be true, beside `analysis(Analysis::Dc)`.
2. WHEN it reads it at a point of a DC sweep THEN it SHALL be false at every point, while `analysis(Analysis::Dc)` is true.
3. WHEN it reads it in a transient THEN it SHALL be true in the operating point the transient starts from and false at every step.

**SM-29. A parent reads a child's `analog` `let` by the host's path (SM-SC29).**

**Acceptance Criteria**:
1. WHEN a parent reads `inst.analog.name`, a top-level `let` of the `analog` block of a child it places THEN the value SHALL be the `let`'s at the iterate the child computes it, the value the host reads at `<instance>.analog.<name>`.
2. WHEN the placement stands under a generation `if` THEN the read SHALL give the value where its arm is elaborated, and be the error of a missing item where it is not.
3. WHEN the child is hoisted, or run in a fused unit THEN the read SHALL give the same value.
4. The system SHALL name the `let` by one path for host and parent: a parent's `inst.analog.name` and the host's `<instance>.analog.<name>` read the same item, and no other spelling reads it from the parent.
5. WHEN the placer's own `analog` block reads `inst.analog.name` THEN the value SHALL be the one AC 1 gives.
6. WHEN a module places a copy of itself under a generation `if` over a structural param it gives the copy false THEN elaboration SHALL place the copy once and stop, and the parent SHALL read the copy's `analog` `let`.
7. WHEN a host writes, after the session opened, a param of a child whose value a parent's read took at elaboration (a literal or a default one, under `pub let` as under `.analog.`) THEN the write (a `set`, a sweep, a `sens` of it) SHALL be refused with `E0803` naming the reader and saying to give it as a run param; a param the parent passes on SHALL follow the parent's.
8. WHEN that param is given as a run param and the top reads it THEN the read SHALL be computed with the value given.
9. WHEN the `let` read depends on a branch flow or `inflow()` of the child THEN the read SHALL give the flow of the child's branch.
10. WHEN the `let` read places a module, a noise source or an `ac_stim` THEN the read SHALL give the child's value and the design SHALL hold one instance of what it places.
11. WHEN the read stands in a `ddt` state, a `ddx` value or an operating-point variable and the `let`'s computation binds a local THEN the read SHALL give the value.
12. WHEN the child is placed through a callable param THEN the read SHALL give its `let`.
13. WHEN a run param names a param, or one leaf of a composite one, that an instance below the top read THEN the read SHALL be computed with the value given.

**Independent Test**: one test from source per AC in the crate it exercises; the eighteen forms also run as the
`spice-models` fixtures that asked for them.

---

### P1: A name is a keyword or a declaration (P1)

**User Story**: As a model author, I want every name I can write to be a keyword or something declared in a crate I
can read, so that `std` explains the language and no spelling is special.

**Why P1**: it removes the builtin rows, the operator type lists and the carrier-method name list, and it is what the
other four principles are stated over.

**NAME-01. Keyword or declaration; intrinsic items (P1.1, P1.2, P1.7, P1.8; SC-18, CD-74).**

**Acceptance Criteria**:
1. The system SHALL resolve every name of a model to a keyword of Appendix A or to a declaration of a crate, `std` included.
2. WHEN an item is provided by the engine THEN `std` SHALL declare it `extern "intrinsic"` (a `struct`, a `trait`, a `fn`, a method or a `module`) with its full signature.
3. IF `extern "intrinsic"` or `#[stage]` is written outside `std` THEN the system SHALL report `E0125`.
4. WHEN a `std` item is named by its short name, by its full path or through a re-export THEN the system SHALL treat the three as the same item (`potential(n)` and `std::core::solve::potential(n)`).
5. WHEN a local item or binding has the name of a prelude item (`Nature`, `str`, `bool`, `u8`) THEN the system SHALL shadow the prelude item as §3.4.8 does for any import.

**NAME-02. The primitive types are `std` structs (P1.3; CD-27).**

**Acceptance Criteria**:
1. The system SHALL declare `bool`, `str`, `Event`, `UInt<const N: usize>`, `Int<const N: usize>` and `Float<const N: usize>` as intrinsic structs of `std::core`.
2. WHEN a model writes `uN`, `iN`, `fN`, `usize` or `isize` THEN the system SHALL resolve it as the prelude name of `UInt<N>`, `Int<N>`, `Float<N>`, `UInt<64>` or `Int<64>`, and the POM SHALL keep the name as written.

**NAME-03. Intrinsic traits take impls in `std` alone (P1.4; CD-31).**

**Acceptance Criteria**:
1. IF a crate other than `std` writes an `impl` of an intrinsic trait (`Nature`, `Fn`, `Integer`, `RecordValue`, `TableRow`, `As`, `Changes`, `Shared`, `Conserved`) THEN the system SHALL report `E0187`.
2. The system SHALL give an engine impl for exactly four traits: `Fn`, `RecordFields`, `Probe`, and `Nature` as the consequence of a `nature` declaration; `Discrete<V>`, `Potential<Q>` and `Flow<Q>` SHALL be impls written as MSL text, and `Continuous` and `Conservative` blanket impls of `std` (amendment A4).
3. WHEN a tuple, an array, a struct or an enum has every part implementing `RecordValue` THEN the system SHALL accept it as a record field with no `#[derive]` (`(u8, str)`, `[str; 2]`, `Option<str>`, a struct with a text field).
4. IF a generic parameter list repeats a name THEN the system SHALL report `E0162`.
5. WHEN a probe call (a call of `potential`, of `flow`, or of a function whose body is one such call, as `v` and `i` are) is checked against a `P: Probe` bound THEN the system SHALL take it as the reference to its branch, and anywhere else as its `f64` value, so that `let x = v(a); ddx(e, x)` is `E0451`.

**NAME-04. The carrier methods are trait functions (P1.5; CD-66; CD-2 reversed by amendment A4).**

**Acceptance Criteria**:
1. The system SHALL declare `changed`, `prev` in `Changes<V>`, `others` in `Shared<V>` and `inflow` in `Conserved`, implemented in `std` for `N: Discrete<V>`, `N: Resolve<X, V>` and `N: Conservative`.
2. WHEN `changed()` or `prev()` is called on a field or an element of a discrete carrier, or on a param name THEN the system SHALL accept the call and give the change or the previous value of that part.
3. IF a carrier method is called on a receiver with no impl THEN the system SHALL report `E0230` (`changed`, `prev` on a node), `E0224` (`others` on a one-driver carrier), `E0243` (`inflow` on what is no port or has no flow) or `E0211` (an array of carriers or a bundle).
4. WHEN a probe or a carrier method is applied to a value whose type is a parameter `N` inside a generic module THEN the system SHALL check it in the definition against the bounds of `N` (`Continuous`, `Conservative`, `Potential<Q>`, `Flow<Q>`, `Discrete<V>`), and SHALL report `E0187` there when `N` has no bound that gives the use (amendment A4 reverses CD-2).
5. WHEN a nature has several `impl Resolve<X, V>` THEN a drive SHALL pick its impl by the type it drives, two driven types on one carrier SHALL be `E0225`, and a literal several impls accept SHALL be `E0181`.

**NAME-05. `gnd` is a contextual keyword (P1.6; SC-9, CD-56, CD-60).**

**Acceptance Criteria**:
1. WHEN `gnd` is read where a value name is read, in a `fn` included THEN the system SHALL take it as the reference node of every continuous nature.
2. IF an item of any kind, a port, a signal, a `let`, a param, a function or closure parameter, a loop variable or a pattern binding is named `gnd` THEN the system SHALL report `E0457`.
3. WHEN a struct field or an enum variant is named `gnd` THEN the system SHALL accept it.
4. WHEN a model writes `v(gnd, a)` THEN the system SHALL give the negated potential of `a`, and WHEN it writes `v(gnd)` THEN the system SHALL give `0.0`.
5. IF an analog design has a node with no path to `gnd` THEN the operating point SHALL fail with `E0503`.

**NAME-06. Method lookup, stated once (P1.9; CD-30, CD-47, G.67).**

**Acceptance Criteria**:
1. WHEN `x.f(..)` is called with `x: T` THEN the system SHALL take the first rank that has a candidate: the inherent `impl`s of `T`, then the traits implemented for `T` by an `impl` the calling crate can see, whether or not the trait is in scope.
2. WHEN `x` is a reference that reads a value of type `V`, or an `Event` in a guard or a reaction body, which reads a `bool` THEN the system SHALL try the two ranks of the nature or of `Event` first and the two ranks of `V` or `bool` after.
3. IF one rank holds two candidates THEN the system SHALL report `E0164` naming both, and `Tr::f(x)` SHALL select one.
4. IF two inherent `impl`s whose headers overlap (§3.7.6) declare one function name THEN the system SHALL report `E0162` at the second.
5. WHEN a function named `changed`, `prev`, `others` or `inflow` is declared in an `impl` THEN the system SHALL accept it (`E0131` retired), and on a nature it SHALL hide the carrier method, still callable as `Changes::changed(x)`.
6. WHEN `encode`, `decode` or `WIDTH` is used on a concrete type that implements `Repr` THEN the system SHALL resolve it by this lookup.
7. WHEN a trait impl exists in a crate the calling crate does not depend on THEN the system SHALL NOT count it as a candidate.

**NAME-07. Operators are trait functions (P1.10, P1.11; CD-15, CD-16, CD-18, SC-26, S9).**

**Acceptance Criteria**:
1. The system SHALL declare `Add`, `Sub`, `Mul`, `Div`, `Rem`, `Neg` (each `<Rhs = Self, Out = Self>`) and `PartialOrd::{lt, le, gt, ge}` in `std::traits`, and SHALL type every operator as a call of its trait function.
2. WHEN a model implements an operator trait for a type of its crate THEN the operator SHALL call that impl in a reaction, in `analog`, in a const context and under `ddx`.
3. IF an operator is applied to operands with no impl THEN the system SHALL report `E0180` naming the missing impl, and inside a generic body the missing bound.
4. WHEN `%` is applied to two floats of one width (`f16`, `f32`, `f64`, `f128`) THEN the system SHALL give the truncated remainder, with the derivative `∂a − ∂b · trunc(a / b)`.
5. WHEN two `str` values are compared with `<`, `<=`, `>` or `>=` THEN the system SHALL order them lexicographically by code point.
6. IF `<`, `<=`, `>` or `>=` is applied to two `bool` or two `Option<bool>` values THEN the system SHALL report `E0180` naming `PartialOrd`.
7. WHEN two traits give one type a function of the same name THEN the IR function name SHALL include the trait and both SHALL compile.
8. IF two impls of one operator trait for one type have the same `Rhs` THEN the system SHALL report `E0187` at the second (H.10 rule 2), and IF two impls of one operator with different `Rhs` both take the operands THEN the system SHALL report `E0181`.

**NAME-08. Structural types derive; width 0 restricts nothing (P1.12; CD-16).**

**Acceptance Criteria**:
1. WHEN every part of a tuple or an array implements a derivable trait (`PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Hash`, `Debug`, `Default`, `Repr`, `RecordValue`, `TableRow`) THEN the tuple or array SHALL implement it.
2. The system SHALL give `()` every derivable trait, with a `Repr` of width 0, so that `() == ()` is `true`.
3. WHEN a type whose `Repr` has width 0 (`()`, a unit struct, a single-variant enum, `[T; 0]`) is a carried type, a record field or a field of a `#[derive(Repr)]` struct THEN the system SHALL accept it, and a field of type `()` SHALL print `()`.
4. IF `RecordValue` is written in a `#[derive]` THEN the system SHALL report `E0904`.

**NAME-09. Associated constants and Appendix H signatures (P1.13, P1.14; CD-81 item 1, CD-70).**

**Acceptance Criteria**:
1. The system SHALL resolve `MIN`, `MAX`, `BITS` on the integer types and `EPSILON`, `MIN_POSITIVE`, `MAX`, `MIN`, `INFINITY`, `NEG_INFINITY`, `NAN` on the float types (`u8::MAX`, `f64::EPSILON`).
2. The system SHALL type every Appendix H method from its declared signature, with no row "typed by contract": `sum` by `Add` and `Zero`, `fold` by the expected type, `zip` by `IntoIterator<T>`, `and_then` by any `Fn` value.
3. WHEN `parse_table`, `parse_hex`, `table_model`, `logic` or `matches_bits` is called THEN the system SHALL infer its const generics from the expected type and SHALL require its text arguments at stage `const` (`E0188`).

**NAME-10. `as` is the function of an intrinsic trait (P1.15; CD-80).**

**Acceptance Criteria**:
1. The system SHALL type `x as T` as `As<T>::cast(x)`, with one `std` impl per row of §1.4.5 and an impl of `As<uN>` and `As<iN>` for every enum without fields.
2. IF `x as T` has no impl THEN the system SHALL report `E0182`.
3. WHEN `x as T` is written with `x: T` THEN the system SHALL give `x` and the warning `W0101`.

**NAME-11. `||` and `&&` are trait functions (P1.16; amendment A1).**

**Acceptance Criteria**:
1. The system SHALL declare `LogicalOr<Rhs = Self, Out = Self>` and `LogicalAnd<Rhs = Self, Out = Self>` in `std::traits`, each with one function whose right operand is a closure (`fn logical_or<F: Fn() -> Rhs>(self, rhs: F) -> Out`), and SHALL type `a || b` as `LogicalOr::logical_or(a, || b)` and `a && b` as `LogicalAnd::logical_and(a, || b)`.
2. WHEN `a || b` or `a && b` is evaluated with `a` and `b` of type `bool` THEN the system SHALL evaluate `b` only when `a` does not decide the result, by the body of `bool`'s impl, written in MSL (`i < n && xs[i] > 0` does not panic at `i == n`).
3. WHEN `e1 || e2` is written with two `Event` values THEN the system SHALL give an `Event` that fires in a microstep when either fires, and a reaction on it SHALL run once in that microstep.
4. WHEN `e && c` is written with `e: Event` and `c: bool` THEN the system SHALL give an `Event` that fires when `e` fires and `c`, evaluated in that microstep, is true.
5. WHEN an `Event` in a guard or a reaction body is the receiver or operand of a function its own type has no impl of (`!en.changed()`, `if a.rise() || busy { .. }`) THEN the system SHALL read it as the `bool` "fired in this microstep" and use `bool`'s impl (P2.8, the second rank of P1.9).
6. IF `!` is applied to an `Event`, or `&&` or `||` joins a `bool` on the left with an `Event`, outside a guard and a reaction body THEN the system SHALL report `E0180` naming the missing impl (`Not for Event`, `LogicalAnd<Event> for bool`), and SHALL NOT raise `E0440`.
7. WHEN a model implements `LogicalOr` or `LogicalAnd` for a type of its crate THEN `||` and `&&` SHALL call that impl, the right operand passed as a closure.
8. WHEN the Book's listings that write `on a.rise() || b.rise()`, `on d.changed() && en && !en.changed()` or `settle() || ev` are checked and run THEN each SHALL give the result it gives on `main`.

**NAME-12. `?` is the function of `Try` (P1.17; amendment A2).**

**Acceptance Criteria**:
1. The system SHALL declare in `std` the trait `Try<T, R> { fn branch(self) -> ControlFlow<T, R>; }`, the enum `ControlFlow<C, B> { Continue(C), Break(B) }`, and `impl<T, U> Try<T, Option<U>> for Option<T>` with a body written in MSL.
2. The system SHALL give `x?` the meaning `match Try::branch(x) { ControlFlow::Continue(v) => v, ControlFlow::Break(r) => return r }`, with `R` the result type of the enclosing function or closure.
3. IF `?` is written in a function or a closure whose result type has no `Try` impl for the operand THEN the system SHALL report `E0180` naming the missing impl, and IF it is written outside a function and a closure THEN `E0185`.
4. WHEN a model implements `Try` for a type of its crate THEN `?` on a value of that type SHALL call that impl.

**NAME-13. `Option` is an ordinary enum, and `T?` is its type (P1.18; amendment A3).**

**Acceptance Criteria**:
1. The system SHALL declare `Option<T>` in `std` as an enum with `#[derive(..)]`, its Appendix H.4 methods and its impls of `Try`, `Omittable` and `Lift` written in MSL, and SHALL state no rule for `Option` that it does not state for every enum.
2. The system SHALL lay `Option<T>` out by the derived-enum rule of §2: one tag level, true for `Some`, then `T`; the `Option` row of §2's table SHALL become a consequence of that rule.
3. WHEN `T?` is written in a type position (the type of a `let`, a field, a result, a parameter, a param, a generic argument, an `analog` `let`) THEN the system SHALL read it as `Option<T>`, and the POM SHALL keep it as written.
4. WHEN `x as T?` is written THEN the system SHALL read the `?` as the operator applied to `x as T`.

**NAME-14. The constants of `std` (amendment A4).**

**Acceptance Criteria**:
1. The system SHALL declare `PI`, `TAU`, `E`, `SQRT_2`, `LN_2`, `LN_10`, `LOG2_E`, `LOG10_E` and `FRAC_1_SQRT_2` as associated constants of every float type, each the correctly rounded value of its width.
2. The system SHALL declare in `std::constants` `PI`, `EULER_NUMBER`, `ELEMENTARY_CHARGE` (1.602176634e-19), `BOLTZMANN_CONSTANT` (1.380649e-23), `PLANCK_CONSTANT` (6.62607015e-34), `SPEED_OF_LIGHT` (299792458.0), `ELECTRIC_CONSTANT` (8.8541878128e-12), `MAGNETIC_CONSTANT` (1.25663706212e-6), `CELSIUS_TO_KELVIN` (273.15), `AMBIENT_TEMPERATURE` (300.15), `DEFAULT_MULTIPLICITY` (1.0) and `inf`.
3. IF a model names `Q`, `K_B`, `EPS0` or `E` as a constant of the prelude THEN the system SHALL report the unresolved name, and the help SHALL name `ELEMENTARY_CHARGE`, `BOLTZMANN_CONSTANT`, `ELECTRIC_CONSTANT` or `EULER_NUMBER`.
4. The system SHALL hold no constant name in both the prelude and `std::spice::constants`.

**NAME-15. A probe is a function with a bound (amendment A4).**

**Acceptance Criteria**:
1. The system SHALL declare `v`, `i`, `temp` and `pwr` as functions of `std::carriers` bounded by `Potential<Voltage>`, `Flow<Current>`, `Potential<Temperature>` and `Flow<Power>`, and SHALL take no name from an attribute of a nature.
2. IF `v(a)` is written with `a` of a nature that does not implement `Potential<Voltage>` THEN the system SHALL report `E0187`, at a use and in a generic definition alike.
3. WHEN a generic module declares `N: Continuous` and calls `potential` on an `N` THEN the system SHALL check the module once, in its definition, and SHALL instantiate it for every continuous nature; `flow` SHALL ask `N: Conservative`.
4. WHEN a user writes `fn volts<N: Potential<Voltage>>(a: N) -> f64 { potential(a) }` THEN the one definition SHALL read `Electrical`, `VSignal` and a voltage nature the user declares.

**NAME-16. The capabilities of a nature are impls (amendment A4; amends NAME-03 and NAME-04; NAME-14a in the draft).**

**Acceptance Criteria**:
1. WHEN `nature N;` is written, with or without generics THEN the system SHALL accept it as a carrier type that implements `Nature`, and IF a nature is written with a body THEN the system SHALL refuse it at the parse, the help naming the `impl` that replaces each field.
2. IF a nature implements both `Discrete<V>` and `Potential<Q>`, neither of them, `Discrete` for two `V`, `Potential` for two `Q`, `Flow` for two `Q`, or `Flow` without `Potential` THEN the system SHALL report `E0201`.
3. WHEN two continuous natures that implement `Potential<Q>` for one `Q` (and `Flow` for one `Q` where both implement it) are connected THEN the system SHALL accept the connection, and IF their `Q` are two declared types of the same spelling THEN the system SHALL refuse it as it refuses two different natures.
4. WHEN a design is elaborated with its natures written as impls THEN the quantity name, the units and the `abstol` of every unknown in the IR SHALL equal, bit for bit, those of the same design with its natures written with fields on `main`.


**HIST-01. A value has no memory; a carrier has (amendment A4, decision A4.7).**

The value of an expression has no memory. A carrier has: its past in time and its last iterate. An operator that reads
a memory is a function over a carrier, bounded by the carrier's capability. The discrete side already reads so
(`changed`, `prev`, `rise`, `fall` are methods of the carrier) and does not change.

**Acceptance Criteria**:
1. The system SHALL declare `ddt`, `delay`, `last_accepted` and `convolve` in `std::core` as intrinsic functions whose first parameters are a carrier of a nature `N: Continuous` and an optional second one for a branch, and a call of one SHALL place nothing: the design SHALL hold no instance and no path for it.
2. IF one of them is called with an `f64` expression in the place of the carrier (`ddt(c * v(p, n))`) THEN the system SHALL report `E0187`, the help naming the signal that replaces the expression.
3. WHEN a `fn` or a closure that receives a carrier calls `ddt` on it and is called in an `analog` block THEN the system SHALL check, elaborate and run it, and SHALL NOT report `E0350`.
4. WHEN two reads of `ddt(q)` stand in one module THEN they SHALL read one history, kept for the node.
5. The truncation test of a `ddt` SHALL use the `ABSTOL` of the potential of the node's nature, and IF `ddt` is given a tolerance argument THEN the system SHALL refuse the call by the one argument rule (CALL-01).
6. The system SHALL declare `cross` and `limit` in `std::core` as intrinsic functions over a carrier of a nature `N: Continuous` and `above`, `absdelta` and `last_crossing` in `std::analog` over one; IF one of the five is called with an `f64` expression in the place of the carrier THEN the system SHALL report `E0187`; WHEN `on cross(inp, inn)` and `limit(vbe, pnjlim)` over `signal vbe` are elaborated THEN the crossing and the limit of the IR SHALL equal those of `cross(v(inp) - v(inn))` and `limit(polarity * v(b, e), pnjlim)` on `main`; and IF `cross` is read where `a.rise()` of a discrete carrier is refused THEN the system SHALL report the code `rise()` gets there.

**HIST-02. An expression kept over time is a signal, and an explicit node has no unknown (amendment A4, decision A4.7).**

**Acceptance Criteria**:
1. WHEN a signal-flow node has one potential contribution that does not depend on the node's own potential within the solve (§8.3.5), and only its own module reads it THEN the system SHALL hold no unknown and no matrix row for it, and a read of its potential SHALL be the value of that expression.
2. WHEN such a node is defined from `last_accepted` of itself THEN the system SHALL accept it as explicit, and IF the contribution reads the node's own potential within the solve THEN the node SHALL keep its unknown, as on `main`.
3. WHEN a module is written with a signal and `ddt` of it THEN its IR SHALL equal, term for term, the IR of the module written `ddt(expr)` on `main`, for the capacitor (`charge(q) +> capacitance * v(p, n); i(p, n) +> ddt(q);`), the inductor and a nonlinear junction charge.
4. WHEN the host names an explicit node THEN it SHALL read its value at the accepted solution, under the signal's path.
5. WHEN a reaction reads `ddt(q)` THEN it SHALL read the derivative at the instant its event fired.
6. The system SHALL declare in `std::analog` the signal-flow natures `Charge`, `Flux` and `Tracked` (impls of `Potential<Coulomb>`, `Potential<Weber>` and `Potential<Value>`, no `Flow`) and the probe functions `charge` and `flux`, and `idt`, `idtmod`, `slew`, `transition`, the `laplace_*` and the `zi_*` SHALL keep the operands they have on `main`.

**Independent Test**: `piperine check` over `std` alone passes with `BUILTINS`, `CORE_NAMES` and
`CARRIER_METHOD_NAMES` deleted, and with no rule of the compiler that names `Option`; one test from source per AC.

---

### P1: A value with no run-time form is a choice among known leaves (P2)

**User Story**: As a model author, I want closures, texts, templates, iterators, events and references to be ordinary
values I can bind, pass, return and choose, so that no type has a list of positions of its own.

**Why P1**: it replaces the per-kind rules for "hardware is not a value" and the inliners' special cases, and it is
half of the evaluator.

**ELAB-01. Leaf sets, selector, environment (P2.1, P2.2).**

**Acceptance Criteria**:
1. The system SHALL treat a value whose type has no `Repr` and is no `fn` pointer (a `str`, a closure, a template, an instance name, an `Iterator<T>`, an `Event`, a reference, or an aggregate with such a part) as an elaboration value with a finite set of leaves, each leaf a site of the source.
2. WHEN a closure is reassigned under a run-time `if`, reassigned inside a `while`, chosen by a param the host may set, or wraps itself in a run-time loop (`g = |x: u8| g(x) + i`) THEN the system SHALL run it and give the value the source semantics give (probes `m4.msl`, `q1c.msl`: 31 for `g(10)` at `n = 7`).
3. WHEN a closure captures a local THEN the system SHALL capture the value the local had when the closure was made (`let k = 1; let f = |x| x + k; k = 5; f(1)` is 2).
4. IF a call chain through environments passes the call depth of Appendix C.2 THEN the run SHALL fail with `E0105`.

**ELAB-02. A use that reads or calls dispatches (P2.3; CD-70).**

**Acceptance Criteria**:
1. WHEN an elaboration value chosen at run time is called, read, probed, emitted as a text, named as the probe of `ddx`, or is the target of a commit the module drives THEN the system SHALL dispatch on its selector and evaluate the arguments once, before the dispatch.
2. WHEN `mem[addr as usize] <- 7;` is written with `addr` a signal THEN the system SHALL commit to the element the index selects.
3. IF the index of a dispatched commit or read is out of range in the run THEN the run SHALL fail with `E0105`, a literal index (`xs[7] <- 7;`) included.
4. WHEN a guarded commit `if D > 0 { ys[0] <- acc; }` is elaborated at `D = 0` THEN the system SHALL accept it.
5. WHEN a commit's selector is not `const` THEN the drive checks `E0220`, `E0221` and `E0222` SHALL count it as a commit of every leaf of its set.
6. WHEN a param only chooses which node a probe reads (`v(if q > 0.0 { a } else { b })`) THEN the param SHALL stay settable (`structural false`).

**ELAB-03. A use that makes structure needs one leaf (P2.4).**

**Acceptance Criteria**:
1. IF the template at the head of a placement, a connection, the target of a contribution or of a definition, the head of an `on` or a stream name depends on a value later than `const` THEN the system SHALL report `E0133` naming the use and the value (`E0362` for the template, `E0188` for an index that does not fold, `E0602` for the stream name, row 5 of B.2.1; PARA REVISAO).
2. WHEN `let s = Sink(if p > 0.0 { a } else { b });` is written with `p` a param THEN the system SHALL accept it and `p` SHALL be structural.
3. IF `Sink(if sig { a } else { a })` is written with `sig` a signal THEN the system SHALL report `E0133`, although both arms name one node.

**ELAB-04. A loop that makes structure is unrolled (P2.5; CD-65).**

**Acceptance Criteria**:
1. IF the trip count of a loop whose body places, contributes or declares an item is later than `const` THEN the system SHALL report `E0416` (places or contributes; `E0351` is retired, §11 rule 12 having one code) or `E0340` (generation).
2. WHEN the trip count of such a loop reads a param THEN the system SHALL elaborate the loop and the param SHALL be structural.
3. WHEN a loop's body places nothing, contributes nothing and declares no item THEN the system SHALL lower it as a run-time loop, whatever its bounds.

**ELAB-05. The content stage (P2.6; CD-67).**

**Acceptance Criteria**:
1. The system SHALL give an elaboration value the latest stage of its selector, of the values of its environment and of what each leaf reads, a closure's parameters taken as `const`.
2. WHEN a tolerance of `convolve` or the `max` of `delay` is constant during the analysis but is no literal, param or operator THEN the system SHALL accept it.
3. IF `|lag| k * v(a)` is given as the `second_integral` of `convolve` THEN the system SHALL report `E0458`.

**ELAB-06. An elaboration value stands wherever a value of its type may (P2.7; CD-61, QC3, L59, L87, L93).**

**Acceptance Criteria**:
1. WHEN a bundle, an array of carriers, a template, a `str`, a range, an iterator, a closure or an `Event` is bound by a `let`, assigned, passed, returned, stored in an aggregate, matched or chosen by an `if` THEN the system SHALL accept it.
2. WHEN `Range<T>` or `Iterator<T>` is written as a type in a model THEN the system SHALL accept it.
3. WHEN `let c = cross(x);` is written in a body and `on c { .. }` in the `digital` block THEN the system SHALL run the reaction at the crossing.
4. WHEN a `cross` or an `at` is placed in an `analog` block THEN the system SHALL accept it (`E0443` retired), and IF it is placed in a reaction body or a `fn` THEN the system SHALL report `E0350`.
5. WHEN the closure of `map`, `and_then` or `then` is a value that is no closure literal THEN the system SHALL accept it.

**ELAB-07. Reading a reference (P2.8; CD-76).**

**Acceptance Criteria**:
1. WHEN a reference to a discrete carrier or to a param stands where the expected type is not its own reference type THEN the system SHALL read its value (`let c = a;` is a `u8`; `id(a)` infers `T = u8`; `a + b` is the operator of the values).
2. WHEN the position names the reference type (a `let`, a parameter or a result annotated with a nature or bundle type, a parameter bounded by a trait implemented for a nature and not for its value, a connection, the receiver of a carrier method, the target of a commit) THEN the system SHALL keep the reference (`let c: Bit<u8> = a;`).
3. IF an `Event` is read as a `bool` outside a guard or a reaction body THEN the system SHALL report `E0441`.
4. WHEN `..` is written as an expression THEN the system SHALL type it `RangeFull`, with `T` from the expected type or from `contains`.

**ELAB-08. `Repr` is the run-time form (P2.9; CD-134).**

**Acceptance Criteria**:
1. IF an elaboration value is the carried type of a carrier, is committed, or is the payload of a carried value THEN the system SHALL report `E0112` (`E0441` for an `Event`).
2. WHEN a text chosen at run time is a field of an `emit` (`if m > 3 { "pass" } else { "fail" }`, `fn verdict(m: u8) -> str`) THEN the record SHALL carry the text of the leaf the selector names.
3. WHEN a record field is an enum without `Repr` (`enum R { T(str), N(u8) }`) THEN the record SHALL carry its tag and the leaves of the variant.

**ELAB-09. A param of an elaboration-value type (P2.10; L87, L93; amendment A4).**

**Acceptance Criteria**:
1. WHEN a param has type `str`, a template type, a closure type or a module type (`cell: Cell` in the param block of `Top`) THEN the system SHALL accept it and elaborate the placement through it.
2. IF the value bound to such a param has a content stage later than `param` (a closure that probes a node it captured, a reference) THEN the system SHALL report `E0321`.
3. The system SHALL fix the leaf of a param of an elaboration-value type at elaboration, and the metadata SHALL list that param as not settable by the host (the environment of a bound closure is ELAB-12 AC 3).

**ELAB-10. A function pointer is a run-time value (P2.11; L84, L85, §4.7-a, CD-81 item 4).**

**Acceptance Criteria**:
1. WHEN a function item or a closure that captures nothing stands where `fn(..) -> R` is expected THEN the system SHALL coerce it, and a deferred `let` of that type SHALL be a local like any.
2. IF a closure that captures stands where `fn(..) -> R` is expected, or two `fn` pointers are compared with `==` THEN the system SHALL report `E0180`, and `Ir::check` SHALL refuse the comparison in a hand-built IR.
3. IF a `fn` pointer is called before it is assigned THEN the system SHALL report `E0183`.

**ELAB-11. An optional reference has no expression (P2.12; CD-102).**

**Acceptance Criteria**:
1. IF `None` or `Some(n)` is written for a parameter of type `Option<H>` with `H` a reference type THEN the system SHALL report `E0180`.
2. WHEN such a parameter is bound by a reference (lifted by `Lift`, CALL-01) or left out (`Omittable`) THEN the system SHALL accept the call.

**ELAB-12. A closure param is called in `analog` (amendment A4; extends ELAB-09).**

**Acceptance Criteria**:
1. WHEN a module calls a param of closure type in its `analog` block with its ports, or with probes of its ports, as arguments THEN the system SHALL check, elaborate and run it, and each contribution SHALL get the partial of the closure's body against each probe it reads (EVAL-08 AC 3).
2. WHEN `ddx(f(v(a)), v(a))` is written with `f` a closure param THEN the system SHALL give the partial of the body of `f` against its first argument.
3. WHEN the closure captured a param of the placer and the host `set`s that param THEN the system SHALL recompute the environment, the captured param SHALL stay settable (`structural false`), and the leaf SHALL stay fixed.
4. IF the closure bound to a param probes a node it captured, reads a carrier it captured, or reads `now()` or `temperature()` THEN the system SHALL report `E0321`, or `E0323` for an `analysis`-stage read.
5. IF a module is placed in the body of the closure THEN the system SHALL report `E0350`.

**ELAB-13. A read through a parameter is not content (P2.6; amendment A4).**

P2.6 gains the sentence: "A read through a parameter is not content. A probe or a carrier read whose handle is a
parameter of the closure has the stage of that parameter, so it is `const` in the content stage and takes the stage of
the argument at each call."

**Acceptance Criteria**:
1. WHEN a closure whose body probes only its own parameters and otherwise reads only params and constants (`|a: Electrical, b: Electrical| k * v(a, b)`) is bound to a param THEN the system SHALL accept it, and a call of it in `analog` with nodes SHALL have stage `continuous`.
2. IF such a closure probes a node it captured THEN the system SHALL report `E0321`, and IF it reads `now()` THEN `E0323`.
3. WHEN a module with a result is bound where a param of type `F: Fn(..) -> R` is asked THEN the device's call of the param SHALL be a placement, and an `idt` in the placed module SHALL integrate as it does placed by hand.
4. WHEN a closure over a discrete carrier parameter (`|d: Bit, en: Bit| d && en`) is bound to a param and called in a `digital` block THEN the system SHALL accept it, its content stage `const` and the call's stage `discrete`.

**Independent Test**: each probe of the model (`m4`, `q1c`, `e1`, `mem`, `c1`, `c2`, `c2b`, `q3`, `r1`, `l1` to `l3`,
`t1`, `o1`) is a test from source with the result the model states.

---

### P1: One evaluator gives the value language its meaning (P3)

**User Story**: As a model author, I want an expression to mean the same thing in a `const`, a param default, a
definition, a guard, a reaction, `analog` and under `ddx`, so that no position has a sub-language.

**Why P1**: it replaces the constant evaluator and the five inliners, empties the `Constant`, `Pattern` and
`EventFunction` refusal families and most of `Value` and `Analog`.

**EVAL-01. One semantics, one implementation (P3.1; CD-1, CD-17, CD-46, CD-75, CD-78, L86, L92).**

**Acceptance Criteria**:
1. The system SHALL evaluate the value language (expressions, statements, patterns, calls, the methods of Appendix H) with one partial evaluator that every position calls.
2. WHEN `a[i] += x` is evaluated THEN the index SHALL be evaluated once, and the printer SHALL print it once.
3. WHEN an integer wider than 64 bits is an array index or a shift amount THEN the system SHALL saturate it and apply the rule of §1 (an index out of range panics, a shift by `N` or more gives the result §1.5 states).
4. WHEN a `match` over an integer of any width covers every value THEN the system SHALL accept it without a `_` arm.
5. WHEN `parse_hex` fills an array of integers wider than 64 bits THEN the system SHALL accept it.
6. The system SHALL represent `Option` in the IR as an ordinary enum (tag and payload), so that `Option<Option<T>>`, a bundle field `Bit<Option<T>>` read as a value and a function with an `Option` parameter used as a value run.

**EVAL-02. Known value, residual, demand-driven order (P3.2).**

**Acceptance Criteria**:
1. The system SHALL give, for every expression, a residual IR expression, and a known value exactly where EVAL-03 requires one.
2. WHEN the checker needs an array length or a const argument THEN it SHALL call the same evaluator in a mode that builds no IR, and what it learns SHALL be kept in `Types` or a side table, never in the POM.
3. IF a required evaluation reaches itself (`const A: usize = B + 1; const B: usize = A + 1;`) THEN the system SHALL report `E0188` naming the chain.

**EVAL-03. Required, conditional, specialised, residual (P3.3, P3.4).**

**Acceptance Criteria**:
1. WHEN a position admits only `const` (a `const` row of T1, a trip count of ELAB-04, a selector of ELAB-03) THEN the system SHALL evaluate it to a known value, and a panic there SHALL be `E0104`.
2. WHEN the condition of an `if` or `match` whose arm makes structure has stage `const` THEN the system SHALL reduce it, and WHEN its stage is later THEN the system SHALL reduce nothing and every arm SHALL exist.
3. WHEN a function has an elaboration-value type in its signature THEN the system SHALL specialise it once per tuple of type arguments, const arguments and leaf sets, and SHALL call the memoised specialisation with selectors, environments and `Repr` arguments as run-time arguments.
4. WHEN an expression is in no required position THEN the system SHALL lower it as written and SHALL NOT substitute a value it could compute (`if run_time { 1 / 0 } else { .. }` panics in the run with `E0105` only if reached).
5. IF a `[f64; D - 1]` is declared under `if D > 0` whose arms make no structure, at `D = 0` THEN the system SHALL report `E0104`.
6. WHEN a recursion passes one closure down (`apply(f, k - 1, f(x))`) or wraps it at each level (`grow(|x| f(x) + 1, k - 1)`) THEN the system SHALL elaborate one residual recursive function and run it.

**EVAL-04. A const context is the whole value language (P3.5; CD-26, CD-48, CD-54, CD-55, CD-72, CD-73).**

**Acceptance Criteria**:
1. WHEN a form or an Appendix H method legal in a reaction is written in a `const`, a param default, a `where`, an array length, a const generic argument, a discriminant or a width THEN the system SHALL evaluate it (`if`, a block, `checked_add`, `bool::then`, the 32 `f64` methods).
2. IF the keyword `const` is written before `fn` THEN the system SHALL report a parse error `E0900`, and any function whose call the evaluator finishes SHALL be callable in a const context.
3. WHEN a path that resolves to a `const` item is a const generic argument THEN the system SHALL accept it.
4. WHEN an enum has explicit discriminants THEN the system SHALL accept sparse or negative ones only under `#[repr(uN)]`, with `N` up to 128, and SHALL report `E0904` above 128.

**EVAL-05. No position has a sub-language (P3.6; CD-51, CD-77, CD-19).**

**Acceptance Criteria**:
1. WHEN `let`, a pattern, `if let`, a guard, `match`, a loop, `break`, `continue`, `return`, a call of any function or an `Option` binding is written in a definition, a guard, an event argument, a selector, an initial value, a bound param value or an input of a core module THEN the system SHALL accept it, subject to the stage of the position alone.
2. WHEN a pattern of B.3 (literal, string literal, unit struct, range, or-pattern, `@`, struct, tuple struct, array with one `..`, binding) is written where a pattern is THEN the system SHALL accept it, and IF an array pattern has a second `..` THEN the system SHALL report `E0184`.
3. WHEN a `for` iterates an array, a range or an iterator with an irrefutable pattern THEN the system SHALL accept it.
4. IF `break`, `continue` or `return` is written outside its target THEN the system SHALL report `E0185`.
5. WHEN an item is declared inside a block, a literal has the suffix `usize` or `isize`, or a width is a block THEN the system SHALL accept it.
6. WHEN the result of a `limit` is read in a reaction THEN the system SHALL give `x`, the unlimited value.

**EVAL-06. A `const` choice over structure elaborates one arm (P3.7).**

**Acceptance Criteria**:
1. WHEN an `if` or `match` whose arm makes structure has a `const` condition THEN the system SHALL elaborate the arm taken alone: the other arms SHALL be type-checked, make no instance, declare no item and run no reaction.
2. WHEN `let y = if N > 2 { idt(x) } else { 0.0 };` is elaborated with `N = 1` THEN the design SHALL hold no `idt` instance.
3. IF the condition of an `if` or the range of a `for` at the statement level of a module body or of a `digital` block is later than `const` THEN the system SHALL report `E0340`.

**EVAL-07. Limits and termination (P3.8; old Q3).**

**Acceptance Criteria**:
1. IF a required evaluation passes the step limit of Appendix C.2, or one function passes the specialisation limit THEN the system SHALL report `E0106`.
2. IF the nesting of instances passes the instance-depth limit of C.2 THEN the system SHALL report `E0341`.
3. WHEN a recursion makes no structure, in `analog` included THEN the system SHALL lower it as a residual recursive function.
4. IF a recursion's body makes structure and its depth is not `const` THEN the system SHALL report `E0126`.
5. IF a shift amount is negative THEN the system SHALL panic: `E0104` in a required evaluation, `E0105` in a run, naming the shift.

**EVAL-08. `ddx` is the forward tangent of the residual (P3.9; CD-59, L73).**

**Acceptance Criteria**:
1. The system SHALL compute `ddx(e, p)` as the forward tangent of the residual of `e` against the leaf `p`, with the leaf rule of §14.2.3 unchanged (same branch 1, reversed branch −1, other probes and other instances constant, `limit` transparent).
2. WHEN `e` reads a struct, a tuple, an array, an enum, an `Option` or a closure that captured an `f64` THEN the tangent SHALL have the shape of the value (`let k = v(a) * 3.0; let f = |x: f64| x * k; ddx(f(2.0), v(a))` is 6).
3. WHEN a function is called under `ddx` THEN the system SHALL call its tangent function once, which returns the value with its tangent, one tangent function per instantiation.
4. WHEN `ddx` is applied to a name that holds a `ddx` THEN the system SHALL give the second derivative.
5. IF an argument with a tangent that is not identically zero passes through a call of a `fn` pointer under `ddx` THEN the system SHALL report `E0459`.
6. WHEN the flow of a branch with no potential contribution is read THEN the system SHALL give the sum of the module's flow contributions to that branch, and under `ddx` it SHALL be a leaf that contributes 1 against itself.
7. WHEN `i(b, a)` reads the flow of a potential branch declared `(a, b)` THEN the system SHALL give the negated flow.
8. The system SHALL give every `f64` method of Appendix H a derivative in a column of H, `a % b` and `a.rem_euclid(b)` included, and SHALL NOT yield a silent 0 for a form it cannot differentiate.
9. WHEN an operand is differentiated THEN the system SHALL differentiate the placer's expression (`G(v(a) * 5.0, a)` with `ddx(x, v(p))` in `G` is 5).

**EVAL-09. Elaboration equals the run, bit for bit (P3.10; CD-72).**

**Acceptance Criteria**:
1. WHEN an `f64` method of Appendix H is evaluated at elaboration over the `ShiftGenerator` operands THEN the result SHALL equal, bit for bit, the result of a compiled design on the same machine.
2. The system SHALL name the three exposures that remain (`powi`, a cached device library under another `libm`, a literal argument folded by the compiler) in Appendix C.

**Independent Test**: the `Constant`, `Pattern` and `EventFunction` families of `refusal/forms.rs` are empty; the
equality target of EVAL-09 passes; the tangent tests compare against closed forms.

---

### P1: Every expression has a stage and every position a limit (P4, T1)

**User Story**: As a model author, I want one ordered list that says when a value is fixed and one table that says
what each position admits, so that "may I write this here" has one answer and one error code.

**Why P1**: it replaces the five placement matrices, the four function classes and `E0122`.

**STAGE-01. One ordered list of stages (P4.1).**

**Acceptance Criteria**:
1. The system SHALL give every expression a stage on the list `const` < `param` < `analysis` < `discrete` < `solve` < `continuous` < `linearized`, the stage of a compound expression being the latest stage of its parts.
2. The system SHALL classify `temperature()`, `simparam(..)`, `analysis(..)` and `multiplicity()` as `analysis`; a read of a discrete carrier, `prev()`, `others()` as `discrete`; `now()`, `freq()`, `gmin()`, `source_scale()`, `is_static()`, `last_accepted(..)` as `solve`; a probe, `inflow()`, `ddt`, `delay`, `limit`, `noise`, `convolve` as `continuous`; `ddx`, `ac_stim`, `bound_step` as `linearized`.

**STAGE-02. One effect (P4.2).**

**Acceptance Criteria**:
1. The system SHALL track one effect through calls: an expression emits when it calls `emit`, directly or through a function.
2. IF `emit` is written, or reached through a function, outside a reaction and `analog` THEN the system SHALL report `E0601`.

**STAGE-03. One position, one code (P4.3, P4.4).**

**Acceptance Criteria**:
1. WHEN an expression exceeds the stage its position admits THEN the system SHALL report the code of the position (POS-01 to POS-04), whether the expression is written there or reached through a function, a `let` or an operand, and the message SHALL name the chain.
2. The system SHALL NOT raise `E0122`; each of its cases SHALL carry the code of its position.
3. WHEN a function of an `impl` on a module is called THEN the system SHALL judge what it reads at the call site, like any function.

**STAGE-04. `#[stage]` is the contract of an intrinsic (P4.5).**

**Acceptance Criteria**:
1. The system SHALL read the stage of an intrinsic's result and the latest stage each of its parameters admits from `#[stage(S)]` on its `std` declaration, and from nowhere else.
2. WHEN `#[stage]` is left out on an intrinsic item THEN its result SHALL have the latest stage of its arguments.
3. The system SHALL NOT derive any rule from the namespace (`std::core::{solve, analog, structure}`) an item is declared in.

**STAGE-05. A structural param (P4.6).**

**Acceptance Criteria**:
1. WHEN a param is read in a position that admits only `const` (a † row of T1) THEN the system SHALL mark it structural, and SHALL NOT mark it for any other read.
2. WHEN every selector of a branch that has a potential contribution depends on params only THEN those params SHALL be structural (§11 rule 3), as today.

**STAGE-06. `linearized` wherever a run-time value of the module is computed (P4.7; CD-64, reversed by SM-23, user-approved 2026-12-22).**

*Amended by SM-23 (user-approved 2026-12-22): the criteria first said "`linearized` only as written in `analog`"; exception 12 is gone.*

**Acceptance Criteria**:
1. IF `ddx`, `ac_stim` or `bound_step` is written in a reaction THEN the system SHALL report `E0450`, and in a definition `E0336`.
2. WHEN `ddx`, `ac_stim` or `bound_step` is written in a statement of an `analog` block, a body `let`, an operand, an input of a core module or the body of a `fn` called from one of them THEN the system SHALL accept it.

**POS-01. The `const` rows of T1.**

**Acceptance Criteria**:
1. IF the initializer of a `const`, an array length, the bound of a range index, a const generic argument, a discriminant, the `where` of a `fn` or an argument of a `#[stage(const)]` parameter is later than `const` THEN the system SHALL report `E0188`, and a `fn` `where` that is false SHALL be `E0127`.
2. IF an integer or float width is later than `const` THEN the system SHALL report `E0103`.
3. IF the stream name of an `emit` is later than `const` THEN the system SHALL report `E0602`, and IF it is not identifiers joined by `.` THEN `E0607`.
4. IF the argument of `include_str` is later than `const` THEN the system SHALL report `E0611`, and WHEN it is `const` THEN `include_str` SHALL be legal wherever an expression is (`E0610` retired).
5. IF the default of a param is later than `const` THEN the system SHALL report `E0321`, or `E0323` when the excess is an `analysis`-stage read at any depth.
6. IF a module is placed in a `const` row or in a param position THEN the system SHALL report `E0352`.

**POS-02. The `param` rows of T1 (CD-85, CD-88, SC-12).**

**Acceptance Criteria**:
1. IF a bound param value (a placement's block, an alias's block, a template) is later than `param` THEN the system SHALL report `E0321`, or `E0323` for an `analysis`-stage read.
2. IF the `where` of a param reads a later param, a carrier or a probe, or is not `bool` THEN the system SHALL report `E0318`.
3. WHEN a module `where` reads const generics and params THEN the system SHALL check it at instantiation with `E0304`, for a generic and a non-generic module alike.
4. IF the initial value of a signal, a port, a bundle field or a node is later than `param` THEN the system SHALL report `E0210`, or `E0323` for an `analysis`-stage read.
5. IF the `where` of a signal reads anything but the committed value, params and constants THEN the system SHALL report `E0318`.

**POS-03. The `discrete`, `analysis` and `solve` rows of T1 (CD-20, CD-21, CD-38).**

**Acceptance Criteria**:
1. IF a definition, an anonymous definition or the delay of its `after` is later than `discrete` (`y = idt(1.0) > 0.5 after 1n;`, a read of `gmin()`) THEN the system SHALL report `E0336`.
2. IF the argument of an `in` port is later than `discrete` THEN the system SHALL report `E0316`.
3. IF the argument of `at` is later than `discrete`, written there or through an operand THEN the system SHALL report `E0442`.
4. IF the `td` of a `delay` whose `max` is left out is later than `analysis` THEN the system SHALL report `E0452`, and WHEN `max` is given THEN a varying `td` SHALL be legal.
5. IF the selector of a contribution to a branch that has a potential contribution is later than `solve` THEN the system SHALL report `E0414`; two kinds enabled together SHALL be `E0415` at elaboration when every selector is at most `param`, else `E0418` in the run.

**POS-04. The `continuous`, `linearized` and `fn` rows of T1 (CD-37, SC-13).**

**Acceptance Criteria**:
1. IF a reaction body is `linearized`, written there or reached through a function or a `let` THEN the system SHALL report `E0450`, and WHEN a body `let`, an operand of a module with a result, a result expression, the event head of an `on` or an input of a core module is `linearized` THEN the system SHALL accept it (amended by SM-23, user-approved 2026-12-22).
2. IF a module is placed in a reaction body or in the body of a `fn`, a method or a closure, an event source included THEN the system SHALL report `E0350`.
3. IF an expression stands at an `out` port THEN the system SHALL report `E0314`, and at a carrier port that is no `in` port `E0315`.
4. IF a site reached from `analog` writes `sim` or `checks` THEN the system SHALL report `E0603`.
5. IF `<-` or `+>` is written in a block of the wrong kind THEN the system SHALL report `E0404`, in a `fn` `E0121`, and a loose statement in a `digital` block SHALL be `E0434`.
6. WHEN a function is called THEN its body SHALL admit what the call site admits, `linearized` included where the call site admits it (amended by SM-23, user-approved 2026-12-22), and an excess SHALL carry the code of the caller's position.

**Independent Test**: one test per row of T1 with an expression one stage too late, written in place and reached
through a `fn`; both give the row's code.

---

### P1: One rule binds every call, and a placement is an instance (P5)

**User Story**: As a model author, I want a function, a method, a constructor, a core primitive and a placement to
bind their arguments the same way, and every placement to be an instance with a path.

**Why P1**: it removes "hoisted module" and the separate binders, and gives anonymous instances a path the host reads.

**CALL-01. One argument rule (P5.1; CD-14, CD-28, CD-69; amendment A3).**

**Acceptance Criteria**:
1. WHEN a function, a method written `x.f(..)` or `T::f(x, ..)`, a constructor, a core primitive or a placement is called THEN the system SHALL bind arguments positionally, then the optional parameters (the maximal trailing run of parameters whose type implements `Omittable`) by name or left out, a named argument skipping earlier optional ones.
2. WHEN an optional parameter is left out THEN its value SHALL be `Omittable::omitted()`, which is `None` for `T?`; `Option` SHALL be the one `std` type that implements `Omittable`.
3. WHEN an argument does not unify with its parameter's type `P` and exactly one impl `P: Lift<U>` accepts it THEN the system SHALL pass `Lift::lift(x)` (`idt(x, 0.0)` passes `Some(0.0)`); `impl<T> Lift<T> for Option<T>` SHALL be the one `std` impl.
4. WHEN an argument unifies with its parameter's type THEN the system SHALL pass it as it is and SHALL NOT lift it (`idt(x, Some(0.0))`; `None` for an `Option<T>` parameter is `None`).
5. The system SHALL consult `Lift` only for an argument of a call, a connection of a placement and a value of a param block, once and never in a chain, and SHALL NOT consult it for a receiver, an operand of an operator or of `?`, a `let`, a result or a field.
6. IF the parameter's type is a bare type parameter THEN the argument SHALL bind it and no lift SHALL be tried; IF two impls `P: Lift<U>` accept one argument THEN the system SHALL report `E0181`, and IF none does and the types differ THEN `E0180`.
7. IF a named argument is given to a function value (`fn` pointer, `Fn` bound, closure) or to a constructor THEN the system SHALL report `E0140`, and an omitted argument there SHALL be `E0141`.

**CALL-02. Expected types flow inward (P5.2; CD-49, CD-50, CD-52, CD-57, CD-69, CD-71).**

**Acceptance Criteria**:
1. WHEN a literal, `None`, `[]`, `..`, a closure parameter, a generic constructor, a trait function with no `self` (`Default::default()`) or an argument of a generic placement has an expected type THEN the system SHALL check it against that type.
2. The system SHALL infer generic and const arguments from the arguments, the param block and the expected type (`W::<16>::mk(192)` types the literal as `Int<16>`).
3. IF the type of `None`, `[]` or a float literal is fixed only by a later use THEN the system SHALL report `E0181`; inference from later uses SHALL stay for the unsuffixed integer literal and the closure parameter.
4. WHEN `_` is written in the type of a `let`, of a closure or in an expression's generic arguments THEN the system SHALL fill it by AC 1 and AC 2, and IF `_` is written in a signature THEN the system SHALL report `E0181`.

**CALL-03. A placement is an instance (P5.3; CD-11).**

**Acceptance Criteria**:
1. WHEN `M(conns) { block }` is written as a statement, bound by a `let` or inside an expression, and elaborated THEN the system SHALL create one instance of `M` with its own path, params and items, and its records SHALL carry its path.
2. The system SHALL NOT refuse or change the meaning of a placement because of how an implementation fuses it into its placer.

**CALL-04. An operand is a connection; a result is a named value (P5.4; amendment A4).**

**Acceptance Criteria**:
1. WHEN an instance has an operand THEN it SHALL read the argument expression in the placer, at the stage T1 gives it.
2. WHEN the placer reads the result of an instance several times THEN every read SHALL be the same value.
3. IF feedback through an instance has a result that depends on its input within one solve or one microstep THEN the system SHALL report `E0353`.

**CALL-05. A template is a module with some params bound; an alias is an item (P5.5, F8; CD-33, CD-34, CD-35, CD-62).**

**Acceptance Criteria**:
1. WHEN `X { p: v }` is written with `X` a module, an alias or a template value THEN the system SHALL give a template that may be applied again, and `X(conns) { block }` SHALL mean `X { block }(conns)` (`E0361` retired).
2. WHEN an `impl` or an attribute is written on an `alias` THEN the system SHALL accept it as on a module.
3. IF generic arguments are written on an alias or a module with no generic list, or do not match its list THEN the system SHALL report `E0187`.
4. WHEN an alias is declared THEN the system SHALL check its block where it is declared, under the alias's own generics, whether or not a placement uses it.
5. IF the target of an alias is an intrinsic module, a function, a type or a nature THEN the system SHALL report `E0380`.
6. The system SHALL store in the POM only the bindings an alias wrote; the chain to its module SHALL be a derived walk.

**CALL-06. A device's port list holds carriers (amendment A4).**

**Acceptance Criteria**:
1. IF a module declared without `-> T` has a parameter of a value type in its port list THEN the system SHALL report `E0324`, naming the parameter and the two forms that replace it (a param; a result).
2. WHEN a module declared with `-> T` lists parameters of value types after its carrier ports THEN the system SHALL accept them as operands and bind them by the one argument rule (CALL-01).
3. WHEN `in a: Bit<T>` is connected to a discrete expression THEN the system SHALL make the anonymous definition it makes today.

**CALL-07. An operand is the placer's expression (amendment A4).**

**Acceptance Criteria**:
1. WHEN an operator is placed THEN the system SHALL elaborate each operand in the placer, a placement inside the operand being an instance of the placer.
2. WHEN an operand reads a param of the placer and the host `set`s that param THEN the next solve SHALL read the new value, and the param SHALL stay settable.
3. WHEN an operator's body keeps the past of an operand, by an `idt` of it or by a signal of its own that carries it THEN the history SHALL belong to the operator's instance, under its path, one per instance.
4. WHEN `idt(e)` is called with `e` any `f64` expression at most `continuous` THEN the system SHALL accept it and SHALL add no unknown for `e`, and `ddt(p, n)` SHALL be the time derivative of `potential(p, n)`.

**INST-01. Multiplicity is applied by the simulator (amendment A4).**

**Acceptance Criteria**:
1. WHEN a module implements `InstanceMultiplicity` THEN the system SHALL multiply by `M`, the product of `count` over the instance and its ancestors that implement it, every flow contribution and every noise density of the instance and of everything under it.
2. WHEN such an instance probes the flow of its own potential branch THEN the system SHALL give the flow of one copy.
3. WHEN the host reads the flow at a port of such an instance THEN it SHALL read the total.
4. WHEN a design is run with an instance of count `M` and again with `M` instances of count 1 on the same nodes THEN the node potentials, the port flows and the output noise SHALL agree within `ToleranceContract`.
5. WHEN `count` reads a param and the host `set`s it THEN the next analysis SHALL use the new value.
6. IF `count` is not finite or not positive in a run THEN the analysis SHALL fail with `E0105` naming the instance.

**Independent Test**: `s.o(2.0)` with an omitted `Option` parameter; an anonymous `idt(x)` whose signals the host
reads under its own path; `impl` on an alias.

---

### P1: The decided fixes of the language (F1, F2, F4 to F7)

**User Story**: As a model author, I want the decided rules on drives, checks, streams, diagnostics, visibility and
generated items to be what the tool does.

**Why P1**: each is a user decision of 2026-12-10; none follows from a principle.

**OWN-01. Who drives (T2, F1; CD-58).**

**Acceptance Criteria**:
1. IF a module defines or commits to a carrier it does not drive THEN the system SHALL report `E0222`.
2. IF one carrier is driven by both definitions and commits THEN the system SHALL report `E0221`.
3. WHEN a nature has `Resolve` at an instantiation, a generic nature included THEN the system SHALL give one drive to each module that can name the carrier, the `impl` chosen with the nature's arguments.
4. IF a direction is written on a port that is no one-driver port THEN the system SHALL report `E0310`.
5. WHEN an initial value, a definition, a commit or a connection is written for an array of carriers THEN the system SHALL apply it to each element.
6. IF a signal's type, or the element type of its array, is no nature (a value type, a struct of values, a type parameter bound by no nature) THEN the system SHALL report `E0187` naming the discrete form `Bit<T>`.

**OWN-02. What `= expr` means, per drive (T2; CD-7, CD-32, CD-87, CD-126, SC-2, SC-10).**

**Acceptance Criteria**:
1. WHEN a drive has no initial value THEN it SHALL start at the `Default` of the driven type, and IF the type has none THEN the system SHALL report `E0187`.
2. WHEN a carrier is driven by an undelayed definition THEN it SHALL need no initial value (its first evaluation is its first value), and IF an initial value is written on levels such a definition drives THEN the system SHALL report `E0338`.
3. WHEN a module holds no drive of a resolved carrier THEN it SHALL give that carrier no initial value and need none.
4. IF an initial value is given by a module that does not hold the drive, or twice THEN the system SHALL report `E0223`.
5. WHEN an `in` port has `= value` and an instance connects it THEN the connection SHALL give the value, the `= value` SHALL be discarded, and the system SHALL raise the warning `W0301` naming the port.
6. WHEN the top module has an `in` port THEN it SHALL start at its `= value`, else the value the host gave, else `Default`, and IF none exists THEN the analysis SHALL be refused with `E0187` naming the port.
7. IF `= value` is written on a port of a continuous nature or on an operand THEN the system SHALL report `E0311`, and on a bundle port `E0264`.
8. IF a node declared in a body has an initial value that a loop of potential sources contradicts THEN the system SHALL report `E0503`.
9. IF a param has no default and nothing binds it THEN the system SHALL report `E0319`, except a param whose type implements `Omittable`, which SHALL be `Omittable::omitted()` (`None` for `T?` and `Option<T>`).
10. The system SHALL give a param the last value that bound it, in the order default, alias, placement, host.

**CHK-01. `where` is the one check form (F2; CD-13, CD-86, CD-92, SC-4, G2, old Q2).**

**Acceptance Criteria**:
1. WHEN a signal is declared `signal code: Bit<u8> = 0 where code <= 168;` and a reaction commits 100 THEN the carrier SHALL hold 100.
2. IF a commit gives a signal a value for which its `where` is false THEN the analysis SHALL fail with `E0231` naming the carrier, the value and the reaction.
3. IF the initial value of a signal fails its `where` THEN the system SHALL report `E0231` at elaboration naming the carrier and the value.
4. IF a host `set` gives a param a value that fails its `where`, or the `where` of a module that reads it, a scalar param and a leaf of a composite param alike, with or without a device pin THEN the system SHALL refuse the `set` with `E0802`.
5. IF a param fails its `where` at elaboration THEN the system SHALL report `E0317`.
6. IF a model calls `Option::expect` THEN the system SHALL report `E0161`; `unwrap` SHALL stay.
7. IF a signal with a `where` is connected to an `out` port of an instance THEN the system SHALL report `E0318`: every value it has is one its own module commits.

**STRM-01. Streams are global (F4; CD-22, SC-3, H17).**

**Acceptance Criteria**:
1. The system SHALL identify a stream by its name alone across the design, its records in time order.
2. IF two sites anywhere in the design write one stream with a field of the same name and different types THEN the system SHALL report `E0605`, and sites with disjoint field names SHALL be legal.
3. WHEN a stream name is identifiers joined by `.` (`mylib.trace`) THEN the system SHALL accept it as one flat name, and IF it is anything else THEN the system SHALL report `E0607`.
4. WHEN `--stream <name>` names a stream that is also the name of a signal THEN the system SHALL decode and print the stream.
*AC 5 (the record of a host `force` or `release` on `sim`, §19 rule 2 and §23.1.3) moved to the `host-iii` feature with H19, because `force` and `release` are that feature's calls (the orchestrator's ruling of 2026-12-23, PARA REVISAO by the user); a run-time warning on `sim` is DIAG-03 AC 3. AC 6 keeps its number.*
6. WHEN a model writes `emit("log", ..)` THEN the system SHALL accept it; `log` SHALL NOT be reserved.

**STRM-02. What a record carries (F4; CD-68).**

**Acceptance Criteria**:
1. The system SHALL write in every record the time `t` of its time point, the microstep `n` and the path of the instance that emitted it.

**DIAG-01. The grammar is the boundary (F5; CD-39 to CD-44, CD-97, CD-111).**

**Acceptance Criteria**:
1. IF a source holds an uppercase radix prefix (`0X`), a prefixed literal with no digit (`0x_`), a `\u{}` with more than six digits or a leading `_`, `(,)`, `1..=`, `S { a, .., }`, `flip flip`, a trailing expression in `analog` or a tuple index that is not canonical (`t.01`) THEN the system SHALL report a parse error (`E0900`, or the code B.3.6 gives the form).
2. WHEN a doc comment or an attribute is written on `analog for` or `digital for` THEN the system SHALL accept it.
3. IF an attribute has a form its row of A.4 does not state (`#[doc("x")]`, `#[derive = "Repr"]`) THEN the system SHALL report `E0904`.
4. IF `q.0 = 1;` is written among the items of a module body THEN the system SHALL report `E0900` "expected a place".

**DIAG-02. `P` codes mean one thing (F5; CD-81, CD-83, CD-118, L83).**

**Acceptance Criteria**:
1. The system SHALL define the `Pnnnn` codes in §0.3: `P0001` means "valid by the spec, not implemented", a failed invariant is `P0004`.
2. WHEN a form the spec forbids is written THEN the system SHALL report the spec's code and never `P0001` (the six forms of CD-81 and the four of CD-83: `E0180`, `E0183`, `E0103`, `E0184`, `E0243`, `E0311`, `E0112`, `E0204`).
3. IF a call names something that is no function, module, struct, variant or local (`E(1.0)` on an enum name) THEN the system SHALL report `E0161` when the path does not resolve to what the position takes and `E0180` when the value is not callable.
4. IF a trait is used as a type THEN the system SHALL report `E0189`.
5. WHEN the check of a design fails THEN elaboration SHALL NOT run.

**DIAG-03. Warnings are one channel (F5; CD-80, CD-100).**

**Acceptance Criteria**:
1. The system SHALL give every diagnostic a severity; a warning SHALL have a code `Wppnn`, be listed in the spec's tables, and change no result and no exit status.
2. WHERE `--deny-warnings` is given, the system SHALL treat every warning as an error.
3. WHEN a warning is raised in a run THEN the system SHALL write it as a record on `sim`.
4. WHEN the expression of a `cross` is not finite THEN the system SHALL raise `W0501`, the crossing SHALL NOT fire and the analysis SHALL continue.

**DIAG-04. Messages (F5, F6; CD-82, CD-91, CD-93, CD-103, CD-108).**

**Acceptance Criteria**:
1. WHEN the primary span of a diagnostic is in a `std` file THEN the system SHALL print that text and a label at the user's call.
2. IF a method does not exist on its receiver, `str`, a tuple, `()` and a `fn` pointer included THEN the system SHALL report `E0161`.
3. IF a quantity key of a nature (`access`, `units`, `abstol`) is written twice THEN the system SHALL report `E0204`.
4. IF an `extern` declaration has a wrong ABI string or a signature that is not scalar THEN the system SHALL report `E0125`.
5. WHEN `E0705` is reported for an input file THEN the message SHALL carry `file:line`.

**VIS-01. Visibility at every member access (F6; CD-25).**

**Acceptance Criteria**:
1. IF a private field is read, written in a struct expression or named in a struct pattern, or a private method or associated item is used, from outside the module that declares it THEN the system SHALL report `E0161`.

**VIS-02. Coherence (F6; CD-27, CD-36, CD-53).**

**Acceptance Criteria**:
1. IF an inherent `impl` is written outside the crate that declares the type, a nature included, or on a primitive type or a type form outside `std` THEN the system SHALL report `E0187`.
2. WHEN a crate implements a trait of another crate for its own module, nature or alias THEN the system SHALL accept the `impl`.
3. IF two impls of one trait apply to some type, defaults applied to their headers first and a derive counted as an impl THEN the system SHALL report `E0187`.

**VIS-03. Every declaration is checked (F6; CD-29).**

**Acceptance Criteria**:
1. WHEN a crate is checked THEN the system SHALL check every declaration of it, used or not, and report its errors.

**GEN-01. Generated items form arrays (F7.1; CD-3, CD-63, CD-84, L76, L94).**

**Acceptance Criteria**:
1. WHEN an item is declared under a generation `for` THEN the system SHALL declare an array keyed by iteration (`for k in 0..3 { pub signal q: .. }` declares `q[0..3]`), and the parent SHALL reach `m.q[1]`.
2. WHEN an inner `if` elaborates the item for some iterations only THEN the array SHALL hold an element for those iterations alone.
3. IF an element that was not elaborated, or an index out of range, is read with an index known at elaboration THEN the system SHALL report `E0342`, and WHEN the index is known only in the run THEN the run SHALL fail with `E0105`.

**GEN-02. One reach rule (F7.2; L95, L96).**

**Acceptance Criteria**:
1. WHEN a path `a.b[i].c` goes through named or generated instances to a `pub` item THEN the system SHALL resolve it, whatever kind of item it is and whatever its module places (`v(r.h.n)`, a child's node connected to another placement).
2. IF the path names an item that is not `pub` THEN the system SHALL report `E0343`, and IF it names no item THEN `E0161`.
3. The system SHALL let the host reach every item of the metadata, `pub` or not (§21 rule 5).

**GEN-03. The path of an anonymous instance (F7.3; CD-11, CD-120).**

**Acceptance Criteria**:
1. WHEN a placement has no `let` of its own THEN its path component SHALL be `<module>#[<k>]`, `<module>` the name of the module, alias or template-holding name at its head, and `k` its 0-based position as written among the anonymous placements of that name: the module body first, then the behavior blocks in file order.
2. WHEN the head of an anonymous placement is no path (`mk()(x)`) THEN `<module>` SHALL be the name of the module its one leaf resolves to.
3. WHEN an enclosing loop is unrolled THEN the component SHALL append its index, outermost first (`idt#[0][1]`).
4. WHEN a placement is pruned by EVAL-06 THEN its `k` SHALL stay a gap and the host naming it SHALL get `E0801`.
5. WHEN `run` prints its default table THEN it SHALL hide the items of anonymous instances.

**CODE-01. The code map (§1.8 of the model; GAPS "codes").**

**Acceptance Criteria**:
1. The system SHALL NOT raise `E0122`, `E0131`, `E0132`, `E0134`, `E0361`, `E0440`, `E0443` or `E0610`, and the spec's tables SHALL NOT list them.
2. The system SHALL raise each new code from a source in a test: `E0106`, `E0164`, `E0189`, `E0231`, `E0459`, `E0607`, `W0101`, `W0301`, `W0501`.
3. The system SHALL raise from a source every code the spec lists, except `E0123`, `E0124`, `E0371` to `E0374` (owner `foreign-models`) and `E0807` to `E0809` (owner `gradients`), each a row of `code_owners.tsv` naming that feature.
4. The spec SHALL reword the rows `E0125`, `E0126`, `E0133`, `E0162`, `E0185`, `E0188`, `E0210`, `E0304`, `E0318`, `E0380`, `E0382`, `E0441`, `E0450`, `E0457`, `E0601` and `E0611` as the design's code map states.

**EXC-01. Eleven exceptions, listed (§4 of the model, with the amendments of 2026-12-11, A4 included, and SM-23).**

*Exceptions 10 (A4.6) and 12 (SM-23) are deleted; their numbers are not given again.*

**Acceptance Criteria**:
1. The spec SHALL state each of the eleven exceptions of the design as an exception, in the section that owns it, and the design's list SHALL be the complete list of rules that no principle, table or decided fix produces.
2. The spec SHALL state no rule of its own for `||`, `&&`, `?`, `Option` or an event position: each SHALL be the call of a `std` trait (NAME-11 to NAME-13, CALL-01) or a type rule.
3. The system SHALL connect two natures that are one type, and two continuous natures that implement `Potential<Q>` for one `Q` and, where both implement `Flow`, `Flow<Q>` for one `Q`.

**Independent Test**: a test per AC; the code guard of `piperine-repository-guards` lists no retired code and every
new one.

---

### P1: Nothing is refused "not supported yet" (the refusal table)

**User Story**: As a model author, I want every form the grammar derives to run or to be refused with a code of the
spec, so that `P0001` stops being the answer to a valid program.

**Why P1**: the user's mandate of 2026-12-10 ("Implementar TUDO. Sem GAPS.", CD-77). 522 rows today, 496 `Unswept`.

**REF-01. The `Constant` family, 99 rows (P3.5).**

**Acceptance Criteria**:
1. WHEN a row of the `Constant` family is reached THEN the system SHALL evaluate the form; a type error SHALL be `E0180`, a failure a panic `E0104`, a run past the bound `E0106`, and the family SHALL be deleted.

**REF-02. The `Pattern` family, 24 rows (P3.6).**

**Acceptance Criteria**:
1. WHEN a row of the `Pattern` family is reached THEN the system SHALL match the pattern; a pattern over a type it cannot match SHALL be `E0180`, and the family SHALL be deleted.

**REF-03. The `EventFunction` family, 11 rows (P2.2, P2.6; L75).**

**Acceptance Criteria**:
1. WHEN a function returning `Event` has a guarded or binding `match` arm, `if let`, a loop, `break`, `continue`, a bare `return` or a pattern `let` THEN the system SHALL elaborate it, and IF the head of an `on` has more than one leaf set at run time THEN the system SHALL report `E0133`.

**REF-04. The `Value` family, 212 rows.**

**Acceptance Criteria**:
1. WHEN a row of the `Value` family names a form the spec makes legal THEN the system SHALL run the form, and WHEN it names a form the spec refuses THEN the system SHALL report the code the design's refusal map gives its sub-family (`E0112`, `E0121`, `E0125`, `E0133`, `E0140`, `E0161`, `E0180`, `E0183`, `E0185`, `E0187`, `E0188`, `E0189`, `E0222`, `E0342`, `E0343`, `E0404`).
2. The system SHALL keep exactly four rows of the family, `ExternFunction`, `ExternModule`, `CallOfFunctionWithNoBodyExtern` and `CallOfGenericExternFunction`, each owned by `foreign-models` with its GAPS row.

**REF-05. The `Analog` family, 70 rows.**

**Acceptance Criteria**:
1. WHEN a row of the `Analog` family names a form the spec makes legal THEN the system SHALL run it, and WHEN it names a refusal THEN the system SHALL report the code of its sub-family (`E0141`, `E0180`, `E0188`, `E0206`, `E0244`, `E0410`, `E0413`, `E0416`, `E0451`, `E0459`, `E0702`, `E0703`, `E0706`).

**REF-06. The `Digital` family, 31 rows.**

**Acceptance Criteria**:
1. WHEN a row of the `Digital` family names an operation on an array of carriers, a `let` in a definition or a carrier of a single-variant enum THEN the system SHALL run it, and WHEN it names a refusal THEN the system SHALL report `E0112`, `E0187`, `E0188`, `E0211`, `E0224`, `E0230`, `E0342` or `E0105` as its sub-family states.

**REF-07. The `Structure` family, 41 rows.**

**Acceptance Criteria**:
1. WHEN a row of the `Structure` family names a template array, a generated item, an initial value, a param of an elaboration-value type, a const argument or an instance form the spec makes legal THEN the system SHALL run it, and WHEN it names a refusal THEN the system SHALL report `E0126`, `E0180`, `E0210`, `E0311`, `E0314`, `E0342` or `E0353` as its sub-family states.

**REF-08. The `Generics` family, 10 rows.**

**Acceptance Criteria**:
1. WHEN a row of the `Generics` family is reached THEN the system SHALL run the form (`Default::default()`, a discriminant expression) or report `E0161`, `E0180`, `E0187` or `E0904` as its sub-family states.

**REF-09. The `Item` family, 24 rows.**

**Acceptance Criteria**:
1. WHEN an item stands where the grammar does not place it THEN the system SHALL report a parse error or `E0383`, `E0121` or `E0303`; value items in a block SHALL be legal, and the family SHALL be deleted.

**REF-10. The end state is guarded (CD-77).**

**Acceptance Criteria**:
1. The system SHALL hold in `refusal/forms.rs` no row with `RefusalOwner::Unswept` and no row owned by `spec-closure`, and `tests/support/unswept_count.txt` SHALL read 0.
2. The system SHALL pin by a guard the count and the owner of the rows that stay, counting the rows of every owner: six. Four are those of an `extern` item with no body, each owned by `foreign-models`; two are owned by `user`, each by its row of `GAPS.md`: a call of a site function in a closure that is called through its value (L122), and a commit at a run-time index that chooses among more than 4096 elements of one value (L121). Both are refused by name. (**PARA REVISAO**: decided by the coordinator after the independent verification; the criterion said four.)
3. WHEN a phase empties a row of the table THEN the same commits SHALL delete the row.
4. The task breakdown SHALL enumerate, with the outcome of each, the rows no sub-family pattern names (the design lists twenty-one).

**Independent Test**: the guard over `forms.rs`; for each sub-family one test that runs a form and one that shows the
code of a refusal.

---

### P2: Owner, solver, ABI and host defects are fixed as decided (F9)

**User Story**: As a user of the simulator, I want the decided defects of execution, the ABI and the host fixed, so
that runs give the results the spec states.

**Why P2**: no language rule is involved; they do not block the redesign and land after it.

**CORE-01. The instant and time (CD-4, CD-5, CD-6, CD-8, CD-9, CD-89, CD-90).**

**Acceptance Criteria**:
1. WHEN two reactions commit to one signal at one instant THEN the last reaction in source order over the body SHALL win (commit sites numbered in source order; ABI §9.2).
2. WHEN an operating point is computed THEN the definitions SHALL settle before the first solve, and no `cross` SHALL fire from the unsettled state.
3. WHEN a `dc` sweep runs THEN the discrete side SHALL start once per sweep, not once per point.
4. WHEN the step clamp acts at a scheduled reaction THEN the solver SHALL land on the tick, and the reaction SHALL read the solution at that tick.
5. WHEN an analysis has no time (`op`, `dc`, the operating point of `ac`) THEN no `at` SHALL be armed.
6. WHEN a stop time lies between two ticks THEN the system SHALL round it by rule T2 of Part V, and IF it is out of range THEN the system SHALL report `E0502`.
7. WHEN `E0502` is reported THEN it SHALL name the instance, the statement (`at` or commit) and the instant.

**CORE-02. Verdicts and run-time values (CD-10, CD-12, CD-94).**

**Acceptance Criteria**:
1. WHEN a `cover` is never hit THEN the test SHALL NOT fail for it, and the verdict SHALL count its hits by kind.
2. WHEN `clamp` is applied to NaN THEN the result SHALL be NaN.
3. IF `clamp` is called in a reaction with crossed bounds THEN the run SHALL fail with `E0105` and a message of the runtime, not a raw Rust panic.

**CORE-03. Host params and run keys (CD-23, H3, H5, H16, H18).**

**Acceptance Criteria**:
1. WHEN the host prints a param that is not scalar THEN the system SHALL print it leaf by leaf (`Top.p.x`).
2. WHEN the host sets a param with no device pin that nothing derives from THEN the system SHALL accept the `set`.
3. WHERE the run key `ttol` or `dt_min` is given, the system SHALL use it as the session's crossing time tolerance or the transient's minimum step.
4. WHEN a single root file has a stem that is a keyword or `std` (`module.msl`) THEN the system SHALL name its crate `<stem>_` and SHALL NOT report `E0171`.

**CORE-04. The device ABI (CD-24, CD-45, CD-79, CD-98, CD-99, CD-101, SC-31).**

**Acceptance Criteria**:
1. IF a device declares `WHOLE_ARRAY` on `DISCRETE_PIN_CHANGED`, a second writer of one written facet, a `size` that differs from the structure read, or a default shape that fails validation THEN the owner SHALL refuse the device at load or bind, naming the rule.
2. WHEN a device gives an array parameter one value per element (ABI §2.5, the long form) THEN the thunk SHALL accept it.
3. WHEN a device has no reactions THEN the default `react` of the trait SHALL return `FAULT`.
4. The solver SHALL recognise a known-flag layout field by what ABI §5.3 states, for `SESSION_PARAMETER` pins alone.

**CORE-05. The solvers (CD-104, L62, §4.7-c).**

**Acceptance Criteria**:
1. WHEN `cross(a, b)` has no `etol` THEN its default SHALL be the `ABSTOL` of the potential of the nature of `a` (amendment A4: the operand is a carrier, so the quantity is one by construction and the case "else the session default" of CD-104 has no program).
2. IF a `switch` branch joins two floating nodes with an undriven control THEN the solve SHALL fail with `E0503` and SHALL NOT panic.
3. WHEN a `dc` sweep runs a design with a record stream THEN the system SHALL deliver the records, one group per point.
4. WHEN a `dc` sweep writes a record THEN the record SHALL carry the point (the swept param's path and value) and no time, a printed record SHALL start with `@<swept param>=<value>`, and a `finish` SHALL end the sweep at its point.

**Independent Test**: one test from source per AC through `Session`; the ABI cases through `piperine-device-fixtures`.

---

### P2: Fixed point is a library (F3)

**User Story**: As the designer of the buck, I want fixed-point types with operators, so that the PID says what it
means without scale factors in names.

**Why P2**: G1; it rests on the operator traits (NAME-07) and on const expressions in trait arguments (EVAL-04).
Open question 8 was answered (a) on 2026-12-11: the library replaces the core type approved on 2026-11-18.

**FIX-01. `SFix` and `UFix` in `std::values` (F3; G1, old Q1).**

**Acceptance Criteria**:
1. The system SHALL declare `SFix<const N: usize, const F: usize>` and `UFix<N, F>` in `std::values` as structs over `Int<N>` and `UInt<N>` with `#[derive(Repr)]`, written in MSL with no intrinsic.
2. WHEN `SFix::<16, 4>::from(2.5)` is evaluated THEN the value SHALL hold the bits of the `Int<16>` 40, and `to_f64()` SHALL give 2.5.
3. WHEN two fixed values of equal `N` and `F` are added THEN the result SHALL be the sum of their integer values, wrapping as `Int<N>` does.
4. IF two fixed values of different `F` are added or compared THEN the system SHALL report `E0180` naming the missing impl.
5. WHEN `SFix<N, F>` is multiplied by `SFix<M, G>` THEN the result SHALL be `SFix<{N + M}, {F + G}>` holding the exact product.
6. WHEN the buck's PID is rewritten with fixed-point types and the run `startup` runs THEN every record of its `checks` stream and every duty word SHALL equal the `i32` version's, bit for bit.

**Independent Test**: the buck's PID in fixed point against its `i32` run.

---

### P2: The texts agree with the rules (F10)

**User Story**: As a reader, I want the spec, the ABI document and the Book to say what the tool does.

**Why P2**: text only; the Book part ends at the user's Book review gate.

**TEXT-01. The spec's own contradictions (SC-5 to SC-8, SC-11, SC-14 to SC-17, SC-19 to SC-22, SC-24, SC-25, SC-27 to SC-30; CD-95, CD-96, CD-105 to CD-110, CD-119).**

**Acceptance Criteria**:
1. WHEN the feature merges THEN `docs/spec/` SHALL state each of the text decisions above as decided, and no two sections SHALL disagree on them.
2. The system SHALL run `piperine check` over every example of the spec that is marked as a complete program, in a guard (SC-20).

**TEXT-02. The ABI document (CD-112 to CD-117, CD-140).**

**Acceptance Criteria**:
1. WHEN the feature merges THEN `docs/abi/` SHALL state CD-112 to CD-117 as decided, every `ABI §n.m` citation SHALL resolve (guard), and `analysis(Static)` SHALL read `is_static()`.

**TEXT-03. The Book (CD-121 to CD-148, and what the model changes in its listings).**

**Acceptance Criteria**:
1. WHEN the feature merges THEN the Book SHALL state CD-121 to CD-148 as decided, SHALL hold no `.expect(`, no per-instance stream and no `$` path, and every listing SHALL keep its row of `tests/book/inventory.tsv`.
2. WHEN the Book changes THEN the Book and Spec artifacts SHALL be republished and the merge SHALL wait for the user's Book review.

---

### P2: Proof and records

**User Story**: As the maintainer, I want every row this feature claims to close shown closed by a test or a
statement, and the tracking files rewritten.

**Why P2**: it is the last phase; it cannot start before the rest.

**PROOF-01. Four rows decided by a re-run (L58, §4.7-b, D3, H9).**

**Acceptance Criteria**:
1. WHEN `AckWithin`, `limvds` as a function value, integers wider than 64 bits through the compiled backend, a source that raises `E0333`, and generation in a module body are run THEN each SHALL pass, and its GAPS row SHALL be closed naming the test.

**PROOF-02. The unproven rows (U1, U3, U4, U6, U8; SC-22 to SC-25).**

**Acceptance Criteria**:
1. WHEN the feature merges THEN each remaining `.cir` fixture SHALL have an MSL twin under `ToleranceContract`, with no tolerance retuned.
2. WHEN the feature merges THEN the buck's S1 at 3.3 V and S1b SHALL run, and the galleries of Appendices D, E and F SHALL be checked, elaborated and run, `Dram1T1C` with its `analog` block included.
3. The system SHALL hold a test from source naming each Part V rule U6 lists (record order in a microstep, tick rounding T2 to T4, `E0502`, `E0506`, a crossing between sweep points, a rejected step leaving no record).
4. WHEN `ac` runs a design with a digital part, and a `dc` sweep crosses a threshold THEN the results SHALL match the analytic values the tests state.

**PROOF-03. What the old spec still owes (G4, G5, X1, X2, H13, SC-1).**

**Acceptance Criteria**:
1. WHEN a reaction and a param default compute `5000.7 as u10`, `-3.9 as u10`, `f64::NAN as i8`, `-200.5 as i8`, `1e300 as i64`, `-0.5 as u8`, `300u16 as u8`, `-1i8 as u4`, `-1i4 as i8` THEN both SHALL give 1023, 0, 0, -128, 9223372036854775807, 0, 44, 15 and -1.
2. WHEN a reaction and a param default compute `1u8 << 9`, `200u8 >> 8`, `-100i8 >> 9`, `100i8 >> 9` and `1u8 << 300u16` THEN both SHALL give 0, 0, -1, 0 and 0.
3. WHEN the trace of §15.1 runs from source THEN its records SHALL list the instants, the applied values and the reactions in the order §15.1 and `index.md` §0.5 state after their rewrite to the solve-then-react order.
4. WHEN the feature merges THEN Appendix C.2.3 and G.38 SHALL say per item what runs, naming the test, and the twelve bare `VAMS x.y` citations SHALL name the LRM edition.

**PROOF-04. The records (GAPS, ROADMAP, Appendix G, U2, U9, U11).**

**Acceptance Criteria**:
1. WHEN the feature merges THEN `GAPS.md` SHALL list no row of the 48 in scope, SHALL give each of the 35 outside rows the owner this spec names, and its counts SHALL match its rows.
2. WHEN the feature merges THEN Appendix G SHALL record G1 and G2 with the answer, G.67 and G.68 SHALL be closed, and `.specs/STATE.md` SHALL hold the decisions of this feature as `MD` entries.
3. The system SHALL run the full gate of `CLAUDE.md` once, at final verification.

---

**MEM-01. A finished parse holds no memory (added 2026-12-23, a find of the verification of `sc-6-stack`).**
The parser's recursive grammar referred to itself by strong references, so each file's grammar, mostly those of `std`,
stayed on the heap for the life of the process: 4 to 5 MB a design, 7 GB for a test process of 184 designs.

**Acceptance Criteria**:
1. WHEN a text is parsed again and the earlier results are dropped THEN the live heap SHALL be what it was before the parse.

## Changes to programs accepted today

Every program that checks and runs on `main` c4cb78069 and would be refused, or would behave otherwise, after this
feature. The list is §1.10 of the model: it was made from every "error", "removed" and "fixed" row of the coverage and
from the critics' probes. It is what was found; COMPAT-01 makes each phase re-check its part against the test suite.

**COMPAT-01. The list is complete and pinned.**

**Acceptance Criteria**:
1. The system SHALL hold, for every row of the four tables below, a test from source that shows the outcome after the change.
2. WHEN a phase starts THEN its first task SHALL run the test suite of `main` against the phase's rules and list every test whose outcome changes.
3. IF a program accepted on `main` changes outcome and is in no row below THEN the phase SHALL stop, add the row to this section and wait for the user's word on it.

**COMPAT-02. What does not change is pinned too.**

**Acceptance Criteria**:
1. The system SHALL keep the outcome of every program of the "Not a change" list below, each held by a test.
2. WHILE a closure, an iterator or a text is chosen, assigned or built in a loop at run time, the system SHALL keep running it as today, and a param that chooses one SHALL stay settable.

### Removed from the language

| Change | Required by | Requirement |
| --- | --- | --- |
| `const fn` (the keyword); `Option::expect`; order on `bool` and `Option<bool>` | CD-26, CD-92, CD-16 | EVAL-04, CHK-01, NAME-07 |
| Uppercase radix prefixes, digit-less prefixed literals, long `\u{}`, `(,)`, `1..=`, `S { a, .., }`, `flip flip`, a trailing expression in `analog`, non-canonical tuple indexes | CD-39 to CD-43, CD-111 | DIAG-01 |
| `None`, `[]` and float literals typed from later uses; sparse or negative discriminants without `#[repr(uN)]` | CD-49, CD-48 | CALL-02, EVAL-04 |
| The prelude constants `Q`, `K_B`, `EPS0` and `E` (now `ELEMENTARY_CHARGE`, `BOLTZMANN_CONSTANT`, `ELECTRIC_CONSTANT`, `EULER_NUMBER`); `std::spice::constants::{PI, EULER_NUMBER, ROOT_TWO, LOG10_E, LOG2_E, SPEED_OF_LIGHT, CELSIUS_TO_KELVIN}` (read from `std`) | amendment A4 | NAME-14, SM-21 |
| A `nature` declared with fields (`potential:`, `flow:`, `value:`) and the quantity keys `access:`, `units:`, `abstol:`; the author writes `nature N;` and the impls of `Discrete<V>`, `Potential<Q>`, `Flow<Q>`, and a function for a probe name `std` does not declare | amendment A4 | NAME-16, NAME-15 |

### Accepted today, refused after

| Change | Required by | Requirement |
| --- | --- | --- |
| A port, a signal, a `let` or a param named `gnd` (probes `g4`, `g5`, `g7`); the author renames it (`vss`, `gnd_pin`) | SC-9 as decided, `E0457` | NAME-05 |
| A function parameter, a closure parameter, a loop variable or a pattern binding named `gnd` (probes `g3`, `g7`) | the model's extension of SC-9; open question 4 | NAME-05 |
| A named argument in a call of a closure (`f(x: n)`, the name ignored today) | CD-28, `E0140` | CALL-01 |
| `alias D = ddt {};` | CD-33, `E0380`; open question 2 | CALL-05 |
| A `fn` that places a module: `fn acc(x: f64) -> f64 { idt(x) }` called in an `analog` block | CD-37, `E0350` | POS-04 |
| A continuous definition: `y = idt(1.0) > 0.5 after 1n;` | CD-38, `E0336` | POS-03 |
| Forms that pass today's constancy check of `delay` and `convolve` without being shown constant | CD-21, `E0452`, `E0458` | POS-03, SM-08 |
| An initial value on a body node that an ideal source contradicts | CD-7, `E0503` | OWN-02 |
| `= value` on a continuous port or on a bundle port | CD-87, `E0311`, `E0264` | OWN-02 |
| A signal of a type that is no nature (`signal x: f64 = 1.0;`, an array or a struct of values, a `T: Repr`), which is accepted with no diagnostic today: `E0187`, the discrete form being `Bit<T>` | §5.1.4, `E0187` | OWN-01 |
| An initial value of an array of carriers whose length differs from the array's once a param folds (`signal b: [Bit<u8>; n] = [0; 2];` with `n = 3`), which is accepted today with every element 0 or stops with `P0004`: `E0210` | §5.1.5, `E0210` | OWN-02 |
| An inherent `impl` on a nature of another crate: `impl Bit<bool> { fn twice(self) -> bool { .. } }` in a user file (probe `h1`), the spec's `impl Thermal { fn celsius(self) .. }` example, the handle tests of three crates. The author writes a trait of the crate and implements it for the nature | CD-27 applied to natures, `E0187`; open question 5 | VIS-02, NAME-06 |
| An inherent `impl T {}` outside `T`'s crate or on a built-in type; `impl Nature for T`; a repeated generic name; generic arguments on a non-generic alias; two overlapping impls | CD-27, CD-31, CD-35, CD-36; `E0187`, `E0162` | VIS-02, NAME-03, CALL-05 |
| `#[doc("x")]`, `#[derive = "Repr"]`; a quantity key written twice | CD-44, CD-103; `E0904`, `E0204` | DIAG-01, DIAG-04 |
| A private field read, struct expression or struct pattern from outside; an unused declaration with an error | CD-25, CD-29 | VIS-01, VIS-03 |
| Two traits that both give a method to one receiver (the first in declaration order links silently today). One cause is new: the operator traits put `add`, `sub`, `mul`, `div`, `rem`, `neg`, `lt`, `le`, `gt`, `ge` and `cast` among the trait functions of the number types, `logical_or` and `logical_and` among those of `bool` and `Event`, and `branch`, `omitted` and `lift` among those of `Option`, so a user trait with one of these names implemented for one of these types meets them | G.67 closed, `E0164`; open question 5 | NAME-06, NAME-07 |
| Two inherent `impl`s with overlapping headers that declare one function name (probes `d1`, `d3`) | `E0162`; no decision behind it; open question 5 (d) | NAME-06 |
| Two sites anywhere in the design that write one stream with a same-named field of different types (`emit("log", msg: 3u8)` beside `std`'s `log(severity, msg: str)`, probe `s1`, legal today because streams are per instance) | CD-22, `E0605` | STRM-01 |
| A host `set` that fails a param's `where`, in every path | CD-13, CD-86, `E0802` | CHK-01 |
| Hand-written devices: `WHOLE_ARRAY` on `DISCRETE_PIN_CHANGED`, a second writer of a facet, a wrong `size`, an invalid default shape | CD-24, CD-45, CD-99, CD-101 | CORE-04 |
| A value type in the port list of a module with no result (`module Amp(p: Electrical, gain: f64)`); the author writes a param, or gives the module a result | amendment A4, `E0324` | CALL-06 |
| The placements of the sources of `std::spice` as written on `main`: `VoltageSource {}(a, gnd, None)`, `CurrentSource {}(a, gnd, pulse { .. }())`, `BehavioralVoltageSource {}(y, gnd, 2.0 * v(a))`; the waveform is a template param and the expression a closure param | amendment A4 | SM-19, SM-20 |
| A probe or a carrier method on a value of type `N: Nature` in a generic module (`Short<N: Nature>` with `potential(a, b)`); the author writes the bound `Continuous`, `Conservative`, `Potential<Q>`, `Flow<Q>` or `Discrete<V>` | amendment A4 (CD-2 reversed), `E0187` | NAME-04, NAME-15 |
| Two natures connected because their quantity names are spelt alike while each declares its own quantity; a quantity is a declared type and the two natures name one | amendment A4 | NAME-16 |
| `ddt` of an expression (`ddt(c * v(p, n))`, `ddt(l * i(p, n))`); the author declares a signal, contributes the expression to it and reads `ddt` of the signal (`signal q: Charge; charge(q) +> c * v(p, n); i(p, n) +> ddt(q);`), and `ddt(v(a))` is written `ddt(a)` | amendment A4 (A4.7), `E0187` | HIST-01 |
| `delay` of an expression (`delay(2.0 * v(a), td)`); the same rewrite, `delay(v(a), td)` being `delay(a, td)` | amendment A4 (A4.7), `E0187` | HIST-01 |
| `convolve` of an expression; the same rewrite | amendment A4 (A4.7), `E0187` | HIST-01 |
| `cross`, `above`, `absdelta` and `last_crossing` of an expression (`on cross(v(inp) - threshold)`); `cross(v(inp) - v(inn))` is written `cross(inp, inn)`, and any other expression is contributed to a signal first | amendment A4 (A4.7), `E0187` | HIST-01 |
| `limit` of an expression (`limit(polarity * v(b, e), pnjlim)`); `limit(v(a, k), f)` is written `limit(a, f, b: k)`, and any other expression is contributed to a signal first | amendment A4 (A4.7), `E0187` | HIST-01 |
| The tolerance argument of `ddt` (`ddt(x, 1e-9)`); the tolerance is the `ABSTOL` of the nature of the signal | amendment A4 (A4.7) | HIST-01 |
| A placement that binds an array param of a computed length with a value of another length: `c: [f64; N * (N + 1) / 2]` at `N = 3` given five values (accepted today, the length not checked against the folded one); `E0180` naming both lengths | SM-06 AC 2, `E0180` | SM-06 |
| Two lengths of one generic definition written with other tokens that evaluate equal at every instantiation: `[f64; 1 + N]` returned where `[f64; N + 1]` is declared, or `[f64; N]` where `[f64; N + 0]` is (accepted today, compared by value only at an instantiation); `E0180` naming both | SM-06 AC 3, `E0180` | SM-06 |
| A `ddt` or a `noise` in a `while`, a `loop`, a `for` whose trip count does not fold or a `for` that is not over a range (`let n = 2;` then `for j in 0..n`, or `for j in [1.0, 2.0]`, as well as `while n < 2 { s = s + ddt(v(a) * 1m); n += 1; }`, `loop { s = s + ddt(v(a) * 1m); break; }`, `noise(1e-16, None)` in a `while`, `for k in 0..((v(a) * 3.0) as i64) { s = s + noise(1e-16, None); }`), which runs today and reads the one site once per iteration (2 at 3 ms under the ramp `v(a)` = 1 + 1000 t; an onoise² of 4e-16 for two passes over `noise(1e-16, None)`, 9e-16 for the three passes of that `for` at `v(a)` = 1, and 4e-16 for the two passes of `for j in [1.0, 2.0]`), or gives a wrong value with no diagnostic (`ddt(v(a) * 1m)` in that `for` gives 0 at every time point under the ramp, where each pass has a rate of 1): `E0416` naming the site, as a `limit` there is | §11 rule 12, `E0416`; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| A `ddx` that reads its own result through what a `while`, a `loop` or a `for` whose trip count does not fold carries (`while n < 2 { m = m * v(a) + ddx(m, v(a)); n += 1; }`), which runs today with no diagnostic and a wrong value, the `ddx` reading `m` as the expression that bound it (2.043 at `v(a)` = 0.7, where the loop's value is 2.443): `E0416`, each iteration reading a tangent one order higher than the last | §14.2.3, `E0416`; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| A `tf` or a `pz` run that names an entry of `print` (`--analysis tf --input v1 --output mid --print mid`), which runs today and drops the entry: `P0010`, "`mid` is named by `print`, but a `tf` run reports its transfer and its poles and zeros, not probes: an entry of `print` is refused rather than dropped" | SM-03, fail loud; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | SM-03 |
| A closure that captures, chosen at run time by an `if` or a `match` and passed to a parameter of type `fn(..) -> R` or bound by a `let` of that type (`f` chosen by `if v(a) > 0.5` between a closure of `y` that gives `y * k`, with `let k = v(a) * v(a);`, and one that gives `y`, then `apply(f, 2.0)` with `fn apply(f: fn(f64) -> f64, y: f64) -> f64`; `let p: fn(f64) -> f64` bound to an `if` of that closure and `sq`; `apply` of a `match` of that closure and `sq`), which run today with the value of the closure chosen (0.98 for the first at `v(a)` = 0.7): only a closure that captures nothing has a type `fn(..) -> R`, so the value chosen is refused by name, `P0001` "a closure that captures where a function pointer `fn(..) -> R` is expected (only a closure that captures nothing coerces to one) is not supported yet" (L85) | §1.2.10, §1.2.11; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | ELAB-10 |
| A closure that captures that reaches a function-pointer type through another value, which runs today with the value of the closure: the field of a tuple passed to a parameter of type `fn(..) -> R` (`let t = (c, 1.0); apply(t.0, 2.0)`, `c` a closure of `y` that gives `y * k`), a tuple `let` annotated `(fn(f64) -> f64, f64)` bound to `(c, 1.0)`, a local bound to a closure that captures nothing and assigned `c` in a `while` after it is passed to such a parameter, and an `if` whose first arm is a named `fn` and whose other is `c` (0.98 each at `v(a)` = 0.7): whether a closure captures is part of its type, carried by every value it reaches and joined where values meet, so each is refused by name, `P0001` "a closure that captures where a function pointer `fn(..) -> R` is expected (only a closure that captures nothing coerces to one) is not supported yet" (L85) | §1.2.10, §1.2.11; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | ELAB-10 |
| A `fn` whose result type is `fn(..) -> R` and that returns a closure that captures (`fn scaled(k: f64) -> fn(f64) -> f64` giving a closure of `y` that gives `y * k`, then `scaled(v(a) * v(a))(2.0)`, 0.98 today at `v(a)` = 0.7; the callee form `scaler(4.0)(0.35)` of a template test, 1.4 today): the result is a function pointer, so the closure is refused by name where it is returned, `P0001` "a closure that captures where a function pointer `fn(..) -> R` is expected (only a closure that captures nothing coerces to one) is not supported yet" (L85); a closure that captures nothing is returned as before | §1.2.10, §1.2.11; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | ELAB-10 |
| A chain of derivatives that runs today, a differentiating `ddt` whose argument depends on the value of another differentiating `ddt`, whether its value is within the transient tolerance or not: a `ddt` of a `ddt` inline, through a node or a current, in a `for` with a constant trip count once unrolled or under `ddx` (at the default step `ddt(ddt(v(a) * 1u))` under the cubic `v(a)` = 1e9 t³ is off by 0.18 V of 6 V at 1 ms and `ddt(ddt(v(a) / ω²))` under a 1 kHz sine by 0.025 of 1); a differentiator whose output moves a node another differentiator reads, through any element, as a differentiator of 1 + 1e6 t² driving 1 kΩ into 100 nF with a second differentiator of the RC node, which runs today within `TRAN_VOLTAGE` (2·(1 − e^(−t/100 µs)) V); a chain through `delay` (`ddt(delay(ddt(x), 10u))`, up to about 1.4 % off today (−1.4 % to +2.0 % over the run)); and a `ddt` of a `ddt` read only by an `above` event, which fires today at 503.4 µs where its threshold is crossed at 500 µs: `E0512` before the operating point, at every step, naming the `ddt`s by instance and source position; a small-signal analysis runs it, and a `ddt(ddt(..))` of its own unknown, which integrates, runs as today | §17.2 Resolution "a derivative of a derivative", `E0512`; the orchestrator's ruling of 2026-12-13, the user AFK, pending the user's review | EVAL-05 |
| A host write of a tag that names no variant of an enum or an `Option` (`--param Top.q.tag=2`, which reads `None` today) | PARA REVISÃO: the verification of T250 (V4), `E0802` | EVAL-01 |
| A `--param` or a host `set` that makes the `where` of a module over its params false (`E0802`; no one judges it after elaboration today) | CD-86; the rule that a `where` holds for every value | CHK-01 |

### Runs today, behaves otherwise after

| Change | Required by | Requirement |
| --- | --- | --- |
| A module that only reaches a resolved carrier it never writes and gives no initial value holds no drive of it, even when its parent drives it through `inst.name` (it held one at the `Default` of the drive type) | §5.2, `impl Resolve` | OWN-01 |
| An anonymous instance has its own path and params, and its records carry its path (they were its placer's); `<module>$<k>` becomes `<module>#[<k>]`; the default table of `run` hides anonymous instances | CD-11, CD-120 | CALL-03, GEN-03 |
| A stream is one for the design, addressed by name, not per instance | CD-22 | STRM-01 |
| A record carries `t` and `n` (the tick is printed today): every record golden moves | CD-68 | STRM-02 |
| The instance of an arm not taken by a `const` `if`/`match` does not exist: its reactions no longer run or emit | P3.7; open question 17 | EVAL-06 |
| `x as T` with `x: T` warns (`W0101`); a non-finite `cross` expression warns (`W0501`); an `in` port whose `= value` a connection discards warns (`W0301`) | CD-80, CD-100, CD-32 with open question 18 | NAME-10, DIAG-03, OWN-02 |
| `Tr::f(c)` with `c` a discrete carrier and `Tr` implemented for both the nature and its value calls the nature's impl; today it calls the value's (probe `r2`: `Tw::twice(c)` is 2 today, 1 after, as `c.twice()` already is) | P1.9 | NAME-06 |
| A param read only by a condition or index that chooses which node a probe reads is structural today and settable after: `info` prints `structural false` and a host `set` stops being `E0803` (probe `q3`). A relaxation | P2.3 | ELAB-02 |
| Results that move because a defect is fixed: commit-site numbering (CD-4), definitions settled before the first solve (CD-5), the discrete side per sweep (CD-6), landing on the tick (CD-8), no `at` in a timeless analysis (CD-9), verdicts by kind (CD-10), `clamp` of NaN (CD-12), the default `etol` (CD-104), stop time rounding (CD-89) | each entry | CORE-01, CORE-02, CORE-05 |
| The code of a diagnostic, for a program refused before and after: `E0122` becomes the code of the position; `E0443` for a `cross` or `at` placed in a reaction body becomes `E0350` (probe `cr`); `E0210` for an `analysis`-stage read in an initial value becomes `E0323`; `!` on an `Event`, or a `bool` on the left of `&&` with an `Event` on the right, outside a guard and a reaction body: `E0440` becomes `E0180`; `?` in a function whose result type is not an `Option`: `E0185` becomes `E0180` | P4.4, P2.7, SC-12, amendments A1 and A2 | STAGE-03, ELAB-06, POS-02, NAME-11, NAME-12 |
| A single root file named by a keyword (`module.msl`): `E0171` today, the crate `module_` after | H18; open question 21 | CORE-03 |
| A device of `std::spice` that implements `InstanceMultiplicity` reports its named `let`s per copy where it reported totals, at `m` other than 1; node potentials and port flows do not move | amendment A4 | INST-01, SM-22 |
| The `temper` argument of the closure of a behavioural source of `std::spice` is the temperature of the run, set for an analysis or the circuit, where it was the fixed param `temp`, 300.15 K in kelvin, whatever the run's temperature | amendment A4; PARA REVISAO (T481) | SM-19 |
| A signal-flow signal whose one driver does not read it is no unknown of the solve: it leaves the count of unknowns and the convergence test, and reads the same value. A `ddt`, a `delay`, a `convolve`, a `cross` and a `limit` are no instances: their `#[k]` paths leave the instance list, and a `cross` read in a `fn` or a reaction body gets the code an edge of a discrete carrier gets there, no longer `E0350` | amendment A4 (A4.7) | HIST-01, HIST-02 |
| A bound param value of a placement is judged by the checker at stage `param` (§8.1.19), where the elaborator judged it after: a port, a signal or a probe in it is `E0321` from the checker, and an `analysis`-stage function in it (`now()`, `temperature()`) is `E0323` where it was `E0321` (`Leaf { r: now() }`) | SM-04 | SM-04 |
| A placement of a module with a value input and no result, whose value inputs are param values, is an instance with its own path and body, holding each value input as a param, where its body was hoisted into its placer's (`let a = Amp(1.0, s);` is the instance `Top.a`); a value input that reads the placer's state is still hoisted | SM-11 | SM-11 |
| A `ddx` of a `let` assigned again after it is bound reads the value last assigned, where it read the expression that bound it and lost the assignment; after a loop that assigns it with no constant trip count it reads the loop replayed (the row of a `ddx` inside a loop that stays a loop, below) | SM-02, phase 1a verification V-10 | SM-02 |
| A `ddx` inside or after a loop that stays a loop (a `while`, a `loop`, a `for` over a run-time range) of a local the loop assigns: today `let y = v(a); while n < 2 { y = y * 3.0; s = s + ddx(y, v(a)); n += 1; }` with `v(o) +> s` is refused when the run builds, `rustc` refusing the generated source (`E0425` "cannot find value `a` in this scope", reported as a transpiler defect), where the loop's value is 3 + 9 = 12; when `y` is read after the loop too (`v(o) +> s + y`) it runs with no diagnostic and reads the local as the expression that bound it, `s` being 2 (8.3 = 2 + 6.3 where it is 12 + 6.3 = 18.3), and `ddx(y, v(a))` after that loop gives 1 where it is 9; after, it reads the forward tangent the loop carries, a twin beside each local the loop reads, each name a pattern binds included, and a twin of each twin, so a `ddx` of a `ddx` is the second derivative; a `ddx` read after the loop reads the loop replayed with its twins; a `ddx` that reads its own result through what the loop carries is `E0416` ("Accepted today, refused after") | §14.2.3 | EVAL-08 |
| A `noise` in a `for` with a constant trip count is one source per copy, where the copies are one source read again today (`for j in 0..2 { s = s + noise(1e-16, None); }`: an onoise² of 2e-16 after, 4e-16 today), because correlation is instance identity (§14.8.2) | §11 rule 12, §14.8.2; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| The code of a placement of a module in a loop whose trip count is not a constant, a program refused before and after (`for k in 0..(v(a) as u8) { let y = Lag(v(a)); }`, `let y = Lag(v(a));` in a `while` or a `loop`): `E0351` becomes `E0416`, the one code of §11 rule 12, and `E0351` is retired | §11 rule 12, `E0416`; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | ELAB-04 |
| A `delay` or a `convolve` in a `for` with a constant trip count is one site per copy, each over its own copy's input and delay time, where today every copy reads the site the first copy made, over the first copy's input and delay time, with no diagnostic (`for j in 0..2 { s = s + delay(v(a) * (j as f64 + 1.0), 1n); }` at `v(a)` = 0.7: 2.1 after, 1.4 today; the same with a `convolve` of that input whose steady gain is 1; `for j in 0..2 { s = s + delay(v(a), (j as f64 + 1.0) * 1m); }` under the ramp `v(a)` = 1 + 1000 t: 10 + 9 = 19 at 10 ms after, 10 + 10 = 20 today) | §11 rule 12 ("one copy per iteration"); the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| A `ddt` in a `for` with a constant trip count whose input reads a local the loop assigns (`let k = 1.0; for j in 0..2 { s = s + ddt(v(a) * 1m * k); k = k + 1.0; }`) reads, in each copy, the value its iteration left in the local (1 + 2 = 3 under the ramp `v(a)` = 1 + 1000 t), where today every copy runs with no diagnostic and reads the local as the expression that bound it (1 + 1 = 2) | §11 rule 12, §14.2.3; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| The code of a diagnostic, for a program refused before and after: `_` in the signature of an item (the result or a parameter of a `fn`, a type inside one, the type of a `const`; `fn mku(k: f64) -> _`): `P0001` "inferred type `_` is not supported yet" becomes `E0181` "`_` in the signature of an item: an item's types are written (§1.2.12)" | §1.2.12; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | CALL-02 |
| The code of a diagnostic, for a `ddt` of a `ddt` that fails its transient today (at the default step, `E0508` at the smallest step under the ramp `v(a)` = 1 + 1000 t, on a node held at 1 V and for `ddt(ddt(ddt(v(a) * 1n)))` under the ramp and the parabola; the step budget spent for `ddt(ddt(v(a) * 1u))` under the parabola `v(a)` = 1 + 1e6 t² and for the third derivative under the cubic and a 1 kHz sine; and a `slew` of a value a differentiator moves, whose own `ddt` differentiates it, the step budget spent at 2e-9 s): `E0512` before the operating point, naming the `ddt`s by instance and source position | §17.2 Resolution "a derivative of a derivative", `E0512`; the orchestrator's ruling of 2026-12-13, the user AFK, pending the user's review | EVAL-05 |
| A `ddx` of a local that a `loop` assigns by its break value (`m = loop { n += 1; if n > 2 { break v(a) * v(a); } }` then `ddx(m, v(a))`), or of a `let` bound to such a `loop`, which on `main` runs and reads 0 whatever the break value (a silent 0 where the derivative is 1.4): the replay after the loop carries the break value, so the `ddx` reads the derivative of the value the loop gives | §11 rule 12, Part IV §14.2; PARA REVISAO (T506) | EVAL-08 |
| A host names the leaves of an `Option` as every enum's (the variant column is the value's path, then `Some.0`; `tag` for `--param`), not `o.some` and `o.value`, and JSON Lines writes a `Some` of an `Option` as `{"Some": x}` | PARA REVISÃO: the verification of T250 (V4, V9) | EVAL-01 |
| A param that chooses the kind of a branch through a body `let` or an `if` is structural, as one the selector reads directly already is: with `module Sw(a: Electrical, b: Electrical) { short: f64 = 1.0; let closed = short > 0.5; }` and `analog for Sw { if closed { v(a, b) +> 1.0; } else { i(a, b) +> 0.0; } }`, a `set` of `short` during a run is taken today and the branch changes kind in the run; after, the kind is fixed at elaboration (the body is a variant of `short`) and that `set` is `E0803`. A `short` given before the run chooses the same branch in both | §11 rule 3, §8.1.2 (T896). Approved: 2026-12-23 - user: "Ah sim, concordo" | EVAL-04 |
| An index of an array of arrays of carriers that the run computes past an inner level (`g[r][c]` with `c` past the length of a row): it read the element of the next row, and it ends the run with `E0105` | §1 rule 11; T324. Approved: 2026-12-23 - user: "Aprovo as três mudanças" | GEN-01 |
| The code of a diagnostic, for a program refused before and after: an item a child of an instance does not have is `E0161` and one not elaborated `E0342`, where both were `E0343`, which keeps the item that is not `pub` (§8.2.8); a param of a type that holds no value (`Electrical`, `[fn(f64) -> f64; 2]`) is `E0180` and a `let` that reads itself through a child of its own module `E0332`, both `P0001` before | T325 and T326. Approved: 2026-12-23 - user: "Aprovo as três mudanças" | GEN-02 |
| A param read only by the default of a later param that is not fixed at elaboration is structural today and settable after: `info` prints `structural false` and a host `set` stops being `E0803` | §8.1.2, §8.1.16, MD-105 (`live-param-defaults`, LPD-01, LPD-08). PARA REVISÃO | GEN-02 |

### Refused today, legal after, with no decision behind it

Each of the first six removes an exception (open question 14); the seventh row is the user's amendments of 2026-12-11 and the last two are amendment A4.

| Change | Required by | Requirement |
| --- | --- | --- |
| A function named `changed`, `prev`, `others` or `inflow` in any `impl`, of a value type too (`E0131` today, probe `o3`); on a nature it hides the carrier method, still called by path | P1.9 | NAME-06 |
| A literal index past the end of a commit target, `xs[7] <- 7;` (`E0104` today, probe `c3`): a panic in the run if reached | P2.3, CD-70 | ELAB-02 |
| `()` as a record field (`E0606` today), as a carried type (`E0112`) and as a field of a `#[derive(Repr)]` struct (`E0110`) | P1.12 | NAME-08 |
| A reference to a discrete carrier bound, passed or returned where the type is written: `let c: Bit<u8> = a;`, `fn pass(c: Bit<u8>) -> Bit<u8>` (`E0133` today, probe `l3`) | P2.8 | ELAB-07 |
| A `cross` or an `at` placed in an `analog` block (`E0443` today, probe `ca`) | P2.7, T1 | ELAB-06 |
| A constant or a trait `impl` on a nature or a bundle (`E0132`, `E0134` today) | P1.9, P1.10 | NAME-06 |
| `T?` as a type in any type position (a parse error today); a model's own impl of `LogicalOr`, `LogicalAnd`, `Try`, `Omittable` or `Lift` | amendments A1 to A3 | NAME-11 to NAME-13, CALL-01 |
| A closure that takes carriers and probes them (a parameter `a: Electrical` and the body `v(a)`), in an `analog` block and as the value of a param; a param of closure type called in `analog`; a model's own impl of `Potential<Q>`, `Flow<Q>`, `Discrete<V>` or `InstanceMultiplicity`, and its own probe function | amendment A4 | ELAB-12, ELAB-13, NAME-16, NAME-15, INST-01 |
| `ddt`, `delay`, `last_accepted`, `convolve`, `cross` and `limit` over a carrier in a `fn` or a closure: `fn rate_of(a: Electrical) -> f64 { ddt(a) }`, and a closure over a control net that calls `ddt` as the `value` of a behavioural source (`E0350` today) | amendment A4 (A4.7) | HIST-01, SM-19 |
| A flow probe read as a value, `let x = i(a, b);` or `Sink(i(a, b))` (`P0001`, "flow probe read as a value is not supported yet", today): it is an `f64`, and the flow of a branch without a potential contribution is refused by name | SM-10 | SM-10 |
| A closure called, or an `Option` bound by a `match`, in the input or the steady gain of a `convolve` (`P0001` today, GAPS L103) | SM-08 | SM-08 |
| A `delay` input that binds a local of its own (an `Option` compared, an array summed, an `Option` mapped, a closure passed as a value; `P0001` today, `ClosureOrOptionBindingInsideDelayInput`): the delay site keeps those locals in its own table and the input elaborates, by value the delayed inline form | spec-closure phase 3, GAPS L103 | SM-08 |
| A `convolve` input that binds a local of its own (an `Option` compared, an array summed, an `Option` mapped; `P0001` today, GAPS L103): the convolution site keeps those locals in its own table and the input elaborates, by value the input itself through a unit steady gain | spec-closure phase 3, GAPS L103 | SM-08 |
| The sensitivity of a param through a convolution (refused naming the term and `L102` today) | SM-07 | SM-07 |
| `ddx(e, p)` of an `e` that reads the result of a `limit` (`P0004` today, in a noise density and a delay input too) | SM-02 | SM-02 |
| A `ddx` through a `fn` whose body has a `while`, a `loop`, a `break`, a `continue`, an early `return`, a pattern `let`, an `if let`, or an assignment to a local, a field or an element (`P0001` today naming the form, GAPS L74; the IR's differentiator refused `an assignment`) | SM-05 | SM-05 |
| A `ddx` of an expression read after statements of the `analog` block that bind locals (the IR's differentiator refused `a local outside a function`, and a `while` or a `loop` standing outside a function, `a loop`): the tangent of the statement prefix is written beside it, with the leaf rule of §14.2.3 unchanged | EVAL-08 | EVAL-08 |
| A recursive function under `ddx` has a recursive tangent function in the IR, where the IR's differentiator refused `a recursive function`; `Ir::check` still holds §3 rule 12 against a recursion that `analog` reaches (E0126 of the elaborator), so the recursion of a program is unrolled before the differentiator sees it and no program changes outcome | EVAL-08 | EVAL-08 |
| A call of a named function used as a value, or of a closure bound by a `let` of the `analog` block, under `ddx`: the IR's differentiator refused `a closure or a call through a function value`, and now carries the tangent through what the closure captured; a closure the checker types as a `fn` pointer stays refused by name. From source the elaborator refused the same form by name today, `P0001` "a closure or a call through a function value is not supported yet" (`ddx(f(2.0), v(a))` with `f` a closure of `x` that gives `x * k` and `let k = v(a) * 3.0;`, and a closure called under a `ddx` in a loop), and after it gives 6 at `v(a)` = 0.7 | EVAL-08 | EVAL-08 |
| A `ddx` through `x.rem_euclid(d)` (the IR's differentiator refused `a euclidean remainder`, named `P0001` by the elaborator): its derivative is `dx - dd · signum(d) · floor(x / abs(d))`, held with every other `f64` method of Appendix H.2 to its derivative column; `powf` and `min`, `max` follow that column at `x = 0` and against a NaN operand | EVAL-08 | EVAL-08 |
| The flow of a branch the module gives no potential contribution, read as a value or by the derivative of a `ddx` (`ddx(i * i, i)`, `pwr(t)` of a flow branch; `P0001` "a flow probe of a branch without a potential contribution" and "reads the value of the flow of a branch with no potential contribution" today), is the sum of the module's flow contributions to it, and elaborates; a contribution that reads the flow of its own branch is the new `E0353` | EVAL-08 | EVAL-08 |
| A `fn` called under `ddx` whose body has a `while`, a `loop`, a `break`, a `continue`, an early `return` in a loop, a `for` whose bounds do not fold, an `if let` or a `let` of a pattern (`P0001`, "a `while` or `loop` in a `fn` called inside a `ddx`" and its six siblings, today) elaborates: the call is left to the differentiator and the derivative is a call of the tangent function of the `fn`, equal to the closed form | SM-05, REF-05 | SM-05 |
| An `Option` `let` of the `analog` block read in a `ddx` value (`let held = Some(v(a) * v(a)); ddx(held.unwrap_or(0.0), v(a))`; `P0001` "this form of an `Option` value" today) elaborates: the `let` is read as its source there, so its tangent is that of its payload | EVAL-08 | EVAL-08 |
| A `ddx` through a float `%` (`ddx(x % y, x)`; `P0001` "a form of the derivative with no rule" naming `a remainder` today) elaborates: its derivative is `da - db * trunc(a / b)`, the rule of the runtime's `RealDual` | SM-16 | SM-16 |
| `%` of two floats of any width (`P0001` "operator `%` is not supported yet" today) checks as the truncated remainder with the sign of the dividend (§1.5.22), exact in every width (`f16`, `f32`, `f64`, `f128`): `a % 2.0` in a function body gives `E0180` alone and no `P0001`, and `true % false` is `E0180` alone; the `Value` row of the refusal ledger `OperatorRemainder` is deleted | SM-16 | SM-16 |
| `7.5 % 2.0` in a reaction runs and gives 1.5 where it was `P0001` "operator `%` is not supported yet" (the Book row `let p = 7.5 % 2.0;` of `tests/book/language.rs` is the test `the_remainder_of_two_floats_runs`; the Book review gate applies) | SM-16 | SM-16 |
| `ddx` through `table_model(x, table, control)` (`P0001` "a form of the derivative with no rule" naming `a `table``, today): its derivative is the slope of the interpolant at `x` times the tangent of `x` (§22.2.15 rule 5), and the derivative of that the derivative of the next order, so a `ddx` of a `ddx` of a table runs to any order | EVAL-08 | EVAL-08 |
| `ddx` of a block that binds a `let` in its first argument (`ddx({ let t = 2.0 * v(a); t * t }, v(a))`, 5.6 after at `v(a)` = 0.7; `P0001` "a block with `let` outside a function is not supported yet" today, and so with a `while` in the block, `ddx({ let m = 1.0; let n = 0; while n < 3 { m = m * v(a); n += 1; } m }, v(a))`, 1.47 after, held by `bound_locals.rs::a_loop_that_assigns_a_let_a_loop_reads_runs_and_a_block_of_a_ddx_argument_assigns_its_local`, `BenchG42`): the `let` is read as its source, as in the argument of an event; a `loop` that yields a value there is differentiated as written, its tangent statements bound in locals the body declares | EVAL-08 | EVAL-08 |
| A call through a `fn` pointer chosen at run time under `ddx`, whose arguments do not move with the probe (`ddx(f(2.0) * v(a), v(a))` with `f = if v(a) > 0.0 { sq } else { cube }`; `P0001` "a call inside a `ddx` that expands to no expression" today) has the tangent 0 and runs (4 at `v(a)` = 0.7, where `f` is `sq`); one whose argument moves is refused by the new `E0459`, where it was the same `P0001` | EVAL-08 | EVAL-08 |
| A `let` of a name or of a tuple, an `if` and a `match` in the argument of an `at` (`P0001`, "a `let` in the argument of an event", today) | SM-15 | SM-15 |
| A carrier's initial value in generation that reads both the loop variable and a param, `for j in 0..2 { signal s: Bit<u8> = (j as u8) + n; }` (`P0001`, "a carrier's initial value that reads a param", today, GAPS L97) | SM-09 | SM-09 |
| A library function that calls an `f64` method (`.sin()`, `.ln()`, `.powi(n)`, `.is_nan()` and the rest of Appendix H.2) read by a `const` or by the value bound to a param of a placed module (`P0001`, "this method in a const expression", today): it is evaluated at elaboration, bit for bit with the same call in a run | SM-17 | SM-17 |
| A param value of an inlined placement (a module with a result, `laplace_nd` among them) that reads a param or a body `let` of its placer, `laplace_nd::<1, 2>(v(inp)) { num: [1.0], den: [1.0, tau] }` with `tau = r * c` (`P0001`, "a param value of a placed module that reads a param", today, GAPS L101): it is read in place, over the placer's params | SM-04 | SM-04 |
| A `ddx` through a `fn` whose body ends in a `loop` that only a `return` leaves (a Newton iteration, `loop { let next = ..; if next >= r { return r; } r = next; }`; `rustc` refused the generated source today, "type annotations needed"): it compiles and gives the slope | SM-05 | SM-05 |
| The host's `i(v1)` and a transfer whose input is `v1`, for a source whose only potential contributions are under a condition (`if dc.is_some() && !analysis(Analysis::Transient) { v(p, n) +> .. } else { v(p, n) +> .. }`, a switch branch; `E0801` "the instance has no potential branch" and `P0010` "`input` must be a voltage source" today): the switch branch's private flow is read | SM-11 | SM-11 |
| A `limit` inside a `for` with a constant trip count (today `P0004`, "limit site 0 under an `if` or a short-circuit operator has no `enabled`", when nothing else in the body unrolls the loop, and the transpiler's `Unsupported`, "two functions that print as `d_limit`", when something does and a `let` binds the `limit`, each copy printing one function): the loop unrolls, one site per copy; a `limit` in a `while`, a `loop` or a `for` whose trip count does not fold is `E0416` (`P0004` today in a `while` and in a `for` over a probe-derived range) | §14.7.5a, `E0416` | EVAL-08 |
| A `ddt` whose input reads the variable of a `for` with a constant trip count (`for j in 0..2 { s = s + ddt(v(a) * 1m * (j as f64 + 1.0)); }`; `P0001` today): the loop unrolls, one site per copy, each reading its own `j` as a constant (1 + 2 = 3 under the ramp `v(a)` = 1 + 1000 t) | §11 rule 12; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| A pattern `let` over a local assigned before it, read by a `ddx` (`let t = (v(a), 2.0); t = (v(a) * v(a), 3.0); let (p, q) = t; v(o) +> ddx(p * q, v(a));`; `P0001` "a name with no value here" today): the names the pattern binds read what the assignments before it left in the local (4.2 at `v(a)` = 0.7) | §14.2.3; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| A `noise` whose density reads the variable of a `for` with a constant trip count (`for j in 0..2 { s = s + noise(1e-16 * (j as f64 + 1.0), None); }`; `P0001` "a name with no value here" today): the loop unrolls, one source per copy, each density read with its own `j` as a constant (an onoise² of 1e-16 + 2e-16 = 3e-16) | §11 rule 12, §14.8.2; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| A trait method with generic parameters of its own and its `impl` (`trait Sc { fn sc<const K: usize>(self, a: [f64; K]) -> f64; }` and `impl Sc for G { fn sc<const K: usize>(self, a: [f64; K]) -> f64 { self.g * a[0] } }`; `E0187` today, "`impl Sc for G`: `sc` has the type …, the trait gives it …" with the two types printed alike): the trait method's parameters stand for the `impl` method's, position by position, so the signatures are equal and the program checks and runs (`G { g: 2.0 }.sc([v(a), 1.0])` is 1.4 at `v(a)` = 0.7); lengths swapped in the `impl` are still `E0187` | §3.7.4, SM-06 AC 3; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | SM-06 |
| A `ddx` of a form that binds a local of its own, read by a contribution, as the input of a `delay` or as the input of a `convolve` (`ddx(Some(v(a)).map(sq).unwrap_or(0.0), v(a))`, `sq` a closure that squares its argument, and `ddx([v(a), v(a) * v(a)].iter().sum(), v(a))`, `P0001` "a block with `let` outside a function is not supported yet" today; `ddx(if Some(v(a)) == None { 1.0 } else { v(a) * v(a) }, v(a))`, `P0004` "local 0 out of range (0 locals)" today): the locals the argument binds take ids after those of the table the body or the site holds, and it gives the derivative (1.4, 2.4 and 1.4 at `v(a)` = 0.7, each at the body and through each site) | §14.2.3; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| An array `let` of the `analog` block read in a `ddx` value, its source assigned after it is bound (`let m = v(a); let arr = [m * m, m]; m = m * 10.0; ddx(arr[0], v(a)) + ddx(arr[1], v(a))`), and an array a runtime loop carries and a `ddx` reads (`P0001` "a composite value is not supported yet" today): the array keeps the value it was bound to, and the loop carries a tangent for each element (2.4 at `v(a)` = 0.7) | §14.2.3; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| A name a pattern binds, read by a `ddx`: a tuple or a struct `let` (`let (p, q) = (v(a) * v(a), 3.0); ddx(p * q, v(a))`), a `match` arm (`match t { (p, q) => ddx(p * p * q, v(a)) }`) and an `if let` (`if let Some(p) = w { r = ddx(p, v(a)); }`), assigned after the pattern or not (`P0001` "a name with no value here is not supported yet" today): it is read as the part of the value it was bound to and what the assignments after left in it (4.2, 2.8 and 1.4 at `v(a)` = 0.7) | §14.2.3; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| A `while` or an `if` of the `analog` block that writes a local the contributions do not read, or reads one into a local nothing reads, beside the local they do read (`let q = 0.0; while n < 2 { q = 1.0; s = s + v(a); n += 1; } v(o) +> s;`, `if n < 2 { s = s + v(a); k = k + 1.0; } v(o) +> k;`; `rustc` refused the generated source today, `E0425` "cannot find value `q` in this scope" or "cannot find value `a` in this scope", reported as a transpiler defect): the statement runs whole, every local it writes and reads declared (1.4 and 1 at `v(a)` = 0.7) | §11, §14.2.3; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| A `ddx` inside a `for` with a constant trip count of a local the loop binds from an assigned local and assigns again (`let m = v(a); for j in 0..2 { let d = m; d = d * 2.0; s = s + ddx(d, v(a)); m = m * 3.0; }`; `rustc` refused the generated source today, `E0425` "cannot find value `a` in this scope", reported as a transpiler defect): the loop unrolls and each copy reads the value its iteration left (2 + 6 = 8 at `v(a)` = 0.7) | §11 rule 12, §14.2.3; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| A `tf` or a `pz` run whose input is an instance with no potential contribution and one flow contribution (`--input r1`, `r1` the 1 kΩ resistor of a divider into 3 kΩ; `P0010` "`input` must be a voltage source: the instance `Top.r1` has no potential contribution" today): the input is driven by a unit current across that contribution's nodes, as SPICE `.tf` drives a current source, and the transfer is in volts per ampere (750 Ω of gain, input and output resistance) | Part III §8.3, SM-11; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | SM-11 |
| A `noise` density that calls a `fn` (`noise(scaled(3.0), "hiss")`, which `rustc` refuses today: `E0425` "cannot find function `scaled` in this scope"), reads an `Option` bound by `if let` (`if let Some(f) = factor { i(p, n) +> noise(scaled(f), "hiss"); }`; `P0001` "a name with no value here" today) or reads the multiplicity (`noise(multiplicity().unwrap_or(1.0) * 3.0 * 1e-18, "hiss")`; `P0001` "a closure or an `Option` binding inside a `noise` density" today): it runs and gives the density the inline expression gives (an onoise of 1.732e-6 at 1 kHz for `3e-18` into 1 kΩ) | §14.8.1; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | SM-01 |
| A `break` or a `continue` under a condition decided in the run, in a loop with a constant trip count (`let b = v(a); for k in 0..4 { if v(a) * (k as f64) > 1.0 { break; } b = b * 2.0; }`; `P0001` "a `break` outside a loop" today, GAPS L106): the loop is unrolled and the value is that of the iterations that ran (2.8 at `v(a)` = 0.7, two doublings; 4.8 at 0.3, four) | §11 rule 12; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | ELAB-04 |
| A `match` that binds the payload of an enum param and adds to it in a `delay` input (`mode: Mode = Mode::After(2.0)` and `delay(match mode { Mode::After(t) => t + v(a), Mode::Never => 0.0 }, 1n)`; `P0001` "a name bound by a pattern in a definition" today): it runs and gives the sum (2.7 at `v(a)` = 0.7, 2.3 at 0.3) | §1.6, §14.6.1; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-05 |
| An analog-only design that reads the payload of an enum variant chosen in the run (`let chosen = if v(a) > 0.5 { Mode::After(2.0) } else { Mode::Never };` then `match chosen { Mode::After(t) => t + 1.0, Mode::Never => 1.0 }`), which `rustc` refuses today (`E0433` "cannot find `Panic` in `runtime`"): it builds and gives the arm taken (3 at `v(a)` = 0.7, 1 at 0.3) | §1.6; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-05 |
| A call under `ddx` of a closure chosen at run time that captured an `f64`: chosen by an `if` or a `match`, read from an array, assigned under an `if`, given by a block, or bound and assigned in a loop that stays a loop (`f` chosen by `if v(a) > 0.5` between a closure of `y` that gives `y * k`, with `let k = v(a) * v(a);`, and one that gives `y`, then `ddx(f(2.0), v(a))`; and `g` bound to the first, assigned under the same `if` a closure that gives `y * k2` with `k2 = v(a) * 10.0`, then `ddx(g(2.0), v(a))`; `P0001` "a closure or a call through a function value is not supported yet", or "a call inside a `ddx` that expands to no expression" for a `fn` beside a closure, today): the function value has the tangent of what it captured, a function of its own type, and the call reads it with its arguments held (2.8 and 20 at `v(a)` = 0.7; 6, 5.6, 42.8 and 4.8 in the loops of the test); an argument that moves through such a choice moves through the leaf chosen (1.47 for `x^3`), where a choice of named `fn`s alone stays `E0459` | §14.2.3; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| A call under `ddx` of a closure chosen at run time that forwards its constant argument to another chosen function value: a closure chosen by an `if` that calls a chosen closure or a chosen named `fn`, or an element of an array read at a run-time index that calls the chosen closure (`f` chosen by `if v(a) > 0.5` between a closure of `y` that gives `y * k`, with `let k = v(a) * v(a);`, and one that gives `y`, then `g` chosen by `if v(a) > 0.6` between a closure of `y` that gives `f(y) + k` and one that gives `y`, then `ddx(g(2.0), v(a))`; `P0001` "a closure or a call through a function value is not supported yet", or "a call inside a `ddx` that expands to no expression" for a chosen `fn`, today): the forwarded param has the tangent of the argument, 0 for a constant, so the call is the choice over the calls of its leaves (4.2 at `v(a)` = 0.7; 4, 2.8, 9.8 and 5.6 in the test); `E0459` stays only where an argument moves | §14.2.3; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| A `ddx` after a `while` or a `loop` of the `analog` block that stays a loop and assigns a capturing closure (`f` bound to a closure of `y` that gives `y`, a `while n < 2` that assigns it a closure of `y` that gives `y * k`, with `let k = v(a) * v(a);`, then `ddx(f(2.0), v(a))`; `P0001` "a closure or a call through a function value is not supported yet" today): the loop is replayed where it ends, as for an `f64` it assigns, and the call reads the tangent of the closure it left (2.8 at `v(a)` = 0.7, also where the loop assigns it under an `if` in its body whose condition holds, after a `loop` and for a closure of a local the loop carries; 5.18 and 4.2 in the test); a moving argument through it is `E0459` | §14.2.3, §11 rule 12; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| A function value held by a struct field or an enum payload: a named `fn` or a closure that captures nothing in a field of type `fn(..) -> R` (`struct Holder { f: fn(f64) -> f64 }`, then `let h = Holder { f: squared }; let g = h.f; g(2.0)`, or called straight through the field, `(h.f)(2.0)`, also in a digital reaction), a `Holder` nested in a struct, in an array or in an `Option`, passed to or returned by a `fn`, or whose field is assigned another `fn`, one assigned whole or field by field in a `while`, a `fn` in a variant (`enum Held { F(fn(f64) -> f64), Empty }`), and a closure in a struct or an enum generic over the type of its field (`struct Generic<T> { f: T }` holding a closure of `y` that gives `y * k`, with `let k = v(a) * v(a);`); `rustc` refuses the generated source today (`E0204` "the trait `Copy` cannot be implemented for this type", reported as a transpiler defect, or for a generic one a syntax error at the name printed for `Generic<fn(f64) -> f64>`, or for a call straight through the field `E0599` "no method named `f`"), and some of them under a `ddx` are `P0001` "a closure or a call through a function value is not supported yet": each runs, with and without `ddx` (4 for `g(2.0)` and 1.4 for `ddx(g(v(a)), v(a))` at `v(a)` = 0.7; 2.47, 8, 15, 8, 1.47, 4, 1.4, 9, 0.98, 2.8, 1.47, 8 and 9 in the test; 8, 8, 8, 9, 8, 16, 16 and 0.98 for the calls through the field and the holders assigned in a `while` in `a_function_value_called_through_a_struct_field_or_a_holder_assigned_in_a_loop_runs`, and 12, 15, 8 and 12 in a reaction in `a_function_value_called_directly_through_a_struct_field_runs_in_a_reaction`); a closure that captures stored in a field of type `fn(..) -> R` is refused by name, `P0001` (L85), where `rustc` refused it | §1.2.10, §1.2.11; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | EVAL-08 |
| A cast to the type the value already has, for every type, in a constant context too since T505 (`(true as bool) as u8`, `const KF: f64 = ((2.0, 1.0) as (f64, f64)).0`; `v(a) as f64` of an `f64`, `(v(a) > 0.5) as bool`, `3u8 as u8`, a tuple, a struct and a function pointer cast to their own types): `Unsupported` "a cast from f64 to f64" in the transpiler today and `E0182` "no `as` conversion from `bool` to `bool`" for the others; it gives the value, by the row "a type, the same type, the value" of §1.4.5 (2.1 in `a_closure_that_calls_its_parameter_or_reads_a_part_of_it_runs`, and every type in `a_cast_to_the_type_a_value_has_is_the_value`) | §1.4.5; the orchestrator's ruling of 2026-12-12, the user AFK, pending the user's review | NAME-10 |
| `ddx`, `ac_stim` and `bound_step` in a module-body `let`, a value input, the input of a core module (`last_accepted` included) and the body of a `fn`, a method or a closure called from one of them (`let rate = ddx(n, v(g, s));`, `E0450` today, §14.2.1 exception 12) | the user, 2026-12-22 ("ddx no let do corpo analog é ok!"; "os métodos intrinsec analog são permitidos em qualquer lugar do método") | SM-23 |
| A host path `<instance>.analog.<name>` to a top-level `let` of an `analog` block, one that shadows a param among them (`--print Top.m1.analog.rd`, `E0801` today) | the coordinator's ruling of 2026-12-22, PARA REVISÃO | SM-24 |
| A fourth argument of `delay`, its order of interpolation (`delay(x, td, None, Some(DelayInterpolation::Quadratic))`, a call with too many arguments today) | SM-SC25 | SM-25 |
| A generation `for` over an array, a named range or an iterator, with any irrefutable pattern (`for (k, r) in values.iter().enumerate() { … }`, `P0001` today), and a param whose type holds a `str` or a module in a part (`(str, usize)`, `Cell?`) | §1.8.9, §8.1.15, §8.2.23; T326. Approved: 2026-12-23 - user: "Aprovo as três mudanças" | REF-07 |

### Not a change

`ddx`, `ac_stim` and `bound_step` in a reaction are refused today and stay refused (`E0450`); in a body `let`, an operand or a `fn` they become legal (SM-23, a row of the table above).
A field or a variant named `gnd` is legal and stays legal; an item named `gnd`, a `mod` included, was `E0457`; `gnd` is a keyword since (the simplification wave), so it is `E0903`. `Sink(if p > 0.0 { a } else { b })` with `p` a param is legal and stays legal, `p` structural. A commit to an
element chosen at run time (`mem.msl`), an emitted struct or enum with `#[derive(Repr)]` (`rv.msl`), `ddx` of an
operand (`vi.msl`, 5), `ddx` through `as f32` (`f32.msl`, 0), an inherent function beside a trait function on a nature
(`am.msl`), a nature with several `impl Resolve` (`rs1.msl`), a `u8` carrier an undelayed definition drives with no
initial value (`t1.msl`) and an unbound `Option<u8>` param (`t3.msl`) run today and run the same after.
`emit("log", ..)` is legal and stays legal, and so is a stream name with a dot (`mylib.trace`), now one flat name
(open question 9). The amendments of 2026-12-11 break no program: `on a.rise() || b.rise()`, `settle() || ev`, a
guard with `!en.changed()`, a `bool` `&&` or `||` that must not evaluate its right side, every `?` on an `Option` in a
function that returns one, every call that leaves out a trailing `Option<T>` parameter or passes a `T` or an
`Option<T>` for one, an `Option<T>` param with no default (it is `None`), and the levels of a carried `Option<T>`
run as today, because `bool`, `Event` and `Option` implement the traits that now state them. No `Option<T>` in
`std`, the Book, the tests or `std::spice` has to be rewritten as `T?`; the two spellings are one type. A `delay` with a `max` and a varying `td` stays legal. A param that alone
selects a branch kind is structural and stays so. Which params are structural stays as today, with the one relaxation
listed above. Amendment A4 changes no call of an operator that holds its own state: `idt(x, 0.0)`, `idtmod`, `slew(v(a), 1M, 1M)`, `transition` and the filters are written and run as today.
An edge of a discrete carrier (`a.rise()`, `a.changed()`, `a.prev()`) is written and runs as today.
Every probe call (`v(a, b)`, `i(p, n)`, `temp(t)`) is written as today and reads the same value.
An `in` port given a discrete expression makes the anonymous definition it makes today.
A design with no `impl` of `InstanceMultiplicity` runs as today, and `multiplicity()` still reads the run's value.
The IR check of a `limit` or `ac_stim` site stays "a site is one expression" (SM-02): a result is one node read by many parents, and two distinct nodes of one site are refused by name; it is an internal IR invariant and no program accepted or refused today changes.
The named `let`s of a body are listed in the IR and printed as `observable` lines, and a `let` is an operating-point variable only when a host reads it: a program no host reads a `let` of runs and compiles as before.
A `fold` whose `init` is an unsuffixed integer literal over an integer element, with no type expected of the call (`let total = a.iter().fold(0, add);` over `[u8; 3]`, `add` a function of two `u8`), checks today and still does: the literal is an inference variable that `add` settles at `u8` (§1.4.9, T539).

---

## Edge Cases

- WHEN `0.0 as UInt<1>` and `1.9999 as UInt<1>` are computed THEN the system SHALL give 0 and 1.
- WHEN `-0.0 as i8` is computed THEN the system SHALL give 0.
- WHEN a shift amount equals `N - 1` THEN the system SHALL give the ordinary shift.
- WHEN a generated array has no element (`for k in 0..0 { pub signal q: .. }`) THEN a read `m.q[0]` SHALL be `E0342`.
- WHEN a module holds two anonymous placements `a::Filter(x)` and `b::Filter(x)` THEN their paths SHALL be `Filter#[0]` and `Filter#[1]`, counted by the last segment.
- WHEN a body holds `let idt = ..` under a `for` and an anonymous `idt(x)` THEN the paths `idt[0]` and `idt#[0]` SHALL name two different things.
- IF a recursion's type or const arguments grow at each level THEN the system SHALL stop at the specialisation limit with `E0106`.
- IF a contribution to a branch reads the flow of that branch and the branch has no potential contribution THEN the system SHALL report `E0353`.
- WHEN `Tr::f(x)` is written with `x` a carrier and `Tr` implemented for the nature and for its value THEN the system SHALL choose the nature's impl.
- WHEN `fn f(a: u8, b: u8?, c: u8?)` is called as `f(1)`, `f(1, 2)`, `f(1, c: 3)` and `f(1, None, Some(3))` THEN `(b, c)` SHALL be `(None, None)`, `(Some(2), None)`, `(None, Some(3))` and `(None, Some(3))`.
- WHEN `fn g(b: u8?)` is called as `g(Some(None))` or a parameter of type `Option<Option<u8>>` is given `None` THEN the system SHALL pass the argument as it is, with no lift (it unifies).
- WHEN a guard reads `on a.rise() && !b.changed()` THEN the event SHALL fire when `a` rises in a microstep in which `b` did not change.
- WHEN a user nature implements `Add` and `a + b` is written on two carriers of it THEN the system SHALL give the result the amendment of phase 0 states for it (design item D-10: the operator as the path form `Add::add(a, b)`, so that it equals `a.add(b)`).
- IF a library implements a trait with a function `changed` for `Bit<u8>` THEN `x.changed()` in a crate that depends on it SHALL be `E0164`.

---


## Coverage

Every decision, every `GAPS.md` row in scope and every family of the refusal table, with the requirement that
covers it. Where two are named the first states the rule. No row is deferred. The tables are generated and
checked for completeness (148 CD, 31 SC, 48 rows, 522 refusals); the outside rows are the Out of Scope table.
How each is resolved (implemented, an error with a code, removed, text, a fixed defect) is §3 of the model,
carried into the design's phase plan.

### Decisions CD-1 to CD-148

| Id | Requirement | Id | Requirement | Id | Requirement | Id | Requirement |
| --- | --- | --- | --- | --- | --- | --- | --- |
| CD-1 | EVAL-01 | CD-38 | POS-03 | CD-75 | EVAL-01 | CD-112 | TEXT-02 |
| CD-2 | NAME-04 | CD-39 | DIAG-01 | CD-76 | ELAB-07, CALL-02 | CD-113 | TEXT-02 |
| CD-3 | GEN-01 | CD-40 | DIAG-01 | CD-77 | REF-01 to REF-10 | CD-114 | TEXT-02 |
| CD-4 | CORE-01 | CD-41 | DIAG-01 | CD-78 | EVAL-01 | CD-115 | TEXT-02 |
| CD-5 | CORE-01 | CD-42 | DIAG-01 | CD-79 | CORE-04 | CD-116 | TEXT-02 |
| CD-6 | CORE-01 | CD-43 | DIAG-01 | CD-80 | NAME-10, DIAG-03 | CD-117 | TEXT-02 |
| CD-7 | OWN-02 | CD-44 | DIAG-01 | CD-81 | DIAG-02, NAME-09 | CD-118 | DIAG-02 |
| CD-8 | CORE-01 | CD-45 | CORE-04 | CD-82 | DIAG-04, DIAG-02 | CD-119 | TEXT-01 |
| CD-9 | CORE-01 | CD-46 | EVAL-01 | CD-83 | DIAG-02 | CD-120 | GEN-03 |
| CD-10 | CORE-02 | CD-47 | NAME-06 | CD-84 | GEN-01 | CD-121 | TEXT-03 |
| CD-11 | CALL-03, GEN-03 | CD-48 | EVAL-04 | CD-85 | POS-02, CHK-01 | CD-122 | TEXT-03 |
| CD-12 | CORE-02 | CD-49 | CALL-02 | CD-86 | CHK-01 | CD-123 | TEXT-03 |
| CD-13 | CHK-01 | CD-50 | CALL-02 | CD-87 | OWN-02 | CD-124 | TEXT-03 |
| CD-14 | CALL-01 | CD-51 | EVAL-05 | CD-88 | POS-02 | CD-125 | TEXT-03, POS-03 |
| CD-15 | NAME-07 | CD-52 | CALL-02 | CD-89 | CORE-01 | CD-126 | TEXT-03, OWN-02 |
| CD-16 | NAME-07, NAME-08 | CD-53 | VIS-02 | CD-90 | CORE-01 | CD-127 | TEXT-03 |
| CD-17 | EVAL-01 | CD-54 | EVAL-04, SM-06 | CD-91 | DIAG-04 | CD-128 | TEXT-03 |
| CD-18 | NAME-07 | CD-55 | EVAL-04 | CD-92 | CHK-01 | CD-129 | TEXT-03 |
| CD-19 | EVAL-05, EVAL-08 | CD-56 | NAME-05 | CD-93 | DIAG-04 | CD-130 | TEXT-03 |
| CD-20 | POS-03 | CD-57 | CALL-02 | CD-94 | CORE-02 | CD-131 | TEXT-03 |
| CD-21 | POS-03 | CD-58 | OWN-01 | CD-95 | TEXT-01 | CD-132 | TEXT-03 |
| CD-22 | STRM-01 | CD-59 | EVAL-08 | CD-96 | TEXT-01 | CD-133 | TEXT-03 |
| CD-23 | CORE-03 | CD-60 | NAME-05 | CD-97 | DIAG-01 | CD-134 | TEXT-03, ELAB-08 |
| CD-24 | CORE-04 | CD-61 | ELAB-06 | CD-98 | CORE-04 | CD-135 | TEXT-03 |
| CD-25 | VIS-01 | CD-62 | CALL-05 | CD-99 | CORE-04 | CD-136 | TEXT-03 |
| CD-26 | EVAL-04 | CD-63 | GEN-01 | CD-100 | DIAG-03 | CD-137 | TEXT-03 |
| CD-27 | VIS-02 | CD-64 | STAGE-06 | CD-101 | CORE-04 | CD-138 | TEXT-03 |
| CD-28 | CALL-01 | CD-65 | ELAB-04, STAGE-05 | CD-102 | ELAB-11 | CD-139 | TEXT-03 |
| CD-29 | VIS-03 | CD-66 | NAME-04 | CD-103 | DIAG-04 | CD-140 | TEXT-03, TEXT-02 |
| CD-30 | NAME-06 | CD-67 | ELAB-05 | CD-104 | CORE-05 | CD-141 | TEXT-03 |
| CD-31 | NAME-03 | CD-68 | STRM-02 | CD-105 | TEXT-01 | CD-142 | TEXT-03 |
| CD-32 | OWN-02 | CD-69 | CALL-02 | CD-106 | TEXT-01 | CD-143 | TEXT-03 |
| CD-33 | CALL-05 | CD-70 | ELAB-02 | CD-107 | TEXT-01 | CD-144 | TEXT-03 |
| CD-34 | CALL-05 | CD-71 | CALL-02 | CD-108 | DIAG-04, TEXT-01 | CD-145 | TEXT-03 |
| CD-35 | CALL-05 | CD-72 | EVAL-04, EVAL-09 | CD-109 | TEXT-01 | CD-146 | TEXT-03 |
| CD-36 | VIS-02 | CD-73 | EVAL-04 | CD-110 | TEXT-01 | CD-147 | TEXT-03 |
| CD-37 | POS-04 | CD-74 | NAME-01 | CD-111 | DIAG-01 | CD-148 | TEXT-03 |

### Decisions SC-1 to SC-31

| Id | Requirement | Id | Requirement | Id | Requirement | Id | Requirement |
| --- | --- | --- | --- | --- | --- | --- | --- |
| SC-1 | PROOF-03 | SC-9 | NAME-05 | SC-17 | TEXT-01 | SC-25 | TEXT-01, PROOF-02 |
| SC-2 | OWN-02 | SC-10 | OWN-02, TEXT-01 | SC-18 | NAME-01 | SC-26 | NAME-07 |
| SC-3 | STRM-01 | SC-11 | TEXT-01 | SC-19 | TEXT-01 | SC-27 | TEXT-01 |
| SC-4 | CHK-01 | SC-12 | POS-01, POS-02 | SC-20 | TEXT-01 | SC-28 | TEXT-01 |
| SC-5 | TEXT-01 | SC-13 | POS-04 | SC-21 | TEXT-01 | SC-29 | TEXT-01 |
| SC-6 | TEXT-01 | SC-14 | TEXT-01 | SC-22 | TEXT-01, PROOF-02 | SC-30 | TEXT-01 |
| SC-7 | TEXT-01 | SC-15 | TEXT-01 | SC-23 | PROOF-02 | SC-31 | CORE-04 |
| SC-8 | TEXT-01, PROOF-03 | SC-16 | TEXT-01 | SC-24 | TEXT-01, PROOF-02 |  |  |

### The needs of `spice-models`

SM-SC1 to SM-SC17 are SM-01 to SM-17, one to one (SM-SC3 is H4), and SM-SC21 is SM-18. Of the other rows of
`spice-models`' table, SC18 is fixed on `main`, SC19 was withdrawn and SC20 is a parity choice of its T92 that stays
there. SM-SC22, SM-SC24, SM-SC25, SM-SC26, SM-SC27, SM-SC28 and SM-SC29, written by the `spice-models` lanes after the plan,
are SM-24, SM-23, SM-25, SM-26, SM-27, SM-28 and SM-29, delivered in sub-phase 6i (the coordinator's decisions of 2026-12-22); SC23 was
withdrawn by `spice-models`.

### `GAPS.md` rows in scope (48)

| Id | Requirement | Id | Requirement | Id | Requirement | Id | Requirement |
| --- | --- | --- | --- | --- | --- | --- | --- |
| L83 | DIAG-02 | L101 | SM-04 | codes | CODE-01 | H13 | PROOF-03 |
| L84 | ELAB-10 | L73 | EVAL-08 | D3 | PROOF-01 | H16 | CORE-03 |
| L85 | ELAB-10 | L74 | SM-05 | QC3 | ELAB-06 | H17 | STRM-01 |
| L86 | EVAL-01 | L75 | REF-03 | G4 | PROOF-03 | H18 | CORE-03 |
| L92 | EVAL-01 | L102 | SM-07 | G5 | PROOF-03 | U1 | PROOF-02 |
| L93 | ELAB-09 | L103 | SM-08 | G1 | FIX-01 | U2 | PROOF-04 |
| L76 | GEN-01 | L58 | PROOF-01 | G2 | CHK-01 | U3 | PROOF-02 |
| L87 | ELAB-09 | L59 | ELAB-06, CHK-01 | X2 | PROOF-03 | U4 | PROOF-02 |
| L94 | GEN-01 | L62 | CORE-05 | H3 | CORE-03 | U6 | PROOF-02 |
| L95 | GEN-02 | §4.7-a | ELAB-10 | H4 | SM-03, GEN-02 | U8 | PROOF-02 |
| L96 | GEN-02 | §4.7-b | PROOF-01 | H5 | CORE-03 | U9 | PROOF-04 |
| L97 | SM-09 | §4.7-c | CORE-05 | H9 | PROOF-01 | U11 | PROOF-04 |

### The refusal table (522 rows)

| Family | Rows | Requirement | Carried by |
| --- | --- | --- | --- |
| Constant | 99 | REF-01 | EVAL-04 |
| Pattern | 24 | REF-02 | EVAL-05 |
| EventFunction | 11 | REF-03 | ELAB-01, ELAB-05 |
| Value | 212 | REF-04 | EVAL-01, EVAL-05, ELAB-06, GEN-02, DIAG-02 |
| Analog | 70 | REF-05 | EVAL-08, EVAL-05, STAGE-04 |
| Digital | 31 | REF-06 | OWN-01, NAME-04, NAME-08 |
| Structure | 41 | REF-07 | CALL-03, CALL-05, EVAL-06, GEN-01 |
| Generics | 10 | REF-08 | CALL-02, NAME-06 |
| Item | 24 | REF-09 | DIAG-01 |
| **Total** | **522** (496 `Unswept`, 26 with a GAPS owner) | REF-10 | 518 emptied; 4 stay, owned by `foreign-models`; REF-10 AC 2 adds 2 of `user` (L121, L122) |

### Counts

| Set | Total | Covered here | Outside, with its feature |
| --- | --- | --- | --- |
| CD decisions | 148 | 148 | 0 |
| SC decisions | 31 | 31 | 0 |
| `spice-models` needs | 26 | 22 | 4: SC18 fixed on `main`, SC19 and SC23 withdrawn, SC20 stays in `spice-models` |
| `GAPS.md` open rows | 83 | 48 | 35 |
| Refusal-table rows | 522 | 518 emptied | 4 re-owned to `foreign-models` |
| Census of special cases, spec | 96 | 63 subsumed, 5 in part, 26 kept (7 as exceptions, 9 grammar, 10 definitions) | 2 |
| Census of special cases, code | 68 | 57 subsumed, 10 kept (6 under the exceptions, 4 grammar) | 1 |

---
## Requirement Traceability

One row per requirement. "Phase" is the phase of the design's plan that delivers it. Nothing is mapped
to a task: `tasks.md` is not written before approval.

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| SM-01 | P1: The device library is unblocked | 1, then 6 | Pending |
| SM-02 | P1: The device library is unblocked | 1 | Pending |
| SM-03 | P1: The device library is unblocked | 1 | Pending |
| SM-04 | P1: The device library is unblocked | 1, then 6 | Pending |
| SM-05 | P1: The device library is unblocked | 2 | Pending |
| SM-06 | P1: The device library is unblocked | 3, then 6 | Pending |
| SM-07 | P1: The device library is unblocked | 1 | Pending |
| SM-08 | P1: The device library is unblocked | 1, then 6 | Pending |
| SM-09 | P1: The device library is unblocked | 1, then 6 | Pending |
| SM-10 | P1: The device library is unblocked | 1, then 6 and 7 | Pending |
| SM-11 | P1: The device library is unblocked | 1, then 7 | Pending |
| SM-12 | P1: The device library is unblocked | 1 | Pending |
| SM-13 | P1: The device library is unblocked | 1, then 6 | Pending |
| SM-14 | P1: The device library is unblocked | 1, then 6 | Pending |
| SM-15 | P1: The device library is unblocked | 1, then 6 | Pending |
| SM-16 | P1: The device library is unblocked | 2 | Pending |
| SM-17 | P1: The device library is unblocked | 3, then 6 | Pending |
| SM-18 | P1: The device library is unblocked | 2, then 7 | Pending |
| SM-19 | P1: The device library is unblocked | 3b, then 7 | Pending |
| SM-20 | P1: The device library is unblocked | 3b | Pending |
| SM-21 | P1: The device library is unblocked | 4 | Pending |
| SM-22 | P1: The device library is unblocked | 7 | Pending |
| SM-23 | P1: The device library is unblocked | 6i | Pending |
| SM-24 | P1: The device library is unblocked | 6i | Pending |
| SM-25 | P1: The device library is unblocked | 6i | Pending |
| SM-26 | P1: The device library is unblocked | 6i | Pending |
| SM-27 | P1: The device library is unblocked | 6i | Pending |
| SM-28 | P1: The device library is unblocked | 6i | Pending |
| SM-29 | P1: The device library is unblocked | 6i | Pending |
| NAME-01 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-02 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-03 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-04 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-05 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-06 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-07 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-08 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-09 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-10 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-11 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-12 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-13 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-14 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-15 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| NAME-16 | P1: A name is a keyword or a declaration (P1) | 4 | Pending |
| HIST-01 | P1: A name is a keyword or a declaration (P1) | 7 | Pending |
| HIST-02 | P1: A name is a keyword or a declaration (P1) | 7 | Pending |
| ELAB-01 | P1: A value with no run-time form is a choice among known leaves (P2) | 6 | Pending |
| ELAB-02 | P1: A value with no run-time form is a choice among known leaves (P2) | 6 | Pending |
| ELAB-03 | P1: A value with no run-time form is a choice among known leaves (P2) | 6 | Pending |
| ELAB-04 | P1: A value with no run-time form is a choice among known leaves (P2) | 6 | Pending |
| ELAB-05 | P1: A value with no run-time form is a choice among known leaves (P2) | 5 | Pending |
| ELAB-06 | P1: A value with no run-time form is a choice among known leaves (P2) | 3b, then 6 | Pending |
| ELAB-07 | P1: A value with no run-time form is a choice among known leaves (P2) | 6 | Pending |
| ELAB-08 | P1: A value with no run-time form is a choice among known leaves (P2) | 0 (ABI text), 6 | Pending |
| ELAB-09 | P1: A value with no run-time form is a choice among known leaves (P2) | 6 | Pending |
| ELAB-10 | P1: A value with no run-time form is a choice among known leaves (P2) | 6 | Pending |
| ELAB-11 | P1: A value with no run-time form is a choice among known leaves (P2) | 6 | Pending |
| ELAB-12 | P1: A value with no run-time form is a choice among known leaves (P2) | 6 | Pending |
| ELAB-13 | P1: A value with no run-time form is a choice among known leaves (P2) | 3b, then 6 | Pending |
| EVAL-01 | P1: One evaluator gives the value language its meaning (P3) | 6 | Pending |
| EVAL-02 | P1: One evaluator gives the value language its meaning (P3) | 6 | Pending |
| EVAL-03 | P1: One evaluator gives the value language its meaning (P3) | 6 | Pending |
| EVAL-04 | P1: One evaluator gives the value language its meaning (P3) | 6 | Pending |
| EVAL-05 | P1: One evaluator gives the value language its meaning (P3) | 6 | Pending |
| EVAL-06 | P1: One evaluator gives the value language its meaning (P3) | 7 | Pending |
| EVAL-07 | P1: One evaluator gives the value language its meaning (P3) | 6 | Pending |
| EVAL-08 | P1: One evaluator gives the value language its meaning (P3) | 2 | Pending |
| EVAL-09 | P1: One evaluator gives the value language its meaning (P3) | 6 | Pending |
| STAGE-01 | P1: Every expression has a stage and every position a limit (P4, T1) | 5 | Pending |
| STAGE-02 | P1: Every expression has a stage and every position a limit (P4, T1) | 5 | Pending |
| STAGE-03 | P1: Every expression has a stage and every position a limit (P4, T1) | 5 | Pending |
| STAGE-04 | P1: Every expression has a stage and every position a limit (P4, T1) | 5 | Pending |
| STAGE-05 | P1: Every expression has a stage and every position a limit (P4, T1) | 5 | Pending |
| STAGE-06 | P1: Every expression has a stage and every position a limit (P4, T1) | 5 | Pending |
| POS-01 | P1: Every expression has a stage and every position a limit (P4, T1) | 5 | Pending |
| POS-02 | P1: Every expression has a stage and every position a limit (P4, T1) | 5 | Pending |
| POS-03 | P1: Every expression has a stage and every position a limit (P4, T1) | 5 | Pending |
| POS-04 | P1: Every expression has a stage and every position a limit (P4, T1) | 5 | Pending |
| CALL-01 | P1: One rule binds every call, and a placement is an instance (P5) | 4 | Pending |
| CALL-02 | P1: One rule binds every call, and a placement is an instance (P5) | 4 | Pending |
| CALL-03 | P1: One rule binds every call, and a placement is an instance (P5) | 7 | Pending |
| CALL-04 | P1: One rule binds every call, and a placement is an instance (P5) | 7 | Pending |
| CALL-05 | P1: One rule binds every call, and a placement is an instance (P5) | 7 | Pending |
| CALL-06 | P1: One rule binds every call, and a placement is an instance (P5) | 3b, then 7 | Pending |
| CALL-07 | P1: One rule binds every call, and a placement is an instance (P5) | 7 | Pending |
| INST-01 | P1: One rule binds every call, and a placement is an instance (P5) | 7 | Pending |
| OWN-01 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 8 | Pending |
| OWN-02 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 8 | Pending |
| CHK-01 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 8 | Pending |
| STRM-01 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 9 | Pending |
| STRM-02 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 9 | Pending |
| DIAG-01 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 9 | Pending |
| DIAG-02 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 9 | Pending |
| DIAG-03 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 9 | Pending |
| DIAG-04 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 9 | Pending |
| VIS-01 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 4 | Pending |
| VIS-02 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 4 | Pending |
| VIS-03 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 4 | Pending |
| GEN-01 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 7 | Pending |
| GEN-02 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 7 | Pending |
| GEN-03 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 7 | Pending |
| CODE-01 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 0, closed in 9 | Pending |
| EXC-01 | P1: The decided fixes of the language (F1, F2, F4 to F7) | 0 | Pending |
| REF-01 | P1: Nothing is refused "not supported yet" (the refusal table) | 6 | Pending |
| REF-02 | P1: Nothing is refused "not supported yet" (the refusal table) | 6 | Pending |
| REF-03 | P1: Nothing is refused "not supported yet" (the refusal table) | 6 | Pending |
| REF-04 | P1: Nothing is refused "not supported yet" (the refusal table) | 4 to 9 | Pending |
| REF-05 | P1: Nothing is refused "not supported yet" (the refusal table) | 2, 5, 6 | Pending |
| REF-06 | P1: Nothing is refused "not supported yet" (the refusal table) | 8 | Pending |
| REF-07 | P1: Nothing is refused "not supported yet" (the refusal table) | 7, 8 | Pending |
| REF-08 | P1: Nothing is refused "not supported yet" (the refusal table) | 4, 6 | Pending |
| REF-09 | P1: Nothing is refused "not supported yet" (the refusal table) | 9 | Pending |
| REF-10 | P1: Nothing is refused "not supported yet" (the refusal table) | 9 | Pending |
| CORE-01 | P2: Owner, solver, ABI and host defects are fixed as decided (F9) | 10 | Pending |
| CORE-02 | P2: Owner, solver, ABI and host defects are fixed as decided (F9) | 10 | Pending |
| CORE-03 | P2: Owner, solver, ABI and host defects are fixed as decided (F9) | 10 | Pending |
| CORE-04 | P2: Owner, solver, ABI and host defects are fixed as decided (F9) | 10 | Pending |
| CORE-05 | P2: Owner, solver, ABI and host defects are fixed as decided (F9) | 10 | Pending |
| FIX-01 | P2: Fixed point is a library (F3) | 8 | Pending |
| TEXT-01 | P2: The texts agree with the rules (F10) | 0 | Pending |
| TEXT-02 | P2: The texts agree with the rules (F10) | 0 | Pending |
| TEXT-03 | P2: The texts agree with the rules (F10) | 11 | Pending |
| PROOF-01 | P2: Proof and records | 11 | Pending |
| PROOF-02 | P2: Proof and records | 11 | Pending |
| PROOF-03 | P2: Proof and records | 11 | Pending |
| PROOF-04 | P2: Proof and records | 11 | Pending |
| COMPAT-01 | P1: Changes to programs accepted today | every phase | Pending |
| COMPAT-02 | P1: Changes to programs accepted today | every phase | Pending |
| MEM-01 | P1: A finished parse holds no memory | 6j | Pending |

**Coverage:** 123 requirements, 437 acceptance criteria (amendment A4 added 14 requirements and 60 criteria, two and thirteen of them by its decision A4.7); 0 mapped to tasks (spec and design only).

---
## Dependencies and size

- **Depends on:** nothing in flight. `main` at c4cb78069 already holds `spice-models` phases 0 and 9 (`alias`,
  `convolve`). ngspice on `PATH` for the parity targets of the final gate.
- **Unblocks:** `spice-models` phases 10 to 16 after phase 3 of the design's plan (SM-01 to SM-18; SM-19 to SM-22 of amendment A4 land in phases 3b, 4 and 7); `conformance`,
  whose rows U1 to U9 this feature closes or re-owns.
- **Touches:** `docs/spec/` (every Part and Appendices A, B, C, G, H), `docs/abi/` (Parts I and II for the text leaf,
  §2.5, §5.3, §7.1, §9.2, §10, §13), `crates/piperine-language` (`msl`, `pom`, `types`, `elaboration`, `refusal`,
  `std`), `piperine-ir`, `piperine-plan`, `piperine-transpile`, `piperine-abi`, the three solver crates,
  `piperine-api`, `piperine-cli`, the guards, the Book, `GAPS.md`, `ROADMAP.md`, `.specs/STATE.md`.
- **Size:** twelve phases (0 to 11): two XL, four L, the rest S or M (design, "Phase plan"). The design estimates 270 to
  530 tasks, 40 to 65 of them work written and later replaced (design, "Rework"); `tasks.md` has 500 tasks in
  phases 0 to 14 (the design's twelve, then two Fable reviews and the final verification).

## Sources

- `/var/tmp/spec-closure/rounds/model-v9.md`: the converged model (P1 to P5, T1 to T3, the code map, F1 to F10,
  §1.10, the coverage matrix, the exceptions, the plan, the 27 items to confirm).
- `/var/tmp/spec-closure/rounds/critique-v9.md`: the final critic's verdict (SATISFACTORY) and the edits applied here;
  `critique-v1.md` to `critique-v8.md` hold the probes that decided each rule.
- `/var/tmp/spec-closure/BRIEF.md`: the user's mandate of 2026-12-10 and the orchestrator's resolutions.
- `/var/tmp/spec-closure/decisions.md`: the 179 decisions with the user's verbatim text;
  `/var/tmp/piperine-conf-doc/{t1-2,t3-4,t5-7,sc}.md`: the full entries.
- `/var/tmp/spec-closure/gaps.md`: the 83 open rows of `GAPS.md`, the 496 `Unswept` refusals and the old spec, item by
  item. `/var/tmp/spec-closure/exceptions.md`: the census of 96 spec and 68 code special cases.
- `~/Git/piperine-spice/.specs/features/spice-models/tasks.md`, "Needs from spec-closure": SM-SC1 to SM-SC17 and SM-SC21 (SC18 fixed on `main`, SC19 withdrawn, SC20 a
  parity choice that stays in `spice-models`). The user's amendments of 2026-12-11 and the orchestrator's decision to
  fold SC10 to SC17 and SC21 in, the same day.
- The spec of this feature approved on 2026-11-18 (git history of this file): Q1 to Q4, SC-01 to SC-13.
- `docs/spec/` at `main` c4cb78069 for every section cited; `.specs/STATE.md` MD-57, MD-60, MD-62, MD-92.

## Success Criteria

- [ ] `refusal/forms.rs` holds four rows, each owned by `foreign-models`; `unswept_count.txt` reads 0; the guard pins both.
- [ ] `piperine check` over `std` passes with `BUILTINS`, `CORE_NAMES`, `CARRIER_METHOD_NAMES`, `FunctionClass`, `elaboration/constants/evaluator*`, the five inliners and the rules of `structure/hoist.rs` deleted.
- [ ] Every row of "Changes to programs accepted today" has its test, and no other test of `main` changed outcome without a row.
- [ ] The eighteen `spice-models` fixtures run at the end of phase 3.
- [ ] `GAPS.md` lists no row of the 48 in scope; each of the 35 outside rows names its feature.
- [ ] The spec lists no retired code and raises every listed code from a source, the nine re-owned codes excepted.
- [ ] The full gate of `CLAUDE.md` passes once at final verification; no tolerance of `ToleranceContract` is retuned.
- [ ] The Book and Spec artifacts are republished and the user has reviewed the Book.
