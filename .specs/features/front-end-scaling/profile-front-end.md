# Front End Scaling: the front end's profile at 100 000 (T12)

Taken 2026-12-10 on `feature/front-end-scaling` at `be3a68d2d` (T8 to T11 in), release build of `compile_bench`
(LTO, debug info), each case opened until the elaborate stage (`COMPILE_BENCH_UNTIL=elaborate`), the case's process
pinned to cores 2 and 3 with its sampler.

**Method.** `perf` is refused on this machine (`perf_event_paranoid = 3`), as `digital-performance` found; the profile
is gdb stack sampling, the method of `.specs/features/digital-performance/profile/prof.sh`: the case runs under `gdb`
(symbols indexed by `gdb-add-index` on a copy of the binary), a loop sends `SIGUSR1` every 0.1 s, gdb prints every
thread's stack (200 frames) and continues. A sample is the stack of the thread that runs `the_compile_bench_case`. A
share is the part of a case's samples whose innermost frame of this workspace (`piperine_*`) is the function named
("first frame"), or whose stack holds it anywhere ("inclusive"). The 10 000 cases end before the sampler's first
sample (they take under 1.5 s), so "grew from 10 000" is read from the stage figures (the time added per element
between the decades) and from the code: each site below is a scan per element, quadratic in the size.

**Load.** The machine was shared (another lane profiling the suite: load average 5 to 29 during the session), so
the stage seconds are indicative; the shares are what the profile decides on.

## Stage times (s), the T11 tree, one open

| Case | Samples | load | check | elaborate | load stage per element 10k to 100k |
| ---- | ------- | ---- | ----- | --------- | ---------------------------------- |
| flops100000 | 414 | 10.4 | 19.9 | 15.9 | linear (parse: 34 us per instance) |
| chain100000 | 312 | 8.6 | 17.5 | 14.5 | linear |
| pipeline100000 | 219 | 8.4 | 13.3 | 16.9 | linear |
| genflops100000 | 143 | 0.08 | 0.006 | 13.3 | linear |
| aliasflops100000 | 123 | 4.8 | 8.1 | 9.7 | linear |

At 10 000 (the same session): check 0.13 s to 0.45 s, elaborate 0.15 s to 0.6 s. Check and elaborate grow 40 to
100 times for 10 times the elements: both are super-linear; load (read, parse, POM) is not.

## Inclusive shares of the stages

| Case | `Types::check_model` (check stage) | `Types::check` (inside elaborate) | `Elaboration::run` | `Ir::check` | `DesignBuilder::build` (load) |
| ---- | ---------------------------------- | --------------------------------- | ------------------ | ----------- | ----------------------------- |
| flops100000 | 18.6 % | 43.0 % | 16.9 % | 12.1 % | 19.6 % |
| chain100000 | 35.3 % | 30.8 % | 8.7 % | 6.1 % | 23.1 % |
| pipeline100000 | 20.1 % | 32.9 % | 21.5 % | 16.9 % | 22.4 % |
| genflops100000 | under 1 % | under 1 % | 100 % | 7.7 % | under 1 % |
| aliasflops100000 | 21.1 % | 45.5 % | 17.9 % | 13.0 % | 13.0 % |

## The sites: every function over 3 % of a case (first frame), with its caller and the scan it holds

| # | Function (first frame) | Share | Caller | The scan | Closing task |
| - | ---------------------- | ----- | ------ | -------- | ------------ |
| 1 | `ModuleTyping::handed_drives` (`types/module/module.rs`), with `DeclarationId::eq` under its closure | 49.5 % flops, 52.6 % chain, 40.7 % pipeline, 51.2 % aliasflops | `ModuleTyping::module_of`, from both checks | `given.iter().any(...)`: each hand-over of the module is compared with every hand-over before it (`given` is a list); beside it `CarrierTables::drives_element` scans the book's `elements` per hand-over, and `handed_initial_values` filters the whole list per carrier with an initial value | T13 |
| 2 | `DriveSite::shares`, `ElementReach::shares`, `DigitalLowering::judge_drive_overlaps` (`elaboration/digital/drive_overlaps.rs`) | 88 % genflops | `StructureLowering::lower_body_under_substitution` | each drive site of a deferred carrier is compared with every site of the carrier before it: one array signal handed element by element to 100 000 children is 5 * 10^9 comparisons | T14 |
| 3 | `IdCheck::instance_family` (`piperine-ir/src/model/check/ids.rs`) | 10.9 % flops, 5.4 % chain, 14.6 % pipeline, 7.7 % genflops, 11.4 % aliasflops | `IdCheck::instances`, `Ir::check`, run by the elaborator on the IR it built (`Elaboration::well_formed`) | `parent.children.iter().any(..)`: each instance is searched among its parent's children; the top has 100 000 | T14 |
| - | `SourceParser::parse` (the parser's closure, `Token::eq` under it) | 8.9 % flops, 10 % pipeline | `Design::add_file` | none: the load stage is linear (the table above) | none |

Below 3 % in every case, not named: `ModuleTyping::check_handle_uses` (1.2 % to 2.6 %), `Named::get` of the
resolver's scopes (2.6 % chain), the clones of `CheckedType` and `DeclarationData` (under 1.5 %), `Design::leaf_owner`
(not sampled). The alias chain of a placement (`aliasflops`) holds no sample of its own: `Design::alias_module` is
not over 0.5 %.

## The checker running twice (spec A9)

The check stage runs `Types::check_model` and the elaborate stage runs `Types::check` of the top again: the two hold
18.6 % and 43.0 % of flops100000, and every super-linear sample in them is site 1, which both reach through
`ModuleTyping::module_of`. Without site 1 each is a linear pass. The rule of FS-P5 AC 4 names a function over 3 %
whose share grew from the 10 000 profile; the share of a second linear pass does not grow with the size (it is a
constant factor of about two on the check). The double check is therefore **not named**: T13 closes site 1 and does
not merge the two checks (the risk A9 weighs, the order of the diagnostics, is not taken for a constant factor). If
the gate of T15 fails on the check stage after T13, the double check is the next site and goes to the user with the
figures.

## What this names

- T13: site 1 (one family of scans of the drive book, `types/**`).
- T14: sites 2 and 3 (the drive overlaps of the elaborator and the family check of the IR it runs). Two unrelated
  lookups: one task, no new task.
