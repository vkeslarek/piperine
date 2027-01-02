# Changelog

What each version of Piperine means for the people who use it, newest first. Open problems are listed in `GAPS.md`.

## 0.5.2 — 2027-01-02

A repair release: yields, searches, Fourier analyses and power MOSFETs no longer give a wrong answer without saying so.
Four requests that were accepted are now refused by name; each says what to write instead.

### Changed
- A batch nothing of which can fail has no yield: no point's design holds a `require`, a `fatal`, a `finish` that may
  fail or another check, and `constraints` names nothing. It runs and gives its table, says `yield: none, nothing was
  judged`, `piperine test` of it (a sweep too) fails, and a yield search of it is refused. Add a `require` or `fatal` to
  the design, or name `constraints`; a `target` alone only reports.
- `MonteCarloReport.yield_share` is `None` (`Option<f64>` in Rust, `float | None` in Python) where there is no yield. In
  Rust write `if let Some(share) = report.yield_share`; in Python test it against `None` before arithmetic.
- A Monte Carlo spread given as `rel` is refused when every param it reaches is 0. Give `sigma`, or `lo` and `hi` of a
  uniform. When some of them are 0 the run goes on and one warning names those that do not vary, and a yield search
  that brings a param to 0 goes on too, with the same warning.
- `fourier` of a `pss` run takes the orbit's frequency, `1 / period`, or a whole multiple of it; any other is refused.
  Give the orbit's frequency, which the refusal states.
- A param named twice in `gradients` (or the `wrt` of `sens`) is refused. Name each param once.

### Fixed
- A Monte Carlo run of a design with no check, or with targets alone and no `constraints`, said a yield of 100 % and passed, and a `rel` spread around 0 drew 0 every
  time and said the same. Draws that reach none of a design's checks still count as passing, and the yield line, `test`,
  a warning, the `best` line of a yield search and `draws_with_no_check` now say how many they were.
- `fourier` of a `pss` run away from the orbit's frequency printed the harmonics of a cut signal (a THD of 21.8 % where
  it is 12.9 %, and 76.6 % at twice the orbit's frequency). The sums now run over the whole orbit, and a warning names a
  component of the orbit that the fundamental asked for does not count.
- `method = "gradient"` that starts where the objective has no slope, as on a least of the margin it maximizes, says
  `flat` instead of `converged`.
- A power MOSFET (`Vdmos`) could be told a solution no transistor has, in an ordinary circuit and in silence: a high-side
  P-channel switch, 12 V supply, 0.3 ohm load, gate 6 V under the supply, `lambda` 0.05, gave 21.47 V where 11.50 V is
  right. The limiting of its voltages now keeps one memory from one iterate to the next in both directions of the
  channel, and the circuit gives 11.50 V. `VdmosSelfHeating` may still reach such a solution in rare cases, as ngspice
  can; the run then warns, naming the instance, `lambda` and the voltage. Near thermal runaway a run may now end in an
  error where it gave a false value.
- A cancelled `op` left its session failed: after a reset it now runs, as a cancelled transient resumes.
- A gradient was lost (`E0808`) after an ordinary crossing when the run located it very near its level, as with some
  switching edges of a BSIM4 output: the derivative is given.
- `piperine info` no longer pads a column to a `where` of thousands of characters, which made the table unreadable.

### Specification
- `fourier` on a `pss` run takes the orbit's frequency or a whole multiple of it, sums over the whole orbit and warns of
  a component it does not count (§23).
- A param named twice in `gradients` or `wrt` is refused (§23).
- A batch nothing of which is judged has no yield; draws that reach no check pass and are counted; `rel` around 0 is
  refused (§23.1 rule 5).
- A gradient search that starts with no slope ends `flat` (§23.2 rule 9).
- What the first row of a held node shows (§16, H1).

### Known limits
- A build with many gradient params takes a lot of memory: a BSIM4 design takes about 1.4 GB with 45 and over 4 GB with
  90. Ask for the params you need.
- `Option<f64>` params, `vth0`, `toxe` and `u0` of a BSIM4 among them, have no gradient.
- The derivative of an edge read through a `delay` can be off by up to some 9 % at default tolerances (-1.187e-9 s/V for
  -1.094e-9); it is within 1 % at `reltol` 1e-5 with 10 ps steps.
- A gradient search is local: where the objective turns flat on its way it says `converged`.
- The limits of 0.5.1 below still hold, except that of `Vdmos` with a large `lambda`, which is as said under Fixed.

## 0.5.1 — 2027-01-02

A repair release: long and continued runs no longer stop or misreport by themselves, output files keep every digit, and
Linux no longer needs a C compiler. No change to the language or the command line asks you to edit a project.

### New
- On Linux, designs build on a machine with no C compiler: Piperine uses the linker that comes with its Rust compiler.

### Changed
- CSV output (`--csv`, `table_file`) writes every number in full instead of 7 digits; the numbers read back exactly.
- `max_steps` now counts each piece of a continued run, not its whole life.
- On Windows, the downloaded compiler is a new one (`gnullvm`) that links by itself; it is fetched once.
- A comment, a value that does not change the compiled code, or a new name of a file or top that only places other
  modules no longer builds a design again.
- `piperine py init` is faster, shows what `pip` is doing, and `--source` also takes a built wheel.

### Fixed
- A fast run watching a threshold stopped between 2 s and 4.5 s with "64 consecutive rejected attempts".
- Printed rows late in a long run could show a clock or counter one edge off, and rows could share one time.
- Purely digital designs: `every` could lose an edge at or near the stop, and times were told off in the last digit.
- A run in pieces (as in a live view) ran out of its step budget and stopped.
- Runs past 4.5 s tell the stop as you asked for it, and no step is dated before the one before it.
- Ctrl-C in `piperine test` keeps the verdicts reached and says how many runs did not run.
- Clearer errors: a thermal net with no reference, a linker or `rustc` that fails, a param that cannot be set, a false
  `where`, a model panic, a stop time too long, a step that keeps being rejected.
