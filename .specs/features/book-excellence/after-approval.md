# What changed in the Book after the approval of 25 December

One line for each chapter whose text or listings changed. A chapter that is not here reads as it was approved.
"Last digits" means that a table printed by a run moved below the solver's tolerance and no sentence changed.

## Part 1, Circuits

- **1, Your first circuit.** The two records of one instant print in the order the model writes them: the `trip` first, then the check; one sentence says so.
- **2, The language.** `gnd` is the eighth of the common words that are keywords.
- **7, Analog.** Last digits of two listings.
- **8, Digital.** `--stream checks --all-checks` prints the check line alone.
- **9, Mixed.** The counted PWM fails 36 checks of 200 (39 before) and its table rests between 3.29 V and 3.32 V; the error of the modulator's operating point names `node Modulator.adc.x`; `on at(v(vin))` is E0188 (it was E0442).
- **10, Simulation.** A check on `settle()` at each clock edge costs 28 651 and 282 168 steps (55 287 and 555 163 before), so "320 times" where it said 640; the step-budget message is the new one and its numbers are read again; `piperine check` reports a certain singular circuit before a run; `instants_run` in the Python listing.
- **10, Simulation (0.5.1).** Two new subsections in "What this means for you", before "Reading a failure": "A fast look first" (the chopper, 18 708 steps against 1 200, what a fast run gives up, its report and warning, a table of when to use it, the host box `fast`) and "A live run: watch it, stop it, go on" (`--csv -`, Ctrl-C, the shell, the host box `live` with a sink and `continue_to`, what a continued run may show differently).
- **11, Analyses.** Last digits of two listings.
- **12, Errors.** The E0503 message names the node by its ports and then by its name, `Probe.c1.n, Probe.c2.p (node Probe.scope)`; the phases of the repaired probe are printed again.
- **13, Packages.** A path of `include_str` may be a param; one that reads the solve is E0188 (it was E0611). A load whose names do not resolve ends with `resolve failed`.

## Part 2, Design

- **14, Exploring.** `piperine test` of a run that writes only targets prints `(0 checks)` and one `targets:` line.
- **15, Slopes.** A run with no record prints no empty `gradients` table; last digits.
- **16, Sizing.** The search of `size` takes 329 candidates (498 before), `frugal` 483, `forgot` 166, `sum` 529 and it now converges; the plane figure is drawn from the new run; of the three starts, the dead one ends `flat` after 487 candidates and the second takes 400; in its first lines the `speed` margin is 21, then 41, and candidate 8 has none.
- **17, Tolerances.** Last digits of one listing.
- **18, Converter.** The first search ends on `ki` = 22.70 · 10⁻³ and `kd` = 1.293, and the manifests that type those gains follow; `tune` stops at its budget of 250 moves after 420 candidates, at `kp` = 0.1963, `ki` = 9.616 · 10⁻³, `kd` = 1.924; its boards pass 199 of 200; `quick` takes 51 candidates and `wide` 33, with the same gains as before; the overshoot of the one-corner design is 3.50 V; the smaller inductor misses by 0.3 %, 11 mV.

## Part 3, The SPICE library

- **19, SPICE.** `--nodeset` steers a circuit with several operating points, and comes before `off`.
- **20, Passive parts; 26, BSIM.** Last digits.
- **22, Diodes.** The snappy diode swings to −49 V, 29 V beyond the source (−48 V and 28 V before).
- **23, Bipolar.** The VBIC region record reads the sign of each junction voltage, so a transistor in its forward region is reported `forward biased`; the paragraph that warned about the message is rewritten. The collector is at 2.49 V in the row after 900 ns.
- **25, MOSFETs; 28, Lines.** Last digits; a zero is no longer printed as `-0`.

## Part 4, Firmware

The firmware toolkit is joined, and the five chapters ran again on it. It ships no real part: the ESP32 left, and a chip other than the generic one is a description in the reader's own crate.

