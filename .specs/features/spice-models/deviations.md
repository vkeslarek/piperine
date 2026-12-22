# Deviation ledger: spice-models

The differences from ngspice-47 that a model keeps on purpose (spec.md requirement 3 of SPM-28; design §6.5). Each entry
names the ngspice source lines, what the library computes instead, why no form of the language gives ngspice's number,
and the cells it touches. No contract is widened for an entry: a cell it fails is a `reason` of its matrix.

## Silicon-on-insulator (phase 15)

The entries of `Soi3`, the BSIM3SOI models and `Bsim4Soi` (`std::spice::soi`).

| Id | Model | ngspice-47 | The library | Why | Cells |
| --- | --- | --- | --- | --- | --- |

## HiSIM (phase 16)

The entries of `Hisim2`, `HisimHv1` and `HisimHv2` (`std::spice::hisim`).

| Id | Model | ngspice-47 | The library | Why | Cells |
| --- | --- | --- | --- | --- | --- |
