# Part VII. Standard library

**Terms defined here:** standard library, strength, high impedance, four-state logic, converter, monitor, inertial delay.

## 22. Standard library

The **standard library** is the crate `std`, shipped with the implementation; its source files are normative, and each `rust` fence of this part is an excerpt of one of them.

1. The prelude (§3.4.2) re-exports every `pub` item of the namespaces of `std` but `std::spice` (§22.13), `std::mcu` (§22.15) and `std::bus` (§22.16). No `use` is needed for those.
2. A standard-library item has no semantics beyond its definition. Its behavior in each analysis follows from §16.2 applied to that definition.
3. A project **MAY** replace any item of this section by declaring an item of the same name in scope: a prelude name is shadowed like any imported item (§3.4.8), `Nature`, `str`, `bool` and `u8` included. The replacement is an ordinary item, with no privilege of the item it replaces, and the compiler never finds a `std` item by its spelling: it finds it by the identity of its declaration (rule 7), so a replacement is never taken for the item it hides. `gnd` is not an item: it is a keyword (Appendix A.1).
4. Where this part gives a definition, the definition is normative. Where it gives only a signature and a contract, the item is declared `extern "intrinsic"` (§3 rule 10) and the contract is normative; the contract of an intrinsic item is its signature, with the stage attributes `#[stage(S)]` (§22.8). A `#[stage]` stands on an intrinsic item, on a parameter of one, and on a trait of `std` (rule 6 of §22.8); `extern "intrinsic"` and `#[stage]` outside `std` are `E0125`.
5. The per-analysis tables in this part are derived from the definitions. If a table and a definition disagree, the definition governs.
6. A file of `std` is read when a design reaches its namespace (§3.6.2): the prelude names every namespace it re-exports, so those files are read in every design, and a namespace the prelude does not reach (`std::spice`, `std::mcu`, `std::bus`) is read only by a design that names it. The errors of a file no design reads are found by the library's own tests, which read every file.
7. The compiler recognises an item of `std` by the identity of its declaration, never by its spelling or the length of the path written: `potential(n)`, `std::core::solve::potential(n)` and a re-export are one call. The one link from a declaration to the body the engine gives it is the table of language items (`LanguageItem::PATHS`). The namespaces `std::core::solve`, `std::core::analog` and `std::core::structure` (§22.8) carry no meaning: they are names, and where a call may stand is the stage and the position of T1, not the namespace.

**Sources.**

| Section | Namespace | File |
| --- | --- | --- |
| §1 | `std::constants` | `constants.msl` |
| §4, §11 | `std::carriers` | `carriers.msl` |
| §22.1 | `std::values` | `values.msl` |
| §22.1 | `std::logic` | `logic.msl` |
| §22.2 | `std::analog` | `analog.msl` |
| §22.3 | `std::nets` | `nets.msl` |
| §22.4 | `std::convert` | `convert.msl` |
| §22.5 | `std::monitor` | `monitor.msl` |
| §22.6 | `std::io` | `io.msl` |
| §22.7 | `std::traits` | `traits.msl` |
| §14, §22.8 | `std::core` | `core.msl` |
| §22.9 | `std::records` | `records.msl` |
| §22.10 | `std::sequences` | `sequences.msl` |
| §22.11 | `std::option` | `option.msl` |
| §22.12 | `std::numbers` | `numbers.msl` |
| §22.13 | `std::spice` | `spice/mod.msl`, `spice/*.msl` |
| §22.14 | `std::complex` | `complex.msl` |
| §22.15 | `std::mcu` | `mcu/mod.msl`, `mcu/*.msl` |
| §22.16 | `std::bus` | `bus/mod.msl`, `bus/*.msl` |

`std::values` holds the fixed-point numbers `SFix` and `UFix` too (§22.1.9), beside the functions of values and the edges of `Bit`.

**Implemented by the engine.**

| Item | Entry | Reason |
| --- | --- | --- |
| `matches_bits` | §22.1.4 | reads the characters of a `str` |
| `logic` | §22.1.4 | reads the characters of a `str` |
| `table_model` | §22.2.15 | reads the characters of a `str` |
| `include_str` | §22.6.4 | reads a file |
| `parse_table` | §22.6.4 | reads the characters of a `str` |
| `parse_hex` | §22.6.4 | reads the characters of a `str` |
| `temperature` | §22.8.1 | a value only the simulator has (§14) |
| `simparam` | §22.8.1 | a value only the simulator has (§14) |
| `analysis` | §22.8.1 | a value only the simulator has (§14) |
| `potential` | §22.8.2 | a value only the simulator has (§14) |
| `flow` | §22.8.2 | a value only the simulator has (§14) |
| `now` | §22.8.2 | a value only the simulator has (§14) |
| `freq` | §22.8.2 | a value only the simulator has (§14) |
| `gmin` | §22.8.2 | a value only the simulator has (§14) |
| `source_scale` | §22.8.2 | a value only the simulator has (§14) |
| `is_static` | §22.8.2 | a value only the simulator has (§14) |
| `is_operating_point` | §22.8.2 | a value only the simulator has (§14) |
| `cross` | §22.8.1 | the history of a carrier, which only the solver keeps (§14) |
| `at` | §22.8.1 | a body only the simulator has (§14) |
| `settle` | §22.8.1 | a value only the simulator has (§14) |
| `panic` | §22.8.1 | the failure of the path that runs (§1 rule 11): no MSL text ends a path |
| `ddx` | §22.8.3 | a value only the simulator has (§14) |
| `ac_stim` | §22.8.3 | a value only the simulator has (§14) |
| `bound_step` | §22.8.3 | a step only the simulator takes (§14) |
| `ddt` | §22.8.2 | the history of a carrier, which only the solver keeps (§14) |
| `delay` | §22.8.2 | the history of a carrier, which only the solver keeps (§14) |
| `delay_within` | §22.8.2 | the history of a carrier, which only the solver keeps (§14) |
| `limit` | §22.8.2 | the last iterate of a carrier, which only the solver keeps (§14) |
| `noise` | §22.8.4 | a body only the simulator has (§14) |
| `convolve` | §22.8.2 | the history of a carrier, which only the solver keeps (§14) |
| `last_accepted` | §22.8.2 | the value at the last accepted point, a state only the solver keeps (§14.15) |
| `emit` | §22.9.2 | writes a record to a stream of the run |
| `finish` | §22.6.2 | writes the reserved stream `sim` |
| `check` | §22.6.3 | writes the reserved stream `checks` |
| `bool` | §22.8.1 | a value only the engine holds (§1.2) |
| `str` | §22.8.1 | a value only the engine holds (§1.2) |
| `Event` | §22.8.1 | a value only the engine holds (§1.2) |
| `UInt` | §22.8.1 | a value only the engine holds (§1.2) |
| `Int` | §22.8.1 | a value only the engine holds (§1.2) |
| `Float` | §22.8.1 | a value only the engine holds (§1.2) |
| `Range` | §22.10 | a value only the engine holds (H.9) |
| `Iterator` | §22.10 | a value only the engine holds (H.9) |
| `impl Float<N>` | §22.12 | the arithmetic of the format (H.2) |
| `impl UInt<N>` | §22.12 | the arithmetic of the format (H.1) |
| `impl Int<N>` | §22.12 | the arithmetic of the format (H.1) |
| `impl [T; N]` | §22.10 | the elements only the engine lays out (H.5) |
| `impl Range<T>` | §22.10 | a value only the engine holds (H.6) |
| `impl Iterator<T>` | §22.10 | a value only the engine holds (H.7) |
| `impl Option<T>` | §22.11 | the representation the core gives an option (H.4) |
| `impl bool` | §22.12 | an `Option` made from a condition (H.3) |
| `impl N` | §22.8.1 | the history, the drives and the flow of a carrier, which only the engine holds (§5.1.7, §5.2.7, §6 rule 10) |
| `impl T` | §22.8.1 | the discriminant of an enum without fields, which only the engine knows (§1.3.7, §1.4.5) |
| `impl Event` | §22.7 | the events only the engine holds (§13 rule 1) |
| `impl str` | §22.12 | the comparison of strings, which only the engine holds (H.8 rules 2 and 3) |

> **Resolution.** An implementation **MAY** implement an item natively when the result is observably equal to the definition: same values, same events, same time points, same records.

> **Resolution.** The natures `Bit` (§4), `Electrical`, `Thermal` and `VSignal` (§4) and the module `Short` (§11) are prelude items. Their defining text is in the sections cited; they are not repeated here.

### Index

| Item | Kind | Entry | Built on |
| --- | --- | --- | --- |
| `Logic`, `LogicState` | value types | §22.1.1 | `Repr` |
| the operators of `Logic` | operator-trait `impl`s | §22.1.2 | Appendix H.10 |
| `cast` | `fn` | §22.1.3 | `Repr` |
| `same`, `matches_bits`, `logic` | `fn` | §22.1.4 | `encode`, `Logic` |
| `Bit::rise`, `Bit::fall` | `fn` on a nature | §22.1.5 | `changed`, `prev` |
| `init` | module, result `Event` | §22.1.6 | `changed` |
| `every` | module, result `Event` | §22.1.7 | `at`, `simparam`, `panic` |
| `since` | module, result `f64` | §22.1.8 | `changed`, `now` |
| `SFix`, `UFix` | value types | §22.1.9 | `Int`, `UInt`, `Add`, `Mul`, `From` |
| `State` | nature | §22.2.1 | `Potential`, `Flow` |
| `Value`, `Rate` | quantity struct | §22.2.1 | — |
| `pos`, `rate` | `fn` | §22.2.1 | `potential`, `flow` |
| `vt` | `fn` | §22.2.2 | — |
| `multiplicity` | `fn` | §22.2.2 | `simparam` |
| `white_noise`, `flicker_noise`, `noise_table` | module, result `f64` | §22.2.3 | `noise`, `freq` |
| `limexp`; `pnjlim`, `fetlim`, `limvds`, `deltalim` | module; `fn` | §22.2.4 | `limit` |
| `above` | module, result `Event` | §22.2.5 | `cross`, `init` |
| `absdelta` | module, result `Event` | §22.2.6 | `cross`, `init` |
| `last_crossing` | module, result `f64` | §22.2.7 | `cross`, `now` |
| `idt` | module, result `f64` | §22.2.8 | `ddt`, `is_static` |
| `idtmod` | module, result `f64` | §22.2.9 | `idt`, `cross` |
| `slew` | module, result `f64` | §22.2.10 | `ddt`, `cross`, `above` |
| `transition` | module, result `f64` | §22.2.11 | `at`, `after`, `now`, `is_static` |
| `zi_nd` | module, result `f64` | §22.2.12 | `every`, `delay`, `settle` |
| `zi_np`, `zi_zd`, `zi_zp` | module, result `f64` | §22.2.13 | `zi_nd` |
| `laplace_nd`, `laplace_np`, `laplace_zd`, `laplace_zp` | module, result `f64` | §22.2.14 | `ddt`, `State` |
| `table_model` | `fn` | §22.2.15 | — |
| `db10`, `db20` | `fn` | §22.2.16 | — |
| `normal` | `fn` | §22.2.17 | — |
| `Charge`, `Flux`, `Tracked` | nature | §22.2.18 | `Potential` |
| `Coulomb`, `Weber` | quantity struct | §22.2.18 | — |
| `charge`, `flux` | `fn` | §22.2.18 | `potential` |
| `Strength`, `Driven` | value types | §22.3.1 | `Logic` |
| `Driven::strongest` | `fn` | §22.3.2 | `same` |
| `sum` | `fn` | §22.3.4 | — |
| `Tribuf`, `Pullup`, `Pulldown` | module | §22.3.5 | definitions |
| `Keeper` | module | §22.3.6 | `changed`, `others` |
| `Tran` | module | §22.3.7 | `others` |
| `Tgate` | module | §22.3.8 | `Tran` |
| `D2A` | module | §22.4.1 | `transition` |
| `A2D` | module | §22.4.2 | `above` |
| `Bidir` | module | §22.4.3 | `others`, `transition`, `above` |
| `AckWithin`, `Never`, `Stable`, `Setup`, `Hold`, `MinPulse` | module | §22.5.2–§22.5.7 | `require`, `since` |
| `inertial` | module, result `T` | §22.5.8 | `at`, `changed`, `now`, `is_static` |
| `TribufDelayed` | module | §22.5.9 | `inertial` |
| `Severity`, `log` | value type, `fn` | §22.6.1 | `emit` |
| `finish`, `fatal` | `fn` | §22.6.2 | `emit` |
| `check`, `require`, `cover`, `target` | `fn` | §22.6.3 | `emit` |
| `include_str`, `parse_table`, `parse_hex` | `fn` | §22.6.4 | — |
| `TableRow`, `Integer` | intrinsic trait | §22.6.4 | `parse_table`, `parse_hex` |
| `Repr` | trait | §22.7 | §2 |
| `PartialEq`, `Eq`, `PartialOrd`, `Ord` | trait | §22.7 | H.8 |
| `Default`, `Debug`, `Hash`, `From` | trait | §22.7 | H.8 |
| `BitAnd`, `BitOr`, `BitXor`, `Not`, `Shl`, `Shr` | trait | §22.7 | H.10 |
| `Add`, `Sub`, `Mul`, `Div`, `Rem`, `Neg` | trait | §22.7 | H.10 |
| `LogicalOr`, `LogicalAnd` | trait | §22.7 | §13 rule 1, H.10 |
| `Try`, `ControlFlow` | trait, enum | §22.7 | `?` |
| `Omittable`, `Lift` | trait | §22.7 | §3.2.2, §3.2.3 |
| `Reversible` | trait | §22.10 | H.7, H.8 |
| `Zero`, `IntoIterator` | trait | §22.7 | H.7 |
| `Resolve` | trait | §22.7 | §4 rule 8 |
| `bool`, `str`, `Event`, `UInt`, `Int`, `Float` | intrinsic struct | §22.8.1 | §1.2, §13 |
| `Analysis` | value type | §22.8.1 | §11.1.1 |
| `DelayInterpolation` | value type | §22.8.1 | §14.6 |
| `Nature`, `Fn` | intrinsic trait | §22.8.1 | §3, §4 |
| `Discrete`, `Potential`, `Flow`, `Continuous`, `Conservative` | trait | §22.8.1 | §4 |
| `Probe` | intrinsic trait | §22.8.1 | §14.2.2 |
| `InstanceMultiplicity` | trait | §22.8.1 | §8.5.6 |
| `RecordFields` | intrinsic trait | §22.8.1 | §3.2.13 |
| `EnumWithoutFields` | intrinsic trait | §22.8.1 | §1.3.7, §1.4.5 |
| `Changes`, `Shared`, `Conserved` | intrinsic trait | §22.8.1 | §5.1.7, §5.2.7, §6 rule 10 |
| `As` | intrinsic trait | §22.8.1 | §1.4.5 |
| `temperature`, `simparam`, `analysis` | `fn` | §22.8.1 | §14.4 |
| `at` | core module, result `Event` | §22.8.1 | §13, §14.9 |
| `settle` | `fn`, result `Event` | §22.8.1 | §13, §14.9 |
| `panic` | `fn` | §22.8.1 | §1 rule 11 |
| `potential`, `flow` | `fn` | §22.8.2 | §14.1 |
| `now`, `freq`, `gmin`, `source_scale`, `is_static`, `is_operating_point` | `fn` | §22.8.2 | §14.4 |
| `ddx`, `ac_stim`, `bound_step` | `fn` | §22.8.3 | §14.2, §14.3, §14.10 |
| `ddt`, `delay`, `delay_within`, `convolve` | `fn` over a carrier, result `f64` | §22.8.2 | §14.5, §14.6, §14.14 |
| `limit` | `fn` over a carrier, result `f64` | §22.8.2 | §14.7 |
| `cross` | `fn` over a carrier, result `Event` | §22.8.1 | §13, §14.9 |
| `noise` | core module, result `f64` | §22.8.4 | §14.8 |
| `last_accepted` | `fn` over a carrier, result `Option<f64>` | §22.8.2, §22.8.5 | §14.15 |
| `RecordValue` | intrinsic trait | §22.9.1 | — |
| `emit` | `fn` | §22.9.2 | — |
| `Range`, `Iterator` | intrinsic struct | §22.10 | §1.5.11, H.6, H.7 |
| the methods of arrays, ranges and iterators (`Range::contains`, `Iterator::map`, `Iterator::fold`, …) | `extern "intrinsic"` methods | §22.10 | H.5 to H.7 |
| `Option` | value type | §22.11 | §1.2.8, §3.3, H.4 |
| the methods of the optional value (`Option::unwrap_or`, `Option::map`, …) | `extern "intrinsic"` methods | §22.11 | H.4 |
| the methods of the numbers and the booleans (`Float::sqrt`, `UInt::checked_add`, `Int::abs`, …) | `extern "intrinsic"` methods | §22.12 | H.1 to H.3 |
| `Complex` | value type, with `Add`, `Sub`, `Mul`, `Div`, `Neg` | §22.14 | §22.7 |
| `matrix_product`, `matrix_inverse`, `matrix_square_root`, `matrix_exponential` | `fn` | §22.14 | `Complex` |

### Reading the per-analysis tables

Entries for items read by `analog` use the four solve columns of §16.2: equilibrium solve, transient step, jump solve, small-signal sweep.
Entries for items that act at instants use the three columns of the second table of §16.2.
A pure `fn` over values has no table: it is evaluated wherever it is called (§3).

### Errors

Codes owned by this part. Conditions that are instances of another part's rule are listed per entry by section only.

| Code | Condition | Phase |
| --- | --- | --- |
| `E0702` | pattern of `logic` or `matches_bits`, or of a host write of a `Logic<N>` (§23.1 rule 13): a character outside `0 1 x z`, or a length other than `N` | elaboration; host |
| `E0703` | `table_model` control string not of the form in §22.2.15 | elaboration |
| `E0704` | `table_model` table: abscissae not strictly increasing, or fewer points than the interpolation degree needs | elaboration |
| `E0705` | `table_model` input outside the table under extrapolation `E`: a panic (§1 rule 11) with its own code, naming the instance and the `file:line:column` of the call | run |
| `E0706` | `parse_table` or `parse_hex`: text not in the format of §22.6.4 | elaboration |

---

### 22.1 Values and `Bit`

#### 22.1.1 `Logic` and `LogicState`

`Logic<N>` is four-state logic on `N` levels: each level is 0, 1, X (not determined) or Z (not driven). It is an ordinary library struct; no rule of the language names it (§3.3.2). `Logic` alone is `Logic<1>`.

```rust,complete
/// Four-state logic on N levels: 0, 1, X (not determined) and Z (not driven).
#[derive(Repr)]
pub struct Logic<const N: usize = 1> {
    pub binary: UInt<N>, // 1 where the level is 0 or 1
    pub value: UInt<N>, // the level where binary; where not, 0 is X and 1 is Z
}

#[derive(Repr, PartialEq)]
pub enum LogicState {
    X,
    L,
    H,
    Z,
}

impl<const N: usize> Default for Logic<N> {
    fn default() -> Logic<N> {
        Logic { binary: 0, value: 0 }
    }
}

impl<const N: usize> Logic<N> {
    fn ones(self) -> UInt<N> {
        self.binary & self.value
    }
    fn zeros(self) -> UInt<N> {
        self.binary & !self.value
    }
    pub fn is_high(self) -> bool {
        self.ones() == !0
    }
    pub fn is_low(self) -> bool {
        self.zeros() == !0
    }
    pub fn is_x(self) -> bool {
        self.binary == 0 && self.value == 0
    }
    pub fn is_z(self) -> bool {
        self.binary == 0 && self.value == !0
    }
    pub fn to_bits(self) -> Option<UInt<N>> {
        if self.binary == !0 {
            Some(self.value)
        } else {
            None
        }
    }
    pub fn at(self, k: usize) -> LogicState {
        let b = (self.binary >> k) & 1;
        let v = (self.value >> k) & 1;
        if b == 1 {
            if v == 1 {
                LogicState::H
            } else {
                LogicState::L
            }
        } else if v == 1 {
            LogicState::Z
        } else {
            LogicState::X
        }
    }
}
```

| `binary` | `value` | Level |
| --- | --- | --- |
| 1 | 0 | 0 |
| 1 | 1 | 1 |
| 0 | 0 | X |
| 0 | 1 | Z |

1. Level `k` of a `Logic<N>` is the pair of bit `k` of `binary` and of `value`, read by the table above. `Logic<N>` has the `Repr` width `2 * N`: levels `0..N` are the plane `binary`, levels `N..2 * N` the plane `value` (§2).
2. An all-zero value is X on every level, so the bytes of `Logic::default()` are all zero and `Logic<N>` implements `Default` with that value (Appendix H.8). `Logic::X`, `Logic::Z`, `Logic::L` and `Logic::H` are constants of the one-level `Logic`; a wider all-X value is `Logic::default()` and a wider all-binary one `Logic::from(b)`. A carrier of type `Bit<Logic<4>>` with no initial value starts at `xxxx` (§3.3.4).
3. `x.at(k)` gives the `LogicState` of level `k`, which a `match` covers with four arms. A `k` outside `0..N` gives `LogicState::X`, as the definition above does: no level is there, so none is determined.
4. `x.is_high()`, `x.is_low()`, `x.is_z()` and `x.is_x()` are true exactly when every level is 1, 0, Z or X respectively. They return a `bool`, so they decide control (§3.3.5).
5. `x.to_bits()` gives `Some` of the `UInt<N>` when every level is 0 or 1, and `None` when any level is X or Z. On a `Logic<1>`, `x.to_bit()` gives the `Option<bool>` by the same rule, and `x.to_volts(vdd)` gives `vdd` for 1, `0.0` for 0 and `vdd / 2.0` for X and for Z: a function that returns an `f64`, so `analog` accepts it as a read of the carrier (§3.3.6).
6. `Logic::from(b)` is total. A `UInt<N>` or a `bool` gives the `Logic` whose every level is the 0 or 1 of `b` (Appendix H.8 rule 8).
7. A `Logic` has no arithmetic and no ordering: `+`, `-` and `<` on one are `E0180`. A `Logic` is converted first (`to_bits()`), which gives an `Option`.
8. A `Logic` is a four-state value, not an IEEE 1164 nine-state one: a drive's strength is a field of the type driven (`Driven`, §22.3), not a state of the logic.

```rust
impl Logic {
    pub const X: Logic = Logic { binary: 0, value: 0 };
    pub const Z: Logic = Logic { binary: 0, value: 1 };
    pub const L: Logic = Logic { binary: 1, value: 0 };
    pub const H: Logic = Logic { binary: 1, value: 1 };
    pub fn to_bit(self) -> Option<bool> {
        self.to_bits().map(|b| b == 1)
    }
    pub fn to_volts(self, vdd: f64) -> f64 {
        match self.to_bit() {
            Some(true) => vdd,
            Some(false) => 0.0,
            None => vdd / 2.0,
        }
    }
}
```

> **Resolution.** Two integer planes keep `Logic<N>` an ordinary struct: its `Repr` layout, its ABI layout and its copy follow from the rules every struct has, at two bits per level. `[Logic; N]` of an enum would cost one byte per level and need an element loop in every operator.

#### 22.1.2 Operators on `Logic`

Each operator is the function of an operator-trait `impl` (Appendix H.10), written in the library with ordinary bit operations on the two planes.

```rust
impl<const N: usize> BitAnd for Logic<N> {
    fn bitand(self, r: Logic<N>) -> Logic<N> {
        let one = self.ones() & r.ones();
        Logic { binary: one | self.zeros() | r.zeros(), value: one }
    }
}

impl<const N: usize> BitOr for Logic<N> {
    fn bitor(self, r: Logic<N>) -> Logic<N> {
        let one = self.ones() | r.ones();
        Logic { binary: one | (self.zeros() & r.zeros()), value: one }
    }
}

impl<const N: usize> BitXor for Logic<N> {
    fn bitxor(self, r: Logic<N>) -> Logic<N> {
        let both = self.binary & r.binary;
        Logic { binary: both, value: (self.value ^ r.value) & both }
    }
}

impl<const N: usize> Not for Logic<N> {
    fn not(self) -> Logic<N> {
        Logic { binary: self.binary, value: !self.value & self.binary }
    }
}

impl<const N: usize> Shl for Logic<N> {
    fn shl(self, k: usize) -> Logic<N> {
        Logic { binary: !(!self.binary << k), value: self.value << k }
    }
}

impl<const N: usize> Shr for Logic<N> {
    fn shr(self, k: usize) -> Logic<N> {
        Logic { binary: !(!self.binary >> k), value: self.value >> k }
    }
}

impl<const N: usize> PartialEq<Logic<N>, Logic> for Logic<N> {
    fn eq(self, r: Logic<N>) -> Logic {
        if self.binary != !0 || r.binary != !0 {
            Logic::X
        } else {
            Logic::from(self.value == r.value)
        }
    }
    fn ne(self, r: Logic<N>) -> Logic {
        !self.eq(r)
    }
}

impl<const N: usize> From<UInt<N>> for Logic<N> {
    fn from(b: UInt<N>) -> Logic<N> {
        Logic { binary: !0, value: b }
    }
}

impl From<bool> for Logic {
    fn from(b: bool) -> Logic {
        Logic { binary: 1, value: b as u1 }
    }
}

impl<const N: usize> BitAnd<UInt<N>, Logic<N>> for Logic<N> {
    fn bitand(self, r: UInt<N>) -> Logic<N> {
        self & Logic::from(r)
    }
}

impl<const N: usize> BitAnd<Logic<N>, Logic<N>> for UInt<N> {
    fn bitand(self, r: Logic<N>) -> Logic<N> {
        Logic::from(self) & r
    }
}

impl BitAnd<bool, Logic> for Logic {
    fn bitand(self, r: bool) -> Logic {
        self & Logic::from(r)
    }
}

impl BitAnd<Logic, Logic> for bool {
    fn bitand(self, r: Logic) -> Logic {
        Logic::from(self) & r
    }
}

impl<const N: usize> BitOr<UInt<N>, Logic<N>> for Logic<N> {
    fn bitor(self, r: UInt<N>) -> Logic<N> {
        self | Logic::from(r)
    }
}

impl<const N: usize> BitOr<Logic<N>, Logic<N>> for UInt<N> {
    fn bitor(self, r: Logic<N>) -> Logic<N> {
        Logic::from(self) | r
    }
}

impl BitOr<bool, Logic> for Logic {
    fn bitor(self, r: bool) -> Logic {
        self | Logic::from(r)
    }
}

impl BitOr<Logic, Logic> for bool {
    fn bitor(self, r: Logic) -> Logic {
        Logic::from(self) | r
    }
}

impl<const N: usize> BitXor<UInt<N>, Logic<N>> for Logic<N> {
    fn bitxor(self, r: UInt<N>) -> Logic<N> {
        self ^ Logic::from(r)
    }
}

impl<const N: usize> BitXor<Logic<N>, Logic<N>> for UInt<N> {
    fn bitxor(self, r: Logic<N>) -> Logic<N> {
        Logic::from(self) ^ r
    }
}

impl BitXor<bool, Logic> for Logic {
    fn bitxor(self, r: bool) -> Logic {
        self ^ Logic::from(r)
    }
}

impl BitXor<Logic, Logic> for bool {
    fn bitxor(self, r: Logic) -> Logic {
        Logic::from(self) ^ r
    }
}
```

The four-state tables, per level. In the operand columns and rows, X stands for X or Z; a result is never Z.

| `&` | 0 | 1 | X |
| --- | --- | --- | --- |
| **0** | 0 | 0 | 0 |
| **1** | 0 | 1 | X |
| **X** | 0 | X | X |

| `\|` | 0 | 1 | X |
| --- | --- | --- | --- |
| **0** | 0 | 1 | X |
| **1** | 1 | 1 | 1 |
| **X** | X | 1 | X |

| `^` | 0 | 1 | X |
| --- | --- | --- | --- |
| **0** | 0 | 1 | X |
| **1** | 1 | 0 | X |
| **X** | X | X | X |

| `!` | Result |
| --- | --- |
| 0 | 1 |
| 1 | 0 |
| X, Z | X |

1. `a & b` is 0 on a level where either operand is 0, 1 where both are 1, and X otherwise. `a | b` is 1 where either is 1, 0 where both are 0, and X otherwise. `a ^ b` is the exclusive or where both levels are 0 or 1, and X otherwise. `!a` is 1 for 0, 0 for 1, and X for X and for Z. A Z level in one operand and a 0 in the other gives 0 under `&`; with a 1 it gives X.
2. `a << k` and `a >> k` move the levels by `k` with their states, and the levels shifted in are 0: `Shl` and `Shr` shift both planes and set the shifted-in levels of `binary` to 1.
3. `&`, `|` and `^` with a `Logic<N>` on one side and a `UInt<N>` on the other, or a `Logic<1>` and a `bool`, in either order, give the `Logic<N>` of the same table with the binary operand converted by `From`. Each is one more `impl` of one line, `impl<const N: usize> BitAnd<UInt<N>, Logic<N>> for Logic<N>`, `impl<const N: usize> BitAnd<Logic<N>, Logic<N>> for UInt<N>`, and the `bool` pair for `Logic<1>`; likewise for `BitOr` and `BitXor`.
4. `a == b` on two `Logic<N>` is a `Logic<1>`: X when any level of either operand is X or Z, otherwise 1 when every level is equal and 0 when not. `a != b` is its `!`. Operands of different widths (`Logic<4> & Logic<8>`) are `E0180`.
5. `#[derive(PartialEq)]` on a struct with a `Logic` field is `E0187` naming the field: the derived `==` would have to return a `bool` and a `Logic` does not give one.
6. A model decides on a `Logic` with `same(a, b)`, `x.is_high()`, a `match` on `x.at(k)` or `x.to_bit()` (§3.3.5).

```rust,fragment
signal bus: Bit<Logic<4>>;                       // starts xxxx
on clk.rise() {
    bus <- logic("10xz") & Logic::from(0b1111u4); // 10xx
    let eq = bus == bus;                         // x
    let s = same(bus, bus);                      // true
}
```

#### 22.1.3 `cast`

```rust,complete
/// The same levels under another type of the same width, or `None` when `B` rejects them.
pub fn cast<A: Repr, B: Repr>(a: A) -> Option<B> where A::WIDTH == B::WIDTH {
    B::decode(a.encode())
}
```

1. The result is what `B::decode` returns for the levels of `a`. A `decode` that fails gives `None`; the caller receives it and no carrier is changed by it (§2 rule 9).
2. A width mismatch is the false `where` of `cast`: `E0127` (§3 rule 8), naming `cast::<A, B>` and both types. (`E0701` is retired: `cast` is an ordinary generic function, so its own `where` is the check, and the language has no second code for it.)
3. A definition between carriers of equal width and different types is written with `cast` and the `Option` unwrapped where the types cannot fail (§8.2.6).

```rust,fragment
signal sh: [Bit; 8] = [false; 8];
byte = cast::<_, u8>(sh).unwrap();   // byte: Bit<u8>; sh[0] is the least significant level
```

#### 22.1.4 `same`, `matches_bits`, `logic`

```rust
/// Equal level by level: on a `Logic`, the four states are compared literally.
pub fn same<T: Repr>(a: T, b: T) -> bool {
    a.encode() == b.encode()
}

pub extern "intrinsic" fn matches_bits<const N: usize>(
    s: Logic<N>,
    #[stage(const)]
    pattern: str,
) -> bool;

pub extern "intrinsic" fn logic<const N: usize>(
    #[stage(const)]
    pattern: str,
) -> Logic<N>;
```

| Function | Result |
| --- | --- |
| `same(a, b)` | `true` when every level of `a` and `b` holds the same one of its states. On a `Logic`, X equals X and Z equals Z but X is not Z. |
| `matches_bits(s, p)` | `true` when every level of `s` matches the corresponding character of `p`: `x` matches any state, and `0`, `1`, `z` match that state |
| `logic(p)` | the `Logic<N>` whose levels are the states the characters of `p` name |

