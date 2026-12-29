# Units of the BSIM4 base parameters, from the BSIM4.8 manual (Appendix A, "Complete parameter list") and the equations
# of b4temp.c / b4ld.c that read each one. `-` is a pure number.
UNITS = """
cvchargemod:- capmod:- diomod:- rdsmod:- trnqsmod:- acnqsmod:- mobmod:- rbodymod:- rgatemod:- permod:- geomod:- rgeomod:-
fnoimod:- tnoimod:- mtrlmod:- mtrlcompatmod:- igcmod:- igbmod:- tempmod:- gidlmod:- paramchk:- binunit:- wpemod:- min:- wnflag:-
eot:m vddeot:V tempeot:K leffeot:m weffeot:m ados:- bdos:- toxe:m toxp:m toxm:m toxref:m dtox:m epsrox:-
cdsc:F/m^2 cdscb:F/(V~m^2) cdscd:F/(V~m^2) cit:F/m^2 nfactor:- xj:m vsat:m/s at:m/s a0:- ags:1/V a1:1/V a2:- keta:1/V ketac:1/V
phig:eV epsrgate:- easub:eV epsrsub:- ni0sub:1/cm^3 bg0sub:eV tbgasub:eV/K tbgbsub:K nsub:1/cm^3 ndep:1/cm^3 nsd:1/cm^3 phin:V
ngate:1/cm^3 gamma1:V^0.5 gamma2:V^0.5 vbx:V vbm:V xt:m k1:V^0.5 kt1:V kt1l:V~m kt2:- k2:- k3:- k3b:1/V w0:m
dvtp0:m dvtp1:1/V dvtp2:V~m^dvtp3 dvtp3:- dvtp4:1/V dvtp5:V lpe0:m lpeb:m dvt0:- dvt1:- dvt2:1/V dvt0w:1/m dvt1w:1/m dvt2w:1/V
drout:- dsub:- vth0:V ua:m/V ua1:m/V ub:(m/V)^2 ub1:(m/V)^2 uc:m/V^2 uc1:m/(V^2~K) ud:1/m^2 ud1:1/m^2 up:1/m^2 lp:m
u0:m^2/(V~s) eu:- ucs:- ute:- ucste:1/K voff:V minv:- minvcv:- voffl:V~m voffcvl:V~m tnom:°C cgso:F/m cgdo:F/m cgbo:F/m xpart:-
delta:V rsh:Ω/□ rdsw:Ω~µm^wr rdswmin:Ω~µm^wr rsw:Ω~µm^wr rdw:Ω~µm^wr rdwmin:Ω~µm^wr rswmin:Ω~µm^wr prwg:1/V prwb:1/V^0.5
prt:Ω~µm eta0:- etab:1/V pclm:- pdiblc1:- pdiblc2:- pdiblcb:1/V fprout:V/m^0.5 pdits:1/V pditsl:1/m pditsd:1/V pscbe1:V/m
pscbe2:m/V pvag:- jss:A/m^2 jsws:A/m jswgs:A/m pbs:V njs:- xtis:- mjs:- pbsws:V mjsws:- pbswgs:V mjswgs:- cjs:F/m^2 cjsws:F/m
cjswgs:F/m jsd:A/m^2 jswd:A/m jswgd:A/m pbd:V njd:- xtid:- mjd:- pbswd:V mjswd:- pbswgd:V mjswgd:- cjd:F/m^2 cjswd:F/m cjswgd:F/m
vfbcv:V vfb:V tpb:V/K tcj:1/K tpbsw:V/K tcjsw:1/K tpbswg:V/K tcjswg:1/K acde:m/V moin:V^0.5 noff:- voffcv:V dmcg:m dmci:m dmdg:m
dmcgt:m xgw:m xgl:m rshg:Ω/□ ngcon:- xrcrg1:- xrcrg2:- lambda:- vtl:m/s lc:m xn:- vfbsdoff:V tvfbsdoff:1/K tvoff:1/K tnfactor:-
teta0:- tvoffcv:1/K lintnoi:m lint:m ll:m^(lln+1) llc:m^(lln+1) lln:- lw:m^(lwn+1) lwc:m^(lwn+1) lwn:- lwl:m^(lwn+lln+1)
lwlc:m^(lwn+lln+1) lmin:m lmax:m wr:- wint:m dwg:m/V dwb:m/V^0.5 wl:m^(wln+1) wlc:m^(wln+1) wln:- ww:m^(wwn+1) wwc:m^(wwn+1)
wwn:- wwl:m^(wwn+wln+1) wwlc:m^(wwn+wln+1) wmin:m wmax:m b0:m b1:m cgsl:F/m cgdl:F/m ckappas:V ckappad:V cf:F/m clc:m cle:-
dwc:m dlc:m xw:m xl:m dlcig:m dlcigd:m dwj:m alpha0:A~m/V alpha1:A/V beta0:V agidl:1/Ω bgidl:V/m cgidl:V^3 rgidl:- kgidl:V
fgidl:V egidl:V agisl:1/Ω bgisl:V/m cgisl:V^3 rgisl:- kgisl:V fgisl:V egisl:V aigc:(F~s^2/g)^0.5/m bigc:(F~s^2/g)^0.5/(m~V)
cigc:1/V aigsd:(F~s^2/g)^0.5/m bigsd:(F~s^2/g)^0.5/(m~V) cigsd:1/V aigs:(F~s^2/g)^0.5/m bigs:(F~s^2/g)^0.5/(m~V) cigs:1/V
aigd:(F~s^2/g)^0.5/m bigd:(F~s^2/g)^0.5/(m~V) cigd:1/V aigbacc:(F~s^2/g)^0.5/m bigbacc:(F~s^2/g)^0.5/(m~V) cigbacc:1/V
aigbinv:(F~s^2/g)^0.5/m bigbinv:(F~s^2/g)^0.5/(m~V) cigbinv:1/V nigc:- nigbinv:- nigbacc:- ntox:- eigbinv:V pigcd:- poxedge:-
ijthdfwd:A ijthsfwd:A ijthdrev:A ijthsrev:A xjbvd:- xjbvs:- bvd:V bvs:V jtss:A/m^2 jtsd:A/m^2 jtssws:A/m jtsswd:A/m jtsswgs:A/m
jtsswgd:A/m jtweff:m njts:- njtssw:- njtsswg:- njtsd:- njtsswd:- njtsswgd:- xtss:- xtsd:- xtssws:- xtsswd:- xtsswgs:- xtsswgd:-
tnjts:- tnjtssw:- tnjtsswg:- tnjtsd:- tnjtsswd:- tnjtsswgd:- vtss:V vtsd:V vtssws:V vtsswd:V vtsswgs:V vtsswgd:V gbmin:S
rbdb:Ω rbpb:Ω rbsb:Ω rbps:Ω rbpd:Ω rbps0:Ω rbpsl:- rbpsw:- rbpsnf:- rbpd0:Ω rbpdl:- rbpdw:- rbpdnf:- rbpbx0:Ω rbpbxl:- rbpbxw:-
rbpbxnf:- rbpby0:Ω rbpbyl:- rbpbyw:- rbpbynf:- rbsbx0:Ω rbsby0:Ω rbdbx0:Ω rbdby0:Ω rbsdbxl:- rbsdbxw:- rbsdbxnf:- rbsdbyl:-
rbsdbyw:- rbsdbynf:- saref:m sbref:m wlod:m ku0:m kvsat:m kvth0:V~m tku0:- llodku0:- wlodku0:- llodvth:- wlodvth:-
lku0:m^llodku0 wku0:m^wlodku0 pku0:m^(llodku0+wlodku0) lkvth0:m^llodvth wkvth0:m^wlodvth pkvth0:m^(llodvth+wlodvth) stk2:m
lodk2:- steta0:m lodeta0:- web:- wec:- kvth0we:V k2we:- ku0we:- scref:m noia:1/(eV~s^(1-ef)~m^3) noib:1/(eV~s^(1-ef)~m)
noic:m/(eV~s^(1-ef)) tnoia:- tnoib:- tnoic:- rnoia:- rnoib:- rnoic:- gidlclamp:A idovvds:- ntnoi:- em:V/m ef:- af:- kf:A^(2-af)~s^(1-ef)~F
vgs_max:V vgd_max:V vgb_max:V vds_max:V vbs_max:V vbd_max:V vgsr_max:V vgdr_max:V vgbr_max:V vbsr_max:V vbdr_max:V
l:m w:m m:- nf:- sa:m sb:m sd:m sca:- scb:- scc:- sc:m ad:m^2 as:m^2 pd:m ps:m nrd:- nrs:- off:- delvto:V mulu0:- dtemp:K
mult_i:- mult_q:- mult_fn:- icvgs:V icvds:V icvbs:V version:-
"""
def table():
    t={}
    for item in UNITS.split():
        n,u=item.split(':',1)
        t[n]='—' if u=='-' else u.replace('~',' ')
    return t
