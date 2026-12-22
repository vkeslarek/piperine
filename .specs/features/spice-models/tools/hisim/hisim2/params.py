"""Reads the params of the public module Hisim2 from the library source (crates/piperine-language/std/spice/hisim/hisim2.msl)."""
import re, os
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only
ROOT = os.path.join(REPO, 'crates/piperine-language/std/spice/hisim')
PARAM = re.compile(r'^    ([a-z_][a-z0-9_]*): ([^=;]+?)(?: = (.+?))?(?: where .*)?;$')
MODULE = 'Hisim2'


def read():
    """[(msl name, type, default text or None, ngspice name or None)] in declaration order."""
    lines = open(f'{ROOT}/hisim2.msl').read().split('\n')
    start = next(i for i, l in enumerate(lines) if l.startswith(f'pub module {MODULE}('))
    start = next(i for i in range(start, len(lines)) if lines[i] == '{')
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
            raise SystemExit(f'unparsed param line: {l}')
        doc = ''
    return params


if __name__ == '__main__':
    import collections
    p = read()
    print(len(p))
    print('renamed', [x for x in p if x[3] != x[0]])
    print(collections.Counter(x[1] for x in p))
