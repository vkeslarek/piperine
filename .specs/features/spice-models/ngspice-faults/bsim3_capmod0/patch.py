"""Writes b3v1ld.c and b3v32ld.c with the corrections named by the first argument (`cbdb`, or `chain` for both)."""
import re, sys
mode, src, out = sys.argv[1:]
for tag, folder, file in (('BSIM3v1', 'bsim3v1', 'b3v1ld.c'), ('BSIM3v32', 'bsim3v32', 'b3v32ld.c')):
    text = open(f'{src}/spicelib/devices/{folder}/{file}', encoding='latin-1').read()
    start = text.index(f'else if (model->{tag}capMod == 0)'); end = text.index(f'capMod == 1)', start)
    part = text[start:end]
    if tag == 'BSIM3v1':
        part, count = re.subn(r'(cbdb = -\(here->BSIM3v1cgdb\s*\+ here->BSIM3v1cddb \+ )T11\)', r'\1T10)', part)
        print(tag, 'cbdb', count)
    if mode == 'chain':
        part, first = re.subn(r'dVdsat_dVg = dVgs_eff_dVg / AbulkCV;', 'dVdsat_dVg = 1.0 / AbulkCV;', part)
        part, second = re.subn(rf'T12 = \(-T7 \* dAlphaz_dVg - here->{tag}cdgb\s*- T0 \* dVdsat_dVg\) \* dVgs_eff_dVg;',
                               f'T12 = (-T7 * dAlphaz_dVg - T0 * dVdsat_dVg) * dVgs_eff_dVg - here->{tag}cdgb;', part)
        print(tag, 'chain', first, second)
    open(f'{out}/{file}', 'w', encoding='latin-1').write(text[:start] + part + text[end:])
