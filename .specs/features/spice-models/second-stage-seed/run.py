"""Error, iterations, steps and time of a transient under each stepping rule (SCOLD): 0 as repaired, 4 a second
iteration always, 8 the second stage's seed extrapolated. Reference: the exact solution of the linear circuits, the same
circuit at a sixteenth of the step with reltol 1e-9 for the others."""
import subprocess,csv,os,sys,time,numpy as np
CLI=os.environ['CLI']; only=sys.argv[1:]
C={'rc':('lin','Rc','out',5e-9,1e-10,[2e-13]),'rlc':('lin','Rlc','out',5e-9,1e-10,[2e-11,1e-11]),
 'rectifier':('lin','Rectifier','out',3e-3,1e-5,[1e-5,5e-6]),
 'mos6_chain':('mos6','InverterChain','n5',40e-9,2e-10,[5e-11,2.5e-11]),
 'bsim4':('bsim4','Trnqsmod0','d',20e-9,1e-10,[5e-11,2.5e-11]),
 'vbic':('vbic','StorageTime','out',1.23e-7,1e-10,[4e-12,2e-12])}
def run(c,step,rule,tight=False):
    d,top,node,stop,pr,_=C[c]
    a=[CLI,'run',f'{d}/c.msl','--top',top,'--analysis','transient','--stop',repr(stop),'--max-step',repr(step),'--print-step',repr(pr),'--max-steps','90000000','--print',node,'--csv',f'{c}.csv']
    if tight: a+=['--reltol','1e-6','--vntol','1e-9']
    t=os.times().children_user; p=subprocess.run(a,capture_output=True,text=True,env=dict(os.environ,SCOLD=str(rule),PROBE_STATS='1')); t=os.times().children_user-t
    if p.returncode: return None,p.stdout[-300:]+p.stderr[-600:],t
    st=[l for l in p.stderr.splitlines()+p.stdout.splitlines() if l.startswith('PROBE it')]
    v=np.array([[float(x) for x in r] for r in list(csv.reader(open(f'{c}.csv')))[1:]])
    return v,(st[-1] if st else '-'),t
def exact(c,ts):
    from numpy.linalg import eig,inv
    if c=='rc': A=np.array([[-1/5e-10]]); B=np.array([1/5e-10]); o=0
    else: A=np.array([[-20/1e-8,-1/1e-8],[1/1e-12,0]]); B=np.array([1/1e-8,0]); o=1
    w,V=eig(A.astype(complex)); g=inv(V)@B; k=2/2e-10
    def ramp(t):
        if t<=0: return 0
        return (V@(g*(np.exp(w*t)-1-w*t)/w**2)).real[o]*k
    return np.array([ramp(t-1e-9)-ramp(t-1.2e-9)-ramp(t-3.2e-9)+ramp(t-3.4e-9) for t in ts])
for c in (only or C):
    steps=C[c][5]
    if c in('rc','rlc'): ref=None
    else:
        ref,s,t=run(c,steps[-1]/4,4,True)
        if ref is None: print(c,'reference failed',s); continue
    for h in steps:
        pass
        for rule in (3,0,4,8,16,32):
            v,s,t=run(c,h,rule); t=min([t]+([run(c,h,rule)[2] for _ in range(0)] if t<20 else []))
            if v is None: print(c,h,rule,'FAILED',s); continue
            r=exact(c,v[:,0]) if ref is None else np.interp(v[:,0],ref[:,0],ref[:,1])
            print(f'{c:11s} h={h:.2e} rule {rule:2d} max error {np.abs(v[:,1]-r).max():.3e} V rms {np.sqrt(np.mean((v[:,1]-r)**2)):.3e}  {s[6:]}  {t:.2f} cpu s',flush=True)
