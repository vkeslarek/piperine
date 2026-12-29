import sys
from params import module_params
from cards import card, NG
file, module, sub, nm, pm = sys.argv[1:6]
ps=module_params(file, module)
n=dict(card(NG+sub+'/'+nm)); p=dict(card(NG+sub+'/'+pm))
print('card keys not params:', [k for k in list(n)+list(p) if k not in {q['name'].rstrip('_') for q in ps}])
binned=[q for q in ps if q['name'][0] in 'lwp' and q['name'][1:].rstrip('_') in {r['name'].rstrip('_') for r in ps}]
print('binned', len(binned))
bn={q['name'] for q in binned}
rest=[q for q in ps if q['name'] not in bn and q['name'].rstrip('_') not in n]
for q in rest: print(q['name'], q['type'], q['default'], q['where'] or '', '|', q['doc'][:70])
