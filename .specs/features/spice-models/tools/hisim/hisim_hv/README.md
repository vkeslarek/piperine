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

Every twin cell moves a compared quantity above the contract's floor when its own parameters are put back, and no two cells
give one answer (measured with ngspice-47 in sm-f fix round 1). The QA points whose test parameters move nothing are left
out by `qa.py` (`LEFT_OUT`, `LEFT_OUT_POINTS`); the params no row can move are named with their reason in the header of
each `matrix.toml` (`UNMOVABLE`, read by nothing that changes the solution; `NOT_MOVED`, read, but no row moves them).
