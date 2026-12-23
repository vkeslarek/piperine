/* The transient of a single lossy line as single_lossy.msl places it, for cancelled_pole.py: the three poles of Y, the three
 * of H2, the six of H3 = Y H2, each a first-order filter integrated exactly for an input linear over the step, and the
 * line's delay an exact number of steps; a source behind `near` ohms, a load of `far` ohms.
 *     gcc -O2 -shared -fPIC -o cancelled_pole.so cancelled_pole.c -lm            (cancelled_pole.py builds it) */
#include <math.h>
#include <stdlib.h>
#include <complex.h>
typedef double complex Z;
typedef struct{Z c,x,e,w0,w1,s;}F;
static void init(F*f,Z c,Z x,double h){Z a=x*h;f->c=c;f->x=x;f->e=cexp(a);f->s=0;
 Z p1,p2; if(cabs(a)<1e-3){p1=1+a/2+a*a/6+a*a*a/24;p2=.5+a/6+a*a/24+a*a*a/120;}else{p1=(cexp(a)-1)/a;p2=(p1-1)/a;}
 f->w1=c*h*p2;f->w0=c*h*(p1-p2);}
static double pre(F*f,int n,double u0){double r=0;for(int k=0;k<n;k++){f[k].s=f[k].e*f[k].s+f[k].w0*u0;r+=creal(f[k].s);}return r;}
static double gain(F*f,int n){double r=0;for(int k=0;k<n;k++)r+=creal(f[k].w1);return r;}
static void post(F*f,int n,double u){for(int k=0;k<n;k++)f[k].s+=f[k].w1*u;}
/* t: complex pairs c,x (re,im): 3 Y, 3 H2, 6 H3; consts y0,h20,h30; m = steps per delay; src sampled */
void march(const double*t,double y0,double h20,double h30,long m,double h,const double*src,long n,double rs,double rl,double*va,double*vb){
 F y[2][3],p[2][3],q[2][6];
 for(int e=0;e<2;e++){for(int k=0;k<3;k++){init(&y[e][k],t[4*k]+I*t[4*k+1],t[4*k+2]+I*t[4*k+3],h);const double*u=t+12+4*k;init(&p[e][k],u[0]+I*u[1],u[2]+I*u[3],h);}
  for(int k=0;k<6;k++){const double*u=t+24+4*k;init(&q[e][k],u[0]+I*u[1],u[2]+I*u[3],h);}}
 double gy=gain(y[0],3),gp=gain(p[0],3),gq=gain(q[0],6);
 double*ia=calloc(n,8),*ib=calloc(n,8);va[0]=vb[0]=0;
 for(long i=1;i<n;i++){
  double d[2],S[2];
  for(int e=0;e<2;e++){double*v=e?va:vb,*c=e?ia:ib;double v0=i-1-m>=0?v[i-1-m]:0,v1=i-m>=0?v[i-m]:0,c0=i-1-m>=0?c[i-1-m]:0,c1=i-m>=0?c[i-m]:0;
   d[e]=pre(q[e],6,v0)+gq*v1+h30*v1+pre(p[e],3,c0)+gp*c1+h20*c1;post(q[e],6,v1);post(p[e],3,c1);
   S[e]=pre(y[e],3,(e?vb:va)[i-1]);}
  va[i]=(src[i]/rs-S[0]+d[0])/(1/rs+y0+gy);vb[i]=(-S[1]+d[1])/(1/rl+y0+gy);
  ia[i]=(src[i]-va[i])/rs;ib[i]=-vb[i]/rl;post(y[0],3,va[i]);post(y[1],3,vb[i]);}
 free(ia);free(ib);}
