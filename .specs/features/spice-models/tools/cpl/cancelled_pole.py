#!/usr/bin/env python3
"""The Padé poles in the right half plane that a zero cancels (deviation TXL-4, finding 77): single_lossy.msl drops the term of
such a real pole where |residue / pole| is under 1e-12 and refuses the line otherwise.
    python3 cancelled_pole.py scan      600 000 random single lines: how many the rule clears and how many it refuses
    python3 cancelled_pole.py time      the lines of the scan above 3 % from G/C = R/L that the rule clears, each marched for
                                        200 delays (cancelled_pole.c) and compared with the same form and with the exact line by
                                        Fourier synthesis, then 119 of the lines within 3 %
    python3 cancelled_pole.py sweep     the form's error against the loss, the refused lines with their |residue / pole|
    python3 cancelled_pole.py R L G C length    one line, 50 ohm ends
`setup` restates single_lossy.msl and pade.msl line by line, without the rule; the largest error is over both ends, 1 V drive."""
import ctypes, math, os, subprocess, sys, tempfile
import numpy as np


class Refused(Exception):
    pass


def build():
    out=os.path.join(tempfile.mkdtemp(),"cancelled_pole.so")
    subprocess.run(["gcc","-O2","-shared","-fPIC","-o",out,os.path.join(os.path.dirname(os.path.abspath(__file__)),"cancelled_pole.c"),"-lm"],check=True)
    return out


def gj3(a,eps,msg):
    a=[row[:] for row in a]
    for i in range(3):
        pr=i; big=abs(a[i][i])
        for j in range(i+1,3):
            if abs(a[j][i])>big: pr=j; big=abs(a[j][i])
        if big<eps: raise Refused(msg)
        if pr!=i: a[i],a[pr]=a[pr],a[i]
        f=1.0/a[i][i]; a[i][i]=1.0
        for j in range(i+1,4): a[i][j]*=f
        for j in range(3):
            if j!=i:
                sc=a[j][i]; a[j][i]=0.0
                for k in range(i+1,4): a[j][k]-=sc*a[i][k]
    return [a[0][3],a[1][3],a[2][3]]
def pade_cubic(limit,b,eps,msg):
    p3,p2,p1=gj3([[1.0-limit,b[1],b[2],-b[3]],[b[1],b[2],b[3],-b[4]],[b[2],b[3],b[4],-b[5]]],eps,msg)
    return dict(p1=p1,p2=p2,p3=p3,q1=p1+b[1],q2=b[1]*p1+p2+b[2],q3=p3*limit)
def start(a1,a2,a3):
    q=(a1*a1-3*a2)/9; p=(2*a1**3-9*a1*a2+27*a3)/54; t=q**3-p*p
    if t>=0:
        return -2*math.sqrt(q)*math.cos(math.acos(p/(q*math.sqrt(q)))/3)-a1/3
    if p>0:
        cube=(math.sqrt(-t)+p)**(1/3); return -(cube+q/cube)-a1/3
    if p==0: return -a1/3
    cube=(math.sqrt(-t)-p)**(1/3); return (cube+q/cube)-a1/3
def newton(a1,a2,a3,x): return x-(x**3+a1*x*x+a2*x+a3)/(3*x*x+2*a1*x+a2)
def polished(a1,a2,a3):
    x=start(a1,a2,a3); st=x; count=0; nxt=newton(a1,a2,a3,x)
    while abs(nxt-x)>5e-4:
        count+=1
        if count==32: x=st; break
        x=nxt; nxt=newton(a1,a2,a3,x)
    return x
def adm_roots(a1,a2,a3):
    x1=polished(a1,a2,a3); b1=a1+x1; b2=-a3/x1; d=b1*b1-4*b2
    if d<0: raise Refused("Two Imaginary Roots")
    root=math.sqrt(d*1e-18)*1e9
    x2=-0.5*(b1+root) if b1>=0 else -0.5*(b1-root)
    return [x1,x2,b2/x2]
