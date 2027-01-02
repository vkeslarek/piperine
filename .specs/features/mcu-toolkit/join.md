# The join of the toolkit with 0.5.1

`v060/mcu-toolkit` is `main` b064c8bd1 (v0.5.1) with `mcu/join` b63ed4b70 merged in. Git gave 15 conflicted paths.

## Conflicts, and which side holds

| Group | Paths | Holds |
| --- | --- | --- |
| The crate `piperine-mcu` | `Cargo.toml`, `reaction.rs`, `tick.rs`, `channels.rs` (deleted there, changed here), three device tests | the toolkit's code; main's rules are written into it: a time in a message is `Seconds`, the bench binds with `discrete_alone` |
| Fixtures and test roots | `firmwares.rs`, `session/main.rs`, `inventory_guard.rs` | the toolkit's spinner (it sleeps, so it holds no core, which is what main's change was for); both lists; the toolkit's Book counts |
| Spec | `index.md`, `part_vii_stdlib.md` | the toolkit's text, without its review marks: main keeps none in `docs/spec/` (`para-revisao.md`) |
| Records | `uncited_tests.tsv`, `test_only_items.tsv`, `Cargo.lock` | both |

No MD number clashed. One L number did: the branch added L126, which `main` had given to another gap since; the
toolkit's is now L128 (L127 is taken on `book-excellence/join`). `CLAUDE.md` did not change on the branch.

## What 0.5.1 made wrong, or a decision since

- Messages of the toolkit wrote times as `1e-6 s`: now `1 us`, as 0.5.0 writes every time.
- The three new crates had no `license`.
- **ESP32** (the user, 2026-12-25: nothing of Espressif in `std` or the crates): the branch still had
  `piperine-embedded-esp32`, `std::mcu::esp32`, §22.15.8 and the ESP32 targets of the bench supply and the conformance
  suite. They left in this lane, in commits after the merge (map for a plugin: `../esp32-simulator/idea.md`). With them:
  `piperine-mcu size` takes `--limits <file>`, not `--chip <name>`; the bench supply runs on `GenericPackage` (its
  divider on GPIO4); the conformance fixture states its own chip. The Book is not rewritten (below).
- Times in the expected messages of two tests and of the new Book: `t = 1e-3 s` is now `t = 1 ms`.
- A generic parameter named `S` in `sketch.rs` broke the guard of member paths; renamed `Program`.
- The device ABI, the transpiler's key and the linking without `cc` ask nothing of the toolkit: it compiles unchanged, and a
  firmware is a library its author builds with `cargo`.
- `CLAUDE.md` describes the `no_std` form of `piperine-mcu`, which the toolkit replaces with `piperine-embedded`.

## Tasks, from the code

Every check of `tasks.md` names a test in the tree (one check is a command). Five (C87, C88, C89, C92, C107) had been the
ESP32's and named nothing after it left: each now states its general half and names the test that holds it.

| Phase | Done | Open |
| --- | --- | --- |
| 1, the contract (T1 to T9) | 9 / 9 | |
| 2, the lanes (T10 to T64) | 55 / 55 | T57 to T59 were the ESP32's and left |
| 3, merge and measure (T65 to T67) | 3 / 3 | |
| 5, documents (T69 to T72) | 2 / 4 | T70: the marks wait for the user; T72: the rows of `CLAUDE.md` |
| 6, close (T73 to T75) | 0 / 3 | verification, gate, the user's review |
| **All** | **69 / 74** | phase 4 (defects) has no task |

## The Book: what no longer holds (Fable writes it)

**True now, for every item below:** no support crate, no `std` package and no program of any real part ships
(`piperine-embedded-esp32`, `std::mcu::esp32`, `examples/bench_supply/esp32`, `cargo +esp`, `espflash` are gone). A chip
other than the generic one is a `ChipDescription` written in the user's own crate (`ChipDescription::generic(..)` with
fields changed, or whole) and a module of the user's own `.msl` that places `std::mcu::Mcu`. The decision asks for a second
made-up chip in chapter 33 in the ESP32's place.

### New Book, chapters 29 and 33 (`origin/book-excellence/fast-live`)

Sentences of chapter 29 (`mcu-first`):
- "In chapter 33 one firmware gets two targets: the generic chip and the description of an ESP32 module, a widely used family of microcontrollers."
- "A real chip is a package module of its own with the numbers of its datasheet: std::mcu::esp32 has the first one, and chapter 33 places it."
  Now: `std` has none.

Sentences of chapter 33 (`mcu-targets`):
- "The module is an ESP32-WROOM-32E."
- "Its description is in the crate piperine-embedded-esp32, which is constant data and builds anywhere."
- "The target names it, and chooses pins that the module really has:"
- "benches/wroom.msl is benches/chip.msl with these lines in the place of their counterparts:"
- "Esp32Wroom32E is the generic chip with this module's numbers and the names of its pins: there is a gpio34 and no gpio20, as on the part."
- "The source of std::mcu::esp32 says, number by number, which come from the module's datasheets and which are placeholders."
- "Link the module's firmware into the bench of the generic chip, by writing libregulator_wroom.so in the link of benches/chip.msl:"
- "Does the loop hold on the module?", "So this run does not say that the module is too slow for the loop."
- "That is the number to bring back from the bench: the time of one pass of this loop on the module, [...]"
- "The module clocks its timers at 80 MHz, so a period has 160 counts where the generic chip had 200, [...]"
- "The module has memory limits, so the table of chapter 32 has its last two columns:"
- "Suppose the measurement says a call takes 100 ns on the module."
- "In regulator-wroom, keep the module's description and replace only its cost table, [...] ChipDescription { costs: CostTable::uniform(100), ..ESP32_WROOM_32E }."
- "The answer to "does the loop hold on the module" is therefore one measurement away, and you know which."

