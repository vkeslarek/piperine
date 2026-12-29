# Findings of conformance, sorted

One entry per finding of the lanes and of the build. A finding is one of four kinds: a **wrong case** (the case misread the rule), a **defect** (the toolchain
contradicts the rule), a **later form** (another feature owns it, with its row in `GAPS.md`), or a **text** (the specification contradicts itself or is silent;
these are in `for-the-user.md`, and none is in `GAPS.md`).

The numbers are those of the fix queue, 1 to 94. "Seen at" names the lane's file of this folder that holds the program, the rule and both behaviours, or the case
or test that does. "Repaired by" is a commit; "join" means it is in the tree this file was written on (`conformance/join` with `all-join` 90b7ab6aa), and the case or
test named beside it is what shows the repair. The state of every row is of 2026-12-24.

## 1. Silent wrong values

| # | Rule | What was wrong | Seen at | Crate | Repaired by |
| --- | --- | --- | --- | --- | --- |
| 1 | §3.2.17 | named arguments ran in parameter order | `values-2.md`; `values_2/s32_parameters.msl` | language | db29b3246, join |
| 2 | §12.1.2, §15 S2 | a settle phase that commits twice to a level gave the solve the first commit | `execution.md` EX-2; `execution/15-one-level.msl` | digital-solver | d52546a09, join |
| 2 | §15 rule 3 | a fused unit ordered commits by statement before reaction (EX-3), seen also as a printed `let` that changes a carrier (EX-6) | `execution.md`; `execution/15-one-level-clocked.msl` | transpile | 68d32f4ae, join |
| 3, 23, 23b | §5.2.3, §5.2.6 | the initial value of an `out` port was lost: under a type with a `Default`, under `Option`, at an element | `oracles.md` 1, `galleries.md` 1, `carriers.md` 0; `carriers/element_handed_to_an_out_port.msl` | language | 848ff5843, join |
| 9a | §17.2 rule 2 | what the host prints decided the time points `settle` sees | `execution.md` EX-1; `execution/17-landings.msl` | solver | 08edc65ed, join |
| 9b | §13 rule 5, §17.3 rule 5 | a crossing under a false guard was located | `execution.md` EX-4; `execution/17-false-guard.msl` | solver | 3f204743c, join |
| 10.1 | §7 rule 8 | a bundle literal with a missing field was accepted | `carriers.md` 1; `carriers/literal_with_a_missing_field.msl` | language | f8a36e5b4, join |
| 11a | §3.9.6 | an `f64` constant that holds a NaN lost its sign bit in the run | `generated.md` | transpile | 70d7f288c, join |
| 16 | §5.1.8, §8.2 | a sub-array at an `out` port, driven element by element, wrote another row | queue 16 | plan | 2c8da83fc, join |
| 20 | §1.6.8, §1.6.13 | an or-pattern bound the names of its last alternative | `values-1.md` 0; `values_1/1.6-or-patterns-bind.msl` | language | 351e2a11d, join |
| 29 | §14.3 | an explicit node in `ac` and `noise` gave its operating value and no phasor | queue 29 | solver | 2d8ce1bed, join |
| 30, 34 | §13 rule 4 | an `at` time that reads a param or an element was not armed again | `reactions` tests named `a_set_of_a_param_the_time_reads_arms_the_timer_again` and beside it | plan | 15b333581, join |
| 43 | §11 rule 12 | a loop restarted by `continue` was unrolled as if it ran once: a stimulus of 1 for 3 | `each_pass_of_a_counted_loop_adds_its_stimulus_and_caps_the_step` | language | f08017ec7, join |
| 47 | §16.3 | `tf` and `pz` took their matrix at a limiter's seed; `pz` left out roots above 1e9 rad/s | `the_transfer_function_of_a_limited_junction_is_the_slope_of_its_operating_points` and the two beside it | solver | 8ef07c13e, 9aaff171a, 8bd22d3a6, join |
| 48 | §11 rule 1 | the flow a placed child contributes read 0 in a reaction of the parent | `a_reaction_reads_the_flow_a_placed_child_contributes` | language | 15950ac17, join |