def prop_roots(a1,a2,a3):
    x1=polished(a1,a2,a3); b1=a1+x1; b2=-a3/x1; d=b1*b1-4*b2
    if d<0: return [x1,-0.5*b1,0.5*math.sqrt(-d)],True
    root=math.sqrt(d*1e-16)*1e8
    x2=-0.5*(b1+root) if b1>=0 else -0.5*(b1-root)
    return [x1,x2,b2/x2],False
def q2v(a,b,c,x): return a*x*x+b*x+c
def real_res(f,x): return q2v(f['q1']-f['p1'],f['q2']-f['p2'],f['q3']-f['p3'],x)/q2v(3.0,2*f['p1'],f['p2'],x)
def adm_series(a,b):
    sp=3*b*b-2*a*b-a*a; y1=0.5*(a-b); y2=0.5*sp*y1/(a-b)
    y3=((3*b*b+a*a)*y1*y1+0.5*sp*y2)/(a-b)
    y4=((3*b*b-3*a*a)*y1**3+(9*b*b+3*a*a)*y1*y2+0.5*sp*y3)/(a-b)
    y5=(12*a*a*y1**4+y1*y1*y2*(18*b*b-18*a*a)+(9*b*b+3*a*a)*(y2*y2+y1*y3)+(3*b*b+a*a)*y1*y3+0.5*sp*y4)/(a-b)
    return [1.0,y1,y2/2,y3/6,y4/24,y5/120]
def prop_exponent(r,l,g,c,le):
    tau=math.sqrt(l*c); a=r/l; b=g/c
    y1=0.5*(a+b); y2=a*b-y1*y1; y3=-3*y1*y2; y4=-3*y2*y2-4*y1*y3; y5=-5*y1*y4-10*y2*y3; y6=-10*y3*y3-15*y2*y4-6*y1*y5
    return [y1*tau*le,y2*tau**2/2*le,y3*tau**3/6*le,y4*tau**4/24*le,y5*tau**5/120*le,y6*tau**6/720*le]
def exp_series(e):
    a=[0.0]+[-x for x in e[1:]]; b=[1.0,a[1],0,0,0,0]
    for i in range(2,6): b[i]=sum(j*a[j]*b[i-j] for j in range(1,i+1))/i
    return b
def setup(r,l,g,c,le):
    """returns dict or raises Refused(name). name in: lossless(returned), distortionless, no_resistance, negative, elimination, imaginary, growing"""
    l=max(l,1e-12)
    if r/l<5e5 and g<1e-2: return dict(lossless=True)
    rate=r/l; leak=g/c
    if rate==0.0 and leak>=0: raise Refused("no_resistance")
    if not (rate>0 and leak>=0): raise Refused("negative")
    if leak==rate: raise Refused("distortionless")
    limit=math.sqrt(leak/rate)
    fa=pade_cubic(limit,adm_series(leak,rate),1e-16,"elimination")
    ap=adm_roots(fa['p1'],fa['p2'],fa['p3'])
    ares=[real_res(fa,x) for x in ap]
    tau=math.sqrt(l*c); e=prop_exponent(r,l,g,c,le)
    lim=math.exp(e[0]-le*math.sqrt(r*g))
    f=pade_cubic(lim,exp_series(e),1e-28,"elimination")
    s=dict(p1=f['p1']/tau,p2=f['p2']/tau**2,p3=f['p3']/tau**3,q1=f['q1']/tau,q2=f['q2']/tau**2,q3=f['q3']/tau**3)
    pp,cx=prop_roots(s['p1'],s['p2'],s['p3'])
    out=dict(lossless=False,ap=ap,ares=ares,pp=pp,cx=cx,form=s,atten=math.exp(-e[0]),root=math.sqrt(c/l),delay=tau*le)
    dec=lambda p,cxx: p[0]<0 and p[1]<0 and (cxx or p[2]<0)
    out['decays']=dec(ap,False) and dec(pp,cx)
    return out
