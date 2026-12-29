import re, os
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only
def card(pol):
    f=os.path.join(NGSPICE, f'tests/bsimsoi/{pol}/parameters/{pol}Parameters')
    out=[]
    for line in open(f):
        mm=re.match(r'\+\s*(\w+)\s*=\s*\(([^)]*)\)',line)
        if mm: out.append((mm.group(1).lower(),mm.group(2).strip()))
    return out
