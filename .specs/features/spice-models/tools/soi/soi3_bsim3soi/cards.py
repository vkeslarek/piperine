import os
import re
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only
NG = NGSPICE + '/tests/'
def card(path):
    pairs=[]
    for line in open(path):
        if not line.startswith('+'): continue
        body=line[1:].replace('RTH0 94    = .006','RTH0 = .006')
        for k,v in re.findall(r'(\w+)\s*=\s*([-+.\deE]+)', body):
            pairs.append((k.lower(), v))
    return pairs
