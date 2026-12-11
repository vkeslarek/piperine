# Amendment draft: Appendices D, E, F and I

**Status**: draft of phase 0b (T18), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Sources**: `design.md` ("Spec amendment plan": phase 0 lists the galleries, phase 11 lists F.3 and Appendix I), `spec.md` (TEXT-01, PROOF-02 AC 2;
the table of what is out of scope), the decision entries SC-22 to SC-25, `principles.md` (T2, P1.3, P1.12; `Option<T>` is `T?`). A citation at the end of a
statement names the requirement or decision it states.
**Lands in**: `docs/spec/appendix_d_gallery_analog.md`, `appendix_e_gallery_digital.md`, `appendix_f_gallery_mixed.md`, `appendix_i_spice.md`. SC-22, SC-24 and SC-25 are
text-only and land in phase 0; SC-23 (with the fixture) and the Appendix I rows land with phase 11, where the galleries are run (PROOF-02 AC 2).

---

## Appendix D. The analog gallery

### D.1 Piecewise-linear source: the row "Failure modes" (SC-24)

*Replaces* the last row of the walkthrough table, "Two equal times make `t1 − t0` zero. The resulting non-finite value fails the solve (§17.1)." by:

| Aspect | Trace |
| --- | --- |
| Failure modes | Equal times in the **first** pair, `points[0].0 == points[1].0`: segment 0 divides `(now() − t0)` by `t1 − t0 = 0`. At that time the quotient is `0/0`, which is NaN, and `clamp` of NaN is NaN (H.2, CD-12), so `y` is NaN and the non-finite value fails the solve (§17.1). Equal times in a **later** pair, `points[k].0 == points[k + 1].0` with `k ≥ 1`: the two `at` events fire in the same microstep, the last in source order wins (§12.1.2), `seg` skips from `k − 1` to `k + 1` and the zero-length segment `k` is never evaluated. The output has a step at that time. Times that decrease are not checked: the comment "times strictly increasing" states a precondition no part of the model verifies. |

[TEXT-01; SC-24]

The comment on `points` and the model are unchanged. A model that wants the failure explicit adds `where` to the param; the gallery shows none (SC-24 option 2 was not chosen).

Also changed in this appendix, by the amended specification and not by an SC entry: where the walkthrough names `Option` it reads `T?`; D.1 has none.

---

## Appendix E. The digital gallery

### E.1 Flip-flop with asynchronous reset (SC-25, option 3 for E.1)

The Purpose reads: **"A register of any `Repr` type with an active-low asynchronous reset."** The model no longer needs `Default`:

```rust
module Dff<T: Repr>(in clk: Bit, in rst_n: Bit, in d: Bit<T>, out q: Bit<T> = reset) {
    reset: T;
}

digital<T> for Dff<T> {
    on clk.rise() || rst_n.fall() {
        if !rst_n {
            q <- reset;
        } else {
            q <- d;
        }
    }
}
```

*Replaces* the header `module Dff<T: Repr + Default>(... out q: Bit<T>)`: the bound `Default` goes and the port `q` takes the param `reset` as its initial value (T1 row 10: a `param`-stage initial value; T2: the first commit of the
drive), so the register starts at the value it is reset to and `Dff::<u8>(clk, rst_n, d, q) { reset: 9 }` and a `bool` register are legal. [TEXT-01; SC-25]

The walkthrough row "Drives" reads: "`Dff` holds the one drive of `q`, written by commits (§5.2). `q` has the initial value `reset`, committed at `(0, 0)` (T2), so `T` needs no `Default`." The row "Reset low from the start" gains: "the first commit
of `reset` is a change, so `q.changed()` fires at `(0, 0)`." The other rows are unchanged. [SC-25]

Note on the header: the initial value of `q` is read from the param `reset`, which the body declares. A port's initial value is a `param`-stage value like any (T1 row 10); where the header sees a param declared in the body is
a rule of §8.1 that the Part III draft states (T7). If §8.1 does not let a header read a body param, the draft reads `reset: T` as a param of the header's generic list instead. *(open: confirmed at the review, T21)*

### E.2 Latches, E.4 or wherever `Delay` stands, E.6 `Slice` (SC-25, option 1 for the other three)

The three models keep their bound `T: Repr + Default`, and the sentence that said "any `Repr` type" is corrected where it stands:

