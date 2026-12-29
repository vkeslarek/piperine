"""The values a twin sets a HiSIM 2 param to when it moves it from its default (ngspice names).

A param with a non-zero base and no row here moves to 1.1 times its base (the QA card's value, else the default).
A param whose base is zero or left out needs a row. The QA values of `tests/hisim/nmos/qaSpec` are taken where a test sets
the param (nsubpfac, nsubpdlt, vfbcl, vfbclp, gidl6, gidl7, wsti, the nsubpsti/nsubcsti sets, web, wec, the WPE densities,
sca, scb, scc, nsubcdfm, gdld, pt4p, rshg, ngcon); the others are chosen from the equation that reads them (hsm2set.c,
hsm2temp.c, hsm2eval.c, hsm2eval_dep.h) so that their term is a few percent of the term it modifies.
"""

VALUES = {
    # the QA values
    'nsubpfac': 0.6, 'nsubpdlt': 0.001, 'vfbcl': 0.8, 'vfbclp': 1.2, 'gidl6': -1.0, 'gidl7': 1.05, 'wsti': 1e-5,
    'nsubpsti1': 2e-6, 'nsubpsti2': 1e-6, 'nsubpsti3': 1.5, 'nsubcsti1': 2e-6, 'nsubcsti2': 1e-6, 'nsubcsti3': 1.4,
    'web': -1200.0, 'wec': -1200.0, 'nsubcwpe': 1e-16, 'nsubpwpe': 1e16, 'npextwpe': 1e16,
    'sca': 0.4244122, 'scb': 2.561023e-09, 'scc': 3.215142e-18, 'nsubcdfm': 1e17, 'gdld': 1e-3, 'pt4p': 0.1, 'rshg': 10.0,
    'ngcon': 0.1,
    # geometry offsets: each about 1 to 5 nm at L = 100 nm, W = 10 um (dL = xld + ll / (Lgate + lld)^lln)
    'xwd': 5e-9, 'xl': 5e-9, 'xw': 2e-9, 'll': 1e-16, 'lld': 1e-8, 'lln': 1.0, 'wl': 1e-14, 'wld': 1e-7, 'wln': 1.0,
    # charges
    'xqy1': 1e-15, 'cgbo': 1e-11, 'cgso': 2e-10, 'cgdo': 2e-10, 'vfbover': -0.2,
    # resistances
    'rs': 1e-4, 'rd': 1e-4, 'rsh': 10.0,
    # threshold, short channel, pocket, poly depletion, quantum effects
    'nsubpw': 1e-3, 'scp2': 0.1, 'scp3': 5e-8, 'sc2': 0.1, 'sc4': 0.1, 'pgd1': 0.01, 'ndepw': 0.1, 'ninvd': 0.1,
    'ninvdl': 0.1, 'wvth0': 0.01, 'npextw': 0.01, 'scp22': 0.1, 'qme1': 1e-10, 'qme3': 1e-10, 'sc3vbs': -1.0,
    'nsubcw2': -0.01, 'bs1': 0.03,
    # mobility
    'muepld': 1e-6, 'muepwd': 1e-6, 'muesrw': -5e-6, 'muephw2': -0.01, 'muecb0lp': 0.1, 'muecb1lp': 0.1, 'mueplp2': 1.1,
    # impact ionization and the substrate current
    'svbsl': 0.1, 'svgsl': 0.1, 'svgsw': 0.1, 'slgl': 1e-9, 'ibpc1': 1e4, 'ibpc2': 0.1,
    # STI
    'wstil': 0.1, 'wstiw': 0.1, 'scsti1': 0.1, 'scsti2': 0.1, 'vthsti': 0.1, 'vdsti': 0.1, 'muesti1': 1e-6, 'muesti2': 0.1,
    # junctions
    'js0sw': 1e-10, 'tcjbd': 1e-3, 'tcjbs': 1e-3, 'tcjbdsw': 1e-3, 'tcjbssw': 1e-3, 'tcjbdswg': 1e-3, 'tcjbsswg': 1e-3,
    'xti2': 0.5, 'cisb': 0.01, 'cvb': 0.1, 'ctemp': 0.5, 'cisbk': 1e-12, 'cvbk': 0.1, 'divx': 0.1,
    # GIDL, gate current
    'glkb3': 0.1, 'egig': 0.01, 'igtemp3': 0.01,
    # noise
    'cit': 1e-8, 'nftrp': 1e10, 'nfalp': 1e-19,
    # punch-through and drain-induced leakage
    'pt2': 0.1, 'pt4': 0.01, 'ptp': 3.85,
    # the depletion-mode device (ndepm and tndep inside the RANGERESET bounds of hsm2set.c 775-776)
    'ndepml': 0.1, 'depleakl': 0.1, 'depeta': 0.1, 'depmue0l': 0.1, 'depmue1': 100.0, 'depmue1l': 0.1,
    'depmueback0l': 0.1, 'depmueback1': 50.0, 'depmueback1l': 0.1, 'depvmaxl': 0.1, 'depvdsef1l': 0.1, 'depvdsef2l': 0.1,
    # the instance
    'ad': 1e-12, 'as': 1e-12, 'pd': 4e-6, 'ps': 4e-6, 'dtemp': 5.0, 'temp': 75.0, 'xgw': 1e-7, 'xgl': 1e-8, 'sa': 1e-6,
    'sb': 2e-6, 'sd': 1e-6, 'm': 2.0, 'nrd': 2.0, 'nrs': 1.5, 'nf': 2.0,
    # the model's geometry range (warnings only), the safe-operating-area limits (an event only), the bypass tolerance
    'lmin': 1e-8, 'lmax': 1e-3, 'wmin': 1e-8, 'wmax': 1e-2, 'byptol': 1e-3,
    'vgs_max': 100.0, 'vgd_max': 100.0, 'vgb_max': 100.0, 'vds_max': 100.0, 'vbs_max': 100.0, 'vbd_max': 100.0,
    'vgsr_max': 100.0, 'vgdr_max': 100.0, 'vgbr_max': 100.0, 'vbsr_max': 100.0, 'vbdr_max': 100.0,
    # diagnostics and selectors that change no converged value
    'info': 1, 'show': 1, 'coiprv': 0, 'copprv': 0, 'coerrrep': 0, 'noise': 0,
}
