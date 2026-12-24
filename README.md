<div align="center">

<img src="assets/logo.svg" alt="Piperine" width="45%"/>

### Write the circuit, the firmware and the test in one language.<br/>Simulate them together.

</div>

<p align="center">
  <img src="assets/buck-startup.svg" alt="The buck converter of examples/buck starting up: the output ramps to 0.8 V under its digital control loop" width="85%"/>
</p>

<p align="center"><sub>
A synchronous buck converter starting up. The power stage is analog; the 200 MHz PWM, the
10-bit ADC, the fixed-point PID and the supervisor are digital. All of it is about 900 lines of
one language, simulated by one solver. <a href="examples/buck">examples/buck</a>
</sub></p>

---

## What is this?

Designing a mixed-signal circuit usually means three tools that do not talk to each other: a
SPICE netlist for the analog part, Verilog for the logic, and a pile of scripts to glue them
and check the results. Each boundary is a place where the simulation is approximate and a bug can
hide.

**Piperine** is a circuit simulator built around **MSL**, the Piperine mixed-signal language. A
transistor, a state machine, a control loop and the bench that tests them are written in the same
language, in the same file if you like, and the `piperine` command runs them on its own solver.
There is no SPICE underneath and no glue: an analog node and a digital signal meet in one
module, and a result is a function of the source, so the same run gives the same answer every
time.

Here is the whole idea in six lines: a sample-and-hold whose capture is digital and whose output
is analog.

```rust
module SampleHold(vin: Electrical, vout: Electrical, in clk: Bit) {
    signal held: Bit<f64> = 0.0;
}
digital for SampleHold { on clk.rise() { held <- v(vin); } }
analog  for SampleHold { v(vout) +> held; }
```

`digital` reacts to events, `analog` writes continuous equations, and the same module has both.

## Install

**A prebuilt binary, no Rust needed.** Download the archive for your platform from the
[latest release](https://github.com/vkeslarek/piperine/releases/latest) (Linux x86_64 and
aarch64, macOS Apple silicon and Intel, Windows x86_64), check it against `SHA256SUMS`, unpack
it and put `piperine` on your `PATH`.

Piperine compiles each design to native code. The first time it does, if no Rust compiler is
installed, it downloads a pinned one (about 180 MB, checked against a hash built into
`piperine`) into your user cache, once. Linux needs the system C linker
(`sudo apt install build-essential` or `sudo dnf install gcc`) and macOS the Xcode Command Line
Tools (`xcode-select --install`); Windows needs nothing more.

**From source**, with a Rust toolchain (1.85 or newer):

```sh
cargo install --path crates/piperine-cli
```

## Try it in one minute

```sh
piperine new rc && cd rc       # a project: an RC low-pass filter and a step-response bench
piperine run step              # a 5 µs transient
```

```console
run step: transient, top Step
@6.931071e-7+0 Step.mon trip v=5.000000e-1

time         Step.vin    Step.vout
0.000000e0   1.000000e0  0.000000e0
1.000000e-6  1.000000e0  6.320928e-1
2.000000e-6  1.000000e0  8.646682e-1
```

The line that starts with `@` is a monitor in the bench reporting the exact moment the output
crossed 0.5 V: 693.1 ns, which is RC·ln 2, located inside the time step rather than rounded to
it (`+0` is the microstep of that instant). Add `--plot step.svg` for the waveform.

## A tour

### Analog: equations, not netlists

A device is its equations. `+>` adds a term to a branch; `ddt` is the time derivative of a node or a signal, here a charge
`q` and a flux `phi` the modules declare (`signal q: Charge;`).

```rust
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
analog for Inductor  { flux(phi) +> l * i(p, n); v(p, n) +> ddt(phi); }
analog for Switch    { if ctl { v(a, b) +> 0.0; } else { i(a, b) +> 0.0; } }
```

A model has params with conditions (`is: f64 = 1e-14 where is > 0.0;`), optional params
(`rs: Option<f64>`) matched in the equations, Newton limiting (`limit` with `pnjlim`) and noise
sources (`white_noise(2.0 * Q * id, "shot")`); one block serves every analysis, DC to noise.

The standard library adds `idt`, `delay`, `slew`, `transition`, Laplace and sampled filters,
lookup tables, AC stimuli and `ddx`. Nothing is specific to electricity: a thermal or mechanical
port is declared the same way.

### Digital: reactions and typed state

`on <event> { … }` runs once when the event fires; `<-` commits a value at the end of the
instant, so two reactions never race. A signal can hold any value with a bit layout, enums with
fields included. Here is a complete UART transmitter:

