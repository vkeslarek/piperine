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

- **29 to 33, firmware.** Nothing of these chapters runs on the program of today: they wait for the firmware toolkit. Chapter 33, and one sentence of chapter 29, still describe an ESP32 module; they are to be rewritten around an invented chip when the toolkit exists without it.
- **Host boxes (Python and Rust) of every chapter.** Not run again: no host library of this program was built. Where the command prints the same quantity, the box was checked against it. The step counts of chapter 10's box (`rejected`, `instants`) could not be checked.
