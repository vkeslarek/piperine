# MCU toolkit (`mcu-toolkit`) Specification

**Approved**: yes, by the user on 2026-12-23: "Aceito todas as recomendações do doc." Every decision below is
the user's; none is open. There is **no `tasks.md` yet**, by the user's word: "Engatilha a quebra de spec e design
mas deixa tasks de fora pois não sei em que ponto vou colocar isso". The feature is cut into parts that can be
scheduled apart ("Parts" below).

The design is `design.md` beside this file. The feature is ROADMAP item 17: it grows `piperine-mcu` and `std::mcu`
out of the `mcu-cosim` proof of concept. The user's request (2026-12-23): "Cara amei o negocio do embedded-hal! Tu
consegue lançar um Fable para refinar o mcu toolkit com 100% de integração do embedded hal? Eu quero um artefato
mostrando o que tem, como fazer, como vai ficar ok?", and, on the ADC, "Oxe, o hal tem adc". The refinement, the
same day: "criarmos um crate que é o generic mcu, com pinagem adaptável a qualquer formato, API embedded hal mais
atual + package adicional estilo STM ou ESP ou outro popular para config de DAC, timers, captura, watchdog […]
Seria o piperine-embedded […] sem mudar nenhum código do generic, eu consigo só implementar o suporte ao ESP32 e
testar", and on limits "algo simplificado e estimado... só para ter uma ideia antes do teste" (`design.md` §0).

It assumes `spec-closure` and `spice-models` are on `main` (so GAPS L110, an array of resolved carriers, runs), and
that a host drives a run as the approved Host API rules (`run_until`, `Wait`, `read`, `drive`; pull controls, push
observes).

## Problem Statement

`piperine-mcu` proves that a firmware written in Rust runs in lockstep with a transient, but it covers four of the
traits of `embedded-hal` 1.0 (three digital traits, `DelayNs`, `SetDutyCycle`) and none of the buses, so no driver
crate from crates.io that talks I2C, SPI or a serial line can run. Its ADC is an ideal sampler behind two traits of
its own, its PWM restarts its wave at every duty write, it has no interrupts, no timers and no async, and a firmware
is tied to the simulator's `Mcu` type unless its author writes the generic layer by hand. The user wants the point
of `embedded-hal` in full: the same firmware crate and the same driver crates, unchanged, on the simulated board and
on the real chip, with every pin a real net of the circuit.

## Goals

- [ ] Every trait of `embedded-hal` 1.0, `embedded-hal-async`, `embedded-hal-nb`, `embedded-io`, `embedded-io-async`
      and `embedded-can` (the list of `design.md` §2, read from the published crates at the versions recorded there) has an
      implementation in `piperine-mcu` whose behaviour on the pins follows the trait's written contract; a guard
      holds the list against the crates' versions.
- [ ] At least five unmodified driver crates from crates.io, of different kinds (`design.md` §2.6), run in a test of
      the repository against a bus target placed in the circuit, with the bytes they read coming from that target.
- [ ] A firmware depends on one `no_std` crate, `piperine-embedded`: the current `embedded-hal` family re-exported,
      and its own traits and configuration types for what that family leaves out (ADC forms, DAC, timers, capture,
      encoder, watchdog, calendar, random, interrupts, and a power PWM with dead time, aligned update, break input
      and ADC trigger).
- [ ] One firmware crate, unchanged, is built for the simulator and for a real chip; supporting a chip is writing a
      support crate that implements the traits (`piperine-embedded-esp32` here), proved by one conformance suite
      that runs on both.
- [ ] A chip and its package are data: a pinout of any shape, checked at compile time where a constant can, with a
      generic default and a real ESP32 module.
- [ ] After a run the host can print an estimate of flash and RAM against the chip's limits, said to be an estimate.
- [ ] The ADC is a peripheral of the first rank: an acquisition through a sampling capacitor, a reference, a
      resolution, a conversion time, a trigger from the PWM timer, read through the traits of `piperine-embedded`.
- [ ] A pin is a net: push-pull, open drain, pulls, thresholds from the supply, an output resistance and a slew;
      an I2C bus whose pull-up is too large fails in the simulation as it does on a bench, and a contention shows.
- [ ] A bus that is idle costs no simulation step: no peripheral polls.
- [ ] Every `mcu-cosim` **PARA REVISÃO** mark is reviewed by the user and removed or amended; the Spec, ABI and Book
      artifacts are republished.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| The `embedded-hal` 0.2 traits | D1, settled: `piperine-embedded`'s own traits cover what 1.0 dropped; 0.2-only drivers run through `embedded-hal-compat` (LEG-01) |
