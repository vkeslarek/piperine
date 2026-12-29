# Findings of the lane `resolution` (T12 to T14)

T12 to T14 were written without cargo, then compiled; `cargo test -p piperine-project --test project` passes. The behaviours of libgit2 below were first tried with a C program over the libgit2 1.9.4 the workspace links.

## Faults found

1. **A moved tag was never followed (fixed, `git.rs`).** A fetch with automatic tags leaves a tag the cached repository already has, forced refspec or not, so `update` of a `tag` dependency kept the old commit and reported nothing. Case: tag `v1` on the first commit, resolve, move `v1` to the second, update.
2. **Two more of the same cause (fixed, `git.rs`).** A branch deleted upstream kept its last commit instead of `E0172`; a repository whose default branch became another one kept following the old. The commit of a branch, a tag and the default branch is now the one the repository has at the fetch: the asked reference is fetched into `refs/piperine/asked` of the cached repository. Pruning is not a fix: it leaves a dangling `origin/HEAD` in `db`, and the local clone of `db` then fails.
3. **Two URLs shared one cache directory (fixed, `git.rs`; older than this feature).** `https://h/a/b` and `https://h/a_b` were one directory under `target/deps`, and the second was silently resolved in the first one's repository. The name is now the readable URL and the SHA-1 of the whole normalized URL (`GitCheckout::cache_name`). **A cache directory of the old name is not used any more**: the first resolution fetches again, so an `--offline` run right after the upgrade is refused until one run has had the network, and the old directory stays until `piperine clean`.
4. **`git2` panics when it lists a reference name that is not UTF-8 (avoided, `git.rs`).** No name but the asked one is read as text. A manifest is UTF-8, so such a name cannot be asked for; a default branch with one works.

## PARA REVISÃO

- `--locked` compares what the lockfile says (name, version, source and commit of each entry), not its text: another order, a comment or CRLF line ends pass, and the file stays as it is (decided by the coordinator; rule 2 (b) of design §1 compares the rendered text).
- `--locked` alone may fetch a recorded commit that is not checked out; only `--offline` forbids the network.
- `--offline` with an update is `E0172` "is to be updated and `--offline` forbids fetching it": the design's text, "is not in the lockfile", would be false there. A `rev` is refused too, though its commit cannot move.
- With both switches and no lockfile entry the refusal is that of `--locked` (`E0176`).
- `lock_changes` does not report an entry whose recorded version alone changed: `LockChange` holds commits only.
- The text of `E0172` for a missing branch or tag is now "the repository has no `refs/heads/<b>`"; the code and the span are the same.
- `design.md` says `sync_and_checkout` is unchanged. Its signature is; the choice of the commit is not (faults 1 and 2).

## Not covered

- A path that is reached only when git fails half-way (a cached repository that holds the commit but not its files).
