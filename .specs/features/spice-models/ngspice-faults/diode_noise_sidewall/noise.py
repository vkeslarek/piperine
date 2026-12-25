"""The output noise of noise_sidewall.cir by hand at 794.328 Hz, the sidewall conductance placed two ways:
`own`: on the sidewall junction's own voltage (ngspice's stamp, dioload.c 828-832, dioacld.c 52-58);
`bottom`: on the bottom junction's voltage, the voltage `cdsw` is evaluated at (dioload.c 387, vd)."""
import numpy as np
q=1.602176634e-19; k=1.380649e-23; T=300.15; vte=k*T/q; gmin=1e-12
IS=1e-14; ISW=2e-14; g1,gs,gsw=1e-3,1/5,2/3; kf,af=1e-14,.8; f=10*10**1.9 # the sidewall resistance is rsw / pj
def res(x):
    o,p,s=x; i=IS*(np.exp(p/vte)-1)+gmin*p; j=ISW*(np.exp(p/vte)-1)+gmin*s
    return [(o-2)*g1+(o-p)*gs+(o-s)*gsw,(p-o)*gs+i,(s-o)*gsw+j]
x=np.array([.69,.69,.69])
for _ in range(60):
    r=np.array(res(x)); J=np.array([(np.array(res(x+d))-np.array(res(x-d)))/2e-7 for d in 1e-7*np.eye(3)]).T
    step=np.linalg.solve(J,-r); x=x+np.clip(step,-.02,.02)
o,p,s=x; i=IS*(np.exp(p/vte)-1); j=ISW*(np.exp(p/vte)-1); gd=(i+IS)/vte; gj=(j+ISW)/vte
print('v(out)',o,'i',i,'isw',j)
for name in ('own','bottom'):
    A=np.array([[g1+gs+gsw,-gs,-gsw],[-gs,gs+gd,0],[-gsw,0,gsw]],float); A[2,2 if name=='own' else 1]+=gj
    Z=np.linalg.inv(A)
    n =4*k*T*gs*(Z[0,0]-Z[0,1])**2+4*k*T*gsw*(Z[0,0]-Z[0,2])**2
    n+=(2*q*i+kf*i**af/f)*Z[0,1]**2+(2*q*j+kf*j**af/f)*Z[0,2]**2
    print(name,'onoise %.8e'%np.sqrt(n),'gain %.8e'%(g1*Z[0,0]))
print('ngspice 5.04209422e-09   piperine 5.04835041e-09')
