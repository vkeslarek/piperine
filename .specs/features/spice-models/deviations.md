# Deviation ledger: spice-models

The differences from ngspice-47 that a model keeps on purpose (spec.md requirement 3 of SPM-28; design §6.5). Each entry
names the ngspice source lines, what the library computes instead, why no form of the language gives ngspice's number,
and the cells it touches. No contract is widened for an entry: a cell it fails is a `reason` of its matrix.

| Id | Model | ngspice-47 | The library | Why | Cells |
| --- | --- | --- | --- | --- | --- |
| BSIM4-1 | `Bsim4`, `Bsim4V7`, `Bsim4V6`, `Bsim4V5`, the mobility of the stress and well-proximity effects (review sm-e finding 8) | `bsim4/b4temp.c` 1679-1681 scale `u0temp` by the stress factor `(1 + rho)/(1 + rho_ref)` and 1750-1755 by the well-proximity factor `1 + ku0we sceff`; 1763 then sets `u0temp = pParam->BSIM4u0temp * mulu0`, dropping both (the same line in `bsim4v7/b4v7temp.c`, `bsim4v6/b4v6temp.c`, `bsim4v5/b4v5temp.c`, and in `bsim3v32temp.c` 871, where no stress model exists: `mulu0` was added by ngspice, `ChangeLog` 2011-05-05). Measured: `ku0` 0 and 1e-7 with `sa = sb = 3e-7`, and `ku0we` 0 and 0.5 under `wpemod 1`, give the same `i(vd)`; `ku0`, `tku0`, `lku0`, `wku0`, `pku0`, `llodku0`, `wlodku0`, `ku0we` and its bins are inert | `u0temp = size u0temp × stress factor × well-proximity factor × mulu0` | an ngspice bug (spec.md, "ngspice's bugs"): the line meant to multiply by `mulu0` overwrites the two factors before it | `stress` and `well_proximity` of `tests/spice/bsim/bsim4/`, `bsim4_v7/`, `bsim4_v6/`, `bsim4_v5/`: their ngspice deck is given the product of the two factors and `mulu0` as `mulu0` (`MobilityMultiplier` of `tools/bsim4/matrix.py`) |
