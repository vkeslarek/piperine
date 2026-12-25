# converter (chapter 18, "A design from end to end"): notes for the tests

Base: `content.html` lines 31052-31598 (old chapter 39). Touched, not rewritten. Scripts and outputs of every new
block: `/var/tmp/book-part2-work` (`tries.sh`, `host/ship.*`, the projects `fam/` and `try18/`).

## Changed listings
- `supply/src/lib.msl`, `PowerStage`: the family of chapter 9 (`mixed`, block `buck.msl`). `l` and `c` lose their
  defaults and gain `where l > 0.0` / `where c > 0.0`; `sw` is `pub signal`; two new lines `pub alias SlowStage =
  PowerStage { l: 22u, c: 100u };` and `pub alias FastStage = PowerStage { l: 4.7u, c: 22u };`. `Converter` places
  `FastStage(input, vout, hs)` where it placed `PowerStage(input, vout, hs)`. Every number of the chapter is the same
  after the change (all blocks run again), and the draws `PowerStage::l` / `PowerStage::c` with `per = "global"`
  reach the instances placed through the alias.

## Re-pinned
- `piperine test quick`: the page had `PASS quick (43 candidates)` and `tracking = 7.253956e-1`; the kit's program
  prints `PASS quick (42 candidates)`, `best: Startup.kp = 0.14762395670199419, Startup.ki = 0.01231561180645225,
  Startup.kd = 0.9946907896371704 | tracking = 7.253954e-1, overshoot = 1.129892e-8, inrush = 2.481503e-6, settled =
  7.228605e-1`. The text and the table of three designs say 42. The gains typed into `quick_boards` are the same to
  four digits, and its yield is unchanged (184 of 200, all sixteen failures on `high.inrush`, counted from the table).

## New blocks
- Host scenario `ship` (Python, Rust; project `supply`): for the current limits 5.0, 4.7 and 4.4 A, the search
  `quick` with that `ipeak`, then `boards` with the winner's gains, until 99 % of the boards pass. Must print `limit 5.0 A: tracking 0.725 after 42 candidates, 184 of 200 boards`,
  `limit 4.7 A: tracking 0.711 after 31 candidates, 199 of 200 boards`, `ship: kp = 0.1401, ki = 0.01158, kd = 1.009`.
  Note that it hands the gains over as the search printed them, unrounded, where the manifest's `quick_boards` and
  `wide_boards` hold them typed to four digits.

## Not used
- `PiAw`, the anti-windup controller that leaves chapter 5: this converter's `PidControl` clamps its sum in the
  reaction (`.clamp(0.0, 0.9)`), which is its anti-windup, and the chapter needs no continuous controller.

## Try it answers (all run; project `try18` = `supply` with `light` and `heavy` added to `Startup`)
- `piperine test wide` with four corners: `PASS wide (45 candidates)`, `best: Startup.kp = 0.14341893118390778,
  Startup.ki = 0.010541293897842934, Startup.kd = 1.0781404418945313 | tracking = 6.974060e-1, overshoot =
  6.304973e-9, inrush = 5.541407e-7, settled = 7.067935e-1`. With those gains at `vpeak` 3.36 and `ipeak` 4.7, the
  margins at zero are `heavy.overshoot` (1.4e-5) and `heavy.inrush` (4.1e-5); the lowest `tracking` is `low` (0.697).
- `piperine run wide_boards --jobs 4 --vary PowerStage::l=uniform,rel=0.2,per=global --vary
  PowerStage::c=uniform,rel=0.2,per=global --vary Converter::rload=uniform,rel=0.1,per=instance`: `yield: 100 % (200
  of 200 draws)`.