- the Purpose of `DLatch` (E.2): "A level-sensitive latch of any `Repr` type **that has a `Default`**…";
- the Purpose of `Delay`: "A delay line of `N` clock edges of a type with a `Default`…";
- the Purpose of `Slice` (E.6): "One pipeline stage of a valid/ready stream of a payload with a `Default`. It registers…".

and one line is added under each model's table:

| Aspect | Trace |
| --- | --- |
| A `u8`, a `bool` | `bool`, the integers and the floats have no `Default` (§3.3.4), so `T = u8` is `E0187` here (the bound is not satisfied). A model that needs one has a type with a `Default`: `Option<u8>` (starting at `None`) or `Logic<8>` (starting at `Z`). The register of a plain `u8` or `bool` is `Dff` (E.1), which takes its first value as a param. |

[TEXT-01; SC-25]

The row of the walkthrough that said "which is why `T` is bound by `Default`" stays in `DLatch`, `Delay` and `Slice`, where the statement is true; it is removed from `Dff`.

---

## Appendix F. The mixed gallery

### F.3 DRAM array with a swappable cell: the `analog` block of `Dram1T1C` (SC-23)

F.3 uses `Dram1T1C` (§8.4), which the specification declares (`cs`, `ron`, `rleak`, `sn`) and never gave a behavior. With the declaration alone the storage node floats and the operating point fails
(`E0503`, a singular Jacobian). F.3 states the behavior the walkthrough traces, as the cell F.3 needs, and §8.4 and the gallery fixture carry the same block:

```rust
/// The analog behavior of the cell of §8.4: an access resistor to the storage capacitor, which leaks to ground.
analog for Dram1T1C {
    i(c.bl, sn) +> if c.wl { v(c.bl, sn) / ron } else { 0.0 };   // the access branch: ron when the word line is high, open when low
    i(sn) +> ddt(cs * v(sn)) + v(sn) / rleak;                    // the storage capacitor and its leak, to gnd
}
```

> **Resolution.** *(new)* The source model of §8.4 declares `Dram1T1C` with no `analog` block, so F.3's trace (the access switch, the leak, the charge sharing) described a behavior that no text of the specification gave. The block above is the behavior
> the trace states; the module declaration of §8.4 is unchanged. [SC-23, PROOF-02 AC 2]

The walkthrough rows keep their text; two now follow from the block: "Operating point. Word lines low: the access branch has `g = 0` (the `else` arm contributes no flow); each `sn` reaches `gnd` through `rleak`, held at 0 V by
its `= value` and its leak (§16)" and "`Dc`: solvable, every node has a resistive path (`rleak`, `roff`)", which is now true. The charge-sharing time constant is `ron · cs · cbl / (cs + cbl)`, about 0.1 ns (the gallery's number, 0.116 ns, is what the model gives).
[SC-23]

**Cross-part**: §8.4 (Part III draft, T7) gets the same `analog for Dram1T1C` block after the module's declaration, and the fixture `crates/piperine-language/tests/fixtures/gallery/Dram1T1C.msl` gains it (phase 11).
The user confirmed the body as the intended model (open question 13, answer (a), 2026-12-11).

### F.5 Charge sharing through an ideal switch: which step reads the closing (SC-22)

*Replaces* the paragraph after the first walkthrough table ("At that instant the step that arrives at `t` reads `close` (§15.2). It is a TR-BDF2 step (Appendix C.2). …") and the row "No solve of its own" of the second table, which disagreed with the first table and with §15.2.

The first table's last row is as it stands: "`close` rises at `(t, 0)` | The commit applies after the step to `t` is solved; the first step after `t` reads `close`: a jump (§15.2)." The paragraph that follows reads:

> At that instant the step that arrives at `t` is an ordinary step on the left value: nothing has moved and it reads no change. **The first step after `t` reads `close`** (§15.2). It is a restart, so its trapezoidal stage runs as backward Euler with no previous
> derivative (§15.2.6, Appendix C.2). Its stage equations start from the charges at `t`, 1 pC on `a` and 0 on `b`. With `i` the switch flow at the end of the stage and `k > 0` that stage's weight on the new charge, its node rows are:

| Row | Equation | Source |
| --- | --- | --- |
| node `a` | `k · 1p · (v(a) − 1) + i = 0` | `ddt` as the stage discretizes it, from the charge at `t` |
| node `b` | `k · 3p · (v(b) − 0) − i = 0` | the same |
| switch | `v(a) − v(b) = 0` | the constraint that forces the jump |

