# The cells of the matrices: spice-models

The matrices under `crates/piperine-parity/tests/spice` hold **6,456 cells** in 63 files (counted 2026-12-23 on `sm-op-twins`; 6,205 on
`sm-merge` before it, and 6,191 in the plans while the lanes were being merged).
6,320 cells have a twin, and the twins are 5,986 cases, since a case may serve several analyses; 136 have none. Every cell without a twin
writes its `reason` in its `matrix.toml`; the full text is there. The groups, and each cell by its condition and analysis:

| Group | Cells |
| --- | --- |
| ngspice-47 is wrong, unstable or less exact than the bound | 88 |
| ngspice-47 has nothing to compare | 41 |
| Path only | 6 |
| The language has no such analysis | 1 |
| Total | 136 |

The 38 cells of reported quantities, the 4 that waited for `Mos1`, the source stepping and a swept source, and 8 of the 9 the walker did not read have
their twins (lane sm-op-twins, written and not yet built): the walker reads the operating-point variables at every analysis that keeps them, the
warnings of the safe operating area as the records of the module (`limits(<instance>)`), a pole-zero run from a current source, and a DC sweep
that carries the state of a switch. The parts of them where ngspice's own number is wrong are cells of the first group below.

## ngspice-47 is wrong, unstable or less exact than the bound (82)

The reason names the lines of ngspice; most are entries of `deviations.md`, and the library is held to a closed form or to the cases beside it.

