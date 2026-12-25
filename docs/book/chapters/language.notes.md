# language (chapter 2, "The arithmetic of a model"): notes for the tests

Base: `content.html` lines 467-813 (old "Language basics"). Runs made with `/var/tmp/round4-check/piperine-r5`, 2026-12-25.

## Changed blocks
- **`literals.msl`** (old language#1): two lines changed, `let r = 1k;` (comment "1000.0") and `let c = 1n;` (comment
  "1.0e-9"), so that `tau` is the filter's. Command `piperine run literals.msl --analysis transient --stop 2e-6`.
  Assert the record: `count=1000 mask=255 code=12 gain=2.500000e0 tiny=1.500000e-3 r=1.000000e3 c=1.000000e-9
  tau=1.000000e-6 ready=true`.
- **`functions.msl`** (old language#10): added at the top `const TAU: f64 = 1k * 1n;`, `fn crossing(tau, level)`,
  `fn reached(tau, t)`; added a first `emit("filter", half: crossing(TAU, 0.5), ninety: crossing(TAU, 0.9), at_tau:
  reached(TAU, TAU));`. Same command as before. Assert two records:
  `filter half=6.931472e-7 ninety=2.302585e-6 at_tau=6.321206e-1` and the old
  `functions high=2.310000e0 rp=7.500000e2 vt=2.585200e-2 margin=4.900000e-1 valid=true between=false`.
  The output block now shows lines 1-3 (`data-cli-lines="1-3"`).
- `arith.msl`, `flow.msl`, `sum_below`: unchanged. `sum_below` moved under "Statements, blocks and control flow".

## New claims
- "693.147 ns to half, 2.302585 µs to 90 %, 63.2 % after one time constant": the `filter` record.
- "The run of chapter 1 reported the first crossing at 693.107 ns, 0.04 ns before it": welcome's `@6.931071e-7`.
- "`wrapped` is 4 ... `over_zero` is `inf`": the `arith` record (already held).
- "Two 1 kΩ and 3 kΩ resistors in parallel are 750 Ω, the thermal voltage at 300 K is 25.852 mV": `functions` record.
- Remainder of floats (`7.5 % 2.0` is `1.5`, `-7.5 % 2.0` is `-1.5`): was in the Status box, now a bullet; keep its test.

## Try it answers
- `a + 100` in `arith.msl`: `wrapped=94` (run).
- `series(1k, 3k) / parallel(1k, 3k)`: `ratio=5.333333e0` (run).
- `crossing(2.2 * TAU, 0.5)`: `1.524924e-6` (run); chapter 1's run with `--param c1.c=2.2e-9` printed `@1.524897e-6`.

## Dropped, with the reason
- The keyword table and the paragraph on contextual and reserved-but-unused words ("Source text"): reference; they go
  to the cheat sheet (`cheatsheet`, chapter 39). The `r#out` sentence stays, in the Keywords bullet.
- The heading "What the compiler runs today" and the `Status` callout (spec D7).
- Mistakes row E0903 `let mut x = 0;`: explains MSL by another language; appendix B.
- The sentence "In many languages `u8::default()` is 0 ...": same reason; the rule itself stays.

## Finding, for "main"
- Two `emit` of one reaction to two streams print in the order of the stream names, not of the statements: in a
  variant with `emit("try", …)` written first, the line `try` came after `filter` and `functions`. The page does not
  depend on it. Worth one sentence where record order is taught (chapter 3), if the spec says so (part VI §8 "Order").

## Changed (2026-12-25, asked by the user)
- Rule 3 of a function gains two sentences: the arguments of this chapter are numbers, and chapter 4 hands a function a
  node, read at the moment of the call. No block changed. The claim is held by chapter 4's `rated.msl`.
