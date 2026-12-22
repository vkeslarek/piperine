"""The values a twin sets a HiSIM_HV param to when it moves it from its default (ngspice names).

A param with a non-zero default and no row here moves to 1.1 times its base (the QA card's value, else the default).
A param whose default is zero or left out needs a row: the value is chosen from the equation that reads it
(hsmhveval.c, hsmhvtemp.c, hsmhv2eval.c, ...) so that its term is a few percent of the term it modifies.
"""

VALUES = {
    # saturation velocity, lateral diffusion, overlap and drift lengths
    'vmaxt1': 0.1, 'vmaxt2': 0.01, 'xld': 5e-9, 'xwdld': 5e-9, 'lover': 1.6e-6, 'lovers': 0.5e-6, 'rdov11': 0.1,
    'rdict2': 0.5, 'rdslp1': 0.5, 'ldrift2': 2e-6, 'ldrift1s': 0.5e-6, 'ldrift2s': 1.5e-6, 'ldrift': 1.2e-6,
    'subld1': 0.05, 'subld2': 1e5, 'subld1l': 0.5, 'xpdv': 1e5, 'xpvdth': 1.0, 'xpvdthg': 0.1,
    'ddltslp': 0.1, 'novers': 1e17,
    # geometry offsets: each about 10 nm at L = 5 um, W = 50 um (LG, WG in um; WL = 250 um^2)
    'xwd': 5e-9, 'xwdc': 1e-8, 'xl': 1e-8, 'xw': 1e-8, 'll': 5e-12, 'lld': 1e-7, 'lln': 1.0, 'wl': 5e-11, 'wld': 1e-7,
    'wln': 1.0, 'wl1': 2.5e-6, 'wl2': 2.5,
    # Qy, resistances
    'xqy': 2e-8, 'xqy1': 1e-9, 'rs': 2e-3, 'rsh': 10.0, 'rshg': 10.0, 'rd': 0.01,
    # threshold, short channel, pocket, poly depletion
    'lp': 1.5e-8, 'nsubp0': 5.0, 'scp1': 1.0, 'scp2': 0.1, 'scp3': 1e-9, 'sc1': 1.0, 'sc2': 0.1, 'sc3': 1e-7, 'sc4': 0.1,
    # ninvdt1, ninvdt2: 1 + ninvdt1 (T - Tnom) + ninvdt2 (T^2 - Tnom^2) (hsmhvtemp_eval.h 116) stays positive at -50 C (about
    # 0.88); qme1 inside the range checks of hsmhvset.c 1343 ([0, 3e-7]) and hsmhv2set.c 1581 ([0, 1e-9])
    'pgd1': 0.01, 'pgd4': 0.5, 'ndepl': 0.5, 'ninvd': 0.1, 'ninvdw': 5.0, 'ninvdt1': 1e-3, 'ninvdt2': 1e-6,
    'wvth0': 0.5, 'wfc': 1e-11, 'nsubcw': 5.0, 'qme1': 1e-10, 'qme2': 1.0, 'qme3': 1e-10, 'scp21': 0.1, 'scp22': 0.1,
    'bs1': 0.01, 'pthrou': 0.01, 'vfbc': -1.0, 'nsubc': 3e17, 'nsubp': 1e18,
    # mobility
    'mueph1': 20000.0, 'muephw': 5.0, 'muephl': 0.5, 'muephs': 25.0, 'vtmp': 0.5, 'muesrl': 0.5, 'muesrw': 5.0,
    'muesr1': 6e14, 'bb': 2.0,
    # impact ionization and the substrate current
    'svgsl': 5e-5, 'svgsw': 5.0, 'slgl': 1e-6, 'ibpc1': 1e4, 'ibpc2': 0.1, 'ibpc1l': 0.1,
    # STI
    'wsti': 1e-5, 'wstil': 0.1, 'wstiw': 0.5, 'scsti1': 0.1, 'scsti2': 0.1, 'vthsti': 0.1, 'vdsti': 0.01,
    'muesti1': 1e-6, 'muesti2': 0.1, 'nsubpsti1': 2e-6, 'nsubpsti2': 1e-6,
    # overlap and junction capacitances, junction currents
    'cgso': 1e-10, 'cgdo': 1e-10, 'cgbo': 1e-11, 'js0sw': 1e-10, 'cvbk': 0.1, 'xti2': 0.5, 'cisb': 0.01, 'cvb': 0.1,
    'ctemp': 0.5, 'cisbk': 1e-12, 'divx': 0.1, 'tcjbd': 1e-3, 'tcjbs': 1e-3, 'tcjbdsw': 1e-3, 'tcjbssw': 1e-3,
    'tcjbdswg': 1e-3, 'tcjbsswg': 1e-3, 'cvdsover': 0.2, 'qovadd': 1e-4,
    # CLM, overshoot
    'clm6': 0.02, 'vovers': 10.0, 'voversp': 1.0,
    # GIDL, gate current
    'gidl4': 0.1, 'egig': 0.01, 'igtemp2': 0.01, 'igtemp3': 0.01, 'cit': 1e-8, 'fn1': 50.0, 'fn3': 0.01,
    'glkb3': 0.1, 'svbsl': 0.1, 'pzadd0': 0.01,
    # drift resistance
    'rdvg11': 0.5, 'rdvb': 0.05, 'rd20': 0.1, 'rd22': 0.01, 'rd22d': 0.5, 'rd24': 0.1, 'rd25': 0.5, 'rdvdl': 0.05,
    'rdvds': 1.0, 'rd23l': 0.1, 'rd23s': 0.1, 'rds': 1.0, 'rdtemp1': 5e-5, 'rdtemp2': 1e-7, 'rdvdtemp1': 1e-4,
    'rdvdtemp2': 1e-7, 'rd26': 0.3,
    # self-heating
    'rthtemp1': 0.01, 'rthtemp2': 1e-4, 'prattemp1': 0.01, 'prattemp2': 1e-4, 'rth0w': 2.0, 'rth0nf': 0.5,
    'rth0r': 0.1, 'dlyov': 1e-10,
    # HiSIM_HV 2: punch-through and drain-induced leakage, the drift model, the depletion-mode device
    'ptl': 1e-3, 'pt2': 0.1, 'pt4': 0.01, 'gdl': 1e-3, 'gdlp': 0.5, 'gdld': 1e-7,
    'rdrmuetmp': 0.5, 'rdrvtmp': 0.5, 'rdrcx': 0.1, 'rdrdl1': 1e-7, 'rdrdl2': 1e-7, 'rdrvmaxw': 1.02, 'rdrvmaxl': 1.02,
    'rdrmuel': 1.02, 'rdrbbtmp': 0.01, 'gdsleak': 1e-9, 'vgsmin': -50.0,
    'depmue1': 100.0, 'depmueback1': 50.0, 'depeta': 0.1, 'depvtmp': 0.5,
    # the instance
    'ad': 2.5e-11, 'as': 2.5e-11, 'pd': 1e-5, 'ps': 1e-5, 'dtemp': 5.0, 'xgw': 1e-6, 'xgl': 1e-7, 'sa': 1e-6,
    'sb': 2e-6, 'sd': 1e-6, 'nsubcdfm': 1e17, 'm': 2.0, 'ngcon': 2.0, 'nrd': 2.0, 'nrs': 1.5, 'nf': 2.0,
    # the model's geometry range (warnings only) and the safe-operating-area limits (warnings only), set wide
    'lmin': 1e-7, 'lmax': 1e-3, 'wmin': 1e-7, 'wmax': 1e-2,
    'vgs_max': 100.0, 'vgd_max': 100.0, 'vgb_max': 100.0, 'vds_max': 100.0, 'vbs_max': 100.0, 'vbd_max': 100.0,
    'vgsr_max': 100.0, 'vgdr_max': 100.0, 'vgbr_max': 100.0, 'vbsr_max': 100.0, 'vbdr_max': 100.0,
    # diagnostics and selectors that change no converged value
    'info': 1, 'show': 1, 'coiprv': 0, 'copprv': 0, 'coerrrep': 0, 'isbreak': 2e-12, 'rwell': 2e3,
    'noise': 0, 'coovlps': 1,
}
