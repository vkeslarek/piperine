#!/usr/bin/env python3
"""Writes binned.json: the 160 size-dependent parameters of BSIM4 (`b4temp.c`: `pParam->X = model->X + model->lX * Inv_L
+ model->wX * Inv_W + model->pX * Inv_LW`), each as (pParam field, model field, [ngspice names of X, lX, wX, pX])."""
import json, re, sys
from pathlib import Path
DEVICES = Path(sys.argv[1] if len(sys.argv) > 1 else "/var/tmp/ngspice-47-src/src/spicelib/devices") / "bsim4"
text = re.sub(r"/\*.*?\*/", "", (DEVICES / "b4temp.c").read_text(), flags=re.S)
blocks = re.findall(r"pParam->BSIM4(\w+)\s*=\s*model->BSIM4(\w+)((?:\s*\+\s*model->BSIM4\w+\s*\*\s*Inv_\w+)+)\s*;", text)
mpar = re.sub(r"/\*.*?\*/", "", (DEVICES / "b4mpar.c").read_text(), flags=re.S)
table = (DEVICES / "b4.c").read_text()
names = {}
for match in re.finditer(r'IOP\w*\(\s*"([^"]+)"\s*,\s*(\w+)', table):
    names.setdefault(match.group(2), match.group(1))
fields = {}
for match in re.finditer(r"case\s+(\w+)\s*:\s*\n\s*mod->BSIM4(\w+)\s*=", mpar):
    fields.setdefault(match.group(2), match.group(1))
out = []
for field, base, rest in blocks:
    terms = re.findall(r"model->BSIM4(\w+)\s*\*\s*(Inv_\w+)", rest)
    out.append((field, base, [names[fields[x]] for x in [base] + [t[0] for t in terms]]))
(Path(__file__).resolve().parent / "binned.json").write_text(json.dumps(out))
print(len(out))