1. `same` differs from `==` on a `Logic` (§22.1.2 rule 4): `==` is a `Logic` and X when a compared level is X or Z; `same` is a `bool` and is true for two Z levels.
2. A pattern has one character per level, highest level first, each of `0`, `1`, `x`, `z`. Any other character, or a length other than `N`, is `E0702`. In `matches_bits` the character `x` is a wildcard that matches any state (the "don't care" of Verilog's `casex`); in `logic` it names the state X. A pattern that requires exactly X on a level is therefore written with `same(s, logic("..."))`, which compares the four states literally (rule 1).
3. `logic("10xz")` is the `Logic<4>` with levels 3 to 0 equal to 1, 0, X, Z.

> **Resolution.** `same` is its definition. `matches_bits` and `logic` read the characters of a `str`, which no definition in the language can do: they are `extern "intrinsic"`, their pattern argument is a `str` known at elaboration, and the contract of rules 2 and 3 is normative. The leftmost pattern character is the highest level (`N − 1`), as in a Verilog literal.

#### 22.1.5 `impl Bit`

```rust
impl Bit {
    /// A change that ends at true: false to true.
    pub fn rise(self) -> Event {
        self.changed() && !self.prev() && self
    }
    /// A change that ends at false: true to false.
    pub fn fall(self) -> Event {
        self.changed() && self.prev() && !self
    }
}

impl Bit<Logic> {
    /// A change that ends at 1 from 0, X or Z.
    pub fn rise(self) -> Event {
        self.changed() && self.is_high() && !self.prev().is_high()
    }
    /// A change that ends at 0 from 1, X or Z.
    pub fn fall(self) -> Event {
        self.changed() && self.is_low() && !self.prev().is_low()
    }
}
```

| Previous → current | `rise()` | `fall()` |
| --- | --- | --- |
| false → true | fires | — |
| true → false | — | fires |

On a `Bit<Logic>`: a rise is a change that ends at 1 from 0, X or Z; a fall is a change that ends at 0 from 1, X or Z.

1. `rise` and `fall` are functions returning `Event` (§3). They keep no state; `self` is a handle (§3.1).
2. A `Bit` that starts high has not risen at `(0, 0)`: the initial value is committed there and is a change (§13 rule 6), but `prev()` equals the initial value (§5.3.8), so `!prev()` is false. A model that wants an action at the start writes `init()` (§22.1.6).
3. Inside a reaction, `clk.rise()` used as a `bool` says whether it fired in this microstep (§13 rule 2).
4. A `Bit` is read in `analog` and as a condition directly, as the `bool` it holds (§3.3.6).
5. These methods are defined on `Bit<bool>` and on `Bit<Logic>`. They do not exist on `Bit<T>` for other `T`.

| At instants | Where time does not advance | Transient | Small-signal sweep |
| --- | --- | --- | --- |
| `rise()`, `fall()` | at the microsteps of `(0, ·)` and of each sweep point | at every instant | none |

#### 22.1.6 `init`

Fires once per analysis, at `(0, 0)`.

```rust,complete
pub module init() -> Event {
    signal up: Bit = true;
    up.changed()
}
```

1. Each use of `init()` is one instance with its own carrier `up` (§8.3.3).
2. `up` is committed once, at `(0, 0)` (§16 step 2). That commit is its only change (§13 rule 6).
3. In a sweep `init()` fires at the first sweep point only (§16.1.2).
4. In an analysis run at a transient's last instant `init()` does not fire (§16.4).
5. Reactions on `init()` read the first equilibrium solution (§16 step 4).
6. `init()` is restricted to an analysis by a guard: `init() && analysis(Analysis::Transient)`.

| At instants | Where time does not advance | Transient | Small-signal sweep |
| --- | --- | --- | --- |
| `init()` | once, at `(0, 0)` of the first point | once, at `(0, 0)` | none |

#### 22.1.7 `every`

Fires at `t0` and every `period` after, from the start of the run.

```rust,complete
pub module every(t0: f64, period: f64) -> Event {
    signal k: Bit<u64> = 0;
    let resolution = simparam("resolution").unwrap_or(1f);
    let step = if period > 0.0 && period < resolution {
        panic("the period of an `every` is under one tick")
    } else {
        period
    };
    let first = if t0 < 0.0 && step > 0.0 {
        ((-t0 - 0.5 * resolution) / step).ceil() as u64
    } else {
        0
    };
    let tick = at(t0 + (first + k) as f64 * step);
    tick
}

digital for every {
    on tick {
        k <- k + 1;
    }
}
```

1. The firings are at `t0 + n · period`, rounded to a tick (§15), for every `n = 0, 1, …` whose tick is not before the start of the
   run: with `t0 < 0` and `period > 0` the first firing is the first such time that is zero or later.
2. Each firing commits `k`, which re-arms the `at` (§13 rule 4).
3. `t0` and `period` are operands. A change of a carrier or param they read re-arms the `at` with the current `k`.
4. `every` never fires where time does not advance (§16.1.3).
5. A continued transient keeps `k` and the armed time (§16.4). The sequence continues.
6. The session parameter `resolution` is the seconds of a tick (§15 T1), which every host gives. A positive `period` under one tick
   is refused where the event is armed: the run fails with `E0105`.

Consequences of §13 rule 4, stated for reference:

| Arguments | Behavior |
| --- | --- |
| `t0 == 0` | the first firing is at `(0, 1)` |
| `t0 < 0`, `period > 0` | the first firing is at the first `t0 + n · period` that is zero or later |
| `t0 < 0`, `period <= 0` | every time is past; the instance never fires |
| `0 < period <` one tick | refused where it is armed (`E0105`) |
| `period < 0` | fires once at `t0`, then never |
| `period == 0` | fires once at `t0`, then never, as `period < 0` does |

The rule of `at` (§13 rule 4) arms the next time only when it lies after the current time; a time equal to the current one is not armed again, so no microstep repeats and `E0501` is not raised. A model that wants the error of §15 writes a commit that re-arms itself with no delay.

| At instants | Where time does not advance | Transient | Small-signal sweep |
| --- | --- | --- | --- |
| `every(t0, period)` | never | at each `t0 + n · period` that is zero or later | none |

> **Amendment.** (questions 5 and 60, decided 2026-12-24 by delegation) §22.1.7: with `t0 < 0` the firings not yet past are kept, where the instance never fired; a positive period under one tick is `E0105`, where it fired once. The session parameter `resolution` (§14.4) gives the tick.

#### 22.1.8 `since`

Time since a carrier last changed.

```rust,complete
pub module since<T: Repr>(in s: Bit<T>) -> f64 {
    signal t: Bit<f64> = -inf;
    now() - t // a plain real, so analog may read it (§3.3.6)
}

digital<T> for since<T> {
    on s.changed() {
        t <- now();
    }
}
```

1. The result is `inf` while `s` has never changed, and `now()` minus the time of the last change after.
2. The record of a change applies one microstep after the change (§12.1). A reaction that fires on `s.changed()` reads the time since the change before it.
3. At `(0, 0)` the result is `inf`: the first commit of `s` is not yet recorded.
4. `s` is an `in` port of a one-driver nature. `since` does not take a resolved carrier or a node.
5. The result reads `now()`. It **MUST NOT** be read in a definition (§8.2.5).
6. The result is a plain real. `analog` **MAY** read it.

| Result | Equilibrium solve | Transient step | Jump solve | Small-signal sweep |
| --- | --- | --- | --- | --- |
| `since(s)` | `0 − t`: `inf` before the first change, `0` after one at `(0, ·)` | `now() − t` | `now() − t` | as the equilibrium solve |

In an analysis run at a transient's last instant `now()` is that instant (§16.2), in every column.

#### 22.1.9 `SFix` and `UFix`

Fixed-point numbers are a library of `std::values`, written in MSL. No intrinsic, no literal and no `as` rule is involved: the value is an integer, the scale is the const argument, and the operators are the `impl`s of the traits of §22.7.

```rust,complete
/// A signed fixed-point number of `N` bits whose last `F` bits are the fraction: the value is `raw / 2^F`.
#[derive(Repr, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct SFix<const N: usize, const F: usize> {
    /// The integer that holds the number: the value times `2^F`.
    pub raw: Int<N>,
}

/// An unsigned fixed-point number of `N` bits whose last `F` bits are the fraction: the value is `raw / 2^F`.
#[derive(Repr, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct UFix<const N: usize, const F: usize> {
    /// The integer that holds the number: the value times `2^F`.
    pub raw: UInt<N>,
}

impl<const N: usize, const F: usize> From<f64> for SFix<N, F> {
    /// The fixed-point number nearest toward zero: `(x * 2^F)` truncated and clamped as `as` does (§1.4.5).
    fn from(x: f64) -> SFix<N, F> {
        SFix { raw: (x * 2.0.powi(F as i32)) as Int<N> }
    }
}

impl<const N: usize, const F: usize> SFix<N, F> {
    /// The value as a real: `raw / 2^F`.
    pub fn to_f64(self) -> f64 {
        (self.raw as f64) / 2.0.powi(F as i32)
    }
}

impl<const N: usize, const F: usize> From<f64> for UFix<N, F> {
    /// The fixed-point number nearest toward zero: `(x * 2^F)` truncated and clamped as `as` does, at zero below it
    /// (§1.4.5).
    fn from(x: f64) -> UFix<N, F> {
        UFix { raw: (x * 2.0.powi(F as i32)) as UInt<N> }
    }
}

impl<const N: usize, const F: usize> UFix<N, F> {
    /// The value as a real: `raw / 2^F`.
    pub fn to_f64(self) -> f64 {
        (self.raw as f64) / 2.0.powi(F as i32)
    }
}

impl<const N: usize, const F: usize> Add for SFix<N, F> {
    /// The sum of the two integers, wrapping as they do.
    fn add(self, rhs: SFix<N, F>) -> SFix<N, F> {
        SFix { raw: self.raw + rhs.raw }
    }
}

impl<const N: usize, const F: usize> Sub for SFix<N, F> {
    /// The difference of the two integers, wrapping as they do.
    fn sub(self, rhs: SFix<N, F>) -> SFix<N, F> {
        SFix { raw: self.raw - rhs.raw }
    }
}

impl<const N: usize, const F: usize> Add for UFix<N, F> {
    /// The sum of the two integers, wrapping as they do.
    fn add(self, rhs: UFix<N, F>) -> UFix<N, F> {
        UFix { raw: self.raw + rhs.raw }
    }
}

impl<const N: usize, const F: usize> Sub for UFix<N, F> {
    /// The difference of the two integers, wrapping as they do.
    fn sub(self, rhs: UFix<N, F>) -> UFix<N, F> {
        UFix { raw: self.raw - rhs.raw }
    }
}

impl<const N: usize, const F: usize> Neg for SFix<N, F> {
    /// The negation of the integer, wrapping: the least value is its own negation.
    fn neg(self) -> SFix<N, F> {
        SFix { raw: -self.raw }
    }
}

impl<const N: usize, const F: usize, const M: usize, const G: usize> Mul<SFix<M, G>, SFix<{ N + M }, { F + G }>> for SFix<N, F> {
    /// The exact product: each integer is widened to `N + M` bits, which hold it.
    fn mul(self, rhs: SFix<M, G>) -> SFix<{ N + M }, { F + G }> {
        SFix { raw: (self.raw as Int<{ N + M }>) * (rhs.raw as Int<{ N + M }>) }
    }
}

impl<const N: usize, const F: usize, const M: usize, const G: usize> Mul<UFix<M, G>, UFix<{ N + M }, { F + G }>> for UFix<N, F> {
    /// The exact product: each integer is widened to `N + M` bits, which hold it.
    fn mul(self, rhs: UFix<M, G>) -> UFix<{ N + M }, { F + G }> {
        UFix { raw: (self.raw as UInt<{ N + M }>) * (rhs.raw as UInt<{ N + M }>) }
    }
}
```

1. `SFix` holds an `Int<N>` and `UFix` a `UInt<N>`; each derives `Repr`, the comparisons, `Hash`, `Debug` and `Default`, so it is a value type a carrier, a signal and a port take. Comparisons compare the integers, so only two values of equal `N` and `F` compare.
2. `SFix::<16, 4>::from(2.5)` holds the bits of the `Int<16>` 40, and `to_f64()` gives 2.5. `From<f64>` truncates toward zero and clamps at the bounds of the integer, at zero for `UFix`.
3. `+` and `-` of two values of equal `N` and `F` give the integer sum or difference, wrapping as `Int<N>` does (`UInt<N>` for `UFix`); `-` on one `SFix` negates its integer. Two values of different `F` added or compared have no impl and are `E0180`. `Div` is not declared.
4. `SFix<N, F> * SFix<M, G>` is `SFix<{ N + M }, { F + G }>` and holds the exact product, because each operand is widened to `N + M` bits before the integer product, and the product of two values of `N` and `M` bits fits `N + M` bits (`UFix` alike).
5. Nothing narrows a result: a model that wants `SFix<N, F>` back writes the narrowing it means (a shift of `raw`, then `as Int<N>`), where the loss is visible.

---

### 22.2 Analog functions and modules

#### 22.2.1 `State`

A unitless nature for states of order one.

```rust,complete
/// The potential of a `State` node: the value an integrator or a filter keeps.
pub struct Value;

/// The flow of a `State` branch: the rate its row balances.
pub struct Rate;

/// The state nature of the integrators and filters below: a node whose potential is a value and whose flow is a rate.
pub nature State;

impl Potential<Value> for State {
    const ABSTOL: f64 = 1u;
}

impl Flow<Rate> for State {
    const ABSTOL: f64 = 1n;
}

/// The value of the `State` branch from `a` to `b`, `b` left out the reference (§14.1).
pub fn pos<N: Potential<Value>>(a: N, b: Option<N>) -> f64 {
    potential(a, b)
}

/// The rate of the `State` branch from `a` to `b`, `b` left out the reference (§14.1).
pub fn rate<N: Flow<Rate>>(a: N, b: Option<N>) -> f64 {
    flow(a, b)
}
```

1. `pos(y)` is the potential probe and `rate(y)` the flow probe of a `State` node: two functions bounded by its quantities (§14.1).
2. A row written as `rate(y) +> residual` carries an equation of the node `y`, tested as that node's row (§17.1 rule 2),
   1 u by default.
3. A user state **SHOULD** be normalized to order one before it is placed on a `State` node (§4 rule 4).
4. `State` is the default nature of `idt`, `idtmod`, `slew`, `zi_nd` and `laplace_*`.

#### 22.2.2 `vt` and `multiplicity`

```rust,complete
/// The thermal voltage at the temperature `t`, in kelvin: a model passes the temperature it chose.
pub fn vt(t: f64) -> f64 {
    BOLTZMANN_CONSTANT * t / ELEMENTARY_CHARGE
}

/// The run's multiplicity: `Some(m)` when the run sets the session parameter `multiplicity`, `None` otherwise.
pub fn multiplicity() -> Option<f64> {
    simparam("multiplicity")
}
```

1. `vt(t)` is the thermal voltage at the temperature `t`, in kelvin. A model passes the temperature it chose, `vt(temperature().unwrap_or(AMBIENT_TEMPERATURE))` (§8.5.3).
2. It reads only environment that is constant during an analysis. It is callable everywhere, definitions included (§14).
3. `multiplicity() -> Option<f64>` is `simparam("multiplicity")`: `Some(m)` when the run sets the session parameter `multiplicity`, `None` otherwise. It is no core row (§8.5.2).

#### 22.2.3 `white_noise`, `flicker_noise`, `noise_table`

```rust,complete
pub module white_noise(psd: f64, name: Option<str>) -> f64 {
    noise(psd, name)
}

pub module flicker_noise(k: f64, exp: f64, name: Option<str>) -> f64 {
    noise(k / freq().powf(exp), name)
}

pub module noise_table<const N: usize>(name: Option<str>) -> f64 {
    table: [(f64, f64); N];
    noise(table_model(freq(), table, "1C"), name)
}
```

| Module | Power spectral density |
| --- | --- |
| `white_noise(psd, name)` | `psd` |
| `flicker_noise(k, exp, name)` | `k / f^exp`, with `f = freq()` |
| `noise_table(name) { table: … }` | piecewise linear in frequency through the `(frequency, psd)` pairs |

1. Each use is one instance, hence one noise source (§11.1). Two uses are independent. One instance read in two contributions is fully correlated.
2. `name` groups sources in reports. It has no effect on correlation.
3. `psd` is read only where the source is a source (§16.2). `flicker_noise` is never evaluated at `freq() == 0`.
4. `psd` is that of one copy: it is scaled by the multiplicity of the instance (§8.5.6), and by nothing else.

> **Resolution.** `table` is a param, an array passed to `table_model` by value (§1.4.6). The definition is `noise(table_model(freq(), table, "1C"), name)`: linear interpolation, the end values held outside the table (Verilog-AMS LRM 2.4 §4.6.4.3).

| Result | Equilibrium solve | Transient step | Jump solve | Small-signal sweep |
| --- | --- | --- | --- | --- |
| all three | 0; `psd` not read | 0; not read | 0; not read | 0 in `Ac`; in `Noise` a source of the density above |

#### 22.2.4 `limexp` and the limiting functions

```rust,complete
pub module limexp(x: f64) -> f64 {
    signal held: Tracked; // the operand, over time: `limit` reads its last iterate
    limit(held, |new, old| deltalim(new, old, 1.0)).exp()
}

analog for limexp {
    potential(held) +> x;
}

pub fn pnjlim(new: f64, old: f64, nvt: f64, vcrit: f64) -> f64 {
    if new > vcrit && (new - old).abs() > 2.0 * nvt {
        if old > 0.0 {
            let arg = (new - old) / nvt;
            if arg > 0.0 {
                old + nvt * (2.0 + (arg - 2.0).ln())
            } else {
                old - nvt * (2.0 + (2.0 - arg).ln())
            }
        } else {
            nvt * (new / nvt).ln()
        }
    } else if new < 0.0 {
        let arg = if old > 0.0 {
            -old - 1.0
        } else {
            2.0 * old - 1.0
        };
        if new < arg {
            arg
        } else {
            new
        }
    } else {
        new
    }
}

pub fn fetlim(new: f64, old: f64, vth: f64) -> f64 {
    let hi = (2.0 * (old - vth)).abs() + 2.0;
    let lo = (old - vth).abs() + 1.0;
    let vtox = vth + 3.5;
    let delv = new - old;
    if old >= vth {
        if old >= vtox {
            if delv <= 0.0 {
                if new >= vtox {
                    if -delv > lo {
                        old - lo
                    } else {
                        new
                    }
                } else if new > vth + 2.0 {
                    new
                } else {
                    vth + 2.0
                }
            } else if delv >= hi {
                old + hi
            } else {
                new
            }
        } else if delv <= 0.0 {
            if new > vth - 0.5 {
                new
            } else {
                vth - 0.5
            }
        } else if new < vth + 4.0 {
            new
        } else {
            vth + 4.0
        }
    } else if delv <= 0.0 {
        if -delv > hi {
            old - hi
        } else {
            new
        }
    } else if new <= vth + 0.5 {
        if delv > lo {
            old + lo
        } else {
            new
        }
    } else {
        vth + 0.5
    }
}

pub fn limvds(new: f64, old: f64) -> f64 {
    if old >= 3.5 {
        if new > old {
            if new < 3.0 * old + 2.0 {
                new
            } else {
                3.0 * old + 2.0
            }
        } else if new < 3.5 {
            if new > 2.0 {
                new
            } else {
                2.0
            }
        } else {
            new
        }
    } else if new > old {
        if new < 4.0 {
            new
        } else {
            4.0
        }
    } else if new > -0.5 {
        new
    } else {
        -0.5
    }
}

pub fn deltalim(new: f64, old: f64, delta: f64) -> f64 {
    new.clamp(old - delta, old + delta)
}
```

| Function | Bounds |
| --- | --- |
| `pnjlim` | the step of a junction voltage above `vcrit`, logarithmically in units of `nvt` |
| `fetlim` | the step of a gate voltage relative to the threshold `vth` |
| `limvds` | the step of a drain-source voltage |
| `deltalim` | the step to at most `delta` in either direction |

1. Each limiting function is a pure `fn(new, old) -> f64`, passed to `limit` directly or in a closure (§18).
2. A limiting function changes the Newton path, never the answer (§18 rule 5).
3. `limexp(x)` equals `x.exp()` at convergence. Per iteration its argument moves by at most 1.0.
4. `limexp` is one instance per use, holding one limiting site over its own signal. It vetoes convergence while active (§17.1.3).
5. For differentiation `limit` is transparent (§18 rule 3): the derivative of `limexp(x)` is `limexp(x)`.

> **Resolution.** `deltalim(new, old, delta)` is `new.clamp(old − delta, old + delta)`. `pnjlim`, `fetlim` and `limvds` are the ngspice functions of the same names (Appendix C.2) written in MSL, branch by branch; `pnjlim` has the forward-bias step of `DEVpnjlim` (for `vold > 0`, with `arg = (vnew − vold)/vt`: `vold + vt·(2 + ln(arg − 2))` when `arg > 0`, else `vold − vt·(2 + ln(2 − arg))`; for `vold <= 0`, `vt·ln(vnew/vt)`) and its reverse-bias branch (a `vnew < 0` below `−vold − 1`, or below `2·vold − 1` when `vold <= 0`, is raised to that bound). Their exact step is not observable at convergence and is not normative.

| Result | Equilibrium solve | Transient step | Jump solve | Small-signal sweep |
| --- | --- | --- | --- | --- |
| `limexp(x)` | bounded per iteration; `exp(x)` at convergence | the same | the same | `exp(x)` at the operating point, as a gain |

#### 22.2.5 `above`

A rising crossing that is also right at the operating point.

```rust,complete
/// A rising crossing of the potential of `a` that is also right at the operating point (§13 rule 5).
pub module above<N: Continuous>(a: N, ttol: Option<f64>, etol: Option<f64>) -> Event {
    cross(a, ttol: ttol, etol: etol) || (init() && potential(a) > 0.0)
}
```

1. `above(a)` fires when `cross(a)` fires (§13 rule 5).
2. `above(a)` also fires at `(0, 0)` when the potential of `a` is positive in the first equilibrium solution.
3. `ttol` and `etol` are those of `cross` (§17.3), passed by name. Left out, they are `None`.
4. A falling crossing is `above` of a signal that holds `-e`.
5. Each use is one instance, holding one `init`. It takes one carrier and no second: a branch or any other quantity is a signal first
   (§13 rule 12).

| At instants | Where time does not advance | Transient | Small-signal sweep |
| --- | --- | --- | --- |
| `above(a)` | at `(0, 0)` of the first point when `potential(a) > 0`; then when it rises through 0 between successive solves or sweep points | at `(0, 0)` when `potential(a) > 0`; then located in time; also across a jump and across the rounds of the operating point | none |

#### 22.2.6 `absdelta`

Fires at the start, and each time the potential of `a` has moved by `delta` since it last fired.

```rust,complete
/// Fires at the start, and each time the potential of `a` has moved by `delta` since it last fired.
pub module absdelta<N: Continuous>(a: N, delta: f64) -> Event {
    signal last: Bit<f64> = 0.0;
    signal rising: Tracked;
    signal falling: Tracked;
    let moved = init() || cross(rising) || cross(falling);
    moved
}

analog<N> for absdelta<N> {
    potential(rising) +> potential(a) - last - delta;
    potential(falling) +> last - delta - potential(a);
}

digital<N> for absdelta<N> {
    on moved {
        last <- potential(a);
    }
}
```

1. The first firing is `init()`. Its reaction commits `last <- potential(a)`, read at the first solution.
2. Later firings are located crossings of the potential of `a` through `last + delta` upward or `last − delta` downward.
3. Each firing re-seats `last`, which re-forms both signals' contributions.
4. `delta` **SHOULD** be positive. With `delta <= 0` each signal is positive once the potential has drifted from `last`. No rising crossing is then guaranteed.
5. The reaction probes, so each firing is a time point (§17.2). Each use is one instance, holding one `init`; its two crossings are of
   `Tracked` signals, so their default `etol` is the `ABSTOL` of `Tracked` (`1e-6`, §17.3).

| At instants | Where time does not advance | Transient | Small-signal sweep |
| --- | --- | --- | --- |
| `absdelta(a, d)` | at the first point; then when the potential of `a` has moved by `d` between successive solves or sweep points | at `(0, 0)`; then located in time | none |

#### 22.2.7 `last_crossing`

Time of the last rising crossing of the potential of `a`; `-1.0` before the first.

```rust,complete
/// Time of the last rising crossing of the potential of `a`; `-1.0` before the first.
pub module last_crossing<N: Continuous>(a: N) -> f64 {
    signal t: Bit<f64> = -1.0;
    t // a plain real, so analog may read it (§3.3.6)
}

digital<N> for last_crossing<N> {
    on cross(a) {
        t <- now();
    }
}
```

1. The result is a discrete value: piecewise constant, changing one microstep after each located crossing.
2. The recorded time is the tick the crossing was rounded up to (§15).
3. Only rising crossings are recorded. The falling ones are `last_crossing` of a signal that holds `-e`.
4. A crossing at the operating point is not recorded: `cross` needs two solutions (§16).
5. When `analog` reads the result, each update is a jump (§15.2). The jump moves no state.

| Result | Equilibrium solve | Transient step | Jump solve | Small-signal sweep |
| --- | --- | --- | --- | --- |
| `last_crossing(a)` | constant; `-1.0`, or `0.0` after a crossing between solves | constant during the step | constant | constant: no response |

#### 22.2.8 `idt`

The time integral of `x`, on a node whose nature gives the state its tolerance.

```rust,complete
pub module idt<S: Conservative = State>(x: f64, ic: Option<f64>, reset: Option<bool>) -> f64 {
    signal y: S;
    potential(y) // the result
}

analog<S> for idt<S> {
    let hold = reset.unwrap_or(false) || (ic.is_some() && is_static());
    if hold {
        potential(y) +> ic.unwrap_or(0.0);
    } else {
        flow(y) +> ddt(y) - x;
    }
}
```

| Argument | Meaning | Left out |
| --- | --- | --- |
| `x` | the integrand | required |
| `ic` | the value held in an equilibrium solve and while `reset` is true | no initial condition |
| `reset` | while true, the result is held at `ic`, or `0.0` | never reset |

Static semantics:

1. The branch `(y, gnd)` is a switch branch (§11 rule 2). Its selector is `hold`.
2. `reset` **MUST NOT** depend on a probe (§11 rule 3). It may read params, discrete carriers and the environment.
3. A discrete carrier read in `reset` or `ic` passes through `level` (§3.3.5).
4. `ic` and `x` are operands. They **MAY** probe and are differentiated (§8.3.1).
5. An instance **MAY** read its own result in `x`: `let y = idt(f(y));` is `y' = f(y)` (§8.3.5).
6. `S` selects the tolerances: the potential `abstol` of `S` tests the state and its row (§17.1 rule 2).

> **Amendment.** (question 50, decided 2026-12-24 by delegation) §22.2.1 rule 2 and §22.2.8 rule 6: the row of a state is the row of its node, so the potential `abstol` applies, not the flow `abstol`.

Dynamic semantics:

| Result | Equilibrium solve | Transient step | Jump solve | Small-signal sweep |
| --- | --- | --- | --- | --- |
| `ic` given, `reset` false | `ic` | `ic + ∫ x dt` | the integral is a state and is kept (§15.2.1) | `x / jω` |
| no `ic`, `reset` false | free; the row is `x = 0` | the equilibrium value `+ ∫ x dt` | kept | `x / jω` |
| `reset` true | `ic`, or `0.0` | `ic`, or `0.0` | forced to `ic`: a state made to jump (§15.2.2) | the response of `ic`; zero when `ic` is constant |

7. With no `ic`, the equilibrium row `x = 0` has a solution only inside a feedback loop. Otherwise the solve fails, naming the instance (§8.3).
8. When `reset` falls, integration continues from the held value (§15.2.1).
9. `idt` follows Verilog-AMS LRM 2.4 §4.5.4 with no rule of its own.

```rust,fragment
analog for Pi { v(outp) +> k1 * v(inp) + k2 * idt(v(inp), 0.0); }
```

```rust,fragment
let absorbed = idt::<Heat>(pwr(t), 0.0, reset: ph != Phase::Boiling);
```

#### 22.2.9 `idtmod`

The integral of `x` wrapped into `[lo, lo + modulus)`, with `lo = offset.unwrap_or(0.0)`.

```rust,complete
pub module idtmod<S: Conservative = State>(x: f64, ic: Option<f64>, modulus: f64, offset: Option<f64>) -> f64 {
    signal base: Bit<Option<f64>>; // where the integral was last seated; None before the first wrap
    signal seat: Bit = false; // true for the one microstep that seats it
    signal over: Tracked; // positive over the top of the interval
    signal under: Tracked; // positive under its bottom
    let lo = offset.unwrap_or(0.0);
    let start = lo + (ic.unwrap_or(0.0) - lo).rem_euclid(modulus);
    let acc = idt::<S>(x, base.unwrap_or(start), reset: seat);
    // `acc` rests on the excluded top until the crossing of `over` passes it: both ends are one value of the range
    if acc >= lo + modulus {
        acc - modulus
    } else {
        acc
    }
}

analog<S> for idtmod<S> {
    potential(over) +> acc - lo - modulus;
    potential(under) +> lo - acc;
}

digital<S> for idtmod<S> {
    on cross(over) {
        base <- Some(acc - modulus);
        seat <- true;
    } // over the top
    on cross(under) {
        base <- Some(acc + modulus);
        seat <- true;
    } // under the bottom
    on seat.rise() {
        seat <- false;
    }
}
```

1. `ic` is not trailing, so it is always written: a value, or `None` (§3.2.2).
2. The initial value is `start`: `ic`, or `0.0`, wrapped into the range.
3. A wrap takes three microsteps of one instant:

| Microstep | Applied | Effect |
| --- | --- | --- |
| `n` | — | a `cross` fires; its reaction commits `base` and `seat <- true` |
| `n + 1` | `base`, `seat` high | `seat` passes through high: a zero-width solve at the instant reads it, and there `idt` forces its node to `base` (§15.2.2, §15.2.4); `seat.rise()` commits `seat <- false` |
| `n + 2` | `seat` low | read by the first step after the instant: the integral continues from `base` (§15.2.1) |

4. The seated value lies inside the range. Neither `cross` fires again at that instant.
5. The state never grows, so its tolerances stay meaningful for any run length.
6. The result is discontinuous at a wrap. Edges **SHOULD** be taken from offset crossings of the result, not from the wrap (Appendix D.7).
7. `modulus` is not checked. With `modulus == 0.0`, `start` is not finite and the solve fails (§17.1).

| Result | Equilibrium solve | Transient step | Jump solve | Small-signal sweep |
| --- | --- | --- | --- | --- |
| `idtmod(x, ic, modulus, offset)` | `start`, or the last seated `base` | the wrapped integral | kept, except when seated | `x / jω` |

```rust,fragment
let ph = idtmod(f0 + kvco * v(vctl), 0.0, 1.0, -0.5);    // phase in [-0.5, 0.5)
```

#### 22.2.10 `slew`

Follows `x` with a bounded rate of change.

```rust,complete
#[derive(Repr, PartialEq)]
enum Slewing {
    Track,
    Up,
    Down,
}

pub module slew(x: f64, rise: Option<f64>, fall: Option<f64>) -> f64 {
    signal y: State;
    signal mode: Bit<Slewing> = Slewing::Track;
    signal xin: Tracked; // the operand, over time
    signal climb: Tracked; // positive while x runs away upward
    signal fall_away: Tracked; // positive while x runs away downward
    signal gap: Tracked; // the output less the operand
    signal gap_back: Tracked;
    let (r, f) = (rise.unwrap_or(inf), fall.unwrap_or(inf));
    let dx = ddt(xin);
    pos(y)
}

analog for slew {
    potential(xin) +> x;
    potential(climb) +> if rise.is_some() {
        dx - r
    } else {
        -1.0
    };
    potential(fall_away) +> if fall.is_some() {
        -dx - f
    } else {
        -1.0
    };
    potential(gap) +> pos(y) - x;
    potential(gap_back) +> x - pos(y);
    match mode {
        Slewing::Track => {
            pos(y) +> x;
        },
        Slewing::Up => {
            rate(y) +> ddt(y) - r;
        },
        Slewing::Down => {
            rate(y) +> ddt(y) + f;
        },
    }
}

digital for slew {
    on above(climb) && mode == Slewing::Track {
        mode <- Slewing::Up;
    } // x runs away upward
    on above(fall_away) && mode == Slewing::Track {
        mode <- Slewing::Down;
    }
    on (cross(gap) || cross(gap_back)) && mode != Slewing::Track {   // caught up
        mode <- if dx > r { Slewing::Up } else if dx < -f { Slewing::Down } else { Slewing::Track };
    }
}
```

| Argument | Meaning | Left out |
| --- | --- | --- |
| `x` | the input; an operand, so it **MAY** probe (§8.1) | required |
| `rise` | the largest upward rate, a positive number | no bound |
| `fall` | the largest downward rate, given as a positive number | no bound |

1. In `Track` the result equals `x`. In `Up` it rises at `rise`; in `Down` it falls at `fall`.
2. The pattern is that of §11.2: a switch branch selected by a `Bit`, flipped by located crossings. The result is exact.
3. Entering a limited mode is a jump in which `pos(y)` is a state and stays (§15.2.1).
4. When the output catches up with `x`, the reaction re-selects the mode from the current `dx`.
5. `slew` follows Verilog-AMS LRM 2.4 §4.5.9.

| Result | Equilibrium solve | Transient step | Jump solve | Small-signal sweep |
| --- | --- | --- | --- | --- |
| `slew(x, rise, fall)` | `x`: `ddt` is 0, so the mode stays `Track` | `x`, or a ramp at the bound | continuous when the mode changes | the response of `x` in `Track`; zero in `Up` or `Down` |

#### 22.2.11 `transition`

Ramps a piecewise-constant input: a delay `td`, then a straight edge of `tr` (up) or `tf` (down).

```rust,complete
pub module transition(in x: Bit<f64>, td: Option<f64>, tr: Option<f64>, tf: Option<f64>) -> f64 {
    signal xd: Bit<f64> = 0.0; // x after the delay
    signal y0: Bit<f64> = 0.0; // output where the current edge began
    signal y1: Bit<f64> = 0.0; // where it ends
    signal t0: Bit<f64> = 0.0; // when it began
    signal dt: Bit<f64> = 0.0; // its duration; 0.0 at rest
    xd = x after td.unwrap_or(0.0);
    let (a, b, s, d) = (y0, y1, t0, dt);
    let y = if is_static() {
        x
    } else if d > 0.0 {
        a + (b - a) * ((now() - s) / d).clamp(0.0, 1.0)
    } else {
        b
    };
    y
}

digital for transition {
    on at(t0 + dt) && dt > 0.0 {
        dt <- 0.0;
    } // the far corner
    on x.changed() && is_static() {
        y0 <- x;
        y1 <- x;
    } // no delay to wait out, no ramp: at rest on x
    on xd.changed() && !is_static() {                    // written last: wins a tie (§12.1.2)
        let to = xd;
        y0 <- y; y1 <- to; t0 <- now();
        dt <- if to > y { tr.unwrap_or(0.0) } else if to < y { tf.unwrap_or(0.0) } else { 0.0 };
    }
}
```

In the `T?` spelling of §1.2.15 the signature reads `transition(in x: Bit<f64>, td: f64?, tr: f64?, tf: f64?) -> f64`.

| Argument | Meaning | Left out |
| --- | --- | --- |
| `x` | the input, an `in` port: a discrete expression (§8.1) | required |
| `td` | transport delay before each edge starts | `0.0` |
| `tr` | duration of a rising edge | `0.0`: a step |
| `tf` | duration of a falling edge | `0.0`: a step |

Static semantics:

1. `x` is bound to an `in` port. The argument is an anonymous definition and **MUST NOT** probe (§8.1). `transition(v(a), …)` is an error at the call.
2. An expression over carriers passed as `x` is read directly (Appendix D.4).
3. The result reads `now()`. It **MUST NOT** be read in a definition (§8.2.5).

Dynamic semantics:

4. A change of `x` reaches `xd` after `td`, by transport delay (§12.1.4).
5. Each change of `xd` starts an edge from the current output to the new value.
6. A change that arrives mid-ramp starts from the current output.
7. `xd` starts at `0.0` and takes the first value of `x` after `td`. The output is already at the value of `x` there (rule 10: an equilibrium solve gives the input), so no ramp starts at the first value; the first change of `xd` after it starts an edge from the current output, as rule 5 says.
8. The state carriers `y0`, `y1`, `t0` and `dt` start at `0.0`: the output is at rest at `0.0`.
9. Both corners of every edge are changes of carriers that `analog` reads. The solver lands on them (§17.2).
10. In an equilibrium solve the result is the input (Verilog-AMS LRM 2.4 §4.5.8). The first edge leaves from there with no ramp.
11. The seed tests `is_static()`, not `init()`: an input committed at `(0, 1)` is still followed (§22.2.12).
12. A transient continued under §16.4 keeps `xd`, `t0` and `dt`. An edge in progress finishes.

| Result | Equilibrium solve | Transient step | Jump solve | Small-signal sweep |
| --- | --- | --- | --- | --- |
| `transition(x, td, tr, tf)` | `x` | the ramp at `now()`, or the resting value | the value at `now()`; a corner moves nothing | constant: no response (§11.1) |

```rust,fragment
let ramp = transition(vref * (code as f64) / 256.0, 0.0, tedge, tedge);
```

#### 22.2.12 `zi_nd`

A discrete-time filter sampled every `period`:
`y[n] = Σ num[k]·x[n−k] − Σ den[k]·y[n−1−k]`.

```rust,complete
pub module zi_nd<const N: usize, const D: usize>(x: f64, period: f64) -> f64 {
    num: [f64; N];
    den: [f64; D]; // den[k] is the coefficient of y[n−1−k]
    signal xs: [Bit<f64>; N] = [0.0; N]; // xs[k] = x[n−1−k]
    signal ys: [Bit<f64>; D] = [0.0; D]; // ys[k] = y[n−1−k]
    signal vout: Bit<f64> = 0.0; // the current sample y[n]
    signal y: State;
    signal xin: Tracked; // the operand, over time: `delay` reads its past
    let sampled = analysis(Analysis::Transient) && !is_static();
    pos(y)
}

digital<N, D> for zi_nd<N, D> {
    on settle() && is_static() {          // the history of a steady input, read by the first step (§15)
        vout <- pos(y);
        for k in 0..N { xs[k] <- x; }
        for k in 0..D { ys[k] <- pos(y); }
    }
    on every(period, period) {
        let acc = num[0] * x;
        for k in 1..N {
            acc += num[k] * xs[k - 1];
        }
        for k in 0..D {
            acc -= den[k] * ys[k];
        }
        vout <- acc;
        xs[0] <- x;
        for k in 1..N {
            xs[k] <- xs[k - 1];
        }
        if D > 0 {
            ys[0] <- acc;
        }
        for k in 1..D {
            ys[k] <- ys[k - 1];
        }
    }
}

analog<N, D> for zi_nd<N, D> {
    potential(xin) +> x;
    if sampled {
        pos(y) +> vout;
    } else {
        let acc = 0.0;
        for k in 0..N {
            acc += num[k] * delay(xin, k as f64 * period);
        }
        for k in 0..D {
            acc -= den[k] * delay(y, (k + 1) as f64 * period);
        }
        rate(y) +> pos(y) - acc; // the row of y: y = Σ num·x(t−kT) − Σ den·y(t−(k+1)T)
    }
}
```

> **Resolution.** The sample carrier is named `vout` here. The design names it `out`, which is a reserved word (Appendix A.1).

> **Resolution.** At each placement, `period` **MUST** be a discrete expression that is constant during an analysis. `at` (§13 rule 11) and the `td` of `delay` (§14.6.2) require it, per instance, after operands are substituted.

1. The transfer function is `H(z) = Σ num[k]·z^−k / (1 + Σ den[k]·z^−(k+1))`. The leading denominator coefficient is 1 and is not written.
2. `num` and `den` are params, given in a param block: `zi_nd(v(inp), 1u) { num: [0.5, 0.5], den: [] }`.
3. `N` and `D` are const generics, inferred from the arrays. `num` and `den` are not structural; `N` and `D` are.
4. The branch `(y, gnd)` is a switch branch selected by `sampled`, which is constant during a solve.
5. While a transient runs, the filter is sampled state. Samples are taken at `period, 2·period, …`.
6. Each sample changes `vout`, which `analog` reads: a time point and a jump (§17.2). The reaction probes `x` there.
7. In every other solve the same transfer is written with `delay` (§11.1).
8. The sampled state is seeded by the operating point's `settle`. The seed reads the settled solution, so `t = 0` is consistent.
9. The seed tests `is_static()`, not `init()`. A flip-flop held in reset commits its `q` at `(0, 1)`, after `init()` has fired.
10. Around a periodic trajectory the linearization uses the `delay` form (§16.3). This is intended.
11. `zi_nd` follows Verilog-AMS LRM 2.4 §4.5.12.

| Result | Equilibrium solve | Transient step | Jump solve | Small-signal sweep |
| --- | --- | --- | --- | --- |
| `zi_nd(x, period)` | `H(1)·x`: every `delay` is identity | `vout`, piecewise constant | `vout`, after the sample is applied | `H(exp(jω·period))·x` |

In an analysis run at a transient's last instant rule 7 holds and rule 8 does not: §16.4 rule 2.

> **Amendment.** (question 8, decided 2026-12-24 by delegation) §22.2.12: a filter with no pole, `den: []`, is legal: the printed definition writes `ys[0]` only when `D > 0`.

#### 22.2.13 `zi_np`, `zi_zd`, `zi_zp`

Discrete-time filters given by roots. Each converts its roots to coefficients at elaboration and places one `zi_nd`.

```rust,complete
/// True when each complex root has its conjugate as often as itself.
fn conjugate_closed<const N: usize>(roots: [(f64, f64); N]) -> bool {
    roots.iter().all(
        |r| r.1 == 0.0 || roots.iter().filter(|c| c.0 == r.0 && c.1 == -r.1).count() == roots.iter().filter(|c| c.0 == r.0 && c.1 == r.1).count(),
    )
}

/// Coefficients, ascending in `q = z^−1`, of the product of `1 − ρ·q` over the roots.
fn poly_q<const N: usize>(roots: [(f64, f64); N]) -> [f64; N + 1] {
    let c = [(0.0, 0.0); N + 1];
    c[0] = (1.0, 0.0);
    for n in 0..N {
        let (a, b) = roots[n];
        for k in (1..=n + 1).rev() {
            let (pr, pi) = c[k - 1];
            c[k] = (c[k].0 - (a * pr - b * pi), c[k].1 - (a * pi + b * pr));
        }
    }
    let re = [0.0; N + 1];
    for k in 0..=N {
        re[k] = c[k].0;
    }
    re
}

/// The same product without its leading 1: the `den` of `zi_nd` (§22.2.12 rule 1).
fn den_q<const D: usize>(poles: [(f64, f64); D]) -> [f64; D] {
    let c = poly_q(poles);
    let d = [0.0; D];
    for k in 0..D {
        d[k] = c[k + 1];
    }
    d
}

pub module zi_zp<const N: usize, const D: usize>(x: f64, period: f64) -> f64 {
    zeros: [(f64, f64); N] where conjugate_closed(zeros);
    poles: [(f64, f64); D] where conjugate_closed(poles);
    zi_nd::<{ N + 1 }, D>(x, period) { num: poly_q(zeros), den: den_q(poles) }
}

pub module zi_zd<const N: usize, const D: usize>(x: f64, period: f64) -> f64 {
    zeros: [(f64, f64); N] where conjugate_closed(zeros);
    den: [f64; D];
    zi_nd::<{ N + 1 }, D>(x, period) { num: poly_q(zeros), den }
}

pub module zi_np<const N: usize, const D: usize>(x: f64, period: f64) -> f64 {
    num: [f64; N];
    poles: [(f64, f64); D] where conjugate_closed(poles);
    zi_nd::<N, D>(x, period) { num, den: den_q(poles) }
}
```

1. A root is a pair `(real, imaginary)`. A root `ρ` contributes the factor `1 − ρ·z^−1` (Verilog-AMS LRM 2.4 §4.5.12). The imaginary parts of the product cancel when the roots are conjugate-closed, so the coefficients are the real parts.
2. A complex root **MUST** appear with its conjugate. Otherwise the `where` of the param is false: `E0317`.
3. `num` and `den` follow the convention of `zi_nd` (§22.2.12 rule 1).
4. Behavior in every analysis is that of the `zi_nd` placed.

> **Resolution.** Roots are params, so the conversion to coefficients is an elaboration constant (§8.2).

#### 22.2.14 `laplace_nd`, `laplace_np`, `laplace_zd`, `laplace_zp`

Continuous-time filters `H(s)`, with one internal `State` node per pole.

```rust
/// Coefficients, ascending in `s`, of the product of `1 − s/ρ`; a root at zero gives the factor `s`.
fn poly_s<const N: usize>(roots: [(f64, f64); N]) -> [f64; N + 1] {
    let c = [(0.0, 0.0); N + 1];
    c[0] = (1.0, 0.0);
    for n in 0..N {
        let (a, b) = roots[n];
        let zero = a == 0.0 && b == 0.0;
        let m = a * a + b * b;
        let (ia, ib) = if zero {
            (0.0, 0.0)
        } else {
            (a / m, -b / m)
        }; // 1/ρ
        for k in (1..=n + 1).rev() {
            let (pr, pi) = c[k - 1];
            c[k] = if zero {
                (pr, pi)
            } else {
                (c[k].0 - (ia * pr - ib * pi), c[k].1 - (ia * pi + ib * pr))
            };
        }
        if zero {
            c[0] = (0.0, 0.0);
        }
    }
    let re = [0.0; N + 1];
    for k in 0..=N {
        re[k] = c[k].0;
    }
    re
}

pub module laplace_nd<const N: usize, const D: usize>(x: f64) -> f64 where D >= 1 && N <= D {
    num: [f64; N];
    den: [f64; D] where den[D - 1] != 0.0;
    signal w: [State; D - 1]; // w[k]: the k-th derivative of W, where den(s)·W = x
    signal y: State; // the output num(s)·W, a node: a closure reads no carrier (§3 rule 7)
    let top = if D > 1 {
        ddt(w[D - 2])
    } else {
        x / den[0]
    };
    pos(y)
}

analog<N, D> for laplace_nd<N, D> {
    let sum = 0.0;
    for k in 0..N {
        sum += num[k] * if k + 1 < D {
            pos(w[k])
        } else {
            top
        };
    }
    pos(y) +> sum;
    for k in 0..D - 1 {
        if k + 2 < D {
            rate(w[k]) +> ddt(w[k]) - pos(w[k + 1]);
        }
    }
    if D > 1 {
        let acc = den[D - 1] * top - x;
        for j in 0..D - 1 {
            acc += den[j] * pos(w[j]);
        }
        rate(w[D - 2]) +> acc; // the row of the last state: den(s)·W = x
    }
}

pub module laplace_zp<const N: usize, const D: usize>(x: f64) -> f64 where N <= D {
    zeros: [(f64, f64); N] where conjugate_closed(zeros);
    poles: [(f64, f64); D] where conjugate_closed(poles);
    laplace_nd::<{ N + 1 }, { D + 1 }>(x) { num: poly_s(zeros), den: poly_s(poles) }
}

pub module laplace_zd<const N: usize, const D: usize>(x: f64) -> f64 where N < D {
    zeros: [(f64, f64); N] where conjugate_closed(zeros);
    den: [f64; D];
    laplace_nd::<{ N + 1 }, D>(x) { num: poly_s(zeros), den }
}

pub module laplace_np<const N: usize, const D: usize>(x: f64) -> f64 where N <= D + 1 {
    num: [f64; N];
    poles: [(f64, f64); D] where conjugate_closed(poles);
    laplace_nd::<N, { D + 1 }>(x) { num, den: poly_s(poles) }
}
```

1. In the `nd` form, `H(s) = Σ num[k]·s^k / Σ den[k]·s^k`, coefficients in ascending powers of `s`.
2. A root `ρ` contributes the factor `1 − s/ρ`. A root at zero contributes the factor `s` (Verilog-AMS LRM 2.4 §4.5.11).
3. A complex root **MUST** appear with its conjugate. The leading denominator coefficient of `laplace_nd` **MUST** be non-zero (`den[D - 1] != 0.0`): `den: [1.0, 0.0]` would give `H(s) = s`, improper, with fewer poles than the `D - 1` states of rule 5. A zero leading coefficient (so also a denominator that is identically zero) is an error. Each is a false `where` of the param: `E0317`.
4. `laplace_nd` requires `D >= 1` and `N <= D`: a proper transfer function. A placement that breaks it is `E0317`.
5. The filter is realized with `ddt` on internal `State` nodes, in the controllable canonical form. Its states obey the jump rule (§15.2.1). With `D == 1` there is no state and the result is `num[0] * x / den[0]`.
6. `x` is an operand: it **MAY** probe and is differentiated.
7. Applied to a noise result, the filter is `H(jω)·n` (§11.1).

> **Resolution.** The transfer function and the number of states are normative; the controllable canonical form is the definition above.

| Result | Equilibrium solve | Transient step | Jump solve | Small-signal sweep |
| --- | --- | --- | --- | --- |
| `laplace_*(x)` | `H(0)·x`; with a pole at zero the output is free, as for `idt` without `ic` | the response of `H(s)` to `x` | states kept | `H(jω)·x` |

#### 22.2.15 `table_model`

Interpolates a table of samples.

```rust
pub extern "intrinsic" fn table_model<const N: usize>(
    x: f64,
    #[stage(const)]
    table: [(f64, f64); N],
    #[stage(const)]
    control: str,
) -> f64;
```

1. `table` holds `(abscissa, value)` pairs with strictly increasing abscissae. Otherwise `E0704`.
2. `control` is one interpolation character, then zero, one or two extrapolation characters (Verilog-AMS LRM 2.4 §9.21).

| Position | Character | Meaning |
| --- | --- | --- |
| interpolation | `1` | linear |
| | `2` | quadratic spline |
| | `3` | cubic spline |
| | `D` | the closest sample, no interpolation |
| extrapolation | `C` | constant: the end value |
| | `L` | linear, with the end slope |
| | `E` | error: `E0705` when `x` is outside the table |

3. One extrapolation character applies to both ends. Two apply to the low end, then the high end. None is `L` at both.
4. Any other control string is `E0703`.
5. The function is pure. Inside `analog` it is differentiated through (§3 rule 1); its derivative is that of the interpolant.
6. `E0705` is a panic (§1 rule 11): it fails the analysis. The diagnostic **MUST** name the instance and the call, and the call is named by its position, `file:line:column` of the call in the source.
7. A table is usually a `const` read from a file (§20, §22.6.4).
8. The end conditions of the splines `2` and `3` are implementation-defined and **MUST** be documented (G.64).

> **Resolution.** `table_model` reads the characters of `control`, so it is `extern "intrinsic"` (§22) and rules 1 to 8 are its contract. It covers one dimension, which is every use in this specification. The control-string table is that of Verilog-AMS LRM 2.4 §9.21 restricted to one dimension.

```rust,fragment
const IV: [(f64, f64); 64] = parse_table(include_str("diode_iv.tbl"));
analog for MeasuredDiode { i(a, k) +> table_model(v(a, k), IV, "3E"); }   // cubic, error outside
```

#### 22.2.16 `db10`, `db20`

```rust,complete
pub fn db10(x: f64) -> f64 {
    10.0 * x.log10()
} // a power ratio

pub fn db20(x: f64) -> f64 {
    20.0 * x.abs().log10()
} // an amplitude ratio
```

1. Both are pure functions over values, callable anywhere.
2. `db10` of a non-positive number and `db20(0.0)` are not finite. In `analog` that fails the solve (§17.1).

> **Resolution.** `db20` takes the magnitude, so a sign inversion does not make a gain undefined (`target("gain_db", db20(v(vo) / v(vi)) - 40.0)`, §19).

#### 22.2.17 `normal`

One step of a pseudo-random generator with a normal distribution.

```rust,complete
/// One step of SplitMix64: a uniform real in [0, 1) and the next state.
fn uniform(rng: u64) -> (f64, u64) {
    let s = rng + 0x9E3779B97F4A7C15;
    let z = (s ^ (s >> 30)) * 0xBF58476D1CE4E5B9;
    let z = (z ^ (z >> 27)) * 0x94D049BB133111EB;
    let z = z ^ (z >> 31);
    ((z >> 11) as f64 / 9007199254740992.0, s)
}

pub fn normal(rng: u64, mean: f64, sigma: f64) -> (f64, u64) {
    let (a, s1) = uniform(rng);
    let (b, s2) = uniform(s1);
    let z = (-2.0 * (1.0 - a).ln()).sqrt() * (2.0 * PI * b).cos();
    (mean + sigma * z, s2)
}
```

1. `normal` is pure: the sample and the next state are functions of the arguments alone.
2. The first component is the sample. The second is the next generator state.
3. With `sigma == 0.0` the sample is `mean`.
4. The state is kept by the caller, in a signal. A model's random sequence is therefore a function of its seed param.

> **Resolution.** The generator is the one written above: SplitMix64 for two uniform draws and Box-Muller for the sample (`1.0 - a` is in `(0, 1]`, so the logarithm is finite). Integer arithmetic wraps (§1 rule 6).

```rust,fragment
on clk.changed() {
    let (j, next) = normal(rng, 0.0, jitter);
    rng <- next;
    clk <- !clk after period / 2.0 + j;
}
```

---

#### 22.2.18 `Charge`, `Flux`, `Tracked`

The natures of a value kept over time: a value has no memory, a carrier has, and these are the carriers of a charge, of a flux
linkage and of any other value.

```rust,complete
/// The quantity of a charge.
pub struct Coulomb;

/// The quantity of a flux linkage.
pub struct Weber;

/// A charge, a signal-flow nature: one potential, no flow. A capacitor declares `signal q: Charge`, contributes its charge once,
/// and reads the rate of that node (§6 rule 19).
pub nature Charge;

impl Potential<Coulomb> for Charge {
    const UNITS: str = "C";
    const ABSTOL: f64 = 1e-14;
}

/// A flux linkage, a signal-flow nature, for an inductor.
pub nature Flux;

impl Potential<Weber> for Flux {
    const UNITS: str = "Wb";
    const ABSTOL: f64 = 1e-14;
}

/// Any value kept over time: a threshold crossed, a limited junction voltage, a past kept for a model. `Value` is the quantity of
/// `State` (§22.2.1).
pub nature Tracked;

impl Potential<Value> for Tracked {
    const ABSTOL: f64 = 1u;
}

/// The charge of the node `a`, against `b` or, `b` left out, the reference (§14.1).
pub fn charge<N: Potential<Coulomb>>(a: N, b: Option<N>) -> f64 {
    potential(a, b)
}

/// The flux linkage of the node `a`, against `b` or, `b` left out, the reference (§14.1).
pub fn flux<N: Potential<Weber>>(a: N, b: Option<N>) -> f64 {
    potential(a, b)
}
```

1. A node of these natures is a signal-flow node (§6 rule 2): `impl Flow` for them is absent, so `flow(q)` and `i(q)` are an
   unsatisfied bound (`E0187`, §6 rule 10). It has one potential driver, and a contribution to it is `charge(q) +> expr;`,
   `flux(phi) +> expr;` or `potential(t) +> expr;`.
2. A node of these natures is explicit (§6 rule 19) whenever its expression does not read it: the usual case, so none of the
   three adds an unknown.
3. A model declares its own such natures and probes the same way (§22 rule 3): a `signal q: Charge` of a capacitor is nothing
   `std` alone can write.
4. `Tracked` is the nature of "the value of an expression kept over time": `signal over: Tracked; potential(over) +> v(inp) -
   threshold;`. A `let` names a value at an instant; a `signal` names a value over time.

### 22.3 Strengths and ready-made net modules

High impedance, strengths and resolution by strength are a value type and an `impl Resolve` (§4 rule 8, §5.2). None is a language feature, and the library declares **no net nature**: a model declares the nature of its net and gives it the capability (§3.7.13). This section holds what such a nature needs, a type for what is driven, a resolution function, and the modules that drive.

#### 22.3.1 `Strength`, `Driven`

```rust,complete
/// How hard a drive holds its level. Verilog's drive strengths (IEEE 1364), without charge storage.
#[derive(Repr, PartialEq, PartialOrd)]
pub enum Strength {
    HighZ,
    Weak,
    Pull,
    Strong,
    Supply,
}

/// What a module drives into a net that resolves by strength: a level and how hard it is held.
#[derive(Repr)]
pub struct Driven {
    pub v: Logic,
    pub s: Strength,
}

impl Driven {
    pub const Z: Driven = Driven { v: Logic::Z, s: Strength::HighZ }; // not driving
    pub fn strong(v: bool) -> Driven {
        Driven { v: Logic::from(v), s: Strength::Strong }
    }
    pub fn pull(v: bool) -> Driven {
        Driven { v: Logic::from(v), s: Strength::Pull }
    }
    pub fn weak(v: bool) -> Driven {
        Driven { v: Logic::from(v), s: Strength::Weak }
    }
    pub fn supply(v: bool) -> Driven {
        Driven { v: Logic::from(v), s: Strength::Supply }
    }
}

impl Default for Driven {
    fn default() -> Driven {
        Driven::Z
    }
}
```

1. A **strength** is a value of `Strength`. The order is `HighZ < Weak < Pull < Strong < Supply`.
2. **High impedance** is the value `Driven::Z`: strength `HighZ`, level Z. It is the drive of a module that is not driving. A drive that is `HighZ` is a drive that is present; a drive that is absent is not received by `resolve` at all (§4 rule 15).
3. `Driven` reads as a `Logic` through `.v` and as a `Strength` through `.s`. A reader tells *undriven* (`Driven::Z`), *contended* (X at a strength) and *kept* (a `Weak` level) apart by `.v` and `.s` (Appendix F.4).
4. A strength is a field of the type driven, never a state of the logic and never a second trait: a nature that resolves by strength is `impl Resolve<Driven> for N`, and a nature that resolves any other pair (a level and a delay, a level and a source) declares its own driven type the same way.

#### 22.3.2 `Driven::strongest`

```rust
impl Driven {
    /// The strongest drive wins; equal strongest drives that disagree give X. A HighZ drive is left out.
    pub fn strongest<const N: usize>(d: [Driven; N]) -> Driven {
        d.iter().filter(|x| x.s != Strength::HighZ).fold(
            Driven::Z,
            |a, x| {
                if x.s > a.s {
                    x
                } else if x.s < a.s {
                    a
                } else if same(a.v, x.v) {
                    a
                } else {
                    Driven { v: Logic::X, s: a.s }
                }
            },
        )
    }
}
```

| Drives | `strongest` |
| --- | --- |
| none, or all `HighZ` | `Driven::Z` |
| one strongest drive | that drive |
| several of the greatest strength, same level | that level, that strength |
| several of the greatest strength, levels differ | X, that strength |

1. The result does not depend on the order of the drives. `strongest([x, x])` equals `x`.
2. A conflict is a value: two `Strong` drives that disagree give `Driven { v: Logic::X, s: Strength::Strong }` and nothing stops. A loop of drives that never settles is an instability, which is an error (`E0511`, §8.2.3).
3. A net nature uses it as its `impl`: `impl Resolve<Driven> for Sda { fn resolve<const N: usize>(drives: [Driven; N]) -> Driven { Driven::strongest(drives) } }`.
4. `w.others()` of such a nature is `strongest` over every drive but this module's own (§5.2).

#### 22.3.3 Why five strengths

The set of `Strength` is the smallest under which every module of this section keeps its meaning: a pull-up that an open-drain driver overrides, a keeper that a pull-up overrides (`Weak` under `Pull`), and a rail that a gate cannot fight (`Supply`). Because a net is a nature the model declares and `Resolve` is generic over the driven type, the set is only what the shipped `Driven`, `strongest` and modules use; a model that needs more declares its own enum and nature.

The literature, as far as it could be confirmed against its document:

- IEEE 1364-2005 defines eight strength levels, `supply`, `strong`, `pull`, `large`, `weak`, `medium`, `small` and `highz`; the Verilog-AMS LRM 2.4 (§9.22.3, `$driver_strength`, Figure 9-3) maps them to the coding of IEEE 1364-2005 subclauses 7.10 and 7.11, and lets a connect module read the strength of each driver of a signal (§9.22.1 to §9.22.3). `large`, `medium` and `small` are the strengths of charge storage; the five of this section are Verilog's drive strengths without it.
- IEEE 1800 §6.6.7 declares user-defined net types whose resolution function the user names; that is the closest precedent for a net nature with a user `impl Resolve`.
- IEEE 1164 (`std_ulogic`) has nine values: three forcing, three weak, `Z`, `U` and `-`, and a resolved subtype whose resolution is an ordinary function. It has one weak level, enough for a pull-up and no more.
- The ngspice manual (§8.6.1, the XSPICE digital node type) has twelve values, the states 0, 1 and U each at a strength strong, resistive, high impedance or undetermined; its `real` node type (§8.6.2) resolves by summing, as `sum` below does.

Of these, only Verilog passes two real levels, and its extra three exist for charge storage and resistive switches, which no module here models.

#### 22.3.4 `sum`

A real-valued net whose drivers add: the function of the `impl Resolve<f64>` of a summing nature the model declares.

```rust,complete
pub fn sum<const N: usize>(d: [f64; N]) -> f64 {
    d.iter().sum()
}
```

1. The drives are added in the order of their instance paths (§4 rule 2). The result is a function of the source.
2. With no drive the value is `0.0`.

#### 22.3.5 `Tribuf`, `Pullup`, `Pulldown`

Each module takes a net of any nature that implements `Resolve<Driven>`: `W: Nature + Resolve<Driven>`.

```rust,complete
pub module Tribuf<W: Nature + Resolve<Driven>>(w: W, in d: Bit, in oe: Bit) {
    w = if oe {
        Driven::strong(d)
    } else {
        Driven::Z
    };
}

pub module Pullup<W: Nature + Resolve<Driven>>(w: W) {
    w = Driven::pull(true);
}

pub module Pulldown<W: Nature + Resolve<Driven>>(w: W) {
    w = Driven::pull(false);
}
```

| Module | Drive |
| --- | --- |
| `Tribuf`, `oe` high | `Driven::strong(d)` |
| `Tribuf`, `oe` low | `Driven::Z` |
| `Pullup` | `Driven::pull(true)`, constant |
| `Pulldown` | `Driven::pull(false)`, constant |

1. Each module holds one drive of its net, a definition (§8.2).
2. A pull wins only while every stronger drive is released (Appendix E.7).

#### 22.3.6 `Keeper`

A bus keeper (Verilog `trireg`): holds the last driven level, weakly.

```rust,complete
pub module Keeper<W: Nature + Resolve<Driven>>(w: W) {
    signal last: Bit<Logic> = Logic::X;
    w = Driven { v: last, s: Strength::Weak };
}

digital<W> for Keeper<W> {
    on w.changed() {
        let seen = w.others().v; // what the others drive, without this keeper
        if seen.to_bit().is_some() {
            last <- seen; // remember only a 0 or a 1
        }
    }
}
```

1. The keeper records the level the other drives give whenever the net changes and that level is 0 or 1.
2. Its own drive is `Weak`, and `others()` leaves it out, so it never records itself.
3. `last` starts at X. Until a 0 or a 1 has been seen the keeper drives a weak X: the model says it has never been driven, which a `bool` could not.
4. The `digital` block repeats the module's generic names, `digital<W> for Keeper<W>` (§10 rule 6).

#### 22.3.7 `Tran`

A bidirectional pass gate (Verilog `tranif1`).

```rust,complete
pub module Tran<W: Nature + Resolve<Driven>>(a: W, b: W, in en: Bit) {
    a = if en {
        b.others()
    } else {
        Driven::Z
    };
    b = if en {
        a.others()
    } else {
        Driven::Z
    };
}
```

1. While `en` is high, each side is driven with what the rest of the other side drives.
2. `others()` excludes this gate's own drive. The gate does not latch itself.
3. Two nets joined by `Tran(a, b, true)` carry one value. They stay two carriers, each with its own `changed()`.
4. Gates in parallel, in a ring or in a mesh form loops among drives of resolved nets. They settle by relaxation (§8.2.3).
5. In such a loop strengths only rise from pass to pass. `Driven::strongest` reaches its fixed point within the passes §8.2.3 gives.

#### 22.3.8 `Tgate`

A CMOS transmission gate at switch level: `tranif1` and `tranif0` in parallel.

```rust,complete
pub module Tgate<W: Nature + Resolve<Driven>>(a: W, y: W, in s: Bit, in sn: Bit) {
    let n = Tran(a, y, s);
    let p = Tran(a, y, !sn);
}
```

1. The gate conducts while `s` is high or `sn` is low.
2. The two `Tran`s form a loop among drives of `a` and `y`. It settles by relaxation (§22.3.7 rule 4).

`Bidir` (§22.4.3) and `TribufDelayed` (§22.5.9) are the other modules of this kind.

#### Per-analysis behavior of §22.3

Every item of §22.3 is discrete. Its behavior is the first row of the second table of §16.2.

| At instants | Where time does not advance | Transient | Small-signal sweep |
| --- | --- | --- | --- |
| definitions, `resolve`, `others()`, the reaction of `Keeper` | at the microsteps of `(0, ·)` and of each sweep point | at every instant | none |

---

### 22.4 Converters

A **converter** is a module with at least one discrete port and one node, which carries a signal from one kind to the other.
Discrete carriers and nodes never connect, and no converter is inserted implicitly (§6.1).

#### 22.4.1 `D2A`

`Bit` to node: a level through a resistance, with finite edges.

```rust,complete
pub module D2A(in d: Bit, a: Electrical, vdd: Electrical) {
    rout: f64 = 100.0;
    tr: f64 = 20p;
    let ramp = transition(
        if d {
            1.0
        } else {
            0.0
        },
        0.0,
        tr,
        tr,
    );
}

analog for D2A {
    i(a) +> (v(a) - ramp * v(vdd)) / rout;
}
```

| `d` | Target potential of `a` |
| --- | --- |
| high | `v(vdd)` |
| low | `0` |

A model whose input is a `Logic` writes its own converter with `to_volts` (§22.1.1 rule 5): X and Z then read as mid-rail.

> **Resolution.** `rout` defaults to `100.0`. The design writes `100`, an integer literal, which is a type error for an `f64` param (Appendix A.2).

1. The output is a source of `ramp · v(vdd)` behind `rout`.
2. `ramp` moves between levels in `tr`, by `transition` (§22.2.11). Both corners are time points.
3. `vdd` is probed only. `D2A` draws no flow from it.

| In `analog` | Equilibrium solve | Transient step | Jump solve | Small-signal sweep |
| --- | --- | --- | --- | --- |
| `ramp` | the level of `d` | the ramp | the value at `now()` | constant |
| the contribution | a conductance `1/rout` from `a` to the target | the same | the same | `1/rout` at `a`; gain `ramp` from `v(vdd)` |

#### 22.4.2 `A2D`

Node to `Bit`, with hysteresis; right from the operating point.

```rust,complete
pub module A2D(a: Electrical, out d: Bit = false) {
    vth: f64 = 0.6;
    hyst: f64 = 50m;
    signal rising: Tracked;
    signal falling: Tracked;
}

analog for A2D {
    potential(rising) +> v(a) - vth - hyst / 2.0;
    potential(falling) +> vth - hyst / 2.0 - v(a);
}

digital for A2D {
    on above(rising) {
        d <- true;
    }
    on above(falling) {
        d <- false;
    }
}
```

1. `d` goes high when `v(a)` rises through `vth + hyst/2`, and low when it falls through `vth − hyst/2`.
2. `d` starts `false`. `above` corrects it at `(0, 0)` when `v(a)` already exceeds the upper threshold.
3. The `analog` block of `A2D` drives two explicit nodes ([§6 rule 19](part_ii_carriers.md#6-continuous-carriers)): it loads `a` with nothing.
4. Each crossing is located (§17.3) and is a time point.

| At instants | Where time does not advance | Transient | Small-signal sweep |
| --- | --- | --- | --- |
| the two reactions | at `(0, 0)`; then when a threshold is passed between successive solves or sweep points | located in time | none: `d` is constant |

#### 22.4.3 `Bidir`

A pad: one resolved net, one node.

```rust,complete
pub module Bidir<W: Nature + Resolve<Driven>>(d: W, a: Electrical, vdd: Electrical) {
    rout: f64 = 100.0;
    tr: f64 = 20p;
    vth: f64 = 0.6;
    hyst: f64 = 50m;
    signal seen: Bit = false; // the node, thresholded
    signal rising: Tracked;
    signal falling: Tracked;
    let driving = d.others().s != Strength::HighZ;
    d = if driving {
        Driven::Z
    } else {
        Driven::strong(seen)
    };
    let ramp = transition(d.others().v.to_volts(1.0), 0.0, tr, tr);
}

analog<W> for Bidir<W> {
    potential(rising) +> v(a) - vth - hyst / 2.0;
    potential(falling) +> vth - hyst / 2.0 - v(a);
    if driving {
        i(a) +> (v(a) - ramp * v(vdd)) / rout;
    } // released: no contribution, zero flow
}

digital<W> for Bidir<W> {
    on above(rising) {
        seen <- true;
    }
    on above(falling) {
        seen <- false;
    }
}
```

| The rest of the net | Pad drives the node | Pad drives the net |
| --- | --- | --- |
| drives (`others().s != HighZ`) | as `D2A`, from `others().v` (X and Z read as mid-rail) | `Driven::Z` |
| has released | no contribution: zero flow (§11 rule 4) | `Driven::strong(seen)` |

1. `driving` is a `bool` over a discrete carrier. It is a legal selector of the branch `(a, gnd)` (§11 rule 3).
2. A change of `driving` is read by `analog`: a time point and a jump.
3. A pad faces a driver, not another pad. Two `Bidir`s alone on one net each drive because the other does not.
4. That loop has no fixed point: the run stops with `E0511`, naming the loop's drives (§8.2.3).
5. The `analog` and `digital` blocks repeat the module's generic names, `analog<W> for Bidir<W>` and `digital<W> for Bidir<W>` (§10 rule 6).

Per-analysis behavior is that of `D2A` while `driving`, and of `A2D` for `seen`.

---

### 22.5 Monitors

A **monitor** is a module that watches carriers and reports a temporal property with `require`. No syntax is needed beyond reactions.

#### 22.5.1 Rules common to all monitors

1. A monitor only reports. It never writes what it watches (§5.2).
2. Each check is a record on the `checks` stream (§22.6.3), written from a reaction (§19 rule 4).
3. A condition is a `bool`, so a check is a pass or a failure (§19 rule 1).
4. A model that turns a violation into X reads the monitor's output: `q <- if viol { Logic::X } else { Logic::from(d) };`. The injection is opt-in and visible in the netlist.
5. No monitor reports a violation at `(0, 0)`. Each reads its history there before the first commit is recorded; `since` is still `inf`, so the check passes: the reaction runs and the `require` writes a passing record on `checks` (§22.6.3), and nothing fails.
6. From then on `Setup` and `MinPulse` measure from that first commit, as IEEE 1364 timing checks do.
7. Where time does not advance, a monitor runs at the microsteps of `(0, ·)` and of each sweep point. In a small-signal sweep it does not run.

| Monitor | Check name | Property |
| --- | --- | --- |
| `AckWithin` | `ack_within_n` | every `req` is acknowledged within `n` clock cycles |
| `Never` | `never` | `bad` is never true at a clock edge |
| `Stable` | `stable` | `d` does not change while `en` is high |
| `Setup` | `setup` | `d` was stable for `ts` before each rising edge |
| `Hold` | `hold` | `d` holds for `th` after each rising edge |
| `MinPulse` | `min_pulse` | no pulse on `d` is shorter than `w` |

#### 22.5.2 `AckWithin`

```rust,complete
pub module AckWithin(in clk: Bit, in req: Bit, in ack: Bit) {
    n: u32 = 4;
    signal waiting: Bit<u32> = 0; // cycles since an unanswered req; 0 is idle
}

digital for AckWithin {
    on clk.rise() {
        if ack {
            waiting <- 0;
        } else if waiting > 0 || req {
            require("ack_within_n", waiting < n);
            waiting <- waiting + 1;
        }
    }
}
```

1. `waiting` counts the rising edges since an unanswered `req`.
2. The check fails at the first edge where `waiting` has reached `n` with no `ack`.

#### 22.5.3 `Never`

```rust,complete
pub module Never(in clk: Bit, in bad: Bit) {}

digital for Never {
    on clk.rise() {
        require("never", !bad);
    }
}
```

1. `bad` is sampled at each rising edge, with the value before the edge's own commits (§12.1.1).

#### 22.5.4 `Stable`

```rust,complete
pub module Stable<T: Repr>(in en: Bit, in d: Bit<T>) {}

digital<T> for Stable<T> {
    on d.changed() && en && !en.changed() {
        require("stable", false);
    }
}
```

1. A change of `d` while `en` is high is a violation.
2. The microstep in which `en` itself changes does not count.

#### 22.5.5 `Setup`

```rust,complete
pub module Setup<T: Repr>(in clk: Bit, in d: Bit<T>, out viol: Bit = false) {
    ts: f64 where ts > 0.0;
    let age = since(d);
}

digital<T> for Setup<T> {
    on clk.rise() {
        require("setup", age >= ts);
        viol <- age < ts;
    }
}
```

1. At each rising edge the time since `d` last changed **MUST** be at least `ts`.
2. A `d` that changes in the microstep of the edge was stable before it: `since` has not yet recorded that change (§22.1.8 rule 2).
3. `viol` is high from one microstep after a violating edge until one after the next clean edge.

#### 22.5.6 `Hold`

```rust,complete
pub module Hold<T: Repr>(in clk: Bit, in d: Bit<T>) {
    th: f64 where th > 0.0;
    let high_for = since(clk); // clk high: its last change was a rise
}

digital<T> for Hold<T> {
    on d.changed() && clk {
        require("hold", !clk.changed() && high_for >= th);
    }
}
```

1. A change of `d` while `clk` is high **MUST** come at least `th` after the rise.
2. A change in the edge's own microstep is a violation.
3. `Hold` assumes `th` is shorter than the high phase of `clk`.
4. The initial value of `d` is committed at `(0, 0)`, where `clk` has not yet risen (§22.5.1 rule 5), so it is not a violation.

#### 22.5.7 `MinPulse`

```rust,complete
pub module MinPulse(in d: Bit) {
    w: f64 where w > 0.0;
    let width = since(d);
}

digital for MinPulse {
    on d.changed() {
        require("min_pulse", width >= w);
    }
}
```

1. Each change of `d` **MUST** come at least `w` after the previous one.
2. A `d` that changes again before `w` has passed since time 0 is a short pulse (§22.5.1 rule 6).

#### 22.5.8 `inertial`

An **inertial delay** passes a change of its input only once the input has been stable for the delay.

```rust,complete
pub module inertial<T: Repr + Default>(in x: Bit<T>, tpd: f64) -> T {
    signal y: Bit<T>;
    signal seen: Bit<f64> = 0.0;
    y
}

digital<T> for inertial<T> {
    on x.changed() {
        seen <- now();
        if is_static() {
            y <- x;
        }
    }
    on at(seen + tpd) {
        y <- x;
    } // re-armed by every change: only the last one survives
}
```

1. The result follows `x` once `x` has been stable for `tpd`. A pulse shorter than `tpd` does not pass.
2. Every change of `x` re-arms the `at` (§13 rule 4). Only the last pending change survives.
3. `tpd` is an operand. It **MAY** depend on the value being delayed.
4. The result is generic over `T`. It delays a `Bit` or the drive of a resolved net alike.
5. The result reads a discrete carrier only. It **MAY** be read in a definition (§8.2.5).
6. In an operating point there is no "before" to wait out: the result follows `x` at the next microstep.
7. The result starts at `Default::default()` of `T` (§3.3.4), which is why `T` is bound by `Default`: for `Driven` that is `Driven::Z`.

| At instants | Where time does not advance | Transient | Small-signal sweep |
| --- | --- | --- | --- |
| `inertial(x, tpd)` | follows `x` one microstep later, also through a `Dc` sweep | at `(0, ·)` follows `x`; afterwards `tpd` after `x` last changed | none |

This is the delay to use for logic that must follow a sweep (Appendix G.32).

#### 22.5.9 `TribufDelayed`

A tristate buffer with Verilog's inertial gate delay, slower to release than to drive.

```rust,complete
pub module TribufDelayed<W: Nature + Resolve<Driven>>(y: W, in d: Bit, in oe: Bit) {
    ton: f64 = 100p;
    toff: f64 = 300p;
    y = inertial::<Driven>(
        if oe {
            Driven::strong(d)
        } else {
            Driven::Z
        },
        if oe {
            ton
        } else {
            toff
        },
    );
}
```

1. The drive of `y` is the definition's value, delayed inertially by `ton` while `oe` is high and by `toff` otherwise.
2. The first argument is an anonymous definition on the `in` port of `inertial` (§8.1).

---

### 22.6 Output and files

Functions over `emit` (§19, §22.9) and `include_str` (§20). None is core, and there are no macros to define.

#### 22.6.1 `Severity`, `log`

```rust,complete
#[derive(Repr, PartialEq)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

pub fn log(severity: Severity, msg: str) {
    emit("log", severity: severity, msg: msg);
}
```

1. `log` writes a record to the stream `log`, one for the design, with the path of the calling instance (§19 rule 2).
2. `log` is callable wherever `emit` is: reactions and `analog` (§3).
3. From `analog`, a `log` record is a trace. It is written at every evaluation, rejected iterations included (§19 rule 3).
4. A message with values in it is a record: `emit("log", msg: "overrange", vin: v(inp));`. There is no format-string syntax.
5. The simulator's own records go to the stream `sim`, not to `log` (§19 rule 2).

> **Amendment.** (question 21, decided 2026-12-24 by delegation) §22.6.1 rule 5: the simulator writes `sim`.

#### 22.6.2 `finish`, `fatal`

```rust
/// End the run (§19 rule 4): the one writer of the stream `sim`. A parameter left out writes no field.
pub extern "intrinsic" fn finish(failed: Option<bool>, msg: Option<str>);

pub fn fatal(msg: str) {
    finish(failed: true, msg: msg);
}
```

1. `finish` is the one writer of the reserved global stream `sim`, and `fatal` calls it. The analysis ends at the instant of the record (§19 rule 5).
2. That instant is the last time point (§17.2.2).
3. `finish` writes the field `finish: true`, then the fields `failed` and `msg` it is given. `fatal` marks the run as failed, with a message.
4. Both are callable from reactions only. A call from `analog` is an elaboration error (§19 rule 4), and so is an `emit` whose stream is `sim`.
5. A run ended by `finish` is not continued (§16.4 rule 5).

#### 22.6.3 `check`, `require`, `cover`, `target`

```rust
/// Record a check (§19 rule 4): the one writer of the stream `checks`. A parameter left out writes no field.
pub extern "intrinsic" fn check(kind: str, name: str, pass: Option<bool>, margin: Option<f64>);

/// A condition that must hold: a pass or a failure.
pub fn require(name: str, pass: bool) {
    check("require", name, pass: pass);
}

/// A condition worth reaching; the host counts the hits.
pub fn cover(name: str, hit: bool) {
    check("cover", name, pass: hit);
}

/// A number to keep at or above zero: an objective or a constraint of an optimization (§23.2).
pub fn target(name: str, margin: f64) {
    check("target", name, margin: margin);
}
```

| Function | `kind` | Fields | Read by the host as |
| --- | --- | --- | --- |
| `require(name, pass)` | `"require"` | `name`, `pass` | a pass or a failure |
| `cover(name, hit)` | `"cover"` | `name`, `pass` | a hit count |
| `target(name, margin)` | `"target"` | `name`, `margin` | a margin, met at or above zero; the last record of a run is kept |

1. `check` is the one writer of the reserved global stream `checks`; the other three call it. They are callable from reactions only (§19 rule 4), and an `emit` whose stream is `checks` is an elaboration error.
2. A check is an ordinary reaction. It runs when its event fires and reads what that reaction reads (§15).
3. A record is its declared fields (§19 rule 1): a `require` is a pass or a fail, with no third verdict.
4. A reduction over an analysis is an explicit signal. Its `target` is re-emitted as it goes; the host keeps the last record (§19).
5. `target` margins are the objectives and constraints of an optimization (§23.2).
6. In a small-signal sweep no reaction runs, so no check is written (§16.2).
7. A margin that is not finite (`NaN` or an infinity) meets nothing. In a search of §23.2 the candidate fails, and the failure names the target.

> **Amendment.** (question 6, decided 2026-12-24 by delegation) §22.6.3 rule 7: a margin that is not finite meets nothing, so a division by zero is never an optimum.

#### 22.6.4 `include_str`, `parse_table`, `parse_hex`

```rust
/// The text of the file at `path`, read at elaboration (§20).
pub extern "intrinsic" fn include_str(
    #[stage(const)]
    path: str,
) -> str;

/// The rows `parse_table` reads: the number types, `bool` and `Option<T>` by the impls below, and structurally (P1.12) a
/// tuple, an array and a struct whose every part has it.
pub extern "intrinsic" trait TableRow {}

/// The elements `parse_hex` reads: the integer types, by the impls below.
pub extern "intrinsic" trait Integer {}

/// An unsigned integer cell of a table row.
impl<const N: usize> TableRow for UInt<N> {}

/// A signed integer cell of a table row.
impl<const N: usize> TableRow for Int<N> {}

/// A float cell of a table row.
impl<const N: usize> TableRow for Float<N> {}

/// A `bool` cell of a table row.
impl TableRow for bool {}

/// A cell that may be absent: `T?` is a row part when `T` is.
impl<T: TableRow> TableRow for Option<T> {}

/// An unsigned integer is an element of `parse_hex`.
impl<const N: usize> Integer for UInt<N> {}

/// A signed integer is an element of `parse_hex`.
impl<const N: usize> Integer for Int<N> {}

pub extern "intrinsic" fn parse_table<Row: TableRow, const N: usize>(
    #[stage(const)]
    text: str,
) -> [Row; N];

pub extern "intrinsic" fn parse_hex<T: Integer, const N: usize>(
    #[stage(const)]
    text: str,
) -> [T; N];
```


1. `include_str` is the `fn` from a path to the text of the file (§20). `parse_table` and `parse_hex` are `fn`s from text to an array. They run at elaboration; a run never reads a file (§20). Their text is of stage `const` (Appendix B.2.1, row 5), so a call stands wherever an expression does, in an `analog` or a `digital` body as in a `const`, and is the array it reads.
2. The array's element type and length are those of the type the call is read at: the `const` being initialized, a `let`'s annotation, a parameter (§1.4.4).
3. `parse_table` reads one row per line, columns separated by whitespace. Each row has one number per component of `Row`.
4. `parse_hex` reads the `$readmemh` format: hexadecimal words separated by whitespace.
5. Text that does not fit that type, in its rows or in their number, is the elaboration error of §20.
6. Text that is not in the format at all is `E0706`.
7. `TableRow` and `Integer` are the bounds of the two functions. They are intrinsic traits (P1.4), declared here and implemented in `std` text: `Integer` for `UInt<N>` and `Int<N>`; `TableRow` for the number types, `bool` and `Option<T>`, and structurally (P1.12) for a tuple, an array and a struct whose every part has it. `()` has no leaf and does not implement it. An `Option<T>` whose `T` has no leaf (`Option<[f64; 0]>`, `Option` of a struct with no field) does not implement it: its `None`, `none` in each of no column, could never be written. A `const` whose element type does not implement the bound is `E0180`.

> **Resolution.** The signatures are schematic: the design gives only "from text to an array whose length is the `const`'s type". The element type is taken from the type the call is read at as well.

> **Resolution.** In `parse_table`, blank lines are skipped and `#` starts a comment that runs to the end of the line. A number is an optional sign followed by a decimal integer, or by a real literal with no type suffix, with an SI suffix when it has one; `.5` and `1.` are accepted. So `1`, `-1`, `+1.0`, `.5` and `1.` are numbers, as a table exported from a spreadsheet or from ngspice writes them.

> **Resolution.** In `parse_table`, each cell is read at the type of its component of `Row`, one token per leaf in the order the type lists them (a tuple, an array and a struct in order). An integer cell is a number whose exact decimal value is an integer (`1k`, `2.0`; read from its digits, at any width) and fits the type (`256` in a `u8` cell is `E0706`); a float cell of `f16`, `f32` or `f128` is rounded once from its text, in its own format; a `bool` cell is `true`, `false`, `1` or `0`; an `Option` cell of k leaves is k columns: it is `None` exactly when all k of them are `none` (one `none` token per column; for one leaf, a single `none`), and otherwise it is `Some`, each inner part read by the rule of its own type. So an inner `Option` reads its own `none` as `None`, and a leaf that is not an `Option` reads `none` as a token that is not its value: in `Option<(Option<f64>, f64)>`, `none 2` is `Some((None, 2))` and `none none` is `None` at the outermost `Option`; in `Option<(f64, f64)>`, `none 2` is the `E0706` of the `f64` leaf. When every column of a nested `Option` is `none`, the cell is the outermost `None`, so a `Some(None)` whose inner type has only `Option` leaves (`Option<Option<f64>>`) cannot be written in a table. A token that is not a value of its cell's type is `E0706`; a number has at least one digit, so `.`, `-.` and `.e5` are not numbers.

> **Resolution.** In `parse_hex`, `_` inside a word, `//` and `/* */` comments and `@address` records are accepted as in `$readmemh`. A digit `x` or `z` is `E0706`: the elements are integers, which hold no X or Z. A word that does not fit the element type (`1FF` in a `[u8; 4]`) is `E0706`: the text is a format error of the element, not a misfit of the `const`'s length (rule 5). An index the text does not write is a misfit under rule 5.

```rust,fragment
const IV:  [(f64, f64); 64] = parse_table(include_str("diode_iv.tbl"));   // whitespace columns
const ROM: [u32; 1024]      = parse_hex(include_str("boot.hex"));         // $readmemh format
```

### 22.7 Traits

The library traits are declared in `std::traits`, file `traits.msl`, and re-exported by the prelude. Each is an ordinary trait (§3.7): a model names it in a bound, a derive or an `impl`, and an item of the model with the same name hides it (§22 rule 3). What `std` adds is who implements them: the number types, `bool` and `str` implement the traits by `impl`s written in `std`, a tuple, an array and a struct structurally (P1.12), and the engine gives an impl only where no MSL text can (P1.4).

1. `Repr` lays a value type out on levels (§2). The table of §2 gives the built-in layouts; `#[derive(Repr)]` gives a struct's and an enum's; a hand-written `impl Repr` gives any other (§2 rule 2).

```rust,complete
/// Lays a value type out on levels (§2): the only bridge from values to carriers.
pub trait Repr {
    /// The number of levels a value occupies.
    const WIDTH: u32;
    /// The levels of the value, level 0 first.
    fn encode(self) -> [bool; Self::WIDTH];
    /// The value the levels lay out, `None` for levels that lay out no value.
    fn decode(levels: [bool; Self::WIDTH]) -> Option<Self>;
}
```

2. `PartialEq`, `Eq`, `PartialOrd` and `Ord` are the comparisons of H.8 rules 2 and 3. A trait written after `:` is a supertrait (§3.7.3).

```rust,complete
/// `==` and `!=` (H.8 rule 2): written alone, `PartialEq<Self, bool>`.
pub trait PartialEq<Rhs = Self, Out = bool> {
    /// `self == other`.
    fn eq(self, other: Rhs) -> Out;
    /// `self != other`.
    fn ne(self, other: Rhs) -> Out;
}

/// Every value equals itself (H.8 rule 2); it adds nothing a model calls.
pub trait Eq: PartialEq {}

```

`PartialOrd` has the four functions below:

```rust,complete
/// `<`, `<=`, `>` and `>=` (H.8 rule 3, H.10).
pub trait PartialOrd<Rhs = Self>: PartialEq<Rhs> {
    /// `self < other`.
    fn lt(self, other: Rhs) -> bool;
    /// `self <= other`.
    fn le(self, other: Rhs) -> bool;
    /// `self > other`.
    fn gt(self, other: Rhs) -> bool;
    /// `self >= other`.
    fn ge(self, other: Rhs) -> bool;
}
```

```rust,complete
/// Any two values are ordered (H.8 rule 3); it adds nothing a model calls.
pub trait Ord: Eq + PartialOrd {}
```

3. `Default`, `Debug`, `Hash` and `From` are the traits of H.8 rules 4, 5 and 8.

```rust,complete
/// The value a carrier, a drive or a param starts at when it has no initial value (H.8 rule 4).
pub trait Default {
    /// The default value.
    fn default() -> Self;
}

/// A type that states it may be shown (H.8 rule 5); it adds nothing a model calls.
pub trait Debug {}

/// A type that states it may be hashed (H.8 rule 5); it adds nothing a model calls.
pub trait Hash {}

/// A total conversion from `T` (H.8 rule 8).
pub trait From<T> {
    /// The value `x` converts to.
    fn from(x: T) -> Self;
}
```

4. The operator traits are those of H.10. Each names the type of its result, and its parameters have defaults: an `impl` that writes none (`impl BitAnd for Logic<N>`) is `BitAnd<Logic<N>, Logic<N>>`: a left-out argument takes its default (§3.8.7), and `Self` in a default is the type the trait is implemented for (§3.7.2). The block gains the six arithmetic traits `Add`, `Sub`, `Mul`, `Div`, `Rem` and `Neg`, each naming the type of its result; an operator is typed as the path form `Add::add(a, b)` (P1.10).

```rust,complete
/// `a & b` (H.10).
pub trait BitAnd<Rhs = Self, Out = Self> {
    /// `self & rhs`.
    fn bitand(self, rhs: Rhs) -> Out;
}

/// `a | b` (H.10).
pub trait BitOr<Rhs = Self, Out = Self> {
    /// `self | rhs`.
    fn bitor(self, rhs: Rhs) -> Out;
}

/// `a ^ b` (H.10).
pub trait BitXor<Rhs = Self, Out = Self> {
    /// `self ^ rhs`.
    fn bitxor(self, rhs: Rhs) -> Out;
}

/// `!a` (H.10).
pub trait Not<Out = Self> {
    /// `!self`.
    fn not(self) -> Out;
}

/// `a << k` (H.10).
pub trait Shl<Rhs = usize, Out = Self> {
    /// `self << rhs`.
    fn shl(self, rhs: Rhs) -> Out;
}

/// `a >> k` (H.10).
pub trait Shr<Rhs = usize, Out = Self> {
    /// `self >> rhs`.
    fn shr(self, rhs: Rhs) -> Out;
}
```

`std` declares the six arithmetic traits too; they have the same form:

```rust,complete
/// `a + b` (H.10).
pub trait Add<Rhs = Self, Out = Self> {
    /// `self + rhs`.
    fn add(self, rhs: Rhs) -> Out;
}

/// `a - b` (H.10).
pub trait Sub<Rhs = Self, Out = Self> {
    /// `self - rhs`.
    fn sub(self, rhs: Rhs) -> Out;
}

/// `a * b` (H.10).
pub trait Mul<Rhs = Self, Out = Self> {
    /// `self * rhs`.
    fn mul(self, rhs: Rhs) -> Out;
}

/// `a / b` (H.10).
pub trait Div<Rhs = Self, Out = Self> {
    /// `self / rhs`.
    fn div(self, rhs: Rhs) -> Out;
}

/// `a % b` (H.10).
pub trait Rem<Rhs = Self, Out = Self> {
    /// `self % rhs`.
    fn rem(self, rhs: Rhs) -> Out;
}

/// `-a` (H.10).
pub trait Neg<Out = Self> {
    /// `-self`.
    fn neg(self) -> Out;
}
```

The number types get their operators from `impl`s in `std/numbers.msl` whose bodies are `extern "intrinsic"` (P1.11): `Add`, `Sub`, `Mul`, `Div` for `UInt<N>`, `Int<N>` and `Float<N>`, `Rem` for the four float widths as well as the integers (SM-16), `Neg` for `UInt<N>`, `Int<N>` and `Float<N>`, `PartialEq` and `PartialOrd` for the numbers and for `str` (lexicographic by code point), `PartialEq` for `bool`. What a type lacks it lacks by having no impl: floats have no `Eq`, `Ord` or `Hash`; `bool` has no `PartialOrd`; `bool`, the integers, the floats and `str` have no `Default`.

`||` and `&&` are the functions of two traits whose right operand is a closure, so a body written in MSL evaluates it only when the left operand does not decide (§13 rule 1):

```rust
/// `a || b`: `b` is passed as a closure, so a body written in MSL evaluates it only when `a` does not decide (§13 rule 1).
pub trait LogicalOr<Rhs = Self, Out = Self> {
    /// `self || rhs()`.
    fn logical_or<F: Fn() -> Rhs>(self, rhs: F) -> Out;
}

/// `a && b`: `b` is passed as a closure.
pub trait LogicalAnd<Rhs = Self, Out = Self> {
    /// `self && rhs()`.
    fn logical_and<F: Fn() -> Rhs>(self, rhs: F) -> Out;
}

impl LogicalOr for bool {
    fn logical_or<F: Fn() -> bool>(self, rhs: F) -> bool {
        if self {
            true
        } else {
            rhs()
        }
    }
}

impl LogicalAnd for bool {
    fn logical_and<F: Fn() -> bool>(self, rhs: F) -> bool {
        if self {
            rhs()
        } else {
            false
        }
    }
}

/// Two events: fires in a microstep when either fires; a reaction on it runs once there (§13 rule 1).
impl LogicalOr for Event {
    extern "intrinsic" fn logical_or<F: Fn() -> Event>(self, rhs: F) -> Event;
}

/// An event and a guard: fires when the event fires and the guard, called in that microstep, is true (§13 rule 1).
impl LogicalAnd<bool> for Event {
    extern "intrinsic" fn logical_and<F: Fn() -> bool>(self, rhs: F) -> Event;
}
```

- `a || b` is `LogicalOr::logical_or(a, || b)` and `a && b` is `LogicalAnd::logical_and(a, || b)`. The short circuit of `bool` is the body of its impl, an `if`, and no rule of evaluation: `i < n && xs[i] > 0` does not panic at `i == n`.
- What `!` and `bool && Event` are outside a guard and a reaction body, and how an `Event` reads as a `bool` inside one, is §13 rules 1, 2 and 9.
- A model may implement `LogicalOr` and `LogicalAnd` for a type of its crate; `||` and `&&` then call that impl with the right operand as a closure.

5. `Resolve` is the capability of a discrete nature to take several drives (§4 rule 8).

```rust,complete
/// The capability of a discrete nature to take several drives (§4 rule 8): `X` is the type a module drives, `V` the
/// nature's value type.
pub trait Resolve<X: Repr, V: Repr = X>: Discrete<V> {
    /// The value the drives combine into.
    fn resolve<const N: usize>(drives: [X; N]) -> V;
}
```

A nature may have several `impl Resolve<X, V>`, one per driven type (§5.2.15); a drive picks its impl by the type it drives, two driven types on one carrier are `E0225`, a literal that several impls accept is `E0181`.

6. `Zero`, `Reversible` and `IntoIterator` are the traits of the iterators; `As`, the trait of `x as T`, is declared in `std::core` (§22.8.1).

```rust,complete
/// The additive identity of a number type, for `sum` (H.7).
pub trait Zero {
    /// The zero of the type.
    const ZERO: Self;
}

/// What `zip` takes (H.7): an iterator, an integer range or an array.
pub trait IntoIterator<T> {
    /// The iterator over the elements.
    fn into_iter(self) -> Iterator<T>;
}
```

`Reversible` is declared in `std::sequences` (§22.10).

7. `Try` is how `?` leaves a value: `x?` is `match Try::branch(x) { ControlFlow::Continue(v) => v, ControlFlow::Break(r) => return r }`, `R` being the result type of the enclosing function or closure (P5.2).

```rust,complete
/// How `?` leaves a value: `x?` is `match Try::branch(x) { ControlFlow::Continue(v) => v, ControlFlow::Break(r) => return r }`,
/// `R` being the result type of the enclosing function or closure (P5.2).
pub trait Try<T, R> {
    /// Continue with the payload, or break with the result to return.
    fn branch(self) -> ControlFlow<T, R>;
}

/// The two outcomes of `Try::branch`.
pub enum ControlFlow<C, B> {
    /// The value goes on.
    Continue(C),
    /// The function returns this.
    Break(B),
}
```

`impl<T, U> Try<T, Option<U>> for Option<T>` is written in MSL (§22.11). A function or a closure whose result type has no `Try` impl for the operand: `?` is `E0180`, naming the missing impl; `?` outside a function and a closure is `E0185`. A model may implement `Try` for its own types.

8. `Omittable` marks a type whose parameter may be left out (§3.2.2).

```rust,complete
/// A type whose parameter may be left out (§3.2.2): the maximal trailing run of parameters whose type implements `Omittable`
/// are the optional ones, and a left-out one is `Omittable::omitted()`.
pub trait Omittable {
    /// The value of a left-out parameter.
    fn omitted() -> Self;
}
```

9. `Lift` is the one implicit conversion (§3.2.3).

```rust,complete
/// The one implicit conversion (§3.2.3): an argument that does not unify with its parameter type `Self` is passed through the
/// one impl of `Lift<U>` that accepts it, one step, at an argument position alone.
pub trait Lift<U> {
    /// The parameter value an argument `x` becomes.
    fn lift(x: U) -> Self;
}
```

`Option` is the one `std` type that implements `Omittable` (`omitted()` is `None`) and `impl<T> Lift<T> for Option<T>` is the one `std` impl of `Lift`. `Lift` is consulted only at the argument of a call, a connection, a param-block value and a param's default, after unification fails, one step, never at a bare type parameter; two impls that accept one argument are `E0181`; it does not enter method lookup. A model may implement either trait.

### 22.8 Core primitives

The core primitives of §14 are declared in `std::core`, file `core.msl`, and re-exported by the prelude with the enums `Analysis` and `DelayInterpolation` (their variants are not: a model writes `Analysis::Dc`, `DelayInterpolation::Quadratic`). Only the simulator can give their value or their body, so each is `extern "intrinsic"`: a function (§3 rule 10) or a module (§8.5.17), whose declaration is its signature with the **stage** of its result and the limit of each argument (§14, P4.5).

1. An intrinsic item states its contract in one attribute, `#[stage(S)]`: on the item the earliest stage of its result, on a parameter the latest stage that argument admits, with the code of the position (Appendix B.2.1). The stage of a call is the later of `S` and the stage of each input whose parameter writes no `#[stage]` limit, the receiver of a method included (left out on the item, the latest stage of those inputs). An input with a limit is judged against it and is not folded into the result: a parameter's `#[stage]` never sets the stage of the result. The stage is one of the order `const` < `param` < `analysis` < `discrete` < `solve` < `continuous` < `linearized` (§3 rule 0).
2. A call stands where its stage fits the position (Appendix B.2.1): `now()` reads at most the position that admits `solve`, a probe or a function over a carrier where `continuous` is admitted, `ddx` where `linearized` is: everywhere a run-time value of the module is computed, a reaction excepted (§14.2.1). The namespaces `solve`, `analog` and `structure` are kept as names and mean nothing: the module `noise` is placed where instances go and an `analog` block reads it (§8.3.4); placed in a `fn`, a closure or a reaction body it is `E0350`, in a const context `E0352`.
3. `cross`, `at` and `settle` have an `Event` result, so they stand where an `Event` does (§13 rules 8, 10 and 22). The event of the settle phase is the call `settle()`; the bare name is the function.
4. The second argument of `ddx` is a `Probe`: the core gives the trait to a probe call of a potential or a flow of a branch of the module (§14.2.2), and to nothing else.
5. The argument of `analysis` is a variant of `Analysis`, written with its enum (`Analysis::Dc`); a bare `Dc` names nothing unless the model writes `use std::core::Analysis::*;`. `Static` is no analysis: the equilibrium solve is `is_static()`.
6. A trait of `std` may carry `#[stage(S)]`: a read of a carrier whose nature implements the trait is of stage `S` (the latest, when several of its traits carry one, a supertrait included). `Discrete` is `#[stage(discrete)]`, so a read of a discrete carrier is `discrete`; the compiler names no nature and no carrier for it. The methods `changed`, `prev` and `others` are `discrete` over a discrete receiver, and `inflow` is `continuous`, each by its own declaration; the receiver is an input with no limit (rule 1), so `lines[k].changed()` with `k` read from `now()` is `solve`.
7. `panic` carries no `#[stage]` and has no effect: it may stand wherever an expression may, a `fn`, a closure, an `analog` block, a reaction and a const context included, and its stage is that of its argument. Its parameter `T` is written by no parameter, so the call never gives a value, and `T` is what `::<..>` writes, else the type its position expects (the other operand's, for an operator), else `!`, which fits wherever a value is expected, as `return`'s does (§1.5.16): a branch that ends in such a call needs no value. A `let` that writes neither a type nor `::<..>` has nothing to take `T` from (`E0181`). The message is a `str` of any stage: a text the run chooses is the text the fault names. A body runs a statement that holds a `panic` whether or not anything reads what the statement computes.
8. `InstanceMultiplicity` is an ordinary trait of `std::core`: a module implements it with `impl`, and the simulator consults it at the instance boundary by the identity of its declaration, as the binder consults `Omittable`. `self` is the template of the module (§3.1.4). `count` is judged at stage `analysis`. §8.5.6 says what the simulator does with it.

#### 22.8.1 `std::core`

```rust
/// The truth value (§1.2): the type of a condition, held by one level.
pub extern "intrinsic" struct bool;

/// A string (§1.2): a literal's type, readable only where a run's text is read.
pub extern "intrinsic" struct str;

/// The event type (§13): a value that fires at an instant, written by `cross`, `at`, `settle`, `above` and the other
/// functions and modules of an `Event` result.
pub extern "intrinsic" struct Event;

/// The unsigned integer of `N` bits (§1.2), `u8` to `u128` and `usize` its spellings.
pub extern "intrinsic" struct UInt<const N: usize>;

/// The signed integer of `N` bits (§1.2), two's complement; `i8` to `i128` and `isize` its spellings.
pub extern "intrinsic" struct Int<const N: usize>;

/// The IEEE 754 float of `N` bits (§1.2); `f16`, `f32`, `f64` and `f128` its spellings.
pub extern "intrinsic" struct Float<const N: usize>;

/// The kinds of analysis (§11.1.1); a model writes one with its enum, `Analysis::Dc`.
pub enum Analysis {
    Dc,
    Transient,
    Ac,
    Noise,
}

/// How a `delay` reads its history between two accepted points (§14.6): the line through the two neighbouring points, the
/// quadratic through them and the point before them, or that quadratic unless its value leaves the range of the three
/// values, the line then.
pub enum DelayInterpolation {
    Linear,
    Quadratic,
    Mixed,
}

/// What a carrier's type is declared as (§4): the bound of a generic parameter that stands for a nature. The engine
/// implements it for each `nature` declaration.
pub extern "intrinsic" trait Nature {}

/// The capability of a discrete nature (§4): `V` is the value type of its carrier. A discrete nature writes its
/// `impl Discrete<V>`. A read of a carrier of such a nature is of stage `discrete` (§3): the stage of a trait is the stage of
/// a carrier whose nature implements it.
#[stage(discrete)]
pub trait Discrete<V: Repr>: Nature {}

/// The capability of a nature whose carriers have a potential `Q`, a quantity (§4): `UNITS` is metadata and `ABSTOL` the
/// tolerance of its unknown, with the defaults of Appendix C.2.
pub trait Potential<Q>: Nature {
    const UNITS: str = "";
    const ABSTOL: f64 = 1u;
}

/// The capability of a nature whose carriers have a flow `Q`, a quantity (§4), and so a potential: `UNITS` is metadata and `ABSTOL` the
/// tolerance of its unknown, with the defaults of Appendix C.2.
pub trait Flow<Q>: Continuous {
    const UNITS: str = "";
    const ABSTOL: f64 = 1p;
}

/// The capability of a continuous nature (§4): a nature that implements `Potential<Q>` for a quantity `Q`.
pub trait Continuous: Nature {}

/// The capability of a conservative nature (§4): its carriers have a potential and a flow. A nature that implements
/// `Flow<Q>` has it by the blanket impl below.
pub trait Conservative: Continuous {}

/// A nature that implements `Potential<Q>` is continuous (§4).
impl<Q, N: Potential<Q>> Continuous for N {}

/// A nature that implements `Flow<Q>` is conservative (§4).
impl<Q, N: Flow<Q>> Conservative for N {}

/// The callable bound (§3): `F: Fn(A) -> R` is a function or a module of that signature. The engine implements it for
/// each function and module; `Fn(P1, .., Pn)` takes a list of any length.
pub extern "intrinsic" trait Fn {}

/// What the second argument of `ddx` is: a probe call of a potential or a flow of a branch (§14.2.2). The engine
/// implements it for each probe call.
pub extern "intrinsic" trait Probe {}

/// The record the fields of one call form (§3.2.13). The engine implements it for each anonymous record type; no
/// `impl` of it is written.
pub extern "intrinsic" trait RecordFields {}

/// An enum none of whose variants has fields (§1.3.7). The engine implements it for each such enum; no `impl` of it is written.
/// Its impls of `As` give the enum its discriminant as an integer.
pub extern "intrinsic" trait EnumWithoutFields {}

/// The history of a carrier (§5.1.7, §5.3.1): `V` is the value type of its nature. The impl below gives it to every
/// discrete nature; the engine gives it to a param name and to a field or element of a discrete carrier.
pub extern "intrinsic" trait Changes<V> {
    /// Whether the value changed at the instant.
    #[stage(discrete)]
    fn changed(self) -> bool;

    /// The value before the instant.
    #[stage(discrete)]
    fn prev(self) -> V;
}

/// The drives of a resolved carrier (§5.2.7): `V` is the value they combine into.
pub extern "intrinsic" trait Shared<V> {
    /// The value the other drives combine into.
    #[stage(discrete)]
    fn others(self) -> V;
}

/// The current into a port of a nature with a flow (§6 rule 10).
pub extern "intrinsic" trait Conserved {
    /// The flow into the port.
    #[stage(continuous)]
    fn inflow(self) -> f64;
}

impl<V, N: Discrete<V>> Changes<V> for N {
    #[stage(discrete)]
    extern "intrinsic" fn changed(self) -> bool;

    #[stage(discrete)]
    extern "intrinsic" fn prev(self) -> V;
}

impl<X: Repr, V: Repr, N: Resolve<X, V>> Shared<V> for N {
    #[stage(discrete)]
    extern "intrinsic" fn others(self) -> V;
}

impl<N: Conservative> Conserved for N {
    #[stage(continuous)]
    extern "intrinsic" fn inflow(self) -> f64;
}

/// `x as T` (§1.4.5): one `impl` per row of the table, each with the row's text as its body. An enum without fields
/// implements `As<uN>` and `As<iN>` by its declaration: the two impls at the end of this file, over the engine's `EnumWithoutFields`.
/// A model writes no impl of `As`.
pub extern "intrinsic" trait As<T> {
    /// `self as T`.
    fn cast(self) -> T;
}

/// `Some` of the run's temperature in kelvin when the run set it, else `None` (§14.4).
#[stage(analysis)]
pub extern "intrinsic" fn temperature() -> Option<f64>;

/// `Some` of the session parameter `name` when the run gave it, else `None` (§14.4.6).
#[stage(analysis)]
pub extern "intrinsic" fn simparam(
    #[stage(const)]
    name: str,
) -> Option<f64>;

/// Whether the analysis is of the kind `kind` (§11.1.1).
#[stage(analysis)]
pub extern "intrinsic" fn analysis(
    #[stage(const)]
    kind: Analysis,
) -> bool;

/// The located event: fires when the potential of the branch from `a` to `b`, `b` left out the reference, goes from `<= 0` to
/// `> 0` between two successive solutions, `ttol` and `etol` its tolerances (§13, §14.9). `etol` left out is the `ABSTOL` of the
/// nature of `a`.
#[stage(continuous)]
pub extern "intrinsic" fn cross<N: Continuous>(
    a: N,
    b: Option<N>,
    #[stage(param)]
    ttol: Option<f64>,
    #[stage(param)]
    etol: Option<f64>,
) -> Event;

/// The scheduled event: fires when time reaches `t`, a discrete expression (§13 rule 11, §14.9). Placed in an event
/// position only.
pub extern "intrinsic" module at(
    #[stage(discrete)]
    t: f64,
) -> Event {}

/// The event of the settle phase: fires once per time point, after the instant has gone quiet (§13 rule 17, §14.9).
#[stage(discrete)]
pub extern "intrinsic" fn settle() -> Event;

/// The panic of §1 rule 11: the path that runs fails with `msg` (`E0104` at elaboration, `E0105` in a run). It never
/// returns, so its result is any `T` the position expects.
pub extern "intrinsic" fn panic<T>(msg: str) -> T;

/// `x as UInt<M>` for `x: UInt<N>` (an integer type to an integer type, §1.4.5).
impl<const N: usize, const M: usize> As<UInt<M>> for UInt<N> {
    extern "intrinsic" fn cast(self) -> UInt<M>;
}

/// `x as Int<M>` for `x: UInt<N>` (an integer type to an integer type, §1.4.5).
impl<const N: usize, const M: usize> As<Int<M>> for UInt<N> {
    extern "intrinsic" fn cast(self) -> Int<M>;
}

/// `x as Float<M>` for `x: UInt<N>` (an integer type to a float type, §1.4.5).
impl<const N: usize, const M: usize> As<Float<M>> for UInt<N> {
    extern "intrinsic" fn cast(self) -> Float<M>;
}

/// `x as UInt<M>` for `x: Int<N>` (an integer type to an integer type, §1.4.5).
impl<const N: usize, const M: usize> As<UInt<M>> for Int<N> {
    extern "intrinsic" fn cast(self) -> UInt<M>;
}

/// `x as Int<M>` for `x: Int<N>` (an integer type to an integer type, §1.4.5).
impl<const N: usize, const M: usize> As<Int<M>> for Int<N> {
    extern "intrinsic" fn cast(self) -> Int<M>;
}

/// `x as Float<M>` for `x: Int<N>` (an integer type to a float type, §1.4.5).
impl<const N: usize, const M: usize> As<Float<M>> for Int<N> {
    extern "intrinsic" fn cast(self) -> Float<M>;
}

/// `x as UInt<M>` for `x: Float<N>` (a float type to an integer type, §1.4.5).
impl<const N: usize, const M: usize> As<UInt<M>> for Float<N> {
    extern "intrinsic" fn cast(self) -> UInt<M>;
}

/// `x as Int<M>` for `x: Float<N>` (a float type to an integer type, §1.4.5).
impl<const N: usize, const M: usize> As<Int<M>> for Float<N> {
    extern "intrinsic" fn cast(self) -> Int<M>;
}

/// `x as Float<M>` for `x: Float<N>` (a float type to a float type, §1.4.5).
impl<const N: usize, const M: usize> As<Float<M>> for Float<N> {
    extern "intrinsic" fn cast(self) -> Float<M>;
}

/// `x as UInt<M>` for a `bool` (0 for `false`, 1 for `true`, §1.4.5).
impl<const M: usize> As<UInt<M>> for bool {
    extern "intrinsic" fn cast(self) -> UInt<M>;
}

/// `x as Int<M>` for a `bool` (0 for `false`, 1 for `true`, §1.4.5).
impl<const M: usize> As<Int<M>> for bool {
    extern "intrinsic" fn cast(self) -> Int<M>;
}

/// `x as UInt<M>` for an enum without fields: its discriminant (§1.3.7, §1.4.5).
impl<T: EnumWithoutFields, const M: usize> As<UInt<M>> for T {
    extern "intrinsic" fn cast(self) -> UInt<M>;
}

/// `x as Int<M>` for an enum without fields: its discriminant (§1.3.7, §1.4.5).
impl<T: EnumWithoutFields, const M: usize> As<Int<M>> for T {
    extern "intrinsic" fn cast(self) -> Int<M>;
}

/// A module whose instance stands for `count` identical copies side by side, their matching nodes joined (§8.5.6): the
/// simulator multiplies what the instance and everything under it adds to a flow, and the model writes one copy.
pub trait InstanceMultiplicity {
    /// The number of copies: finite and positive in a run (`E0105`). It reads the params of the module and `simparam`.
    fn count(self) -> f64;
}
```

#### 22.8.2 `std::core::solve`

```rust
/// The functions that read the solve (§3, §14.4.2) and the ones over a carrier that read its history (§14 rule 3a): continuous,
/// so never in a definition.
pub mod solve {
    /// The potential of the branch from `a` to `b`, `b` left out the reference (§14.1).
    #[stage(continuous)]
    pub extern "intrinsic" fn potential<N: Continuous>(a: N, b: Option<N>) -> f64;

    /// The flow of the branch from `a` to `b`, `b` left out the reference (§14.1).
    #[stage(continuous)]
    pub extern "intrinsic" fn flow<N: Conservative>(a: N, b: Option<N>) -> f64;

    /// The time derivative of the potential of the branch from `a` to `b`, `b` left out the reference (§14.5). The tolerance
    /// of the state is the `ABSTOL` of the nature of `a`.
    #[stage(continuous)]
    pub extern "intrinsic" fn ddt<N: Continuous>(a: N, b: Option<N>) -> f64;

    /// The potential of the branch as it was `td` ago, its history read between accepted points by `order`, `Linear` when
    /// left out; the line kept is as long as `td` (§14.6).
    #[stage(continuous)]
    pub extern "intrinsic" fn delay<N: Continuous>(
        a: N,
        #[stage(analysis)]
        td: f64,
        #[stage(const)]
        order: Option<DelayInterpolation>,
        b: Option<N>,
    ) -> f64;

    /// The potential of the branch as it was `td` ago, `td` limited to `max`, which is the length of the line kept (§14.6).
    #[stage(continuous)]
    pub extern "intrinsic" fn delay_within<N: Continuous>(
        a: N,
        td: f64,
        #[stage(analysis)]
        max: f64,
        #[stage(const)]
        order: Option<DelayInterpolation>,
        b: Option<N>,
    ) -> f64;

    /// The potential of the branch convolved with a kernel over its accepted history: the kernel's second integral `K(lag)`
    /// in a transient step, its gain `steady` in an equilibrium solve, its frequency response `response(f)` as (real,
    /// imaginary) in a small-signal sweep; `reltol` and `abstol` bound the compaction of the history (§14.14).
    #[stage(continuous)]
    pub extern "intrinsic" fn convolve<N: Continuous, K: Fn(f64) -> f64, R: Fn(f64) -> (f64, f64)>(
        a: N,
        #[stage(analysis)]
        second_integral: K,
        #[stage(analysis)]
        steady: f64,
        #[stage(analysis)]
        response: R,
        #[stage(analysis)]
        reltol: Option<f64>,
        #[stage(analysis)]
        abstol: Option<f64>,
        b: Option<N>,
    ) -> f64;

    /// The potential of the branch at the last accepted time point (§14.15): `None` where no time point precedes. The result
    /// is at stage `solve`, so it has no direct dependence on `a` (§8.3.5), and its tangent is 0.
    #[stage(solve)]
    pub extern "intrinsic" fn last_accepted<N: Continuous>(a: N, b: Option<N>) -> Option<f64>;

    /// The potential limited per Newton iteration (§14.7, §18): `f(new, old)` bounds the step, `seed` the first value; `b` is the
    /// second node of a branch.
    #[stage(continuous)]
    pub extern "intrinsic" fn limit<N: Continuous, F: Fn(f64, f64) -> f64>(a: N, f: F, seed: Option<f64>, b: Option<N>) -> f64;

    /// The time of the solve (§14.4).
    #[stage(solve)]
    pub extern "intrinsic" fn now() -> f64;

    /// The frequency of the sweep point (§14.4).
    #[stage(solve)]
    pub extern "intrinsic" fn freq() -> f64;

    /// The conductance of the shunt the solver adds on every node, in siemens (§14.4.7).
    #[stage(solve)]
    pub extern "intrinsic" fn gmin() -> f64;

    /// The factor, in `[0, 1]`, by which the solver scales independent sources (§14.4.7).
    #[stage(solve)]
    pub extern "intrinsic" fn source_scale() -> f64;

    /// Whether the solve is an equilibrium solve (§11.1.1).
    #[stage(solve)]
    pub extern "intrinsic" fn is_static() -> bool;

    /// Whether the solve is one of an operating point: of `op`, or the one a transient, an AC or a noise analysis starts
    /// from; not a point of a DC sweep (§11.1.1).
    #[stage(solve)]
    pub extern "intrinsic" fn is_operating_point() -> bool;
}
```

#### 22.8.3 `std::core::analog`

```rust
/// The functions of stage `linearized`: allowed wherever the module computes a run-time value, a reaction excepted (§14.2.1).
pub mod analog {
    /// The partial derivative of `e` with respect to the branch quantity `probe` reads (§14.2).
    #[stage(linearized)]
    pub extern "intrinsic" fn ddx<P: Probe>(e: f64, probe: P) -> f64;

    /// A small-signal stimulus of magnitude `mag` and phase `phase` in radians, 0 left out (§14.3). Its result is of stage
    /// `linearized`: it has a value only in a small-signal sweep.
    #[stage(linearized)]
    pub extern "intrinsic" fn ac_stim(mag: f64, phase: Option<f64>) -> f64;

    /// Caps the next transient step at `dt` (§14.10).
    #[stage(linearized)]
    pub extern "intrinsic" fn bound_step(dt: f64);
}
```

#### 22.8.4 `std::core::structure`

```rust
/// The core module the solver reads a source from (§14.8): placed where instances go and an `analog` block reads it (§8.3.4),
/// never in a `fn`, a closure, a reaction body or a const context.
pub mod structure {
    /// A noise source of one-sided power spectral density `psd`, grouped in reports under `name` (§14.8).
    #[stage(continuous)]
    pub extern "intrinsic" module noise(
        psd: f64,
        #[stage(const)]
        name: Option<str>,
    ) -> f64 {}
}
```

#### 22.8.5 `last_accepted`

`last_accepted(a)` is the intrinsic function declared in §22.8.2: the potential at the last accepted time point of a transient,
`None` where no time point precedes. Its rules are §14.15, stated there once; the solver keeps it as a term of its own kind (ABI
§6.1.2, Annex C).

### 22.9 Records

The traits of the named variadic (§3.2.11 to §3.2.15), with which a function takes the fields of a record, and `emit`, which writes one.

#### 22.9.1 `RecordValue`, `RecordFields`

`RecordFields` is declared in `std::core` (§22.8.1); `RecordValue` is declared here.

```rust
/// A value a record field can carry (§3.2.13, §19 rule 11). It has no supertrait: `std` implements it for every type
/// with `Repr` and for `str`, and the structural impls give it to a tuple, an array, a struct and an enum made of them, `()` included.
pub extern "intrinsic" trait RecordValue {}

/// An unsigned integer is a record field (§3.2.13).
impl<const N: usize> RecordValue for UInt<N> {}

/// A signed integer is a record field (§3.2.13).
impl<const N: usize> RecordValue for Int<N> {}

/// A float is a record field (§3.2.13).
impl<const N: usize> RecordValue for Float<N> {}

/// A `bool` is a record field (§3.2.13).
impl RecordValue for bool {}

/// A text is a record field (§3.2.13).
impl RecordValue for str {}
```

1. `RecordValue` holds for every type with `Repr` (§2), for `str`, and **structurally**, by P1.12, for a tuple, an array, a struct and an enum whose every part has it: a struct with a text field, `(u8, str)`, `[str; 2]` and `Option<str>` are record values, and so are `()`, a unit struct, a single-variant enum and `[T; 0]`. A field of type `()` is printed `()`. No blanket impl is written, so nothing overlaps. A type parameter bounded by it has it.
2. `RecordFields` holds for the anonymous record type of the fields of one call (§3.2.13), and for a type parameter bounded by it. Its forwarded fields (§3.2.15) are a type parameter's until the call is instantiated.
3. `RecordValue` is an **intrinsic trait** (P1.4): its impls for the number types, `bool` and `str` are written in `std`, the structural ones are given by P1.12, and a written `impl` elsewhere is `E0187`. A struct or an enum is a `RecordValue` without a `#[derive]`; `RecordValue` is never written in a `#[derive]` (`E0904`). `RecordFields` is no written `impl` either; both are found by the compiler as declarations of `std`, never by their spelling. A text chosen at run time is a legal field: what travels is the selector, and the record writer prints the text of the leaf (a **text leaf**, ABI §1.7).

#### 22.9.2 `emit`

```rust
/// Write one record to `stream` (§19): its fields are the call's, in the order written, and its stream a text known at
/// elaboration.
pub extern "intrinsic" fn emit<F: RecordFields>(
    #[stage(const)]
    stream: str,
    ..fields: F,
);
```

1. `emit` writes one record to the stream `stream` (§19): a site. Its fields are the named variadic's, written or forwarded (§3.2.15), in the order written.
2. The stream is a text known at elaboration (§1.2.9): its parameter is declared `#[stage(const)]` (§22.8), and a stream that is not is `E0188` (Appendix B.2.1, row 5), one that is not identifiers joined by `.` is `E0607` (§19 rule 16). Calling `emit` is the effect *emits* (§3 table), which a call carries through the functions it reaches; where `emit` may not stand it is `E0601` (§19 rule 10).
3. Every rule of §19 holds for it: where it may stand (rule 10), its field types (rule 11, `RecordValue`), and the reserved streams (rules 4, 14, 15). The streams are global: a name is one stream for the design (§19).

### 22.10 Arrays, ranges and iterators

The types of a range and of an iterator are declared in `std::sequences`, file `sequences.msl`, and re-exported by the prelude. Only the engine holds their values, so each is an `extern "intrinsic"` struct (§3 rule 10): no field, and no struct expression makes one (`E0186`). They name what a signature of the library takes and yields (H.5 to H.7); a model may name them as well, where H.9 says.

The methods of Appendix H.5 to H.7 are declared in the same file: one inherent `impl` each for `[T; N]`, `Range<T>` and `Iterator<T>`, every method `extern "intrinsic"`. A call finds them by the ordinary method lookup (§3.7.8), and an integer range with both bounds finds those of the iterator it is in rank 1 like any inherent function (H.6 rule 3). A method that takes a closure is generic with an `Fn` bound (§3.8.6), and the engine inlines a closure literal and calls any other argument (a function's name, a closure variable) as a function value. `iter`, `enumerate`, `rev` and the adaptors keep the reversibility H.7 rule 3 gives, which the engine tracks: `Iterator<T>` names one type.

`sum` is declared in its own `impl<T: Add + Zero> Iterator<T>`, so it is a method of an iterator over a type that has `Add` and `Zero` only; `fold` types its accumulator by the expected type (P5.2); `zip` takes any `IntoIterator<T>`; `rev` is declared on the trait the reversible sources implement (`Reversible`, §22.7). `impl<T> Range<T>` (the integer ranges with both bounds) implements `IntoIterator<T>` and `Reversible<T>`, and declares the methods of `Iterator<T>` that H.6 gives a range, each `extern "intrinsic"` like those of `Iterator<T>`: the core lowers a method of a range as the loop of the same method of an iterator, and tracks the reversibility of its result (H.7 rule 3).

```rust
/// The type of a range expression, `a..b`, `a..=b`, `a..`, `..b` and `..=b`, over one integer or float type `T`
/// (§1.5.11, H.6); an integer range with both bounds is an iterator (H.6 rule 3).
pub extern "intrinsic" struct Range<T>;

/// The type of an iterator over elements of type `T`: `iter()` of an array, an integer range and every adaptor of
/// H.7 (H.7 rule 1).
pub extern "intrinsic" struct Iterator<T>;

/// The methods of an array `[T; N]` (Appendix H.5), whose bodies the core gives. Every receiver, argument and result is a
/// value.
impl<T, const N: usize> [T; N] {
    /// The number of elements, `N`.
    pub extern "intrinsic" fn len(self) -> usize;

    /// Whether the array has no element.
    pub extern "intrinsic" fn is_empty(self) -> bool;

    /// The elements from index 0 upwards, as an iterator that `rev` reverses (H.7 rule 3).
    pub extern "intrinsic" fn iter(self) -> Iterator<T>;

    /// `Some` of element 0, `None` for an empty array.
    pub extern "intrinsic" fn first(self) -> Option<T>;

    /// `Some` of the last element, `None` for an empty array.
    pub extern "intrinsic" fn last(self) -> Option<T>;

    /// `Some` of element `i`, `None` past the end; it never panics.
    pub extern "intrinsic" fn get(self, i: usize) -> Option<T>;
}

/// The method of an array whose elements can be compared (Appendix H.5): the bound is a bound of an `impl`, so `contains`
/// is no method of an array of a type without `PartialEq`.
impl<T: PartialEq, const N: usize> [T; N] {
    /// Whether some element equals `x` under `==`.
    pub extern "intrinsic" fn contains(self, x: T) -> bool;
}

/// The methods of a range over any integer or float type (Appendix H.6), whose bodies the core gives.
impl<T> Range<T> {
    /// Whether `x` lies between the bounds the range has.
    pub extern "intrinsic" fn contains(self, x: T) -> bool;

    /// Whether no value lies between the bounds.
    pub extern "intrinsic" fn is_empty(self) -> bool;
}

/// The methods of `Iterator<T>` a range over an integer type has (H.6 rule 3, the types of a total order: floats have none): an integer range with both bounds is also an
/// iterator, each `extern "intrinsic"` like those of `Iterator<T>`: the core lowers a method of a range as the loop of the
/// same method of an iterator, and tracks the reversibility of its result (H.7 rule 3). A range over a float type
/// has none of them.
impl<T: Ord> Range<T> {
    /// The elements from the last to the first, on a range with both bounds (H.6 rule 3, H.7 rule 3).
    pub extern "intrinsic" fn rev(self) -> Iterator<T>;

    /// `f(x)` for each element `x`; it stays reversible (H.7 rule 3).
    pub extern "intrinsic" fn map<U, F: Fn(T) -> U>(self, f: F) -> Iterator<U>;

    /// The elements for which `f` is true (H.7).
    pub extern "intrinsic" fn filter<F: Fn(T) -> bool>(self, f: F) -> Iterator<T>;

    /// `init` replaced by `f(acc, x)` for each element, the last `acc` (H.7).
    pub extern "intrinsic" fn fold<A, F: Fn(A, T) -> A>(self, init: A, f: F) -> A;

    /// The number of elements (H.7).
    pub extern "intrinsic" fn count(self) -> usize;

    /// The pairs of the elements at the same position, ending when either ends; reversible when both sources are (H.7 rule 3).
    pub extern "intrinsic" fn zip<U, I: IntoIterator<U>>(self, o: I) -> Iterator<(T, U)>;

    /// `(k, x)` with `k` counting from 0; it stays reversible (H.7 rule 3).
    pub extern "intrinsic" fn enumerate(self) -> Iterator<(usize, T)>;

    /// Whether `f` is true for some element (H.7).
    pub extern "intrinsic" fn any<F: Fn(T) -> bool>(self, f: F) -> bool;

    /// Whether `f` is true for every element (H.7).
    pub extern "intrinsic" fn all<F: Fn(T) -> bool>(self, f: F) -> bool;
}

/// The consumer of a range whose elements are integers that can be added (H.7).
impl<T: Ord + Add + Zero> Range<T> {
    /// The elements added with `+` from `T::ZERO`.
    pub extern "intrinsic" fn sum(self) -> T;
}

/// The adaptors and consumers of an iterator (Appendix H.7), whose bodies the core gives. `rev` applies where H.7 rule 3
/// allows it, which the core keeps track of, and a closure literal argument is inlined, any other argument (a function's name, a closure variable) is called as a function value.
impl<T> Iterator<T> {
    /// `f(x)` for each element `x`.
    pub extern "intrinsic" fn map<U, F: Fn(T) -> U>(self, f: F) -> Iterator<U>;

    /// The elements for which `f` is true.
    pub extern "intrinsic" fn filter<F: Fn(T) -> bool>(self, f: F) -> Iterator<T>;

    /// `init` replaced by `f(acc, x)` for each element, the last `acc`.
    pub extern "intrinsic" fn fold<A, F: Fn(A, T) -> A>(self, init: A, f: F) -> A;

    /// The number of elements.
    pub extern "intrinsic" fn count(self) -> usize;

    /// The pairs of the elements at the same position, ending when either ends.
    pub extern "intrinsic" fn zip<U, I: IntoIterator<U>>(self, o: I) -> Iterator<(T, U)>;

    /// `(k, x)` with `k` counting from 0.
    pub extern "intrinsic" fn enumerate(self) -> Iterator<(usize, T)>;

    /// The same elements from the last to the first, on an iterator H.7 rule 3 allows.
    pub extern "intrinsic" fn rev(self) -> Iterator<T>;

    /// Whether `f` is true for some element, stopping at the first.
    pub extern "intrinsic" fn any<F: Fn(T) -> bool>(self, f: F) -> bool;

    /// Whether `f` is true for every element, stopping at the first for which it is false.
    pub extern "intrinsic" fn all<F: Fn(T) -> bool>(self, f: F) -> bool;
}
```

`Reversible` is declared with the iterators, in `std::sequences`, and implemented for the type `Iterator<T>`: the adaptors that keep reversibility (the iterator of an array, an integer range, and a `map`, `enumerate`, `zip` or `rev` of those) are that one type, so the checker tracks which iterators are reversible and a `rev` on any other is `E0161`. The fence below opens with the `impl` of `sum`, then declares `Reversible` and the iterable sources:

```rust
/// The consumer of an iterator whose elements can be added (Appendix H.7): the bounds are those of the `impl`, so `sum` is no
/// method of an iterator over a type without `Add` and `Zero`.
impl<T: Add + Zero> Iterator<T> {
    /// The elements added with `+` from `T::ZERO`.
    pub extern "intrinsic" fn sum(self) -> T;
}

/// What `rev` needs (H.7 rule 3): implemented by the reversible sources, the iterator of an array, an integer range, and a `map`,
/// `enumerate`, `zip` or `rev` of those. `rev` on any other iterator has no impl (`E0161`).
pub trait Reversible<T> {
    /// The elements in reverse order.
    fn rev(self) -> Iterator<T>;
}

/// An array is an iterable source (H.5, H.7).
impl<T, const N: usize> IntoIterator<T> for [T; N] {
    fn into_iter(self) -> Iterator<T> {
        self.iter()
    }
}

/// A range over an integer type is an iterable source (H.6 rule 3, H.7).
impl<T: Ord> IntoIterator<T> for Range<T> {
    fn into_iter(self) -> Iterator<T> {
        self.map(|x| x)
    }
}

/// An iterator is its own iterable source (H.7).
impl<T> IntoIterator<T> for Iterator<T> {
    fn into_iter(self) -> Iterator<T> {
        self
    }
}

/// A range over an integer type is reversible (H.6 rule 3, H.7 rule 3).
impl<T> Reversible<T> for Range<T> {
    extern "intrinsic" fn rev(self) -> Iterator<T>;
}

/// The reversible iterators (H.7 rule 3): which iterator is reversible is tracked by the core, and `rev` on any other is
/// `E0161`.
impl<T> Reversible<T> for Iterator<T> {
    extern "intrinsic" fn rev(self) -> Iterator<T>;
}
```

### 22.11 `Option`

The optional value is an ordinary enum of `std::option`, file `option.msl`, with `#[derive(..)]` like any enum; the prelude re-exports it and its two variants, so `Some(x)` and `None` are written bare. No rule of the compiler, the checker, the elaborator or the transpiler names `Option`. `T?` is its type in every type position (§1.2.8, Appendix B); `?` (§1.8.14), a trailing parameter left out (§3.2.2) and the implicit `Some` of an argument (§3.2.3) are the traits `Try`, `Omittable` and `Lift` of §22.7, implemented here; a model's own `Option` is another enum with none of them. Its layout is the layout of every enum with a payload (§2): one tag level, true for `Some`, then `T`. The methods of H.4 are written in MSL in the same file, found by the ordinary method lookup.

```rust
/// A value of type `T` or none (§3.3), written `T?`. The enum is ordinary: its tag and its layout are those of §2's rule for an enum.
#[derive(Repr, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Option<T> {
    /// No value.
    None,
    /// A value of type `T`.
    Some(T),
}

impl<T> Default for Option<T> {
    /// `None`: the value a carrier of type `T?` starts at.
    fn default() -> T? {
        None
    }
}

/// `?` on an option (§1.8.14): continue with the payload, or return `None`.
impl<T, U> Try<T, U?> for T? {
    fn branch(self) -> ControlFlow<T, U?> {
        match self {
            Some(v) => ControlFlow::Continue(v),
            None => {
                let nothing: U? = None;
                ControlFlow::Break(nothing)
            },
        }
    }
}

/// A parameter of type `T?` may be left out (§3.2.2).
impl<T> Omittable for T? {
    fn omitted() -> T? {
        None
    }
}

/// The implicit `Some` of an argument (§3.2.3).
impl<T> Lift<T> for T? {
    fn lift(x: T) -> T? {
        Some(x)
    }
}

/// The methods of `Option` (Appendix H.4).
impl<T> Option<T> {
    /// Whether the value is a `Some`.
    pub fn is_some(self) -> bool {
        match self {
            Some(_) => true,
            None => false,
        }
    }

    /// Whether the value is `None`.
    pub fn is_none(self) -> bool {
        match self {
            Some(_) => false,
            None => true,
        }
    }

    /// The payload of a `Some`; panics on `None` (§1 rule 11).
    pub extern "intrinsic" fn unwrap(self) -> T;

    /// The payload of a `Some`, `d` on `None`; `d` is always evaluated.
    pub fn unwrap_or(self, d: T) -> T {
        match self {
            Some(v) => v,
            None => d,
        }
    }

    /// The payload of a `Some`, `f()` on `None`; `f` is called only then.
    pub fn unwrap_or_else<F: Fn() -> T>(self, f: F) -> T {
        match self {
            Some(v) => v,
            None => f(),
        }
    }

    /// `Some(f(v))` for `Some(v)`, `None` for `None`.
    pub fn map<U, F: Fn(T) -> U>(self, f: F) -> U? {
        match self {
            Some(v) => Some(f(v)),
            None => None,
        }
    }

    /// `f(v)` for `Some(v)`, `None` for `None`.
    pub fn and_then<U, F: Fn(T) -> U?>(self, f: F) -> U? {
        match self {
            Some(v) => f(v),
            None => None,
        }
    }

    /// The value when it is a `Some`, `o` otherwise.
    pub fn or(self, o: T?) -> T? {
        match self {
            Some(v) => Some(v),
            None => o,
        }
    }
}
```

1. `Option<u8>` is ordered by the derive (`None` below every `Some`); `Option<bool>` is not, because `bool` has no `PartialOrd`. `() == ()` holds.
2. `Option` carries `RecordValue` and `TableRow` by the structural impls of P1.4 (a record field or a table cell of type `T?` whose `T` has them), not by a rule that names it.
3. `x as T?` is `(x as T)?`. The POM keeps `T?` as written.
4. `Option::expect` is no method of the library: a call is `E0161`. `unwrap` stays; a param that must hold a condition says so in a `where` (§8.1.1).

### 22.12 The methods of the numbers and `bool`

The methods of Appendix H.1 to H.3 are declared in `std::numbers`, file `numbers.msl`: one inherent `impl` per family of types, `Float<N>`, `UInt<N>`, `Int<N>` and `bool`, each method `extern "intrinsic"` (§3 rule 10), its body the arithmetic of the format, which the engine gives. A method call on a number or a `bool` finds them as it finds a method of any `impl` (§3.7.8), so a name none of them declares is no method of the type (`E0161`, Appendix H rule 1). A signature writes `Self` for the type of its `impl`, as Appendix H does (§1.2.13). The namespace declares the operator impls of the numbers (P1.11) beside them, and no other item.

```rust
/// The float types `f16`, `f32`, `f64` and `f128` (H.2): IEEE 754 results of the format, the mathematical functions
/// correctly rounded within one unit in the last place.
impl<const N: usize> Float<N> {
    /// The absolute value.
    pub extern "intrinsic" fn abs(self) -> Self;

    /// The square root, NaN below zero.
    pub extern "intrinsic" fn sqrt(self) -> Self;

    /// The value raised to a float power.
    pub extern "intrinsic" fn powf(self, e: Self) -> Self;

    /// The value raised to an integer power.
    pub extern "intrinsic" fn powi(self, e: i32) -> Self;

    /// `e` raised to the value.
    pub extern "intrinsic" fn exp(self) -> Self;

    /// The natural logarithm.
    pub extern "intrinsic" fn ln(self) -> Self;

    /// The base-10 logarithm.
    pub extern "intrinsic" fn log10(self) -> Self;

    /// The base-2 logarithm.
    pub extern "intrinsic" fn log2(self) -> Self;

    /// The sine, in radians.
    pub extern "intrinsic" fn sin(self) -> Self;

    /// The cosine, in radians.
    pub extern "intrinsic" fn cos(self) -> Self;

    /// The tangent, in radians.
    pub extern "intrinsic" fn tan(self) -> Self;

    /// The arcsine.
    pub extern "intrinsic" fn asin(self) -> Self;

    /// The arccosine.
    pub extern "intrinsic" fn acos(self) -> Self;

    /// The arctangent.
    pub extern "intrinsic" fn atan(self) -> Self;

    /// The angle of the point `(x, self)`, from `-π` to `π`.
    pub extern "intrinsic" fn atan2(self, x: Self) -> Self;

    /// The hyperbolic sine.
    pub extern "intrinsic" fn sinh(self) -> Self;

    /// The hyperbolic cosine.
    pub extern "intrinsic" fn cosh(self) -> Self;

    /// The hyperbolic tangent.
    pub extern "intrinsic" fn tanh(self) -> Self;

    /// The greatest integer not above the value.
    pub extern "intrinsic" fn floor(self) -> Self;

    /// The least integer not below the value.
    pub extern "intrinsic" fn ceil(self) -> Self;

    /// The nearest integer, a tie going away from zero.
    pub extern "intrinsic" fn round(self) -> Self;

    /// The integer part, toward zero.
    pub extern "intrinsic" fn trunc(self) -> Self;

    /// The value minus its `trunc`.
    pub extern "intrinsic" fn fract(self) -> Self;

    /// The lesser of the two.
    pub extern "intrinsic" fn min(self, o: Self) -> Self;

    /// The greater of the two.
    pub extern "intrinsic" fn max(self, o: Self) -> Self;

    /// The value held between `lo` and `hi`; panics if `lo > hi`.
    pub extern "intrinsic" fn clamp(self, lo: Self, hi: Self) -> Self;

    /// `1.0`, `-1.0` or NaN, by the sign of the value.
    pub extern "intrinsic" fn signum(self) -> Self;

    /// The remainder `r` with `0 <= r < |d|`.
    pub extern "intrinsic" fn rem_euclid(self, d: Self) -> Self;

    /// The square root of the sum of the squares, without overflow.
    pub extern "intrinsic" fn hypot(self, o: Self) -> Self;

    /// The magnitude of the value with the sign bit of `s`, NaN included.
    pub extern "intrinsic" fn copysign(self, s: Self) -> Self;

    /// `self * a + b`, rounded once.
    pub extern "intrinsic" fn mul_add(self, a: Self, b: Self) -> Self;

    /// The value times `180 / pi`, the constant correctly rounded to the format.
    pub extern "intrinsic" fn to_degrees(self) -> Self;

    /// The value times `pi / 180`, the constant correctly rounded to the format.
    pub extern "intrinsic" fn to_radians(self) -> Self;

    /// The integer `q` of `self = d * q + r` with `0 <= r < |d|`, rounded to the format; NaN for a zero `d`.
    pub extern "intrinsic" fn div_euclid(self, d: Self) -> Self;

    /// The real cube root, odd.
    pub extern "intrinsic" fn cbrt(self) -> Self;

    /// `exp(x) - 1`, accurate near zero.
    pub extern "intrinsic" fn exp_m1(self) -> Self;

    /// `ln(1 + x)`, accurate near zero; `-inf` at `-1.0`, NaN below.
    pub extern "intrinsic" fn ln_1p(self) -> Self;

    /// Whether the value is NaN.
    pub extern "intrinsic" fn is_nan(self) -> bool;

    /// Whether the value is neither NaN nor an infinity.
    pub extern "intrinsic" fn is_finite(self) -> bool;

    /// Whether the value is an infinity.
    pub extern "intrinsic" fn is_infinite(self) -> bool;
}

/// The unsigned integer types, `uN`, `UInt<N>` and `usize` (H.1): arithmetic wraps (§1 rule 6).
impl<const N: usize> UInt<N> {
    /// The lesser of the two.
    pub extern "intrinsic" fn min(self, o: Self) -> Self;

    /// The greater of the two.
    pub extern "intrinsic" fn max(self, o: Self) -> Self;

    /// The value held between `lo` and `hi`; panics if `lo > hi`.
    pub extern "intrinsic" fn clamp(self, lo: Self, hi: Self) -> Self;

    /// The value raised to `e`, wrapping.
    pub extern "intrinsic" fn pow(self, e: u32) -> Self;

    /// The remainder `r` with `0 <= r < |d|`; panics if `d` is zero.
    pub extern "intrinsic" fn rem_euclid(self, d: Self) -> Self;

    /// `Some` of the sum, `None` on overflow.
    pub extern "intrinsic" fn checked_add(self, o: Self) -> Option<Self>;

    /// `Some` of the difference, `None` on overflow.
    pub extern "intrinsic" fn checked_sub(self, o: Self) -> Option<Self>;

    /// `Some` of the product, `None` on overflow.
    pub extern "intrinsic" fn checked_mul(self, o: Self) -> Option<Self>;

    /// The sum, clamped at the bounds of the type.
    pub extern "intrinsic" fn saturating_add(self, o: Self) -> Self;

    /// The difference, clamped at the bounds of the type.
    pub extern "intrinsic" fn saturating_sub(self, o: Self) -> Self;

    /// The product, clamped at the bounds of the type.
    pub extern "intrinsic" fn saturating_mul(self, o: Self) -> Self;

    /// The distance of the two, never wrapping.
    pub extern "intrinsic" fn abs_diff(self, o: Self) -> Self;

    /// The sum modulo `2^N`.
    pub extern "intrinsic" fn wrapping_add(self, o: Self) -> Self;

    /// The difference modulo `2^N`.
    pub extern "intrinsic" fn wrapping_sub(self, o: Self) -> Self;

    /// The product modulo `2^N`.
    pub extern "intrinsic" fn wrapping_mul(self, o: Self) -> Self;

    /// The zero bits above the highest set bit, among the `N`.
    pub extern "intrinsic" fn leading_zeros(self) -> u32;

    /// The zero bits below the lowest set bit; `N` for zero.
    pub extern "intrinsic" fn trailing_zeros(self) -> u32;

    /// The set bits.
    pub extern "intrinsic" fn count_ones(self) -> u32;

    /// The `N` bits rotated `n` places toward the high end, `n` taken modulo `N`.
    pub extern "intrinsic" fn rotate_left(self, n: u32) -> Self;

    /// The `N` bits rotated `n` places toward the low end, `n` taken modulo `N`.
    pub extern "intrinsic" fn rotate_right(self, n: u32) -> Self;

    /// The integer `q` of `self = q * d + r` with `0 <= r < |d|`; panics if `d` is zero.
    pub extern "intrinsic" fn div_euclid(self, d: Self) -> Self;
}

/// The signed integer types, `iN`, `Int<N>` and `isize` (H.1): two's complement, arithmetic wraps (§1 rule 6); `abs` and
/// `signum` are theirs alone.
impl<const N: usize> Int<N> {
    /// The absolute value; the least value wraps to itself.
    pub extern "intrinsic" fn abs(self) -> Self;

    /// `-1`, `0` or `1`, by the sign of the value.
    pub extern "intrinsic" fn signum(self) -> Self;

    /// The lesser of the two.
    pub extern "intrinsic" fn min(self, o: Self) -> Self;

    /// The greater of the two.
    pub extern "intrinsic" fn max(self, o: Self) -> Self;

    /// The value held between `lo` and `hi`; panics if `lo > hi`.
    pub extern "intrinsic" fn clamp(self, lo: Self, hi: Self) -> Self;

    /// The value raised to `e`, wrapping.
    pub extern "intrinsic" fn pow(self, e: u32) -> Self;

    /// The remainder `r` with `0 <= r < |d|`; panics if `d` is zero.
    pub extern "intrinsic" fn rem_euclid(self, d: Self) -> Self;

    /// `Some` of the sum, `None` on overflow.
    pub extern "intrinsic" fn checked_add(self, o: Self) -> Option<Self>;

    /// `Some` of the difference, `None` on overflow.
    pub extern "intrinsic" fn checked_sub(self, o: Self) -> Option<Self>;

    /// `Some` of the product, `None` on overflow.
    pub extern "intrinsic" fn checked_mul(self, o: Self) -> Option<Self>;

    /// The sum, clamped at the bounds of the type.
    pub extern "intrinsic" fn saturating_add(self, o: Self) -> Self;

    /// The difference, clamped at the bounds of the type.
    pub extern "intrinsic" fn saturating_sub(self, o: Self) -> Self;

    /// The product, clamped at the bounds of the type.
    pub extern "intrinsic" fn saturating_mul(self, o: Self) -> Self;

    /// The distance of the two, never wrapping.
    pub extern "intrinsic" fn abs_diff(self, o: Self) -> UInt<N>;

    /// The sum modulo `2^N`.
    pub extern "intrinsic" fn wrapping_add(self, o: Self) -> Self;

    /// The difference modulo `2^N`.
    pub extern "intrinsic" fn wrapping_sub(self, o: Self) -> Self;

    /// The product modulo `2^N`.
    pub extern "intrinsic" fn wrapping_mul(self, o: Self) -> Self;

    /// The zero bits above the highest set bit, among the `N`.
    pub extern "intrinsic" fn leading_zeros(self) -> u32;

    /// The zero bits below the lowest set bit; `N` for zero.
    pub extern "intrinsic" fn trailing_zeros(self) -> u32;

    /// The set bits.
    pub extern "intrinsic" fn count_ones(self) -> u32;

    /// The `N` bits rotated `n` places toward the high end, `n` taken modulo `N`.
    pub extern "intrinsic" fn rotate_left(self, n: u32) -> Self;

    /// The `N` bits rotated `n` places toward the low end, `n` taken modulo `N`.
    pub extern "intrinsic" fn rotate_right(self, n: u32) -> Self;

    /// The integer `q` of `self = q * d + r` with `0 <= r < |d|`; panics if `d` is zero.
    pub extern "intrinsic" fn div_euclid(self, d: Self) -> Self;
}

/// `bool` (H.3): an `Option` made from a condition.
impl bool {
    /// `Some(f())` when true, `None` otherwise; `f` is called only when true.
    pub fn then<T, F: Fn() -> T>(self, f: F) -> Option<T> {
        if self {
            Some(f())
        } else {
            None
        }
    }

    /// `Some(v)` when true, `None` otherwise.
    pub fn then_some<T>(self, v: T) -> Option<T> {
        if self {
            Some(v)
        } else {
            None
        }
    }
}
```

```rust
/// `a + b` on `UInt<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Add for UInt<N> {
    extern "intrinsic" fn add(self, rhs: Self) -> Self;
}

/// `a - b` on `UInt<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Sub for UInt<N> {
    extern "intrinsic" fn sub(self, rhs: Self) -> Self;
}

/// `a * b` on `UInt<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Mul for UInt<N> {
    extern "intrinsic" fn mul(self, rhs: Self) -> Self;
}

/// `a / b` on `UInt<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Div for UInt<N> {
    extern "intrinsic" fn div(self, rhs: Self) -> Self;
}

/// `a % b` on `UInt<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Rem for UInt<N> {
    extern "intrinsic" fn rem(self, rhs: Self) -> Self;
}

/// `-a` on `UInt<N>` (H.10, §1.5.20): `0 - a` modulo `2^N`.
impl<const N: usize> Neg for UInt<N> {
    extern "intrinsic" fn neg(self) -> Self;
}

/// `==` and `!=` on `UInt<N>` (H.8 rule 2).
impl<const N: usize> PartialEq for UInt<N> {
    extern "intrinsic" fn eq(self, other: Self) -> bool;
    extern "intrinsic" fn ne(self, other: Self) -> bool;
}

/// `<`, `<=`, `>` and `>=` on `UInt<N>` (H.8 rule 3).
impl<const N: usize> PartialOrd for UInt<N> {
    extern "intrinsic" fn lt(self, other: Self) -> bool;
    extern "intrinsic" fn le(self, other: Self) -> bool;
    extern "intrinsic" fn gt(self, other: Self) -> bool;
    extern "intrinsic" fn ge(self, other: Self) -> bool;
}

/// `a + b` on `Int<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Add for Int<N> {
    extern "intrinsic" fn add(self, rhs: Self) -> Self;
}

