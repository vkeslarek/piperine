#!/usr/bin/env python3
"""Writes, from a BSIM4 section of models/bsim.md, (1) the param block of the MSL module and (2) the rows of the
interface page. Usage: params.py <models/bsim.md> <device key> <out.msl> <out.md>"""
import re, sys, json
sys.path.insert(0, __file__.rsplit('/', 1)[0])
from units import table

UNITS = table()
mapfile, device, out_msl, out_md = sys.argv[1:5]
BINNED = json.load(open(__file__.rsplit('/', 1)[0] + '/binned.json'))
BINNED_BASE = {names[0] for _, _, names in BINNED}
BINNED_ALL = {name: names[0] for _, _, names in BINNED for name in names}

def rows_of(device):
    rows, sec, inside = [], None, False
    for line in open(mapfile):
        h = re.match(r'^## `([^`]+)`:', line)
        if h:
            inside = h.group(1) == device
            sec = None
            continue
        if not inside:
            continue
        if line.startswith('**Instance parameters'): sec = 'instance'
        elif line.startswith('**Model parameters'): sec = 'model'
        m = re.match(r'^\| `([^`]+)` \| `([^`]+)` \| ([^|]+) \| ([^|]*) \| ([^|]+) \| ([^|]*) \|$', line.strip())
        if m and sec and m.group(1) != 'MSL name':
            rows.append(dict(table=sec, msl=m.group(1).strip(), ng=m.group(2).strip(), typ=m.group(3).strip(),
                             default=m.group(4).strip().strip('`'), given=m.group(5).strip(), meaning=m.group(6).strip()))
    return rows

EXCLUDED = {'version': 'level-version', 'ic': 'ic-vector'}
# the given-ness reads of the map that select nothing in MSL: the instance copy of a model value (one param, design 3.2
# rule 3), or a flag only the binning selection reads
PLAIN = {'rbdb': '50.0', 'rbsb': '50.0', 'rbpb': '50.0', 'rbps': '50.0', 'rbpd': '50.0', 'xgw': '0.0', 'ngcon': '1.0'}
PLAIN_INT = {'rgeomod': 0, 'trnqsmod': 0, 'acnqsmod': 0, 'rbodymod': 0, 'rgatemod': 0, 'geomod': 0, 'wnflag': 0}

def number(text):
    if re.fullmatch(r'[-+]?(\d+\.?\d*|\.\d+)([eE][-+]?\d+)?', text):
        shown = repr(float(text))
        shown = shown.replace('e+', 'e'); return re.sub(r'e(-?)0+(\d)', r'e\1\2', shown)
    return None

def unit_of(ng):
    if ng in UNITS: return UNITS[ng]
    base = BINNED_ALL.get(ng)
    if base is not None and ng != base:
        u = UNITS.get(base)
        if u is None: return None
        suffix = 'µm^2' if ng[0] == 'p' else 'µm'
        return suffix if u == '—' else f'{u} {suffix}'
    return None

def declare(row):
    ng, typ = row['ng'], row['typ']
    name = 'as_' if ng == 'as' else row['msl']
    if typ == 'flag':
        return name, 'bool', 'false', 'flag'
    if ng == 'tnom':
        return name, 'f64', '27.0', "computed (ngspice: the run's nominal temperature, design 3.4 rule 6)"
    if ng == 'dtemp':
        return name, 'f64', '0.0', 'default'
    if ng == 'm' and row['table'] == 'instance':
        return name, 'Option<f64>', None, 'option: left out, `multiplicity()`, else 1 (design 3.7 rule 4)'
    if ng in PLAIN:
        return name, 'f64', PLAIN[ng], 'default (one param for the instance and the model value, design 3.2 rule 3)'
    if ng in PLAIN_INT:
        return name, 'i32', str(PLAIN_INT[ng]), 'default (one param for the instance and the model value, design 3.2 rule 3)'
    if typ == 'integer':
        shown = number(row['default'])
        if shown is not None and row['given'] == 'default':
            return name, 'i32', str(int(float(shown))), 'default'
        return name, 'Option<i32>', None, 'option'
    shown = number(row['default'])
    if row['given'] == 'default' and shown is not None:
        return name, 'f64', shown, 'default'
    if row['given'] == 'computed default':
        return name, 'Option<f64>', None, f"computed: left out, `{row['default']}` (`b4set.c`, `b4temp.c`)" if row['default'] not in ('', '—') else 'computed'
    if row['given'] == 'given-ness read':
        d = f"; left out, `{row['default']}`" if row['default'] not in ('', '—') else ''
        return name, 'Option<f64>', None, f"option: the setup or the temperature update reads whether it is given{d}"
    return name, 'Option<f64>', None, 'option (resolved by hand: see Decisions taken)'

def meaning(row):
    text = row['meaning'].strip() or "No description in ngspice's table; the quantity the load function reads under this name"
    text = text[0].upper() + text[1:]
    return text if text.endswith('.') else text + '.'

WHERES = json.load(open(__file__.rsplit('/', 1)[0] + '/wheres.json'))

def removed_of(device):
    removed, sec, inside = {'instance': set(), 'model': set()}, None, False
    for line in open(mapfile):
        h = re.match(r'^## `([^`]+)`:', line)
        if h:
            inside = h.group(1) == device
            continue
        if not inside:
            continue
        if line.startswith('**Instance parameters'): sec = 'instance'
        elif line.startswith('**Model parameters'): sec = 'model'
        m = re.match(r'^Parameters of `bsim4` that `[^`]+` does not have \(\d+\): (.*)$', line.strip())
        if m and sec:
            removed[sec] |= set(re.findall(r'`([^`]+)`', m.group(1)))
    return removed

def effective_rows(device):
    if device == 'bsim4':
        return rows_of('bsim4')
    base, diff, removed = rows_of('bsim4'), rows_of(device), removed_of(device)
    changed = {(r['table'], r['ng']): r for r in diff}
    out = []
    for r in base:
        if r['ng'] in removed[r['table']]:
            continue
        out.append(changed.pop((r['table'], r['ng']), r))
    out.extend(changed.values())
    return out

def main():
    rows = effective_rows(device)
    seen, params, page, excluded = set(), [], [], []
    for row in rows:
        if row['ng'] in EXCLUDED:
            excluded.append((row['ng'], EXCLUDED[row['ng']]))
            continue
        name, typ, default, given = declare(row)
        if name in seen:
            continue
        seen.add(name)
        unit = unit_of(row['ng'])
        assert unit is not None, row['ng']
        where = WHERES.get(name)
        doc = meaning(row).rstrip('.')
        if unit != '—': doc += f' [{unit}]'
        doc += '.'
        if name != row['ng']: doc += f" ngspice: `{row['ng']}`."
        decl = f'{name}: {typ}' + (f' = {default}' if default is not None else '') + (f' where {where["msl"]}' if where else '') + ';'
        params.append(f'    /// {doc}\n    {decl}')
        tshow = f'`{typ} = {default}`' if default is not None else f'`{typ}`'
        page.append(f"| `{name}` | `{row['ng']}` | {tshow} | {unit} | {meaning(row)} | {given} | {where['page'] if where else 'none'} |")
    open(out_msl, 'w').write('\n'.join(params) + '\n')
    open(out_md, 'w').write('\n'.join(page) + '\n')
    print(len(params), 'params', excluded)

main()