## 2. Loud defects, repaired in the join

| # | Rule | What was wrong | Seen at | Crate | Repaired by |
| --- | --- | --- | --- | --- | --- |
| 4 | §3.2.17 | an argument with an effect ran twice when the function returns an `Option`; `main` alone | queue 4 | language | `main`: c622debfe |
| 5 | §3 rule 7, §3.2.18, §3.8.6 | `E0180` where the rule gives `E0112`, `E0187` (its third part, `E0161`, is a text: section 5) | `values-2.md` | language | cbe14c459 |
| 6 | §3.8.3, §3.9.5, §3.9.7 | errors of a declaration nothing reads were not reported; `E0161` said its reason twice | `values-2.md`, `values-1.md` 4 | language | cbe14c459 |
| 7 | §22.1.8, §22.2.8 to §22.2.12 | F1 to F7 of the library lane: `slew`, `idt`, `zi_nd`, inference, a bare `None`, `W0501`, `since` of a node | `library-1.md` | language (`std`, types, elaboration) | cbe14c459, 8812dc20b |
| 8 | §1.1.2, §2, §1 rule 11 | `i1::MIN` and `MAX`, `encode` of arrays and tuples, an unread constant that panics | `values-1.md` | language | cbe14c459, 8812dc20b |
| 9c | §17.3 rule 3 | `cross` of a potential that reads no unknown: refused by `rustc` | `execution.md` EX-5 | transpile | df3173f57 |
| 10.2 to 10.6 | §7 rules 10 and 11, §5.1.8, §5.1.11, §5.3.12 | bundle arrays with an initial value, the table of a huge array, the code of a false `where`, a spurious `E0187` | `carriers.md` | language, api | f8a36e5b4 |
| 11b | §1.5.9 | a range index on an array literal: `P0004` | `generated.md` | language | f8a36e5b4 |
| 12 | H.10 rule 5, H.7 rule 3 | the path form of an operator on numbers, a negation with another `Out`, the code of `rev` | `appendices.md` | language | cbe14c459, 713b9bc96 |
| 13 | §8.2, §16 | a scalar port did not take an element of an array net through a module between; `E0503` named one of two nodes with no DC path, and on this tree a design of two capacitors names both | `galleries-t42.md` 1, 3 | plan | 8f3b47d2d |
| 14, 19 | B.2.1 | 37 of 558 programs of the positions disagreed with their row | `generated.md` | language | 6845d00f3, 53ce87867, 11d0febd3 |
| 15, 21 | §8.2.24, §8.2.14, §8.1.2, §8.1.16 | signals under a generation `if`, a pattern on a placement, two positions | `structure.md` | language | ae6024796 |
| 16 | §8.2.3 | definitions chained through elements across instances refused as a loop | queue 16 | plan | 8f3b47d2d |
| 17 | §1.5 | a method on a suffixed literal: `E0689` of `rustc` | queue 17 | transpile | f0175419e |
| 18 | H.8 rules 2 and 3 | a derive gave another code than the written `impl` | `appendices.md`, review C | language | cbe14c459 |
| 22 | A.6 | one mistake reported twice | `values-1.md`, `structure.md` | language | 53ce87867 |
| 24 | §21, A.4 rule 2 | the host's metadata had no doc comment | `appendices.md`, review C | api | 524fbf893 |
| 25 | §14.3, Part VIII | the default selection of an `ac` run took a carrier and was refused | `behavior.md`, first section | api | 279b4d34b |
| 26 | §5.3.12, §5.1.11 | the remaining codes of 10 | `carriers.md` 5, 6 | language | 53ce87867 |
| 27 | §22.1.7 | `every(t0, 0.0)` never went quiet | `library-1.md` F8 | language (`std`) | 279b4d34b |
| 28, 28b | §8.4.5, §8.4.8, §8.6.4, §8.3.11 | six faults of templates | `structure.md` | language | 252684986, 1b7201b7b |
| 32, 33 | §11 rules 4 and 20 | an `emit` under a condition on `now()`; the flow of a branch with no contribution | `behavior.md` | transpile, plan | c767a0089 |
| 35 | H.10 rule 1 | `3 & l` with `l: Logic<4>` | queue 35 | language | 593ad2349 |
| 37, 40, 41 | §13 rule 22 | an event or an operator of a child read by its parent: `P0004` | `behavior.md` | language, plan | 1e79274f9, 84fde3ebc |
| 38, 39, 44, 45 | §11 rule 1, §14.7.2a | flows a module contributes itself, intrinsics in loop conditions, a named `limit` in a loop | queue 38 to 45 | language, plan | 128f0aa95, 15950ac17 |
| 42 | §17.2 | a printed `let` of a digital module gave 105 time points for 2 | queue 42 | solver | 84fde3ebc |
| 46 | none | 580 tests of the trunk with no verdict row | queue 46 | (documents) | the rows, e69bc3576 |
| 49 | §3.8 | `check` never ended on a generic recursion whose type doubles | `a_type_has_at_most_65536_parts` | language | b42970ded, 211389154 |
| 50 | §3.8 | a deep chain of instances overflowed the stack | queue 50 | language | 129255d5a |
| 51 | §21 | a printed port of a child: "changed without a change reaching the recorder" | `a_printed_port_of_a_child_holds_its_net`; cases of `carriers` | api | 75416c9ef |
| 52 | §3.7 | a generic with `T: Default` over a struct with a written `Default`: `P0004` | `a_carrier_of_a_type_parameter_starts_at_the_default_of_the_type_given` | language | eb709a66c |
| 53, 54 | §5.1.8, §7 rule 10 | rows of a nested array driven by placements of a loop; the default of a field in an array of bundles | queue 53, 54 | plan, language | 23df1aa29 |
| 55, 60 | §3.7.8, §3.8.7 | an open type had no `Repr`; `Bit<T>` was not learnt from a carrier | tests of `elab_structure` | language | 266de26c3, c009d692e |
| 56, 58, 59 | §1.6.11, §1.6.13 | patterns of a module-body `let` | `values_1/1.6-or-patterns-bind.msl` | language | c116f60d1, 2b825e81a, 028d89639 |
| 62, 66, 67, 68, 73 | §8.2.9, §7 rule 8, §5.3 | expressions, arrays and bundle literals at the ports of a generic module and of an operator | tests of `elab_structure` | language | c007ddf62, 67a26062f, 599cb969c, f7612d26f |
| 64, 65 | H.7, B.2.1 row 2 | `fold` with another expected type; a width over a float param | `generated_library`, `generated_grammar` | language | 1df591b5e, 28361eaba |