/// `a - b` on `Int<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Sub for Int<N> {
    extern "intrinsic" fn sub(self, rhs: Self) -> Self;
}

/// `a * b` on `Int<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Mul for Int<N> {
    extern "intrinsic" fn mul(self, rhs: Self) -> Self;
}

/// `a / b` on `Int<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Div for Int<N> {
    extern "intrinsic" fn div(self, rhs: Self) -> Self;
}

/// `a % b` on `Int<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Rem for Int<N> {
    extern "intrinsic" fn rem(self, rhs: Self) -> Self;
}

/// `-a` on `Int<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Neg for Int<N> {
    extern "intrinsic" fn neg(self) -> Self;
}

/// `==` and `!=` on `Int<N>` (H.8 rule 2).
impl<const N: usize> PartialEq for Int<N> {
    extern "intrinsic" fn eq(self, other: Self) -> bool;
    extern "intrinsic" fn ne(self, other: Self) -> bool;
}

/// `<`, `<=`, `>` and `>=` on `Int<N>` (H.8 rule 3).
impl<const N: usize> PartialOrd for Int<N> {
    extern "intrinsic" fn lt(self, other: Self) -> bool;
    extern "intrinsic" fn le(self, other: Self) -> bool;
    extern "intrinsic" fn gt(self, other: Self) -> bool;
    extern "intrinsic" fn ge(self, other: Self) -> bool;
}