| Matrix | Condition | Analysis |
| --- | --- | --- |
| bipolar/characteristics | the quasi-saturation of an npn driven deeper by a base step, conducting throughout (vrci > 0): rco, vo, gamma and the ... | `tran` |
| bipolar/characteristics | the reported substrate current is at an operating point | `op` |
| bipolar/characteristics | the safe-operating-area warning of a power derated by rth0 above a given tnom | `op` |
| bipolar/hicum2 | the forward Gummel plot of the full card as a pnp | `dc` |
| bipolar/hicum2 | the reported voltages between the terminals vbe, vbbp, vbc, vce, vsc | `op` |
| bipolar/hicum2 | the reported base and emitter currents ib, ie and the gain betadc with the peripheral diode, the recombination or the tunnelling | `op` |
| bipolar/hicum2 | the reported transit frequency ft | `op` |
| bipolar/hicum2 | the reported gmi, roi and betaac at low injection (the reverse region of reported_reverse) | `op` |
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
| bsim/bsim3 | the reported cgs, cds and cbs of capmod 3 in saturation | `op` |
| bsim/bsim3_v0 | the reported gbs and gbd of a junction above 0.5 V | `op` |
| bsim/bsim3_v1 | the small-signal response with the substrate current (alpha0 above zero) | `ac` |
| bsim/bsim3_v32 | the small-signal gain where the bulk charge factor is clamped, release 3.2, against ngspice 3.2's own matrix | `ac` |
| bsim/bsim3_v32 | the small-signal gain with nqsmod 1 against ngspice's own tconst, the card's elm as written | `ac` |
| hisim/hisim2 | ic with conqs 1 or series resistances, in a transient with uic | `tran` |
| hisim/hisim2 | the admittances from the gate below Vbs = -10.5 V (nmos, m = 1000, vgs = 1.2 V, vds = 1 V, vbs = -11 V, the gate driven ... | `ac` |
| hisim/hisim2 | the induced gate noise with corsrd 1, rd = 1e-3 and rs = 0 (nmos, the output noise at the drain behind 100 Ohm from 1 V, the ... | `noise` |
| hisim/hisim_hv1 | ic with junction areas, conqs 1, series resistances or self-heating, in a transient with uic | `tran` |
| hisim/hisim_hv2 | ic with junction areas, conqs 1, series resistances or self-heating, in a transient with uic | `tran` |
| jfet/jfet2 | the frequency dispersion in inverse mode: the module swaps the gate voltages of the trap and the power as PSids does ... | `ac` |
| line/coupled | ngspice's cpl3_4_line deck: four coupled lines, a pulse into line 1 through 1 kohm, the other ends to ground through 1 kohm ... | `tran` |
| line/coupled | one line of the cpl model, the line of the single_lossy step | `tran` |
| line/coupled | ngspice's cpl_ibm2 deck: a coupled pair, a pulse into line 1 through 50 ohms, line 2 held by 10 ohms, 100 ohm loads | `tran` |
| line/coupled | AC of the coupled lines | `ac` |
| line/coupled | the coupled pair of pair_crosstalk, a 200 MHz sine into line 1, 50 ohm terminations: both ends of both lines | `tran` |
| line/coupled | a coupled pair whose loss couples its modes (R = 0.5 0.1 0.8 ohm/m on unequal lines: the modal R is not diagonal), a pulse ... | `tran` |
| line/coupled | the operating point of a pair whose R has a mutual entry | `op` |
| line/lossless | a shorted end | `tran` |
| line/lossless | a step into the line | `tran` |
| line/lossy | an RLC line started from initial conditions with uic (rlc_initial_conditions: r = 5 ohm/m, 0.2 V and 2 mA at end 1, 0.3 V ... | `tran` |
| line/lossy | the RLC h2 and h3' kernels against ngspice's grid integral | `tran` |
| line/lossy | compactrel, compactabs, steplimit, nosteplimit, truncdontcut, rel and abs, which change only the step ngspice takes | `tran` |
| line/single_lossy | a 50 MHz sine into the lossy line, a 50 ohm load | `tran` |
| line/single_lossy | AC of the line | `ac` |
| line/single_lossy | ngspice's txl1_1_line and txl2_3_line decks with their own pulse, 0 to 5 V with edges of 0.2 ns | `tran` |
| mesfet/hfet1 | the small-signal response of an nhfet in saturation: the gate capacitances and the conductances | `ac` |
| mesfet/hfet1 | the small-signal phase of an nhfet in saturation | `ac` |
| mesfet/hfet1 | the reported ggs and ggd of gatemod 0 | `op` |
| mesfet/hfet1 | the reported gm in the inverse mode | `op` |
| mesfet/hfet2 | the reported gm in the inverse mode | `op` |
| mesfet/mesa | the reported ggs and ggd with the gate leakage ggr | `op` |
| mesfet/mesa | level 2 amplifier through rd, rs, rg, ri and rf: the gate charges (their knee mc) and the output conductance moving to lambdahf ... | `ac` |
| mesfet/mesa | level 2 amplifier through rd, rs, rg, ri and rf: the gate charges (their knee mc) and the output conductance moving to lambdahf ... | `ac` |
| mesfet/mesa | level 3 amplifier with ri and rf: its gate charges and lambdahf around flo | `ac` |
| mesfet/mesa | level 3 amplifier with ri and rf: its gate charges and lambdahf around flo | `ac` |
| mesfet/mesa | level 4 amplifier with ri and rf: its gate charges with cas, cbs and epsi, and lambdahf around flo at the trap temperature ... | `ac` |
| mesfet/mesa | level 4 amplifier with ri and rf: its gate charges with cas, cbs and epsi, and lambdahf around flo at the trap temperature ... | `ac` |
| mesfet/mesa | ngspice's deck tests/mesa/mesa12.cir as written: the gate pulse from -3 V | `tran` |
| mesfet/mesa | ngspice's deck tests/mesa/mesa12.cir as written: the dc sweep of the gate from -2 V | `dc` |
| mosfet/mos1 | the reported gmb under a forward body bias | `op` |
| mosfet/mos2 | the reported gds with xj given | `op` |
| mosfet/mos3 | the reported gm, gds and gmb in saturation with vmax or kappa, and gmb under a forward body bias | `op` |
| mosfet/mos6 | the reported cgd with cgdo different from cgso | `op` |
| mosfet/mos9 | the reported gm, gds and gmb in saturation with vmax or kappa, and gmb under a forward body bias | `op` |
| mosfet/vdmos | the reported gds in the reverse mode with lambda | `op` |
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

## ngspice-47 has nothing to compare (41)

The device has no such param, effect, noise source, name in its table or analysis routine, the netlist reader and not the device does it, or ngspice cannot write the terminals.

| Matrix | Condition | Analysis |
| --- | --- | --- |
| bipolar/characteristics | the reported companion conductances geqcb, gcsub, geqbx | `tran` |
| bsim/bsim1 | a sensitivity analysis | `sens` |
| bsim/bsim2 | a sensitivity analysis | `sens` |
| bsim/bsim3_v0 | the charges and capacitances b3v0ask.c computes (qb, qg, qd, cgg to cbsb, capbd, capbs) | `op` |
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

## The language has no such analysis (1)

MSL has no small-signal distortion analysis, by design (§16.3): distortion is measured from a transient, and the walker holds that route to ngspice's `.four`.

| Matrix | Condition | Analysis |
| --- | --- | --- |
| diode/diodes | disto_diode: the small-signal distortion analysis (.disto) | `distortion` |

## Cells per matrix

| Matrix | Cells | With a twin |
| --- | --- | --- |
| bipolar/characteristics | 44 | 40 |
| bipolar/charges | 12 | 12 |
| bipolar/currents | 26 | 26 |
| bipolar/hicum2 | 89 | 84 |
| bipolar/vbic | 60 | 54 |
| bsim/bsim1 | 45 | 42 |
| bsim/bsim2 | 50 | 46 |
| bsim/bsim3 | 172 | 168 |
| bsim/bsim3_v0 | 71 | 68 |
| bsim/bsim3_v1 | 107 | 105 |
| bsim/bsim3_v32 | 131 | 126 |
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
| jfet/jfet | 40 | 40 |
| jfet/jfet2 | 42 | 41 |
| line/coupled | 12 | 3 |
| line/lossless | 14 | 10 |
| line/lossy | 26 | 21 |
| line/single_lossy | 18 | 13 |
| line/uniform_rc | 16 | 15 |
| mesfet/hfet1 | 38 | 34 |
| mesfet/hfet2 | 31 | 30 |
| mesfet/mesa | 79 | 70 |
| mesfet/mesfet | 27 | 26 |
| mosfet/gate_charging | 2 | 2 |
| mosfet/mos1 | 84 | 82 |
| mosfet/mos2 | 106 | 105 |
| mosfet/mos3 | 89 | 88 |
| mosfet/mos6 | 62 | 57 |
| mosfet/mos9 | 85 | 84 |
| mosfet/vdmos | 52 | 50 |
| passive/capacitor | 13 | 13 |
| passive/inductor | 19 | 19 |
| passive/resistor | 22 | 21 |
| scaffold/analyses | 10 | 10 |
| scaffold/divider | 2 | 1 |
| soi/bsim3_soi_dd | 119 | 114 |
| soi/bsim3_soi_fd | 108 | 101 |
| soi/bsim3_soi_pd | 134 | 131 |
| soi/bsim4_soi | 616 | 609 |
| soi/smoke_bsim3_soi_dd | 16 | 16 |
| soi/smoke_bsim3_soi_fd | 24 | 24 |
| soi/smoke_bsim3_soi_pd | 30 | 28 |
| soi/smoke_bsim4_soi | 72 | 72 |
| soi/smoke_soi3 | 12 | 12 |
| soi/soi3 | 85 | 83 |
| source/behavioral | 15 | 14 |
| source/independent | 11 | 11 |
| source/statistics | 9 | 6 |
| source/waveform | 24 | 22 |
| switch/switches | 24 | 21 |
