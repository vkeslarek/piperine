# tolerances (chapter 17, "Parts that are not exact"): notes for the tests

Base: `content.html` lines 29655-31050 (old chapter 38), plus "Parts that are not exact" of old chapter 11, which
opens the chapter. Touched, not rewritten. Scripts and outputs of every new block: `/var/tmp/book-part2-work`
(`runs17.sh`, `host/seeds.*`, `host/blame.*`, `host/parts.*`, `mccount.py`).

## Moved in, byte for byte (tests stay, ids move)
From `simulation`: the `digital for Divider` block of `tune/benches/divider.msl`, the `[run.yield]` block of
`tune/Piperine.toml`, the shell tab, the Python and the Rust listing of the scenario `tolerance` and its output
(`yield: 93.5 % (935 of 1000 draws)` on the command line).

## New claims on the moved opener
- The pencil of the divider's yield: each resistor moves `b` by 8 mV per percent, together 11.3 mV; the window of
  20 mV is 1.77 spreads; a normal error stays inside 92.3 % of the time. The run counts 93.5 % of 1000.

## New blocks
- `piperine run spread --mc draws=4,seed=1 --vary load.r=normal,rel=0.01` (stderr): `error: E0802:
  \`Stage.load.r\` is derived from \`rd\` of \`Stage\` by its placement: set that param instead`. The old text only
  said that such a draw is refused.
- Host scenario `seeds` (Python, Rust; project `stage`): `proof` with 100 draws and the seeds 11 to 16. It replaces the
  hand-made table of six yields. Must hold the lowest, 73 % (seed 14, also the shell block), and the highest, 84 %.
- Host scenario `blame` (Python, Rust; project `stage`): the count of negative margins of each column of `proof` and
  the standard deviation of each margin. It replaces the hand-made table of failures and is the source of the last
  column of the table of blame. Must hold: gain 210 (10.5 %), speed 82, bias 147, power 0; 429 draws fail, 419 on one
  limit, 10 on two; spreads 0.064, 0.126, 0.123, 0.048.
- Host scenario `parts` (Python, Rust; project `stage`): `proof` with each part drawn alone, all four, all four with
  `m1.k` at 2.5 %, all four with `rd` at 0.1 %. It replaces the hand-made table of seven yields and the shell block
  that had no output (`piperine run proof --jobs 4 --vary m1.k=normal,rel=0.05`, now named in the sentence). Must
  hold: all four 1571 of 2000; `rd` at 0.1 % 1571 of 2000; `k` at 2.5 % 89.3 %.

## Dropped
- The sentence "Chapter 11 gave you the tool" (the tool is now introduced in this chapter).
- The claim that a converged search for the yield "runs more than three times as long and gains one unit in a
  hundred": no run on the page held it.

## Try it answers (all run)
- `piperine run proof --jobs 4 --vary rd=normal,rel=0.01 --vary cl.c=normal,rel=0.02 --vary m1.k=normal,rel=0.05
  --vary m1.vt=normal,sigma=10e-3`: `yield: 82.2 % (1643 of 2000 draws)`; no draw breaks `speed` (gain 210, bias 147);
  the spread of `speed` is 0.055.
- `piperine run center` with the same four flags: `best: Stage.vg = 0.8419604370117186, Stage.rd =
  15882.542266845698 | yield = 8.900000e-1`, `stopped: max_iterations (40 iterations) after 90 candidates`.
- `piperine run proof --jobs 4 --param vg=0.842 --param rd=15.88e3` with the same four flags: `yield: 85.2 % (1705 of
  2000 draws)`.
