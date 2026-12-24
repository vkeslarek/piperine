# A value that depends on params alone is computed once

**Status:** design of T910 to T913 (phase 6g). It supersedes design §12.3 of `front-end-scaling` (FS-26), whose
`ParamOnlyLets` it replaces. No text of `docs/spec/` changes: when a pure value is computed is not observable (§1.5),
and the design below keeps the one thing that is, the fault. No text of `docs/abi/` changes either.

## 1. The rule

> A value of an `analog` body is **prepared**, computed once in `f64` outside the function Newton evaluates, when
> everything it reads is constant between two changes of what the parameter cone reads, and computing it is more than
> one operation.

The decision is by what the value *reads*, followed through the `let`s it names. Neither the spelling of a `let`, nor
the place (module body or block), nor a list of functions takes part.

| Constant | Not constant, stays in the function |
| --- | --- |
| a param, a structural param, a literal | a potential, a flow, a carrier and its past, a stream |
| `temperature()` and whether the run set it | `now()`, `freq()`, `is_static()`, `gmin()`, `source_scale()` |
| `analysis(..)`: the ABI holds the kind for the whole analysis | the result of `ddt`, `idt`, `delay`, a filter, `last_accepted`, a `limit`, a stimulus or a noise source |
| a session parameter (`simparam`) | `ddx`; a contribution, a `trace`, a record, a `bound_step` (their *arguments* may be prepared) |
| a local whose every write is constant | a local written under a condition that is not constant |
| straight-line code; code that may run long where constants decide that it runs (§4) | code that may run long where something else decides |

A call reads what its body reads, so `f(r)` where `f` calls `temperature()` is prepared and where it calls `now()` is
not. A random draw is no case of its own: `std` draws from a key, so `draw(seed)` over a param is constant, and one
over a carrier is not.

**What is worth its storage.** The largest constant sub-expression is taken, so `v(p) * (r.sqrt() / l)` prepares
`r.sqrt() / l`. It is taken when computing it, following its `let`s, runs a call, a loop, a math function, a `match`,
or more than one operator. A literal, a param, a field or one operator stays: it costs what the read that would
replace it costs. An element or a field of a stored value is read at its own bytes, the rest left alone. That is a comparison of two counts, not a number to tune.

**One value, however often it is written.** The elaborator writes a module `let` again at each read a placed operator makes of it.
Two constants of one written form over equal operands, the second under the tests of the first, are one computation: the second
expression reads the first's bytes, and the second `let` is a copy (`PreparedCode::Same`). A form that can fault is equal to one of
the same source place alone, for its fault names the place; a loop, a closure and a local that is assigned are equal to none.

**An index within its array faults nothing.** An index whose bounds, taken from literals and the loops around it, lie within the
array is no reason to hold long code back after it (§4).

