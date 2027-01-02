# Bypass of a quiet device: design

Status: design, with one count. No product code was written. Base: `sc-elimination` `dc58b0f0d`. Brief:
`/var/tmp/spec-closure/next-fable-bypass.md`. Measured on 2026-12-27 with a counting probe that is not committed
(`/var/tmp/lanes/sc-designs-bypass/quiet-probe.patch`, binary `probe_quiet`, outputs `inv100.err`, `b100.err`).

## 1. The answer in short

There are two kinds, and they are not two sizes of one thing.

- **Exact.** A function whose read bytes are those of its last call is not called, and its values and partials are
  reused. **This is already the contract and already the code**: ABI §8.4 (*purity*: "the writes and the partials MUST
  depend only on the bytes read"), §7.2 ("called when ... the bytes it reads differ from those of its last call") and
  `FnState::call` in `piperine-analog-solver/src/device/assembly.rs`. It needs no option, no mark and no list, and it
  is right for a device with time, history, limits and events (section 2). It changes no value.
- **By tolerance.** A function whose reads moved less than the convergence tolerance is not called, and the solve goes
  on with its last linearization. It changes values within the tolerance, so it is an option of the run that is off
  unless a person turns it on, and it needs a rule that keeps convergence honest and a mark for the author.

Verdict, from the count of section 4: **the exact kind is done and stays as it is; the kind by tolerance is not worth
its complexity now.** On the chain of 50 MOS1 inverters it can remove at most 8 to 11 % of the run with an honest
convergence rule (18 % with ngspice's rule, which accepts a point on kept values); on the BSIM4 chain 12 to 20 %
(34 %). Parallel evaluation attacks the same share of the time (the device code: 29 % and about 45 % of these runs)
with no change of any value, so it goes first, and what is left for the kind by tolerance after it is a few percent.
Sections 5 and 6 hold the whole design of the kind by tolerance, so that it can be taken later without a new study.

## 2. The exact kind as it stands, and why it is general

Everything a function may depend on is a read of its shape (ABI §7.1, §7.3), and the solver compares all of them:

| what a model depends on | how the function sees it | compared by `AssemblyReads::place` |
|---|---|---|
| the node potentials and branch flows | `CONTINUOUS_PIN_VALUE` | the 8 bytes of the iterate |
| time (`now()`), frequency, `is_static()`, `gmin()`, `source_scale()` | `TIME`, `FREQUENCY`, `EQUILIBRIUM`, `MINIMUM_CONDUCTANCE`, `SOURCE_SCALE` | each as bytes: a source that reads the time is called at every new time, by this rule alone |
| the history of a `ddt`, `delay`, `convolve`, `last_accepted` | nothing: the history is the solver's (ABI §6.1); the function writes only today's value, and reads an operator's result as `TERM_OUTPUT` | the output's 8 bytes |
| limiting between iterations | `LIMIT_VALUE`, `LIMIT_PREVIOUS`, `LIMIT_AGE` | each as bytes |
| params, discrete signals, what an event committed | `DISCRETE_PIN_VALUE`, `DISCRETE_PIN_PREVIOUS` | the slot's bytes, repacked when the store's revision moved |
| a kernel's lag | `TERM_KERNEL_LAG` | bytes |
| a random draw | none exists in a function: a draw is a param the host sets | as a param |

A device that depended on anything else (a counter of its own, a clock, a static) would break §8.4 and §12.2, and the
conformance suite calls each function twice and on a copy to catch it. So the answer to "which devices exclude
themselves" is: every device does, by reading what it depends on. **No mark is needed for the exact kind**, and the
user's condition ("outputs are always a function of the inputs") is the ABI's purity rule, already binding on std and
hand-written devices alike.

Same bits for any number of threads: whether a function is called depends on its own kept bytes and its own reads,
never on another instance or on the order of calls.

What remains to do for the exact kind is small:

1. **Calls on equal bytes.** In 14.5 % of the instance-passes of the MOS1 chain (3.5 % of BSIM4) a function ran
   though no byte it reads had changed. `FnState::call` does that when the kept call asked for values alone and this
   one asks for partials (`again`); the `reused` heuristic is meant to avoid it and misses these. It is a loss of the
   exact kind, with no change of any value to fix it. Step E1.
2. **A count that holds it.** `iteration_bench` prints evaluations asked, run, and run on equal bytes. Step E2.
3. **Nothing in the texts.** §7.2 and §8.4 say it. One sentence is worth adding to §8.4, since the question was asked
   twice: "What a function depends on that is not a pin (the time, the environment, a limit's held value, an
   operator's output) is a read like any other, so a skipped call is exact for every device."

## 3. ngspice's rule, read as method

`mos1load.c` 278 to 341, the same in every device: the device is bypassed when `CKTbypass` is set, the mode is not
the first iteration of a time point (`MODEINITPRED`, `MODEINITTRAN`) nor small signal, each controlling voltage moved
less than `reltol * max(|v|, |v_old|) + vntol`, and the currents **predicted by the old partials** (`cdhat`, `cbhat`)
are within `reltol * max + abstol` of the old currents. It then reuses the old values and conductances, and the point
may be accepted on them. The decision is written by hand in each device's load function, and some parts are never
bypassed ("can't bypass the diode capacitance calculations", lines 566 and 626). The sensitivity analysis turns it
off (`cktsens.c` 317). In ngspice 47 the option's default is **off** (`cktntask.c` 105).

What we take: the test on the reads against the convergence tolerances, and "off for sensitivities". What we do not
take: the decision inside the device (ours is the solver's, from the shape), and the acceptance on kept values.

## 4. The count

One instance-pass is one instance in one evaluation pass of a Newton solve. For each, the probe compared every read
with the bytes of the function's last call. Tolerance: `1e-3 * max(|new|, |old|) + 1e-6` for a pin or a limit value,
`+ 1e-12` for an output. Runs: `decks/inverters_100` (100 `Mos1`, 46 s, 23 370 iterations, 4 766 steps of two stages,
2.45 iterations a solve) and `decks/bsim4_100` (100 BSIM4, 10 s, 2 653 iterations; first 2 000 passes).

| share of the instance-passes of the transistors | MOS1 chain | BSIM4 chain |
|---|---|---|
| no byte changed, not called (the exact kind today) | 3.6 % | 0 % |
| no byte changed, called all the same (section 2, item 1) | 14.5 % | 3.5 % |
| reals moved by less than 1 % of the tolerance | 21.3 % | 37.2 % |
| by 1 % to 100 % of the tolerance | 10.2 % | 4.9 % |
| the same three rows, but `LIMIT_AGE` changed too (the first pass of a solve) | 19.6 % | 29.1 % |
| **moved by more than the tolerance: active** | **30.7 %** | **25.0 %** |
| device code, share of the run (timers around every call, so a little high) | 29 % (13.3 s; 23.2 M calls, about 9 functions a transistor) | about 45 % (3.0 us a call) |

So 69 % (MOS1) and 75 % (BSIM4) of the instance-passes are quiet by tolerance, and 50 % and 46 % if a function that
reads `LIMIT_AGE` must see it unchanged. The count is by instance; the rule of section 5 is by function, which lies
between the two figures.

Expected gain. An honest rule calls a kept function once more in each solve (section 5.3), so of the 2.45 calls of a
solve at most 1.45 are saved: quiet share x 0.59 x device share.

| | MOS1 chain | BSIM4 chain |
|---|---|---|
| honest rule | 0.50 to 0.69 x 0.59 x 29 % = **8 to 11 % of the run** | 0.46 to 0.75 x 0.59 x 45 % = **12 to 20 %** |
| ngspice's rule (a point accepted on kept values) | at most 18 % | at most 34 % |
| against it | computing the extended values; every solve that needs one more iteration costs 2 ms here, so one more in a fifth of the solves takes the whole gain back | the same |

Not measured: chains of 1 000 and 10 000. In a chain the transistors that switch at one time are a fixed few, so the
quiet share rises with the length, and the gain tends to 0.59 x the device share; the device share itself falls as
the solve grows. Not measured either: the count by function, and the run with the option on (no code exists).

## 5. The kind by tolerance, should it be taken

### 5.1 The rule

> With the run's option `bypass` on, a function is **kept** at an iterate when each real it reads of the iterate moved
> by less than that unknown's convergence tolerance since its last call and every other byte it reads is equal. A kept
> function is not called: each value it writes is its last value moved along its declared partials. A solve converges
> only at an iteration in which no function was kept.

"Moved along the partials" is exact shorthand for "the device keeps its last linearization": the stamps of a kept
function are those of its last call. For those devices Newton becomes a chord iteration, which converges to the same
point more slowly; nothing is extrapolated beyond what Newton itself assumes.

### 5.2 What excludes a function, by what its shape declares

No list of devices. A function is never kept when:

- a byte it reads that is no real of the iterate changed: `TIME`, `FREQUENCY`, `EQUILIBRIUM`, the continuation
  values, `LIMIT_AGE`, `TERM_KERNEL_LAG`, any discrete pin. A source, and anything that reads `now()`, is therefore
  called at every time point;
- it writes anything but `TERM_VALUE`: a limit (`LIMIT_PROPOSED`, `LIMIT_VALUE`: limiting is a history between
  iterations and has no partials), `STEP_BOUND`, a `CROSSING_VALUE` (it decides an event), a `TRACE_RECORD` (a record
  of a call), an operating-point variable, a kernel; or it is flagged `OWNS_LIMIT_CORRECTION`;
- the solve is one of a sensitivity analysis, or the first iteration after a jump or a discrete change;
- its shape flags it `EVERY_ITERATE` (section 5.4).

The tolerance of a read is the solver's own for that unknown (`UnknownTolerances`: `reltol`, and the potential or
flow tolerance of the net, tightened by the pins on it); of a `LIMIT_VALUE`, the tolerance of the columns of the
limit's plan through its slopes. Nothing is declared for it.

### 5.3 How convergence stays honest

Two facts hold it. First, the last sentence of 5.1: when the update and residual tests of §17.1 pass at an iteration
in which some function was kept, the solve does not end; the next iteration calls every function at its iterate, and
the tests are judged there. The accepted iteration is one of today's iterations, with true values and true partials,
so a point is never accepted on a kept value, and a model with a step in it (a comparator at its threshold) is caught
at that iteration. Second, what is kept in a history at an accepted stage comes from `push_stage` and `accept`, which
evaluate at the solution under the exact rule alone. The price is in section 4: one true call a solve.

With the option on, the results differ from those with it off by less than the convergence tolerances and are not
equal bit for bit. Parity, the twins and every golden run with it off.

### 5.4 The author's mark

The honest rule makes the mark unnecessary for correctness; it is for a model whose author knows that a kept
linearization only wastes iterations (a comparator, a hard switch, an oscillator's core). Forms considered:

| form | verdict |
|---|---|
| an attribute, `#[no_bypass]` | No. An attribute is a mark for plugins; the compiler reads none. |
| a param of the module | No. It would be a param no model text reads, and it would be settable. |
| a path list in the session, as nodesets are | A host may want it, but it is not the author's. |
| **a marker trait of the std, implemented for the module** | **Proposed.** `impl std::analysis::EveryIterate for Comparator {}`. It is a capability of a type, declared in the std prelude in MSL as `Omittable` and `Lift` are, and a person's module and a std module use it the same way. |

In the shape it is `function_flag::EVERY_ITERATE` (2) on each analog function of the body: "the solver calls the
function whenever any byte it reads changed", which a hand-written device may set too. The solver reads the flag and
knows no module.

### 5.5 The option

`bypass`, the SPICE name, a session option beside `reltol`: `false` (default) or `true`. Not a number: the tolerance
is the run's convergence tolerance, and a second knob would be a way to loosen precision that is not `reltol`.

### 5.6 With parallel evaluation

Whether a function is kept depends on its own last call and its own reads, so it is the same for any number of
threads and any chunking; "no function was kept" is an OR over the instances, which has no order. The extended values
are written into the instance's own buffers. A fault can come only from a called function, and the first in circuit
order is reported, as the parallel lane requires. The work estimate that decides whether a pass is split counts the
instances, not the calls, so it does not depend on what was kept.

### 5.7 The texts, if taken

*ABI §7.2, cell "Called when" of an analog function.* **Old:** "a solve needs one of its writes other than a trace, or
it has none, and the bytes it reads differ from those of its last call: at most once per Newton iteration". **New:**
the same, followed by "Under the run's option `bypass` the solver MAY keep, in place of a call, the function's last
values moved along its declared partials (8.4)".

*ABI §8.4, after* Purity. **New paragraph:** "*Keeping.* A solver MAY keep a function in place of calling it when
every real it reads of the iterate lies within that unknown's convergence tolerance of its last call, every other
byte it reads is equal, it writes only `TERM_VALUE`, and it is not flagged `EVERY_ITERATE`. A solve MUST NOT end at an
iteration in which a function was kept, and what the solver stores at an accepted solution MUST come from a call."

*ABI §7, `Function.flags`:* `function_flag::OWNS_LIMIT_CORRECTION 1 | EVERY_ITERATE 2`.

*MSL §17.1, new rule after rule 2:* "With the session's `bypass` on, the solver may leave a model's equations at their
last linearization while what they read moves less than the tolerances of rule 1. The iteration that satisfies rules
1 and 2 evaluates every equation at its iterate. A module that implements `EveryIterate` is evaluated at every
iterate." *MSL §23, the table of session options:* a row `bypass`, default off. *Appendix H:* the trait.

## 6. Steps

Taken now (exact kind):

- **E1. Calls on equal bytes.** Find which request makes them (`Partials::None` then `Seeded` on one iterate) and ask
  for the partials in the first call where the second is certain. Test: a hand-written device of
  `piperine-device-fixtures` that counts its calls is called once for each distinct iterate of a transient solve;
  records of every twin equal bit for bit. Gain to report: the 14.5 % row of section 4.
- **E2. The count.** `iteration_bench` prints `GATE` lines for evaluations asked, run and run on equal bytes.
- **E3. The sentence of section 2, item 3** in ABI §8.4.

Only if the user takes the kind by tolerance (each step one implementer):

- **T1.** The texts of 5.7 and the trait in the std prelude, with the flag through IR, plan and printer. Test: a
  module that implements the trait has the flag on every analog function; one that does not has none; `abi-check`.
- **T2.** The session option, refused by name in a sensitivity analysis. Test: off by default; every record of every
  suite equal with the option absent and `false`.
- **T3.** Keeping in `FnState::call` and the rule of 5.3 in `settled`. Tests by counts, with fixtures that count
  calls: a quiet resistor network keeps and is called once a solve; a function that reads `TIME` is called at every
  time; a function that writes a limit is called at every iterate; a flagged one too; a comparator at its threshold
  gives the records of the run with the option off within the `ToleranceContract`; no solve ends on a kept iteration
  (a counter that must be 0).
- **T4.** The twins with the option on, inside their contracts, and `iteration_bench` with the gain against T2.
- **T5.** With the parallel lane: equal bits for 1, 2, 4 and 8 threads with the option on.

## 7. Risks

- The honest rule can cost more than it saves on cheap devices (section 4, "against it"). T4 measures; if a family
  loses, the option stays off for it by the person's choice, never by a list.
- A chord iteration near a strong nonlinearity converges more slowly; `EVERY_ITERATE` and the limit rule of 5.2 are
  the guards. The first is the author's knowledge, the second is general.
- The count of section 4 is by instance and samples two decks. The gain by function is not measured.

## 8. Questions for the user

**B1. Do we build the kind by tolerance now?** Example: 50 inverters, 46 s today. With it, at best 41 to 42 s, with
values that differ in the sixth digit, behind an option that is off. Parallel evaluation aims at the same 13 s of
device code and changes no digit. *Recommendation:* no. Take E1 to E3 now, land the parallel lane, measure again on
BSIM4, and take T1 to T5 only if the device code is still most of a run.

**B2. Is "a point is never accepted on a kept value" the rule you want, or ngspice's?** Example: ngspice accepts a
time point where a transistor's current was taken from the last iteration; ours would evaluate it once more before
accepting. ngspice's way doubles the gain and gives up "our precision stays". *Recommendation:* ours.

**B3. The mark.** Example: `impl std::analysis::EveryIterate for Comparator {}` in the model's file. *Recommendation:*
this marker trait; it is needed only if B1 is yes. The name is yours to choose.

**B4. The exact kind needs no mark and no option. Agreed?** Example: a source that reads `now()` is already called at
every time point, because the time is one of its reads; a MOS that reads only voltages is skipped only when every
voltage is bit-equal. *Recommendation:* yes, it stays always on, as it is today.