The second table's row "No solve of its own" reads: "The change has no solve at an unchanged `t`; **the first step after `t` is the solve that reads it** (§15.2)." The other rows ("The step", "Conservation", "Restart", "Afterwards", `Dc`, `Ac`, `Noise`, "Gradients")
are unchanged: the equations and the result, `v(a) = v(b) = 0.25 V`, were right; the step the text attributed them to was not. The row "Restart" reads "The step to `t` is an ordinary step, tested for truncation error; the step after it reads the change…", which was already the rule. [TEXT-01; SC-22]

---

## Appendix I. The SPICE model library: what is not provided (scope)

Appendix I is normative and is the catalogue of record of `std::spice`; it says what the library holds and, as scope, what it does not. A new section, after the last namespace, states the rows decided as excluded by design
(D6 and D7 of the library's scope, §4.9 of the gaps list); each moves from `GAPS.md` to here. [spec.md, "none, excluded by design"; PROOF-04; D6, D7]

### I.17 Not provided *(new)*

Devices and code models of ngspice-47 that `std::spice` does not write, each by name. **There is no follow-up planned for any of them and no owner**: they are out of the language's scope, not deferred. A design that needs
a behavior of the second kind writes the module (MSL expresses the same blocks); one that needs the first kind reaches an external simulator by `extern "cosim"` (§8.5).

**Devices (D6): 6, not provided.** A CIDER device solves drift-diffusion on a mesh and is a solver, not a compact model; `ndev` is a socket to an external simulator, which MSL reaches with `extern "cosim"`.

| Name | Kind | What it is |
| --- | --- | --- |
| `numd` | device | 1D numerical junction diode (CIDER) |
| `numd2` | device | 2D numerical junction diode (CIDER) |
| `nbjt` | device | 1D numerical bipolar transistor (CIDER) |
| `nbjt2` | device | 2D numerical bipolar transistor (CIDER) |
| `numos` | device | 2D numerical MOS transistor (CIDER) |
| `ndev` | device | socket to an external device simulator |

**XSPICE code models (D7): 81, not provided.** A behavioural block library, not device physics; MSL writes the same blocks as modules.

| Family | Code models |
| --- | --- |
| analog (24) | `astate`, `climit`, `d_dt`, `delay`, `divide`, `filesource`, `gain`, `hyst`, `ilimit`, `int`, `limit`, `mult`, `multi_input_pwl`, `oneshot`, `ota`, `pwl`, `pwlts`, `sine`, `slew`, `square`, `summer`, `s_xfer`, `triangle`, `xfer` |
| digital (32) | `adc_bridge`, `bidi_bridge`, `dac_bridge`, `d_and`, `d_buffer`, `d_cosim`, `d_dff`, `d_dlatch`, `d_fdiv`, `d_genlut`, `d_inverter`, `d_jkff`, `d_lut`, `d_nand`, `d_nor`, `d_open_c`, `d_open_e`, `d_or`, `d_osc`, `d_process`, `d_pulldown`, `d_pullup`, `d_pwm`, `d_ram`, `d_source`, `d_srff`, `d_srlatch`, `d_state`, `d_tff`, `d_tristate`, `d_xnor`, `d_xor` |
| spice2poly (1) | `spice2poly` |
| table (2) | `table2d`, `table3d` |
| tlines (5) | `cpline`, `cpmlin`, `mlin`, `msopen`, `tline` |
| xtradev (13) | `aswitch`, `capacitoric`, `cmeter`, `core`, `inductoric`, `lcouple`, `lmeter`, `memristor`, `potentiometer`, `pswitch`, `seegen`, `sidiode`, `zener` |
| xtraevt (4) | `d_to_real`, `real_delay`, `real_gain`, `real_to_v` |

[D6, D7; PROOF-04 AC 1]

**Landing note.** Appendix I is generated by `spice::skeleton::appendix_i_is_fresh` (`AppendixI::render`), which fails when the file differs from what the sources generate. The section above is therefore written by the renderer from the page of
record `.specs/features/spice-models/models/excluded.md` (the six devices and the 81 code models, held by `spice::excluded` of `piperine-repository-guards`), not by hand in the file: the task of phase 11 that lands this section changes
the renderer and runs the freshness test with `PIPERINE_WRITE_APPENDIX_I=1` once. The 81 names above are those of `GAPS.md` §4.9 (13 xtradev, 2 table, 32 digital, 24 analog, 5 tlines, 4 xtraevt, 1 spice2poly: 81). [PROOF-04]
