# Findings of the lane `external` (T33 to T35)

## What was run and what was not

- No cargo. `external.rs`, `list.rs`, the real `cli.rs` and `tests/commands/external.rs` were compiled with `rustc`
  against the registry's `clap_builder` and `tempfile`, with stand-ins for `piperine_api` (`Packages::root` walking
  upward) and for every other command: 6 unit tests and the 12 tests through the binary passed there. Nothing was
  compiled against the real crates.
- `piperine_root_is_the_package_found_upward` needs `Packages::root` (lane `packages`): on this branch alone it is
  red, since the stub gives no root.
- `usage::an_unknown_command_or_flag_exits_2` was not run; `frobnicate` gives exit 2, `error:` and `Usage:` through
  the same code in the stand-in build.

## PARA REVISÃO

- Outside a package `PIPERINE_ROOT` is removed from the child's environment, also when the caller's has one.
- An empty entry of `PATH` (the working directory to a shell) is skipped.
- A name with a path separator is an unknown command (exit 2).
- `--list` leaves out a `piperine-*` that a built-in command shadows (`piperine-check`), since it cannot be run by
  that name (the orchestrator's decision; the spec says "every"). The built-in lines are `<name>`, padded, and the
  command's help line.

## Faults found

None.
