# CLI Packages: baseline of phase 1

Head before T1: `cadc777b8` (branch `feature/cli-packages`, worktree `/home/keslarek/Git/piperine-plan-cli`).

## The three dependencies

Read from `~/.cargo/registry/src/*/<crate>/Cargo.toml`; each `.crate` file is in `~/.cargo/registry/cache`.

| Crate | Version | Licence | Registry file | Used by |
| ----- | ------- | ------- | ------------- | ------- |
| `toml_edit` | 0.25.21+spec-1.1.0 | MIT OR Apache-2.0 | `toml_edit-0.25.21+spec-1.1.0.crate` | `piperine-project` |
| `flate2` | 1.1.11 | MIT OR Apache-2.0 | `flate2-1.1.11.crate` | `piperine-cli` (already in `Cargo.lock`) |
| `crc32fast` | 1.5.6 | MIT OR Apache-2.0 | `crc32fast-1.5.6.crate` | `piperine-cli` (already in `Cargo.lock`) |

`toml_edit` asks for `toml_datetime` 1.1.3, `toml_parser` 1.1.7, `toml_writer` 1.2.0, `winnow` 1.0 and `indexmap` 2.13 or later: each is in the cache
(`toml_datetime-1.1.3+spec-1.1.0`, `toml_parser-1.1.7+spec-1.1.0`, `toml_writer-1.2.0+spec-1.1.0`, `winnow-1.0.3`, `indexmap-2.14.0`).
The fallback of the plan, `toml_edit` 0.22.27, is in the cache too.

## Names of the plan against the tree

`Locate::package`, `Select::runs`, `Warnings`, `RunCommand::{discover, write_result, replace, announce}`, `InfoCommand`, `BatchCommand::plot`,
`Batch::refuse_single_files`, `RUN_KEYS`, `Table::{plotted, expanded}`, `Plot::family`, `Resolver`, `ResolverWalk::checkout`,
`Resolver::write_lockfile`, `Lockfile::{load, render}`, `GitCheckout::sync_and_checkout`, `Session::{spec, probes, table, state, set, run,
continue_to, read, metadata, open_announced, plot}`: all present under those names. `Session::set` takes a third argument, the time (`At`):
the shell of T37 passes `At::Now`.