lib=ctypes.CDLL(build()); D=np.ctypeslib.ndpointer(dtype=float,flags="C"); d=ctypes.c_double; L=ctypes.c_long
lib.march.argtypes=[D,d,d,d,L,d,D,L,d,d,D,D]
def terms(o,drop=True):
    f=o['form']; X=list(o['ap']); C=list(o['ares']); pp=o['pp']
    if o['cx']:
        z=complex(pp[1],pp[2]); num=(f['q1']-f['p1'])*z*z+(f['q2']-f['p2'])*z+f['q3']-f['p3']; c=num/(3*z*z+2*f['p1']*z+f['p2'])
        P=[pp[0],z,z.conjugate()]; R=[real_res(f,pp[0]),c,c.conjugate()]
    else: P=list(pp); R=[real_res(f,x) for x in pp]
    dropped=[]
    def cut(P,R):
        for k,x in enumerate(P):
            if not complex(x).real<0:
                if abs(R[k]/x)<1e-12 and drop: dropped.append((x,abs(R[k]/x))); P[k]=-x.conjugate() if isinstance(x,complex) else -x; R[k]=0.0
                elif drop: raise Refused("|residue/pole| %.2e"%abs(R[k]/x))
    cut(X,C); cut(P,R)
    A=[c+c*sum(r/(x-p) for r,p in zip(R,P)) for c,x in zip(C,X)]
    B=[r+r*sum(c/(p-x) for c,x in zip(C,X)) for r,p in zip(R,P)]
    return X,C,P,R,A,B,dropped
def simulate(o,src,m,rs,rl,drop=True):
    X,C,P,R,A,B,dr=terms(o,drop); y0=o['root']; a=o['atten']
    t=[]
    for c,x in zip(C,X): t+=[c*y0,0,x,0]
    for c,x in zip(R,P): c,x=complex(c),complex(x); t+=[c.real*a,c.imag*a,x.real,x.imag]
    for c,x in list(zip(A,X))+list(zip(B,P)): c,x=complex(c),complex(x); t+=[c.real*a*y0,c.imag*a*y0,x.real,x.imag]
    va=np.zeros(len(src)); vb=np.zeros(len(src))
    lib.march(np.array(t,float),y0,a,a*y0,m,o['delay']/m,np.ascontiguousarray(src),len(src),rs,rl,va,vb)
    return va,vb,dr,(X,C,P,R)
def fourier(Yf,Pf,src,h,rs,rl):
    n=len(src); N=4*n; sp=np.fft.rfft(np.concatenate([src,np.zeros(N-n)])); s=2j*np.pi*np.maximum(np.fft.rfftfreq(N,h),1e-4/(N*h))
    Y=Yf(s);P=Pf(s)
    a11=Y+1/rs; a12=-P*(Y-1/rl); a21=-P*(Y-1/rs); a22=Y+1/rl; b1=sp/rs; b2=P*sp/rs; de=a11*a22-a12*a21
    return np.fft.irfft((b1*a22-a12*b2)/de,N)[:n],np.fft.irfft((a11*b2-a21*b1)/de,N)[:n]
def exact(r,l,g,c,le):
    G=lambda s:np.sqrt((r+s*l)*(g+s*c)); 
    return (lambda s:G(s)/(r+s*l)),(lambda s:np.exp(-G(s)*le))
def form(tt,o):
    X,C,P,R=tt; return (lambda s:o['root']*(1+sum(c/(s-x) for c,x in zip(C,X)))),(lambda s:o['atten']*(1+sum(c/(s-x) for c,x in zip(R,P)))*np.exp(-s*o['delay']))
def pulse(n,m,up,down):
    i=np.arange(n)/m; return np.clip((i-1),0,1)-np.clip((i-down),0,1)
