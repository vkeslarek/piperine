# Lane repl of cli-packages: T36 to T38

Written without cargo (2026-12-24): nothing of this lane has been compiled or run. The trunk binary has no `repl`;
`run step`, `run step --param r1.r=2000`, `info step` and the refusals `E0801`/`E0802` on `examples/rc` were run with it,
and the values the tests expect are the closed form of the RC, which those runs agree with within 1e-3. `run` and
`run --param` on the number widths of the `set` tests, and the `fatal_run` fixture, were run with it too.

## What `set` gives the library (T37's check of `session/host_write.rs`)

The shell hands every value to `Session::set` as `HostValue::Text`. `Session::give_value` reads a text with
`Session::give_text`, or `give_leaf` for a leaf of a composite: the two arms of `Session::give_target_text`, which is what
reads `--param`. So CLP-10 AC 3 holds by construction, with no parser in the shell and no change of the api. A whole real
such as `2e3` on an integer param is refused (`E0802`), as `--param` refuses it.

## PARA REVISÃO

1. A `fatal` of the model during `run` or `continue` prints `fatal at ...` on standard error and fails the line, so a
   piped session exits 1 as `piperine run` does.
2. A run named on the command line that does not open is a failed line: it is reported and the shell reads on, exit 1
   at the end (`piperine run` exits 2 for an unknown run).
3. An `open` that fails leaves the session that was open as it was.
4. `run` prints records, column names and rows only, as design §3 says: no noise totals and no Fourier tables, which
   `piperine run` prints after its table. The `csv`, `plot`, `raw` and `records` keys of the run are not acted on; the
   records go to the terminal. No criterion covers either.
5. `run` and `info` and `quit` followed by anything are refused ("takes no argument").
