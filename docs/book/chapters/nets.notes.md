# nets (chapter 37, "Nets with many drivers"): notes for the tests

Base: old chapter 9, "Many drivers: resolved nets" / "Driving with strength" (`content.html`, `digital`), and the
`Resolve` paragraph of old chapter 6. One file, `nets.msl`, that grows in three parts (`/var/tmp/be-work/p37/nets.msl`).
Runs with `/var/tmp/round4-check/piperine-r5`, 2026-12-25.

## Kept listings, now inside benches (the listing text of the nature and its drivers is unchanged)
- `AndWire` + `impl Resolve<bool>` + `IrqSource`; the old `Board(in a, in b)` became the bench `WiredAnd` with stimulus
  and a watcher.
- `TriBus` + `impl Resolve<Driven>`; the old `Bus(in d0, …)` became the bench `Bus`.
- `Data`, `DataBus`, `impl Resolve<Option<u8>, Data>`: unchanged; new `Talker` and bench `Shared`.

## New blocks
- `piperine run nets.msl --analysis transient --stop 5e-6` (file with part 1 only): records
  `irq a=false b=false irq_n=true` (0), `a=true b=false irq_n=false` (1e-6), `a=false b=false irq_n=true` (3e-6).
- `--top Bus`: `level=x strength=Weak bit=None` (0), `level=1 strength=Strong bit=Some(true)` (1e-6),
  `level=1 strength=Weak bit=Some(true)` (2e-6), `level=0 strength=Strong bit=Some(false)` (3e-6),
  `level=x strength=Strong bit=None` (4e-6); table cells `Driven { v: x, s: Strength::Weak }`, `Driven { v: x, s: Strength::Strong }`.
- `--top Shared`: `holds=Data::Free`, `Data::Byte(17)`, `Data::Contended` (contended=true), `Data::Byte(34)`, `Data::Free`
  at 0, 1, 2, 3, 4 µs.
- Refusals: `irq_n = Driven::strong(!pending);` → E0180 at `nets.msl:7:61` (run as `p37/bad2.msl`; the page shows the
  file name `nets.msl`); `bus = byte;` → E0180 at line 67 (`p37/bad1.msl`, same). Both messages have nested backticks
  around `struct `Driven``.

## Try it answers (run)
- No `Keeper`: records at 0 and 2e-6 are `level=z strength=HighZ bit=None` (`p37/nokeep.msl`).
- Both talkers with 0x11: `holds=Data::Contended` at 2e-6 (`p37/same.msl`).

## Dropped or moved
- `IrqLine`/`IrqController`/`Board` and `Sda`/`OpenDrainPin`/`I2cBus`: the same net as chapter 4's alarm line, which
  runs there; `digital` (8) keeps one run of it if its writer wants the I2C line.
- The four hand-made truth tables: replaced by the records.
- `others()`, the instability error E0511 and E0225 (two drive types on one net): no listing of the old text shows
  them and `others()` was never explained; to the reference (`core-std`, 40), with a listing when one is written.
- The bundle (`Stream`, `Slice`, natures#9) stays with `digital` (8).