## 3. Defects that are open in this tree

Each has an owner; the last cell says what is repaired. T61 to T63 hold these; no task has 15, so none is split. "`all-join`" is 63da8bd43, which this tree holds.

| # | Rule | What is wrong | Crate | Task | Owner and state |
| --- | --- | --- | --- | --- | --- |
| 72 | §16.3 | **silent**, from the host alone: a transient with no analog unknown keeps one point, labelled 0, that holds the values at the stop | solver | T62 | repaired, f731c7881, in `all-join` |
| 70 | §11 rule 12 | **silent**: a stimulus in a loop counts 6 for 3; loud beside it, `r.z.read.N` `E0242` | elaboration | T62 | repaired, `sc-nodes-late` b0f9e1c1e, in `all-join` |
| 69 | C.2.1 | an instantiation chain that doubles takes 6 GB before its `E0106`; two tests of its family | elaboration | T62 | repaired, `sc-nodes-late` b0f9e1c1e, in `all-join` |
| 71 | §21 | a `let` observed over time has two rows from a session | api | T63 | repaired, `sc-nodes-late` b0f9e1c1e, in `all-join` |
| 63 | §21 | low: printing an explicit signal adds an iterate to the traces of its module | solver | T62 | repaired, 584c6c817, in `all-join` |
| 74 | §7 rule 10 | the default of a bundle field over a const generic: `P0004` | elaboration | T62 | repaired, bb46ea42d, in `all-join`; confirmed on f2dceab50 |
| 76, 77 | §3.8, §7 | wrong generic arguments of a bundle accepted in silence; a param as a bare const argument inside a type refused | types, pom | T61 | repaired, a87663830, in `all-join`; confirmed on f2dceab50 |
| 79 | §3.8 | a width over a param is not equal to its number at a connection (`E0251`) | types | T61 | repaired, 826d70776, in `all-join`; confirmed on f2dceab50 |
| 75 | §1.6.11 | `let ((one, _) \| (_, one)) = (g, 7.0)`: a false `E0184` | types | T61 | repaired, 5fb4a9741, in `all-join`; seen on this tree: `let g = 2.0; let ((one, _) \| (_, one)) = (g, 7.0);` |
| 78 | §8.1.2 | a length read through a body `let` of a template instance's param: `E0188` | types, elaboration | T61 | repaired, 6a66354b9, in `all-join`; on this tree `let c = cell(a); let count = c.n; signal bus: [Bit; count] = [false; count];` is accepted, and `for k in 0..count { bus[k] = true; }` beside it is `E0321` |
| 57 | C.2.1 | low: a design of 4096 elements ends in `rustc` under a limit of 4 GB; to be measured | transpile | T62 | the coordinator |
| 80 | C.2 | a missing proof and no defect: `sp` has no byte golden | (tests) | T63 | written, 0f8b7cbea, in `all-join` |
| 81 | §21, A.4 rule 2 | the metadata names every `let` of the top as the top, and does not list the doc comment of an `analog` `let` | api | T63 | repaired, 1868cb892, in `all-join`; half confirmed on f2dceab50: `info` lists `Top.load.through`; no command prints the documentation, `metadata::each_let_is_documented_under_its_own_name` holds it |
| 82 | none | a panic of the compiler while it copies what a closure captures; on `sc-fix-round` bac1ad416 | elaboration | T62 | repaired, b3be7c23f, in `all-join`; confirmed on f2dceab50 |
| 83 | §3.8.7 | `w.zz()` through a bound that fixes the parameter is accepted; `E0181` is due | types | T61 | repaired, 39b61ad69, in `all-join`; confirmed on f2dceab50 |
| 84 | §8.4 | `ones::<{ c.n }>()` over an `f64` or `bool` item of a template: `P0004` where a refusal is due | types | T61 | repaired, 84d7f3100, in `all-join`; confirmed on f2dceab50 |
| 85 | §7 rule 10 | **silent**: the default of a bundle field loses to the port's in an array of bundles, 3 for 9 | elaboration | T62 | repaired, 96678d886, in `all-join`; the text is question 61 of the amendments page; confirmed on f2dceab50 |
| 86 | none | speed: `check` of `scale/compact.msl` takes 74 s of CPU time | types | T61 | written, e53a44111, in `all-join`; the time was not measured again on this tree |
| 87 | §14 | **silent**, for callers of the solver crate alone: a temperature the host sets before the first analysis is lost | solver | T62 | repaired, 0ec401728, in `all-join`; not confirmed by a program: no command reaches it, `temperature::a_temperature_set_before_the_first_analysis_is_the_one_it_runs_at` holds it |
| 88 | §23.1 | a sweep of one leaf of a composite param (`Top.m.p.1`) is `E0801` | api | T63 | written, 3bac034a8, in `all-join`; confirmed on f2dceab50 for an axis of a batch (`--sweeps`) alone: a `dc` run with `--sweep Top.m.p.0` is still `E0801`, with no owner yet |
| 89 | §14.2.3, §11 rule 12 | a `ddx` through a closure that wraps itself is `E0459`; a loop does not end at v = 0 | elaboration | T62 | written, `sc-behavior-reds` a716f1869, in `all-join` |
| 90 | §7 rule 8 | perhaps **silent**: an `out` array field of a bundle literal that is given a whole array is not handed over | elaboration | T62 | repaired, 022b3c5c7, in `all-join`; it is 96; confirmed on f2dceab50 (cases `whole_array_of_a_literal_with_two_drivers`, `bundle_rules`) |
| 91 | §3.8, §7 | the arguments of a named bundle are not compared through an `Fn` bound | types | T61 | repaired, 022b3c5c7, in `all-join`; confirmed on f2dceab50 |
| 92 | §3.8 | a width over a generation index at a connection is `E0251` | types | T61 | repaired, 794bb779e, in `all-join`; confirmed on f2dceab50 |
| 93 | §7 rule 8 | `Via(Pipe { q: row[0] })` is `E0188` | types | T61 | repaired, 022b3c5c7, in `all-join`; confirmed on f2dceab50 |
| 94 | §14.2.3 | **silent**: `v(a) +> ddx(v(held.w) + v(g), v(g))`, where the instance gives `v(w) +> 2.0 * v(p)`, is 1, as the rule says of a signal of an instance; it was 3 when the block has `v(e) +> 2.0 * v(g); v(f) +> ddx(v(e), v(g));`, with `e` an explicit signal, and the run prints `e` (an `op` run with no `--print` prints it): what is printed changes the value. It was the red of `behavior/section_14.msl`, check `14.2.3 instance` | elaboration | T62 | repaired, 584c6c817, in `all-join`: a printed signal is no unknown any more, and the value is 1 for each choice of `--print`; the table of the signals a copy may compute (`contributed_signals.rs`) holds signal-flow nodes alone since 310eec14e |
| 95 | §6 rule 19 | **silent omission**, `main` too: a node whose potential is the constant 0 cannot be printed (`E0801`), and the default table leaves it out | elaboration, api | T62 | repaired, 0b064a211, in `all-join-round-3` |
| 96 | §7 rule 8 | **silent**, `main` too: a whole array at an `out` field of a bundle literal is not handed over, and two drivers of it are accepted | elaboration | T62 | repaired, 022b3c5c7, in `all-join`; held by `carriers/whole_array_of_a_literal_with_two_drivers.msl` |
| 97 | §8.2.8 | a member of a result that hides a `pub` item of another type is checked with the type of the item: `m.level + 1u8` is `E0180`, a drive is `E0337`, and `m.level + 1.0` is an internal error (an ill-formed IR); with one type for both it is right | types | none | the coordinator: no lane has it; the case `structure/member_of_another_type_than_the_item_accept.msl` is red until the repair |