| An Arduino/Wiring layer; support crates for STM32 and RP2040 | Designed for (`design.md` §0.8): they enter over `piperine-embedded` with no change here; not built in this feature |
| Exact flash, RAM, stack or cycle accounting | The user, 2026-12-23: the limits are an estimate; the exact path is reading the real build's ELF, optional |
| Low-power modes | A sleeping firmware is already a blocked wait; the supply current per mode waits for a design that needs it |
| ISA emulators (simavr, QEMU, Renode as `cosim` devices running the real binary), cycle or instruction timing | Layer 3 of the roadmap row; proposed to stay with `arduino-simulator` and `esp32-simulator`, which build on this kit (D7). Until the user rules on D7 it is out. |
| A catalogue of sensor models | The kit ships the protocol targets and the few chips its own tests need (D6); a model of a given part is a design's own module. |
| A twin of a vendor HAL's API (`esp-hal`, `embassy-stm32` names and types in the simulator) | The portable layer is the traits. A firmware's bring-up file names its chip's HAL on the chip and `Mcu` in the simulator; `esp32-simulator` may add a twin later. |
| USB, Ethernet, radio (Wi-Fi, BLE), SD/SDIO, I2S, displays as pictures | No `embedded-hal` crate of the list defines them. A display driver runs and its bus traffic is recorded; no image is drawn. |
| `embedded_io::Seek` and its async form | A trait for storage with a position; a serial line has none. It is the one trait of the six crates the kit does not implement, and the coverage guard lists it with this reason. |
| DMA as a programming model, clock trees, low-power modes | Chip-specific; no trait of the list names them. A peripheral's timing comes from its own configuration (a baud rate, a bus frequency). |
| Analyses other than the transient | `mcu-cosim` D3 stands: in `op`, `dc`, `ac`, `noise` the pins hold their initial values. |
| Building the firmware from Piperine (`cargo` run by the CLI) | `mcu-cosim` out-of-scope row stands; the user builds the `cdylib`. `device-plugins` owns packaging. |
| `HORIZON` run-ahead, snapshot and restore in the ABI | Not needed: native firmware never rolls back (D3); they stay `device-plugins` performance items. |
| A change of any numeric tolerance, of the solvers' algorithms | Not needed; CLAUDE.md "never retune a tolerance". |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| What "100 % embedded-hal" lists | the six crates of `design.md` §2 at the versions recorded there, plus `embedded-hal-bus` as a consumer (its types run over ours) | read from crates.io and the published crate sources on 2026-12-23, not from memory; a guard test pins the versions | y - read from the sources |
| Where the ADC is | `embedded-hal` 1.0 has no ADC trait; 0.2 had `adc::{Channel, OneShot}`; every chip HAL has its own type. `piperine-embedded` gives the portable traits (one-shot, sequence, triggered, stream); the 0.2 traits are not implemented | `design.md` §2.5 quotes the sources; D1 is settled | y - the user's ruling |
| Two generations of `embedded-io` | the UART handles implement `embedded-io` 0.6 and 0.7 (and the async crate of each) | the two are semver-incompatible and current drivers are split between them (`pmsx003` 1.0.0 on `^0.6.1`, `atat` 0.25.0 on `^0.7.1`) | y - read from crates.io |
| The critical section | the kit exports the two symbols of `critical-section` 1.x by hand (`_critical_section_1_0_acquire`, `_critical_section_1_0_release`) and calls no `set_impl!` | CLAUDE.md rule 7; an ABI export is the allowed kind of free function (rule 3); the crate's own `std` implementation would not hold interrupt handlers back | y - technical |
| The PoC's API (`Mcu`, `Firmware`, `GenericMcu`, `McuIo`) | may change without a compatibility layer | the user, 2026-12-21: "o std::mcu vai ser bem alterado até o final"; no user design outside the user's own PoC depends on it | y - the user |
| Pin counts | one core shape of 64 pads, 16 ADC channels, 4 DAC channels; a chip description says how many exist, and taking one that does not is a firmware panic naming it | `mcu-cosim` D1 (the user): a descriptor's ports are fixed. One shape means one firmware library runs on any chip description large enough | y - follows D1 of `mcu-cosim` |
| An ADC channel and its pin | an ADC channel samples a pad the chip description names; there is no separate ADC node | as on a chip: the pin is shared, and the pad's digital input is switched off while it is analog | y - technical |
| PWM duty update | a duty write takes effect at the next period boundary of the timer; the timer keeps its phase | as a timer with preload; today's restart of the wave at each write moves the phase at every pass of a control loop | y - technical |
| Pad thresholds | fractions of `v(vdd, vss)` (0.3 and 0.7 by default), not volts | as CMOS inputs; a 5 V and a 3.3 V chip need no retuned param | y - technical |
| ADC reference | selectable per chip description: an internal value in volts (default), the supply, or a pin | `mcu-cosim` D8 chose the internal value; the other two are what chips offer | y - extends D8 |
| Firmware time unit and arithmetic | unchanged: exact integer ticks of the session's resolution (`mcu-cosim` SYNC-16) | already proven | y - technical |
| Console | `Simulated::console()` keeps today's `Serial`: lines as records, no pins | a debug channel (as RTT or semihosting), beside the real UART on pads | y - technical |
| Embassy and the macro rule | the repository's own code and fixtures define no macro and call none of Embassy's; the Embassy glue is a crate outside `default-members` | CLAUDE.md rule 7 | n - D5 |
| The decisions | D1 to D12, see "Decisions" | each was put to the user with options and a recommendation | y - the user, 2026-12-23 |
| Limits | an estimate from the host build and the run, a warning by default | the user, 2026-12-23: "algo simplificado e estimado"; the factor per architecture is to be measured, no number is claimed | y - the user |
| The crate's name | `piperine-embedded` (D12); its availability on crates.io is not checked | the project's name is not sent to an outside service without the user's word; it is checked when the crate is published | y - D12 |
| MSL forms | every MSL text of the design is an excerpt of `msl-check/`, which `piperine check` accepts; the one form the language lacks is an array of resolved carriers (GAPS L110), needed by the digital pin form alone | `design.md` §10 lists each form with the compiler's answer | y - checked 2026-12-23 |
| Rust contracts | the signatures of `design.md` §2 are not compiled | no cargo or rustc build was allowed while planning; Part A's first tasks compile them | y - technical |
| The ESP32 support crate | built and run on the user's board by the user; the repository's gate holds the description half, the simulator and a type-check against a second chip type, not a cross-build | the gate has no chip toolchain and no board | y - technical |

**Open questions:** none. Every decision is ruled (below), and nothing else is left unclear.

### Decisions (the user's, 2026-12-23)

Every row was put to the user in the artifact with options and a recommendation; the user accepted all of them
("Aceito todas as recomendações do doc") and left the crate's name to the coordinator.

| # | Decision | Ruling | How it was ruled |
| - | -------- | ------ | ---------------- |
| D1 | The API for what `embedded-hal` 1.0 leaves out, and `embedded-hal` 0.2 | `piperine-embedded`'s own traits and configuration types. The 0.2 traits are not implemented; 0.2-only drivers run through `embedded-hal-compat` (LEG-01) | the user's refinement: "API embedded hal mais atual + package adicional […] para config de DAC, timers, captura, watchdog" |
| D2 | Pins that are only digital | The chip also comes in a form whose pins are resolved digital nets, and a design places an electrical pad where it wants volts; the all-electrical form is the default spelling | accepted as recommended |
| D3 | Interrupts with native firmware | A handler runs at the end of the HAL call in progress or inside the wait the firmware is blocked in, at the instant of its cause; while an input edge is armed the firmware does not run ahead of the circuit; no rollback | accepted as recommended |
| D4 | What simulated time the firmware's code costs | A coarse cost per kind of call from the chip description, the real duration of bus transactions and conversions, and `Chip::spend_us` where the author wants; nothing finer | the user, on limits: "algo simplificado e estimado" |
| D5 | Async | An executor of the simulator backend (no macro), and an optional crate with Embassy's time driver | accepted as recommended |
| D6 | The other side of the wires | Protocol targets and monitors in MSL (`std::bus`), and a target written in Rust as a firmware on a small simulated chip | accepted as recommended |
| D7 | Scope | Native firmware and chips described as data now; a Wiring layer and cosim from a virtual machine later, designed for (`design.md` §12). The firmware out of process stays (A7) | the user: "no futuro vamos ter wiring e cosim direto da maquina virtual" |
| D8 | The default electrical model of the ADC | Sampling capacitor, acquisition and conversion time by default; noise, offset, gain and INL zero unless set | accepted as recommended |
| D9 | The style of the configuration API | Embassy's shape (one constructor with instance, pins, one `Config` in real units) with `esp-hal`'s fallible result; instances and pins as data | accepted as recommended |
| D10 | Where the support crates live | In this repository, outside `default-members`; their binaries are exempt from the macro rule for the chip HAL's entry attribute (`#[esp_hal::main]`), and nothing else is | accepted as recommended, with the rule-7 exception |
| D11 | The first real chip | The classic ESP32, module ESP32-WROOM-32E | accepted as recommended; the user named no other board |
| D12 | The name and its publication | `piperine-embedded` (support crates `piperine-embedded-esp32`, `-stm32`, `-rp2040`), kept in the repository until the API settles, then published | the user: "piperine-embedded ou piperine-embedded ? Tu decide!"; the coordinator chose the project's prefix |

---

## Parts

Each part has its own stories and criteria, can be scheduled on its own once its dependencies are in, and leaves
something usable if nothing after it ships.

| Part | Content | Requirement IDs | Depends on | Useful if only this ships |
| ---- | ------- | --------------- | ---------- | ------------------------- |
| A | The base crate `piperine-embedded` (`Chip`, capabilities, configuration types, `ChipDescription`), the simulator's kernel under `Simulated`, pins as nets, the pinout | EPI-01 to EPI-07, KER, PAD, HAL, PIN-01, PIN-03 to PIN-06 | `spec-closure` and `spice-models` on `main`; the digital pin form (PAD-07) also needs GAPS L110, which the compiler refuses today | A firmware generic over `Chip`, with GPIO and delays, runs on a simulated chip of any pinout whose pins are electrical nodes; today's firmwares run on the new kernel |
| B | The ADC forms, the DAC, the PWM and the power PWM, in the simulator and in `std::mcu` | ADC, PWM, PPW | A | The loop of a digital buck closes in simulation, sampled by the PWM timer, with the modulator the chip will have |
| C | I2C, SPI, UART; `std::bus` targets and monitors; the unmodified drivers | I2C, SPI, BUS, IO, TGT, DRV, LEG-01 | A | Driver crates from crates.io run against sensors placed in the circuit; a bus wired wrong fails as on a bench |
| D | Interrupts, the critical section, `nb`, async | INT, ASY, NB | A; the async bus forms need C | Firmware written in any of the three styles runs unchanged |
| E | The ESP32: its description and package module, `piperine-embedded-esp32`, the example firmware with its two binaries, the conformance suite | DUO, CNF, PIN-02, CHIP | A; each capability of the support crate needs the part that defines it (B, C) | The firmware simulated is the firmware flashed, and a support crate can prove itself on a board |
| F | Limits as an estimate | LIM | A; the calibration of a factor needs E's toolchain | A rough answer to "does it fit the chip" after any run |
| G | Timers, capture, encoder, watchdog, calendar, random; CAN; the firmware out of process | EPI-08, EPI-09, CAN, OOP | A; interrupt sources need D | The remaining peripherals; a firmware that hangs can be killed |
| H | Part III and Part VII of the spec, the Book chapter, the artifacts | DOC | the parts it documents | One text of record |