### This branch's Book, chapter 44 (`docs/book/content.html`)

Listings: `mcu-targets#2` (`boards.rs` names the ESP32; now `ChipDescription::GENERIC`, `vout` on pin 4), `#4`
(`sim/src/lib.rs`, same), `#5` (the program for the chip: gone), `#6` (`board.msl`: now `GenericPackage`, `GenericPins`,
GPIO4), `#9` and `mcu-time#11` (limits lines: the generic chip claims no limit), `#10` (`cargo +esp`, `espflash`), and the
`piperine-mcu size ... --chip ESP32-WROOM-32E` line (now `size <elf> --limits <file>`, a file of `name`, `flash_bytes`,
`ram_bytes` that the chip's author writes). Also chapter 41's paragraph on `ProvidesBreakInput` ("The support crate of the
ESP32 does not give it [...]"). Their rows are `shown` under L128; the run of the example is still held, on the generic chip.

Sentences:
- "By the end of this chapter you know how to lay out a project whose one firmware is built for the simulator and for a real chip, you have read a complete example, a bench supply on an ESP32, [...]"
- "This chapter builds one project that answers yes by construction: there is one firmware crate, and both targets compile it."
- "Not claimed: the chip half", "The ESP32 half has never been compiled or run here: [...]", "It was written from the published sources of the ESP32's Rust library, [...]"
- "Why separate packages for the two targets, and not one with a switch?", "The two targets"
- "Here they are in one constant, built from the description of the module that is on the board:"
- "The ESP32 cannot, and a firmware that must build for it cannot ask."
- "So it has that module's pins and converters, and refuses what the module refuses: [...]"
- "Esp32 is the other type that takes the place of C.", "It comes from a support crate, piperine-embedded-esp32, [...]"
- "The package Esp32Wroom32E carries the module's numbers: [...]"
- "+esp selects the Rust toolchain for this processor family, [...]", "espflash writes the program into the module over USB [...]"
- "It reads the sections of the program as built for the chip and holds them against the limits of the module: 4 MB of flash and 520 kB of RAM."
- "The exact number comes from piperine-mcu size on the real build." (holds with `--limits`)
- "The ESP32 half.", "The support crate's chip side, [...]", "The numbers of the module.", "Some params of the ESP32 package are from its datasheet and some are provisional, [...]"

### The memory table (chapters 39, 40, 42, 43, 44 of `docs/book/content.html`)

**True now:** there is no estimate. A record of the stream `limits` is written only for a memory the chip's description
limits, and holds `host` (bytes of this computer's build), `limit`, `resource` and `state` (`host bytes (debug|release)`,
`not measured`, `no symbols`). The generic chip limits no memory, so a run on it writes no such record, and the output
blocks of the generic chip no longer show one. The table of `piperine-mcu limits` has the columns instance, memory, host,
limit, margin, state.

Sentences:
- ch. 39: "The four lines before the table are records of the stream `limits`, which every run with a firmware writes at its start: what the firmware takes of the chip's memory, as an estimate. Chapter 43 reads them. Skip them until then." (no such lines)
- ch. 40: "(The extra `limits` line at 1.5 µs is the stack: it grew when the firmware first printed. Chapter 43.)"
- ch. 42: "The four `limits` lines are written again, [...]" (after the watchdog reset)
- ch. 43: "You have seen its lines at the head of every run of this part. These four are from the bench supply of chapter 44, on the description of a real module:" and the block under it (`supply_8_1_9`, with `estimated=0`)
- ch. 43: "Each line is one memory: [...], the estimate for the chip (0 here: there is none yet, as the state says), and the chip's limit (0 where the description gives none). [...]"
- ch. 43: the block `data-expected="not-run"` (the column `estimate`, "Estimates from the host's build")
- ch. 43: "Read the first line of that table twice. These are **estimates**, and rough ones:", "To turn host bytes into chip bytes takes a factor per processor family, [...]", "Some limits are not estimates. [...]"
- ch. 44: "**Memory.** The table of limits is an estimate from your computer's build, not calibrated for any chip. [...]"

### The run of the bench supply (chapter 44)

The test no longer runs 30 ms (447 s in release, see `step-cost.md`). It runs 3.5 ms with `--fast-step 1e-6` and holds
that the output reaches 98 % of 6.4 V before 3 ms and stays within 2 % from 3.2 ms. The Book's claims about its telemetry line and the transaction times of
the sensor are rows of `prose`; what the firmware does there is held by `mcu_chip::the_bench_supply_reads_its_sensor_and_reports`,
which builds the part of the board that reports, without the power stage. The board has no break input: a claim that
named one was wrong. The break input itself is held by `mcu_modulators`, the device tests of `piperine-mcu` and the run
of chapter 30. The chapter's command, `--stop 30e-3`, is unchanged and takes minutes.

## The new Book's 124 blocks against the joined code

Checked: every Rust block of the five chapters compiled against the joined crates (ESP32 ones left out), every complete
board elaborated, the block text searched for what was removed. Text outputs were **not** re-run.

| Blocks | What the joined code does not do |
| --- | --- |
| `mcu-first#8`, `mcu-buses#12`, `mcu-time#27` (Rust hosts) | do not compile: since 0.5 `RequestOverrides::params` takes `HostValue`, not `f64`; write `HostValue::Real(ohms)` |
| `mcu-time#19`, `#21` | print `t = 1e-3 s`; now `t = 1 ms` |
| `mcu-targets#2` to `#8`, `#10`, `#14` to `#18` | the ESP32 module: its crate, package, tree, runs and limits |
| the rest | nothing found |
