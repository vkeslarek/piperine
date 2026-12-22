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
