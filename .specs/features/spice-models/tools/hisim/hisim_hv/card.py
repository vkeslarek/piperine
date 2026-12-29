"""The QA cards of ngspice-47's tests/hisimhv{1,2}: (ngspice name, value text), in the card's order."""
import re, os
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only
def card(gen, pol):
    path = os.path.join(NGSPICE, f'tests/hisimhv{gen}/nmos/parameters/{pol}Parameters')
    out = []
    for line in open(path):
        mm = re.match(r'\s*(\w+)\s*=\s*\(\s*([^)\s]+)\s*\)', line)
        if mm: out.append((mm.group(1).lower(), mm.group(2)))
    return out