- **29, A first firmware.** The `limits` lines left the three outputs and the paragraph that explained them is gone: the generic chip states no memory, so a run on it writes none. Three sentences that named an ESP32 module now name a second chip that chapter 33 describes, and one says that the library ships no part. The Rust host program passes `HostValue::Real(ohms)`.
- **30, Measure and act.** The `limits` lines left two outputs, with the sentence in brackets about the stack. Last digits of the ideal run and of one row of the host table.
- **31, Talk to other parts.** The `limits` lines left three outputs; the run with the timeout and 4.7 kΩ now equals the first run, with no exception; "a second chip" for "a real module" in the goal box; `HostValue::Real(ohms)` in the Rust host program.
- **32, Time, tasks and faults.** **"Will it fit?" is rewritten.** There are no estimates: the thermometer's target states a memory (a new listing of five lines), the table of `piperine-mcu limits` has the columns instance, memory, host, limit, margin, state, and the text says what host bytes are and are not. New: the warning when a memory is over its limit, and `enforce_limits` in the bench. The hung firmware's message says `t = 1 ms` and no longer opens with `Digital:`. The `limits` lines left two outputs, with two sentences about them; `HostValue::Real(volts)` in the Rust host program.
- **33, One firmware, two targets.** **Rewritten around a made-up second chip, the Wren W24** (24 pins, six converter inputs of 10 bits, no DAC, timers at 48 MHz, 32 kB of flash and 4 kB of RAM), described in the chapter's own target and packaged in its own bench over `std::mcu::Mcu`. The three refusals are the same with the Wren's numbers. **New in the argument:** the run on the Wren fails for two reasons, the costs nobody measured and the firmware's gains, which were found on 12-bit codes; a new section, "What did the firmware know after all?", repairs the firmware in three lines and shows that the generic chip's run does not move. The memory table has limits, with a tight stack. A new section, "How long does a run take?": a chip placed with the pads it has takes six tenths of the time of the 64-pad package, and the fast mode for a first look. The Try it is now the package without `adc_bits: 10`.

## Part 5 and the reference chapters

- **36, Templates.** Last digits of one listing.
- **38, Writing a device in Rust.** The library is collected by `RawLibrary::revised(name, device_types)`, which names the revision of the contract.
- **39, Cheat sheet.** One row E0188 in the place of E0442, E0457, E0458 and E0611; `gnd` is E0903 and has a raw form, `r#gnd`; the E0503 row says what `piperine check` reports.
- **40, The core and the library.** `delay` takes a constant delay and `delay_within` one that varies; `gnd` is a keyword (E0903); a kernel that reads the solve is E0188; `slew` limits a digital step too; the watchdog's two records print in written order.
- **41, The command line.** Records of one instant in written order; `test` judges the checks that carry a `pass`, and prints one `targets:` line; a `noise` run takes `--plot`; `piperine check` reads the circuit of each run (a loop of sources is E0503, no path to `gnd` a warning).
- **42, Hosts.** One field `params` takes numbers and texts (no `param_texts`); `checks()` counts the checks, not the records.
- **41, 42, 43 (0.5.1).** The keys `fast` and `fast_step` in the option tables of the three chapters; the section `fast` of the outcome in chapter 42; in chapter 43 the budget `max_steps` is of each stretch of a continued transient.
- **43, The solver.** The step-budget message; `plot` among the keys of `noise`.
- **44, From source to solver.** Derivatives are written by the compiler into the generated Rust, and only those a result reads; the resistor's listing shows them; the reverse-biased diode differs from ngspice by 2.4 × 10⁻¹⁵ A, with a paragraph on why.
- **Appendix A, every param.** Three rows of `SingleLossyTransmissionLine` say which lossy lines are refused.
- **Appendix B, Coming from.** The E0503 row says `piperine check` warns before a run.

## Not changed, and waiting

- **Host boxes (Python and Rust) of every chapter.** Not run again: no host library of this program was built. Where the command prints the same quantity, the box was checked against it. The step counts of chapter 10's box (`rejected`, `instants`) could not be checked. The Rust boxes of chapters 29 to 32 ran again with the toolkit and print what the chapters hold; their Python twins did not run.