def case(r,l,g,c,le,rs,rl,m=200,delays=200):
    o=setup(r,l,g,c,le); T=o['delay']; n=m*delays+1; src=pulse(n,m,1,delays//2)
    va,vb,dropped,tt=simulate(o,src,m,rs,rl); fa,fb=fourier(*form(tt,o),src,T/m,rs,rl); ea,eb=fourier(*exact(r,l,g,c,le),src,T/m,rs,rl)
    q=lambda x,y:max(np.abs(va-x).max(),np.abs(vb-y).max())
    return dict(largest=max(np.abs(va).max(),np.abs(vb).max()),last=max(abs(va[-1]),abs(vb[-1])),against_form=q(fa,fb),against_exact=q(ea,eb),
                dropped=[(f"{x:.3g}",f"{w:.2e}") for x,w in dropped])
def text(k): return " ".join(f"{a} {b:.3g}" if isinstance(b,float) else f"{a} {b}" for a,b in k.items())
def scan():
    """(|residue/pole|, line) of every refused line of the plain form: near G/C = R/L, elsewhere with a real pole, elsewhere a pair."""
    rng=np.random.default_rng(3); near=[]; far=[]; pairs=[]
    for i in range(600000):
        z0=math.exp(rng.uniform(0,math.log(5000))); v=math.exp(rng.uniform(math.log(5e7),math.log(3e8))); le=math.exp(rng.uniform(math.log(1e-3),math.log(100)))
        l=z0/v; c=1/(z0*v); r=math.exp(rng.uniform(math.log(1e-4),math.log(30)))*z0/le; u=rng.uniform()
        g=0.0 if u<0.3 else (1+rng.uniform(-0.05,0.05))*(r/l)*c if u<0.6 else math.exp(rng.uniform(math.log(1e-4),math.log(30)))/(z0*le)
        try: o=setup(r,l,g,c,le)
        except Refused: continue
        if o['lossless'] or o['decays']: continue
        X,C,P,R,_,_,_=terms(o,False)
        w=max(abs(k/x) for k,x in zip(C+R,X+P) if not complex(x).real<0)
        pair=o['cx'] and not o['pp'][1]<0
        (pairs if pair else near if abs(g/c/(r/l)-1)<0.03 else far).append((w,(r,l,g,c,le)))
    return near,far,pairs
if __name__=="__main__":
    np.seterr(all="ignore"); mode=sys.argv[1]
    if mode in ("scan","time"):
        near,far,pairs=scan(); loss=lambda k:(k[1][0]*k[1][4]*math.sqrt(k[1][3]/k[1][1])+k[1][2]*k[1][4]*math.sqrt(k[1][1]/k[1][3]))/2
    if mode=="scan":
        for name,s in (("within 3 % of G/C = R/L",near),("elsewhere, a real pole",far),("elsewhere, a pair",pairs)):
            kept=[k for k in s if k[0]>=1e-12]
            print(f"{name}: {len(s)} refused by the plain form, {len(s)-len(kept)} cleared; |residue/pole| {min((k[0] for k in s),default=0):.2e} to {max((k[0] for k in s),default=0):.2e}; least loss still refused {min(map(loss,kept),default=math.nan):.3g} Np")
    elif mode=="time":
        cleared=sorted((k for k in far if k[0]<1e-12),reverse=True); near.sort(reverse=True)
        for title,s in ((f"elsewhere, {len(cleared)} lines",cleared),("within 3 %",near[:60]+near[::300])):
            rows=[]
            for w,line in s:
                z=math.sqrt(line[1]/line[3]); k=case(*line,z,z); rows.append(k)
                if s is cleared and len(rows)<=12: print(f"R l/Z0 {line[0]*line[4]/z:.4g} G l Z0 {line[2]*line[4]*z:.4g} Z0 {z:.3g} |",text(k))
            print(title,"worst of",len(rows),{a:f"{max(k[a] for k in rows):.3g}" for a in ("largest","last","against_form","against_exact")})
    elif mode=="sweep":
        for name,line in (("R l / Z0, G = 0",lambda x:(x*50/.3,2.5e-7,0.0,1e-10,.3)),("G l Z0, R l / Z0 = 0.01",lambda x:(.01*50/.3,2.5e-7,x/50/.3,1e-10,.3))):
            for x in (1,2,4,6,8,9,9.5,10,10.1,10.2,10.25,10.284,10.296,10.302,10.35,10.4,11,12,13,13.2,14,16):
                try: k=case(*line(x),50,50); print(f"{name} = {x}:",text(k))
                except Refused as e: print(f"{name} = {x}: refused,",e)
    else: print(text(case(*map(float,sys.argv[1:6]),50,50)))