A sensible first cut for the user's own design (a digital buck on an ESP32) is A, B, then E.

---

## User Stories

### P1: One kernel, many peripherals ⭐ MVP

**Part**: A

**User Story**: As a firmware author, I want every peripheral of the simulated MCU to be the same kind of thing, so
that a blocking call, a polled call and an awaited call wait for the same hardware and a new peripheral is no
special case.

**Why P1**: Every other story is a peripheral or a way to wait for one.

**Acceptance Criteria**:

1. The system SHALL run every hardware function of the MCU (PWM timer, ADC, UART, SPI, I2C, CAN, timers, watchdog, edge detector, capture, quadrature decoder) as an implementation of the one trait `Peripheral` of `piperine-mcu`, and the core device SHALL name no peripheral.  <!-- KER-01 -->
2. WHEN the firmware blocks (a delay, a blocking bus call, an idle executor) THEN the system SHALL yield to the solver from one method of the firmware clock, with the earliest instant any peripheral or the firmware needs and the set of pads whose change it waits for.  <!-- KER-02 -->
3. WHEN a peripheral needs the level of a pad at an instant THEN the system SHALL give it the level of the microstep its wake fires in, as a digital read has today (`mcu-cosim` SYNC-07).  <!-- KER-03 -->
4. WHEN a peripheral's outputs for the coming window are known (a PWM wave, a UART frame, an SPI write) THEN the system SHALL commit them ahead at their exact ticks and SHALL wake for none of them.  <!-- KER-04 -->
5. WHILE no peripheral has a pending instant and no pad is armed, the system SHALL schedule no wake other than the firmware's own.  <!-- KER-05 -->
6. WHEN the firmware time advances by a HAL call, a poll of an `nb` call or a poll of the executor THEN the system SHALL advance it by at least one tick, so that no loop that calls the HAL, polls or awaits runs at one instant.  <!-- KER-06 -->
7. The system SHALL keep two runs of the same firmware, design and settings bit-identical in waveforms and records, with every peripheral in use.  <!-- KER-07 -->
8. IF a firmware takes a pad, a channel or a peripheral that the chip description does not have, or takes one twice, or gives two peripherals one pad THEN the system SHALL fail the run with the firmware's panic naming the pad or channel and the two users.  <!-- KER-08 -->
9. WHEN the chip description lists a cost for a kind of HAL call THEN the system SHALL advance the firmware time by that cost at each such call, and by the default call cost for a kind it does not list (D4).  <!-- KER-09 -->
10. WHEN the firmware calls `Chip::spend_us(n)` THEN the system SHALL advance the firmware time by `n` microseconds, and the same call built without the feature `simulator` SHALL do nothing (D4).  <!-- KER-10 -->

**Independent Test**: A fixture peripheral written in the test (a pulse counter) is registered beside the stock ones
and is driven by blocking, `nb` and async callers; the three read the same count at the same ticks.

---

### P1: A wait that nothing interrupts costs no time point (`design-quiet-waits.md`)

**Part**: A (the kernel)

**Acceptance Criteria**:

1. A peripheral SHALL give, with the pads whose crossings it must see, a latency: the least time from a crossing of those pads to the first instant at which it needs an input or changes what a driver can read; a peripheral that gives none has a latency of 0.  <!-- KER-15 -->
2. WHILE pads are watched THE system SHALL let the firmware run ahead of the last meeting with the solver by the least latency of their watchers, and by no more than `lookahead`; with a latency of 0 it SHALL meet the solver at every stop, as before.  <!-- KER-16 -->
3. WHEN a watched pad crosses behind the firmware time THEN the system SHALL run the peripherals with the instant of the crossing.  <!-- KER-17 -->
4. IF a peripheral run for such a crossing asks for an instant that is not after the firmware time, or writes an output before it, THEN the system SHALL fail the run naming the peripheral and the two ticks.  <!-- KER-18 -->
5. The system SHALL give the same records and pad levels, tick for tick, with the latencies as declared and with every latency forced to 0.  <!-- KER-19 -->

---

### P1: Pins that are nets ⭐ MVP

**Part**: A (the digital pin form after GAPS L110)

**User Story**: As a designer, I want each pin of the MCU to be an electrical net with a real driver, so that a
bus, a divider or a gate driver sees what a chip's pad would give it.

**Why P1**: The electrical side is what separates this from a mock.

**Acceptance Criteria**:

1. WHEN a pad is a push-pull output THEN the system SHALL drive its net to `vdd` or `vss` through `ron`, moving in `tr`, both relative to the chip's `vss` port.  <!-- PAD-01 -->
2. WHEN a pad is an open-drain output THEN the system SHALL drive its net to `vss` through `ron` at low and SHALL release it at high.  <!-- PAD-02 -->
3. WHEN a pad's pull is up or down THEN the system SHALL connect `rpull` from its net to `vdd` or to `vss`.  <!-- PAD-03 -->
4. WHEN a pad's net crosses `vih · v(vdd, vss)` rising or `vil · v(vdd, vss)` falling THEN the system SHALL change the level the core reads at the instant of the crossing.  <!-- PAD-04 -->
5. WHILE a pad is in analog mode, the system SHALL keep its digital input off: its level reads unknown and its crossings raise no event.  <!-- PAD-05 -->
6. WHEN two push-pull pads on one net drive opposite levels THEN the system SHALL give the net the voltage of the two `ron` as a divider and SHALL emit a `require` record naming each pad whose current passes `imax`.  <!-- PAD-06 -->
7. WHERE a design places the digital form of the chip (`McuLogic`, D2), the system SHALL give each pin as a net resolved by strength, on which two opposite strong drives read as unknown.  <!-- PAD-07 -->
8. IF a pad's net is at a level between the thresholds at a read and has never crossed one THEN the system SHALL return the pin error `Unknown`, whose `embedded_hal::digital::ErrorKind` is `Other`.  <!-- PAD-08 -->
9. The system SHALL give every pad and analog input a leakage `rleak` to `vss`, so that an unconnected pin is not a floating node (`mcu-cosim` A6).  <!-- PAD-09 -->

**Independent Test**: A two-pad design: open drain with a 4.7 kΩ pull-up and 100 pF reads high 1.204·R·C after
the release (the 70 % threshold of the analytic RC curve), within the transient's tolerance; two pads in contention raise the record.

---

### P1: `embedded-hal` 1.0, every trait ⭐ MVP

**Part**: A for HAL; B for PWM; C for I2C, SPI and BUS

**User Story**: As a firmware author, I want every trait of `embedded-hal` 1.0 on the simulated MCU, so that any
driver written against it runs.

**Why P1**: It is the request.

**Acceptance Criteria**:

