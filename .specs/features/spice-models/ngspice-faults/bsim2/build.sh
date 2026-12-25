#!/bin/sh
# Builds ngspice-gds in the current (empty) directory from the build tree /var/tmp/ngspice-47-build, which it only copies.
set -e
here=$(cd "$(dirname "$0")" && pwd); out=$PWD; src=/var/tmp/ngspice-47-src/src
[ -d build ] || cp -a /var/tmp/ngspice-47-build build
cp $src/spicelib/devices/bsim2/b2eval.c $out/b2eval.c
patch $out/b2eval.c "$here/gds-floor.patch"
cd build/src/spicelib/devices/bsim2
make libbsim2.la
gcc -DHAVE_CONFIG_H -I. -I$src/spicelib/devices/bsim2 -I../../../../src/include -I$src/include -O2 -w -fPIC -c -o b2eval.o $out/b2eval.c
cp b2eval.o .libs/b2eval.o
ar r .libs/libbsim2.a b2eval.o
cd $out/build/src; rm -f ngspice; make ngspice; cp ngspice $out/ngspice-gds
