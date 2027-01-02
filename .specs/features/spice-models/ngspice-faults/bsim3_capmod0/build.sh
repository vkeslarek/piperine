#!/bin/sh
# Builds, in the current (empty) directory, ngspice-cbdb (v3.1: cbdb of the linear 40/60 region takes T10, as v3.2 does)
# and ngspice-chain (the same, and the gate chain factor dVgs_eff_dVg applied once in capmod 0 of v3.1 and v3.2).
# It only copies /var/tmp/ngspice-47-build and /var/tmp/ngspice-47-src.
set -e
here=$(cd "$(dirname "$0")" && pwd); out=$PWD; src=/var/tmp/ngspice-47-src/src
[ -d build ] || cp -a /var/tmp/ngspice-47-build build
one() { # directory file library
  cd $out/build/src/spicelib/devices/$1
  make lib$1.la
  gcc -DHAVE_CONFIG_H -I. -I$src/spicelib/devices/$1 -I../../../../src/include -I$src/include -O2 -w -fPIC -c -o $2.o $out/$2.c
  cp $2.o .libs/$2.o; ar r .libs/lib$1.a $2.o
}
python3 "$here/patch.py" cbdb $src $out; one bsim3v1 b3v1ld; one bsim3v32 b3v32ld
cd $out/build/src; rm -f ngspice; make ngspice; cp ngspice $out/ngspice-cbdb
python3 "$here/patch.py" chain $src $out; one bsim3v1 b3v1ld; one bsim3v32 b3v32ld
cd $out/build/src; rm -f ngspice; make ngspice; cp ngspice $out/ngspice-chain