1. The system SHALL implement `digital::{InputPin, OutputPin, StatefulOutputPin}`, `delay::DelayNs`, `pwm::SetDutyCycle`, `i2c::I2c<SevenBitAddress>`, `i2c::I2c<TenBitAddress>`, `spi::SpiBus<u8>`, `spi::SpiBus<u16>` and `spi::SpiDevice` on handles of `piperine-mcu`, and a test generic over each trait SHALL compile against each handle.  <!-- HAL-01 -->
2. WHEN an I2C transaction runs THEN the system SHALL put on the pads a start, the address with its direction bit, each byte with its acknowledge bit, a repeated start where the direction of consecutive operations changes, a not-acknowledge after the last byte read and a stop, at the configured bus frequency.  <!-- I2C-01 -->
3. WHEN the address is a `TenBitAddress` THEN the system SHALL send the two address bytes of the 10-bit form (`11110xx` then the low byte).  <!-- I2C-02 -->
4. IF no target pulls SDA low at the acknowledge of the address or of a data byte THEN the system SHALL end the transaction with a stop and return an error whose kind is `NoAcknowledge(Address)` or `NoAcknowledge(Data)`.  <!-- I2C-03 -->
5. IF the controller releases SDA and reads it low while SCL is high THEN the system SHALL release the bus and return an error whose kind is `ArbitrationLoss`.  <!-- I2C-04 -->
6. WHEN the controller releases SCL THEN the system SHALL wait for SCL to read high before it counts the high time (clock stretching), by an armed edge and not by polling.  <!-- I2C-05 -->
7. IF SCL does not read high within the configured timeout after its release THEN the system SHALL return an error whose kind is `Bus`.  <!-- I2C-06 -->
8. WHEN an SPI bus transfers a word THEN the system SHALL clock it on SCK with the polarity and phase of the configured `Mode`, at the configured frequency, most significant bit first unless configured otherwise, and SHALL sample MISO at the sampling edge of that mode.  <!-- SPI-01 -->
9. WHEN `SpiBus::write` runs THEN the system SHALL sample no MISO level and wake for none.  <!-- SPI-02 -->
10. WHEN a `SpiDevice` transaction runs THEN the system SHALL assert its chip select, run the operations in order (with each `Operation::DelayNs` as a delay), flush the bus, and deassert the chip select, also when an operation fails.  <!-- SPI-03 -->
11. WHEN `embedded_hal_bus::spi::{ExclusiveDevice, RefCellDevice}` and `embedded_hal_bus::i2c::RefCellDevice` wrap the kit's bus, pins and delay THEN the system SHALL run their transactions with the same pad activity as the kit's own device handles.  <!-- BUS-01 -->
12. WHEN a duty is written to a PWM channel THEN the system SHALL apply it at the next period boundary of its timer and SHALL keep the timer's phase.  <!-- PWM-01 -->
13. WHERE a PWM timer has a complementary output, the system SHALL drive it as the inverse of the main output with the configured dead time on each edge.  <!-- PWM-02 -->
14. IF a configuration cannot be produced (a bus period or a PWM period under two ticks of the resolution, a word size the bus does not have) THEN the system SHALL fail the call or the run naming the peripheral, the value and the resolution.  <!-- HAL-02 -->

**Independent Test**: Generic functions over each trait run against the handles and against an MSL I2C target and an
MSL SPI target; the bytes read are the targets' and the pad waveforms meet the bit times.

---

### P1: The ADC as a peripheral ⭐ MVP

**Part**: B

**User Story**: As a control-loop author, I want an ADC with an acquisition, a reference and a trigger, read
through a trait that also exists on my chip, so that the loop I simulate is the loop I flash.

**Why P1**: The user's first use is a supply whose loop reads an ADC; and "o hal tem adc".

**Acceptance Criteria**:

1. WHEN a conversion starts THEN the system SHALL connect the sampling capacitor `csample` to the channel's pad through `rsample` for the acquisition time, then convert the capacitor's voltage and deliver the code one conversion time later (D8).  <!-- ADC-01 -->
2. The system SHALL compute the code as `round(clamp(v / vref, 0, 1) · (2^bits − 1))` of the held voltage after the configured offset, gain error and INL, over the reference the chip description selects (an internal value, the supply, or a pin).  <!-- ADC-02 -->
3. WHERE the chip description sets a noise, the system SHALL add to each conversion a draw of the design's seeded random source, the same at every run with the same seed.  <!-- ADC-03 -->
4. WHEN a conversion is triggered by an event of a PWM timer (period start, centre, or a compare value) THEN the system SHALL start it at the tick of that event, with no firmware call between.  <!-- ADC-04 -->
5. The system SHALL give the ADC through `piperine_embedded::adc::OneShot` (blocking and its `asynch` form), `adc::Sequence`, `adc::Triggered` and `adc::Stream`, all over the same converter and its one queue.  <!-- ADC-05 -->
6. WHEN the firmware sets a sample time on a channel THEN the system SHALL use it as that channel's acquisition time.  <!-- ADC-06 -->
7. IF a conversion is asked on a channel while one runs on the same converter THEN the system SHALL queue it behind the running one, in the order asked.  <!-- ADC-07 -->
8. The system SHALL give the DAC through `piperine_embedded::dac::Output`, with its output resistance and settling as today.  <!-- ADC-08 -->

**Independent Test**: A divider of 100 kΩ over 100 kΩ on a channel with 10 pF and a 1 µs acquisition reads low by
the analytic settling error; with a 100 nF capacitor on the pin it reads the divider's value. A buck whose loop
samples at the centre of the on-time holds its set point with a ripple-free reading.

---

### P1: Serial lines and targets on the wires ⭐ MVP

**Part**: C

**User Story**: As a designer, I want sensors and other bus parts on the other side of the wires, and a UART I can
talk to from the host, so that a driver has something real to read.

**Why P1**: A controller with no target proves nothing.

**Acceptance Criteria**:

1. The system SHALL implement `embedded_io::{Read, BufRead, Write, ReadReady, WriteReady}` of versions 0.6 and 0.7 and `embedded_hal_nb::serial::{Read, Write}` on the UART handles, over TX and RX pads at the configured baud rate, data bits, parity and stop bits.  <!-- IO-01 -->
2. WHEN a start bit arrives on RX THEN the system SHALL sample each bit at its centre and SHALL push the byte to a receive buffer of the configured depth.  <!-- IO-02 -->
3. IF a received frame has a wrong stop bit or parity, or arrives with the buffer full THEN the system SHALL report the next read with the error kind of that fault (`FrameFormat`, `Parity`, `Overrun` in `embedded-hal-nb`; `Other` with the fault named in `embedded-io`).  <!-- IO-03 -->
4. WHILE the RX line is idle, the system SHALL wait on one armed edge of the RX pad and schedule no wake.  <!-- IO-04 -->
5. The system SHALL provide in `std::bus` an I2C target, an SPI target and a UART end as MSL modules over the same nets, each giving the bytes it receives to the module that places it and taking the bytes to send from it (D6).  <!-- TGT-01 -->
6. WHEN an I2C target's address is on the bus THEN the system SHALL acknowledge by pulling SDA low through its `ron` and SHALL stretch SCL for its configured time.  <!-- TGT-02 -->
7. The system SHALL provide in `std::bus` a monitor for each of the three buses that emits one record per transaction or byte (the address, the direction, the bytes, the acknowledges, the instant), which the host reads as records.  <!-- TGT-03 -->
8. WHEN the host drives a byte into the UART end THEN the system SHALL put its frame on the line at the configured baud rate.  <!-- TGT-04 -->
9. The system SHALL provide target-mode peripherals in `piperine-mcu` (I2C target, SPI target), so that a part written in Rust is a firmware on its own `Mcu` wired to the same nets (D6).  <!-- TGT-05 -->
10. The system SHALL run, in tests of the repository, the unmodified driver crates of `design.md` §2.6 against targets in the circuit, each test asserting a value the driver decoded from the target's registers.  <!-- DRV-01 -->