**What can be stored.** Reals, integers, `bool`, and arrays, tuples and structs of them. A constant of another type
(an enum, a `str`, a function value, `()`) stays in the function; the storable values computed from it are prepared.
A closure is left as it is written, for a function value outlives the read of the pin: the `let`s it captures stay
beside it, each the read of its value. A struct that can be stored is printed with its pin form (`Clone`, `Copy`,
`PartialEq`, `Carried` and its lift to the block's number) in every design that has an `analog` block.

## 2. Where the split is made

In `piperine-plan`: `PreparedValues` (`src/prepared.rs`), a side table beside the `Ir`, built once per body and held
by its `BodyPlan`. It names the expressions the function reads prepared, the statements the function drops, and the
steps that compute them, in source order. The `Ir`, its text and its goldens do not change, as the fusion plan's
do not. The printer consults the table where it prints an expression or a statement.

A mutable local is prepared as a whole or not at all: its `let` and each statement that writes it are constant and
stand in one statement list (`let mut s = 0.0; for .. { s += .. }`).

## 3. Where the values live, who recomputes and when

One private discrete pin per body instance, `prepared:values`, written by one function of the shape of the same name.
The pin is a run of bytes, the values one after another, then a mark for each fault (§4).
Its reads are params and `GLOBAL` pins alone, so the function is in the **parameter cone** (ABI §9.3), which has the
exact rule wanted, and already serves `check:<p>`, `ddt<k>.abstol` and `delay<k>.max`:

| Change | What runs it |
| --- | --- |
| host `set` between analyses | the store holds the param's new bytes; the cone runs at the start of the next analysis |
| a point of a `dc` sweep, of a Monte Carlo, of an optimizer | the same: each point is a host write and a start |
| temperature | the `GLOBAL` pin is a read of the function, so its change marks it |
| the kind of the analysis | the same, by the `GLOBAL` pin of the kind (below) |
| a structural change | the instance is bound again, with a new pin |
| a Newton iteration, a step, a `gmin` or source ramp | nothing |

**The kind of the analysis inside one run.** An analog function reads `analysis(..)` from a net of the digital store too
(`ANALYSIS_*`), through the same copy as every other net, so a prepared value cannot be older than the kind it was
computed under: what brings the new kind to the analog side brings the new values with it. The kind is committed when an
analysis starts (`DigitalSolverAdapter::start`), and `Protocol::operating_point` settles the definitions, the cone among
them, before the first solve (`settle_before_first_solve`). It holds for the operating point an analysis starts from as
well (§11.1): the one of a transient is `Transient`, of an `ac` is `Ac`; `sp`, `tf` and `pz` take their operating point as
`Dc` and keep that copy for the sweep. (The branch `ha-fixes` makes that kind `Ac`, through `DcSolver::under` and
`linked_as`: the same start and the same settle, so the values follow. The check for whoever merges the two is
`params_once::a_prepared_value_sees_the_kind_of_analysis_the_function_sees_in_every_solve`, which holds on both sides:
a device that prepares a value under `analysis(Analysis::Ac)` against one that reads the kind in the function, under
`op`, `ac`, `noise`, `tran`, a `dc` sweep point, `tf`, `pz` and `sp`.) A point of a `dc` sweep that continues from the one before keeps its kind and
commits what the host changed (`continue_point`). `is_operating_point()` is `is_static()` and not a sweep: `is_static()`
does change inside a run, so it is not constant and stays in the function with what reads it.

**Before the first solve.** No device is evaluated before the discrete side starts. A DC and a transient solver learn the
pattern of their matrix from the positions the devices declare (`NonLinearSystem::positions`, ABI Annex D), not from an
evaluation at zero, which read the pin while it was still zero bytes. Every small-signal solver evaluates at an operating
point that is already solved.

The values are per instance: two instances of one body have other params. The function runs twice at a start (ABI
Annex D: the check on the copy, then the instant), never per iteration.

Every other analog function of the body declares one more read, the pin, after those its dependencies give, and no
partial by it. It keeps the reads it depends on, so the shape says what it depends on as before, and binds those its
code uses. The functions of the parameter cone itself compute what they need.

## 4. Faults

The function that computes the values **never faults because of a value**: it catches the panic of a step (`panic`,
an index outside its array, a division by zero, a loop past its bound) and marks the values that needed the step, one
bit a slot at the end of the pin. A step whose input is marked is marked with the same message.

A function that reads a value whose bit is clear reads the value and nothing else, whatever other faults the pin holds.
Where it reads a marked one it computes the values again, in `f64`, to have the message, and raises it **there**. A prepared statement that can fault keeps its place in the function as a raise that does nothing without a
fault. So:

- a fault behind `if v(p) > 1.0 { .. }` that is never reached does not fail the run, as today;
- a fault that is reached is raised by the same function (`terms`, `noise`), at the same evaluation, with the same
  message, which already names the place in the source.

**What is computed ahead runs only where the source would have run it, unless it is straight-line code of a bounded
length.** The bounds of a run hold one loop (2^24 iterations) and the depth of a recursion, not the work of nested loops
nor the calls of a recursion that calls itself twice, so code of either kind computed where the source did not reach it
could run practically for ever, with no fault to catch. `CodeLength` counts the operations of code by its form: a loop over
a range written as numbers runs its body once per pass, and any other loop, a recursive call, a call of a function value, and any call that reaches one have no bound, and code of more than 65536
operations counts as long too. For the code that stands

- **under constant tests** (`if`, a pattern, the right of `&&` and `||`): a step that may run long, or that can fault,
  carries the tests, each stored as a `bool` the function reads too, and does not run where one fails. The value it did
  not give is marked, and no function reads it, for it makes the same tests;
- **after a statement that can fault**: when that one faulted, a long step does not run, and holds the same message. Nor
  does it run on params that fail a `where`: a write is judged after the parameter cone ran on it, so the long step asks
  the `where`s first;
- **where something else decides** (a test of a potential, the body of a loop the function runs, a `return`, or a fault of
  code the function runs before it; what another function than the block's evaluates, below): code that may run long stays
  in the function, and nothing it gives is constant. Straight-line code there is computed ahead
  as anywhere.

What a site is given is evaluated so, a `let` it reads being code of the block wherever it is read:

| Given to | Evaluated by | When |
| --- | --- | --- |
| `ac_stim`: magnitude, phase | `stim:<k>` | a small-signal sweep |
| `bound_step`: the step | `cap:<k>` | an accepted solution |
| `limit`: input, limiter, seed | `limit:<site>` | an iteration, where the `limit` stands enabled; the seed where it has no past |
| the noise sources: density, exponent | `noise`, one for every source | a noise sweep |
| `convolve`: kernel, steady gain, response | `convolution<k>.*` | a transient, an operating point, a small-signal sweep |
| `ddt`, `delay`, `last_accepted`: input, time | `terms` | where the block ends |
| an observable | the operating-point function | an accepted solution |
| `cross`, `at`, a tolerance, a `max`, a `where` | functions that read no prepared value | they compute it in place |

A fault of one of these ends no run of the block, so no long step of the block waits for it.

Straight-line code can thus run out of the tests that are not constant. So a step counts as one that can fault
when the code *moved* can: a read a test kept from faulting (an index under its bounds test, a division under its zero
test, an `unwrap` under `is_some`, the payload of a variant under the test of the variant) is an attempt like any
other. The payload is the one read that raises nothing where it stands, for a pattern makes the read and its test
together; `Ir::moved_statement_can_fault` follows the tests inside the code moved and takes a slot for a payload none of
them holds for. `temperature().unwrap_or(300.0)` holds its test and takes none.

The messages are not stored in the pin: a pin has a fixed size, and the second computation runs only where a fault
is raised, which ends the evaluation.

## 5. Sensitivities

`d(value)/d(param)` still exists, in each form:

- **Today's `sens`** solves the operating point again at `p ± dp`, two host writes, so each solve runs the cone.
- **Today's adjoint** (a call of the solver's library, which the host does not offer) differences the stamps at one
  operating point. It moved the param's own slot of the analog side alone, so it saw no value a discrete function
  computes from the param: a drive over params before this change (0 for 2.5e-4 in the device of T911, on `main` too),
  the prepared values after it. It now moves the param on a copy of the digital store, runs the definitions there, and
  gives the analog side every net they changed. This is the one solver change (T911).
- **Forward gradients.** The computation is printed as one generic function, `prepared_block<R>`, which
  `prepared_values` calls at `f64`. The gradients feature calls it at a dual of one derivative, per param asked:
  the narrow number, not one as wide as the device's unknowns.

## 6. Digital bodies

No change. A `drive` runs only when a read changes, in `f64`, and a value of params alone in a drive or a reaction is
computed once per run of it, not per Newton iteration. A body's `check`, `ttol`, `etol` and drives keep their own
computation.

## 7. Rejected

- **A pass over the `Ir` that makes carriers and drives of the values:** they would be nets the host sees and the
  fusion plan weighs, a setup would run once per value, and the authored tree of a body would no longer be the source's.
- **A new form of expression in the `Ir`:** each reader of the `Ir` would learn a form only the printer needs.
- **A memo inside the device instance:** the device cannot know when to drop it (`dc` sweep, checkpoint), and ABI §5
  gives a device no such state.
- **A new phase of the ABI:** the parameter cone is that phase.
- **One pin per value:** one more net per value and instance; the values change together.
- **A list of setup functions, or `let`s alone:** a rule by spelling.
- **Keeping `ParamOnlyLets` beside this:** it still runs once per call of `terms`, holds reals alone and skips what can fault.
- **Leaving what can fault in `terms`:** every loop can fault (its bound), so the setups that matter would stay.
- **Storing the values wide enough for the partials by the params:** paid by every run, asked by few.