/// `a + b` on `Float<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Add for Float<N> {
    extern "intrinsic" fn add(self, rhs: Self) -> Self;
}

/// `a - b` on `Float<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Sub for Float<N> {
    extern "intrinsic" fn sub(self, rhs: Self) -> Self;
}

/// `a * b` on `Float<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Mul for Float<N> {
    extern "intrinsic" fn mul(self, rhs: Self) -> Self;
}

/// `a / b` on `Float<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Div for Float<N> {
    extern "intrinsic" fn div(self, rhs: Self) -> Self;
}

/// `a % b` on `Float<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Rem for Float<N> {
    extern "intrinsic" fn rem(self, rhs: Self) -> Self;
}

/// `-a` on `Float<N>` (H.10): the arithmetic of the format.
impl<const N: usize> Neg for Float<N> {
    extern "intrinsic" fn neg(self) -> Self;
}

/// `==` and `!=` on `Float<N>` (H.8 rule 2).
impl<const N: usize> PartialEq for Float<N> {
    extern "intrinsic" fn eq(self, other: Self) -> bool;
    extern "intrinsic" fn ne(self, other: Self) -> bool;
}

/// `<`, `<=`, `>` and `>=` on `Float<N>` (H.8 rule 3).
impl<const N: usize> PartialOrd for Float<N> {
    extern "intrinsic" fn lt(self, other: Self) -> bool;
    extern "intrinsic" fn le(self, other: Self) -> bool;
    extern "intrinsic" fn gt(self, other: Self) -> bool;
    extern "intrinsic" fn ge(self, other: Self) -> bool;
}

