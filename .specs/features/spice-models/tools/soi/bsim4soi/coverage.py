"""The gate of parity/spice/gates.rs (every_matrix_of_the_tree_sets_the_params_of_its_modules_up_to_its_ceiling), restated."""
import os, sys, glob
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from params import read, MODULES
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only
OUT = os.path.join(REPO, 'crates/piperine-parity/tests/spice/soi/bsim4_soi')
def strip(text):
    return '\n'.join(line.split('//')[0] for line in text.split('\n'))
def values_of(text, name):
    values = []; rest = text; key = f'{name}:'
    while True:
        at = rest.find(key)
        if at < 0: break
        value = rest[at + len(key):]
        depth = 0; end = len(value)
        for i, c in enumerate(value):
            if c in '([{': depth += 1
            elif c in ')]': depth -= 1
            elif c == '}':
                depth -= 1
                if depth < 0: end = i; break
            elif c == ',' and depth == 0: end = i; break
        values.append(value[:end].strip()); rest = value[end:]
    return values
texts = [strip(open(p).read()) for p in glob.glob(f'{OUT}/*.msl') if not p.endswith('/devices.msl')]
mods = read()
params = [p for m in MODULES for p in mods[m]]
uncovered = [p[0] for p in params if not any(f'{p[0]}:' in t or f'{p[0]} :' in t for t in texts)]
defaulted = []
for p in mods['Bsim4Soi']:
    if p[2] is None: continue
    vals = [v for t in texts for v in values_of(t, p[0])]
    if vals and all(v == p[2] for v in vals): defaulted.append(p[0])
# the honest list: params set to a value != default by no twin (Option: set at all)
def honest(p):
    for t in texts:
        for v in values_of(t, p[0]):
            if p[2] is None: return True
            if v != p[2]:
                try:
                    if float(v.replace('Some(','').rstrip(')')) != float(p[2]): return True
                except ValueError: return True
    return False
not_honest = [p[0] for p in mods['Bsim4Soi'] if not honest(p)]
print('ceiling (gate count over the six modules):', len(uncovered), '=', len(uncovered)//6, 'x 6')
print('uncovered:', sorted(set(uncovered)))
print('defaulted_only:', defaulted)
print('no non-default value (exact, incl substring hits):', not_honest)
