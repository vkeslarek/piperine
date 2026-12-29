# BSIM1 and BSIM2 twin generator

Writes the parity twins of `crates/piperine-parity/tests/spice/bsim/bsim1/` and `bsim2/` (each case a `.cir` with the card
of ngspice-47's `tests/bsim{1,2}/test.cir` and a `.msl` with the alias of that card) and their `matrix.toml`.

- `twins.py`: the card reader, the `.cir`/`.msl` writers and the matrix cells.
- `smoke.py <level>`: the smoke twins of T96/T97; it rewrites `matrix.toml` from its header, so run it first.
- `matrix_cases.py <level>`: the matrix of T98, appended to that `matrix.toml`, and the reason cells.

Regenerate: `./regen.sh` prints the diff a regeneration would make; `./regen.sh apply` writes it in place. The ngspice
sources are read from `~/Git/ngspice-47/tests` (override with `NGSPICE_TESTS`); `GENROOT` redirects the output.