**Independent Test**: An unmodified I2C temperature driver reads the MSL target's register at 400 kHz; with a pull-up
of 100 kΩ the read is still right and SCL runs far under the rate asked for, and with a `timeout_us` under the rise
time it is the driver's timeout error.

---

### P2: Interrupts, `nb` and async

**Part**: D

**User Story**: As a firmware author, I want interrupt handlers, polled calls and `async` tasks, so that firmware
written in any of the three styles of the ecosystem runs.

**Why P2**: The blocking traits already run drivers; these are the other two thirds of the ecosystem.

**Acceptance Criteria**:

1. WHEN a peripheral raises an enabled interrupt THEN the system SHALL run its handler on the firmware thread at the first HAL call boundary at or after the instant of the cause, or inside the wait the firmware is blocked in, at that instant (D3).  <!-- INT-01 -->
2. WHILE an interrupt whose cause is a pad edge is enabled, or a task awaits a pad edge, the system SHALL make every HAL call a meeting point (no run-ahead) (D3).  <!-- INT-02 -->
3. WHILE the firmware is inside a critical section, the system SHALL deliver no handler and SHALL deliver the pending ones when it ends, in the order of their causes.  <!-- INT-03 -->
4. The system SHALL implement every trait of `embedded-hal-async` (`digital::Wait`, `delay::DelayNs`, `i2c::I2c`, `spi::{SpiBus, SpiDevice}`) and of `embedded-io-async` 0.6 and 0.7 (`Read`, `BufRead`, `Write`) on the same handles and the same peripherals as the blocking ones.  <!-- ASY-01 -->
5. WHEN every task of the executor is pending THEN the system SHALL block the firmware until a waker fires, yielding to the solver as any other wait (KER-02).  <!-- ASY-02 -->
6. WHEN an awaited edge occurs on a pad THEN the system SHALL wake the task at the instant of the crossing.  <!-- ASY-03 -->
7. The system SHALL give `Simulated::block_on` and a task spawner that define and call no macro (D5).  <!-- ASY-04 -->
8. WHERE the crate `piperine-mcu-embassy` is linked, the system SHALL serve `embassy-time` from the firmware clock and run an Embassy executor in lockstep, with no change to the application's tasks (D5).  <!-- ASY-05 -->
9. The system SHALL implement the remaining traits of `embedded-hal-nb` (`spi::FullDuplex`) and return `nb::Error::WouldBlock` while the hardware is busy, each poll costing a call (KER-06).  <!-- NB-01 -->
10. IF a handler or a task panics THEN the system SHALL fail the run with the firmware's panic message and firmware time, as a panic of the main code does.  <!-- INT-04 -->

**Independent Test**: One UART echo written three times (interrupt handler, `nb` loop, async task) gives the same
bytes on TX, each within its own latency bound of the RX stop bit.

---

### P1: `piperine-embedded`, the crate a firmware depends on ⭐ MVP

**Part**: A for EPI-01 to EPI-07; G for EPI-08 and EPI-09; C for LEG-01

**User Story**: As a firmware author, I want one `no_std` crate that gives me the current `embedded-hal` family and
a configuration API for what it leaves out, so that my firmware names no simulator and no chip.

**Why P1**: The user's ruling of 2026-12-23; it is the seam every backend implements.

**Acceptance Criteria**:

1. The system SHALL provide the crate `piperine-embedded`, `#![no_std]`, with no in-tree dependency, that re-exports `embedded-hal` 1.0, `embedded-hal-async`, `embedded-hal-nb`, `embedded-io`, `embedded-io-async` and `embedded-can` as the same items (a type that implements a re-exported trait implements the original).  <!-- EPI-01 -->
2. The system SHALL define in it the trait `Chip` and one capability trait per peripheral of `design.md` §0.2 (GPIO, I2C, SPI, UART, CAN, PWM, power PWM, break input, ADC one-shot, ADC sequence, triggered ADC, ADC stream, DAC, periodic timer, capture, encoder, watchdog, calendar, random, interrupts), each with an associated driver type bound by the driver trait and one method that takes the instance, the pins and a configuration value and returns `Result<_, ConfigError>`.  <!-- EPI-02 -->
3. The system SHALL give every configuration type as a plain struct in real units (hertz, nanoseconds, bits), with a default, and SHALL NOT expose a register value in it.  <!-- EPI-03 -->
4. IF a firmware is built for a chip type that does not implement a capability the firmware's bounds name THEN the build SHALL fail with the compiler's unsatisfied-bound error naming the chip type and the capability.  <!-- EPI-04 -->
5. The system SHALL give through `Chip::native` the backend's own peripherals that the crate has not taken, and through each driver wrapper its inner value.  <!-- EPI-05 -->
6. The system SHALL implement `Chip` and every capability of EPI-02 for `piperine_mcu::Simulated` over the peripherals of the kernel, so that the acceptance criteria of the stories above are met through these traits.  <!-- EPI-06 -->
7. The system SHALL define no macro in `piperine-embedded` and in `piperine-mcu` and call none of another crate's.  <!-- EPI-07 -->
8. WHEN the watchdog is started and not fed within its timeout THEN the simulator SHALL reset the firmware: every pad released, every peripheral stopped, the firmware started again from its entry, with a record of the reset.  <!-- EPI-08 -->
9. WHEN a capture channel sees its edge THEN the simulator SHALL latch the timer's count at the tick of the threshold crossing; WHEN an encoder's two inputs change in quadrature THEN it SHALL count up or down by the order of the edges.  <!-- EPI-09 -->
10. WHEN a 0.2-only driver crate is given the kit's 1.0 pins, delay, SPI and I2C through `embedded-hal-compat` THEN it SHALL run against a target in the circuit (the 0.2 traits themselves are not implemented: D1).  <!-- LEG-01 -->

**Independent Test**: A firmware generic over `C: Chip + ProvidesGpio + ProvidesAdc` builds for `Simulated`; the
same firmware with `+ ProvidesDac` fails to build for a chip type of the test that has no DAC, and the compiler's
message is pinned.

---

### P1: The power PWM ⭐ MVP

**Part**: B

**User Story**: As a converter designer, I want a PWM made for power stages (complementary pair, dead time, aligned
update, break input, ADC trigger), so that my digital buck's modulator is the one I will have on the chip.

**Why P1**: The user's first design is a digital buck.

**Acceptance Criteria**:

1. WHEN a power PWM is made with a frequency, an alignment and a dead time THEN the simulator SHALL drive each leg's two pads as a complementary pair in which neither is active during the dead time after the other's falling edge, edge-aligned or centre-aligned as configured.  <!-- PPW-01 -->
2. The system SHALL report `period_counts` as the timer clock of the chip description divided by the frequency, and SHALL quantise a duty to that count.  <!-- PPW-02 -->
3. WHEN a duty is written THEN the simulator SHALL apply it at the configured update point (period start, period centre, or at once) and not earlier.  <!-- PPW-03 -->
4. WHEN the break input's pad crosses its threshold in the configured polarity THEN the simulator SHALL put every leg to its idle levels at that tick, with no firmware call between, and SHALL keep them there until the firmware clears the break.  <!-- PPW-04 -->
5. WHEN an ADC is triggered by a `TriggerSource` of a power PWM THEN the system SHALL start the conversion at the tick of that event (ADC-04).  <!-- PPW-05 -->
6. IF the frequency asked gives fewer than two counts, or the dead time exceeds half a period THEN the method SHALL return a `ConfigError` naming the value.  <!-- PPW-06 -->

