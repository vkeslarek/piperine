# Findings of the census

## Closed: a failing `require` under `piperine run --analysis op`

On 2026-12-23 `run` printed no record of a failing `require`, against the help text of `--all-checks`. On the base it prints the record with `pass=false`; a passing one is
printed only with `--all-checks`, as the help says. The exit code is 0 in both cases: `run` does not judge, `piperine test` does. Nothing to do.

## To confirm: the commit of the lanes' binary

`/var/tmp/trunk-check/COMMIT` says `9f3c23f7f`; the base is `7d89d69d7`, six files later. A disagreement a lane finds with the binary is settled by the build of T58.
