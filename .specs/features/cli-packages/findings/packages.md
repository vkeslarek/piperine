# Lane `packages` (T15 to T20): findings

Written without cargo: nothing here was compiled or run.

## For the build lane

- Every test of this lane needs lanes `manifest` (T9 to T11) and `resolution` (T12 to T14): until they are merged `add` and `remove` refuse by name, `tree` is empty, and `--locked`, `--offline` and `update <name>` are refused.
- The tests of `tests/session/packages.rs` and `tests/commands/{packages,reproducible}.rs` run the `git` program (neither crate has `git2` as a dev-dependency, and the manifests are not this lane's).
- Expected of `ManifestEdit` (lane `manifest`): `add_keeps_every_comment` expects `add` to insert exactly the line `second = { path = "../second" }` after the last entry of `[dependencies]`, every other byte unchanged; the CLI tests expect the entry as `name = { git = "..", tag = ".." }`, and a new table written `[dependencies]` followed by the entry.
- Expected of the resolver (lane `resolution`): an `E0176` or `E0172` of `--locked` and `--offline` names the dependency between backticks; the `--offline` message of a commit that is not cached holds `--offline`.

## PARA REVISAO

- `add --path <dir>` reads a relative path from the working directory and writes it relative to the manifest (the orchestrator's decision, 2026-12-24; `Packages::written_source`). `Packages::add` takes the source as the manifest writes it. A `..` that crosses a symbolic link writes the directory the system reads, so the link's name is then not in the manifest.
- A name that cannot be a key is `P0010` also when the user gave it (the design names the chosen default alone). The check is `CrateGraph::add_crate`'s.
- The name of a git dependency given as `user@host:name` is what follows the `:`.
- When the manifest cannot be restored after a failed resolution, both reasons are reported.
- `Packages::root` builds the `E0170` of a directory with no manifest itself; `Project::discover_with` has the same text in `project.rs`.

## Not covered

- No test of the restore that itself fails, of a lockfile that cannot be written, or of `add --git --branch` and `--rev` through the binary with their output lines (`rev` is covered by `update_leaves_a_rev_alone`, not its line).