**Independent Test**: A synchronous buck stage driven by one leg shows no shoot-through current above the stage's
own switching current with a 50 ns dead time and shows it with the dead time set to zero; a comparator on the
inductor current wired to the break pad stops both gates within the pad's delay.

---

### P1: The double target ⭐ MVP

**Part**: E

**User Story**: As a firmware author, I want my firmware crate to build unchanged for the simulator and for my real
chip, where supporting the chip is only writing a support crate, so that what I simulate is what I flash.

**Why P1**: The user's ruling: "sem mudar nenhum código do generic, eu consigo só implementar o suporte ao ESP32 e
testar".

**Acceptance Criteria**:

1. The system SHALL keep an example firmware as one `#![no_std]` library crate, generic over `C: Chip` and the capabilities it uses, and two binary crates of a few lines each: one that exports the simulator library and one for the ESP32 target; the library crate is the same source in both builds.  <!-- DUO-01 -->
2. The system SHALL provide the support crate `piperine-embedded-esp32` whose chip type implements `Chip` and at least GPIO, I2C, UART, the one-shot ADC and the power PWM over `esp-hal`, using only types of its own for the implementations of foreign traits (the orphan rule), and naming `esp-hal`'s own types where they already implement the trait asked.  <!-- DUO-02 -->
3. The system SHALL build the description half of a support crate on any host with no chip HAL in the dependency graph, and the simulator SHALL be able to run a firmware with that description.  <!-- DUO-03 -->
4. The system SHALL document the two command lines (the simulator build and run; the chip build and flash) in the Book, with the versions of the tools they were tried with.  <!-- DUO-04 -->
5. The system SHALL hold, in the repository's tests, the build of the example firmware library for the simulator and a type-check of the same library against a second chip type that is not `Simulated`.  <!-- DUO-05 -->

**Independent Test**: The example firmware runs in the simulator in `cargo test`; the user builds and flashes the
ESP32 binary with the documented command line and reads the same telemetry lines (the user's own bench, outside
the gate).

---

### P2: A pinout of any shape

**Part**: A; E for PIN-02

**User Story**: As a designer, I want the chip and its package described as data (pins, the functions each may
carry, counts, banks, voltage), so that the generic MCU takes the shape of my real module.

**Why P2**: The user's ruling: "pinagem adaptável a qualquer formato".

**Acceptance Criteria**:

1. The system SHALL describe a chip by a constant `ChipDescription` (`design.md` §0.5): pins with an identifier, a name, a bank and the functions each may carry; peripheral counts; clocks; ADC limits; limits; costs.  <!-- PIN-01 -->
2. The system SHALL ship a generic description (64 pins, every function on every pin) and one of a real ESP32 module, with the datasheet and its revision named in its documentation.  <!-- PIN-02 -->
3. WHEN a firmware names a pin for a function through the description's constant accessors and the pin lacks the function THEN the build SHALL fail at that line.  <!-- PIN-03 -->
4. IF a pin, an instance or a rate given at run time is outside the description THEN the capability method SHALL return a `ConfigError` naming it, in the simulator as on a chip.  <!-- PIN-04 -->
5. The system SHALL give each package in MSL as a struct of nets with one field per pin, named as the description names the pin, and a module over the generic `Mcu` that ties each field to its pad.  <!-- PIN-05 -->
6. IF the pad count, the ADC or DAC channel count, or the ADC or DAC bits of the MSL chip differ from the description compiled into the firmware library THEN the run SHALL be refused before the first step, naming the difference.  <!-- PIN-06 -->

**Independent Test**: The example firmware's wiring constants build against the ESP32 description; one constant
moved to an input-only pin as an output stops the build at that line (a compile-fail test).

---

### P2: Limits as an estimate

**Part**: F

**User Story**: As a firmware author, I want a rough idea of whether my firmware fits the chip (flash, RAM) before
I test on it, so that I notice a firmware that is far too large early.

**Why P2**: The user's ruling: "algo simplificado e estimado... só para ter uma ideia antes do teste. O tamanho do
binário é um bom indicador junto com uma heuristica".

**Acceptance Criteria**:

1. WHEN a run with a firmware ends THEN the host SHALL be able to print a table of the memories the chip limits: the host's bytes, the limit of the chip description and the margin.  <!-- LIM-01 -->
2. The system SHALL count flash from the size of the firmware's own code and constant data in the host library (the firmware crate and its drivers, without `std`, the simulator backend and the ABI), and RAM from the firmware's own static data, the deepest stack mark and the peak heap of the run.  <!-- LIM-02 -->
3. WHEN the bytes of a memory exceed its limit THEN the system SHALL report a warning; WHERE the design asks for enforcement, it SHALL fail the run instead.  <!-- LIM-03 -->
4. The system SHALL make no estimate of the chip from the host's bytes (no factor was fitted; amended 2027-01-02), and SHALL write no record for a memory the chip gives no limit.  <!-- LIM-04 -->
5. WHERE the user gives the ELF of the real target's build, the system SHALL compare its section sizes with the same limits (the exact path; optional).  <!-- LIM-05 -->
6. The system SHALL refuse, by the description, a peripheral instance, a channel, a resolution or a sample rate the chip does not have (PIN-04), which is exact and not an estimate.  <!-- LIM-06 -->

**Independent Test**: A firmware with a 1 MiB constant table reports a flash estimate above a 512 KiB limit as a
warning, and fails the run when the design enforces limits.

---

### P2: A conformance suite

**Part**: E

**User Story**: As the author of a support crate, I want the same behaviour checks to run in the simulator and on
my board, so that I can prove my support of a chip.

**Why P2**: It is what makes "implement the support and test" a defined act.

**Acceptance Criteria**:

1. The system SHALL provide in `piperine-embedded` a conformance suite generic over the chip type: one check per capability behaviour, reporting a pass or a fail line with a detail on a serial port.  <!-- CNF-01 -->
2. The system SHALL run the suite on `Simulated` in the repository's tests, over an MSL jig with the suite's jumpers.  <!-- CNF-02 -->
3. The system SHALL document the jig's jumpers, so that the same suite binary of a support crate runs on a board.  <!-- CNF-03 -->

**Independent Test**: The suite passes on `Simulated`; with one jumper of the jig removed, the check that needs it
fails and names it.

---

### P2: Chips described in MSL

**Part**: E

**User Story**: As a designer, I want to place "an ESP32-class chip" or "an STM32G0-class chip" and get its pin
count, ADC and pad numbers, so that I do not retype a datasheet.

**Why P2**: Layer 2 of the roadmap; the generic chip already runs everything.

**Acceptance Criteria**:

1. The system SHALL give a chip's electrical side as one MSL module of `std::mcu` over the generic `Mcu`: its pad count, the node of each ADC and DAC channel, the ADC's bits, reference, `csample`, `rsample`, each pad's `ron`, `rpull`, thresholds, slew and `imax`, with no Rust per chip beyond its `ChipDescription`.  <!-- CHIP-01 -->
2. The system SHALL ship the package module of the generic chip and of the ESP32 module of PIN-02, with numbers taken from the public datasheet, naming the datasheet and its revision in its doc comment.  <!-- CHIP-02 -->
3. IF a firmware uses more pads or channels than the chip description has THEN the system SHALL fail as KER-08.  <!-- CHIP-03 -->
4. WHEN the supply of the chip falls under its brown-out level THEN the system SHALL hold the firmware in reset, every pad released, and SHALL start it from its entry when the supply returns above the level plus its hysteresis.  <!-- CHIP-04 -->

**Independent Test**: The same blink library placed in two chip descriptions gives two different high levels and
rise times, each the description's.

---

### P3: CAN

**Part**: G

