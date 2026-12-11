# D-3: the code of a late `ttol` or `etol` of `cross`

**Status**: proposal, recorded as a decision in the decision log (`~/Git/piperine-decisoes.md`); the draft of Part IV (T8) writes the row with this code.
**Requirement**: POS-03 (T1 as the one description of a position).

## What the spec and the code say today

- §13 rule 10 and §14.9: `cross(e: f64, ttol: Option<f64>, etol: Option<f64>)` is a core module placed in an event position. §14.9 says `ttol` defaults to the simulator's and `etol` to the nature's `abstol` (§17.3); it says nothing about when the tolerances may change.
- §13 rule 12: the argument `e` is any `f64` expression, continuous or not. No rule is stated for `ttol` or `etol`.
- §17 (Part V): "A `ttol` or `etol` argument that is not finite and positive is error `E0510`" (phase: run). The Resolution after it reads "A tolerance the discrete side has not written yet, as at the operating point's first solve, ... has its carrier's initial value (§3.3.4)", which lets a tolerance be a discrete carrier.
- The code (`src/elaboration/digital/events.rs:367`, `optional_constant`): the argument must be a constant or a param; anything else is refused by name as `AnalogForm::ThatIsNotConstantOrParam` (a `P0001`). The solver reads the two values once, when the instance is bound (`crates/piperine-solver`, one value per `cross` instance).

So the spec text about a carrier tolerance is not what runs, and no code states the refusal. This is a divergence between the Part V Resolution and the code; the design settles it toward the code (D-3: `#[stage(param)]`), which also matches the position rule P4 (a value read once per run is a stage `param` value).

## The row (T1)

| Position | Admits | Emits | Places | Code when exceeded |
| --- | --- | --- | --- | --- |
| `ttol` and `etol` of `cross` (`#[stage(param)]` on both parameters of the intrinsic module) | `param` | no | no | `E0444`; a value that is not finite and positive, known at elaboration, is `E0510` there, at the run otherwise |

Consequences for the drafts:

- Part IV: §13 gains one rule (the next free number) stating the row; the errors table gains `E0444` ("the `ttol` or `etol` of `cross` reads a value later than `param`: a carrier, a probe or an `analysis`-stage read (§13 rule N)", phase elaboration); §14.9's Arguments cell says "`ttol` and `etol` are `param` values".
- Part V: the Resolution about "a tolerance the discrete side has not written yet" is removed (a tolerance is a `param`, so it has no carrier initial value); the `E0510` row keeps its text and its phase `run` for a param the host set to a bad value.
- `E0323` is not used: it is the code of an `analysis`-stage read in a param default, a bound value and an initial value, where the position is a declaration. A `cross` tolerance is an argument of a module, which no other row of T1 covers, and a position of its own keeps the message naming `cross`.

## The proposed code: `E0444`

- It sits in the event band of Part IV (`E0440` to `E0443`), beside `E0442` ("the argument of `at` is a continuous expression"), the same kind of rule: an event argument read at the wrong stage.
- Free at the head `7f6a70ba2`: no row of any table in `docs/spec/`, no source under `crates/*/src` spells it, `code_owners.tsv` does not list it, and no `.specs` file uses it. The unused neighbours `E0445` to `E0449` stay free. The check `codes::every_spec_code_is_raised_or_owned` (`lang-spec`) passes at the head with `E0444` absent from every table, so adding the row in T8 and its owner or raise site in the phase that implements it keeps the guard green (the row of `code_owners.tsv` is written by that task if the raise lands later).
- The previous refusal (`P0001`, `ThatIsNotConstantOrParam`) is deleted by T228, which raises `E0444` instead.
