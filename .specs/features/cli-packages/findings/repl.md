# Lane repl of cli-packages: T36 to T38

Written without cargo (2026-12-24): nothing of this lane has been compiled or run. The trunk binary has no `repl`;
`run step`, `run step --param r1.r=2000`, `info step` and the refusals `E0801`/`E0802` on `examples/rc` were run with it,
and the values the tests expect are the closed form of the RC, which those runs agree with within 1e-3.

## What `set` gives the library (T37's check of `session/host_write.rs`)

`Session::give_value` writes a `HostValue::Real` as the number itself and reads every other value from its text by the
param's type. So a whole real reaches an integer param (`Params::refuse_unfit` refuses a fraction, `E0802`), and an
integer or a text reaches it through the integer literal of its type, radix forms included. The shell reads a value as:
`true`/`false` a flag, else `i128`, else `f64`, else text.

## PARA REVISÃO

1. A real given to a param of a number width (`f16`, `f32`, `f128`) goes through `f64`: `set q=0.1` on an `f128` param
   holds the `f64` nearest 0.1, while `--param q=0.1` reads the text in the param's format. CLP-10 AC 3 says "read as
   `--param` reads it"; the brief prescribes `i128`, then `f64`, then text, which was followed. Minimal case: a module
   param `q: f128 = 0.0`; compare `print q` after `set q=0.1` with `piperine run --param q=0.1 --print q`. Closing it
   needs the shell to pass text for such params, or `Session::set` to take the text of a real.
2. An integer literal past `i128` stays text, not a rounded real (a narrowing of "then `f64`").
3. The story's independent test (spec, CLP-10) says `print out`, but `examples/rc` has no `out`: it is `E0801`. The
   tests print `vout`. The spec's line should say `vout`.
4. A `fatal` of the model during `run` or `continue` prints `fatal at ...` on standard error and fails the line, so a
   piped session exits 1 as `piperine run` does.
5. A run named on the command line that does not open is a failed line: it is reported and the shell reads on, exit 1
   at the end (`piperine run` exits 2 for an unknown run).
6. An `open` that fails leaves the session that was open as it was.
7. `run` prints records, column names and rows only, as design §3 says: no noise totals and no Fourier tables, which
   `piperine run` prints after its table. The `csv`, `plot`, `raw` and `records` keys of the run are not acted on; the
   records go to the terminal. No criterion covers either.
8. `run` and `info` and `quit` followed by anything are refused ("takes no argument").
