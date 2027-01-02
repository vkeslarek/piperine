/* The C original of the functions of `std::spice::mosfet::meyer`, and the grid of `grid.tsv`.
 *
 * Provenance: every function body below is the text of the lines of ngspice-47 (tag ngspice-47, commit a80f6e3, the checkout
 * ~/Git/ngspice-47) named above it, copied with their variable names; only the structure around them (a function
 * header, the constants of `src/include/ngspice/defines.h`) is added. `grid.tsv` is this program's output, computed once:
 *
 *     gcc -O0 -ffp-contract=off -o reference reference.c -lm && ./reference > grid.tsv
 *
 * gcc 14.2.0, x86-64. The comparison test is `tests/parity/spice/mosfet.rs`.
 */
#include <math.h>
#include <stdio.h>

#define MAX(a, b) ((a) > (b) ? (a) : (b))
#define MIN(a, b) ((a) < (b) ? (a) : (b))
#define MAX_EXP_ARG 709.0 /* defines.h:54 */

static void emit(const char *name, int count, const double *arguments, double result) {
    printf("%s", name);
    for (int i = 0; i < count; i++) printf("\t%.17g", arguments[i]);
    printf("\t%.17g\n", result);
}

/* devsup.c: DEVlimvds */
static double DEVlimvds(double vnew, double vold) {
    if (vold >= 3.5) {
        if (vnew > vold) {
            vnew = MIN(vnew, (3 * vold) + 2);
        } else {
            if (vnew < 3.5) {
                vnew = MAX(vnew, 2);
            }
        }
    } else {
        if (vnew > vold) {
            vnew = MIN(vnew, 4);
        } else {
            vnew = MAX(vnew, -.5);
        }
    }
    return (vnew);
}

/* mos3load.c, the limiting of vds in its two branches: by the sign of the vds of the last iteration */
static double limited_vds(double vds, double vds_old) {
    if (vds_old >= 0) {
        vds = DEVlimvds(vds, vds_old);
    } else {
        vds = -DEVlimvds(-vds, -(vds_old));
    }
    return (vds);
}

/* devsup.c: DEVfetlim */
static double DEVfetlim(double vnew, double vold, double vto) {
    double vtsthi;
    double vtstlo;
    double vtox;
    double delv;
    double vtemp;

    vtsthi = fabs(2 * (vold - vto)) + 2;
    vtstlo = fabs(vold - vto) + 1;
    vtox = vto + 3.5;
    delv = vnew - vold;

    if (vold >= vto) {
        if (vold >= vtox) {
            if (delv <= 0) {
                /* going off */
                if (vnew >= vtox) {
                    if (-delv > vtstlo) {
                        vnew = vold - vtstlo;
                    }
                } else {
                    vnew = MAX(vnew, vto + 2);
                }
            } else {
                /* staying on */
                if (delv >= vtsthi) {
                    vnew = vold + vtsthi;
                }
            }
        } else {
            /* middle region */
            if (delv <= 0) {
                /* decreasing */
                vnew = MAX(vnew, vto - .5);
            } else {
                /* increasing */
                vnew = MIN(vnew, vto + 4);
            }
        }
    } else {
        /* off */
        if (delv <= 0) {
            if (-delv > vtsthi) {
                vnew = vold - vtsthi;
            }
        } else {
            vtemp = vto + .5;
            if (vnew <= vtemp) {
                if (delv > vtstlo) {
                    vnew = vold + vtstlo;
                }
            } else {
                vnew = vtemp;
            }
        }
    }
    return (vnew);
}

/* devsup.c: DEVqmeyer (the pointers are the three results) */
static void DEVqmeyer(double vgs, double vgd, double vgb, double von, double vdsat, double *capgs, double *capgd, double *capgb, double phi, double cox) {
    double vds;
    double vddif;
    double vddif1;
    double vddif2;
    double vgst;

#define MAGIC_VDS 0.025

    vgst = vgs - von;
    vdsat = MAX(vdsat, MAGIC_VDS);
    if (vgst <= -phi) {
        *capgb = cox / 2;
        *capgs = 0;
        *capgd = 0;
    } else if (vgst <= -phi / 2) {
        *capgb = -vgst * cox / (2 * phi);
        *capgs = 0;
        *capgd = 0;
    } else if (vgst <= 0) {
        *capgb = -vgst * cox / (2 * phi);
        *capgs = vgst * cox / (1.5 * phi) + cox / 3;
        vds = vgs - vgd;
        if (vds >= vdsat) {
            *capgd = 0;
        } else {
            vddif = 2.0 * vdsat - vds;
            vddif1 = vdsat - vds /*-1.0e-12*/;
            vddif2 = vddif * vddif;
            *capgd = *capgs * (1.0 - vdsat * vdsat / vddif2);
            *capgs = *capgs * (1.0 - vddif1 * vddif1 / vddif2);
        }
    } else {
        vds = vgs - vgd;
        vdsat = MAX(vdsat, MAGIC_VDS);
        if (vdsat <= vds) {
            *capgs = cox / 3;
            *capgd = 0;
            *capgb = 0;
        } else {
            vddif = 2.0 * vdsat - vds;
            vddif1 = vdsat - vds /*-1.0e-12*/;
            vddif2 = vddif * vddif;
            *capgd = cox * (1.0 - vdsat * vdsat / vddif2) / 3;
            *capgs = cox * (1.0 - vddif1 * vddif1 / vddif2) / 3;
            *capgb = 0;
        }
    }
}