"Confirmed on f2dceab50" is a run of the finding's program with the `piperine` of that commit: `piperine check` for a code, and `piperine run --all-checks` with a `require`
that says the value where the finding is about one. The programs and the commands are in the queue file, under "Confirmation of the repaired findings".

## 4. Forms a later feature owns

| # | Form | `GAPS.md` | Owner |
| --- | --- | --- | --- |
| structure 8.5.13 | `extern "osdi"` | L33 | `foreign-models` |
| library 23.3/4h | the periodic small-signal response of a commit | V16 | `periodic-small-signal` |
| 61 | a param read in the value of another placement's param counts as structural: a sweep or a `set` of it is `E0803` | L126 | `live-param-defaults` |

L122, L123 and L125 are refusals the queue also met (39, 43, 48). Their rows name the user as owner, and their questions are 6 to 8 of `for-the-user.md`.

## 5. The failures of the build (T58)

| Pass | Cases that hold | Other tests that pass |
| --- | --- | --- |
| `all-join` bd17b0fcd | 754 of 769 | not run |
| `all-join` 202e6d902 | 756 of 769 | 135 of 139 |
| `all-join` ddbb2ca2f | 765 of 769 | 135 of 139 |
| `all-join` 90b7ab6aa | 765 of 769 | 137 of 139 |

