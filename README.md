<div align="center">

<img src="assets/logo.svg" alt="Piperine" width="36%"/>

### Write the circuit, the firmware and the test in one language.<br/>Simulate them together.

**Piperine** is a mixed-signal circuit simulator, and **MSL** is its language: transistor equations,<br/>
state machines, control loops and their test benches in one typed source, compiled to native code.

</div>

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/buck-startup-dark.svg">
  <img src="assets/buck-startup-light.svg" alt="A buck converter starting up: the output voltage follows the reference ramp to 0.8 V while the duty, the supervisor's mode and the power-good flag change below it" width="880">
</picture>
</p>

The picture is [`examples/buck`](examples/buck): a 500 kHz synchronous buck converter whose loop
is digital. The power stage is analog equations. The 200 MHz PWM counter, the 10-bit ADC, the
fixed-point PID and the supervisor are logic. It is about 900 lines of MSL, and every trace above
comes from one `piperine run`, on one solver. There is no SPICE underneath and no glue between an
analog tool and a digital one.

Here is the idea in six lines: a sample-and-hold. Its capture is a digital event. Its output is an
analog node.

```rust
/// Samples `vin` on each rising edge of `clk` and holds it on `vout`.
module SampleHold(vin: Electrical, vout: Electrical, in clk: Bit) {
    signal held: Bit<f64> = 0.0;
}
digital for SampleHold { on clk.rise() { held <- v(vin); } }
analog  for SampleHold { v(vout) +> held; }
```

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/sample-hold-dark.svg">
  <img src="assets/sample-hold-light.svg" alt="A 1 kHz sine, the staircase the sample-and-hold makes of it, and the 8 kHz clock in a digital lane below" width="880">
</picture>
</p>