**User Story**: As a firmware author, I want `embedded-can` on the simulated MCU, so that a CAN driver or stack
runs.

**Why P3**: It completes the list; few designs need it first.

**Acceptance Criteria**:

1. The system SHALL implement `embedded_can::nb::Can` and `embedded_can::blocking::Can` with a frame type implementing `embedded_can::Frame` (standard and extended identifiers, data and remote frames).  <!-- CAN-01 -->
2. WHEN two controllers start a frame at the same bit time THEN the system SHALL let the lower identifier win by bitwise arbitration on the bus and SHALL retry the loser after the frame.  <!-- CAN-02 -->
3. IF no node acknowledges a frame THEN the system SHALL report an error whose kind is `Acknowledge`.  <!-- CAN-03 -->
4. The system SHALL provide in `std::bus` a CAN transceiver (TXD and RXD to CANH and CANL, dominant and recessive levels) as an MSL module.  <!-- CAN-04 -->

**Independent Test**: Two firmwares on two chips exchange frames over a terminated pair; removing a terminator
changes the recessive edge and, at 1 Mbit/s with a long stub, the frames fail.

---

### P3: A firmware that can be stopped

**Part**: G

**User Story**: As a host author, I want a firmware that spins to be killed, so that a failed run leaks no core.

**Why P3**: It closes `mcu-cosim` A7; a run that succeeds is unchanged.

**Acceptance Criteria**:

1. WHERE the extern module sets `isolated: true`, the system SHALL run the firmware in a child process and exchange the same yields and resumes with it.  <!-- OOP-01 -->
2. IF an isolated firmware answers nothing within the watchdog THEN the system SHALL kill the child process and fail the run naming the instance and the last firmware time, and no thread or process of the firmware SHALL remain.  <!-- OOP-02 -->
3. The system SHALL give the same waveforms and records, bit for bit, with `isolated` true and false.  <!-- OOP-03 -->

**Independent Test**: The `Spinner` fixture run isolated fails at the watchdog and the process count returns to its
value before the run.

---

### P3: The documents

**Part**: H

**User Story**: As the user, I want the spec, the ABI text and the Book to say what the kit does, so that I review
one consistent story.

**Why P3**: Owned by this feature since `mcu-cosim` T50 moved here.

**Acceptance Criteria**:

1. The system SHALL carry no **PARA REVISÃO** mark of `mcu-cosim` after this feature: each one (Part III §8.5.9 to §8.5.11, Part VII §22.14, ABI §1.6 and §11.5, amendments A1 to A7) is approved or amended by the user in the spec review.  <!-- DOC-01 -->
2. The system SHALL hold a Book chapter on the MCU kit whose every listing is a row of `tests/book/inventory.tsv` and a test of `tests/book/`.  <!-- DOC-02 -->
3. The system SHALL specify `std::mcu` and `std::bus` in Part VII and SHALL republish the Spec, ABI and Book artifacts.  <!-- DOC-03 -->

---

## Edge Cases