```rust
#[derive(Repr, PartialEq)]
enum Tx { Idle, Start, Data { n: u3 }, Stop }

module UartTx(in clk: Bit, in baud_tick: Bit, in start: Bit, in byte: Bit<u8>,
              out txd: Bit = true, out busy: Bit) {
    signal st: Bit<Tx> = Tx::Idle;
    signal sh: Bit<u8> = 0;
    busy = st != Tx::Idle;
}
digital for UartTx {
    on clk.rise() {
        match st {
            Tx::Idle => if start { sh <- byte; st <- Tx::Start; },
            _ if !baud_tick => {}
            Tx::Start => { txd <- false; st <- Tx::Data { n: 0 }; }
            Tx::Data { n } => {
                txd <- (sh & 1) == 1;
                sh <- sh >> 1;
                st <- if n == 7 { Tx::Stop } else { Tx::Data { n: n + 1 } };
            }
            Tx::Stop => { txd <- true; st <- Tx::Idle; }
        }
    }
}
```

`busy = …` is a definition: it behaves like a gate and follows its inputs, with an optional
delay (`q = !(r | qn) after tpd;`).

### Mixed-signal: where the two meet

A voltage-controlled oscillator: its phase is the analog integral of a frequency, and its clock
edges are digital reactions to that phase crossing two levels, located inside the time step.

```rust
module Vco(vctl: Electrical, out clk: Bit = false) {
    f0: f64 = 1G;
    kvco: f64 = 100M;
    let ph = idtmod(f0 + kvco * v(vctl), 0.0, 1.0, -0.5); // phase in [-0.5, 0.5)
    signal rising: Tracked;
    signal falling: Tracked;
}
analog for Vco {
    potential(rising) +> ph + 0.25;
    potential(falling) +> ph - 0.25;
    bound_step(0.05 / f0);
}
digital for Vco {
    on above(rising) { clk <- true; }
    on cross(falling) { clk <- false; }
}
```

Events compose: `rise`, `fall`, `changed`, `cross`, `above`, `at`, `every`, `init` and `settle`,
joined with `||` and guarded with `&&`.

### Values: integers of any width, SI literals

Models compute with ordinary typed values. Integers have the width you give them and wrap there;
real literals take SI suffixes.

```rust
const C_OUT: f64 = 2.2u;              // T G M k m u n p f a
const COUNTS: u9 = 400;               // nine bits, no more

fn dithered_width(duty: u12, frame: u3) -> u9 {
    let coarse = (duty >> 3) as u9;
    let fine = (duty & 7) as u3;
    if frame < fine { coarse + 1 } else { coarse }
}
```

Every value is a value of its type from the first instant. What may be absent is an
`Option<T>`; a wire with four states (`0`, `1`, `X`, `Z`) is a `Logic<N>`.

### Structure: generic modules and generated hardware

Modules take type and const parameters with conditions; `for` and `if` generate structure when
the design is built; `let` places an instance.

```rust
module Reg<T: Repr + Default>(in clk: Bit, in d: Bit<T>, out q: Bit<T>) {}
digital<T> for Reg<T> { on clk.rise() { q <- d; } }

module Ladder<const N: usize>(a: Electrical, b: Electrical) where N >= 1 {
    r: f64 = 1k;
    signal tap: [Electrical; N - 1];
    for k in 0..N {
        let rk = Resistor(if k == 0 { a } else { tap[k - 1] },
                          if k == N - 1 { b } else { tap[k] }) { r: r };
    }
}
```

A parent reads a child's `pub` items by path (`v(top.buck.vout)`), and a module with its
params bound is a value you can pass as a param.

### Checks: the bench judges the design

`emit("stream", field: value)` writes a typed record to a named stream; `require`, `cover` and `target` are library
checks built on it, and monitors such as `Never`, `Setup` and `Hold` are placed like any
instance. `piperine test` runs every bench and judges it.

```rust
module Monitor(a: Electrical) {
    level: f64 = 0.5;
    signal over: Tracked;
}
analog for Monitor { potential(over) +> v(a) - level; }
digital for Monitor {
    on cross(over) {
        emit("trip", v: v(a));
        require("crossed_upward", v(a) >= level);
    }
}
```

## The showcase: a digitally controlled buck converter

[`examples/buck`](examples/buck) is a 9–16 V to 0.8–5 V, 5 A, 500 kHz synchronous buck
converter whose loop is entirely digital. Its [`SPEC.md`](examples/buck/SPEC.md) was written
first; the model cites it, and its tests run it.

