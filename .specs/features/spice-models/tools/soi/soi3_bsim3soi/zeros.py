import sys
from params import module_params
from cards import card, NG
def is_binned(q, names):
    d=q['doc']
    return q['name'][0] in 'lwp' and (d.startswith('Length dependence') or d.startswith('Width dependence') or d.startswith('Cross-term dependence'))
out={}
for file,module,sub,nm,pm in [('bsim3_soi_pd.msl','Bsim3SoiPd','bsim3soipd','nmospd.mod','pmospd.mod'),('bsim3_soi_fd.msl','Bsim3SoiFd','bsim3soifd','nmosfd.mod','pmosfd.mod'),('bsim3_soi_dd.msl','Bsim3SoiDd','bsim3soidd','nmosdd.mod','pmosdd.mod')]:
    ps=module_params(file,module)
    n=dict(card(NG+sub+'/'+nm))
    for q in ps:
        if is_binned(q, None): continue
        nm_=q['name'].rstrip('_')
        dflt=q['default']
        zero = dflt in (None,'None') or (dflt not in ('true','false') and not dflt.startswith('Mosfet') and float(dflt.replace('_',''))==0.0)
        incard = nm_ in n and (dflt in (None,'None') or float(n[nm_])!=float(dflt))
        if zero and not incard:
            out.setdefault(q['name'],[]).append(sub[-2:]+':'+q['type']+':'+(q['where'] or '')+':'+q['doc'][:60])
for k,v in sorted(out.items()): print(k, v)
