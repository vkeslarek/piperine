"""The gate of parity/spice/gates.rs (every_matrix_of_the_tree_sets_the_params_of_its_modules_up_to_its_ceiling), restated
for the Hisim2 matrix, plus the stricter check: a param set to a value other than its default by name, word-exact."""
import os, re, sys, glob
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from params import read
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only
OUT = os.path.join(REPO, 'crates/piperine-parity/tests/spice/hisim/hisim2')


def strip(text):
    return '\n'.join(line.split('//')[0] for line in text.split('\n'))


def values_of(text, name, exact=False):
    values = []; rest = text; key = f'{name}:'
    while True:
        at = rest.find(key) if not exact else (lambda m: m.start() if m else -1)(re.search(rf'(?<![a-z0-9_]){re.escape(key)}', rest))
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
params = read()
uncovered = [p[0] for p in params if not any(f'{p[0]}:' in t or f'{p[0]} :' in t for t in texts)]
defaulted = sorted({p[0] for p in params if p[2] is not None and (lambda vals: vals and all(v == p[2] for v in vals))([v for t in texts for v in values_of(t, p[0])])})


def honest(p):
    for t in texts:
        for v in values_of(t, p[0], exact=True):
            if p[2] is None: return True
            if v != p[2]:
                try:
                    if float(v.replace('Some(', '').rstrip(')')) != float(p[2]): return True
                except ValueError: return True
    return False


not_honest = [p[0] for p in params if not honest(p)]
print('hisim2: twins', len(texts), '; gate count:', len(uncovered))
print('uncovered:', sorted(set(uncovered)))
print('defaulted_only:', defaulted)
print('no non-default value (word-exact):', not_honest)
