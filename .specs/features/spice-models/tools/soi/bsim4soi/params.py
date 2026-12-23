"""Reads the params of the public Bsim4Soi modules from the library source."""
import re, os
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only
SRC = os.path.join(REPO, 'crates/piperine-language/std/spice/soi/bsim4_soi.msl')
MODULES = ['Bsim4Soi','Bsim4SoiBodyContact','Bsim4SoiBodyNode','Bsim4SoiSelfHeating','Bsim4SoiBodyContactSelfHeating','Bsim4SoiBodyNodeSelfHeating']
PARAM = re.compile(r'^    ([a-z_][a-z0-9_]*): ([^=;]+?)(?: = (.+?))?(?: where .*)?;$')
def read():
    lines = open(SRC).read().split('\n')
    out = {}
    for mod in MODULES:
        start = next(i for i,l in enumerate(lines) if l.startswith(f'pub module {mod}('))
        params = []; doc = ''
        for l in lines[start+1:]:
            if l.startswith('    ///'): doc = l; continue
            if l.startswith('    signal') or l.startswith('    let ') or l.startswith('}'): break
            m = PARAM.match(l)
            if m:
                name, ty, default = m.group(1), m.group(2).strip(), m.group(3)
                ng = name
                mm = re.search(r'ngspice: `([a-z0-9_]+)`\.', doc)
                if mm: ng = mm.group(1)
                if name == 'ic': ng = None  # the vector is written by the case's `ic`, not as an instance param
                if name == 'polarity': ng = None
                params.append((name, ty, default.strip() if default else None, ng))
            doc = ''
        out[mod] = params
    return out
if __name__ == '__main__':
    p = read()
    for k,v in p.items(): print(k, len(v))
    names = [ [x[0] for x in v] for v in p.values()]
    print('identical', all(n == names[0] for n in names))
    print([x for x in p['Bsim4Soi'] if x[3] != x[0]])
    import collections
    print(collections.Counter(x[1] for x in p['Bsim4Soi']))