/* mos1load.c: the bulk-source diode, SourceSatCur and vt as arguments */
static double bulk_current(double vbs, double SourceSatCur, double vt, double gmin) {
    double gbs, cbs, evbs;
    if (vbs <= -3 * vt) {
        gbs = gmin;
        cbs = gbs * vbs - SourceSatCur;
    } else {
        evbs = exp(MIN(MAX_EXP_ARG, vbs / vt));
        gbs = SourceSatCur * evbs / vt + gmin;
        cbs = SourceSatCur * (evbs - 1) + gmin * vbs;
    }
    return cbs;
}

/* mos1temp.c: f2s, f3s, f4s of the bulk-source junction (Cbs, Cbssw, tBulkPot, the gradings and fwdCapDepCoeff as arguments),
 * and mos1load.c: its charge and capacitance. */
static void bulk_charge(double vbs, double Cbs, double Cbssw, double tBulkPot, double bot, double side, double fc, double *charge, double *capacitance) {
    double arg = 1 - fc;
    double sarg = exp((-bot) * log(arg));
    double sargsw = exp((-side) * log(arg));
    double tDepCap = fc * tBulkPot;
    double f2s = Cbs * (1 - fc * (1 + bot)) * sarg / arg + Cbssw * (1 - fc * (1 + side)) * sargsw / arg;
    double f3s = Cbs * bot * sarg / arg / tBulkPot + Cbssw * side * sargsw / arg / tBulkPot;
    double f4s = Cbs * tBulkPot * (1 - arg * sarg) / (1 - bot) + Cbssw * tBulkPot * (1 - arg * sargsw) / (1 - side) - f3s / 2 * (tDepCap * tDepCap) - tDepCap * f2s;
    if (Cbs != 0 || Cbssw != 0) {
        if (vbs < tDepCap) {
            const double argv = 1 - vbs / tBulkPot;
            double sargv, sargswv;
            if (bot == side) {
                if (bot == .5) {
                    sargv = sargswv = 1 / sqrt(argv);
                } else {
                    sargv = sargswv = exp(-bot * log(argv));
                }
            } else {
                if (bot == .5) {
                    sargv = 1 / sqrt(argv);
                } else {
                    sargv = exp(-bot * log(argv));
                }
                if (side == .5) {
                    sargswv = 1 / sqrt(argv);
                } else {
                    sargswv = exp(-side * log(argv));
                }
            }
            *charge = tBulkPot * (Cbs * (1 - argv * sargv) / (1 - bot) + Cbssw * (1 - argv * sargswv) / (1 - side));
            *capacitance = Cbs * sargv + Cbssw * sargswv;
        } else {
            *charge = f4s + vbs * (f2s + vbs * (f3s / 2));
            *capacitance = f2s + f3s * vbs;
        }
    } else {
        *charge = 0;
        *capacitance = 0;
    }
}