/// `==` and `!=` on `bool` (H.8 rule 2).
impl PartialEq for bool {
    extern "intrinsic" fn eq(self, other: Self) -> bool;
    extern "intrinsic" fn ne(self, other: Self) -> bool;
}

/// `==` and `!=` on `str` (H.8 rule 2): by code point.
impl PartialEq for str {
    extern "intrinsic" fn eq(self, other: Self) -> bool;
    extern "intrinsic" fn ne(self, other: Self) -> bool;
}

/// `<`, `<=`, `>` and `>=` on `str` (H.8 rule 3): lexicographic by code point.
impl PartialOrd for str {
    extern "intrinsic" fn lt(self, other: Self) -> bool;
    extern "intrinsic" fn le(self, other: Self) -> bool;
    extern "intrinsic" fn gt(self, other: Self) -> bool;
    extern "intrinsic" fn ge(self, other: Self) -> bool;
}

/// Every `UInt<N>` equals itself (H.8 rules 2 and 7).
impl<const N: usize> Eq for UInt<N> {}

/// Any two `UInt<N>` are ordered (H.8 rules 3 and 7).
impl<const N: usize> Ord for UInt<N> {}

/// `UInt<N>` may be shown (H.8 rules 5 and 7).
impl<const N: usize> Debug for UInt<N> {}

/// `UInt<N>` may be hashed (H.8 rules 5 and 7).
impl<const N: usize> Hash for UInt<N> {}

/// Every `Int<N>` equals itself (H.8 rules 2 and 7).
impl<const N: usize> Eq for Int<N> {}

/// Any two `Int<N>` are ordered (H.8 rules 3 and 7).
impl<const N: usize> Ord for Int<N> {}

/// `Int<N>` may be shown (H.8 rules 5 and 7).
impl<const N: usize> Debug for Int<N> {}

