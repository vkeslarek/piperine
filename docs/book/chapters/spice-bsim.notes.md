# Chapter 26, `spice-bsim`: notes

Built by `/tmp/claude-1000/s/910668383230/scratchpad/c26/make.py` from the old chapter (content.html, old number 31) and
the output of `/var/tmp/book-kit/piperine` (kit, 8180cdbc0). Listings as files and every output: `/var/tmp/book-part3-runs/bsim`.
Replay from the page itself: `PIPERINE=/var/tmp/book-kit/piperine replay.py spice-bsim.html /var/tmp/book-part3-runs/bsim-new`.

## What is kept, byte for byte

The listings `first.msl`, `cards.msl`, `bench.msl`, `binning.msl`, `corners.msl`, `mismatch.msl`, `refused.msl`,
`versions.msl`, `ring.msl`, `gmid.msl`, `bsim4.msl`, `bsim4_versions.msl`, `bsim1.msl`, `bsim2.msl` (each now under a
`<!-- cli-file: … -->`); the family table, the selector table, the `data-reported="Bsim3"` table, the gm/id figure, the
list of what BSIM4 adds, the list of the earlier BSIM3 releases. `bsim2.msl` is now inside a `<details>` fold.

## New or changed blocks

| Block | Command | What a test should assert |
|---|---|---|
| deck beside `first.msl` | none (a deck, shown only) | nothing |
| `first.msl` op | `piperine run first.msl --analysis op --print m1.id --print m1.vth --print m1.gm` | the block (was prose only) |
| `bench`, `binning`, `corners`, `mismatch`, `versions` | the command in each "Run it" | the block; each was a sentence with rounded numbers before |
| `groups.msl` (new listing) | ten commands, two per param group | passes check; each block is the whole output |
| `refused.msl` | `piperine run refused.msl --analysis op --print m1.id` (stderr) | E0317, `Top.m1.capmod`, value 4 |
| `ring.msl` | `… --analysis transient --stop 3e-9 --stream rise`, `data-cli-lines="1-8"` | the seven `rise` records; the block holds the whole output |
| `gmid.msl` sweep | step 0.2 from 0 to 1.8 | the block |
| host box `gmid` | `/var/tmp/book-kit/run-python.sh host/gmid.py`, `run-rust.sh host/gmid.rs` | both print the same five lines (`host/gmid.py.out`, `host/gmid.rs.out`) |
| `gmid.msl` at the chosen width | `… --from 0.91 --to 0.93 --step 0.01 … --param m1.w=52.8e-6` | id passes 100 µA and gm 1 mS between 0.92 V and 0.93 V |
| `stage.msl` (new listing) | `… --analysis op --print drain --print m1.id --print m1.gm --print m1.gds`; `… --analysis transient --stop 1e-6 --print drain`, `data-cli-lines="1-5"` | the four `target` records: 0.1631958, 0.8168926, 0.6250976, 0.4375488 |
| reading back | `piperine run first.msl --analysis op --print m1.vth --print m1.vdsat --print m1.gds --print m1.cgg --print m1.cgs --print m1.cgd` | the block |
| BSIM4, BSIM1, BSIM2 | unchanged commands | blocks now carry `data-cli-output`; outputs equal the old page's |

Numbers quoted in prose and run but not shown as a block: `groups.msl` with `m1.l=1e-6` (vth 0.9572479, id 1.073e-7),
`m1.vsat=1.6e5` at vg 1.8 (6.363722e-4), `m1.pclm=0.6` (gds 7.111922e-5); `ring.msl` with the three capacitors at
20e-15 (records 0.6185 ns apart once settled); `stage.msl` with `offset=5e-3` (margins 0.1402087, 0.8148680, 0.6742254,
0.4621127) and with `m1.nrs=0 m1.nrd=0` (gain margin 0.1840035).

## The stage of chapter 14

Chapter 14 promises that this chapter puts a foundry's transistor into its stage. `stage.msl` is that bench with the
parts of `std::spice`, `Nch` at 52.8 µm by 1 µm (the width the gm/id program chose), and a top param `offset` bound to
`delvto`. It is one file, not a project, so the margins print as `checks` records of `piperine run`, not through
`piperine test`. First guess `vg` 0.925 V, `rd` 12 kΩ: all four margins positive.

## Try it: answers (in the page)

- `vth0=0.75` alone: 2.052443e-4 (9.6 % less than 2.270342e-4); `u0=620` alone: 2.167143e-4 (4.5 % less).
- p-channel width 2 µm: records 0.5222 ns apart (was 0.4258 ns).

## Dropped or moved

- `selectors.msl` (a transistor with three selectors set; its output equalled `first.msl`'s): now an inline example.
- The twelve paragraphs "one group of params each" became five sections with a run each, plus one paragraph naming the
  other groups. The names of every group are still there; the sentences on temperature, noise, SOA params are shorter.
- The two "Limits" lists of BSIM3/BSIM4/BSIM1/BSIM2 became the table in "How far to trust it"; the BSIM3 list is kept
  whole in a fold under it. Dropped from the page: "the two bulk junctions of BSIM1/2 are at the thermal voltage of
  27 °C, as ngspice", "ngspice takes tox zero and prints leakage", "no BSIM4 release has an instance temperature".
- The open deviations of `~/Git/piperine-celulas-ngspice.md` (bsim2 negative gds, bsim3_v1 `cbdb`, `ngate`, bsim4_v5
  `rbodymod`) are not named as decided anywhere in the page. The fold keeps the old list as it stood, which predates them.

## Findings

- The values a `Bsim3` reports (`gm`, `gds`) are those of the transistor behind `rsh · nrs` and `rsh · nrd`; with the
  suite's card (`rsh: 10`) and the default of one square, `gm` is 1.1 % above the slope of `id` against the gate
  source. That is the model's convention (ngspice's too), and the page now says it where it costs the reader a percent.
- `piperine run … --stream <name>` prints the records and then the whole table; there is no way on the command line to
  print the records alone, so a block of records carries the table and `data-cli-lines`.
- The ring's `rise` records moved in the sixth digit between two builds (1.315086e-9 with `piperine-r5`,
  1.315065e-9 with the kit); the period is 0.4258 ns in both.
- A first build of `bsim4_versions.msl` (four BSIM4 modules) is long; the page states no time, by the coordinator's word.