**Contents:** [Try it](#try-it-in-one-minute) ·
[One language](#one-language-for-analog-digital-and-both) ·
[Types](#types-instead-of-netlists) ·
[SPICE models](#the-spice-models-as-source-you-can-read) ·
[Analyses](#every-analysis-from-one-description) ·
[Tests](#the-bench-judges-the-design) ·
[Sweeps and optimization](#sweep-differentiate-optimize) ·
[Monte Carlo](#build-it-five-hundred-times) ·
[Firmware](#run-the-real-firmware-against-the-board) ·
[Hosts](#the-command-line-rust-and-python) ·
[Limits](#status-and-limits)

## Try it in one minute

Download the archive for your platform from the
[latest release](https://github.com/vkeslarek/piperine/releases/latest) (Linux x86_64 and aarch64,
macOS Apple silicon and Intel, Windows x86_64), check it against `SHA256SUMS`, unpack it and put
`piperine` on your `PATH`. Or build it, with Rust 1.85 or newer:
`cargo install --path crates/piperine-cli`. That release build links with full LTO: give it 6 GB of free memory (one
`rustc` takes 5.7 GB at its peak, on `piperine-language`).

```sh
piperine new rc && cd rc       # a project: an RC low-pass filter and a step-response bench
piperine run step              # a 5 µs transient
```

```console
run step: transient, top Step
@6.931071e-7 Step.mon trip v=5.000000e-1

time         Step.vin    Step.vout
0.000000e0   1.000000e0  0.000000e0
1.000000e-6  1.000000e0  6.320928e-1
2.000000e-6  1.000000e0  8.646682e-1
3.000000e-6  1.000000e0  9.502193e-1
4.000000e-6  1.000000e0  9.816886e-1
5.000000e-6  1.000000e0  9.932653e-1
```

The line that starts with `@` is a monitor in the bench. It reports the moment the output crossed
0.5 V: 693.107 ns. The theory says RC·ln 2 = 693.147 ns. The crossing is located inside the time
step, not rounded to a row of the table. Add `--plot step.svg` for the waveform, and run
`piperine test` to have the bench judge the run.

Piperine compiles each design to native code. The first time, if no Rust compiler is installed, it
downloads a pinned one (about 180 MB, checked against a hash built into `piperine`) into your user
cache. Linux needs nothing more when the compiler carries its linker, as the one Piperine fetches
does (x86-64 and AArch64 with the GNU C library); with another compiler, the system C linker
(`sudo apt install build-essential`). `PIPERINE_LINKER=cc` or `own` chooses one. macOS needs the
Xcode Command Line Tools; Windows needs nothing more.

> [!NOTE]
> Piperine is under active development, and this page shows where it is going as well as where it
> is. The newest features below may still be on their way to `main` and to the release: the full
> SPICE device library (BSIM, SOI, HiSIM), sweeps with Monte Carlo and optimization, and the
> firmware toolkit. If a command or a model is missing in your copy, that is why. Everything shown
> was run; nothing here is a mock-up.

## One language for analog, digital and both

A module says what a part is. An `analog` block writes its equations, a `digital` block its
reactions, and one module may have both. `+>` adds a term to a branch, `ddt` is a time derivative,
`<-` commits a value at the end of the instant, so two reactions never race.

```rust
module Capacitor(p: Electrical, n: Electrical) { c: f64 where c > 0.0; signal q: Charge; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
```

The two worlds meet through events. This comparator with hysteresis is the whole source of `A2D`
in the standard library. Its thresholds are analog quantities, and its output is a bit:

```rust
module A2D(a: Electrical, out d: Bit = false) {
    vth: f64 = 0.6;
    hyst: f64 = 50m;
    signal rising: Tracked;
    signal falling: Tracked;
}
analog for A2D {
    potential(rising) +> v(a) - vth - hyst / 2.0;
    potential(falling) +> vth - hyst / 2.0 - v(a);
}
digital for A2D {
    on above(rising) { d <- true; }
    on above(falling) { d <- false; }
}
```

Put it on a 1 kHz sine with a counter behind it, and the counter's records carry the time of each
crossing:

```console
$ piperine run cycles.msl --analysis transient --stop 3e-3 --print-step 1e-3 --print count --stream pulse
run cycles: transient, top CycleCounter
@1.594214e-5 CycleCounter.ctr pulse t=1.594214e-5 n=1
@1.015942e-3 CycleCounter.ctr pulse t=1.015942e-3 n=2
@2.015942e-3 CycleCounter.ctr pulse t=2.015942e-3 n=3
```

The sine passes +0.1 V at 15.94 µs into each period, and that is where the events land: exactly
one period apart, on no grid. Events compose (`rise`, `fall`, `changed`, `cross`, `above`, `at`,
`every`), and the library adds `idt`, `slew`, `transition`, and Laplace and sampled filters. Nothing
is specific to electricity: a thermal or a mechanical port is declared the same way.

## Types instead of netlists

A wire has a type. `Electrical` is a node with a voltage and currents that sum to zero. `Bit<T>`
is a one-driver digital signal that carries any value with a bit layout: a `bool`, a `u12`, an
enum with fields. Integers have the width you write, and literals take SI suffixes (`4.7u`, `20m`,
`200M`).

Around the wires is a real language: structs, enums, traits, generics and pattern matching. Here
one input pin serves every logic family, because the family is a type parameter:

```rust
/// Something that turns a voltage into a logic level.
trait Receiver {
    /// The voltage at which it switches, on a supply of `vdd` volts.
    fn switches_at(self, vdd: f64) -> f64;
}

#[derive(PartialEq, Repr)]
enum Family { Cmos, Ttl }

impl Receiver for Family {
    fn switches_at(self, vdd: f64) -> f64 {
        match self {
            Family::Cmos => 0.5 * vdd,
            Family::Ttl => 1.4,
        }
    }
}

/// An input pin of any logic family: `d` follows `a` across the family's threshold.
module InputPin<R: Receiver>(a: Electrical, out d: Bit = false) {
    family: R;
    vdd: f64 = 3.3;
    signal rising: Tracked;
    signal falling: Tracked;
}
analog<R> for InputPin<R> {
    potential(rising) +> v(a) - family.switches_at(vdd);
    potential(falling) +> family.switches_at(vdd) - v(a);
}
```

On a ramp of one volt per microsecond, the two pins switch where their families say:

```console
@1.400000e-6 Bench high pin="ttl" v=1.400000e0
@1.650000e-6 Bench high pin="cmos" v=1.650000e0
```

Structure is generated the same way. `for` and `if` in a module body place hardware when the
design is built, and a const parameter sizes it:

```rust
use std::spice::passive::Resistor;

module Ladder<const N: usize>(a: Electrical, b: Electrical) where N >= 1 {
    r: f64 = 1k;
    signal tap: [Electrical; N - 1];
    for k in 0..N {
        let rk = Resistor(if k == 0 { a } else { tap[k - 1] },
                          if k == N - 1 { b } else { tap[k] }) { r: r };
    }
}
```

Mistakes are caught before anything runs, with a code, the place and a way out:

```console
E0187

  × `q` has no initial value and its type `T` does not implement `Default`: a carrier has a value from (0, 0) on (§3.3.4)
   ╭─[refused.msl:1:48]
 1 │ module Reg<T: Repr>(in clk: Bit, in d: Bit<T>, out q: Bit<T>) {}
   ·                                                ──────┬──────
   ·                                                      ╰── no initial value
 2 │ digital<T> for Reg<T> { on clk.rise() { q <- d; } }
   ╰────
  help: write `= value` after the type of `q`, or carry an `Option<T>`
```

## The SPICE models, as source you can read

`std::spice` is the device library of ngspice 47, written in MSL: about 127 000 lines of it.
Resistors to transmission lines, diodes, Gummel-Poon, VBIC and HICUM bipolars, JFETs and MESFETs,
MOS levels 1, 2, 3, 6 and 9, the power MOSFET, BSIM1 to BSIM4, the BSIM-SOI family, HiSIM2 and HiSIM_HV. The
models are ordinary modules. Nothing in them is built into the simulator, and you can open one
and read it.

A netlist translates line by line. A `.model` card becomes an `alias`, and a misspelled node is an
error, not a new floating net:

```rust
use std::spice::diode::Diode;
use std::spice::passive::{Capacitor, Inductor, Resistor};
use std::spice::source::{VoltageSource, pulse};
use std::spice::switch::VoltageControlledSwitch;

/// `.model SMOD SW(vt=2.5 vh=0.5 ron=50m roff=1meg)`
alias Smod = VoltageControlledSwitch { vt: 2.5, vh: 0.5, ron: 50m, roff: 1M };

/// `.model DMOD D(is=1e-6 n=1.05 rs=20m cjo=300p tt=20n bv=40)`
alias Dmod = Diode { is: 1e-6, n: 1.05, rs: 20m, cjo: 300p, tt: 20n, bv: 40.0 };

/// A buck stage: 12 V in, a switch at 100 kHz and 40 % duty, 22 µH, 47 µF and a 2 Ω load.
module Buck() {
    signal vin: Electrical;
    signal sw: Electrical;
    signal load: Electrical;
    signal gate: Electrical;
    let v1 = VoltageSource(vin, gnd) { dc: 12.0 };
    let v2 = VoltageSource(gate, gnd) {
        waveform: pulse { v1: 0.0, v2: 5.0, tr: 20n, tf: 20n, pw: 3.98u, per: 10u },
    };
    let s1 = Smod(vin, sw, gate, gnd);
    let d1 = Dmod(gnd, sw);
    let l1 = Inductor(sw, load) { l: 22u };
    let c1 = Capacitor(load, gnd) { c: 47u };
    let r1 = Resistor(load, gnd) { r: 2.0 };
}
```

The models are being compared with ngspice, card by card, over thousands of small circuits. Here is
one of those comparisons, redone for this page: a BSIM4 transistor in Piperine, and the same card
in ngspice 47.

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/bsim4-ngspice-dark.svg">
  <img src="assets/bsim4-ngspice-light.svg" alt="Drain current against drain voltage for five gate voltages: the lines are Piperine, the circles are ngspice, and they coincide" width="880">
</picture>
</p>

The 65 ngspice points and the Piperine curve differ by at most 0.5 nA on currents up to 1.8 mA,
which is the last digit Piperine prints. The small-signal values of a model (`gm`, a capacitance)
are the derivatives of its own currents and charges, taken by the compiler, not written by hand.

## Every analysis from one description

The file describes the circuit. The analysis is a choice of the run: `op`, `dc`, `ac`, `noise`,
`transient`, `tf` (transfer function), `pz` (poles and zeros), `sens` (sensitivity), `pss`
(periodic steady state) and `sp` (scattering parameters). This is a common-emitter stage around a
2N2222 card, and four questions asked of it:

<details>
<summary>The circuit: <code>amplifier.msl</code></summary>

```rust
use std::spice::bipolar::Bjt;
use std::spice::passive::{Capacitor, Resistor};
use std::spice::source::VoltageSource;

alias Q2n2222 = Bjt { is: 14.34f, bf: 255.9, vaf: 74.03, ikf: 0.2847, ise: 14.34f, ne: 1.307, br: 6.092,
                      rb: 10.0, rc: 1.0, cjc: 7.306p, cje: 22.01p, tf: 411.1p, tr: 46.91n };

module Amplifier() {
    signal vcc: Electrical;
    signal input: Electrical;
    signal base: Electrical;
    signal collector: Electrical;
    signal emitter: Electrical;
    let supply = VoltageSource(vcc, gnd) { dc: 12.0 };
    let vin = VoltageSource(input, gnd) { dc: 0.0, acmag: 1.0 };
    let cin = Capacitor(input, base) { c: 10u };
    let r1 = Resistor(vcc, base) { r: 47k };
    let r2 = Resistor(base, gnd) { r: 10k };
    let rc = Resistor(vcc, collector) { r: 4.7k };
    let re = Resistor(emitter, gnd) { r: 1k };
    let ce = Capacitor(emitter, gnd) { c: 100u };
    let q1 = Q2n2222(collector, base, emitter, gnd);
}
```

</details>

```console
$ piperine run amplifier.msl --analysis op --print collector --print base --print emitter
signal               value
Amplifier.collector  5.549965e0
Amplifier.base       2.033980e0
Amplifier.emitter    1.380993e0

$ piperine run amplifier.msl --analysis pz --input vin --output collector
kind  real         imag
pole  -2.748892e9  0.000000e0
pole  -3.637554e7  0.000000e0
pole  -5.293590e2  0.000000e0
pole  -1.201316e1  0.000000e0
zero  -9.998987e0  0.000000e0
zero  -0.000000e0  0.000000e0
zero  1.282436e10  0.000000e0
```

`--analysis ac` gives a gain of 228 at 10 kHz, and `--analysis noise` the output noise density,
130 nV/√Hz there. The same deck in ngspice 47 gives a collector at 5.549998 V, a gain within
0.002 dB and 0.01° of Piperine's at all 71 frequencies from 10 Hz to 100 MHz, and an output
noise within 0.02 %.

A transient or a periodic steady state can end with a Fourier table and its distortion figures
(`--fourier 250e3`), and any table goes to CSV, to a plot (`--plot out.svg`, `.png`, or `-` for a
plot in the terminal) or to an ngspice raw file (`--raw out.raw`) for the wave viewers you
already use.

## The bench judges the design

A bench is a module with no ports. It places the design, drives it and watches it, in the same
language. `emit` writes a typed record, `require` is a check that passes or fails, and `target`
reports a margin: how much room is left before a requirement breaks. This bench measures an
amplifier stage with three reactions, as you would with a probe:

```rust
digital for Stage {
    on at(200n) { rest <- v(drain); stepped <- true; }
    on at(250n) { early <- v(drain); }
    on at(900n) {
        let moved = rest - v(drain);
        let current = (3.3 - rest) / rd;
        target("gain", moved / 1m / goal - 1.0);
        target("speed", 1.0 - (early - v(drain)) / moved / 0.05);
        target("bias", rest / 1.2 - 1.0);
        target("power", 1.0 - current / 200u);
    }
}
```

```console
$ piperine test look
PASS look (4 checks)
  target Stage.gain margin=-5.995020e-1
  target Stage.speed margin=9.999613e-1
  target Stage.bias margin=1.083323e0
  target Stage.power margin=1.999875e-1
1 runs, 1 passed, 0 failed
```

The first guess has a gain of 4 where 10 was asked: a margin of −0.60. The standard library also
has monitors you place like any instance (`Never`, `Setup`, `Hold`); the buck converter runs one
on every tick of its 200 MHz clock to prove its two switches never conduct together.

## Sweep, differentiate, optimize

Params change between runs without recompiling, so one compiled design answers many questions.
A sweep of two params is a map of where the design can exist at all:

```sh
piperine run look --reltol 1e-6 --sweeps vg=0.6:1.1:0.02 --sweeps rd=2e3:30e3:1e3
```

A run can also return its slopes. `--gradients` adds, to every signal and every record, its
derivative along the params you name:

```console
$ piperine run look --reltol 1e-6 --gradients vg --gradients rd --print rest --from 950e-9 --print-step 100e-9
time         Stage.rest  d(Stage.rest)/d(Stage.vg)  d(Stage.rest)/d(Stage.rd)
1.000000e-6  2.499988e0  -3.999980e0                -1.600017e-4
```

One millivolt more at the gate moves the drain four millivolts down. That is the gain of the
stage, read from a run in which the gate never moved.

And a search does the sizing. The margins are already in the bench, so the run needs one more
key in the manifest, to say which margin is the objective and which are limits:

```toml
optimize = { vary = ["vg", "rd"], objectives = ["gain"], constraints = ["speed", "bias", "power"] }
```

```console
$ piperine run size
best: Stage.vg = 0.8546891154032377, Stage.rd = 16692.422784574566 | gain = 1.857736e-1, speed = 1.051423e-5, bias = 2.170935e-7, power = 3.709722e-1
stopped: converged after 498 candidates
```

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/sizing-search-dark.svg">
  <img src="assets/sizing-search-light.svg" alt="A map of gate bias against drain resistor, coloured by gain where every limit holds, with the candidates of the search gathering at the corner of largest gain" width="880">
</picture>
</p>

The map is 754 transients and the search 498 more. Each batch took about 13 seconds on a laptop
that was busy with other builds. The search ends in the corner where two limits meet: gain 11.9,
with the speed and bias margins at zero.

## Build it five hundred times

A design with no margin does not survive real parts. Say in the run what is not exact, and a
Monte Carlo run builds the stage 500 times:

```toml
params = { vg = 0.8547, rd = 16.69e3 }
mc = { draws = 500, seed = 1, constraints = ["gain", "speed", "bias", "power"] }
vary = [
    { param = "rd", dist = "normal", rel = 0.01 },
    { param = "cl.c", dist = "normal", rel = 0.05 },
    { param = "m1.k", dist = "normal", rel = 0.05 },
    { param = "m1.vt", dist = "normal", sigma = 10e-3 },
]
```

```console
$ piperine test spread
PASS spread (500 draws)
yield: 25.4 % (127 of 500 draws)
```

One unit in four works: the design sits on two edges, and a random part pushes it over each half
of the time. So ask the search for what you want. Give the run both `mc` and
`optimize = { vary = ["vg", "rd"], objective = "yield" }`, and it moves the design to where the
most units pass.

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/yield-dark.svg">
  <img src="assets/yield-light.svg" alt="Two histograms of the worst margin of 500 units: sized for gain, 25.4 percent pass; sized for yield, 79.2 percent pass" width="880">
</picture>
</p>

The same 500 draws on the centered design give a yield of 79.2 %, for a gain of 10.8 in place of
11.9. A seed makes every draw repeatable.

## Run the real firmware against the board

Many boards have a part that is not a circuit: a microcontroller. Piperine does not ask you to
rewrite its program as a model. It runs the firmware itself, the Rust source you will flash,
compiled for your computer and advanced in lockstep with the circuit. The firmware is written
against [`embedded-hal`](https://github.com/rust-embedded/embedded-hal), so to it the simulator is
one more chip, and drivers from the Rust community work unchanged.

This is the control loop of a bench supply, from its firmware crate. It waits for the PWM
interrupt at the centre of a period, converts, and sets the next duty. Every 10 ms it reads a
temperature sensor with the community's `sht4x` driver and reports on a serial port:

```rust
loop {
    // The next centre of a period, flagged by the timer's interrupt.
    CENTRE.store(false, Ordering::Release);
    while !CENTRE.load(Ordering::Acquire) {
        delay.delay_ns(100);
    }
    let code = sense.read().expect("a conversion");
    let duty = control.step(code);
    chip.spend_us(3);
    let _ = pwm.leg(0).set_duty_cycle(duty);
    if chip.uptime_us() >= report_at {
        match sensor.measure(Precision::High, &mut delay) {
            Ok(reading) => {
                let millidegrees = reading.temperature_milli_celsius();
                let _ = writeln!(port, "vout={code} t={millidegrees}");
                if millidegrees > 85_000 {
                    pwm.disable_outputs();
                }
            }
            Err(_) => {
                let _ = writeln!(port, "vout={code} t=?");
            }
        }
        report_at = chip.uptime_us() + REPORT_EVERY_US;
    }
}
```

The board is MSL. The firmware is a module (`extern "cosim"`), the chip is a package with named
pins, and the rest is soldered to them:

<details>
<summary>The board: <code>benches/board.msl</code>, abridged</summary>

```rust
#[link("../../../../target/debug/libbench_supply_sim.so")]
extern "cosim" module BenchSupply(io: McuIo) {}

module Board() {
    signal chip: Esp32Wroom32EPins;
    signal v3: Electrical;
    signal vin: Electrical;
    signal vout: Electrical;
    let rail = Supply(v3, gnd) { volts: 3.3 };
    let input = Supply(vin, gnd) { volts: 12.0 };
    let mcu = Esp32Wroom32E(chip, v3, gnd) { firmware: BenchSupply };
    // GPIO18 commands the upper switch, GPIO19 the lower one, GPIO23 enables the driver.
    let stage = SynchronousBuck(vin, vout, chip.gpio18, chip.gpio19, chip.gpio23, gnd) { l: 22u, c: 47u };
    let load = Load(vout, gnd) { r: 5.0 };
    // GPIO34 reads the output through a divider.
    let upper = Resistor(vout, chip.gpio34) { r: 22k };
    let lower = Resistor(chip.gpio34, gnd) { r: 10k };
    // The bus: two pull-ups, the sensor and a monitor.
    let pull_sda = Resistor(v3, chip.gpio21) { r: 4.7k };
    let pull_scl = Resistor(v3, chip.gpio22) { r: 4.7k };
    let heatsink = Sht4xModel(chip.gpio21, chip.gpio22, v3, gnd) { celsius: 41.5, humidity: 38.0 };
    let analyzer = I2cMonitor(chip.gpio21, chip.gpio22, v3, gnd);
}
```

</details>

```sh
cargo build -p bench-supply-sim     # the firmware, as a library the simulator loads
piperine run board                  # the board, with the firmware running in it
```

<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/firmware-supply-dark.svg">
  <img src="assets/firmware-supply-light.svg" alt="The output of the bench supply over 30 ms: it rises to 6.4 V, rings when a load is switched in while the firmware waits for its sensor, and rings again when the load is removed; below, the I2C transactions and the line the firmware sent on its UART" width="880">
</picture>
</p>

The firmware brings the output to 6.4 V in under 4 ms and holds it. Every 10 ms it asks the sensor
for a reading and prints a line; the terminal on the board received `vout=2481 t=41498`: the
converter's code one count under its target, and the heatsink at 41.498 °C.

The run also shows what the source does not say out loud. The sensor driver waits 9 ms for its
measurement, and while it waits, the loop does not run. For this figure a second load was added to
the board, switched in at 12 ms. It finds nobody regulating: the output dips to 5.68 V, the stage
settles by itself, and the output rests about 25 mV low until the read ends. You would find that
on the bench, with a scope and a load box. Here it is one run.

## The command line, Rust and Python

`piperine` is a thin shell over one library, and your own programs reach the same library: as the
Rust crate `piperine`, or as a Python package (`piperine py init` sets a project up). Both are
built from a checkout of this repository: the release archive holds the command alone, with no
wheel, and `py init` looks for the checkout above the project (or takes `--source`). A host opens
a session, sets params, drives ports, forces nodes, runs a transient in pieces, is handed the rows of
a run as they are made, and reads every table and record.

```python
import piperine

for ohms in (1e3, 2.2e3, 4.7e3):
    with piperine.Session("rc", "step", params={"r1.r": ohms}) as session:
        session.run()
        trip = next(record for record in session.records if record.stream == "trip")
        print(f"{ohms:5.0f} ohm: vout crosses 0.5 V at {trip.time * 1e9:7.1f} ns")
```

```console
 1000 ohm: vout crosses 0.5 V at   693.1 ns
 2200 ohm: vout crosses 0.5 V at  1524.9 ns
 4700 ohm: vout crosses 0.5 V at  3257.8 ns
```

The command covers the rest of a working day:

```sh
piperine check                      # parse, resolve, type-check and elaborate; simulate nothing
piperine run step --param r1.r=2200 --plot step.svg --csv step.csv
piperine run step --csv -           # the rows on standard output as they are made; Ctrl-C stops and keeps them
piperine run step --fast            # a quick, coarse look: what is shorter than a fast step is not there
piperine test                       # every run of the manifest, judged by its checks
piperine info step                  # the params, ports and record streams of a design
piperine fmt                        # format the sources, keeping every comment
piperine add --path ../parts        # packages: path and git dependencies, with a lockfile
piperine repl step                  # a shell on one compiled design
```

```console
$ piperine repl step
piperine> set r1.r=2200
piperine> run
run step: transient, top Step
@1.524897e-6 Step.mon trip v=5.000000e-1
...
piperine> print vout
vout = 8.969738e-1
```

## How it works

```
MSL source ─► parse, resolve, type-check ─► elaborate ─► IR ─► Rust ─► rustc ─► a native device library
                                                                                     │
                 host (CLI, Rust, Python) ◄── owner solver ─┬─ analog: MNA, Newton, TR-BDF2
                                                            └─ digital: events, in order
```

- **Compiled.** A design becomes Rust, then machine code, cached by the hash of its source. An
  unchanged design starts at once, and a changed param needs no rebuild.
- **Checked before it runs.** Names, types, natures, port directions and param conditions are
  checked when the design is built. A form that is not implemented yet is refused by name, never
  approximated in silence.
- **Deterministic.** Commits apply at the end of an instant and crossings are located, not
  sampled, so a run does not depend on scheduling order or on the luck of a step size.
- **Held to ngspice.** The analyses and the device models are compared with ngspice 47 on twin
  circuits, under tolerances written in one place.

## Status and limits

Piperine is a work in progress. The language, the command line and the library still change, and
it is not ready for work you depend on. What you would meet on the first day:

- The first run of a design compiles it. That is about ten seconds for a small circuit and
  several minutes for one that uses BSIM4; later runs of the same design start at once.
- The newest features on this page (the full SPICE library, sweeps, Monte Carlo, optimization,
  gradients, raw files, the REPL, packages and the firmware toolkit) may not be in the latest
  release yet. `piperine new`, `run`, `test` and the nine analyses from `op` to `pss` are.
- The firmware toolkit simulates the order of what a firmware does and the timing of its buses.
  It does not simulate how long your code takes to execute, and its memory figures are estimates.
  The bench supply above ran on a simulated ESP32-WROOM-32E; its build for the real chip has not
  been run on one yet.
- Reusing Verilog-A models compiled to OSDI (`extern "osdi"`) and foreign C functions are in the
  specification and refused today. There is no language server yet.

[`GAPS.md`](GAPS.md) is the complete list of what is refused or wrong today.

## Learn more

- **[The MSL Book](docs/book/)**: the user manual, from the first module to the solver. Every
  listing in it is held by a test.
- **[The specification](docs/spec/index.md)**: the definition of MSL, with its grammar and three
  galleries of worked models.
- **[The device ABI](docs/abi/index.md)**: the contract between a compiled device and the solver,
  for people who write devices by hand.
- **[`examples/buck`](examples/buck)**: the converter of the first figure, with the
  [specification](examples/buck/SPEC.md) it was built from.
- **[`assets/figures`](assets/figures)**: the sources, the data and the script behind every
  figure on this page.

## Building

```sh
cargo build --release -p piperine-cli   # the `piperine` command
cargo test --workspace                  # the test suite; needs ngspice on PATH
```

[`ARCHITECTURE.md`](ARCHITECTURE.md) is the map of the crates.

## License

MIT. See [LICENSE](LICENSE).
