"""Reads the params of the public HiSIM_HV modules (HisimHv1*, HisimHv2*) from the library source."""
import re, os
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only
ROOT = os.path.join(REPO, 'crates/piperine-language/std/spice/hisim')
PARAM = re.compile(r'^    ([a-z_][a-z0-9_]*): ([^=;]+?)(?: = (.+?))?(?: where .*)?;$')
def modules(gen):
    base = f'HisimHv{gen}'
    return [base, base + 'Substrate', base + 'SelfHeating', base + 'SubstrateSelfHeating']
def read(gen):
    lines = open(f'{ROOT}/hisim_hv{gen}.msl').read().split('\n')
    out = {}
    for mod in modules(gen):
        start = next(i for i, l in enumerate(lines) if l.startswith(f'pub module {mod}('))
        params = []; doc = ''
        for l in lines[start + 1:]:
            if l.startswith('    ///'):
                doc += l; continue
            if l.startswith('    signal') or l.startswith('    let ') or l.startswith('}'):
                break
            m = PARAM.match(l)
            if m:
                name, ty, default = m.group(1), m.group(2).strip(), m.group(3)
                ng = name
                mm = re.search(r'ngspice: `([a-z0-9_]+)`', doc)
                if mm: ng = mm.group(1)
                if name == 'as_': ng = 'as'
                if name.startswith('icv') or name == 'polarity': ng = None
                params.append((name, ty, default.strip() if default else None, ng))
            elif l.strip():
                raise SystemExit(f'unparsed param line in {mod}: {l}')
            doc = ''
        out[mod] = params
    return out
if __name__ == '__main__':
    import collections
    for gen in (1, 2):
        p = read(gen)
        for k, v in p.items(): print(k, len(v))
        names = [[x[0] for x in v] for v in p.values()]
        print('identical names', all(n == names[0] for n in names))
        print('renamed', [x for x in p[modules(gen)[0]] if x[3] != x[0]])
        print(collections.Counter(x[1] for x in p[modules(gen)[0]]))
