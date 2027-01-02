# Changelog

What each version of Piperine means for the people who use it, newest first. Open problems are listed in `GAPS.md`.

## 0.6.0 — unreleased

### New
- A microcontroller on your board. You write its firmware in Rust, against `embedded-hal` and the traits of
  `piperine-embedded`; Piperine runs that same code in lockstep with the circuit, so the pins, the ADC, the DAC, PWM,
  timers, interrupts, UART, I2C, SPI, the watchdog and brown-out reset act on the simulated board. Community drivers work
  unchanged, and `piperine-mcu-embassy` runs `async` tasks.
- `std::bus` puts the other end of a UART, I2C or SPI bus on the board, with a monitor that records the traffic.
- A firmware that polls while its serial port or CAN controller listens costs no time point of its own: it runs ahead
  by half a bit (a UART) or to the sample point (CAN), and does exactly what it would do in step.
- For a chip that states limits, a run records the bytes the firmware takes on this computer against them, which is
  no estimate of the chip; `piperine-mcu size <elf> --limits <file>` reads the numbers from a build for the real chip.
- One chip ships: a generic one. It simulates the order of what a firmware does and the timing of its buses, not how long
  your code takes to execute. Support for a real part is a crate of its own, outside Piperine.

### Changed

- The microcontroller of 0.5 is gone, and a design or a firmware written for it no longer builds:
  - In MSL, `std::mcu::GenericMcu(gpio, adc, dac, vdd, vss)` is now `GenericPackage(pins, vdd, vss)`, with one signal
    `pins: GenericPins` whose fields are the pins by name (`pins.gpio0`), or `Mcu(pad, adc, dac, reference, vdd, vss)` in a
    package of your own.
  - In Rust, `piperine_mcu::Firmware` (`setup`, `loop_once`, `export`) is now `piperine_mcu::sketch::Sketch` (`setup`
    and `loop_once`, on the chip `Simulated`), and the library's entry returns `Simulated::export::<YourFirmware>()`.
    A firmware that must also build for a real chip is a function over the traits of `piperine-embedded` instead.
  - `AnalogInput` and `AnalogOutput` are now the ADC and DAC traits of `piperine_embedded`, and the crate has no
    `no_std` form: what a real chip shares with the simulator is `piperine-embedded`.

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
