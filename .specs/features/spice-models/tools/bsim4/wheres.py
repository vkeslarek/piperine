import json
# The fatal checks of b4check.c and b4temp.c, each as a `where` (design 3.5 rules 1, 3, 4). A check over one param is
# written on it; a check over several is written on the last of them; the size-dependent checks (they read binned values,
# hence the geometry and the binning params) are one `where` on the last param of the module, `vbdr_max`.
W = {}
def add(name, msl, page):
    W[name] = {"msl": msl, "page": page}

add("m", "m.unwrap_or(1.0) > 0.0", "`m > 0` when given (`b4check.c` 255: fatal)")
add("nf", "nf >= 1.0", "`nf >= 1` (`b4check.c` 261: fatal)")
add("eot", "eot.unwrap_or(15.0e-10) > 0.0", "`eot > 0` (`b4check.c` 95: fatal)")
add("tempeot", "tempeot > 0.0", "`tempeot > 0` (`b4check.c` 100: fatal)")
add("toxref", "toxref > 0.0", "`toxref > 0` (`b4check.c` 132: fatal)")
add("epsrgate", "epsrgate >= 0.0", "`epsrgate >= 0` (`b4check.c` 105: fatal)")
add("epsrsub", "epsrsub >= 0.0", "`epsrsub >= 0` (`b4check.c` 110: fatal)")
add("easub", "easub >= 0.0", "`easub >= 0` (`b4check.c` 115: fatal)")
add("ni0sub", "ni0sub > 0.0", "`ni0sub > 0` (`b4check.c` 120: fatal)")
add("pditsl", "pditsl >= 0.0", "`pditsl >= 0` (`b4check.c` 313: fatal)")
add("ngcon", "ngcon >= 1.0", "`ngcon >= 1` (`b4check.c` 286: fatal)")
for n, line in (("vtss", 369), ("vtssws", 381), ("vtsswgs", 393)):
    add(n, f"{n} >= 0.0", f"`{n} >= 0` (`b4check.c` {line}: fatal)")
for n, s, line in (("vtsd", "vtss", 375), ("vtsswd", "vtssws", 387), ("vtsswgd", "vtsswgs", 399)):
    add(n, f"{n}.unwrap_or({s}) >= 0.0", f"`{n} >= 0`, left out `{s}` (`b4check.c` {line}: fatal)")
add("rbsby0", "paramchk != 1 || (rbps0.unwrap_or(50.0) > 0.0 && rbpd0.unwrap_or(50.0) > 0.0 && rbpbx0 > 0.0 && rbpby0 > 0.0 && rbdbx0.unwrap_or(100.0) > 0.0 && rbdby0.unwrap_or(100.0) > 0.0 && rbsbx0.unwrap_or(100.0) > 0.0 && rbsby0.unwrap_or(100.0) > 0.0)",
    "with `paramchk` 1, `rbps0`, `rbpd0`, `rbpbx0`, `rbpby0`, `rbdbx0`, `rbdby0`, `rbsbx0`, `rbsby0` are positive (`b4check.c` 640-679: fatal); written on `rbsby0`, the last of them")
add("vbdr_max", 'bsim4_size_checks_pass(Bsim4SizeCheck { geometry: Bsim4Geometry { l, w, nf, xl, xw, lint, ll, lw, lwl, lln, lwn, wint, wl, ww, wwl, wln, wwn, dlc: dlc.unwrap_or(lint), llc: llc.unwrap_or(ll), lwc: lwc.unwrap_or(lw), lwlc: lwlc.unwrap_or(lwl), dwc: dwc.unwrap_or(wint), wlc: wlc.unwrap_or(wl), wwc: wwc.unwrap_or(ww), wwlc: wwlc.unwrap_or(wwl), dwj: dwj.unwrap_or(dwc.unwrap_or(wint)), binunit }, oxide: oxide_thicknesses(toxe, toxp, dtox, toxm, eot, epsrox, mtrlmod, mtrlcompatmod), sa, sb, sd: sd.unwrap_or(2.0 * dmcg), saref, sbref, xgl, lintnoi, igcmod, igbmod, mtrlmod, tnom, ni0sub, bg0sub, tbgasub, tbgbsub, epsrox, ndep, ndep_bin: Bin { base: 0.0, length: lndep, width: wndep, area: pndep }, gamma1, gamma1_bin: Bin { base: 0.0, length: lgamma1, width: wgamma1, area: pgamma1 }, phin: Bin { base: phin, length: lphin, width: wphin, area: pphin }, nsub: Bin { base: nsub.unwrap_or(6.0e16), length: lnsub, width: wnsub, area: pnsub }, ngate: Bin { base: ngate, length: lngate, width: wngate, area: pngate }, xj: Bin { base: xj, length: lxj, width: wxj, area: pxj }, dvt1: Bin { base: dvt1, length: ldvt1, width: wdvt1, area: pdvt1 }, dvt1w: Bin { base: dvt1w, length: ldvt1w, width: wdvt1w, area: pdvt1w }, w0: Bin { base: w0, length: lw0, width: ww0, area: pw0 }, drout: Bin { base: drout, length: ldrout, width: wdrout, area: pdrout }, b1: Bin { base: b1, length: lb1, width: wb1, area: pb1 }, delta: Bin { base: delta, length: ldelta, width: wdelta, area: pdelta }, pclm: Bin { base: pclm, length: lpclm, width: wpclm, area: ppclm }, fprout: Bin { base: fprout, length: lfprout, width: wfprout, area: pfprout }, pdits: Bin { base: pdits, length: lpdits, width: wpdits, area: ppdits }, nigbinv: Bin { base: nigbinv, length: lnigbinv, width: wnigbinv, area: pnigbinv }, nigbacc: Bin { base: nigbacc, length: lnigbacc, width: wnigbacc, area: pnigbacc }, nigc: Bin { base: nigc, length: lnigc, width: wnigc, area: pnigc }, poxedge: Bin { base: poxedge, length: lpoxedge, width: wpoxedge, area: ppoxedge }, clc: Bin { base: clc, length: lclc, width: wclc, area: pclc }, lpe0: Bin { base: lpe0, length: llpe0, width: wlpe0, area: plpe0 }, lpeb: Bin { base: lpeb, length: llpeb, width: wlpeb, area: plpeb }, dsub: Bin { base: dsub.unwrap_or(drout), length: ldsub, width: wdsub, area: pdsub }, pigcd: Bin { base: pigcd.unwrap_or(1.0), length: lpigcd, width: wpigcd, area: ppigcd } })',
    'the fatal checks that read the size of the instance, one `where` on the last param of the module (design 3.5 rule 3) through `bsim4_size_checks_pass`: the effective length and widths positive and `phi` positive (`b4temp.c` 476-520, 1315); `l + xl > xgl`; `saref`, `sbref` positive when the stress terms apply; the effective `toxe`, `toxp`, `toxm` and `eot` positive (after the defaulting of `b4temp.c` 123-160); and the binned `lpe0 >= -leff`, `lpeb >= -leff`, `lintnoi <= leff / 2`, `ndep`, `nsub`, `xj`, `pclm` positive, `0 <= ngate <= 1e25`, `dvt1`, `dvt1w`, `dsub`, `drout`, `delta`, `fprout`, `pdits`, `clc` not negative, `w0` and `b1` not `-weff`, and under `igbmod` `nigbinv`, `nigbacc`, under `igcmod` `nigc`, `poxedge`, `pigcd` positive (`b4check.c` 85-370: fatal)')
json.dump(W, open(__file__.rsplit('/', 1)[0] + '/wheres.json', 'w'), indent=1)