int main(void) {
    double a[8];
    /* Meyer: phi, cox, von, vdsat, vgs, vds */
    const double phis[] = {0.6, 0.8};
    const double coxs[] = {3.45e-12};
    const double vons[] = {0.0, 0.7};
    const double vdsats[] = {0.0, 0.01, 0.3, 1.2};
    const double vgss[] = {-2.0, -0.9, -0.5, -0.31, -0.29, -0.01, 0.0, 0.05, 0.4, 1.0, 2.5};
    const double vdss[] = {-0.2, 0.0, 0.01, 0.1, 0.3, 0.6, 1.5};
    for (int p = 0; p < 2; p++)
        for (int c = 0; c < 1; c++)
            for (int o = 0; o < 2; o++)
                for (int s = 0; s < 4; s++)
                    for (int g = 0; g < 11; g++)
                        for (int d = 0; d < 7; d++) {
                            double phi = phis[p], cox = coxs[c], von = vons[o], vdsat = vdsats[s], vgs = vgss[g] + von, vds = vdss[d];
                            double vgd = vgs - vds, capgs, capgd, capgb;
                            DEVqmeyer(vgs, vgd, 0.0, von, vdsat, &capgs, &capgd, &capgb, phi, cox);
                            a[0] = vgs; a[1] = vgd; a[2] = von; a[3] = vdsat; a[4] = phi; a[5] = cox;
                            emit("meyer_gate_source_capacitance", 6, a, capgs);
                            emit("meyer_gate_drain_capacitance", 6, a, capgd);
                            double b[4] = {vgs, von, phi, cox};
                            if (s == 0 && d == 0) emit("meyer_gate_bulk_capacitance", 4, b, capgb);
                        }
    /* limiting */
    const double news[] = {-3.0, -1.0, -0.6, -0.4, 0.0, 0.3, 1.0, 2.0, 3.0, 3.4, 3.6, 4.5, 6.0, 12.0, 30.0};
    const double olds[] = {-2.0, -0.7, 0.0, 0.5, 1.2, 2.9, 3.5, 3.6, 5.0, 8.0};
    const double vtos[] = {-0.6, 0.0, 0.8, 1.3};
    for (int n = 0; n < 15; n++)
        for (int o = 0; o < 10; o++) {
            a[0] = news[n]; a[1] = olds[o];
            emit("limit_drain_source_voltage", 2, a, DEVlimvds(a[0], a[1]));
            emit("limit_signed_drain_source_voltage", 2, a, limited_vds(a[0], a[1]));
            for (int t = 0; t < 4; t++) {
                a[2] = vtos[t];
                emit("limit_gate_source_voltage", 3, a, DEVfetlim(a[0], a[1], a[2]));
            }
        }
    /* the bulk junction current: vbs, SourceSatCur, vt, gmin */
    const double vbss[] = {-5.0, -0.2, -0.0777, -0.07, -0.01, 0.0, 0.2, 0.5, 0.7, 0.9, 30.0};
    const double sats[] = {1e-16, 1e-14, 3e-12};
    const double vts[] = {0.0259, 0.0301};
    for (int v = 0; v < 11; v++)
        for (int s = 0; s < 3; s++)
            for (int t = 0; t < 2; t++) {
                a[0] = vbss[v]; a[1] = sats[s]; a[2] = vts[t]; a[3] = 1e-12;
                emit("bulk_junction_current", 4, a, bulk_current(a[0], a[1], a[2], a[3]));
            }
    /* the bulk junction charge and capacitance: v, Cbs, Cbssw, pot, bot, side, fc */
    const double vs[] = {-4.0, -1.0, -0.2, 0.0, 0.2, 0.3, 0.37, 0.4, 0.5, 0.65, 0.8};
    const double cbs[] = {0.0, 2e-14, 1.5e-13};
    const double cbssw[] = {0.0, 5e-15, 9e-14};
    const double pots[] = {0.7};
    const double grades[][2] = {{0.5, 0.5}, {0.5, 0.33}, {0.4, 0.4}, {0.33, 0.5}};
    const double fcs[] = {0.5, 0.35};
    for (int v = 0; v < 11; v++)
        for (int b = 0; b < 3; b++)
            for (int w = 0; w < 3; w++)
                for (int p = 0; p < 1; p++)
                    for (int g = 0; g < 3; g++)
                        for (int f = 0; f < 2; f++) {
                            double charge, capacitance;
                            a[0] = vs[v]; a[1] = cbs[b]; a[2] = cbssw[w]; a[3] = pots[p]; a[4] = grades[g][0]; a[5] = grades[g][1]; a[6] = fcs[f];
                            bulk_charge(a[0], a[1], a[2], a[3], a[4], a[5], a[6], &charge, &capacitance);
                            emit("bulk_junction_charge", 7, a, charge);
                            emit("bulk_junction_capacitance", 7, a, capacitance);
                        }
    /* the overlap capacitance and the conductances */
    const double factors[] = {0.0, 3.1e-10, 4e-9};
    const double sizes[] = {1e-6, 20e-6, 1e-3};
    const double ms[] = {1.0, 3.0};
    for (int f = 0; f < 3; f++)
        for (int z = 0; z < 3; z++)
            for (int m = 0; m < 2; m++) {
                a[0] = factors[f]; a[1] = sizes[z]; a[2] = ms[m];
                emit("overlap_capacitance", 3, a, factors[f] * ms[m] * sizes[z]);
            }
    const double rs[] = {0.0, 1.0, 47.0, 1e4};
    for (int r = 0; r < 4; r++)
        for (int m = 0; m < 2; m++) {
            a[0] = rs[r]; a[1] = ms[m];
            emit("resistance_conductance", 2, a, rs[r] != 0 ? ms[m] / rs[r] : 0);
        }
    const double sheets[] = {0.0, 25.0, 700.0};
    const double squares[] = {0.0, 1.0, 12.5};
    for (int r = 0; r < 3; r++)
        for (int q = 0; q < 3; q++)
            for (int m = 0; m < 2; m++) {
                a[0] = sheets[r]; a[1] = squares[q]; a[2] = ms[m];
                emit("sheet_conductance", 3, a, (sheets[r] != 0 && squares[q] != 0) ? ms[m] / (sheets[r] * squares[q]) : 0);
            }
    return 0;
}