The pass on 90b7ab6aa is also the cold run of T59: the whole target from an empty compile cache, 148 tests, 24 min 1 s of wall time beside other builds,
2 344 s of CPU time, 1.5 GB in the largest process, 1.8 GB of cache. The warm run after it gives the same failures in 12 min 54 s, 795 s of it user time. The Verilator records made anew (5.032) are byte-equal to the committed ones, and the twins
`diode_iv` and `tran_rc` pass with their headers.

That run built 198 designs: the 109 run cases, the 8 of expressions, and 81 of the gallery tests, the twins, `unsettled` and the planted cases. CONF-19 AC 2 is amended to
200 over all of them (PARA REVISÃO there), and `SuiteDesigns` counts each design where it is compiled.

Every case or test that failed on one of them, with its entry:

| Case or test | Entry |
| --- | --- |
| `values_1/1.4-node-named-by-let.msl` | text 1, answered by 96cf2950f; green on 814efa7e5 |
| `values_2/s32_no_candidate_by_dot.msl` | text 2, answered by 2a5a56330; green on 814efa7e5 |
| `carriers/dc_sweep_keeps_an_initial_value.msl` | text 3, answered by a9513d045; green on 814efa7e5 |
| `behavior/section_14.msl`, check `14.2.3 instance` | 94, a defect; text 4 (question 53) is held by the new check `14.2.3 result` |
| `gallery_d::d5_ac_and_noise_at_a_transients_last_instant_are_singular` | text 5, decided (question 56): §16.4 rule 2 holds; now `…_have_a_response` |
| `gallery_f::loop_every_analysis_without_holds_is_singular_at_the_filter` | text 5, decided (question 56); the last instant is now `loop_small_signal_at_a_transients_last_instant_has_a_solution` |
| `structure/item_of_a_taken_arm_accept.msl`, `item_of_an_untaken_arm_refused.msl`, `placement_name_in_a_pattern_refused.msl`, `delay_max_presence_from_a_probe_refused.msl` | 15 |
| `values_1/1.6-or-patterns-bind.msl` | 56 |
| `values_1/2-arrays.msl` | 8 |
| `library_1/since_of_a_node.msl`, `library_1/idt_probes_its_initial_condition.msl` | 7 |
| `carriers/bundle_rules.msl` | 51 |
| `library_2/inertial_22_5.msl` | 52 |
| `generated_library::every_method_has_the_signature_of_its_row` | 64 |
| `generated_grammar::every_position_admits_what_its_row_admits` | 65 |
| `appendices/b3_struct_at_head_refused.msl` | wrong case, below |

