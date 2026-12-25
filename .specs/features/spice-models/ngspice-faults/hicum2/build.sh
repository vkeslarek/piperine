#!/bin/sh
# Builds ngspice-<patch> in the current directory from the build tree /var/tmp/ngspice-47-build, which it only copies.
# usage: build.sh <capacitance-qjci|slopes-of-rbi|both>   (run it in an empty directory of your own)
set -e
here=$(cd "$(dirname "$0")" && pwd); out=$PWD; patch_name=$1
src=/var/tmp/ngspice-47-src/src
[ -d build ] || cp -a /var/tmp/ngspice-47-build build
cp $src/spicelib/devices/hicum2/hicumL2.cpp $out/$patch_name.cpp
patch $out/$patch_name.cpp "$here/$patch_name.patch"
cd build/src/spicelib/devices/hicum2
make libhicum2.la
g++ -DHAVE_CONFIG_H -I. -I$src/spicelib/devices/hicum2 -I../../../../src/include -I$src/include/cppduals -I$src/include \
    -std=c++11 -O -g -O2 -w -fPIC -c -o hicumL2.o $out/$patch_name.cpp
cp hicumL2.o .libs/hicumL2.o
ar r .libs/libhicum2.a hicumL2.o
cd $out/build/src; rm -f ngspice; make ngspice; cp ngspice $out/ngspice-$patch_name
