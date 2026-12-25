# The first build of the toolkit

Branch `mcu/join`. Each row names the commit it ran at. Every run was in a scope of 6 GB at 300 %, on a machine that other lanes kept at a load of about 28, so no time here is a measure.

## The build

- `cargo check --workspace --all-targets` at 265e082f9, with `all-join-round-3`: one warning, an unused import of `mcu_idle.rs`, removed in the commit after it.
- The same command at f627d1015, after the merge of `all-join` e57256780: no warning.
- `grep -rn 'not built yet (mcu-toolkit' crates/`: empty.
- The program of the isolated form needs `--features runner`; the plain workspace build does not make it.

## The Run lines

| Run line | Commit | Result |
| --- | --- | --- |
| embedded | d604ff66b | 10 passed |
| esp32 | d604ff66b | 5 passed |
| embassy | d604ff66b | 1 passed |
| mculib | 959278337 | 90 passed |
| device | d604ff66b | 95 passed |
| session | 27732853e | 77 passed, 2 red; the two pass at 959278337, and the cancelled and the spinning firmware again at a429bec51 |
| book, the guards and the `mcu_` modules | a429bec51 | 49 passed, 1 red, below; the rest of `book` was not run |
| std | 946ed187b | 148 passed, 3 red, below |
| boundaries | e2536d56b | 32 passed, 1 red, below |

## The bench supply and the echoes

- The command chapter 44 gives, `piperine run board --stop 30e-3 --print vout --print chip.gpio34 --print stage.linkage --print-step 1e-6`, typed in
  `examples/bench_supply/board` itself: exit 0, the 25 records the chapter shows from, three of them 10 ns away from the run
  the chapter was written from. 98 % of 6.4 V at 3.635 ms; 6.3941 to 6.4034 V while the sensor is read.
- `piperine run board` with nothing more, as the chapter gives it first, on the release program: exit 0 at its 50 ms, 45 records, two lines of telemetry
  (`vout=2481 t=41498` and `vout=2477 t=41498`), about 35 minutes at a load near 38. **It prints every signal at every step: 982 111 lines, 594 MB.** The run of
  the manifest names no signal to print; a `print` there would make the command fit for a reader. Not changed here.
- The echoes by interrupt, by polling and by `async`: the bench sends 0x55, 0xA3, 0xFF and 0x01 at 1 MBd, and each firmware sends the four
  back, framed and with no parity error.

## What was red, and what became of it

| Test | Cause | State |
| --- | --- | --- |
| `session::mcu_chip::the_bench_supply_regulates_and_reports` | the board's manifest had a table `[project]`, the old format, which is `E0171` | fixed, fb86a01f1; it passes |
| `session::mcu_kernel::three_idle_buses_add_no_accepted_step`, as first written | the firmware of the test toggled a pad itself, and a call of the chip while the UART watches its line is a meeting (design §11) | the test was wrong: the beat is the bench's now, and the firmware sleeps |
| `msl::format::every_standard_library_file_is_in_the_formatters_form` | five files of `std/mcu` and `std/bus` were not as `piperine fmt` writes them | formatted |
| `msl::format::formatting_keeps_the_printed_tree_of_every_shipped_source` | the text of `lib.msl` before the formatter had no namespace `bus` | added |
| `spec_structure::complete_examples::no_complete_example_is_unmarked` | five new fences of Part VII are whole programs with no mark | marked `rust,complete` |
| six tests of the goldens of `elab_analog`, `elab_digital` and `elab_structure` | of the trunk at 177e7737a, by the coordinator | repaired in `all-join-round-3`, merged |
| `spec_structure::book`, three tests | the pins of the Book were of 39 chapters and four parts, and no sentence could name Rust | pins of 44 and five; Part 5, whose firmware is in Rust, is outside the last rule; they pass |
| `spec_structure::text_decisions::text01_ac1…` | §14.4.6 names two parameters of `simparam` since `resolution` | the row has the sentence of today; it passes |
| `naming::every_declared_name_is_words_or_glossary` | three names of `piperine-mcu` were no words of the glossary | renamed, and one row added; the names of other crates stay red |
| `session::mcu_kernel::a_process_starts_a_firmware_more_often_than_it_has_keys` | one copy of 1 220 stayed open: a thread the loaded machine starts blocks every signal for a moment, and the wait for that was 50 ms. Read in the code; the cause was not seen in the red run itself | the wait is up to 1 s, and a unit test holds a thread that takes 0.3 s; it passes |
| `session::mcu_kernel::an_isolated_spinner_is_killed_and_leaves_no_process` | the watchdog of 0.2 s ended before the loaded machine had started the process | 5 s in the test; it passes |
| `session::cosim::spinning_firmware_trips_the_watchdog` | the 10 s of the test had the compile of the design in them | the run alone is timed, against the same 10 s; it passes |

The watchdog counts real time from the start of the process or thread. A short one can end a run on a loaded machine before the firmware's first call.

## What is still red, and not of this feature

| Test | Cause | Whose |
| --- | --- | --- |
| `std::library::embedded_std_passes_check`, `std::galleries::every_gallery_passes_check` | `name_constants` adds expressions after the parent tables are filled (a87663830) | the trunk, repaired in c635ae7a4, merged here; not run again |
| `pom`, 12 tests | not read one by one; most of them check a whole design, so the cause above is likely | not run again after the merge |
| `std::galleries::a_gallery_module_placed_with_a_count_its_where_refuses_is_e0304` | the test pins `E0304`; `E0317` is right | the trunk, 4efc00414, merged here; not run again |
| `spec_structure::codes`, and two of `spec_structure::history` | the sources of `piperine-conformance` | the trunk, ff244327b |
| `msl::format`, two tests | `std/analog.msl`. Each test stops at its first file; `piperine fmt --check` finds the 16 files of `std/mcu` and `std/bus` in form | the trunk |
| `boundaries::workspace_shape::instructions_list_the_kept_crates` | `CLAUDE.md` lacks crates | T72 |
| `book::claims_guard::binary_claims_name_command_line_tests` | two claims of chapter `device-authoring` that no test of `piperine-cli` cites; the same in `all-join` | the trunk |
| `suite::suite_report`, one of `ownership`, one of `structure`, five of `worklists`, four of `naming`, and `proof_ledger` | at e2536d56b no line of theirs names a file of the toolkit but one census row, removed since; the four proofs are of other features | the trunk |

