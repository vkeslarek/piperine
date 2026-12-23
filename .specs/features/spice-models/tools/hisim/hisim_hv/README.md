# Generator: the parity matrices of `HisimHv1` and `HisimHv2` (T143)

Writes `crates/piperine-parity/tests/spice/hisim/hisim_hv1/` (argument `1`) or `hisim_hv2/` (argument `2`), wiped and
rewritten, from ngspice-47's `tests/hisimhv{1,2}` cards and `qaSpec` (`qa.py` translates every QA test) and the params of the
library modules; `values.py` holds the values of the params no card sets; `coverage.py` restates the coverage gate of
`crates/piperine-parity/tests/parity/spice/gates.rs` on the result.

```sh
cd .specs/features/spice-models/tools/hisim/hisim_hv
python3 -I gen.py 1 && python3 -I gen.py 2 && python3 -I coverage.py 1 && python3 -I coverage.py 2
```

ngspice-47's source tree is read from `~/Git/ngspice-47` (override with `NGSPICE_SOURCE`); nothing is written there. A run on an
unchanged tree gives no diff.

Every twin cell of a row moves a compared quantity above the contract's floor when its own parameters are put back, but
`instance_flags_op`, whose parameters only print or check; no two cells give one answer within the contract. Every param some
cell sets away from the QA card moves a compared quantity above its contract in the nmos and in the pmos cells, but those of
`UNMOVABLE` (read by nothing that changes the solution), which the header of each `matrix.toml` names with the reason
(measured with ngspice-47 in sm-f fix round 4). The QA points whose test parameters move nothing are left out by `qa.py`
(`LEFT_OUT`, `LEFT_OUT_POINTS`, `DUPLICATES`) when another point answers what they answer, and kept (`KEPT`, named in the
header) when they are the only point of their bias and geometry.

`tools/golden_audit.py` runs every deck again in forms whose answer is known (a finer step, tighter tolerances, the sum of the terminal
currents, the other polarity, the thermal resistance); run it after a change of the decks. `--check params` takes each param a condition
names off the deck: what a case holds beyond its own words, and what its words name and it does not hold, are its two lists in
`tools/claims.json`, which the generator writes at the end of the condition.
