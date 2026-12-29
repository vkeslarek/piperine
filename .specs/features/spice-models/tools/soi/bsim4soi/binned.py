from params import read
EXCLUDE = {'ll','lw','wl','ww','lln','wln','lwl','wwl','lwlc','wwlc'}
def binned_bases():
    p = read()['Bsim4Soi']; names = {x[0] for x in p}
    out = {}
    for name, ty, default, ng in p:
        if name in EXCLUDE or name[0] not in 'lwp' or len(name) < 2: continue
        base = name[1:].rstrip('_')
        if base in names: out[name] = base
        elif base + '_' in names: out[name] = base + '_'
    return out
if __name__ == '__main__':
    b = binned_bases(); print(len(b))
