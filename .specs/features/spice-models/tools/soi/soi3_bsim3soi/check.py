import re, os, glob
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *['..'] * 6))  # the repository root
NGSPICE = os.environ.get('NGSPICE_SOURCE', os.path.expanduser('~/Git/ngspice-47'))  # ngspice-47's source tree, read only
STD=REPO + '/crates/piperine-language/std/spice/'
ports={}
for f in glob.glob(STD+'**/*.msl', recursive=True):
    for m in re.finditer(r'pub module (\w+)(?:<[^>]*>)?\(([^)]*)\)', open(f).read()):
        ports[m.group(1)]=len([p for p in m.group(2).split(',') if p.strip()])
ports.update({'Source':2,'Resistor':2,'NoisyResistor':2})
bad=0
for d in ['soi3','bsim3_soi_pd','bsim3_soi_fd','bsim3_soi_dd']:
    for f in glob.glob(REPO + '/crates/piperine-parity/tests/spice/soi/%s/*.msl' % d):
        if f.endswith('devices.msl'): continue
        t=open(f).read()
        local=dict(ports)
        for m in re.finditer(r'alias (\w+) = (\w+) \{', t): local[m.group(1)]=ports[m.group(2)]
        for m in re.finditer(r'^module (\w+)\(([^)]*)\)', t, re.M): local[m.group(1)]=len([p for p in m.group(2).split(',') if p.strip()])
        # scopes: per module body
        for mod in re.finditer(r'^module (\w+)\(([^)]*)\) \{\n(.*?)^\}', t, re.M|re.S):
            names={'gnd'} | {p.split(':')[0].strip() for p in mod.group(2).split(',') if p.strip()}
            names |= set(re.findall(r'signal (\w+):', mod.group(3)))
            for inst in re.finditer(r'let (\w+) = (\w+)(?: \{.*?\})?\(([^)]*)\)', mod.group(3)):
                args=[a.strip() for a in inst.group(3).split(',')]
                if inst.group(2) not in local: print(f, 'unknown', inst.group(2)); bad+=1; continue
                if len(args)!=local[inst.group(2)]: print(f, inst.group(1), inst.group(2), len(args), local[inst.group(2)]); bad+=1
                for a in args:
                    if a not in names: print(f,'undeclared',a); bad+=1
            for inst in re.finditer(r'let (\w+) = VoltageSource\(([^)]*)\)', mod.group(3)):
                for a in inst.group(2).split(','):
                    if a.strip() not in names: print(f,'undeclared',a); bad+=1
print('bad', bad)
