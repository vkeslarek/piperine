# The cells of the matrices: spice-models

The matrices under `crates/piperine-parity/tests/spice` hold **6,205 cells** in 63 files (counted 2026-12-23 on `sm-merge`).
The number 6,191, used in the plans while the lanes were being merged, is superseded by it.
6,046 cells have a twin, and the twins are 5,868 cases, since a case may serve several analyses; 159 have none. Every cell without a twin
writes its `reason` in its `matrix.toml`; the full text is there. The groups, and each cell by its condition and analysis:

| Group | Cells |
| --- | --- |
| Reported quantities | 38 |
| Waiting for something that has since arrived | 4 |
| ngspice-47 is wrong, unstable or less exact than the bound | 63 |
| ngspice-47 has nothing to compare | 39 |
| Path only | 6 |
| The walker does not read it | 9 |
| Total | 159 |

## Reported quantities (38)

The reason written is "needs SC3": the host read no operating-point variable when the cell was written. It reads them now (SC22; the SOI matrices compare `@m1[name=device.name]` at an operating point), so **the reason no longer holds and the cell is open**, as SPM-34 has it.

| Matrix | Condition | Analysis |
| --- | --- | --- |
| bipolar/characteristics | the reported voltages vbe and vbc against ngspice's @q1[vbe], @q1[vbc] | `op` |
| bipolar/characteristics | the reported currents and power ic, ib, ie, p against ngspice's @q1[ic], @q1[ib], @q1[ie], @q1[p] | `op` |
| bipolar/characteristics | the reported conductances gm, gpi, gmu, go, gx, gdsub against ngspice's @q1[gm] and the others | `op` |
| bipolar/characteristics | the reported capacitances cpi, cmu, cbx, csub against ngspice's @q1[cpi] and the others | `op` |
| bipolar/characteristics | the reported charges and charge slots qbe, qbc, qbx, qsub, cqbe, cqbc, cqbx, cqsub, cexbc against ngspice's @q1[qbe] and the ... | `tran` |
| bipolar/characteristics | the reported substrate current is, and the companion conductances geqcb, gcsub, geqbx | `op` |
| bipolar/hicum2 | the operating-point variables of hicum2ask.c (gmi, ft, betadc, cpii, cmui, the reported currents and conductances) | `op` |
| bsim/bsim3 | the reported quantities of b3ask.c (id, ibs, ibd, vth, vdsat, gm, gds, gmbs, gbd, gbs, qg, qd, qb, cqg, cqd, cqb, cgg to cbs, ... | `op` |
| bsim/bsim3_v0 | the reported quantities of b3v0ask.c against ngspice's @m1[...] after a plain .op: the 13 that the table of b3v0.c (25-37) ... | `op` |
| bsim/bsim3_v1 | the reported quantities gm, gds, gmbs, vth, vdsat, id, vbs, vgs and vds of b3v1ask.c against ngspice's @m1[...], in the normal ... | `op` |
| bsim/bsim3_v32 | the reported gm, gds and gmbs of an instance with a multiplier, scaled by m as b3v32ask.c 132-143 scales them | `op` |
| jfet/jfet | the reported quantities gm, gds, ggs, ggd, ig, id, igd, is, qgs, qgd, p compared with ngspice's @j1[...] | `op` |
| jfet/jfet2 | the reported quantities (vgs, vgd, ig, id, is, igd, gm, gds, ggs, ggd, qgs, qgd, cqgs, cqgd, p, vtrap, vpave) against ... | `op` |
| mesfet/hfet1 | the reported quantities (vgs, vgd, cg, cd, cgd, gm, gds, ggs, ggd, qgs, cqgs, qgd, cqgd, cs, p) against ngspice's @z1[...] | `op` |
| mesfet/hfet2 | the reported quantities (vgs, vgd, cg, cd, cgd, gm, gds, ggs, ggd, qgs, cqgs, qgd, cqgd, cs, p) against ngspice's @z1[...] | `op` |
| mesfet/mesa | the reported quantities gm, gds, ggs, ggd, cg, cd, cgd, qgs, qgd, cqgs, cqgd, cs and p against ngspice's @z1[...] | `op` |
| mesfet/mesfet | the reported conductances and voltages: gm, gds, ggs, ggd, vgs, vgd | `op` |
| mesfet/mesfet | the reported currents and power: cg, cd, p | `op` |
| mesfet/mesfet | the reported gate-drain current cgd and source current is | `op` |
| mesfet/mesfet | the reported charges and charge currents: qgs, qgd, cqgs, cqgd | `tran` |
| mosfet/mos1 | the derived vto, kp, gamma and phi read back by value against @m1[...] of ngspice | `op` |
| mosfet/mos1 | the reported small-signal quantities gm, gds, gmb, gbd, gbs, cgs, cgd, cgb, cbd, cbs, von and vdsat against ngspice's @m1[...] | `op` |
| mosfet/mos2 | the saturation voltage itself on the grid of the output curves, ngspice's @m1[vdsat] against the operating-point variable vdsat | `dc` |
| mosfet/mos2 | the reported gm at the operating point of the smoke run, against ngspice's @m1[gm] | `op` |
| mosfet/mos2 | the reported gds at the operating point of the smoke run, against ngspice's @m1[gds] | `op` |
| mosfet/mos2 | the reported gmb at the operating point of the smoke run, against ngspice's @m1[gmb] | `op` |
| mosfet/mos2 | the reported cgs at the operating point of the smoke run, against ngspice's @m1[cgs] | `op` |
| mosfet/mos2 | the reported cgd at the operating point of the smoke run, against ngspice's @m1[cgd] | `op` |
| mosfet/mos2 | the reported cgb at the operating point of the smoke run, against ngspice's @m1[cgb] | `op` |
| mosfet/mos2 | the reported cbd at the operating point of the smoke run, against ngspice's @m1[cbd] | `op` |
| mosfet/mos2 | the reported cbs at the operating point of the smoke run, against ngspice's @m1[cbs] | `op` |
| mosfet/mos2 | the reported von at the operating point of the smoke run, against ngspice's @m1[von] | `op` |
| mosfet/mos3 | the saturation voltage vdsat on the grid of the drain and gate sweeps | `dc` |
| mosfet/mos3 | the derived vto, kp, gamma, phi and the small-signal quantities gm, gds, gmb, gbd, gbs, cgs, cgd, cgb, cbd, cbs, von and vdsat ... | `op` |
| mosfet/mos6 | the reported quantities: gm, gds, gmbs, gbd, gbs, cgs, cgd, cgb, cbd, cbs, von, vdsat, id, vgs, vds, vbs | `op` |
| mosfet/mos9 | the saturation voltage vdsat on the grid of the drain and gate sweeps | `dc` |
| mosfet/mos9 | the derived vto, kp, gamma, phi and the small-signal quantities gm, gds, gmb, gbd, gbs, cgs, cgd, cgb, cbd, cbs, von and vdsat ... | `op` |
| mosfet/vdmos | the reported quantities id, ig, vgs, vds, cgd, cds, idio, qdio, von, sourceconductance, drainconductance, gm, gds, cqgs, cqgd, ... | `op` |

## Waiting for something that has since arrived (4)

The decks driven by `Mos1`, the source stepping of a diode circuit, the sweep of a source with a value input (SC11). **Open** as the group above.

| Matrix | Condition | Analysis |
| --- | --- | --- |
| line/lossy | ngspice's ltra1_1_line and ltra2_2_line decks | `tran` |
| line/single_lossy | ngspice's txl1_1_line and txl2_3_line decks | `tran` |
| source/independent | source stepping | `op` |
| source/independent | a swept source | `dc` |

## ngspice-47 is wrong, unstable or less exact than the bound (63)

The reason names the lines of ngspice; most are entries of `deviations.md`, and the library is held to a closed form or to the cases beside it.

| Matrix | Condition | Analysis |
| --- | --- | --- |
| bipolar/characteristics | the quasi-saturation of an npn driven deeper by a base step, conducting throughout (vrci > 0): rco, vo, gamma and the ... | `tran` |
| bipolar/hicum2 | the forward Gummel plot of the full card as a pnp | `dc` |
| bipolar/vbic | a pnp with excess phase (td above zero): the decks of ngspice's tests/vbic diffamp.cir and FG.cir and the smoke twins as ... | `op` |
| bipolar/vbic | ngspice's tests/vbic/noise_scale_test.cir: ngspice's own output and input densities, onoise_spectrum and inoise_spectrum | `noise` |
| bipolar/vbic | the epitaxial charge qco in a transient: an npn switch driven into saturation, where the extrinsic charge Qbcx moves | `tran` |
| bipolar/vbic | the noise of the parasitic transistor and rs: ngspice's own output density, onoise_spectrum | `noise` |
| bipolar/vbic | self-heating in AC below the thermal corner: an npn at a base of 0.8 V and a collector of 3 V, rth = 300 K/W, cth = 1e-9 J/K ... | `ac` |
| bipolar/vbic | the smoke twin of VbicSelfHeating as a pnp: the mirror of smoke_self_heating_npn, the same card as a pnp and the supply ... | `op` |
| bsim/bsim1 | the channel and the flicker noise | `noise` |
| bsim/bsim1 | the circuit of gate_ac with the drain supply at -5 V: the drain and the source exchanged in AC | `ac` |
| bsim/bsim2 | the channel and the flicker noise | `noise` |
| bsim/bsim2 | the circuit of gate_ac with the drain supply at -5 V: the drain and the source exchanged in AC | `ac` |
| bsim/bsim2 | the circuit of gate_ac with the bulk at -1 V: saturation under reverse body bias in AC | `ac` |
| bsim/bsim3 | acnqsmod = 1 with the four terminals driven by one AC source at vgs = vds = 1.8 V: no terminal current | `ac` |
| bsim/bsim3 | the non-quasi-static charge nqsmod = 1 against ngspice's own tconst, the card's elm as written | `tran` |
| bsim/bsim3_v1 | the small-signal response with the substrate current (alpha0 above zero) | `ac` |
| bsim/bsim3_v32 | the small-signal gain where the bulk charge factor is clamped, release 3.2, against ngspice 3.2's own matrix | `ac` |
| bsim/bsim3_v32 | the small-signal gain with nqsmod 1 against ngspice's own tconst, the card's elm as written | `ac` |
| hisim/hisim2 | ic with conqs 1 or series resistances, in a transient with uic | `tran` |
| hisim/hisim2 | the admittances from the gate below Vbs = -10.5 V (nmos, m = 1000, vgs = 1.2 V, vds = 1 V, vbs = -11 V, the gate driven, i(vd) ... | `ac` |
| hisim/hisim2 | the induced gate noise with corsrd 1, rd = 1e-3 and rs = 0 (nmos, the output noise at the drain behind 100 Ohm from 1 V, the ... | `noise` |
| hisim/hisim_hv1 | ic with junction areas, conqs 1, series resistances or self-heating, in a transient with uic | `tran` |
| hisim/hisim_hv2 | ic with junction areas, conqs 1, series resistances or self-heating, in a transient with uic | `tran` |
| jfet/jfet2 | the frequency dispersion in inverse mode: the module swaps the gate voltages of the trap and the power as PSids does; ... | `ac` |
| line/coupled | ngspice's cpl3_4_line deck: four coupled lines, a pulse into line 1 through 1 kohm, the other ends to ground through 1 kohm ... | `tran` |
| line/coupled | one line of the cpl model, the line of the single_lossy step | `tran` |
| line/coupled | ngspice's cpl_ibm2 deck: a coupled pair, a pulse into line 1 through 50 ohms, line 2 held by 10 ohms, 100 ohm loads | `tran` |
| line/coupled | AC of the coupled lines | `ac` |
| line/coupled | the coupled pair of pair_crosstalk, a 200 MHz sine into line 1, 50 ohm terminations: both ends of both lines | `tran` |
| line/coupled | a coupled pair whose loss couples its modes (R = 0.5 0.1 0.8 ohm/m on unequal lines: the modal R is not diagonal), a pulse ... | `tran` |
| line/coupled | the operating point of a pair whose R has a mutual entry | `op` |
| line/lossless | a shorted end | `tran` |
| line/lossless | a step into the line | `tran` |
| line/lossy | an RLC line started from initial conditions with uic (rlc_initial_conditions: r = 5 ohm/m, 0.2 V and 2 mA at end 1, 0.3 V and ... | `tran` |
| line/lossy | the RLC h2 and h3' kernels against ngspice's grid integral | `tran` |
| line/lossy | compactrel, compactabs, steplimit, nosteplimit, truncdontcut, rel and abs, which change only the step ngspice takes | `tran` |
| line/single_lossy | a 50 MHz sine into the lossy line, a 50 ohm load | `tran` |
| line/single_lossy | AC of the line | `ac` |
| mesfet/mesa | level 4 amplifier with ri and rf: its gate charges with cas, cbs and epsi, and lambdahf around flo at the trap temperature tf: ... | `ac` |
| mesfet/mesa | level 4 amplifier with ri and rf: its gate charges with cas, cbs and epsi, and lambdahf around flo at the trap temperature tf: ... | `ac` |
| mesfet/mesa | ngspice's deck tests/mesa/mesa12.cir as written: the gate pulse from -3 V | `tran` |
| mesfet/mesa | ngspice's deck tests/mesa/mesa12.cir as written: the dc sweep of the gate from -2 V | `dc` |
| soi/bsim3_soi_dd | ngspice's tests/bsim3soidd/ring51.cir: the oscillation of the 51-stage ring | `tran` |
| soi/bsim3_soi_dd | the drain sweep of self_heating_contact (n-channel, shmod 1), vds 0 to 3 V in steps of 0.05 V: the drain current i(vd) | `dc` |
| soi/bsim3_soi_dd | the device of pmos_self_heating (p-channel, shmod 1) at vds -3 V and vgs -2 V: the drain current i(vd) | `op` |
| soi/bsim3_soi_dd | two n-channel floating-body devices of one size (the card of full_card_back_gate_transient with wint -5e-7, so weff 11 um ... | `tran` |
| soi/bsim3_soi_fd | the drain sweep of self_heating_contact (n-channel, shmod 1), vds 0 to 3 V in steps of 0.05 V: the drain current i(vd) | `dc` |
| soi/bsim3_soi_fd | the device of pmos_self_heating (p-channel, shmod 1) at vds -3 V and vgs -2 V: the drain current i(vd) | `op` |
| soi/bsim3_soi_fd | the noise of noise_noimod1: the integrated output noise onoise_total | `noise` |
| soi/bsim3_soi_fd | two n-channel floating-body devices of one size (the card of full_card_back_gate_transient with wint -5e-7, so weff 11 um ... | `tran` |
| soi/bsim3_soi_fd | the body contact behind a resistance (rbody or rbsh above 0, bodyMod 1): the device of output_contact_vg10 with rbody 10000 | `dc` |
| soi/bsim3_soi_pd | the drain sweep of self_heating_contact (n-channel, shmod 1), vds 0 to 3 V in steps of 0.05 V: the drain current i(vd) | `dc` |
| soi/bsim3_soi_pd | the device of instance_parameters (m 2, the body tied) at vds 1.5 V and vgs 1.5 V: the contact current i(vp) | `op` |
| soi/bsim3_soi_pd | two n-channel floating-body devices of one size (the card of tests/bsim3soipd/nmospd.mod with wint -5e-7, so weff 11 um ... | `ac` |
| soi/bsim4_soi | rbodymod 1 with the body floating (four terminals) | `dc` |
| soi/bsim4_soi | rbodymod 1 with the body tied, DC: the body current i(vp) | `dc` |
| soi/bsim4_soi | the self-heating of a p-channel device in a transient (nmos_transient_self_heating with every voltage turned) | `tran` |
| soi/bsim4_soi | the initial conditions `ic` in a transient with uic | `tran` |
| source/statistics | the 1/f part of transient_noise, by its spectrum | `tran` |
| source/statistics | the 1/f part of transient_noise at exponent 0.6, by its spectrum | `tran` |
| source/statistics | the 1/f part of transient_noise at exponent 1.5, by its spectrum | `tran` |
| switch/switches | the thermal noise of a closed switch (noise_switch) | `noise` |
| switch/switches | the thermal noise of a closed current-controlled switch (noise_csw) | `noise` |

## ngspice-47 has nothing to compare (39)

The device has no such param, effect, noise source or analysis routine, the netlist reader and not the device does it, or ngspice cannot write the terminals.

| Matrix | Condition | Analysis |
| --- | --- | --- |
| bsim/bsim1 | a sensitivity analysis | `sens` |
| bsim/bsim2 | a sensitivity analysis | `sens` |
| hisim/hisim2 | binned cards selected by geometry (lmin, lmax, wmin, wmax) | `dc` |
| hisim/hisim_hv1 | well-proximity and stress parameters of the BSIM kind | `dc` |
| hisim/hisim_hv1 | binned cards selected by geometry (lmin, lmax, wmin, wmax) | `dc` |
| hisim/hisim_hv2 | well-proximity and stress parameters of the BSIM kind | `dc` |
| hisim/hisim_hv2 | binned cards selected by geometry (lmin, lmax, wmin, wmax) | `dc` |
| line/coupled | three temperatures and a nominal temperature other than 27 C | `op` |
| line/coupled | noise | `noise` |
| line/lossless | three temperatures and a nominal temperature other than 27 C | `op` |
| line/lossless | noise | `noise` |
| line/lossy | three temperatures and a nominal temperature other than 27 C | `op` |
| line/lossy | noise | `noise` |
| line/single_lossy | three temperatures and a nominal temperature other than 27 C | `op` |
| line/single_lossy | noise | `noise` |
| line/uniform_rc | a nominal temperature other than 27 C | `op` |
| mesfet/mesfet | a tnom other than 27 C | `op` |
| mosfet/mos1 | subthreshold conduction | `dc` |
| mosfet/mos6 | the noise of the transistor | `noise` |
| mosfet/mos6 | the overlap and Meyer capacitances in AC at five biases | `ac` |
| mosfet/mos6 | the poles and zeros of a stage | `pz` |
| mosfet/mos6 | the DC sensitivities to the model parameters | `sens` |
| mosfet/vdmos | ngspice's example examples/vdmos/self-heating.sp (IRFP240 with rthk to the ground at the case) | `dc` |
| passive/resistor | a transient | `tran` |
| scaffold/divider | divider | `pz` |
| soi/bsim3_soi_dd | a temperature terminal tied to an outside thermal network | `dc` |
| soi/bsim3_soi_fd | ngspice's tests/bsim3soifd/ring51.cir: the supply sweep | `dc` |
| soi/bsim3_soi_fd | a temperature terminal tied to an outside thermal network | `dc` |
| soi/bsim4_soi | the NQS options in AC and transient | `ac` |
| soi/bsim4_soi | well-proximity parameters | `dc` |
| soi/bsim4_soi | binned cards selected by geometry (lmin, lmax, wmin, wmax) | `dc` |
| soi/smoke_bsim3_soi_pd | nmos, five terminals, rbody and rbsh zero: the body is the contact (the ideal tie) | `op` |
| soi/smoke_bsim3_soi_pd | pmos, five terminals, rbody and rbsh zero: the body is the contact (the ideal tie) | `op` |
| soi/soi3 | an nsoi placed with ngspice's four- or five-node list | `op` |
| soi/soi3 | the back body factor gammab | `dc` |
| source/behavioral | a nominal temperature other than 27 C | `op` |
| source/waveform | two waveforms added | `tran` |
| source/waveform | three temperatures and a nominal temperature other than 27 C | `tran` |
| switch/switches | a nominal temperature other than 27 C | `op` |

## Path only (6)

`off`, `.nodeset` and `ic` outside a transient choose the first Newton iterate; which of several valid operating points is reached is no value of the model (§22.13 rule 12).

| Matrix | Condition | Analysis |
| --- | --- | --- |
| bsim/bsim3 | off on one nmos of a latch of two cross-coupled inverters (w 2u / 4u, l 0.18u, 1.8 V): which of its operating points the run ... | `op` |
| bsim/bsim3_v0 | a latch of two cross-coupled devices with equal loads, the first started off: ngspice-47 gives v(d1) 3.000 V, v(d2) 0.2364 V ... | `op` |
| bsim/bsim3_v1 | off in a latch: two transistors cross-coupled through their gates, each with a 20 kOhm load to 2 V, the first started off | `op` |
| bsim/bsim3_v32 | off on one transistor of a latch of two cross-coupled transistors (10 kOhm loads, 1.8 V): which of its operating points the ... | `op` |
| bsim/bsim3_v32 | off on M1 of the latch together with a .nodeset of the other state | `op` |
| bsim/bsim3_v32 | the initial voltages ic=1.8,0,0 of M1 of the latch in an operating point that is not a transient's | `op` |

## The walker does not read it (9)

Warnings printed as text, a pole-zero run with a current input, `.disto`, a reported value inside a transient, a hysteresis carried from point to point of a DC sweep; the reason names the test or the case that holds the behavior.

| Matrix | Condition | Analysis |
| --- | --- | --- |
| bipolar/characteristics | the safe-operating-area warnings of bjtsoachk.c | `op` |
| bipolar/hicum2 | the safe-operating-area check of vbe_max, vbc_max and vce_max | `op` |
| bipolar/vbic | ngspice's tests/vbic/CEamp.cir: the poles and zeros from the current source I1 to the load | `pz` |
| diode/diodes | disto_diode: the small-signal distortion analysis (.disto) | `distortion` |
| mosfet/vdmos | the safe-operating-area warnings themselves (vgs, vgd, vds, id, idr, pd derated and fixed, te) against ngspice's soa_printf lines | `op` |
| soi/bsim3_soi_dd | ngspice's tests/bsim3soidd/RampVg2.cir: the body potential @m1[vbs] its print line reads | `tran` |
| soi/bsim3_soi_fd | ngspice's tests/bsim3soifd/RampVg2.cir: the body potential @m1[vbs] its print line reads | `tran` |
| soi/bsim3_soi_pd | ngspice's tests/bsim3soipd/RampVg2.cir: the body potential @m1[vbs] its print line reads | `tran` |
| switch/switches | a DC sweep of the control up and down through the band | `dc` |

## Cells per matrix

| Matrix | Cells | With a twin |
| --- | --- | --- |
| bipolar/characteristics | 29 | 21 |
| bipolar/charges | 12 | 12 |
| bipolar/currents | 26 | 26 |
| bipolar/hicum2 | 66 | 63 |
| bipolar/vbic | 60 | 53 |
| bsim/bsim1 | 45 | 42 |
| bsim/bsim2 | 50 | 46 |
| bsim/bsim3 | 156 | 152 |
| bsim/bsim3_v0 | 62 | 60 |
| bsim/bsim3_v1 | 100 | 97 |
| bsim/bsim3_v32 | 119 | 113 |
| bsim/bsim4 | 283 | 283 |
| bsim/bsim4_v5 | 185 | 185 |
| bsim/bsim4_v6 | 200 | 200 |
| bsim/bsim4_v7 | 216 | 216 |
| bsim/smoke | 11 | 11 |
| controlled/linear | 16 | 16 |
| diode/currents | 24 | 24 |
| diode/diodes | 62 | 61 |
| hisim/hisim2 | 867 | 863 |
| hisim/hisim_hv1 | 752 | 749 |
| hisim/hisim_hv2 | 814 | 811 |
| hisim/smoke_hisim2 | 15 | 15 |
| hisim/smoke_hisim_hv1 | 8 | 8 |
| hisim/smoke_hisim_hv2 | 8 | 8 |
| jfet/jfet | 32 | 31 |
| jfet/jfet2 | 34 | 32 |
| line/coupled | 12 | 3 |
| line/lossless | 14 | 10 |
| line/lossy | 25 | 19 |
| line/single_lossy | 16 | 11 |
| line/uniform_rc | 16 | 15 |
| mesfet/hfet1 | 25 | 24 |
| mesfet/hfet2 | 22 | 21 |
| mesfet/mesa | 48 | 43 |
| mesfet/mesfet | 22 | 17 |
| mosfet/gate_charging | 2 | 2 |
| mosfet/mos1 | 70 | 67 |
| mosfet/mos2 | 95 | 85 |
| mosfet/mos3 | 71 | 69 |
| mosfet/mos6 | 47 | 42 |
| mosfet/mos9 | 67 | 65 |
| mosfet/vdmos | 38 | 35 |
| passive/capacitor | 13 | 13 |
| passive/inductor | 19 | 19 |
| passive/resistor | 22 | 21 |
| scaffold/analyses | 10 | 10 |
| scaffold/divider | 2 | 1 |
| soi/bsim3_soi_dd | 119 | 113 |
| soi/bsim3_soi_fd | 108 | 100 |
| soi/bsim3_soi_pd | 134 | 130 |
| soi/bsim4_soi | 616 | 609 |
| soi/smoke_bsim3_soi_dd | 16 | 16 |
| soi/smoke_bsim3_soi_fd | 24 | 24 |
| soi/smoke_bsim3_soi_pd | 30 | 28 |
| soi/smoke_bsim4_soi | 72 | 72 |
| soi/smoke_soi3 | 12 | 12 |
| soi/soi3 | 85 | 83 |
| source/behavioral | 15 | 14 |
| source/independent | 10 | 8 |
| source/statistics | 9 | 6 |
| source/waveform | 24 | 22 |
| switch/switches | 23 | 19 |
