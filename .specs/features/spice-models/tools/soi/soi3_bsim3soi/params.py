import os
import re, sys, json
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only
ROOT=REPO + '/crates/piperine-language/std/spice/soi/'
def module_params(file, module):
    text=open(ROOT+file).read()
    start=text.index('pub module %s(' % module)
    body=text[start:]
    body=body[body.index('{')+1:]
    out=[]
    doc=''
    for line in body.split('\n'):
        s=line.strip()
        if s.startswith('///'):
            doc+=s[3:].strip()+' '; continue
        if s.startswith('signal') or s.startswith('let ') or s=='}': break
        m=re.match(r'([a-z_0-9]+)\s*:\s*([^=;]+?)\s*(?:=\s*(.+?))?\s*(?:where (.+?))?;$', s)
        if m:
            out.append(dict(name=m.group(1), type=m.group(2).strip(), default=(m.group(3) or None), where=m.group(4), doc=doc.strip()))
        doc=''
    return out
if __name__=='__main__':
    ps=module_params(sys.argv[1], sys.argv[2])
    for p in ps: print(p['name'], '|', p['type'], '|', p['default'], '|', p['where'] or '', '|', p['doc'][:90])
    print(len(ps), file=sys.stderr)
