# Generator: the parity matrix of `Hisim2` (T140)

Writes `crates/piperine-parity/tests/spice/hisim/hisim2/` (wiped and rewritten) from ngspice-47's `tests/hisim/{nmos,pmos}`
cards and `qaSpec` (`qa.py` translates every QA test) and the params of `std/spice/hisim/hisim2.msl`; `values.py` holds the
values of the params no card sets; `coverage.py` restates the coverage gate of
`crates/piperine-parity/tests/parity/spice/gates.rs` on the result.

```sh
cd .specs/features/spice-models/tools/hisim/hisim2
python3 -I gen.py && python3 -I coverage.py
```

ngspice-47's source tree is read from `~/Git/ngspice-47` (override with `NGSPICE_SOURCE`); nothing is written there. A run on an
unchanged tree gives no diff.

`tools/golden_audit.py` runs every deck again in forms whose answer is known (a finer step, tighter tolerances, the sum of the terminal
currents, the other polarity, the thermal resistance); run it after a change of the decks. `--check params` takes each param a condition
names off the deck: what a case holds beyond its own words, and what its words name and it does not hold, are its two lists in
`tools/claims.json`, which the generator writes at the end of the condition.