/// `Int<N>` may be hashed (H.8 rules 5 and 7).
impl<const N: usize> Hash for Int<N> {}

/// `Float<N>` may be shown (H.8 rules 5 and 7); it has no `Eq`, `Ord` or `Hash`, as NaN is not equal to itself.
impl<const N: usize> Debug for Float<N> {}

/// Every `bool` equals itself (H.8 rules 2 and 7); `bool` has no `PartialOrd`, so no `Ord`.
impl Eq for bool {}

/// `bool` may be shown (H.8 rules 5 and 7).
impl Debug for bool {}

/// `bool` may be hashed (H.8 rules 5 and 7).
impl Hash for bool {}

/// Every `str` equals itself (H.8 rules 2 and 7).
impl Eq for str {}

/// Any two `str` are ordered, lexicographically by code point (H.8 rules 3 and 7).
impl Ord for str {}

/// `str` may be shown (H.8 rules 5 and 7).
impl Debug for str {}

/// `str` may be hashed (H.8 rules 5 and 7).
impl Hash for str {}

/// `a & b` on `bool` (H.10, §1.5.3): the logic of two truth values, both operands evaluated.
impl BitAnd for bool {
    extern "intrinsic" fn bitand(self, rhs: Self) -> Self;
}

/// `a | b` on `bool` (H.10, §1.5.3): the logic of two truth values, both operands evaluated.
impl BitOr for bool {
    extern "intrinsic" fn bitor(self, rhs: Self) -> Self;
}

/// `a ^ b` on `bool` (H.10, §1.5.3): the logic of two truth values, both operands evaluated.
impl BitXor for bool {
    extern "intrinsic" fn bitxor(self, rhs: Self) -> Self;
}

/// `!a` on `bool` (H.10, §1.5.2): the negation.
impl Not for bool {
    extern "intrinsic" fn not(self) -> Self;
}

/// `a & b` on `UInt<N>` (H.10, §1.5.3): bit by bit.
impl<const N: usize> BitAnd for UInt<N> {
    extern "intrinsic" fn bitand(self, rhs: Self) -> Self;
}

/// `a | b` on `UInt<N>` (H.10, §1.5.3): bit by bit.
impl<const N: usize> BitOr for UInt<N> {
    extern "intrinsic" fn bitor(self, rhs: Self) -> Self;
}

/// `a ^ b` on `UInt<N>` (H.10, §1.5.3): bit by bit.
impl<const N: usize> BitXor for UInt<N> {
    extern "intrinsic" fn bitxor(self, rhs: Self) -> Self;
}

/// `!a` on `UInt<N>` (H.10, §1.5.2): the complement of every bit.
impl<const N: usize> Not for UInt<N> {
    extern "intrinsic" fn not(self) -> Self;
}

/// `a << k` on `UInt<N>` by a `UInt<M>` (H.10, §1.5.4): a shift to the left by an integer of any integer type.
impl<const N: usize, const M: usize> Shl<UInt<M>> for UInt<N> {
    extern "intrinsic" fn shl(self, rhs: UInt<M>) -> Self;
}

/// `a << k` on `UInt<N>` by a `Int<M>` (H.10, §1.5.4): a shift to the left by an integer of any integer type.
impl<const N: usize, const M: usize> Shl<Int<M>> for UInt<N> {
    extern "intrinsic" fn shl(self, rhs: Int<M>) -> Self;
}

/// `a >> k` on `UInt<N>` by a `UInt<M>` (H.10, §1.5.4): a shift to the right by an integer of any integer type.
impl<const N: usize, const M: usize> Shr<UInt<M>> for UInt<N> {
    extern "intrinsic" fn shr(self, rhs: UInt<M>) -> Self;
}

/// `a >> k` on `UInt<N>` by a `Int<M>` (H.10, §1.5.4): a shift to the right by an integer of any integer type.
impl<const N: usize, const M: usize> Shr<Int<M>> for UInt<N> {
    extern "intrinsic" fn shr(self, rhs: Int<M>) -> Self;
}

/// `a & b` on `Int<N>` (H.10, §1.5.3): bit by bit.
impl<const N: usize> BitAnd for Int<N> {
    extern "intrinsic" fn bitand(self, rhs: Self) -> Self;
}

/// `a | b` on `Int<N>` (H.10, §1.5.3): bit by bit.
impl<const N: usize> BitOr for Int<N> {
    extern "intrinsic" fn bitor(self, rhs: Self) -> Self;
}

/// `a ^ b` on `Int<N>` (H.10, §1.5.3): bit by bit.
impl<const N: usize> BitXor for Int<N> {
    extern "intrinsic" fn bitxor(self, rhs: Self) -> Self;
}

/// `!a` on `Int<N>` (H.10, §1.5.2): the complement of every bit.
impl<const N: usize> Not for Int<N> {
    extern "intrinsic" fn not(self) -> Self;
}

/// `a << k` on `Int<N>` by a `UInt<M>` (H.10, §1.5.4): a shift to the left by an integer of any integer type.
impl<const N: usize, const M: usize> Shl<UInt<M>> for Int<N> {
    extern "intrinsic" fn shl(self, rhs: UInt<M>) -> Self;
}

/// `a << k` on `Int<N>` by a `Int<M>` (H.10, §1.5.4): a shift to the left by an integer of any integer type.
impl<const N: usize, const M: usize> Shl<Int<M>> for Int<N> {
    extern "intrinsic" fn shl(self, rhs: Int<M>) -> Self;
}

/// `a >> k` on `Int<N>` by a `UInt<M>` (H.10, §1.5.4): a shift to the right by an integer of any integer type.
impl<const N: usize, const M: usize> Shr<UInt<M>> for Int<N> {
    extern "intrinsic" fn shr(self, rhs: UInt<M>) -> Self;
}

/// `a >> k` on `Int<N>` by a `Int<M>` (H.10, §1.5.4): a shift to the right by an integer of any integer type.
impl<const N: usize, const M: usize> Shr<Int<M>> for Int<N> {
    extern "intrinsic" fn shr(self, rhs: Int<M>) -> Self;
}

/// The additive identity of `UInt<N>` (H.7).
impl<const N: usize> Zero for UInt<N> {
    const ZERO: Self = 0;
}

/// The additive identity of `Int<N>` (H.7).
impl<const N: usize> Zero for Int<N> {
    const ZERO: Self = 0;
}

/// The additive identity of `Float<N>` (H.7).
impl<const N: usize> Zero for Float<N> {
    const ZERO: Self = 0.0;
}

/// The associated constants of the unsigned integers (H.1): the least and the greatest value and the width.
impl<const N: usize> UInt<N> {
    pub const MIN: Self = 0;
    pub const MAX: Self = !0;
    pub const BITS: u32 = N as u32;
}

/// The associated constants of the signed integers (H.1).
impl<const N: usize> Int<N> {
    pub const MIN: Self = -1 << (N - 1);
    pub const MAX: Self = !(-1 << (N - 1));
    pub const BITS: u32 = N as u32;
}

/// The associated constants of `f16` (H.2).
impl Float<16> {
    pub const EPSILON: Self = 0.0009765625;
    pub const MIN_POSITIVE: Self = 6.103515625e-5;
    pub const MAX: Self = 65504.0;
    pub const MIN: Self = -65504.0;
    pub const INFINITY: Self = 1.0 / 0.0;
    pub const NEG_INFINITY: Self = -1.0 / 0.0;
    pub const NAN: Self = 0.0 / 0.0;
    pub const PI: Self = 3.141592653589793238462643383279502884;
    pub const TAU: Self = 6.283185307179586476925286766559005768;
    pub const E: Self = 2.718281828459045235360287471352662498;
    pub const SQRT_2: Self = 1.414213562373095048801688724209698079;
    pub const LN_2: Self = 0.693147180559945309417232121458176568;
    pub const LN_10: Self = 2.302585092994045684017991454684364208;
    pub const LOG2_E: Self = 1.442695040888963407359924681001892137;
    pub const LOG10_E: Self = 0.434294481903251827651128918916605082;
    pub const FRAC_1_SQRT_2: Self = 0.707106781186547524400844362104849039;
}

/// The associated constants of `f32` (H.2).
impl Float<32> {
    pub const EPSILON: Self = 1.1920929e-7;
    pub const MIN_POSITIVE: Self = 1.17549435e-38;
    pub const MAX: Self = 3.4028235e38;
    pub const MIN: Self = -3.4028235e38;
    pub const INFINITY: Self = 1.0 / 0.0;
    pub const NEG_INFINITY: Self = -1.0 / 0.0;
    pub const NAN: Self = 0.0 / 0.0;
    pub const PI: Self = 3.141592653589793238462643383279502884;
    pub const TAU: Self = 6.283185307179586476925286766559005768;
    pub const E: Self = 2.718281828459045235360287471352662498;
    pub const SQRT_2: Self = 1.414213562373095048801688724209698079;
    pub const LN_2: Self = 0.693147180559945309417232121458176568;
    pub const LN_10: Self = 2.302585092994045684017991454684364208;
    pub const LOG2_E: Self = 1.442695040888963407359924681001892137;
    pub const LOG10_E: Self = 0.434294481903251827651128918916605082;
    pub const FRAC_1_SQRT_2: Self = 0.707106781186547524400844362104849039;
}

/// The associated constants of `f64` (H.2).
impl Float<64> {
    pub const EPSILON: Self = 2.220446049250313e-16;
    pub const MIN_POSITIVE: Self = 2.2250738585072014e-308;
    pub const MAX: Self = 1.7976931348623157e308;
    pub const MIN: Self = -1.7976931348623157e308;
    pub const INFINITY: Self = 1.0 / 0.0;
    pub const NEG_INFINITY: Self = -1.0 / 0.0;
    pub const NAN: Self = 0.0 / 0.0;
    pub const PI: Self = 3.141592653589793238462643383279502884;
    pub const TAU: Self = 6.283185307179586476925286766559005768;
    pub const E: Self = 2.718281828459045235360287471352662498;
    pub const SQRT_2: Self = 1.414213562373095048801688724209698079;
    pub const LN_2: Self = 0.693147180559945309417232121458176568;
    pub const LN_10: Self = 2.302585092994045684017991454684364208;
    pub const LOG2_E: Self = 1.442695040888963407359924681001892137;
    pub const LOG10_E: Self = 0.434294481903251827651128918916605082;
    pub const FRAC_1_SQRT_2: Self = 0.707106781186547524400844362104849039;
}

/// The associated constants of `f128` (H.2).
impl Float<128> {
    pub const EPSILON: Self = 1.9259299443872358530559779425849273e-34;
    pub const MIN_POSITIVE: Self = 3.3621031431120935062626778173217526e-4932;
    pub const MAX: Self = 1.18973149535723176508575932662800702e4932;
    pub const MIN: Self = -1.18973149535723176508575932662800702e4932;
    pub const INFINITY: Self = 1.0 / 0.0;
    pub const NEG_INFINITY: Self = -1.0 / 0.0;
    pub const NAN: Self = 0.0 / 0.0;
    pub const PI: Self = 3.141592653589793238462643383279502884;
    pub const TAU: Self = 6.283185307179586476925286766559005768;
    pub const E: Self = 2.718281828459045235360287471352662498;
    pub const SQRT_2: Self = 1.414213562373095048801688724209698079;
    pub const LN_2: Self = 0.693147180559945309417232121458176568;
    pub const LN_10: Self = 2.302585092994045684017991454684364208;
    pub const LOG2_E: Self = 1.442695040888963407359924681001892137;
    pub const LOG10_E: Self = 0.434294481903251827651128918916605082;
    pub const FRAC_1_SQRT_2: Self = 0.707106781186547524400844362104849039;
}

/// The levels of a `bool` (§2 rule 1): the value. The engine moves them unchanged (§2 rule 8).
impl Repr for bool {
    const WIDTH: u32 = 1;
    extern "intrinsic" fn encode(self) -> [bool; 1];
    extern "intrinsic" fn decode(levels: [bool; 1]) -> Option<Self>;
}

/// The levels of a `UInt<N>` (§2 rule 1): the bit pattern, least significant bit first.
impl<const N: usize> Repr for UInt<N> {
    const WIDTH: u32 = N as u32;
    extern "intrinsic" fn encode(self) -> [bool; N];
    extern "intrinsic" fn decode(levels: [bool; N]) -> Option<Self>;
}

/// The levels of an `Int<N>` (§2 rule 1): the bit pattern, least significant bit first.
impl<const N: usize> Repr for Int<N> {
    const WIDTH: u32 = N as u32;
    extern "intrinsic" fn encode(self) -> [bool; N];
    extern "intrinsic" fn decode(levels: [bool; N]) -> Option<Self>;
}