| Part | In MSL |
| --- | --- |
| power stage | switches with on-resistance, body diode and output capacitance; inductor, capacitor, current sense, load |
| measurement | resistor divider, a 10-bit ADC, comparators for under-voltage and current limits |
| modulation | a 200 MHz counter PWM with 3-bit dither, dead time, cycle-by-cycle cuts and a shoot-through monitor |
| control | a soft-start ramp and a fixed-point PID with anti-windup |
| supervision | modes, faults, hiccup restart, power-good |

The power switch is a few lines of physics:

```rust
pub module PowerSwitch(d: Electrical, s: Electrical, in g: Bit) {
    ron: f64 = 20m where ron > 0.0;
    roff: f64 = 1M where roff > ron;
    tsw: f64 = 5n where tsw > 0.0;
    coss: f64 = 200p where coss >= 0.0;
    vf: f64 = 0.7;
    rd: f64 = 20m where rd > 0.0;
    signal q: Charge;
    let gate = transition(if g { 1.0 } else { 0.0 }, 0.0, tsw, tsw);
}
analog for PowerSwitch {
    let gch = gate / ron + (1.0 - gate) / roff;
    charge(q) +> coss * v(d, s);
    i(d, s) +> gch * v(d, s) - body_diode(v(s, d), vf, rd) + ddt(q);
}
```

and the controller ([`control.msl`](examples/buck/src/control.msl)) is the firmware you would
write for a microcontroller: a Q4 fixed-point PID with anti-windup on `i16`/`i32` values.

`piperine run startup` simulates 600 µs of the closed-loop start, every tick of the 200 MHz PWM
counter and every ADC sample included, and ends regulating at 0.8 V within 3 mV.

## What the host does

The **host** is the `piperine` command, or your own program through the Rust library
`piperine-api`. It picks the top module, sets params, drives the top ports, asks for an analysis
and reads every node, signal and stream by its path.

Nine analyses: `op`, `dc`, `ac`, `noise`, `transient` (analog and digital together), `tf`, `pz`
(poles and zeros), `sens` and `pss` (periodic steady state).

```sh
piperine check                          # parse, resolve, type-check, elaborate
piperine run step                       # a run declared in Piperine.toml
piperine run f.msl --analysis op        # a lone file
piperine run step --param r1.r=2200 --plot out.svg --csv out.csv
piperine test                           # every run, judged by its checks
```

Params change between solves without recompiling, so sweeps, Monte Carlo and optimization are
host loops over the same compiled design.

## Why trust it

- **Checked before it runs.** Names, types, natures, port directions and param conditions are
  checked when the design is built. Every error has a code and a source location, and a form
  that is not implemented yet is refused by name (`P0001`), never silently approximated.
- **Cross-checked against ngspice** on twin circuits, under fixed tolerances, across the
  analyses.
- **Deterministic.** Commits apply at the end of an instant and crossings are located, not
  sampled, so a run does not depend on scheduling order or step size luck.

## Status

> **Work in progress.** The language, the command line and the library still change. Use
> Piperine to explore and to contribute; it is not ready yet for work you depend on.

The specification is complete, and the front end parses and resolves all of it. Most of the
language runs today, every example above and the whole buck converter included, compiled
to native code. What does not run
yet is refused by name; the main open items are `extern` modules (reusing Verilog-A models
compiled to OSDI, or another simulator by co-simulation) and foreign functions.
[`GAPS.md`](GAPS.md) is the complete, honest list.

## Learn more

- **[The MSL Book](docs/book/)**: the user manual, from the first module to the solver.
- **[The specification](docs/spec/index.md)**: the definition of MSL, with its grammar and three
  galleries of worked models.

## Building

```sh
cargo build --release -p piperine-cli   # the `piperine` command
cargo test --workspace                  # the test suite
```

The workspace: `piperine-language` (front end), `piperine-ir` and `piperine-plan` (the elaborated
design), `piperine-transpile` (the compiler), `piperine-abi` (the device ABI, specified in `docs/abi/`) and `piperine-abi-macros` (its device-authoring attributes),
`piperine-numbers`, `piperine-analog-solver`, `piperine-digital-solver` and `piperine-solver`
(the engines and analyses), `piperine-api` and `piperine-cli` (the host), `piperine-project`
(packages), `piperine-parity` (the ngspice harness).

## License

See [LICENSE](LICENSE).
