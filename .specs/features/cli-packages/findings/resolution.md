# Findings of the lane `resolution` (T12 to T14)

Written without cargo: nothing here was compiled or run. The three behaviours of libgit2 below were tried with a C program over the libgit2 1.9.4 the workspace links.

## Faults found

1. **A moved tag was never followed (fixed, `git.rs`).** A fetch with automatic tags leaves a tag the cached repository already has, forced refspec or not, so `update` of a `tag` dependency kept the old commit and reported nothing. Case: tag `v1` on the first commit, resolve, move `v1` to the second, update.
2. **Two more of the same cause (fixed, `git.rs`).** A branch deleted upstream kept its last commit instead of `E0172`; a repository whose default branch became another one kept following the old. The commit of a branch, a tag and the default branch is now the one the repository lists at the fetch. Pruning is not a fix: it leaves a dangling `origin/HEAD` in `db`, and the local clone of `db` then fails.
3. **Two URLs can share one cache directory (not fixed, older than this feature).** `Resolver::sanitize` maps `https://h/a/b` and `https://h/a_b` to one directory under `target/deps`. The second then fetches from the first one's `origin`: with no lock entry it silently resolves in the wrong repository, and the name check catches it only when the package names differ. Read in the code, not run. A fix changes the directory's name (a hash of the URL in it).

## PARA REVISÃO

- `--locked` refuses any lockfile a resolution would write again, a comment or CRLF line ends included, because the resolver rewrites it. The message then says that only the text differs.
- `--locked` alone may fetch a recorded commit that is not checked out; only `--offline` forbids the network.
- `--offline` with an update is `E0172` "is to be updated and `--offline` forbids fetching it": the design's text, "is not in the lockfile", would be false there. A `rev` is refused too, though its commit cannot move.
- With both switches and no lockfile entry the refusal is that of `--locked` (`E0176`).
- `lock_changes` does not report an entry whose recorded version alone changed: `LockChange` holds commits only.
- The text of `E0172` for a missing branch or tag is now "the repository has no `refs/heads/<b>`"; the code and the span are the same.
- `design.md` says `sync_and_checkout` is unchanged. Its signature is; the choice of the commit is not (faults 1 and 2).

## Not covered

- A path that is reached only when git fails half-way (a cached repository that holds the commit but not its files).
- `git2` panics on a reference name that is not UTF-8 when the list is read; a repository with one cannot be used by branch, tag or default branch.