- IF a firmware loops with no HAL call, no poll and no await THEN the system SHALL fail the run at the watchdog as today (`mcu-cosim` D4), and with `isolated` SHALL kill it (OOP-02).  <!-- KER-11 -->
- IF a handler never returns THEN the system SHALL fail at the watchdog naming the interrupt.  <!-- INT-05 -->
- WHEN an edge and a timed wake fall on one tick THEN the system SHALL order them by the microstep, the same at every run.  <!-- KER-12 -->
- IF a transaction is in flight when the analysis stops THEN the system SHALL deliver no record due after the stop and SHALL end the firmware as today (`mcu-cosim` SYNC-15).  <!-- KER-13 -->
- IF the two ends of a UART are configured for different baud rates THEN the system SHALL report the frames as IO-03 gives, never a silent wrong byte without an error where the stop bit is wrong.  <!-- IO-05 -->
- WHEN a PWM duty is 0 or full THEN the system SHALL hold the level and schedule no edge.  <!-- PWM-03 -->
- IF an ADC reference pin reads 0 V or less at a conversion THEN the system SHALL fail the run naming the converter and the reference voltage.  <!-- ADC-09 -->
- IF a library was built against another revision of the ABI or of the core's shape THEN the system SHALL refuse the open with `E0372` or `E0373` as today.  <!-- KER-14 -->

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| KER-01 | P1: One kernel, many peripherals | Design | Pending |
| KER-02 | P1: One kernel, many peripherals | Design | Pending |
| KER-03 | P1: One kernel, many peripherals | Design | Pending |
| KER-04 | P1: One kernel, many peripherals | Design | Pending |
| KER-05 | P1: One kernel, many peripherals | Design | Pending |
| KER-06 | P1: One kernel, many peripherals | Design | Pending |
| KER-07 | P1: One kernel, many peripherals | Design | Pending |
| KER-08 | P1: One kernel, many peripherals | Design | Pending |
| KER-09 | P1: One kernel, many peripherals | Design | Pending |
| KER-10 | P1: One kernel, many peripherals | Design | Pending |
| KER-11 | Edge cases | Design | Pending |
| KER-12 | Edge cases | Design | Pending |
| KER-13 | Edge cases | Design | Pending |
| KER-14 | Edge cases | Design | Pending |
| KER-15 | P1: A wait that nothing interrupts costs no time point | Design | Pending |
| KER-16 | P1: A wait that nothing interrupts costs no time point | Design | Pending |
| KER-17 | P1: A wait that nothing interrupts costs no time point | Design | Pending |
| KER-18 | P1: A wait that nothing interrupts costs no time point | Design | Pending |
| KER-19 | P1: A wait that nothing interrupts costs no time point | Design | Pending |
| PAD-01 | P1: Pins that are nets | Design | Pending |
| PAD-02 | P1: Pins that are nets | Design | Pending |
| PAD-03 | P1: Pins that are nets | Design | Pending |
| PAD-04 | P1: Pins that are nets | Design | Pending |
| PAD-05 | P1: Pins that are nets | Design | Pending |
| PAD-06 | P1: Pins that are nets | Design | Pending |
| PAD-07 | P1: Pins that are nets | Design | Pending |
| PAD-08 | P1: Pins that are nets | Design | Pending |
| PAD-09 | P1: Pins that are nets | Design | Pending |
| HAL-01 | P1: `embedded-hal` 1.0, every trait | Design | Pending |
| HAL-02 | P1: `embedded-hal` 1.0, every trait | Design | Pending |
| I2C-01 | P1: `embedded-hal` 1.0, every trait | Design | Pending |
| I2C-02 | P1: `embedded-hal` 1.0, every trait | Design | Pending |
| I2C-03 | P1: `embedded-hal` 1.0, every trait | Design | Pending |
| I2C-04 | P1: `embedded-hal` 1.0, every trait | Design | Pending |
| I2C-05 | P1: `embedded-hal` 1.0, every trait | Design | Pending |
| I2C-06 | P1: `embedded-hal` 1.0, every trait | Design | Pending |
| SPI-01 | P1: `embedded-hal` 1.0, every trait | Design | Pending |
| SPI-02 | P1: `embedded-hal` 1.0, every trait | Design | Pending |
| SPI-03 | P1: `embedded-hal` 1.0, every trait | Design | Pending |
| BUS-01 | P1: `embedded-hal` 1.0, every trait | Design | Pending |
| PWM-01 | P1: `embedded-hal` 1.0, every trait | Design | Pending |
| PWM-02 | P1: `embedded-hal` 1.0, every trait | Design | Pending |
| PWM-03 | Edge cases | Design | Pending |
| ADC-01 | P1: The ADC as a peripheral | Design | Pending |
| ADC-02 | P1: The ADC as a peripheral | Design | Pending |
| ADC-03 | P1: The ADC as a peripheral | Design | Pending |
| ADC-04 | P1: The ADC as a peripheral | Design | Pending |
| ADC-05 | P1: The ADC as a peripheral | Design | Pending |
| ADC-06 | P1: The ADC as a peripheral | Design | Pending |
| ADC-07 | P1: The ADC as a peripheral | Design | Pending |
| ADC-08 | P1: The ADC as a peripheral | Design | Pending |
| ADC-09 | Edge cases | Design | Pending |
| IO-01 | P1: Serial lines and targets on the wires | Design | Pending |
| IO-02 | P1: Serial lines and targets on the wires | Design | Pending |
| IO-03 | P1: Serial lines and targets on the wires | Design | Pending |
| IO-04 | P1: Serial lines and targets on the wires | Design | Pending |
| IO-05 | Edge cases | Design | Pending |
| TGT-01 | P1: Serial lines and targets on the wires | Design | Pending |
| TGT-02 | P1: Serial lines and targets on the wires | Design | Pending |
| TGT-03 | P1: Serial lines and targets on the wires | Design | Pending |
| TGT-04 | P1: Serial lines and targets on the wires | Design | Pending |
| TGT-05 | P1: Serial lines and targets on the wires | Design | Pending |
| DRV-01 | P1: Serial lines and targets on the wires | Design | Pending |
| INT-01 | P2: Interrupts, `nb` and async | Design | Pending |
| INT-02 | P2: Interrupts, `nb` and async | Design | Pending |
| INT-03 | P2: Interrupts, `nb` and async | Design | Pending |
| INT-04 | P2: Interrupts, `nb` and async | Design | Pending |
| INT-05 | Edge cases | Design | Pending |
| ASY-01 | P2: Interrupts, `nb` and async | Design | Pending |
| ASY-02 | P2: Interrupts, `nb` and async | Design | Pending |
| ASY-03 | P2: Interrupts, `nb` and async | Design | Pending |
| ASY-04 | P2: Interrupts, `nb` and async | Design | Pending |
| ASY-05 | P2: Interrupts, `nb` and async | Design | Pending |
| NB-01 | P2: Interrupts, `nb` and async | Design | Pending |
| EPI-01 | P1: `piperine-embedded`, the crate a firmware depends on | Design | Pending |
| EPI-02 | P1: `piperine-embedded`, the crate a firmware depends on | Design | Pending |
| EPI-03 | P1: `piperine-embedded`, the crate a firmware depends on | Design | Pending |
| EPI-04 | P1: `piperine-embedded`, the crate a firmware depends on | Design | Pending |
| EPI-05 | P1: `piperine-embedded`, the crate a firmware depends on | Design | Pending |
| EPI-06 | P1: `piperine-embedded`, the crate a firmware depends on | Design | Pending |
| EPI-07 | P1: `piperine-embedded`, the crate a firmware depends on | Design | Pending |
| EPI-08 | P1: `piperine-embedded`, the crate a firmware depends on | Design | Pending |
| EPI-09 | P1: `piperine-embedded`, the crate a firmware depends on | Design | Pending |
| LEG-01 | P1: `piperine-embedded`, the crate a firmware depends on | Design | Pending |
| PPW-01 | P1: The power PWM | Design | Pending |
| PPW-02 | P1: The power PWM | Design | Pending |
| PPW-03 | P1: The power PWM | Design | Pending |
| PPW-04 | P1: The power PWM | Design | Pending |
| PPW-05 | P1: The power PWM | Design | Pending |
| PPW-06 | P1: The power PWM | Design | Pending |
| DUO-01 | P1: The double target | Design | Pending |
| DUO-02 | P1: The double target | Design | Pending |
| DUO-03 | P1: The double target | Design | Pending |
| DUO-04 | P1: The double target | Design | Pending |
| DUO-05 | P1: The double target | Design | Pending |
| PIN-01 | P2: A pinout of any shape | Design | Pending |
| PIN-02 | P2: A pinout of any shape | Design | Pending |
| PIN-03 | P2: A pinout of any shape | Design | Pending |
| PIN-04 | P2: A pinout of any shape | Design | Pending |
| PIN-05 | P2: A pinout of any shape | Design | Pending |
| PIN-06 | P2: A pinout of any shape | Design | Pending |
| LIM-01 | P2: Limits as an estimate | Design | Pending |
| LIM-02 | P2: Limits as an estimate | Design | Pending |
| LIM-03 | P2: Limits as an estimate | Design | Pending |
| LIM-04 | P2: Limits as an estimate | Design | Pending |
| LIM-05 | P2: Limits as an estimate | Design | Pending |
| LIM-06 | P2: Limits as an estimate | Design | Pending |
| CNF-01 | P2: A conformance suite | Design | Pending |
| CNF-02 | P2: A conformance suite | Design | Pending |
| CNF-03 | P2: A conformance suite | Design | Pending |
| CHIP-01 | P2: Chips described in MSL | Design | Pending |
| CHIP-02 | P2: Chips described in MSL | Design | Pending |
| CHIP-03 | P2: Chips described in MSL | Design | Pending |
| CHIP-04 | P2: Chips described in MSL | Design | Pending |
| CAN-01 | P3: CAN | Design | Pending |
| CAN-02 | P3: CAN | Design | Pending |
| CAN-03 | P3: CAN | Design | Pending |
| CAN-04 | P3: CAN | Design | Pending |
| OOP-01 | P3: A firmware that can be stopped | Design | Pending |
| OOP-02 | P3: A firmware that can be stopped | Design | Pending |
| OOP-03 | P3: A firmware that can be stopped | Design | Pending |
| DOC-01 | P3: The documents | Design | Pending |
| DOC-02 | P3: The documents | Design | Pending |
| DOC-03 | P3: The documents | Design | Pending |

**Coverage:** 119 total, 119 mapped to tasks (`tasks.md`, one check each).

---

## Sources

- The user's request and rulings, `~/Git/piperine-decisoes.md` (2026-12-07 on synchronisation, 2026-12-21 on
  `mcu-cosim`, 2026-12-23 on this feature): what the feature is for.
- `.specs/features/mcu-cosim/spec.md` and `design.md`: what exists, its decisions D1 to D9 and amendments A1 to A7.
- `ROADMAP.md` item 17 and the `mcu-toolkit` row: the three layers and what the feature owns.
- `design.md` §2: the trait surface, read from crates.io and the published crate sources on 2026-12-23.
- The approved Host API artifact ("Piperine Host — AS-IS e TO-BE", v2, 2026-12-10): how a host drives a run.

---

## Success Criteria

- [ ] The coverage guard lists every trait of the six crates and finds an implementation and a contract test for each.
- [ ] Five unmodified driver crates run against targets in a circuit, in `cargo test`.
- [ ] The example firmware library builds unchanged for the simulator and against a second chip type, and its ESP32
      binary builds and runs on the user's board with the documented command line.
- [ ] The conformance suite passes on the simulated chip in `cargo test`.
- [ ] The limits table prints after a run, each estimate marked as one.
- [ ] The I2C pull-up test, at 400 kHz and 100 pF: at 100 kΩ without `timeout_us` the driver reads right with SCL far
      under the rate asked for, and with a `timeout_us` under the rise to 70 % (12 µs) it returns its timeout error;
      at 2.2 kΩ both pass, SCL slowed by its rise alone; the 30 % to 70 % rise time is within the transient's
      tolerance of 0.8473·R·C.
- [ ] A design with an enabled UART, an I2C bus and an SPI bus, all idle for 1 s of simulated time, takes no more
      accepted steps than the same design with the three peripherals not taken.
- [ ] No **PARA REVISÃO** mark of `mcu-cosim` remains.
