#!/bin/sh
# Builds ngspice-slope in the current (empty) directory; it only copies /var/tmp/ngspice-47-build and /var/tmp/ngspice-47-src.
set -e
here=$(cd "$(dirname "$0")" && pwd); out=$PWD; src=/var/tmp/ngspice-47-src/src
[ -d build ] || cp -a /var/tmp/ngspice-47-build build
python3 "$here/patch.py" $src $out
cd build/src/spicelib/devices/bsim4v5
make libbsim4v5.la
gcc -DHAVE_CONFIG_H -I. -I$src/spicelib/devices/bsim4v5 -I../../../../src/include -I$src/include -O2 -w -fPIC -c -o b4v5ld.o $out/b4v5ld.c
cp b4v5ld.o .libs/b4v5ld.o; ar r .libs/libbsim4v5.a b4v5ld.o
cd $out/build/src; rm -f ngspice; make ngspice; cp ngspice $out/ngspice-slope
