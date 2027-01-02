# The join of the toolkit with 0.5.1

`v060/mcu-toolkit` is `main` b064c8bd1 (v0.5.1) with `mcu/join` b63ed4b70 merged in. Git gave 15 conflicted paths.

## Conflicts, and which side holds

| Group | Paths | Holds |
| --- | --- | --- |
| The crate `piperine-mcu` | `Cargo.toml`, `reaction.rs`, `tick.rs`, `channels.rs` (deleted there, changed here), three device tests | the toolkit's code; main's rules are written into it: a time in a message is `Seconds`, the bench binds with `discrete_alone` |
| Fixtures and test roots | `firmwares.rs`, `session/main.rs`, `inventory_guard.rs` | the toolkit's spinner (it sleeps, so it holds no core, which is what main's change was for); both lists; the toolkit's Book counts |
| Spec | `index.md`, `part_vii_stdlib.md` | the toolkit's text, without its review marks: main keeps none in `docs/spec/` (`para-revisao.md`) |
| Records | `uncited_tests.tsv`, `test_only_items.tsv`, `Cargo.lock` | both |

No MD or L number clashed (the branch added L126 alone). `CLAUDE.md` did not change on the branch.

## What 0.5.1 made wrong, or a decision since

- Messages of the toolkit wrote times as `1e-6 s`: now `1 us`, as 0.5.0 writes every time.
- The three new crates had no `license`.
- **ESP32** (the user, 2026-12-25: nothing of Espressif in `std` or the crates): the branch still had
  `piperine-embedded-esp32`, `std::mcu::esp32`, §22.15.8 and the ESP32 targets of the bench supply and the conformance
  suite. They leave in this lane. Chapters 29 and 33 of the Book and the double target of chapter 44 need Fable.
- The device ABI, the transpiler's key and the linking without `cc` ask nothing of the toolkit: it compiles unchanged, and a
  firmware is a library its author builds with `cargo`.
- `CLAUDE.md` describes the `no_std` form of `piperine-mcu`, which the toolkit replaces with `piperine-embedded`.

## Tasks, from the code

Every check of `tasks.md` names a test, and all of them are in the tree (one check is a command).

| Phase | Done | Open |
| --- | --- | --- |
| 1, the contract (T1 to T9) | 9 / 9 | |
| 2, the lanes (T10 to T64) | 55 / 55 | T57 to T59 are the ESP32's and leave |
| 3, merge and measure (T65 to T67) | 3 / 3 | |
| 5, documents (T69 to T72) | 2 / 4 | T70: the marks wait for the user; T72: the rows of `CLAUDE.md` |
| 6, close (T73 to T75) | 0 / 3 | verification, gate, the user's review |
| **All** | **69 / 74** | phase 4 (defects) has no task |
