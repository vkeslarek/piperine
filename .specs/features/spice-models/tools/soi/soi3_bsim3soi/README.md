# Generator: the parity matrices of `Soi3` and the BSIM3SOI models (T132)

Writes `crates/piperine-parity/tests/spice/soi/{soi3,bsim3_soi_pd,bsim3_soi_fd,bsim3_soi_dd}/` (each directory is wiped and
rewritten: every `.cir`/`.msl` twin, `matrix.toml`, `devices.msl`) from ngspice-47's `tests/bsim3soi{pd,fd,dd}` cards and
decks and the params of the library modules, and prints the coverage each matrix reaches.

```sh
cd .specs/features/spice-models/tools/soi/soi3_bsim3soi
python3 -I gen_soi3.py && python3 -I gen_bsim3soi.py pd fd dd
```

ngspice-47's source tree is read from `~/Git/ngspice-47` (override with `NGSPICE_SOURCE`); nothing is written there. A run on an
unchanged tree gives no diff.

- `twin.py`: a case written as its `.cir` and its `.msl`; `cards.py`, `params.py`: the ngspice cards and the module params.
- `check.py`: the port count of every placement in the twins; `missing.py`, `zeros.py`: the params a card leaves out (used
  when the value tables were written).

`tools/golden_audit.py` runs every deck again in forms whose answer is known (a finer step, tighter tolerances, the sum of the terminal
currents, the other polarity, the thermal resistance); run it after a change of the decks. `--check params` takes each param a condition
names off the deck: what a case holds beyond its own words, and what its words name and it does not hold, are its two lists in
`tools/claims.json`, which the generator writes at the end of the condition.