## 6. Wrong cases and faults of the suite itself

| What | Why it was wrong | Repaired by |
| --- | --- | --- |
| `b3_struct_at_head_refused` expected two `E0900` | one mistake is one diagnostic (A.6), at the place of the literal | 9aa649798, dc94588e2 |
| two claims of `behavior` named a check with a suffix | a claim names its item alone | 6b2fb2c54 |
| generated programs of the placement positions had two tops | the helper module stood unplaced | 7c7e0ce35 |
| `layout::every_constant_has_the_value_of_the_specification` | the test read a section number as the value of a constant (`abi-kit.md` 8) | the lane `abi-kit` |
| queue 31, a `cross` written in a reaction body is "never located" | misread: it is located, and `settle` reads it false by Part V §15 | withdrawn |
| queue 36, `impl Mul<G, u16> for u8` in a project | misread: §3.7.7 refuses the `impl` itself, `E0187` | withdrawn |
| every design refused by `rustc` in the first build | the embedded list of the ABI's sources lacked a new file | 315594f08 |
| `library_rules::a_drive_before_the_analysis_is_an_initial_value` drove a `bool` port with an integer | `E0802` is right: the port takes a flag | this branch |
| `library_rules::a_wait_for_a_change_makes_no_time_point` asked for the steps of the run with no wait | §23.1 W4: the solver lands on the edge, so the steps after it are its own; what the rule forbids is a `settle` there | this branch |
| `abi-check` judged §3.2 and §8.2 before the entries, so a device that aborts in `current` was not named by its function | both checks call every entry; they run last now | this branch |
| `abi-kit.md` 1, 3, 5 | rules no test showed; none was broken | closed by the lane |