- A `delay` whose time is a `let`, inside an `if` on a simulated value, ended in an internal error; it is now refused by name.
- A placement with thousands of params is checked many times faster.
- Two self-heating transients of `Bsim3SoiDd` that stopped by themselves now run to the end and agree with ngspice.

### Specification
- The step budget of a transient (`max_steps`) is counted for each piece of a continued run (§16.4, Appendix C.2).

### Known limits
- `Vdmos` with a large `lambda`: an operating point with reverse current may land on an impossible solution with no
  warning. Use a `lambda` whose inverse is above the rated voltage of the part.
- With analog parts, a time may be told off in its last digit, and past about 1.1 s a timer may fire one tick (1 fs) away.
- A purely digital run continued in pieces may show an edge one printed row later than a run in one go.
- `slew`, `transition`, `idtmod`, and `idt` or `delay` inside an `if`, cannot always read a `let` that `analog` assigns
  again; most such designs are refused.
- The limits of 0.5.0 below still hold.

## 0.5.0 — 2026-12-30

A large release: a library of SPICE device models, firmware and Python hosts, sweeps, Monte Carlo, optimization and
gradients, live and fast runs, and a much simpler language. Projects written for 0.4.0 need edits.

### Changed (breaking)
- `gnd` is a keyword. Rename your own ports, signals, params or variables called `gnd` (for example to `vss`).
- `ddt`, `delay`, `cross`, `above`, `limit` and `convolve` take a signal, not an expression. Declare a signal, contribute
  the expression to it and read that: `signal q: Charge; charge(q) +> c * v(p, n); i(p, n) +> ddt(q);`.
- A nature is declared as `nature N;` with `impl`s of `Potential`, `Flow` or `Discrete`, not with fields.
- The constants `Q`, `K_B`, `EPS0` and `E` are now `ELEMENTARY_CHARGE`, `BOLTZMANN_CONSTANT`, `ELECTRIC_CONSTANT` and
  `EULER_NUMBER`.
- `const fn` and `Option::expect` are gone; write `fn`, and `match` the option.
- Some programs that were accepted with a wrong or doubtful meaning are now refused with an error that names the place.
- There is no interpreter any more: remove `--backend`, the `backend` run key and `PIPERINE_BACKEND`.
- Rust library: `Backend` and `RuntimeSelection` are gone, and several `piperine-api` types changed shape.
- Hand-written device libraries must be rebuilt against the rewritten device ABI (`docs/abi/`).

### New
- `std::spice`: the ngspice device models (passives, sources, diodes, BJTs, MOSFETs, SOI, HiSIM, lines and more),
  written in MSL and compared with ngspice.
- A Python library (`piperine py init`) that mirrors the Rust one.
- Firmware in the loop: a Rust program runs beside the circuit through `extern "cosim"`.
- Sweeps over several axes, Monte Carlo with yield, optimization and gradients.
- S-parameters (`sp`) and Fourier tables.
- Force and release, waiting for an event, and runs that stop and continue, from Rust and Python.
- Live results while a run goes; Ctrl-C keeps what was made.
- A fast, less precise transient for a first look (`--fast`, `--fast-step`).
- `piperine repl`, `add`, `remove`, `update` and `tree`; PNG and text plots; ngspice raw files (`--raw`).

### Fixed
- Large digital designs compile in reasonable time and simulate many times faster, in bounded memory.
- Several periodic steady state and error message defects.

### Specification
- Version 0.5.0: the language restated as a few general rules, with the changes above; the host chapter and the SPICE
  appendix are new.

### Known limits
- `extern "C"` functions and OSDI (Verilog-A) models do not run.
- `pss` can report an orbit that is off, with no warning, for very slow or very large states.
- A delayed oscillator with a very small swing can die out with no warning; set `max_step` no larger than the delay.
- `Bsim3SoiDd` has cases that do not converge or differ from ngspice by a few percent.

## 0.4.0 — 2026-11-30

The standard library is now written in the language itself: methods, options, ranges and core functions are ordinary
declarations. A few spellings changed.

### Changed (breaking)
- `emit!("trip", v = x)` is now `emit("trip", v: x)`, and `include_str!("f")` is `include_str("f")`.
- `on settle` is now `on settle()`.
- `analysis(Dc)` is now `analysis(Analysis::Dc)`, and `analysis(Static)` is `is_static()`.
- The language server and the VS Code extension were removed.

### New
- Functions take a named variadic parameter (`..name: T`).
- Your own names may shadow those of the core library, such as `ddt` or `cross`.

### Fixed
- The error for a step that reaches its floor names the option that exists.

### Specification
- Version 0.4.1: the changes above; the methods of the built-in types are specified as library declarations.

## 0.3.0 — 2026-11-30

The first prebuilt release. Piperine is a mixed-signal circuit simulator with its own language, MSL: analog equations,
digital logic and the test bench in one typed source, compiled to native code.

### New
- The `piperine` command: `new`, `check`, `build`, `run`, `test`, `fmt` and `clean`, and the Rust library `piperine-api`.
- Analyses: `op`, `dc`, `ac`, `noise`, `transient`, `tf`, `pz`, `sens` and `pss`.
- Downloads for Linux, macOS and Windows; no Rust installation needed.

### Specification
- Version 0.4.0.

### Known limits
- External (Verilog-A and co-simulated) modules do not run; forms not yet supported are refused by name.
- The language, the command line and the library still change between versions.
