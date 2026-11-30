# Python Host Context

**Refined:** 2026-11-30. **Spec:** [spec.md](spec.md). **Status:** Design input; the approvals and
proposals are called out below.

## Feature Boundary

This feature makes the current MSL host usable through `import piperine` by wrapping `piperine-api`.
It neither revives the former Python host's Verilog-AMS/PHDL model, nor adds Python work to the Rust
host lanes. On 2026-11-18 the user chose to finish the host in Rust first so that changes to it
would not have to be made twice. The 2026-11-29 roadmap puts `python-host` at position 12.

On 2026-11-30 the user fixed the following boundaries:

- `piperine-python` imports `piperine-api`; the Python package is `piperine`.
- PyO3 is approved for the binding.
- `host-iii` is not being done now, so `force`, `release`, waits, `run_until`, continued transients,
  reads/probes at an instant and interruption of a running simulation stay with `host-iii` and its
  solver owners. This feature binds only the Rust host that already exists.
- The solver must not be modified by this feature; that is another model's responsibility.
- The Rust and Python hosts must be paired: same look and feel, with only documented Pythonic shape
  adaptations.
- Add `piperine py init` for project setup (venv, local package, pytest, starting test) without
  turning the CLI into a Python test runner.
- Every current host operation exposed to Python must have a configured pytest test in the API
  test matrix.

## Approved Decisions

The user accepted the recommendations of all seven original questions on 2026-11-18. The following
are commitments, not defaults inferred from the code:

| Question | Decision |
| --- | --- |
| Q1: Binding | In-process PyO3 extension `crates/piperine-python` built by maturin using `abi3`. No subprocess wrapper or new C host ABI. |
| Q2: Surface | Private `_piperine` mirrors the Rust host; typed facade `piperine` adapts names and argument/result presentation and makes the usage illustrated by Part VIII possible. A parity gate checks the mirror. |
| Q3: Waits | The blocking Rust pull interface is the long-term primitive and `asyncio` builds on it. **Deferred:** `host-iii` is not being done now, so this feature has no live waits. |
| Q4: Tables | NumPy required. DataFrame conversions to pandas and Polars optional. |
| Q5: Plotting | Matplotlib via `piperine[plot]`, optional; notebooks use the same Python plotting. No Rust SVG requirement and no new plotting engine (MD-89). |
| Q6: Distribution | Install from the repository now. Publishing wheels is a release decision later. |
| Q7: Testbenches | Use pytest, not discovery by the Piperine CLI. `piperine py init` only scaffolds the venv and test file; it does not run or discover tests. |
| 2026-11-30: Crate dependency | `piperine-python` depends directly on `piperine-api`. The imported Python package is `piperine`; Rust keeps ownership of host behavior. |
| 2026-11-30: Binding | PyO3 `#[pyclass]`, `#[pymethods]`, `#[pyfunction]` and `#[pymodule]` are approved only in `piperine-python` (MD-87). This is not a general macro exception. |
| 2026-11-30: Branch rule | Agents work only on their assigned branch. Only the repository owner integrates into `main`; no agent changes `main` or uses PR auto-merge (MD-86). |
| 2026-11-30: Paired hosts | The Python host mirrors the current Rust host with the same look and feel; only Pythonic shape adaptations are allowed, each documented and gated (MD-88, PYH-16). |
| 2026-11-30: Deferred host-iii | `force`, `release`, waits, `run_until`, continuations, reads at an instant and cancellation are not implemented here. They stay with `host-iii`/solver owners. |
| 2026-11-30: No solver changes | This feature binds the existing host and does not modify the solver, device ABI, analyses, numerical behavior, run control or transpiler. |
| 2026-11-30: Compatibility floor | GIL-enabled CPython 3.11+ with `abi3`; validate the floor and the newest supported CPython in the Python lane. |
| 2026-11-30: Value contract | The typed NumPy representation, exact widths, `ABSENT` and `Option` rules in the spec are approved. |
| 2026-11-30: Packaging | Workspace member outside `default-members`, opt-in Cargo feature, maturin source install. |
| 2026-11-30: Presentation | CSV, DataFrames and plots use Python libraries. Rust keeps the values and host rules; Python rendering is not required to match CLI CSV/SVG byte for byte (MD-89). |
| 2026-11-30: Python setup | `piperine py init` creates/reuses `.venv`, installs the local package and pytest, and writes `tests/test_piperine.py`; it does not run tests (Q7). Requested by the user; exact flags are proposed. |
| 2026-11-30: Python tests | Every current host operation exposed by Python gets a configured pytest test, tracked by a test matrix keyed to the same Rust item as the parity table. Requested by the user; exact matrix format is proposed. |

## Undiscussed Details and Draft Defaults

These are the gray areas of the refinement. None is a new approval; [the spec](spec.md#assumptions--open-questions)
and the draft design give the defaults and the checks that make them reviewable.

| Area | Default and reason |
| --- | --- |
| How a script names a run | Keep manifest order, package/lone-file distinction and override precedence. `Session(path, ...)` is a convenience over `Project.open(...).session(...)`, not a second solver entry. |
| Session lifecycle | One-shot `run`; idempotent close; no replay. The value contract is approved, but the detailed lifecycle remains a design proposal from MD-66/MD-78 and the current Rust API. |
| Mapping table | Exact Rust item → Python member, with every Pythonic adaptation and exception named; a stale row fails. |
| `piperine py init` flags | `--source`, `PIPERINE_PYTHON_SOURCE`, `--python`, `--venv`, `--run`, `--force`; exact spelling and defaults are proposed. |
| Python test matrix | A checked-in matrix plus pytest collection gate; exact file format is proposed. |
| Documentation scope | Which Book/README listings run now versus carrying a deferred `host-iii` marker. |

## Specific References

- `docs/spec/part_viii_host.md` sections 23.1-23.3: semantics and explicitly illustrative Python
  sketches, not a frozen old API. Its `force`, waits and continuation parts depend on `host-iii`.
- `examples/rc/Piperine.toml`: the current package example with `op` and `step`.
- `examples/buck/README.md` and `examples/buck/SPEC.md` sections 10/10.1: the live S1 scenario needs
  `host-iii` waits; it is not a current Python example. The static analysis and result paths remain
  valid references.
- `ROADMAP.md` and `GAPS.md` B4, H1/H2/H6/H7/H8: order and division of responsibility.

## Deferred Ideas

`force`, `release`, waits, `run_until`, continued transients, reads at an instant, cancellation and
the buck S1/S1b/S2-S10 Python scenarios stay with `host-iii` and `buck-scenarios`. S-parameters,
Fourier, distortion, operating-point variables, multi-axis sweeps, Monte Carlo, optimization,
gradients and live parameter defaults stay with their Rust host features. PyPI/release
distribution, an embedded Python REPL, Python devices or plugins, a GUI, a `piperine py test`
runner/test discovery, and the old sketch helpers `clock`, `until(predicate)` and `min_over` as
simulation primitives are outside this feature.
