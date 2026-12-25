# welcome (chapter 1): notes for the tests

Base: `content.html` lines 8-466. A touch: no listing changed, none added.

- **Goal box** rewritten to the three clauses (need / by the end / prepares). Claims rows of the old sentence move.
- **Part map** rewritten for six parts (old claim "The book has four parts" is gone).
- **`Status` callout dropped** (spec D7). Its claims rows go; nothing replaces them but the section "Where this goes".
- **"A design is fixed at elaboration"** now reads "built once, before the run: its modules are placed, its params bound
  and its nets connected". Claim to hold: spec's elaboration rule (a design does not change after elaboration).
- **Mistakes table:** row E0901 (`println!`) dropped: it explained MSL by Rust; it belongs to appendix B.
- **Try it, second answer (new claim, needs a test):** in `rc/benches/step.msl` add
  `let high = Monitor(vout) { level: 0.9 };` after `let mon`; `piperine run step` prints
  `@2.302383e-6 Step.high trip v=9.000000e-1` (run with piperine-r5, 2026-12-25). Analytic: 1 µs · ln 10 = 2.302585 µs.
- **Try it, first answer (already stated; checked):** `piperine run step --param c1.c=2.2e-9` prints
  `@1.524897e-6 Step.mon trip v=5.000000e-1`.
- References are now by id: `#language`, `#values`, `#analog`, `#cli`, `#host`, `#exploring`.

- **Corrected (2026-12-25):** the 0.04 ns between the run (693.107 ns) and the theory (693.147 ns) is the waveform's error at the default `reltol`, not the time tolerance of the crossing (1 ps); the sentence now says so and points to `simulation` (10).

- **Added (2026-12-25, asked by the user):** `Tracked` and `potential(over)` explained in the walk through the monitor. Claims to hold:
  `cross(v(a) - level)` is refused (E0187, "a value has no past"; run); a `Tracked` signal has no unit and no flow (`std/analog.msl`).
