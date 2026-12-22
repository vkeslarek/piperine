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
add("dtox", "electrical_oxide_thickness(toxe, toxp, dtox, mtrlmod) > 0.0 && physical_oxide_thickness(toxe, toxp, dtox, mtrlmod) > 0.0 && toxm.unwrap_or(electrical_oxide_thickness(toxe, toxp, dtox, mtrlmod)) > 0.0",
    "the effective `toxe`, `toxp` and `toxm` (after the defaulting of `b4set.c` and `b4temp.c` 113-140) are positive (`b4check.c` 85, 90, 126: fatal); written on `dtox`, the last of the four")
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
add("vbdr_max", "bsim4_size_checks_pass(Bsim4SizeCheck { l, w, nf, sa, sb, sd, xl, xw, xgl, lint, ll, lw, lwl, lln, lwn, wint, wl, ww, wwl, wln, wwn, dlc, llc, lwc, lwlc, dwc, wlc, wwc, wwlc, dwj, binunit, saref, sbref, lintnoi, igcmod, igbmod, lpe0: [lpe0, llpe0, wlpe0, plpe0], lpeb: [lpeb, llpeb, wlpeb, plpeb], ndep: ndep, ndep_binning: [lndep, wndep, pndep], gamma1: gamma1, gamma1_binning: [lgamma1, wgamma1, pgamma1], phin: [phin, lphin, wphin, pphin], nsub: [nsub, lnsub, wnsub, pnsub], ngate: [ngate, lngate, wngate, pngate], xj: [xj, lxj, wxj, pxj], dvt1: [dvt1, ldvt1, wdvt1, pdvt1], dvt1w: [dvt1w, ldvt1w, wdvt1w, pdvt1w], w0: [w0, lw0, ww0, pw0], dsub: dsub, dsub_binning: [ldsub, wdsub, pdsub], drout: [drout, ldrout, wdrout, pdrout], b1: [b1, lb1, wb1, pb1], delta: [delta, ldelta, wdelta, pdelta], pclm: [pclm, lpclm, wpclm, ppclm], fprout: [fprout, lfprout, wfprout, pfprout], pdits: [pdits, lpdits, wpdits, ppdits], nigbinv: [nigbinv, lnigbinv, wnigbinv, pnigbinv], nigbacc: [nigbacc, lnigbacc, wnigbacc, pnigbacc], nigc: [nigc, lnigc, wnigc, pnigc], poxedge: [poxedge, lpoxedge, wpoxedge, ppoxedge], pigcd: [pigcd, lpigcd, wpigcd, ppigcd], clc: [clc, lclc, wclc, pclc], toxe, toxp, dtox, mtrlmod, tnom, ni0sub, bg0sub, tbgasub, tbgbsub, epsrox, epsrsub })",
    "the size-dependent checks of `b4temp.c` (the effective length and widths positive, 436-480) and of `b4check.c` (`l + xl > xgl`; `saref`, `sbref` positive when `sa`, `sb` are; the binned `lpe0 >= -leff`, `lpeb >= -leff`, `lintnoi <= leff / 2`, `ndep`, `phi`, `nsub`, `xj`, `pclm` positive, `0 <= ngate <= 1e25`, `dvt1`, `dvt1w`, `dsub`, `drout`, `delta`, `fprout`, `pdits`, `clc` not negative, `w0` and `b1` not `-weff`, and, under `igbmod`, `igcmod`, `nigbinv`, `nigbacc`, `nigc`, `poxedge`, `pigcd` positive: fatal), one `where` on the last param of the module (design 3.5 rule 3) through `bsim4_size_checks_pass`")
json.dump(W, open(__file__.rsplit('/', 1)[0] + '/wheres.json', 'w'), indent=1)
