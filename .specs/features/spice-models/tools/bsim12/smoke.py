import sys
sys.path.insert(0, '.')
from twins import *
level = int(sys.argv[1])
GEOMETRY = {'l': 10e-6, 'w': 50e-6, 'ad': 100e-12, 'as': 100e-12, 'pd': 40e-6, 'ps': 40e-6}
cases = [
    Case(level, 'smoke', 'smoke_nmos', f'an n-channel BSIM{level} transistor of ngspice-47\'s test card, l = 10 um and w = 50 um, its drain through 1 kOhm from 5 V and its gate at 3 V', 'op', ['v(d)'], 'DC_VOLTAGE',
         [('V', 'vsupply', ['vdd', '0'], 5.0), ('R', 'rd', ['vdd', 'd'], 1000.0), ('V', 'vg', ['g', '0'], 3.0), ('M', 'm1', ['d', 'g', '0', '0'], ('test_nmos', dict(GEOMETRY)))],
         '.op', {'test_nmos': ('nmos', {})}),
    Case(level, 'smoke', 'smoke_pmos', f'a p-channel BSIM{level} transistor of the same card, l = 10 um and w = 50 um, its drain through 1 kOhm from -5 V and its gate at -3 V', 'op', ['v(d)'], 'DC_VOLTAGE',
         [('V', 'vsupply', ['vdd', '0'], -5.0), ('R', 'rd', ['vdd', 'd'], 1000.0), ('V', 'vg', ['g', '0'], -3.0), ('M', 'm1', ['d', 'g', '0', '0'], ('test_pmos', dict(GEOMETRY)))],
         '.op', {'test_pmos': ('pmos', {})}),
]
for c in cases:
    write(c)
header = f'# The parity matrix of the BSIM{level} transistor (design §6.2): the library\'s Bsim{level} against ngspice-47\'s level {3+level}\n# with the card of ngspice\'s `tests/bsim{level}/test.cir`. The smoke twins of T9{5+level}, one operating point per polarity.\n'
open(f'{ROOT}/bsim{level}/matrix.toml', 'w').write('\n'.join(matrix(cases, level, header)))
