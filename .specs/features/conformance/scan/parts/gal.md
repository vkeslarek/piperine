# Conformance scan, part `gal`: Appendices D, E, F (the galleries)

Coverage, notes and what was not covered. The findings of this part are entries of `../divergences.md` (CD) and `../self_contradictions.md` (SC):

| Finding | Entry | Title |
| --- | --- | --- |
| `gal-1` | CD-7 (merged) | a hold that closes a loop of potential contributions is not singular (section 16 H4; F.5 "close high at 0") |
| `gal-2` | CD-12 | `clamp` of a NaN `f64` returns the lower bound (H.2 rule 4; D.1 "Failure modes") |
| `gal-3` | CD-78 | a bundle field of `Bit<Option<T>>` read as a value is refused under a form whose GAPS row describes something else |
| `gal-4` | SC-22 | F.5 says both that the step arriving at `t` reads the change and that the first step after `t` does |
| `gal-5` | SC-23 | F.3 traces a `Dram1T1C` behavior that no Part gives; with the spec's text the cell's node floats |
| `gal-6` | SC-24 | D.1 "Failure modes": two equal times do not fail in general |
| `gal-7` | SC-25 | E.1 "a register of any `Repr` type", but the gallery generics cannot take `u8` or `bool` |
| `gal-8` | SC-2 (merged) | section 3.3.4 and section 8.1.17 disagree on a param with no default |
| `gal-9` | note (below, or in `../report.md`) | the tracking statements on the galleries are stale, and nothing holds what now works |

Probes: `probes/gal/`. `fence_<sec>_<line>.msl` is the fence text unchanged;
`a_<sec>.msl` is the fence plus the fixtures of `crates/piperine-language/tests/fixtures/gallery/` (the
table of `std_galleries`); `b_<sec>.msl` is that plus a bench, below the line
`// ---- bench added by the scan (not gallery text) ----`. Every `b_` file adds a `Top()` (no fence has a
module without ports, so `check` on the fence alone is `P0011: no top`), and where needed a
`BenchClock`, a `BenchVdc`, and the `analog` bodies the spec gives in section 8 (`Resistor`) and section
11 (`Capacitor`, `Switch`), which the fixtures leave out. Command for every probe:
`TMPDIR=<tmp> nice -n 15 taskset -c 0,1,3-11 piperine <check|run> <file> ...`.

**Headline.** GAPS U4 ("parsed and resolved only; none is type-checked, elaborated or run. Most use a
refused form") is no longer true. All 21 fences (20 `rust` + the one `rust,fragment` of F.4.4) pass
`piperine check` (type check + elaboration) under a bench and run; no fence text is refused. Two need a
choice the fence does not make: the `T: Repr + Default` generics of E.1, E.2, E.3 and E.6 cannot take
`u8` or `bool` (gal-7), and F.3 needs an `analog` body for `Dram1T1C` that the spec never gives (gal-5).
No test elaborates or runs gallery text; every "IU" below was established by a probe only.

## Coverage

| Section | Fences | Fence result | Trace/table claims checked | IU (matches) | DV | RN | SC | NC |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| D.1 Pwl | 1 | checks+runs | 4 | 2 (+fence) | 1 (H.2 clamp) | 0 | 1 | 0 |
| D.2 ClockGen | 1 | checks+runs | 3 | 2 (+fence) | 0 | 0 | 0 | 1 |
| D.3 Vco | 1 | checks+runs | 4 | 3 (+fence) | 0 | 0 | 0 | 1 |
| D.4 DacRamp | 1 | checks+runs | 3 | 2 (+fence) | 0 | 0 | 0 | 1 |
| D.5 DeltaSigma1 | 1 | checks+runs | 3 | 3 (+fence) | 0 | 0 | 0 | 0 |
| D.6 ScIntegrator | 1 | checks+runs | 4 | 3 (+fence) | 0 | 0 | 0 | 1 |
| D.7 guidance | 0 | - | 9 rows read | 1 (cluster) | 0 | 0 | 0 | 0 |
| E intro | 0 | - | 7 rows | 0 | 0 | 0 | 0 | 1 (cluster) |
| E.1 Dff | 1 | checks+runs (T = `Option<u8>`) | 2 | 1 (+fence) | 0 | 0 | 1 | 0 |
| E.2 latches | 1 | checks+runs | 4 | 4 (+fence) | 0 | 0 | 0 | 0 |
| E.3 pipelines | 1 | checks+runs | 1 | 1 (+fence) | 0 | 0 | 0 | 0 |
| E.4 UartTx | 1 | checks+runs | 1 | 1 (+fence) | 0 | 0 | 0 | 0 |
| E.5 Ram | 1 | checks+runs | 1 | 1 (+fence) | 0 | 0 | 0 | 0 |
| E.6 Slice | 1 | checks+runs (T = `Logic<8>`) | 2 | 1 (+fence) | 0 | 1 | 0 | 0 |
| E.7 IrqLine | 1 | checks+runs | 1 | 1 (+fence) | 0 | 0 | 0 | 0 |
| F.1 SAR ADC | 1 | checks+runs | 3 | 2 (+fence) | 0 | 0 | 0 | 1 |
| F.2 PLL | 1 | checks+runs | 4 | 3 (+fence) | 0 | 0 | 0 | 1 |
| F.3 DRAM | 1 | checks; runs with an added cell body | 3 | 2 (+fence) | 0 | 0 | 1 | 0 |
| F.4.1-F.4.4 nets | 4 | checks+runs | 5 | 4 (+4 fences) | 0 | 0 | 0 | 1 |
| F.5 ShareCharge | 1 | checks+runs | 4 | 2 (+fence) | 1 | 0 | 1 | 0 |
| cross-cutting | - | - | 2 | 1 | 0 | 0 | 1 | 0 |

Totals of `gal.tsv` (77 lines): IU 61, DV 2, RN 1, SC 5, NC 8. No IT: no test holds a gallery beyond
parse, resolve and the POM `check` (`crates/piperine-language/tests/std/galleries.rs`:
`every_gallery_builds_with_no_diagnostics`, `every_gallery_passes_check`, `the_gate_builds_20_fences`);
several models have a twin of the same name in the Book that its tests run (`tests/book/analog.rs`,
`digital.rs`, `mixed_design.rs`, `natures.rs`, `core_std.rs`), which is not the gallery text.

## Note `gal-9`: the tracking statements on the galleries are stale, and nothing holds what now works

- **Class**: IU cluster
- **Spec/tracking**: `GAPS.md:399` (U4: "18 fences ... parsed and resolved only ... Most use a refused form"), `GAPS.md:440` ("0 % proven"), `appendix_g_scope.md:294` ("nothing is type-checked, elaborated or executed"), `crates/piperine-language/tests/std/galleries.rs:1` ("20 gallery fences"; the count is 20 `rust` + 1 `rust,fragment`, in 18 table rows).
- **Evidence**: this scan: 21 of 21 fences check and run under a bench; 39 trace or table claims match what the run prints; the ones that do not are gal-1, gal-4, gal-5 and gal-6.
- **Severity**: tracking only.
- **Confidence**: high.
- **Options**: (a) the `conformance` feature turns the `b_*.msl` benches into a test target (fence text read from `docs/spec/`, bench beside it, the trace values above as assertions), then U4 closes; (b) only reword U4 and G's line.
- **Recommendation**: (a).
