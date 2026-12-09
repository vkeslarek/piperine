# Host Improvements Context

**Gathered:** 2026-12-10
**Spec:** `.specs/features/host-improvements/spec.md`
**Status:** Ready for tasks, after the user's review of the AFK decisions

---

## Feature Boundary

One feature in place of five (`host-iii`, `host-analyses`, `sweeps-montecarlo-optimization`, `gradients`, `live-param-defaults`). It cuts the host API once, then delivers each capability as its own merge: live session, analyses, batches, gradients, live defaults, and last a Python async layer. The command line gains keys and flags for analyses, batches and gradients, and no sequencing.

Tasks are deferred on purpose: `interpreter-removal` and `front-end-scaling` change the API first.

---

## Decisions locked by the user (2026-12-10, through the orchestrator)

| Q | Decision |
| - | -------- |
| Q2 | Pull controls and push observes. `run_until(waits) -> Stop` is the only control. `set`, `drive`, `force`, `release` and an analysis switch happen only while the run is stopped. `RunSink` (rows, records, progress) is read-only and never receives the session |
| Q19 | Gradients use forward sensitivities. The ROADMAP text that said "adjoint" is fixed |
| Q21 | The `Api` prefix is dropped: `ApiProject` to `Project`, `ApiVerdict` to `Verdict`, `ApiRecordField` to `RecordField`, `ApiHeld` to `Held` |

Every other question (Q1, Q3 to Q18, Q20, Q22 to Q26) follows the recommendation of the modelling document (artifact `dca6fdff-9681-44a5-aaa2-1f6d8205bf1b`, version `1796854561-0440`, section D and B10), by the user's delegation. The spec's "Decision coverage" table maps each to its requirements.

## Decisions taken AFK, for the user's review

Each is marked in spec.md as "AFK decision 2026-12-10, approved by the orchestrator, for the user's review".

| # | Decision | Taken by |
| - | -------- | -------- |
| AFK-1 | Paths the host forces, reads or waits on are named before the run; their members leave fusion by a named exclusion; the rest stays fused | orchestrator |
| AFK-2 | One feature; the API break is the first merge; the five old folders are superseded | orchestrator |
| AFK-3 | Forward semantics; an internal DC adjoint is allowed when the result is identical | orchestrator |
| AFK-4 | `optimize` is a manifest key only; the key table gives it no flag | orchestrator |
| AFK-5 | No continuation from a closed session | spec author |
| AFK-6 | A fused-private path is named by the host-only request field `reach`, read at build; `forceable` stays the `Ready` call for nodes | spec author |
| AFK-7 | Cancelling a no-time analysis returns `Failure::Cancelled` and the session goes back to `Ready` | spec author |
| AFK-8 | The Python async layer is the feature's last merge, P3 | spec author |
| AFK-9 | New refusals take implementation codes `P0012` to `P0016` | spec author |

## Agent's discretion (design-level, not product decisions)

- `StopReason` has five variants, not the document's four.
- A batch's `run` takes the project and settings and owns a `DesignCache`, because a structural axis needs several builds.
- `CheckVerdict` is `Pass` or `Fail`: §23.2 rule 3 gives no third verdict and no `maybe` field exists.
- A `python-layer` row kind in `host_surface.tsv` for pure-Python members that wrap a bound one.

## Deferred ideas

- Sensitivity lanes in the device ABI (1.1), which would replace the finite-difference path for event gradients.
- `.disto` on second and third partials.
- Waiting on a model's own reactions by name.
- A REPL and batch subcommands on the command line.
