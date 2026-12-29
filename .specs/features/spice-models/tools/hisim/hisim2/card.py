"""The QA cards of ngspice-47's tests/hisim: (ngspice name, value text), in the card's order."""
import re, os
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only


def card(pol):
    path = os.path.join(NGSPICE, f'tests/hisim/{pol}/parameters/{pol}Parameters')
    out = []
    for line in open(path):
        mm = re.match(r'\s*\+?\s*(\w+)\s*=\s*\(\s*([^)\s]+)\s*\)', line)
        if mm: out.append((mm.group(1).lower(), mm.group(2)))
    return out
