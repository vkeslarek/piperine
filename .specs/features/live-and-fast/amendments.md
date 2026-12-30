# Live and Fast: the amendments, as text ready to apply

Applied by T12, each where it says. Every block that changes a rule is marked as the specification marks its
amendments. Nothing in the language, the IR or the ABI changes.

## `docs/spec/part_v_execution.md`, §17.2

**After rule 1**, a new sentence at the end of the rule:

> A transient that gives a **fast step** (§23, the run key `fast_step`) measures the truncation error only of a step
> longer than the fast step: a step no longer than it is accepted untested, and is counted.

**Rule 5**, a new last sentence:

> In a transient that gives a fast step, a cap shorter than the fast step is the fast step, that of a moving delay
> (§14.6.6) too: a delay shorter than the fast step is read inside the step.

**After the Advance procedure**, a new paragraph:

> **The fast transient.** A fast step is the shortest time whose detail the run keeps. It changes how the candidate of
> A1 is chosen and nothing else: no candidate is shorter than the fast step on behalf of the truncation error (rule 1)
> or of a cap (rule 5), and the step after a jump (§15.2) is not shorter than it either. Every other bound of A1 holds
> as written: the next scheduled time that is a time point, the stop time and a located crossing (§17.3) are landed on
> exactly, however close they lie, so the discrete side of a fast run is that of the normal run for the same analog
> values. Convergence (§17.1) is not relaxed: when Newton does not converge at a step, the step is cut as in any
> transient, below the fast step if need be, and `E0508` stands at the smallest step. What a fast run loses is what
> moves within one fast step: the integration method damps it. A result of a fast run says that it is one and gives the
> fast step.

**In the table of situations**, a new row:

> | `bound_step(dt)` with `dt` under the fast step of a fast transient | no: caps the step at the fast step | no |

**After the Resolutions of §17.2**, a new block:

> **Amendment.** (user, 2026-12-29) The fast transient. Until now every transient tested every step above `dt_min`
> against `trtol`, and a `bound_step` bound whatever its size. A run may now name a fast step below which neither
> holds. A run that names none is unchanged.

**The row of `E0508`**: no change. Its "smallest step the simulator takes" is `dt_min` in a fast run too.

## `docs/spec/part_viii_host.md`, §23, the paragraph of the run keys

In the list of run keys, after `dt_min`: `fast` and `fast_step`. After the sentence on `dt_min`, a new paragraph:

> `fast_step` gives a transient its fast step, in seconds (§17.2): the shortest time whose detail the run keeps.
> `fast = true` gives the stop time divided by 1000 when `fast_step` is not given. They belong to the analysis
> `transient` alone and do not go with `gradients`: any other run refuses them with `P0010`, as it refuses every key it
> does not read. A fast step that is not finite and positive, is under `dt_min`, or is above the largest step of the
> run is refused before the run, naming the key. The outcome of a fast run carries a report (§21): the fast step, the
> steps accepted untested and the share of the run's time they cover, the caps raised, the time points that lie closer
> to the one before than the fast step, and the pulses shorter than the fast step, with the time and node of the first: a
> node that left a value and came back within one fast step by more than a twentieth of the range it had covered (and by
> more than `reltol` and `vntol` tell apart), at most one a node a fast step. A host warns of them. No pulse does not say
> that the run is right: an oscillation of four or five steps a period loses its size and leaves none.

In §21, a new paragraph (Part VIII has no text on the rows a run hands as it goes; the rule lives only in the doc
comment of `RunSink::row`, which T8 rewrites to the same words):

> The columns of the run's table once (again when a run stopped inside its operating point begins again), then one row
> of it, once no later change can reach it. An analysis with points
> (`dc`, `ac`, `noise`, `sp`, `transient`) hands each row as it is made; `op`, `tf`, `pz`, `sens` and `pss` (whose
> orbit is whole once it is found) hand theirs when they end. A run stopped
> by its cancel token keeps the rows it made: a transient is suspended and goes on once the token is reset; any other
> analysis with points ends at the point it was at.

## `docs/spec/appendix_c_implementation.md`, C.2.1

Two new rows after "maximum time step":

> | fast step | none: the run is not fast. The run key is `fast_step`, seconds; with `fast = true` and no `fast_step`, the stop time divided by 1000 | §17.2, §23 |
> | step control in a fast transient | the controller of the row above, its proposal never under the fast step; a step rejected for its truncation error is retaken at the larger of an eighth of it and the fast step; a step rejected by Newton is divided by 8 with no floor but `dt_min` | §17.2 |

## `docs/abi`

No change. A device's step bound (`CAP`) is what it was; the solver raises it in a fast run, and no device reads the
fast step.

## The surface, in full words

| Where | Normal today | Added |
| --- | --- | --- |
| Run table (`Piperine.toml`) | `max_step`, `dt_min` | `fast = true`, `fast_step = 2e-6` |
| Command | `--max-step`, `--dt-min` | `--fast`, `--fast-step <SECONDS>`; `--csv -`, `--records -`; an interrupt stops and keeps |
| Rust | `RequestOverrides::max_step`, `RunOutcome::statistics` | `RequestOverrides::{fast, fast_step}`, `RunOutcome::fast: Option<FastReport>`; `RunSink::row` for every analysis |
| Python | `Session(..., max_step=...)`, `Outcome.statistics` | `Session(..., fast=True)` or `fast=2e-6`; `Outcome.fast`; `sink.row` for every analysis |
| REPL | `run`, `continue <stop>` | `fast <seconds>`, `fast on`, `fast off`; an interrupt suspends; `continue` |
