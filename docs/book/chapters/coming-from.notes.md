# coming-from (appendix B, "Coming from Rust, Verilog or SPICE"): notes for the tests

New. The id `coming-from` is in `order.txt` of the tools branch (`appendix coming-from index.html`). Program:
`/var/tmp/round4-check/piperine-r5` (2e9c801a9), 2026-12-25; ngspice from `PATH` for one number. The one place of the
Book that compares MSL with another language (the rubric forbids it elsewhere). Files as run:
`/tmp/claude-1000/s/910668383230/scratchpad/cB/`; every file is whole on the page.

## What the chapters sent here, and where it went
- `language` (E0903 `let mut x = 0;`), `welcome` (E0901 `println!`), `types` and `types-depth` ("What a model may not
  do", E0101, E0161 `Clone`/`Vec`, E0143; the sentence on `u8::default()`), `generics` (E0900 `where` bound and
  `impl Trait`, E0101 `dyn`, E0905 lifetimes, E0903 `type`): the Rust section, as rows of its two tables and of its
  mistakes table. E0140 and E0142 (named arguments) are not Rust habits and stay out; they are rows of chapter 39.
- `spice`: the 46-row map from a netlist to `std::spice` (`docs/book/chapters/spice.netlist-table.html` on `part3`),
  taken whole under "From a netlist to the library: the whole map"; its one chapter number is now a reference by id.
  Every module name of the map exists in `crates/piperine-language/std/spice/` (checked by a script).

## Blocks: file, command, what a test asserts
| File | Command | Assert |
| --- | --- | --- |
| `rusty.msl` | `piperine run rusty.msl --analysis op` | `@0.000000e0 Rusty rusty volts=2.000000e0 plain=1.500000e0 named=6.000000e0 total=144 checked=None twice=4.000000e0` |
| `flop.msl` (`Flop`, `Bench`) | `piperine run flop.msl --analysis transient --stop 30e-9 --print-step 5e-9` | the whole output: two `q` records (0 at 0, 90 at 1.5e-8) and seven rows |
| `divider.msl` | `piperine run divider.msl --analysis op --print vout` | `Divider.vout  7.500000e0` |
| `divider.cir` (shown, `data-lang="text"`) | `ngspice -b divider.cir` | prints `7.500000e+00` for `v(out)`; the page quotes that number in the prose |

## Claims checked with `piperine check` (each a test)
Rust mistakes: `let mut x = 0;` E0903; `fn mean(xs: &[f64])` and `fn get(&self)` E0101; `<'a>` and `'a'` E0905;
`#[derive(Clone, Copy)]` and `x.clone()` E0161; `Vec`, `String`, `Box`, `Result`, `use std::collections::HashMap` E0161;
`println!` E0901; `u8::default()` E0187; `k: f64 = 2.0` E0143; `where X: R` and `impl R` E0900; `&dyn R` and
`unsafe {}` E0101; `type Volts = f64;` and `static` E0903; `pub(crate)` E0900; `a + x` (u8 + f64) E0180.
Accepted, as the first table says: `while`, `loop`, `for`, `return`, `if let`, `match`, shadowing, assigning a local
again, tuple patterns, `impl` methods, `mod` blocks, closures, a closure as an argument.

Verilog mistakes: `q <= d;` E0180; `q = d;` E0183; `always @(posedge clk) …` E0434; `on clk { … }` E0430;
`assign y = !a;` E0900; `signal count: Bit<u8>;` E0187; `b <- a;` (u8 into u4) E0432, and `a as u4` passes;
`R(.p(a), .n(gnd))` E0900; `R(a)` for two ports E0312; `$display("x");` E0900; `i(p, n) <+ …` E0900; `I(p, n)`/`V(p, n)`
E0161; `ddt(c * v(p, n))` E0187; `on cross(p)` in `analog` E0404. Accepted: `on a.changed() || b.changed()`,
`q <- a after 5n;`, a `for` in a module body, `signal r: Bit<Logic<8>>;` (starts at `xxxxxxxx`).

SPICE mistakes: `signal out`/`signal in` E0903; `R(a, 0)` E0315; `10MEG`, `1meg`, `4k7` E0900; `Resistor` with no
`use` E0161; a node named in another case E0161; two nodes with no path to `gnd`: `E0503: the linear solve returned
a non-finite value: node of T.r.p, node of T.r.n` (run). Suffixes run: `1M` = 1.000000e6, `1m` = 1.000000e-3,
`1a`, `1T`, `4.7k` accepted. The row "`roff: 1M` meant as a milliohm" has no code: nothing refuses it.

## What disagreed, or surprised
1. `u8::default()` is E0187, not the E0161 a "method not found" would give; the row says so.
2. `in` and `out` are keywords, so the usual node names of a deck cannot be used. I met it writing `divider.msl`; it is
   the first row of the SPICE mistakes.
3. The correspondence rows for `.ic` and `.include` follow the table of chapter 19 (branch `part3`); I ran neither.

## Not done
- No Verilog simulator was run: the Verilog in the comments of `flop.msl` and in the tables is from the language
  standard as I know it, not from a tool.
- A Verilog-A example file beside the table (only the mistakes of that table were checked).