/// The levels of a `Float<N>` (§2 rule 1): the IEEE 754 bit pattern, least significant bit first.
impl<const N: usize> Repr for Float<N> {
    const WIDTH: u32 = N as u32;
    extern "intrinsic" fn encode(self) -> [bool; N];
    extern "intrinsic" fn decode(levels: [bool; N]) -> Option<Self>;
}
```

> **Amendment.** (question 37, decided 2026-12-24 by delegation) H.1: `Int<N>::MIN` is `-1 << (N - 1)`, which holds at `N = 1`.

### 22.13 The SPICE model library

`std::spice` is the namespace of the models of ngspice-47 written as ordinary modules of the language. It is outside the prelude: no item of it is visible without its path (`use std::spice::passive::Resistor;`), because names such as `Diode` and `Resistor` are common in a design's own code, and the path says where a model comes from. Its files are read only when a design names `std::spice` (§22 rule 6). Appendix I is the catalogue of record: every namespace, constant, function and module with its ports and params, generated from the library's sources; a test fails when the two differ.

1. **The namespaces.** `std::spice::constants` and `std::spice::temperature` are shared and `pub`. One namespace per kind of device holds its modules: `passive` (R, C, L, K), `source` (V, I, B and the waveforms), `controlled` (E, G, F, H), `switch` (S, W), `line` (T, O, Y, P, U), `diode` (D), `bipolar` (Q), `jfet` (J), `mesfet` (Z), `mosfet`, `bsim`, `soi` and `hisim` (M). `std::spice` re-exports nothing.
2. **The version.** `std::spice::NGSPICE_VERSION` is `"ngspice-47"`, the release the library is written from. The parity targets assert that the installed ngspice reports it.
3. **What the library is.** Each module is a module like any other: it has an `analog` block, and a `digital` block where the device has events; it is elaborated, planned and run by the ordinary pipeline. The library holds no `extern` module, no intrinsic and no construct a design's own package could not use (§22 rule 3 applies: a design may replace any item).
4. **The behavior.** A module of `std::spice` computes what the model of the same name computes in ngspice-47: its currents, charges, temperature update and noise, from the same equations, in the same order, with `std::spice::constants`. Where ngspice's source and its manual differ, the source is the reference. The equations are not restated here; the proof is the library's parity matrix against ngspice-47.
5. **Constants.** `std::spice::constants` holds the ten physical constants whose ngspice-47 digits differ from `std::constants` in the last places (`CHARGE = 1.6021766208e-19`, `BOLTZMANN = 1.38064852e-23`, `PLANCK`, `VACUUM_PERMEABILITY`, `VACUUM_PERMITTIVITY`, the two silicon dioxide constants, `REFERENCE_TEMPERATURE`, `BOLTZMANN_OVER_CHARGE` and `VT0`). The constants that equal the prelude's to the bit (`PI`, `EULER_NUMBER`, `SPEED_OF_LIGHT`, `CELSIUS_TO_KELVIN`) are read from `std::constants`, so no name is in both the prelude and `std::spice::constants`; a model of the library reads these ten and never the prelude's `ELEMENTARY_CHARGE` or `BOLTZMANN_CONSTANT`.
6. **Names.** A param is named as the first entry of ngspice's table for that quantity, in lower case; a keyword takes a trailing `_` (`as_`). The renames are a closed table: `ic-vds` and `ic-vgs` are `icvds` and `icvgs`, the diode's and the VDMOS's model `m` is `mj`, the MESA's and the HFETs' is `m_knee`, the level-6 MOS model's `ps` is `ps_sat`, the VBIC model's `dtemp` is `dtemp_model` (the instance has a `dtemp` of another meaning), the MESA's model `d` (the depth, which would take the name of its port `d`) is `d_active`, the switches' `on` and `off` are `initial`, and a transistor's type keyword is the param `polarity`. Module, port, namespace, enum, variant and function names are full words.
7. **Modules, not levels.** A device whose `level` or `version` selects a separate parameter table is a module per table; `level` and `version` are not params, except a `version` that selects among releases sharing one table, which is an enum param of the module (`Bsim3V32`'s `version`, the releases 3.2 to 3.2.4). A device that accepts two sets of required params is two modules. A list of terminals the device accepts is a module (`DiodeSelfHeating`), because a port is never optional (§8.1.8).
8. **Types and defaults.** A real is `f64`, or `Option<f64>` where ngspice reads whether it was given or computes its default from other params. A count is `u32`; a selector is `i32` with a `where` listing the values the model accepts; a flag is `bool`; a group of exclusive flags is an enum. A `where` is written where ngspice's setup refuses the value. Every param has a `///` text: the meaning, the unit in brackets and, where the name differs, ngspice's.
9. **Polarity.** The type of a transistor is the param `polarity`, an enum of ngspice's keywords with ngspice's default (`BjtPolarity::Npn`, `MosfetPolarity::Nmos`).
10. **Temperature.** A device has those of `temp`, `dtemp` that its ngspice model has, and `tnom` where its model has it or reads the circuit's nominal temperature (the option's built-in 27 °C is the default). A device that reads a temperature and has no instance temperature (the Statz MESFET's noise) reads `device_kelvin(None, 0.0)`. A model that reads a temperature calls `device_kelvin` and never `temperature()`. The params are `temp` (`Option<f64>`, degrees Celsius), `dtemp` (`f64 = 0.0`, kelvin) and `tnom` (`f64 = 27.0`, degrees Celsius). `std::spice::temperature::device_kelvin(temp, dtemp)` is the device's temperature in kelvin: `temp + CELSIUS_TO_KELVIN` when `temp` is given, else `temperature().unwrap_or(REFERENCE_TEMPERATURE) + dtemp`. Two models add the offset to a given `temp` too, as ngspice does: VBIC (`vbictemp.c` 39-41), so `Vbic` reads `device_kelvin(temp, dtemp)` plus `dtemp` when `temp` is given; and HICUM, whose instance param is `dt`, ngspice's name (`hicumL2temp.cpp` 129-131), so `Hicum2` reads `device_kelvin(temp, 0.0) + dt`.
11. **Multiplicity.** The effective multiplicity of a device is its `m` param, else `multiplicity()`, else `DEFAULT_MULTIPLICITY` (§8.5.5): `std::spice::multiplicity::parallel_count(m)`. A device that implements `InstanceMultiplicity` with that count writes one copy, and the simulator applies the copies (§8.5.6); any other scales its currents, charges and noise itself. A device that adopts it reports the quantities of ngspice's instance table for all of its copies, as ngspice does.

    | Device | Adopts `InstanceMultiplicity` | Why |
    | --- | --- | --- |
    | `Bjt`, `Capacitor`, `SemiconductorCapacitor`, `VoltageControlledCurrentSource`, `CurrentSource`, `Resistor`, `SemiconductorResistor` | yes | ngspice's code is the parallel rule |
    | `Diode`, `DiodeSelfHeating`, `GeometricDiode`, `GeometricDiodeSelfHeating` | no | ngspice folds `area * m` into the model: the answers agree but for `gmin` and the Newton path, and rule 4 asks for ngspice's equations in ngspice's order |
    | `Inductor`, `GeometricInductor` | no | `L / m` with the mutual term unscaled is ngspice's own rule |
    | `BehavioralVoltageSource`, `BehavioralCurrentSource`, `SensingBehavioralVoltageSource`, `SensingBehavioralCurrentSource` | no | `m` scales the expression, a voltage too, and `reciprocm` divides |
    | `CurrentControlledCurrentSource` | no | its sensing branch is its own, and the parallel rule would read one copy's share of the control |
    | `Bsim1`, `Bsim2`, `Bsim3`, `Bsim3SoiDd`, `Bsim3SoiDdBodyContact`, `Bsim3SoiDdBodyContactSelfHeating`, `Bsim3SoiDdBodyNode`, `Bsim3SoiDdBodyNodeSelfHeating`, `Bsim3SoiDdSelfHeating`, `Bsim3SoiFd`, `Bsim3SoiFdBodyContact`, `Bsim3SoiFdBodyContactSelfHeating`, `Bsim3SoiFdBodyNode`, `Bsim3SoiFdBodyNodeSelfHeating`, `Bsim3SoiFdSelfHeating`, `Bsim3SoiPd`, `Bsim3SoiPdBodyContact`, `Bsim3SoiPdBodyContactSelfHeating`, `Bsim3SoiPdBodyNode`, `Bsim3SoiPdBodyNodeSelfHeating`, `Bsim3SoiPdSelfHeating`, `Bsim3V0`, `Bsim3V1`, `Bsim3V32`, `Bsim4`, `Bsim4Soi`, `Bsim4SoiBodyContact`, `Bsim4SoiBodyContactSelfHeating`, `Bsim4SoiBodyNode`, `Bsim4SoiBodyNodeSelfHeating`, `Bsim4SoiSelfHeating`, `Bsim4V5`, `Bsim4V6`, `Bsim4V7`, `Hfet1`, `Hfet2`, `Hicum2`, `Hicum2SelfHeating`, `Hisim2`, `HisimHv1`, `HisimHv1SelfHeating`, `HisimHv1Substrate`, `HisimHv1SubstrateSelfHeating`, `HisimHv2`, `HisimHv2SelfHeating`, `HisimHv2Substrate`, `HisimHv2SubstrateSelfHeating`, `Jfet`, `Jfet2`, `Mesa`, `Mesfet`, `Mos1`, `Mos2`, `Mos3`, `Mos6`, `Mos9`, `Soi3`, `Soi3Body`, `Soi3BodySelfHeating`, `Vbic`, `VbicSelfHeating`, `Vdmos`, `VdmosSelfHeating` | no | the model folds `m` into its own equations and its reported quantities, in ngspice's order (rule 4) |
12. **Initial conditions.** `off` starts the Newton iteration with a device's junctions at 0 V and changes the path to the operating point, never the answer. A param `ic…` is `Option<f64>`, and where ngspice's table has only the vector `ic`, the param is `ic: [Option<f64>; N] = [None, …]` in ngspice's order, a card that gives k values giving the first k: each given value holds its branch at the value in the operating point of a transient (§16), released at the first step.
13. **Notice.** The files that restate ngspice carry ngspice's notice (`std/spice/NOTICE`), and each module's description names the ngspice files it derives from.
14. **An expression is a closure param over the control ports.** A device that takes an expression takes a param of closure type, `F: Fn(..) -> f64`, and calls it in its `analog` block with its own ports (§8.4). The behavioural sources are `BehavioralVoltageSource<const V: usize, F: Fn([Electrical; V], BehavioralEnvironment) -> f64>(p, n, controls)` and `BehavioralCurrentSource`, written `BehavioralVoltageSource(y, gnd, [a, b]) { value: |[a, b], _| 2.0 * v(a, b) }`; `BehavioralEnvironment { time, temper, hertz }` carries what ngspice's expression reads besides the controls, as an argument, because a closure may not read `now()` or `temperature()` (`E0323`). `temper` is the run's temperature in degrees Celsius, not the instance's. A device that reads a current owns a sensing branch, a short between two ports, and is a module of its own, `SensingBehavioralVoltageSource` and `SensingBehavioralCurrentSource` with `sense_p` and `sense_n` (rule 7: a port is never optional), whose closure takes `[Electrical; I], [Electrical; I]` and reads `i(sp, sn)`.
15. **A waveform is a template param.** A thing with state and events is not a closure: the independent sources `VoltageSource` and `CurrentSource` take a template param `waveform: W` with `W: Waveform + Fn() -> f64`, defaulting to `no_waveform`, placed in the `analog` block. `Waveform` is a trait of `std::spice::source` with the constant `GIVEN: bool`, so the source knows whether to fall back to `dc`. The waveform is written `VoltageSource(a, gnd) { waveform: pulse { v1: 0.0, v2: 1.0, tr: 1n, tf: 1n } }`, and a source with no waveform is written `VoltageSource(a, gnd) { dc: Some(1.0) }`; `dc`, `acmag` and `acphase` are params as before.

> **Amendment.** (question 11, decided 2026-12-24 by delegation) §22.13 rule 14: the closure that may not read `now()` or `temperature()` is one given as a param value, judged at the param stage: `now()` is `E0321` there and `temperature()` `E0323`. A closure of an `analog` block reads what its call site admits (Appendix B.2.1, row 24).

### 22.14 Complex numbers

`std::complex`, file `complex.msl`, declares the complex number `Complex { re: f64, im: f64 }` and the functions of square complex matrices `[[Complex; N]; N]`; the prelude re-exports them, and its file is read only when a file names it or one of its items (`#[on_demand]`, §3.6.2). Everything in it is ordinary MSL, with no intrinsic and no privilege (§22 rule 3).

1. **The operators.** `Complex` implements the operator traits of §22.7 a complex number has: `+`, `-`, `*`, `/` between two `Complex` and the unary `-`. Equality is the structural `==` of a struct (P1.12). A product with a real is `z.scale(x)` or `z * Complex::new(x, 0.0)`; a `Complex` meets no `f64` operand.
2. **The methods.** `new(re, im)` and `from_polar(modulus, argument)` make one; `conj`, `abs` (the modulus), `arg` (the argument, in `[-pi, pi]`), `exp`, `ln` and `sqrt` are the principal values: `ln` is the logarithm of the modulus and the argument, `sqrt` has a real part at least 0 and an imaginary part of the sign of `im`, and neither part loses its digits to a cancellation. A quotient takes no square of a part (Smith's algorithm), so it is in range where the result is; a quotient by zero is the quotient of each part of the dividend by the real part of the zero divisor, as for `f64` (§1.4).
3. **The matrices.** `matrix_product(a, b)` is `a b`. `matrix_inverse(a)` is the inverse by Gauss-Jordan elimination with partial pivoting of the matrix equilibrated by powers of 2, so entries near either end of the range of `f64` invert where the inverse is in range; `None` where a pivot's modulus, of the equilibrated matrix, is under `1e-300`, and where an entry of the matrix or of the inverse is not finite. `matrix_square_root(a)` is the **principal** square root, from the Schur decomposition of `a`: each eigenvalue takes the root `sqrt` of rule 2 gives it, and one on the negative real axis, within the rounding of its computation, takes the root of its limit from above, `+j` times the root of its modulus, equal eigenvalues the same; `None` where `a` has no square root (a defective eigenvalue 0), where an entry of `a` or of the root is not finite, and where the decomposition does not settle. `matrix_exponential(a)` is the exponential by scaling and squaring over a Taylor series of 18 terms. They are evaluated where they are called, as every `fn` (§3): folded when their arguments are constant, run otherwise.

> The root on the negative real axis. The `Z Y` of a lossless line has every eigenvalue there, and the function exists for lines, so it gives a root rather than `None`; the limit from above makes scalar and matrix agree. An imaginary part of `-0.0` or of the size of the rounding is on the axis too, so the matrix root takes `+j` where the scalar `sqrt` of a `-0.0` gives `-j`.

4. **The pairs of the core.** The response of `convolve` (§14.14) and the roots of `laplace_zp`, `laplace_np`, `laplace_zd`, `zi_zp`, `zi_np` and `zi_zd` (§22.2.13, §22.2.14) stay `(f64, f64)`, the real and the imaginary part: they are a signature the elaborator and the transpiler read by position, and the corpora of the twins write them.

```rust,complete
/// The least modulus of a pivot of `matrix_inverse`, of the matrix it equilibrates: below it the matrix is singular.
const SINGULAR_PIVOT: f64 = 1.0e-300;

/// The rounding of an eigenvalue `matrix_square_root` computes, relative to the norm of the matrix.
const ROUNDING: f64 = 1.0e-15;

/// The size of a subdiagonal entry, relative to the diagonal entries beside it, under which it is 0.
const DEFLATION: f64 = 2.2e-16;

/// The most QR steps `matrix_square_root` takes for one eigenvalue.
const QR_STEPS: u32 = 60;

/// The norm under which `matrix_exponential` sums the scaled matrix as a Taylor series.
const SCALED_NORM: f64 = 0.5;

/// The terms of the Taylor series of `matrix_exponential` on a matrix of norm at most `SCALED_NORM`: the eighteenth is
/// under 1e-21 of the first.
const TAYLOR_TERMS: u32 = 18;

/// A complex number `re + j im`.
pub struct Complex {
    /// The real part.
    pub re: f64,
    /// The imaginary part.
    pub im: f64,
}

impl Complex {
    /// The number `re + j im`.
    pub fn new(re: f64, im: f64) -> Complex {
        Complex { re: re, im: im }
    }

    /// The number of modulus `modulus` and argument `argument`, radians.
    pub fn from_polar(modulus: f64, argument: f64) -> Complex {
        Complex { re: modulus * argument.cos(), im: modulus * argument.sin() }
    }

    /// The conjugate, `re - j im`.
    pub fn conj(self) -> Complex {
        Complex { re: self.re, im: -self.im }
    }

    /// The modulus.
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    /// The argument, radians, in `[-pi, pi]`, the `atan2` of the imaginary and the real part.
    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }

    /// The product with the real number `factor`.
    pub fn scale(self, factor: f64) -> Complex {
        Complex { re: self.re * factor, im: self.im * factor }
    }

    /// `e` to the power `self`.
    pub fn exp(self) -> Complex {
        Complex::from_polar(self.re.exp(), self.im)
    }

    /// The principal natural logarithm: the logarithm of the modulus, and the argument.
    pub fn ln(self) -> Complex {
        Complex { re: self.abs().ln(), im: self.arg() }
    }

    /// The principal square root: a real part at least 0, and an imaginary part of the sign of `self.im`. The part of
    /// the larger magnitude is the root of a sum that cancels nothing, and the other is `self.im` over twice it.
    pub fn sqrt(self) -> Complex {
        let modulus = self.abs();
        if modulus == 0.0 {
            Complex { re: 0.0, im: self.im }
        } else {
            let larger = (0.5 * modulus + 0.5 * self.re.abs()).sqrt();
            if self.re >= 0.0 {
                Complex { re: larger, im: 0.5 * self.im / larger }
            } else {
                Complex { re: 0.5 * self.im.abs() / larger, im: larger.copysign(self.im) }
            }
        }
    }
}

/// `a + b` on `Complex`: the sum of the parts.
impl Add for Complex {
    fn add(self, rhs: Complex) -> Complex {
        Complex { re: self.re + rhs.re, im: self.im + rhs.im }
    }
}

/// `a - b` on `Complex`: the difference of the parts.
impl Sub for Complex {
    fn sub(self, rhs: Complex) -> Complex {
        Complex { re: self.re - rhs.re, im: self.im - rhs.im }
    }
}

/// `a * b` on `Complex`: `(ac - bd) + j(ad + bc)`.
impl Mul for Complex {
    fn mul(self, rhs: Complex) -> Complex {
        Complex {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }
}

/// `a / b` on `Complex`, by Smith's algorithm: both sides divided by the part of `b` of the larger magnitude, so that no
/// square of a part is taken; a zero `b` gives the quotients of the parts of `a` by its real part.
impl Div for Complex {
    fn div(self, rhs: Complex) -> Complex {
        if rhs.re == 0.0 && rhs.im == 0.0 {
            Complex { re: self.re / rhs.re, im: self.im / rhs.re }
        } else if rhs.re.abs() >= rhs.im.abs() {
            let ratio = rhs.im / rhs.re;
            let denominator = rhs.re + rhs.im * ratio;
            Complex {
                re: (self.re + self.im * ratio) / denominator,
                im: (self.im - self.re * ratio) / denominator,
            }
        } else {
            let ratio = rhs.re / rhs.im;
            let denominator = rhs.re * ratio + rhs.im;
            Complex {
                re: (self.re * ratio + self.im) / denominator,
                im: (self.im * ratio - self.re) / denominator,
            }
        }
    }
}

/// `-a` on `Complex`: both parts negated.
impl Neg for Complex {
    fn neg(self) -> Complex {
        Complex { re: -self.re, im: -self.im }
    }
}

/// The identity of the size of `matrix`.
fn identity_of<const N: usize>(matrix: [[Complex; N]; N]) -> [[Complex; N]; N] {
    let identity = [[Complex::new(0.0, 0.0); N]; N];
    for i in 0..N {
        identity[i][i] = Complex::new(1.0, 0.0);
    }
    identity
}

/// `left + factor right`, entry by entry.
fn combination<const N: usize>(left: [[Complex; N]; N], right: [[Complex; N]; N], factor: Complex) -> [[Complex; N]; N] {
    let result = left;
    for i in 0..N {
        for j in 0..N {
            result[i][j] = left[i][j] + right[i][j] * factor;
        }
    }
    result
}

/// Every entry multiplied by `factor`.
fn scaled<const N: usize>(matrix: [[Complex; N]; N], factor: Complex) -> [[Complex; N]; N] {
    let result = matrix;
    for i in 0..N {
        for j in 0..N {
            result[i][j] = matrix[i][j] * factor;
        }
    }
    result
}

/// The largest sum of the moduli of a row.
fn row_norm<const N: usize>(matrix: [[Complex; N]; N]) -> f64 {
    let largest = 0.0;
    for i in 0..N {
        let sum = 0.0;
        for j in 0..N {
            sum = sum + matrix[i][j].abs();
        }
        largest = largest.max(sum);
    }
    largest
}

/// The exponent of 2 of the positive finite number `magnitude`, rounded down; 0 for any other number.
fn binary_exponent(magnitude: f64) -> i32 {
    if magnitude > 0.0 && magnitude.is_finite() {
        magnitude.log2().floor() as i32
    } else {
        0
    }
}

/// `value` times 2 to the power `exponent`, in steps that leave the range of `f64` only where the result does.
fn shifted(value: f64, exponent: i32) -> f64 {
    let result = value;
    let left = exponent;
    while left > 500 {
        result = result * 2.0.powi(500);
        left -= 500;
    }
    while left < -500 {
        result = result * 2.0.powi(-500);
        left += 500;
    }
    result * 2.0.powi(left)
}

/// The larger magnitude of the two parts of `value`.
fn largest_part(value: Complex) -> f64 {
    value.re.abs().max(value.im.abs())
}

/// Whether both parts of `value` are finite numbers.
fn finite(value: Complex) -> bool {
    value.re.is_finite() && value.im.is_finite()
}

/// A plane rotation `[[cosine, sine], [-conj(sine), cosine]]` of two rows.
struct Rotation {
    /// The cosine, real.
    pub cosine: f64,
    /// The sine.
    pub sine: Complex,
}

/// The rotation that takes the pair `(upper, lower)` to a pair whose second entry is 0.
fn rotation_zeroing(upper: Complex, lower: Complex) -> Rotation {
    if lower.re == 0.0 && lower.im == 0.0 {
        Rotation { cosine: 1.0, sine: Complex::new(0.0, 0.0) }
    } else if upper.re == 0.0 && upper.im == 0.0 {
        Rotation { cosine: 0.0, sine: lower.conj().scale(1.0 / lower.abs()) }
    } else {
        let magnitude = upper.abs();
        let length = magnitude.hypot(lower.abs());
        Rotation {
            cosine: magnitude / length,
            sine: upper.scale(1.0 / magnitude) * lower.conj().scale(1.0 / length),
        }
    }
}

/// `rotation` applied to the rows `first` and `first + 1` of `matrix`.
fn rotated_rows<const N: usize>(matrix: [[Complex; N]; N], rotation: Rotation, first: usize) -> [[Complex; N]; N] {
    let result = matrix;
    for j in 0..N {
        let upper = matrix[first][j];
        let lower = matrix[first + 1][j];
        result[first][j] = upper.scale(rotation.cosine) + rotation.sine * lower;
        result[first + 1][j] = lower.scale(rotation.cosine) - rotation.sine.conj() * upper;
    }
    result
}

/// The conjugate transpose of `rotation` applied to the columns `first` and `first + 1` of `matrix`.
fn rotated_columns<const N: usize>(matrix: [[Complex; N]; N], rotation: Rotation, first: usize) -> [[Complex; N]; N] {
    let result = matrix;
    for i in 0..N {
        let left = matrix[i][first];
        let right = matrix[i][first + 1];
        result[i][first] = left.scale(rotation.cosine) + right * rotation.sine.conj();
        result[i][first + 1] = right.scale(rotation.cosine) - left * rotation.sine;
    }
    result
}

/// A Schur decomposition `basis triangle basis^H` of a matrix, `basis` unitary and `triangle` upper triangular.
struct Schur<const N: usize> {
    /// The triangle, its diagonal the eigenvalues.
    pub triangle: [[Complex; N]; N],
    /// The unitary basis.
    pub basis: [[Complex; N]; N],
    /// Whether a rotation was taken: a matrix that is triangular as given has its eigenvalues exactly.
    pub rotated: bool,
}

/// The eigenvalue of `[[a, b], [c, d]]` nearer to `d`, the shift of a QR step.
fn nearer_eigenvalue(a: Complex, b: Complex, c: Complex, d: Complex) -> Complex {
    let half = (a - d).scale(0.5);
    let product = b * c;
    let root = (half * half + product).sqrt();
    let plus = half + root;
    let minus = half - root;
    let denominator = if plus.abs() >= minus.abs() {
        plus
    } else {
        minus
    };
    if denominator.re == 0.0 && denominator.im == 0.0 {
        d
    } else {
        d - product / denominator
    }
}

/// The Schur decomposition of `matrix`: the matrix brought to Hessenberg form by rotations, then by shifted QR steps to
/// a triangle. `None` where an eigenvalue does not settle in `QR_STEPS` steps.
fn schur_of<const N: usize>(matrix: [[Complex; N]; N]) -> Option<Schur<N>> {
    let t = matrix;
    let basis = identity_of(matrix);
    let rotated = false;
    for column in 0..N {
        let row: usize = N - 1;
        while row > column + 1 {
            if t[row][column].abs() > 0.0 {
                let rotation = rotation_zeroing(t[row - 1][column], t[row][column]);
                t = rotated_columns(rotated_rows(t, rotation, row - 1), rotation, row - 1);
                basis = rotated_columns(basis, rotation, row - 1);
                t[row][column] = Complex::new(0.0, 0.0);
                rotated = true;
            }
            row -= 1;
        }
    }
    let norm = row_norm(matrix);
    let last: usize = N - 1;
    let steps: u32 = 0;
    while last > 0 {
        let first: usize = last;
        let searching = true;
        while searching {
            let beside = t[first][first].abs() + t[first - 1][first - 1].abs();
            let reference = if beside > 0.0 {
                beside
            } else {
                norm
            };
            if t[first][first - 1].abs() <= DEFLATION * reference {
                t[first][first - 1] = Complex::new(0.0, 0.0);
                searching = false;
            } else {
                first -= 1;
                searching = first > 0;
            }
        }
        if first == last {
            last -= 1;
            steps = 0;
        } else {
            steps += 1;
            if steps > QR_STEPS {
                return None;
            }
            let shift = if steps % 10 == 0 {
                t[last][last] + Complex::new(t[last][last - 1].abs(), 0.0)
            } else {
                nearer_eigenvalue(t[last - 1][last - 1], t[last - 1][last], t[last][last - 1], t[last][last])
            };
            for k in first..last + 1 {
                t[k][k] = t[k][k] - shift;
            }
            let taken = [rotation_zeroing(Complex::new(1.0, 0.0), Complex::new(0.0, 0.0)); N];
            for k in first..last {
                taken[k] = rotation_zeroing(t[k][k], t[k + 1][k]);
                t = rotated_rows(t, taken[k], k);
            }
            for k in first..last {
                t = rotated_columns(t, taken[k], k);
                basis = rotated_columns(basis, taken[k], k);
            }
            for k in first..last + 1 {
                t[k][k] = t[k][k] + shift;
            }
            rotated = true;
        }
    }
    Some(Schur { triangle: t, basis: basis, rotated: rotated })
}

/// The rounding of the eigenvalue at `i` of the triangle, of a matrix whose computation rounds by `tolerance`: more where
/// it is coupled to another within what the coupling gives them, the two of a defective one, whose rounding is the square
/// root of the matrix's.
fn eigenvalue_rounding<const N: usize>(triangle: [[Complex; N]; N], i: usize, tolerance: f64) -> f64 {
    let rounding = tolerance;
    for j in 0..N {
        if j != i {
            let coupling = if i < j {
                triangle[i][j].abs()
            } else {
                triangle[j][i].abs()
            };
            let spread = (tolerance * coupling).sqrt();
            if (triangle[i][i] - triangle[j][j]).abs() <= 4.0 * spread {
                rounding = rounding.max(spread);
            }
        }
    }
    rounding
}

/// The square root of the eigenvalue `eigenvalue`, known to `rounding`: 0 for one that is 0 within it, else the root
/// `Complex.sqrt` gives, and for one on the negative real axis the one of its limit from above, so that eigenvalues that
/// differ by their rounding take one root.
fn eigenvalue_root(eigenvalue: Complex, rounding: f64) -> Complex {
    if eigenvalue.abs() <= rounding {
        Complex::new(0.0, 0.0)
    } else {
        let root = eigenvalue.sqrt();
        if eigenvalue.re < 0.0 && eigenvalue.im.abs() <= rounding && root.im < 0.0 {
            -root
        } else {
            root
        }
    }
}

/// The square root of the triangle of `schur`, of a matrix of norm `norm`, column by column (Björck and Hammarling), the
/// root of each eigenvalue from `eigenvalue_root`. Where two roots sum to 0, both of an eigenvalue 0, the entry between
/// them is 0 when nothing couples them, and there is no square root when something does: a defective eigenvalue 0.
fn triangle_square_root<const N: usize>(schur: Schur<N>, norm: f64) -> Option<[[Complex; N]; N]> {
    let tolerance = if schur.rotated {
        ROUNDING * norm
    } else {
        0.0
    };
    let root = [[Complex::new(0.0, 0.0); N]; N];
    for j in 0..N {
        root[j][j] = eigenvalue_root(schur.triangle[j][j], eigenvalue_rounding(schur.triangle, j, tolerance));
        let below: usize = j;
        while below > 0 {
            let i: usize = below - 1;
            let sum = Complex::new(0.0, 0.0);
            for k in i + 1..j {
                sum = sum + root[i][k] * root[k][j];
            }
            let rest = schur.triangle[i][j] - sum;
            let denominator = root[i][i] + root[j][j];
            if denominator.re != 0.0 || denominator.im != 0.0 {
                root[i][j] = rest / denominator;
            } else if rest.abs() > tolerance {
                return None;
            }
            below -= 1;
        }
    }
    Some(root)
}

/// The conjugate transpose of `matrix`.
fn adjoint<const N: usize>(matrix: [[Complex; N]; N]) -> [[Complex; N]; N] {
    let result = matrix;
    for i in 0..N {
        for j in 0..N {
            result[i][j] = matrix[j][i].conj();
        }
    }
    result
}

/// The product `left right` of two complex matrices.
pub fn matrix_product<const N: usize>(left: [[Complex; N]; N], right: [[Complex; N]; N]) -> [[Complex; N]; N] {
    let product = left;
    for i in 0..N {
        for j in 0..N {
            let sum = Complex::new(0.0, 0.0);
            for k in 0..N {
                sum = sum + left[i][k] * right[k][j];
            }
            product[i][j] = sum;
        }
    }
    product
}

/// The inverse, by Gauss-Jordan elimination with partial pivoting of the matrix equilibrated by powers of 2 (each row,
/// then each column, scaled to a largest part in `[1, 2)`), so that no step leaves the range of `f64` while the entries
/// and those of the inverse are in it. `None` where a pivot's modulus is under `SINGULAR_PIVOT`, a singular matrix, and
/// where an entry of the matrix or of the inverse is no finite number.
pub fn matrix_inverse<const N: usize>(matrix: [[Complex; N]; N]) -> Option<[[Complex; N]; N]> {
    let rows = [0i32; N];
    let columns = [0i32; N];
    for i in 0..N {
        let largest = 0.0;
        for j in 0..N {
            if !finite(matrix[i][j]) {
                return None;
            }
            largest = largest.max(largest_part(matrix[i][j]));
        }
        rows[i] = binary_exponent(largest);
    }
    for j in 0..N {
        let found = false;
        for i in 0..N {
            if largest_part(matrix[i][j]) > 0.0 {
                let exponent = binary_exponent(largest_part(matrix[i][j])) - rows[i];
                if !found || exponent > columns[j] {
                    columns[j] = exponent;
                    found = true;
                }
            }
        }
    }
    let a = matrix;
    for i in 0..N {
        for j in 0..N {
            let exponent = 0i32 - rows[i] - columns[j];
            a[i][j] = Complex::new(shifted(matrix[i][j].re, exponent), shifted(matrix[i][j].im, exponent));
        }
    }
    let b = identity_of(matrix);
    for i in 0..N {
        let pivot_row = i;
        let largest = a[i][i].abs();
        for j in i + 1..N {
            if a[j][i].abs() > largest {
                pivot_row = j;
                largest = a[j][i].abs();
            }
        }
        if largest < SINGULAR_PIVOT {
            return None;
        }
        if pivot_row != i {
            for k in 0..N {
                let held = a[i][k];
                a[i][k] = a[pivot_row][k];
                a[pivot_row][k] = held;
                let held_inverse = b[i][k];
                b[i][k] = b[pivot_row][k];
                b[pivot_row][k] = held_inverse;
            }
        }
        let factor = Complex::new(1.0, 0.0) / a[i][i];
        for k in 0..N {
            a[i][k] = a[i][k] * factor;
            b[i][k] = b[i][k] * factor;
        }
        for j in 0..N {
            if j != i {
                let scale = a[j][i];
                for k in 0..N {
                    a[j][k] = a[j][k] - scale * a[i][k];
                    b[j][k] = b[j][k] - scale * b[i][k];
                }
            }
        }
    }
    let inverse = b;
    for i in 0..N {
        for j in 0..N {
            let exponent = 0i32 - columns[i] - rows[j];
            inverse[i][j] = Complex::new(shifted(b[i][j].re, exponent), shifted(b[i][j].im, exponent));
            if !finite(inverse[i][j]) {
                return None;
            }
        }
    }
    Some(inverse)
}

/// The principal square root of `matrix`, from its Schur decomposition: the root of the triangle, turned back to the
/// basis. Each eigenvalue takes the root `Complex.sqrt` gives it, one on the negative real axis the root of its limit from
/// above, `j` times the root of its modulus: a lossless line's `Z Y` has every eigenvalue there. `None` for a matrix with
/// no square root (a defective eigenvalue 0), for one whose root is not of finite numbers, and where the decomposition
/// does not settle. The matrix is first scaled by a power of 4, whose root scales the result back.
pub fn matrix_square_root<const N: usize>(matrix: [[Complex; N]; N]) -> Option<[[Complex; N]; N]> {
    let largest = 0.0;
    for i in 0..N {
        for j in 0..N {
            if !finite(matrix[i][j]) {
                return None;
            }
            largest = largest.max(largest_part(matrix[i][j]));
        }
    }
    let half: i32 = binary_exponent(largest) / 2;
    let balanced = matrix;
    for i in 0..N {
        for j in 0..N {
            let entry = matrix[i][j];
            balanced[i][j] = Complex::new(shifted(entry.re, -2 * half), shifted(entry.im, -2 * half));
        }
    }
    let schur = match schur_of(balanced) {
        Some(found) => found,
        None => return None,
    };
    let triangle = match triangle_square_root(schur, row_norm(balanced)) {
        Some(found) => found,
        None => return None,
    };
    let turned = matrix_product(matrix_product(schur.basis, triangle), adjoint(schur.basis));
    let root = turned;
    for i in 0..N {
        for j in 0..N {
            root[i][j] = Complex::new(shifted(turned[i][j].re, half), shifted(turned[i][j].im, half));
            if !finite(root[i][j]) {
                return None;
            }
        }
    }
    Some(root)
}

/// The exponential of `matrix`, by scaling and squaring: halved until its norm is at most `SCALED_NORM`, summed as a
/// Taylor series of `TAYLOR_TERMS` terms, and squared back.
pub fn matrix_exponential<const N: usize>(matrix: [[Complex; N]; N]) -> [[Complex; N]; N] {
    let squarings: u32 = 0;
    let norm = row_norm(matrix);
    let scale = 1.0;
    while norm > SCALED_NORM {
        norm = norm * 0.5;
        scale = scale * 0.5;
        squarings += 1;
    }
    let reduced = scaled(matrix, Complex::new(scale, 0.0));
    let result = identity_of(matrix);
    let term = identity_of(matrix);
    for k in 1..TAYLOR_TERMS {
        term = scaled(matrix_product(term, reduced), Complex::new(1.0 / (k as f64), 0.0));
        result = combination(result, term, Complex::new(1.0, 0.0));
    }
    while squarings > 0 {
        result = matrix_product(result, result);
        squarings -= 1;
    }
    result
}
```

### 22.15 The microcontroller

`std::mcu` is the namespace of a microcontroller whose firmware runs outside the language: a library of one device type (an `extern "cosim"` module, §8.5.9, whose `static` values are those of §8.5.18) speaks to the design through one bundle, `McuIo`, and a chip turns that bundle into pins. It is outside the prelude: no item of it is visible without its path (`use std::mcu::{Mcu, McuIo};`), and its files are read only when a design names `std::mcu` (§22 rule 6). Every item is an ordinary item of the language. The items of each file but `esp32.msl` are also at `std::mcu` by name; those of a package of a real part stay under its path (`std::mcu::esp32`).

```rust
pub mod io;

pub mod pad;

pub mod adc;

pub mod dac;

pub mod supervisor;

pub mod chip;

pub mod logic;

pub mod esp32;

pub use crate::mcu::io::*;

pub use crate::mcu::pad::*;

pub use crate::mcu::adc::*;

pub use crate::mcu::dac::*;

pub use crate::mcu::supervisor::*;

pub use crate::mcu::chip::*;

pub use crate::mcu::logic::*;
```

#### 22.15.1 The bundle

1. `McuIo` is the port of a firmware module. Its directions are those of the firmware: it writes an `out` field and reads an `in` one. Each field has one driver and is discrete.
2. The shape is fixed: 64 pads, 16 ADC channels and 4 DAC channels, whatever the chip has. An element past what the chip has keeps its initial value.
3. A chip writes what it is on `pads`, `adc_channels`, `dac_channels`, `adc_bits` and `dac_bits`. The firmware is refused at the start of the run when these differ from its own description.
4. A field nothing has written yet has the initial value of the bundle: every pad released, no pull, its digital input enabled, and no DAC channel taken.
5. What the firmware does beyond this bundle (the duty of a PWM, the schedule of a bus, the time its calls take) is its library's, not the language's.

```rust,complete
/// The link between the core and the cells: one fixed shape, bytes and counters on discrete carriers.
pub struct McuIo {
    /// What the core drives on each pad: 0 low, 1 high, 2 released.
    out drive: [Bit<u8>; 64] = [2; 64],
    /// The pull of each pad: 0 none, 1 up, 2 down.
    out pull: [Bit<u8>; 64] = [0; 64],
    /// 1 while the pad's digital input is enabled.
    out sense: [Bit<u8>; 64] = [1; 64],
    /// 1 while the core wants every crossing of the pad counted in `edge`.
    out watch: [Bit<u8>; 64] = [0; 64],
    /// The thresholded pad: 0 low, 1 high, 2 never crossed.
    in level: [Bit<u8>; 64] = [2; 64],
    /// A count of the crossings seen while `watch` is 1.
    in edge: [Bit<u32>; 64] = [0; 64],
    /// 1 while a channel's sampling switch is closed.
    out adc_sample: [Bit<u8>; 16] = [0; 16],
    /// A conversion's number; a change converts the held voltage.
    out adc_convert: [Bit<u32>; 16] = [0; 16],
    /// The number of the conversion `adc_code` belongs to.
    in adc_done: [Bit<u32>; 16] = [0; 16],
    /// The code of the last conversion.
    in adc_code: [Bit<u32>; 16] = [0; 16],
    /// The code each DAC channel holds, with 2^31 added while the firmware has the channel; without it the output is off its
    /// pad.
    out dac_code: [Bit<u32>; 4] = [0; 4],
    /// What the electrical side is, for the core to compare with the firmware's description.
    in pads: Bit<u8>,
    in adc_channels: Bit<u8>,
    in dac_channels: Bit<u8>,
    in adc_bits: Bit<u8>,
    in dac_bits: Bit<u8>,
    /// 1 while the supply is under the brown-out level.
    in brown_out: Bit<u8> = 0,
}

/// The arithmetic the cells share.
pub struct McuCode {}

impl McuCode {
    /// The code of a held voltage over a reference.
    pub fn quantize(volts: f64, vref: f64, bits: u8) -> u32 {
        let full = McuCode::full_scale(bits);
        ((volts / vref).clamp(0.0, 1.0) * (full as f64)).round() as u32
    }

    /// The voltage a DAC code asks for.
    pub fn volts(code: u32, vref: f64, bits: u8) -> f64 {
        (code as f64) / (McuCode::full_scale(bits) as f64) * vref
    }

    /// Whether the word of a DAC channel says that the firmware has it: bit 31.
    pub fn is_taken(word: u32) -> bool {
        word >= 0x8000_0000
    }

    /// The code in the word of a DAC channel: its bits under bit 31.
    pub fn level(word: u32) -> u32 {
        word % 0x8000_0000
    }

    /// The largest code of a width.
    pub fn full_scale(bits: u8) -> u32 {
        (1u32 << (bits as u32)) - 1
    }
}
```

#### 22.15.2 A pad

1. While `drive` is 0 or 1 the pad is `vss` or the supply behind `ron`, moved in `tr`. While it is 2 the driver draws no current. A driver that takes over a pad starts from the pad's own level, so a pad that is already there does not move.
2. While `pull` is 1 the pad has `rpull` to the supply, while it is 2 `rpull` to `vss`, whether it drives or not. It always has `rleak` to `vss`, so an unconnected pin is no floating node.
3. `level` becomes 1 when the pad passes `vih` of the supply and 0 when it passes `vil` of it; between the two it keeps what it was. It is 2 until the pad first crosses one, and while `sense` is 0.
4. `edge` counts the crossings seen while `watch` is 1. The return of `sense` to 1 sets the level from the pad and counts nothing.
5. A current of the driver over `imax` that lasts `timax` is a failed `require` and a record `overcurrent`. A shorter one is not reported.
6. `McuPinLeak` is a package pin with no pad behind it.

```rust,complete
/// One pad: driver, pulls, leak, thresholds from the supply, a watched edge count, a current limit check.
pub module McuPadCell(
    in drive: Bit<u8>,
    in pull: Bit<u8>,
    in sense: Bit<u8>,
    in watch: Bit<u8>,
    out level: Bit<u8> = 2,
    out edge: Bit<u32> = 0,
    pad: Electrical,
    vdd: Electrical,
    vss: Electrical,
) {
    ron: f64 = 25.0 where ron > 0.0;
    rpull: f64 = 45k where rpull > 0.0;
    rleak: f64 = 1e12 where rleak > 0.0;
    vil: f64 = 0.3 where vil > 0.0 && vil < 1.0;
    vih: f64 = 0.7 where vih > vil && vih < 1.0;
    tr: f64 = 10n where tr > 0.0;
    imax: f64 = 20m where imax > 0.0;
    /// How long the current must stay over `imax` before it is reported, in seconds.
    timax: f64 = 1u where timax > 0.0;
    /// The driver's target as a fraction of the supply, with its slew. While the pad is released it is the pad's own level, so
    /// that a pad a pull-up holds high does not dip when the driver takes it over at the same level.
    let ramp = transition(
        if drive == 1 || (drive == 2 && level == 1) {
            1.0
        } else {
            0.0
        },
        0.0,
        tr,
        tr,
    );
    let supply = v(vdd, vss);
    /// The driver's current; none while the pad is released, whatever its net does.
    let driven = if drive == 2 {
        0.0
    } else {
        (v(pad, vss) - ramp * supply) / ron
    };
    /// What the pad is over each threshold and over its current limit: an event reads a carrier (§13 rule 12).
    signal rising: Tracked;
    signal falling: Tracked;
    signal excess: Tracked;
    /// 1 while the digital input was turned off, the analog mode, and has not been turned on again.
    signal analog_mode: Bit = false;
    /// The number of the last time the current passed `imax`.
    signal episode: Bit<u32> = 0;
    /// `episode`, `timax` after the current passed `imax`.
    signal due: Bit<u32> = 0;
}

analog for McuPadCell {
    potential(rising) +> v(pad, vss) - vih * supply;
    potential(falling) +> vil * supply - v(pad, vss);
    potential(excess) +> driven.abs() - imax;
    i(pad, vss) +> v(pad, vss) / rleak;
    i(pad, vss) +> driven;
    if pull == 1 {
        i(pad, vdd) +> v(pad, vdd) / rpull;
    }
    if pull == 2 {
        i(pad, vss) +> v(pad, vss) / rpull;
    }
}

digital for McuPadCell {
    on above(rising) {
        if sense == 1 && level != 1 {
            level <- 1;
            if watch == 1 {
                edge <- edge + 1;
            }
        }
    }
    on above(falling) {
        if sense == 1 && level != 0 {
            level <- 0;
            if watch == 1 {
                edge <- edge + 1;
            }
        }
    }
    // Analog mode reads unknown (PAD-05); on return the level is the pad's, with no edge counted.
    on sense.changed() {
        if sense == 0 {
            level <- 2;
            analog_mode <- true;
        } else if analog_mode {
            analog_mode <- false;
            if v(pad, vss) > vih * v(vdd, vss) {
                level <- 1;
            } else if v(pad, vss) < vil * v(vdd, vss) {
                level <- 0;
            }
        }
    }
    // An excess is reported once it has lasted `timax`: a new one starts a new count, and one that ended is not over
    // the limit when its time comes.
    on above(excess) {
        episode <- episode + 1;
        due <- episode + 1 after timax;
    }
    on due.changed() && due != 0 && due == episode {
        if driven.abs() > imax {
            require("overcurrent", false);
            emit("overcurrent", amperes: driven, limit: imax);
        }
    }
}

/// A package pin with no pad behind it (an enable, a strap): its leakage alone, so that it is not a floating node.
pub module McuPinLeak(pin: Electrical, vss: Electrical) {
    rleak: f64 = 1e12 where rleak > 0.0;
}

analog for McuPinLeak {
    i(pin, vss) +> v(pin, vss) / rleak;
}
```

#### 22.15.3 An ADC input

1. While `sample` is 1 the capacitor `csample` is on the pad behind `rsample`; while it is 0 it holds its charge behind `roff`. At the operating point it is empty.
2. A change of `convert` to a number that is not 0 converts the voltage held: the code is on `code` and the number on `done` in the next microstep.
3. The code is the held voltage times `gain`, plus a draw of the normal distribution of mean `offset` and deviation `noise`, over the reference, clamped to 0 to 1, times `2^bits - 1`, bent by `inl` and rounded. The draws come from `seed`, so a run repeats them.
4. A conversion with a reference of 0 V or less ends the run with a record `adc_reference`.
5. A channel nothing is wired to reads `vss`, through `roff`.

```rust
use crate::mcu::io::McuCode;

/// The transfer curve of an ADC with an integral nonlinearity.
struct McuTransfer {}

impl McuTransfer {
    /// The code of a voltage over a reference: the ideal count of the clamped ratio, bent by the nonlinearity (in codes,
    /// given at a quarter, a half and three quarters of the scale, zero at both ends, straight between), kept in the
    /// range and rounded.
    pub fn code(volts: f64, vref: f64, bits: u8, inl: [f64; 3]) -> u32 {
        let full = McuCode::full_scale(bits) as f64;
        let ratio = (volts / vref).clamp(0.0, 1.0);
        let quarters = ratio * 4.0;
        let bend = if quarters < 1.0 {
            quarters * inl[0]
        } else if quarters < 2.0 {
            inl[0] + (quarters - 1.0) * (inl[1] - inl[0])
        } else if quarters < 3.0 {
            inl[1] + (quarters - 2.0) * (inl[2] - inl[1])
        } else {
            (4.0 - quarters) * inl[2]
        };
        (ratio * full + bend).clamp(0.0, full).round() as u32
    }
}

/// One ADC channel: a sampling capacitor behind a switch on the pad's node, then a quantiser. The input leaks to `vss`
/// through `roff`, as a real one does, so a channel nothing is wired to has a voltage; a source of `r` ohms reads `r / roff`
/// of its voltage low: behind 50 kOhm one part in 20 million, or 0.0002 of a 12-bit code at full scale.
pub module McuAdcInput(
    in sample: Bit<u8>,
    in convert: Bit<u32>,
    out done: Bit<u32> = 0,
    out code: Bit<u32> = 0,
    pad: Electrical,
    reference: Electrical,
    vss: Electrical,
) {
    bits: u8 = 12 where bits >= 1 && bits <= 16;
    csample: f64 = 10p where csample > 0.0;
    rsample: f64 = 500.0 where rsample > 0.0;
    roff: f64 = 1e12 where roff > 0.0;
    offset: f64 = 0.0;
    gain: f64 = 1.0 where gain > 0.0;
    /// The integral nonlinearity at a quarter, a half and three quarters of the scale, in codes.
    inl: [f64; 3] = [0.0, 0.0, 0.0];
    noise: f64 = 0.0 where noise >= 0.0;
    seed: u64 = 1;
    signal held: Electrical;
    /// The charge of the sampling capacitor.
    signal q: Charge;
    signal generator: Bit<u64> = seed;
}

analog for McuAdcInput {
    i(pad, vss) +> v(pad, vss) / roff;
    charge(q) +> csample * v(held, vss);
    i(held, vss) +> ddt(q);
    if is_static() {
        // The capacitor starts empty: at the operating point an open switch would charge it to the pad through `roff`.
        i(held, vss) +> v(held, vss) / rsample;
    } else if sample == 1 {
        i(pad, held) +> v(pad, held) / rsample;
    } else {
        i(pad, held) +> v(pad, held) / roff;
    }
}

digital for McuAdcInput {
    on convert.changed() {
        if convert != 0 {
            if v(reference, vss) <= 0.0 {
                // A message holds no number (§22.6): the volts are the field of the record, its instance the converter.
                emit("adc_reference", volts: v(reference, vss));
                fatal(
                    "the reference of an ADC is at 0 V or less: see the record `adc_reference` of this converter",
                );
            } else {
                let (error, next) = normal(generator, offset, noise);
                generator <- next;
                code <- McuTransfer::code(gain * v(held, vss) + error, v(reference, vss), bits, inl);
                done <- convert;
            }
        }
    }
}
```

#### 22.15.4 A DAC output

1. Bit 31 of the word says that the firmware has the channel; the bits under it are the code. With the channel, the pad is `code / (2^bits - 1)` of the reference behind `rdac`, moved in `tr`. Without it, the output is off the pad, `roff` to `vss`.

```rust
use crate::mcu::io::McuCode;

/// One DAC channel: a level behind an output resistance while the firmware has the channel, and off its pad, `roff` to
/// `vss`, while it has not.
pub module McuDacOutput(in code: Bit<u32>, pad: Electrical, reference: Electrical, vss: Electrical) {
    bits: u8 = 8 where bits >= 1 && bits <= 16;
    rdac: f64 = 1k where rdac > 0.0;
    roff: f64 = 1e12 where roff > 0.0;
    tr: f64 = 10n where tr > 0.0;
    let taken = McuCode::is_taken(code);
    let fraction = transition(
        (McuCode::level(code) as f64) / (McuCode::full_scale(bits) as f64),
        0.0,
        tr,
        tr,
    );
}

analog for McuDacOutput {
    if taken {
        i(pad, vss) +> (v(pad, vss) - fraction * v(reference, vss)) / rdac;
    } else {
        i(pad, vss) +> v(pad, vss) / roff;
    }
}
```

#### 22.15.5 The supply supervisor

1. `brown_out` becomes 1 when the supply falls under `level`, and 0 when it rises over `level + hysteresis`. While it is 1 the firmware is stopped and every pad released; when it returns to 0 the firmware starts again from its entry.

```rust,complete
/// The supply supervisor: the brown-out flag the core holds the firmware in reset on.
pub module McuSupervisor(out brown_out: Bit<u8> = 0, vdd: Electrical, vss: Electrical) {
    level: f64 = 2.4;
    hysteresis: f64 = 0.1 where hysteresis >= 0.0;
    signal under: Tracked;
    signal over: Tracked;
}

analog for McuSupervisor {
    potential(under) +> level - v(vdd, vss);
    potential(over) +> v(vdd, vss) - level - hysteresis;
}

digital for McuSupervisor {
    on above(under) {
        brown_out <- 1;
    }
    on above(over) {
        brown_out <- 0;
    }
}
```

#### 22.15.6 The generic chip

1. `Mcu` has as many pads and channels as its ports have elements. A channel sits on the node its package gives it; `reference` is the full scale of both converters.
2. The instance of the firmware is `core`, so its records are at `<path>.core`; the pads are `cells`, the converters `inputs` and `outputs`, by index.
3. `GenericPackage` is the chip of the description `GENERIC` with its 64 pins by name: ADC input `k` on pin `k`, DAC output `k` on pin `16 + k`, and the supply as the reference.

```rust
use crate::mcu::adc::McuAdcInput;

use crate::mcu::dac::McuDacOutput;

use crate::mcu::io::McuIo;

use crate::mcu::pad::McuPadCell;

use crate::mcu::supervisor::McuSupervisor;

/// The generic chip: `N` pads, every one electrical; `adc` and `dac` are the nodes the channels sit on (a package ties them
/// to pads; an index of a node array must fold at elaboration, so it is not a param). `reference` is the full scale of both
/// converters: the supply, a pin, or a source the package places. The firmware `firmware` is a module over `McuIo`,
/// usually an `extern "cosim"` one; its instance is `core`, so its records are at `<path>.core`.
pub module Mcu<F: Fn(McuIo), const N: usize, const A: usize, const D: usize>(
    pad: [Electrical; N],
    adc: [Electrical; A],
    dac: [Electrical; D],
    reference: Electrical,
    vdd: Electrical,
    vss: Electrical,
) {
    /// The firmware.
    firmware: F;
    /// The bits of the ADC, 1 to 16.
    adc_bits: u8 = 12 where adc_bits >= 1 && adc_bits <= 16;
    /// The bits of the DAC, 1 to 16.
    dac_bits: u8 = 8 where dac_bits >= 1 && dac_bits <= 16;
    /// The sampling capacitor of an ADC channel, in farads.
    csample: f64 = 10p where csample > 0.0;
    /// The resistance of the switch before it, in ohms.
    rsample: f64 = 500.0 where rsample > 0.0;
    /// The offset of the ADC, in volts.
    offset: f64 = 0.0;
    /// The gain of the ADC.
    gain: f64 = 1.0 where gain > 0.0;
    /// The integral nonlinearity of the ADC at a quarter, a half and three quarters of the scale, in codes.
    inl: [f64; 3] = [0.0, 0.0, 0.0];
    /// The noise of a conversion, in volts, one standard deviation.
    noise: f64 = 0.0 where noise >= 0.0;
    /// The seed of the noise; channel `k` draws from `seed + k`.
    seed: u64 = 1;
    /// The output resistance of a DAC channel, in ohms.
    rdac: f64 = 1k where rdac > 0.0;
    /// The resistance of a pad driving high or low, in ohms.
    ron: f64 = 25.0 where ron > 0.0;
    /// The resistance of a pull, in ohms.
    rpull: f64 = 45k where rpull > 0.0;
    /// The leakage of a pad to `vss`, in ohms.
    rleak: f64 = 1e12 where rleak > 0.0;
    /// The threshold of a falling pad, as a fraction of the supply.
    vil: f64 = 0.3 where vil > 0.0 && vil < 1.0;
    /// The threshold of a rising pad, as a fraction of the supply.
    vih: f64 = 0.7 where vih > vil && vih < 1.0;
    /// The rise and fall time of a pad and of a DAC channel, in seconds.
    tr: f64 = 10n where tr > 0.0;
    /// The largest current of a pad, in amperes.
    imax: f64 = 20m where imax > 0.0;
    /// How long a pad's current must stay over `imax` before it is reported, in seconds.
    timax: f64 = 1u where timax > 0.0;
    /// The supply under which the firmware is held in reset, in volts.
    brown_out: f64 = 2.4;
    /// How far over `brown_out` the supply must rise to release it, in volts.
    hysteresis: f64 = 0.1 where hysteresis >= 0.0;
    signal io: McuIo;
    pub let core = firmware(io);
    for k in 0..N {
        pub let cells = McuPadCell(
            io.drive[k],
            io.pull[k],
            io.sense[k],
            io.watch[k],
            io.level[k],
            io.edge[k],
            pad[k],
            vdd,
            vss,
        ) {
            ron: ron,
            rpull: rpull,
            rleak: rleak,
            vil: vil,
            vih: vih,
            tr: tr,
            imax: imax,
            timax: timax,
        };
    }
    for k in 0..A {
        pub let inputs = McuAdcInput(
            io.adc_sample[k],
            io.adc_convert[k],
            io.adc_done[k],
            io.adc_code[k],
            adc[k],
            reference,
            vss,
        ) {
            bits: adc_bits,
            csample: csample,
            rsample: rsample,
            offset: offset,
            gain: gain,
            inl: inl,
            noise: noise,
            seed: seed + k,
        };
    }
    for k in 0..D {
        pub let outputs = McuDacOutput(io.dac_code[k], dac[k], reference, vss) { bits: dac_bits, rdac: rdac, tr: tr };
    }
    pub let supervisor = McuSupervisor(io.brown_out, vdd, vss) { level: brown_out, hysteresis: hysteresis };
    io.pads = N as u8;
    io.adc_channels = A as u8;
    io.dac_channels = D as u8;
    io.adc_bits = adc_bits;
    io.dac_bits = dac_bits;
}

/// The pins of the generic chip by name, those of `ChipDescription::GENERIC` in lower case: connections are positional, so
/// the names are the fields of a struct of nets.
pub struct GenericPins {
    pub gpio0: Electrical,
    pub gpio1: Electrical,
    pub gpio2: Electrical,
    pub gpio3: Electrical,
    pub gpio4: Electrical,
    pub gpio5: Electrical,
    pub gpio6: Electrical,
    pub gpio7: Electrical,
    pub gpio8: Electrical,
    pub gpio9: Electrical,
    pub gpio10: Electrical,
    pub gpio11: Electrical,
    pub gpio12: Electrical,
    pub gpio13: Electrical,
    pub gpio14: Electrical,
    pub gpio15: Electrical,
    pub gpio16: Electrical,
    pub gpio17: Electrical,
    pub gpio18: Electrical,
    pub gpio19: Electrical,
    pub gpio20: Electrical,
    pub gpio21: Electrical,
    pub gpio22: Electrical,
    pub gpio23: Electrical,
    pub gpio24: Electrical,
    pub gpio25: Electrical,
    pub gpio26: Electrical,
    pub gpio27: Electrical,
    pub gpio28: Electrical,
    pub gpio29: Electrical,
    pub gpio30: Electrical,
    pub gpio31: Electrical,
    pub gpio32: Electrical,
    pub gpio33: Electrical,
    pub gpio34: Electrical,
    pub gpio35: Electrical,
    pub gpio36: Electrical,
    pub gpio37: Electrical,
    pub gpio38: Electrical,
    pub gpio39: Electrical,
    pub gpio40: Electrical,
    pub gpio41: Electrical,
    pub gpio42: Electrical,
    pub gpio43: Electrical,
    pub gpio44: Electrical,
    pub gpio45: Electrical,
    pub gpio46: Electrical,
    pub gpio47: Electrical,
    pub gpio48: Electrical,
    pub gpio49: Electrical,
    pub gpio50: Electrical,
    pub gpio51: Electrical,
    pub gpio52: Electrical,
    pub gpio53: Electrical,
    pub gpio54: Electrical,
    pub gpio55: Electrical,
    pub gpio56: Electrical,
    pub gpio57: Electrical,
    pub gpio58: Electrical,
    pub gpio59: Electrical,
    pub gpio60: Electrical,
    pub gpio61: Electrical,
    pub gpio62: Electrical,
    pub gpio63: Electrical,
}

/// The generic chip in its package of 64 named pins: ADC input `k` on pin `k`, DAC output `k` on pin `16 + k`, the supply
/// as the converters' reference. A chip with other numbers places `Mcu` itself.
pub module GenericPackage<F: Fn(McuIo)>(pins: GenericPins, vdd: Electrical, vss: Electrical) {
    /// The firmware.
    firmware: F;
    signal pad: [Electrical; 64];
    pub let chip = Mcu(
        pad,
        [
            pad[0],
            pad[1],
            pad[2],
            pad[3],
            pad[4],
            pad[5],
            pad[6],
            pad[7],
            pad[8],
            pad[9],
            pad[10],
            pad[11],
            pad[12],
            pad[13],
            pad[14],
            pad[15],
        ],
        [pad[16], pad[17], pad[18], pad[19]],
        vdd,
        vdd,
        vss,
    ) { firmware: firmware };
    let gpio0 = Short(pins.gpio0, pad[0]);
    let gpio1 = Short(pins.gpio1, pad[1]);
    let gpio2 = Short(pins.gpio2, pad[2]);
    let gpio3 = Short(pins.gpio3, pad[3]);
    let gpio4 = Short(pins.gpio4, pad[4]);
    let gpio5 = Short(pins.gpio5, pad[5]);
    let gpio6 = Short(pins.gpio6, pad[6]);
    let gpio7 = Short(pins.gpio7, pad[7]);
    let gpio8 = Short(pins.gpio8, pad[8]);
    let gpio9 = Short(pins.gpio9, pad[9]);
    let gpio10 = Short(pins.gpio10, pad[10]);
    let gpio11 = Short(pins.gpio11, pad[11]);
    let gpio12 = Short(pins.gpio12, pad[12]);
    let gpio13 = Short(pins.gpio13, pad[13]);
    let gpio14 = Short(pins.gpio14, pad[14]);
    let gpio15 = Short(pins.gpio15, pad[15]);
    let gpio16 = Short(pins.gpio16, pad[16]);
    let gpio17 = Short(pins.gpio17, pad[17]);
    let gpio18 = Short(pins.gpio18, pad[18]);
    let gpio19 = Short(pins.gpio19, pad[19]);
    let gpio20 = Short(pins.gpio20, pad[20]);
    let gpio21 = Short(pins.gpio21, pad[21]);
    let gpio22 = Short(pins.gpio22, pad[22]);
    let gpio23 = Short(pins.gpio23, pad[23]);
    let gpio24 = Short(pins.gpio24, pad[24]);
    let gpio25 = Short(pins.gpio25, pad[25]);
    let gpio26 = Short(pins.gpio26, pad[26]);
    let gpio27 = Short(pins.gpio27, pad[27]);
    let gpio28 = Short(pins.gpio28, pad[28]);
    let gpio29 = Short(pins.gpio29, pad[29]);
    let gpio30 = Short(pins.gpio30, pad[30]);
    let gpio31 = Short(pins.gpio31, pad[31]);
    let gpio32 = Short(pins.gpio32, pad[32]);
    let gpio33 = Short(pins.gpio33, pad[33]);
    let gpio34 = Short(pins.gpio34, pad[34]);
    let gpio35 = Short(pins.gpio35, pad[35]);
    let gpio36 = Short(pins.gpio36, pad[36]);
    let gpio37 = Short(pins.gpio37, pad[37]);
    let gpio38 = Short(pins.gpio38, pad[38]);
    let gpio39 = Short(pins.gpio39, pad[39]);
    let gpio40 = Short(pins.gpio40, pad[40]);
    let gpio41 = Short(pins.gpio41, pad[41]);
    let gpio42 = Short(pins.gpio42, pad[42]);
    let gpio43 = Short(pins.gpio43, pad[43]);
    let gpio44 = Short(pins.gpio44, pad[44]);
    let gpio45 = Short(pins.gpio45, pad[45]);
    let gpio46 = Short(pins.gpio46, pad[46]);
    let gpio47 = Short(pins.gpio47, pad[47]);
    let gpio48 = Short(pins.gpio48, pad[48]);
    let gpio49 = Short(pins.gpio49, pad[49]);
    let gpio50 = Short(pins.gpio50, pad[50]);
    let gpio51 = Short(pins.gpio51, pad[51]);
    let gpio52 = Short(pins.gpio52, pad[52]);
    let gpio53 = Short(pins.gpio53, pad[53]);
    let gpio54 = Short(pins.gpio54, pad[54]);
    let gpio55 = Short(pins.gpio55, pad[55]);
    let gpio56 = Short(pins.gpio56, pad[56]);
    let gpio57 = Short(pins.gpio57, pad[57]);
    let gpio58 = Short(pins.gpio58, pad[58]);
    let gpio59 = Short(pins.gpio59, pad[59]);
    let gpio60 = Short(pins.gpio60, pad[60]);
    let gpio61 = Short(pins.gpio61, pad[61]);
    let gpio62 = Short(pins.gpio62, pad[62]);
    let gpio63 = Short(pins.gpio63, pad[63]);
}
```

#### 22.15.7 The chip with digital pins

1. `McuLogic` has no analog part: each pin is a net of `Driven`, resolved by strength. A drive is strong, a pull weak, a released pin Z.
2. The level of a pin is the resolved net, and 2 for X or Z. A net that goes to X or Z and comes back to the same level has crossed nothing.

```rust
use crate::mcu::io::McuIo;

/// The net of one pin: every drive on it, resolved by strength.
pub nature McuPad;

impl Discrete<Driven> for McuPad {}

impl Resolve<Driven> for McuPad {
    fn resolve<const N: usize>(drives: [Driven; N]) -> Driven {
        Driven::strongest(drives)
    }
}

/// The byte codes of `McuIo` and the values they stand for.
pub struct PadLevel {}

impl PadLevel {
    /// The code of the resolved net `pad`: 0 or 1, and 2 for X or Z.
    pub fn code(pad: Driven) -> u8 {
        match pad.v.to_bit() {
            Some(true) => 1,
            Some(false) => 0,
            None => 2,
        }
    }

    /// The drive of the code `code`: 0 strong low, 1 strong high, anything else released.
    pub fn driven(code: u8) -> Driven {
        if code == 0 {
            Driven::strong(false)
        } else if code == 1 {
            Driven::strong(true)
        } else {
            Driven::Z
        }
    }
}

/// The generic chip with `N` digital pins and no converter: the drive of each pad on its net, and the net read back. The
/// firmware's instance is `core`. An electrical pad is placed on one pin with `Bidir`.
pub module McuLogic<F: Fn(McuIo), const N: usize>(pin: [McuPad; N]) {
    /// The firmware.
    firmware: F;
    signal io: McuIo;
    pub let core = firmware(io);
    for k in 0..N {
        pin[k] = PadLevel::driven(io.drive[k]);
        pub let cells = McuLogicPin(io.pull[k], io.sense[k], io.watch[k], io.level[k], io.edge[k], pin[k]);
    }
    io.pads = N as u8;
    io.adc_channels = 0;
    io.dac_channels = 0;
    io.adc_bits = 0;
    io.dac_bits = 0;
}

/// One digital pin: its pull, a weak drive on the net, its level and the count of the crossings watched.
pub module McuLogicPin(
    in pull: Bit<u8>,
    in sense: Bit<u8>,
    in watch: Bit<u8>,
    out level: Bit<u8> = 2,
    out edge: Bit<u32> = 0,
    pin: McuPad,
) {
    /// The last level that was low or high: a net that goes to X or Z and comes back to it has crossed nothing.
    signal last: Bit<u8> = 2;
    pin = if pull == 1 {
        Driven::weak(true)
    } else if pull == 2 {
        Driven::weak(false)
    } else {
        Driven::Z
    };
}

digital for McuLogicPin {
    on pin.changed() || sense.changed() {
        if sense == 0 {
            level <- 2;
        } else {
            let code = PadLevel::code(pin);
            level <- code;
            if code != 2 && code != last {
                last <- code;
                if watch == 1 {
                    edge <- edge + 1;
                }
            }
        }
    }
}
```

#### 22.15.8 The ESP32-WROOM-32E

1. `Esp32Wroom32E` is `Mcu` with the numbers of the module's data sheets, each with its source in its doc comment; a number marked provisional is in none of them and was not measured. The edge of a pad, `tr` = 5 ns, is an assumption that no data sheet gives.

```rust
use crate::mcu::chip::Mcu;

use crate::mcu::io::McuIo;

use crate::mcu::pad::McuPinLeak;

/// The pins of the module by name: connections are positional, so the names are the fields of a struct of nets. One field
/// per signal pin of the module (module datasheet, table 3); the supply pins are `vdd` and `vss` of the module.
pub struct Esp32Wroom32EPins {
    pub en: Electrical,
    pub gpio0: Electrical,
    pub gpio1: Electrical,
    pub gpio2: Electrical,
    pub gpio3: Electrical,
    pub gpio4: Electrical,
    pub gpio5: Electrical,
    pub gpio12: Electrical,
    pub gpio13: Electrical,
    pub gpio14: Electrical,
    pub gpio15: Electrical,
    pub gpio16: Electrical,
    pub gpio17: Electrical,
    pub gpio18: Electrical,
    pub gpio19: Electrical,
    pub gpio21: Electrical,
    pub gpio22: Electrical,
    pub gpio23: Electrical,
    pub gpio25: Electrical,
    pub gpio26: Electrical,
    pub gpio27: Electrical,
    pub gpio32: Electrical,
    pub gpio33: Electrical,
    pub gpio34: Electrical,
    pub gpio35: Electrical,
    pub gpio36: Electrical,
    pub gpio39: Electrical,
}

/// The module: the generic chip with the ESP32's numbers, and each name tied to its pad. The strapping pins (GPIO0, 2, 5,
/// 12 and 15) are ordinary pads: their resistors at reset are not modelled.
///
/// - `adc_bits` 12 (module datasheet, section 5.3.1); 8 bits of DAC (chip datasheet, section 4.9.2), the default.
/// - `vil` 0.25 and `vih` 0.75 of the supply, `rpull` 45 kΩ (module datasheet, table 15).
/// - `rleak` 66 MΩ: the input current is at most 50 nA (table 15), here taken at 3.3 V.
/// - `imax` 20 mA: the default drive strength (chip datasheet, appendix, notes on the pin lists).
/// - `ron` 33 Ω, an estimate: table 15 gives 40 mA with 2.64 V out of 3.3 V at the strongest setting (16.5 Ω), and the
///   default setting has half that strength.
/// - `tr` 5 ns, an assumption: no data sheet gives the rise and fall time of a pad.
/// - Provisional too, and left at the generic chip's defaults: the sampling capacitor and switch of the ADC, its offset,
///   gain and noise, the output resistance of the DAC, and the brown-out level.
/// - The full scale of both converters is the supply. The DAC's reference is the supply (chip datasheet, section 4.9.2);
///   the ADC's is internal, and no datasheet gives its full scale, so the supply stands in for it, provisionally.
pub module Esp32Wroom32E<F: Fn(McuIo)>(pins: Esp32Wroom32EPins, vdd: Electrical, vss: Electrical) {
    firmware: F;
    signal pad: [Electrical; 40];
    pub let chip = Mcu(
        pad,
        [pad[36], pad[37], pad[38], pad[39], pad[32], pad[33], pad[34], pad[35]],
        [pad[25], pad[26]],
        vdd,
        vdd,
        vss,
    ) {
        firmware: firmware,
        adc_bits: 12,
        ron: 33.0,
        rpull: 45k,
        rleak: 66M,
        vil: 0.25,
        vih: 0.75,
        tr: 5n,
        imax: 20m,
    };
    let en = McuPinLeak(pins.en, vss) { rleak: 66M };
    let gpio0 = Short(pins.gpio0, pad[0]);
    let gpio1 = Short(pins.gpio1, pad[1]);
    let gpio2 = Short(pins.gpio2, pad[2]);
    let gpio3 = Short(pins.gpio3, pad[3]);
    let gpio4 = Short(pins.gpio4, pad[4]);
    let gpio5 = Short(pins.gpio5, pad[5]);
    let gpio12 = Short(pins.gpio12, pad[12]);
    let gpio13 = Short(pins.gpio13, pad[13]);
    let gpio14 = Short(pins.gpio14, pad[14]);
    let gpio15 = Short(pins.gpio15, pad[15]);
    let gpio16 = Short(pins.gpio16, pad[16]);
    let gpio17 = Short(pins.gpio17, pad[17]);
    let gpio18 = Short(pins.gpio18, pad[18]);
    let gpio19 = Short(pins.gpio19, pad[19]);
    let gpio21 = Short(pins.gpio21, pad[21]);
    let gpio22 = Short(pins.gpio22, pad[22]);
    let gpio23 = Short(pins.gpio23, pad[23]);
    let gpio25 = Short(pins.gpio25, pad[25]);
    let gpio26 = Short(pins.gpio26, pad[26]);
    let gpio27 = Short(pins.gpio27, pad[27]);
    let gpio32 = Short(pins.gpio32, pad[32]);
    let gpio33 = Short(pins.gpio33, pad[33]);
    let gpio34 = Short(pins.gpio34, pad[34]);
    let gpio35 = Short(pins.gpio35, pad[35]);
    let gpio36 = Short(pins.gpio36, pad[36]);
    let gpio39 = Short(pins.gpio39, pad[39]);
}
```

### 22.16 The far ends of a bus

`std::bus` holds what stands at the other end of a microcontroller's wires: the ends of a line, a target of each bus, and a monitor of each bus that turns what it sees into records. It is outside the prelude, as `std::mcu` is (§22.15), and it needs no microcontroller. Every item is also at `std::bus` by name.

```rust
pub mod line;

pub mod i2c;

pub mod spi;

pub mod uart;

pub mod can;

pub mod monitor;

pub use crate::bus::line::*;

pub use crate::bus::i2c::*;

pub use crate::bus::spi::*;

pub use crate::bus::uart::*;

pub use crate::bus::can::*;

pub use crate::bus::monitor::*;
```

#### 22.16.1 The ends of a line

1. `OpenDrain` pulls its line to `vss` through `ron` while `low` is true, and lets it go otherwise: the line needs a pull-up of the design's.
2. `LineReceiver` has the hysteresis of a pad (§22.15.2 rule 3), with its thresholds as fractions of the supply. `high` is true until the line first crosses a threshold.

```rust,complete
/// An open-drain line end: pulls the line to `vss` through `ron` while `low` is true.
pub module OpenDrain(in low: Bit, line: Electrical, vss: Electrical) {
    ron: f64 = 40.0 where ron > 0.0;
    roff: f64 = 1e12 where roff > 0.0;
    tf: f64 = 10n where tf > 0.0;
    let pulling = transition(
        if low {
            1.0
        } else {
            0.0
        },
        0.0,
        tf,
        tf,
    );
}

analog for OpenDrain {
    i(line, vss) +> v(line, vss) * (pulling / ron + (1.0 - pulling) / roff);
}

/// A line receiver with thresholds from the supply.
pub module LineReceiver(line: Electrical, vdd: Electrical, vss: Electrical, out high: Bit = true) {
    vil: f64 = 0.3;
    vih: f64 = 0.7;
    signal rising: Tracked;
    signal falling: Tracked;
}

analog for LineReceiver {
    potential(rising) +> v(line, vss) - vih * v(vdd, vss);
    potential(falling) +> vil * v(vdd, vss) - v(line, vss);
}

digital for LineReceiver {
    on above(rising) {
        high <- true;
    }
    on above(falling) {
        high <- false;
    }
}
```

#### 22.16.2 I2C

1. A start is a fall of SDA while SCL is high, a stop a rise. A bit is sampled at the rising edge of SCL.
2. `I2cTarget` acknowledges its address, of seven bits or of ten with `ten_bit`, and each byte written to it, which it gives on `received` with `written` counting. A read gives `reply[0]`, `reply[1]` and so on until the controller does not acknowledge, and `0xFF` past the last one.
3. A read while `ready` is false is not acknowledged. In ten bits a read follows a repeated start of a transaction that wrote the address.
4. With `stretch` over 0 the target holds SCL low for that time after each acknowledge of a transaction that is its own.

```rust
use crate::bus::line::{LineReceiver, OpenDrain};

/// Where an I2C target is in a transaction: not addressed, at the address byte after a start, at the low byte of a
/// ten-bit address, taking the controller's bytes, or giving its own.
#[derive(Repr, PartialEq)]
enum I2cTargetPhase {
    Idle,
    Address,
    AddressLow,
    Write,
    Read,
}

/// An I2C target at one address: the wire protocol; the part behind it gives the bytes. It acknowledges its address and
/// each byte written to it, gives `reply[0]`, `reply[1]`, ... of a read until the controller does not acknowledge
/// (`0xFF` past the last one), and holds SCL low for `stretch` seconds after the acknowledge of each byte of a
/// transaction that is its own. A read while `ready` is low is not acknowledged.
pub module I2cTarget<const N: usize>(
    sda: Electrical,
    scl: Electrical,
    vdd: Electrical,
    vss: Electrical,
    in ready: Bit,
    in reply: [Bit<u8>; N],
    out received: Bit<u8> = 0,
    out written: Bit<u32> = 0,
) {
    /// Seven bits, or ten with `ten_bit`.
    address: u16 = 0x44 where address <= 0x3FF;
    /// Whether the address is a ten-bit one.
    ten_bit: bool = false;
    ron: f64 = 40.0 where ron > 0.0;
    /// How long SCL is held low after each acknowledge, in seconds; 0 holds it not at all.
    stretch: f64 = 0.0 where stretch >= 0.0;
    signal sda_high: Bit;
    signal scl_high: Bit;
    signal pull_sda: Bit = false;
    signal pull_scl: Bit = false;
    signal shift: Bit<u8> = 0;
    signal sending: Bit<u8> = 0;
    signal count: Bit<u8> = 0;
    signal index: Bit<u32> = 0;
    signal phase: Bit<I2cTargetPhase> = I2cTargetPhase::Idle;
    /// Whether the ten-bit address was written since the last stop: a read after a repeated start is then this target's.
    signal selected: Bit = false;
    let data_in = LineReceiver(sda, vdd, vss, sda_high);
    let clock_in = LineReceiver(scl, vdd, vss, scl_high);
    let data_out = OpenDrain(pull_sda, sda, vss) { ron: ron };
    let clock_out = OpenDrain(pull_scl, scl, vss) { ron: ron };
}

digital<N> for I2cTarget<N> {
    // A start: SDA falls while SCL is high. A stop: it rises.
    on sda_high.changed() {
        if scl_high && !sda_high {
            phase <- I2cTargetPhase::Address;
            count <- 0;
            shift <- 0;
        }
        if scl_high && sda_high {
            phase <- I2cTargetPhase::Idle;
            count <- 0;
            selected <- false;
        }
    }
    // A bit is sampled at the rising edge of SCL; SDA changes only at its falling edge. The ninth clock is the
    // acknowledge: this target's after a byte it takes, the controller's after a byte it gives.
    on scl_high.changed() {
        if phase != I2cTargetPhase::Idle {
            if scl_high {
                if count < 8 {
                    shift <- (shift << 1) | (if sda_high {
                        1
                    } else {
                        0
                    });
                    count <- count + 1;
                } else if count == 9 && phase == I2cTargetPhase::Read && sda_high {
                    phase <- I2cTargetPhase::Idle;
                }
            } else if count == 8 {
                count <- 9;
                if phase == I2cTargetPhase::Address {
                    let read = (shift & 1) == 1;
                    if ten_bit {
                        if (shift >> 3) == 0x1E && ((shift >> 1) & 3) as u16 == (address >> 8) {
                            if !read {
                                phase <- I2cTargetPhase::AddressLow;
                                pull_sda <- true;
                            } else if selected && ready {
                                phase <- I2cTargetPhase::Read;
                                index <- 0;
                                pull_sda <- true;
                            } else {
                                phase <- I2cTargetPhase::Idle;
                            }
                        } else {
                            phase <- I2cTargetPhase::Idle;
                            selected <- false;
                        }
                    } else if (shift >> 1) as u16 == address && (ready || !read) {
                        phase <- if read {
                            I2cTargetPhase::Read
                        } else {
                            I2cTargetPhase::Write
                        };
                        index <- 0;
                        pull_sda <- true;
                    } else {
                        phase <- I2cTargetPhase::Idle;
                    }
                } else if phase == I2cTargetPhase::AddressLow {
                    if shift as u16 == (address & 0xFF) {
                        phase <- I2cTargetPhase::Write;
                        selected <- true;
                        pull_sda <- true;
                    } else {
                        phase <- I2cTargetPhase::Idle;
                        selected <- false;
                    }
                } else if phase == I2cTargetPhase::Write {
                    received <- shift;
                    written <- written + 1;
                    pull_sda <- true;
                } else {
                    pull_sda <- false;
                }
            } else if count == 9 {
                // The acknowledge is over: the next byte begins.
                if phase == I2cTargetPhase::Read {
                    let byte: u8 = if index < N as u32 {
                        reply[index]
                    } else {
                        0xFF
                    };
                    pull_sda <- (byte & 0x80) == 0;
                    sending <- byte << 1;
                    index <- index + 1;
                } else {
                    pull_sda <- false;
                }
                count <- 0;
                shift <- 0;
                if stretch > 0.0 {
                    pull_scl <- true;
                    pull_scl <- false after stretch;
                }
            } else if phase == I2cTargetPhase::Read && count > 0 {
                pull_sda <- (sending & 0x80) == 0;
                sending <- sending << 1;
            }
        }
    }
}
```

#### 22.16.3 SPI

1. `SpiTarget` takes eight bits, most significant first, in the mode `mode`: modes 0 and 3 sample at the rising edge, 1 and 2 at the falling one. MISO is driven only while `select` is low.
2. `reply` is read when the target is selected and at the first shifting edge of each further byte. A byte received is on `received` at its eighth sampling edge, with `count` counting.

```rust
use crate::bus::line::{LineReceiver};

/// An SPI target of eight bits, most significant first, in one of the four modes: `reply` is shifted out on MISO while
/// `select` is low, and each byte received is committed at its eighth sampling edge. `reply` is read again at the first
/// edge of each further byte. A deselected target leaves MISO free.
pub module SpiTarget(
    sck: Electrical,
    mosi: Electrical,
    miso: Electrical,
    select: Electrical,
    vdd: Electrical,
    vss: Electrical,
    in reply: Bit<u8>,
    out received: Bit<u8> = 0,
    out count: Bit<u32> = 0,
) {
    /// The clock's polarity and phase, 0 to 3.
    mode: u8 = 0 where mode <= 3;
    rout: f64 = 40.0 where rout > 0.0;
    tr: f64 = 5n where tr > 0.0;
    /// Whether the sampling edge is the rising one: modes 0 and 3.
    let sample_on_rise = mode == 0 || mode == 3;
    signal sck_high: Bit;
    signal mosi_high: Bit;
    signal selected_high: Bit;
    signal shift_in: Bit<u8> = 0;
    signal shift_out: Bit<u8> = 0;
    signal bits: Bit<u8> = 0;
    let clock_in = LineReceiver(sck, vdd, vss, sck_high);
    let data_in = LineReceiver(mosi, vdd, vss, mosi_high);
    let select_in = LineReceiver(select, vdd, vss, selected_high);
    let level = transition(
        if (shift_out & 0x80) != 0 {
            1.0
        } else {
            0.0
        },
        0.0,
        tr,
        tr,
    );
}

analog for SpiTarget {
    // MISO is driven only while selected.
    if !selected_high {
        i(miso, vss) +> (v(miso, vss) - level * v(vdd, vss)) / rout;
    }
}

digital for SpiTarget {
    on selected_high.changed() {
        if !selected_high {
            bits <- 0;
            shift_out <- reply;
        }
    }
    // One edge samples, the other shifts; the shift at the start of a byte loads `reply` instead.
    on sck_high.changed() {
        if !selected_high {
            if sck_high == sample_on_rise {
                let value: u8 = (shift_in << 1) | (if mosi_high {
                    1
                } else {
                    0
                });
                shift_in <- value;
                if bits == 7 {
                    received <- value;
                    count <- count + 1;
                    bits <- 0;
                } else {
                    bits <- bits + 1;
                }
            } else if bits == 0 {
                shift_out <- reply;
            } else {
                shift_out <- shift_out << 1;
            }
        }
    }
}
```

#### 22.16.4 A serial line

1. `UartReceiver` reads a line that is already a level: a start bit, `data_bits` bits from the least significant, a parity bit where `parity` is not 0, and one stop bit, each at its centre. A fall before the first settling is no start.
2. `UartEnd` is the far end of the pins TX and RX of a chip. Each frame of the chip is a record `rx`; one whose stop bit and parity hold is also on `received`, with `count` counting.
3. Each change of `host_count` sends `host_tx` to the chip. The end only pulls the line low, so the line needs a pull-up. A byte driven while the one before it is on the line ends the run (§22.6.2).

```rust
use crate::bus::line::{LineReceiver, OpenDrain};

/// The frames of a serial line, from its level: a start bit, `data_bits` bits from the least significant, the parity bit
/// when `parity` is not 0, and one stop bit, each sampled at its centre. Each frame changes `count`, with its `byte` (the
/// data right aligned), whether the stop bit was high (`framed`) and whether the parity held (`parity_ok`). Edges before
/// the first settling are not starts.
pub module UartReceiver(
    in line_high: Bit,
    out byte: Bit<u8> = 0,
    out framed: Bit = true,
    out parity_ok: Bit = true,
    out count: Bit<u32> = 0,
) {
    /// The bits per second.
    baud: f64 = 115200.0 where baud > 0.0;
    data_bits: u8 = 8 where data_bits >= 5 && data_bits <= 8;
    /// 0 none, 1 even, 2 odd.
    parity: u8 = 0 where parity <= 2;
    let bit = 1.0 / baud;
    signal settled: Bit = false;
    signal receiving: Bit = false;
    signal tick: Bit<u32> = 0;
    signal bits: Bit<u8> = 0;
    signal shift: Bit<u8> = 0;
    signal ones: Bit = false;
    signal matched: Bit = true;
}

digital for UartReceiver {
    on settle() && !settled {
        settled <- true;
    }
    on line_high.changed() {
        if settled && !line_high && !receiving {
            receiving <- true;
            bits <- 0;
            shift <- 0;
            ones <- false;
            matched <- true;
            tick <- tick + 1 after 1.5 * bit;
        }
    }
    // The counters start at 0, which is a change at the operating point: only a frame in course counts.
    on tick.changed() && receiving {
        if bits < data_bits {
            if line_high {
                shift <- shift | ((1 as u8) << bits);
                ones <- !ones;
            }
            bits <- bits + 1;
            tick <- tick + 1 after bit;
        } else if parity != 0 && bits == data_bits {
            // Even parity: the bit is the parity of the data's ones; odd: its inverse.
            matched <- line_high == (ones != (parity == 2));
            bits <- bits + 1;
            tick <- tick + 1 after bit;
        } else {
            byte <- shift;
            framed <- line_high;
            parity_ok <- matched;
            count <- count + 1;
            receiving <- false;
        }
    }
}

/// The far end of a UART: each frame of the chip's TX is one record (`rx`) and, when its stop bit and parity hold, a byte
/// given to the part behind (`received`, `count`). Each change of `host_count` sends the frame of `host_tx` on the chip's
/// RX, which the end only pulls low: the line needs a pull-up. A byte driven while the frame before it is on the line
/// fails the run.
pub module UartEnd(
    tx: Electrical,
    rx: Electrical,
    vdd: Electrical,
    vss: Electrical,
    in host_tx: Bit<u8>,
    in host_count: Bit<u32>,
    out received: Bit<u8> = 0,
    out count: Bit<u32> = 0,
) {
    /// The bits per second.
    baud: f64 = 115200.0 where baud > 0.0;
    data_bits: u8 = 8 where data_bits >= 5 && data_bits <= 8;
    /// 0 none, 1 even, 2 odd.
    parity: u8 = 0 where parity <= 2;
    stop_bits: u8 = 1 where stop_bits >= 1 && stop_bits <= 2;
    let bit = 1.0 / baud;
    signal tx_high: Bit;
    signal byte: Bit<u8>;
    signal framed: Bit;
    signal parity_ok: Bit;
    signal frames: Bit<u32>;
    signal rx_low: Bit = false;
    signal frame: Bit<u16> = 0;
    signal left: Bit<u8> = 0;
    signal busy: Bit = false;
    signal clock: Bit<u32> = 0;
    /// The `host_count` of the last frame sent.
    signal sent: Bit<u32> = 0;
    let line = LineReceiver(tx, vdd, vss, tx_high);
    let receiver = UartReceiver(tx_high, byte, framed, parity_ok, frames) { baud: baud, data_bits: data_bits, parity: parity };
    let driver = OpenDrain(rx_low, rx, vss);
}

digital for UartEnd {
    // A count starts at 0, which is a change at the operating point and no frame.
    on frames.changed() && frames != 0 {
        emit("rx", byte: byte, framed: framed, parity_ok: parity_ok);
        if framed && parity_ok {
            received <- byte;
            count <- count + 1;
        }
    }
    // A byte from the host: the frame from its start bit, least significant first.
    on host_count.changed() && host_count != sent {
        sent <- host_count;
        if busy {
            fatal("UartEnd: a byte driven while the frame before it is on the line");
        }
        let data: u16 = (host_tx as u16) & (((1 as u16) << data_bits) - 1);
        let ones = false;
        for k in 0..8 {
            if ((data >> k) & 1) == 1 {
                ones = !ones;
            }
        }
        let parity_bits: u8 = if parity == 0 {
            0
        } else {
            1
        };
        let check: u16 = if parity != 0 && (ones != (parity == 2)) {
            1
        } else {
            0
        };
        let stops: u16 = ((1 as u16) << stop_bits) - 1;
        frame <- (data << 1) | (check << (data_bits + 1)) | (stops << (data_bits + 1 + parity_bits));
        left <- 1 + data_bits + parity_bits + stop_bits;
        busy <- true;
        clock <- clock + 1;
    }
    on clock.changed() && busy {
        if left > 0 {
            rx_low <- (frame & 1) == 0;
            frame <- frame >> 1;
            left <- left - 1;
            clock <- clock + 1 after bit;
        } else {
            busy <- false;
        }
    }
}
```

#### 22.16.5 CAN

1. `CanTransceiver` drives the pair dominant while `txd` is false. `rxd` is false when the voltage of the pair rises over `threshold + hysteresis / 2` and true when it falls under `threshold - hysteresis / 2`.

```rust,complete
/// A CAN transceiver: TXD low pulls the pair dominant; RXD follows the differential voltage, low above
/// `threshold + hysteresis / 2` and high below `threshold - hysteresis / 2`.
pub module CanTransceiver(
    in txd: Bit,
    out rxd: Bit = true,
    can_high: Electrical,
    can_low: Electrical,
    vdd: Electrical,
    vss: Electrical,
) {
    rdominant: f64 = 30.0 where rdominant > 0.0;
    roff: f64 = 1e9 where roff > 0.0;
    threshold: f64 = 0.7;
    /// The width of the receiver's hysteresis, in volts, centred on `threshold`.
    hysteresis: f64 = 0.2 where hysteresis >= 0.0 && hysteresis < 2.0 * threshold;
    tr: f64 = 20n where tr > 0.0;
    signal driven: Tracked;
    signal idle: Tracked;
    let dominant = transition(
        if txd {
            0.0
        } else {
            1.0
        },
        0.0,
        tr,
        tr,
    );
}

analog for CanTransceiver {
    potential(driven) +> v(can_high, can_low) - (threshold + 0.5 * hysteresis);
    potential(idle) +> threshold - 0.5 * hysteresis - v(can_high, can_low);
    i(vdd, can_high) +> v(vdd, can_high) * (dominant / rdominant + (1.0 - dominant) / roff);
    i(can_low, vss) +> v(can_low, vss) * (dominant / rdominant + (1.0 - dominant) / roff);
}

digital for CanTransceiver {
    on above(driven) {
        rxd <- false;
    }
    on above(idle) {
        rxd <- true;
    }
}
```

#### 22.16.6 The monitors

1. A monitor only listens: it has no contribution to its lines but those of its receivers, which have none.
2. `I2cMonitor` writes a record `i2c.transaction` at each stop and repeated start, and one each 32 bytes of a longer transaction, with `more` true.
3. `SpiMonitor` writes a record `spi.byte` for each byte, both directions together, and `spi.partial` when a selection ends within one.
4. `UartMonitor` writes a record `uart.byte` for each frame.

```rust
use crate::bus::line::{LineReceiver};

use crate::bus::uart::{UartReceiver};

/// An I2C analyser: one record (`i2c.transaction`) at each stop and repeated start, with the address, the direction,
/// whether the address was acknowledged, the data bytes (`count` of `bytes`, each with its acknowledge in `acks`), when the
/// transaction started, `more` when it goes on in the next record (every 32 bytes) and `incomplete` when it ends within a
/// byte. Nothing is recorded before the first settling.
pub module I2cMonitor(sda: Electrical, scl: Electrical, vdd: Electrical, vss: Electrical) {
    signal sda_high: Bit;
    signal scl_high: Bit;
    signal settled: Bit = false;
    signal shift: Bit<u8> = 0;
    signal count: Bit<u8> = 0;
    signal addressed: Bit = false;
    signal low_next: Bit = false;
    signal address: Bit<u16> = 0;
    signal low: Bit<u8> = 0;
    signal ten_bit: Bit = false;
    signal read: Bit = false;
    signal acknowledged: Bit = false;
    signal length: Bit<u32> = 0;
    signal bytes: [Bit<u8>; 32] = [0; 32];
    signal acks: [Bit; 32] = [false; 32];
    signal started: Bit<f64> = 0.0;
    let data_in = LineReceiver(sda, vdd, vss, sda_high);
    let clock_in = LineReceiver(scl, vdd, vss, scl_high);
}

digital for I2cMonitor {
    on settle() && !settled {
        settled <- true;
    }
    on sda_high.changed() {
        if settled && scl_high {
            // The clock that precedes a stop or a repeated start samples one bit of no byte.
            if addressed {
                emit(
                    "i2c.transaction",
                    address: address,
                    ten_bit: ten_bit,
                    read: read,
                    acknowledged: acknowledged,
                    count: length,
                    bytes: bytes,
                    acks: acks,
                    started: started,
                    more: false,
                    incomplete: count > 1,
                );
            }
            count <- 0;
            shift <- 0;
            addressed <- false;
            low_next <- false;
            length <- 0;
            bytes <- [0; 32];
            acks <- [false; 32];
            if !sda_high {
                started <- now();
            }
        }
    }
    on scl_high.changed() {
        if settled && scl_high {
            if count < 8 {
                shift <- (shift << 1) | (if sda_high {
                    1
                } else {
                    0
                });
                count <- count + 1;
            } else {
                let acked = !sda_high;
                if !addressed {
                    addressed <- true;
                    acknowledged <- acked;
                    read <- (shift & 1) == 1;
                    if (shift >> 3) == 0x1E {
                        ten_bit <- true;
                        address <- ((((shift >> 1) & 3) as u16) << 8) | (if (shift & 1) == 1 {
                            low as u16
                        } else {
                            0
                        });
                        low_next <- (shift & 1) == 0;
                    } else {
                        ten_bit <- false;
                        address <- (shift >> 1) as u16;
                    }
                } else if low_next {
                    low <- shift;
                    address <- address | (shift as u16);
                    acknowledged <- acknowledged && acked;
                    low_next <- false;
                } else if length == 32 {
                    emit(
                        "i2c.transaction",
                        address: address,
                        ten_bit: ten_bit,
                        read: read,
                        acknowledged: acknowledged,
                        count: length,
                        bytes: bytes,
                        acks: acks,
                        started: started,
                        more: true,
                        incomplete: false,
                    );
                    bytes[0] <- shift;
                    acks[0] <- acked;
                    length <- 1;
                } else {
                    bytes[length] <- shift;
                    acks[length] <- acked;
                    length <- length + 1;
                }
                count <- 0;
                shift <- 0;
            }
        }
    }
}

/// An SPI analyser: one record (`spi.byte`) of both directions per eight sampling edges while `select` is low, with its
/// place in the selection; a selection that ends within a byte is a record `spi.partial`. Nothing is recorded before the
/// first settling.
pub module SpiMonitor(
    sck: Electrical,
    mosi: Electrical,
    miso: Electrical,
    select: Electrical,
    vdd: Electrical,
    vss: Electrical,
) {
    /// The clock's polarity and phase, 0 to 3.
    mode: u8 = 0 where mode <= 3;
    /// Whether the sampling edge is the rising one: modes 0 and 3.
    let sample_on_rise = mode == 0 || mode == 3;
    signal sck_high: Bit;
    signal mosi_high: Bit;
    signal miso_high: Bit;
    signal selected_high: Bit;
    signal settled: Bit = false;
    signal bits: Bit<u8> = 0;
    signal out_shift: Bit<u8> = 0;
    signal in_shift: Bit<u8> = 0;
    signal index: Bit<u32> = 0;
    let clock_in = LineReceiver(sck, vdd, vss, sck_high);
    let out_in = LineReceiver(mosi, vdd, vss, mosi_high);
    let in_in = LineReceiver(miso, vdd, vss, miso_high);
    let select_in = LineReceiver(select, vdd, vss, selected_high);
}

digital for SpiMonitor {
    on settle() && !settled {
        settled <- true;
    }
    on selected_high.changed() {
        if settled {
            if !selected_high {
                bits <- 0;
                index <- 0;
            } else if bits != 0 {
                emit("spi.partial", index: index, bits: bits);
                bits <- 0;
            }
        }
    }
    on sck_high.changed() {
        if settled && !selected_high && sck_high == sample_on_rise {
            let out_value: u8 = (out_shift << 1) | (if mosi_high {
                1
            } else {
                0
            });
            let in_value: u8 = (in_shift << 1) | (if miso_high {
                1
            } else {
                0
            });
            out_shift <- out_value;
            in_shift <- in_value;
            if bits == 7 {
                emit("spi.byte", index: index, mosi: out_value, miso: in_value);
                index <- index + 1;
                bits <- 0;
            } else {
                bits <- bits + 1;
            }
        }
    }
}

/// A serial analyser: one record (`uart.byte`) per frame seen on `line`, with its data, whether its stop bit was high and
/// whether its parity held.
pub module UartMonitor(line: Electrical, vdd: Electrical, vss: Electrical) {
    /// The bits per second.
    baud: f64 = 115200.0 where baud > 0.0;
    data_bits: u8 = 8 where data_bits >= 5 && data_bits <= 8;
    /// 0 none, 1 even, 2 odd.
    parity: u8 = 0 where parity <= 2;
    signal line_high: Bit;
    signal byte: Bit<u8>;
    signal framed: Bit;
    signal parity_ok: Bit;
    signal frames: Bit<u32>;
    let level = LineReceiver(line, vdd, vss, line_high);
    let receiver = UartReceiver(line_high, byte, framed, parity_ok, frames) { baud: baud, data_bits: data_bits, parity: parity };
}

digital for UartMonitor {
    on frames.changed() && frames != 0 {
        emit("uart.byte", byte: byte, framed: framed, parity_ok: parity_ok);
    }
}
```
