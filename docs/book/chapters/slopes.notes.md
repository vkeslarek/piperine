# slopes (chapter 15, "Which way to move"): notes for the tests

Base: `content.html` lines 27853-28118 (old chapter 36). Touched, not rewritten. Scripts and outputs of every new
block: `/var/tmp/book-part2-work` (`runs15.sh`, `host/trade.*`, the project `sl/`).

## Changed blocks
- `piperine run divider.msl --analysis op --gradients r2.r` had no output on the page; it has one now (the file
  `divider.msl` is the lone file of chapter 10, as before). The slope printed is `d(b)/d(r2.r) = 2.000000e-4` at 5 V.
- Dropped: the block `piperine run look --gradients vg --gradients rd` (no output, and the same run follows with its
  output under "The table, from the run"). The flags are now named in the sentence.
- `piperine info fire` keeps its block; the sentence after it now points to `#cli`.

## New blocks
- `piperine run divider.msl --analysis dc --sweep v1.dc --from 5 --to 15 --step 5 --gradients r2.r --print b`: a
  gradient at each point of a `dc` sweep. Must hold the three slopes 2.000000e-4, 4.000000e-4, 6.000000e-4.
- Host scenario `trade` (Python, Rust; project `stage`): each slope of `look` times one percent of its param. Output on
  the page; must hold `Stage.gain +0.0090 +0.0040`, `Stage.bias -0.0300 -0.0067`, `Stage.power -0.0360 +0.0000`.
- `cli-file: edge/benches/peak.msl` (new bench: a 1 kHz sine against a level, the time of the first rising crossing
  emitted at 400 µs) and a second `cli-file: edge/Piperine.toml` block with `[run.peak]`.
- `piperine run peak --gradients vth.dc --sweeps vth.dc=0.5,0.99,0.9999,0.9999999,1.0000005,1.001 --jobs 4`
  (`data-cli-lines="1-42"`, 52 lines held). Must hold, point by point: slopes of `seen.t` 1.837763e-4, 1.128220e-3,
  1.127171e-2; at 0.9999999 the refusals E0807 and E0808 in the `value` column; at 1.0000005 E0808; at 1.001 no edge
  and a true zero. The E0808 text of the kit's program is "a small change of the param makes `Peak.cmp.cross:0`
  appear, disappear, change its order or commit another value".
- `piperine run fire --gradients r --exclude-gradients r` (stderr): `error: E0809: \`Edge.r\` has no gradient: the
  request excludes it (\`exclude_gradients\`)`.

## Claims with a pencil a test should hold
- Hand table before the run: slope of `gain` 1.0 per volt and 8.0e-5 per ohm; `bias` −3.3 and −1.3e-4; `power` −4.0
  and 0. The run: 9.999950e-1, 8.009920e-5, −3.333317e0, −1.333347e-4, −3.999980e0, 8.000087e-10.
- The slope of the sine's crossing time along the level is 1 / (2π·1 kHz·√(1 − level²)): 1.8378e-4 at 0.5,
  1.1282e-3 at 0.99, 1.1254e-2 at 0.9999. The text quotes three digits (1.84e-4, 1.13e-3, 1.13e-2), which the run
  and the formula share.

## The section to come back to
"What has no gradient, and why" is the chapter's one reference section (the rubric exempts one).

## Try it answers (all run)
- `piperine run fire --gradients c1.c`: 6.931321e2 s/F.
- `piperine run fire --gradients vth.dc --param vth.dc=0.9`: edge at 2.302596e-3 s, slope 1.000000e-2 s/V.
