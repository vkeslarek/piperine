/* The C original of the functions of `std::spice::junction`, and the grid of `grid.tsv`.
 *
 * Provenance: every function body below is the text of the lines of ngspice-47 (tag ngspice-47, commit a80f6e3, the checkout
 * ~/Git/ngspice-47) named above it, copied with their variable names; only the structure around them (a function
 * header, the constants of `src/include/ngspice/const.h`) is added. `grid.tsv` is this program's output, computed once:
 *
 *     gcc -O0 -ffp-contract=off -o reference reference.c -lm && ./reference > grid.tsv
 *
 * gcc 14.2.0, x86-64. The comparison test is `tests/parity/spice/diode.rs`.
 */
#include <math.h>
#include <stdio.h>

#define CHARGE 1.6021766208e-19                       /* const.h:32 */
#define CONSTboltz 1.38064852e-23                     /* const.h:37 */
#define CONSTCtoK 273.15                              /* const.h:29 */
#define REFTEMP (27.0 + CONSTCtoK)                    /* const.h:54 */
#define CONSTKoverQ (CONSTboltz / CHARGE)             /* main.c: CONSTKoverQ = CONSTboltz / CHARGE */
#define CONSTroot2 1.4142135623730950488016887242097  /* main.c */
#define CKTreltol 1e-3                                /* the default RELTOL */

static void emit(const char *name, int count, const double *arguments, double result) {
    printf("%s", name);
    for (int i = 0; i < count; i++) printf("\t%.17g", arguments[i]);
    printf("\t%.17g\n", result);
}

/* diotemp.c: egfet, the tlev 2 branch (and the first with the silicon constants) */
static double egfet_of(double Temp, double act, double first, double second) {
    return act - (first * Temp * Temp) / (Temp + second);
}

/* diotemp.c: fact2 .. pbfact */
static double pbfact_of(double Temp, double egfet) {
    double vt = CONSTKoverQ * Temp;
    double fact2 = Temp / REFTEMP;
    double arg = -egfet / (2 * CONSTboltz * Temp) + 1.1150877 / (CONSTboltz * (REFTEMP + REFTEMP));
    return -2 * vt * (1.5 * log(fact2) + CHARGE * arg);
}

/* diotemp.c: arg1 .. pbfact1 (at the nominal temperature) and pbo */
static double pbo_of(double pot, double nom, double egfet1) {
    double vtnom = CONSTKoverQ * nom;
    double arg1 = -egfet1 / (CONSTboltz * 2 * nom) + 1.1150877 / (2 * CONSTboltz * REFTEMP);
    double fact1 = nom / REFTEMP;
    double pbfact1 = -2 * vtnom * (1.5 * log(fact1) + CHARGE * arg1);
    return (pot - pbfact1) / fact1;
}

/* diotemp.c, `if (model->DIOtlevc == 0)`: tJctPot, then tJctCap */
static double tjctpot(double pot, double nom, double Temp, double egfet1, double egfet) {
    double pbo = pbo_of(pot, nom, egfet1);
    double fact2 = Temp / REFTEMP;
    return pbfact_of(Temp, egfet) + fact2 * pbo;
}
static double tjctcap(double cap, double grading, double pot, double nom, double Temp, double egfet1, double egfet) {
    double pbo = pbo_of(pot, nom, egfet1);
    double gmaold = (pot - pbo) / pbo;
    double tJctCap = cap / (1 + grading * (400e-6 * (nom - REFTEMP) - gmaold));
    double tJctPot = tjctpot(pot, nom, Temp, egfet1, egfet);
    double gmanew = (tJctPot - pbo) / pbo;
    tJctCap *= 1 + grading * (400e-6 * (Temp - REFTEMP) - gmanew);
    return tJctCap;
}

/* diotemp.c, the tlev 0 and 1 branch: tSatCur / satCur / (area m) */
static double satfactor_linear(double Temp, double nom, double act, double emission, double exponent) {
    double vt = CONSTKoverQ * Temp;
    double vte = emission * vt;
    double lnTRatio = log(Temp / nom);
    double arg1 = ((Temp / nom) - 1) * act / vte;
    double arg2 = exponent / emission * lnTRatio;
    return exp(arg1 + arg2);
}
/* diotemp.c, the tlev 2 branch */
static double satfactor_gap(double Temp, double nom, double egfet1, double egfet, double emission, double exponent) {
    double vt = CONSTKoverQ * Temp;
    double vte = emission * vt;
    double vtnom = CONSTKoverQ * nom;
    double lnTRatio = log(Temp / nom);
    double arg0 = egfet1 / (emission * vtnom);
    double arg1 = egfet / vte;
    double arg2 = exponent / emission * lnTRatio;
    return exp(arg0 - arg1 + arg2);
}

/* diotemp.c: DIOtVcrit */
static double vcrit_of(double vte, double sat) { return vte * log(vte / (CONSTroot2 * sat)); }

/* diotemp.c: xfc, f1, f2, f3; dioload.c: deplcharge, deplcap */
static double deplcharge_of(double vd, double czero, double pot, double grading, double fc) {
    double xfc = log(1 - fc);
    double tF1 = pot * (1 - exp((1 - grading) * xfc)) / (1 - grading);
    double tDepCap = fc * pot;
    double tF2 = exp((1 + grading) * xfc);
    double tF3 = 1 - fc * (1 + grading);
    if (vd < tDepCap) {
        double arg = 1 - vd / pot;
        double sarg = exp(-grading * log(arg));
        return pot * czero * (1 - arg * sarg) / (1 - grading);
    } else {
        double czof2 = czero / tF2;
        return czero * tF1 + czof2 * (tF3 * (vd - tDepCap) + (grading / (pot + pot)) * (vd * vd - tDepCap * tDepCap));
    }
}
static double deplcap_of(double vd, double czero, double pot, double grading, double fc) {
    double xfc = log(1 - fc);
    double tDepCap = fc * pot;
    double tF2 = exp((1 + grading) * xfc);
    double tF3 = 1 - fc * (1 + grading);
    if (vd < tDepCap) {
        double arg = 1 - vd / pot;
        double sarg = exp(-grading * log(arg));
        return czero * sarg;
    } else {
        double czof2 = czero / tF2;
        return czof2 * (tF3 + grading * vd / pot);
    }
}

/* diotemp.c: the breakdown matching, from `cbv < totalSatCur * tBreakdownVoltage/vt` to `matched:` */
static double xbv_of(double tBreakdownVoltage, double cbv, double totalSatCur, double vt, double brkdEmissionCoeff) {
    double xbv, xcbv, tol;
    int iter;
    if (cbv < totalSatCur * tBreakdownVoltage / vt) {
        xbv = tBreakdownVoltage;
    } else {
        tol = CKTreltol * cbv;
        xbv = tBreakdownVoltage - brkdEmissionCoeff * vt * log(1 + cbv / totalSatCur);
        for (iter = 0; iter < 25; iter++) {
            xbv = tBreakdownVoltage - brkdEmissionCoeff * vt * log(cbv / totalSatCur + 1 - xbv / vt);
            xcbv = totalSatCur * (exp((tBreakdownVoltage - xbv) / (brkdEmissionCoeff * vt)) - 1 + xbv / vt);
            if (fabs(xcbv - cbv) <= tol) goto matched;
        }
    }
matched:
    return xbv;
}

/* devsup.c: DEVlimitlog (the NaN notice of stderr is not part of the value) */
static double limitlog_of(double deltemp, double deltemp_old, double LIM_TOL) {
    if (isnan(deltemp) || isnan(deltemp_old)) { deltemp = 0.0; }
    if (deltemp > deltemp_old + LIM_TOL) {
        deltemp = deltemp_old + LIM_TOL + log10((deltemp - deltemp_old) / LIM_TOL);
    } else if (deltemp < deltemp_old - LIM_TOL) {
        deltemp = deltemp_old - LIM_TOL - log10((deltemp_old - deltemp) / LIM_TOL);
    }
    return deltemp;
}

int main(void) {
    const double kelvins[] = {233.15, 273.15, 300.15, 323.15, 358.15, 398.15};
    const double nominals[] = {290.0, 300.15, 320.0};
    const double potentials[] = {0.4, 0.7, 1.0, 1.3};
    const double gradings[] = {0.33, 0.5, 0.75};
    for (int t = 0; t < 6; t++) for (int n = 0; n < 3; n++) {
        double T = kelvins[t], Tn = nominals[n];
        double gap_silicon = egfet_of(T, 1.16, 7.02e-4, 1108.0), gap_silicon_nom = egfet_of(Tn, 1.16, 7.02e-4, 1108.0);
        double gap_model = egfet_of(T, 1.2, 4.73e-4, 636.0), gap_model_nom = egfet_of(Tn, 1.2, 4.73e-4, 636.0);
        { double a[] = {1.16, 7.02e-4, 1108.0, T}; emit("band_gap_energy", 4, a, gap_silicon); }
        { double a[] = {T, gap_silicon}; emit("built_in_potential_shift", 2, a, pbfact_of(T, gap_silicon)); }
        for (int p = 0; p < 4; p++) {
            { double a[] = {potentials[p], Tn, gap_silicon_nom}; emit("reference_potential", 3, a, pbo_of(potentials[p], Tn, gap_silicon_nom)); }
            { double a[] = {potentials[p], Tn, T, gap_silicon_nom, gap_silicon}; emit("potential_at_temperature", 5, a, tjctpot(potentials[p], Tn, T, gap_silicon_nom, gap_silicon)); }
            { double a[] = {potentials[p], Tn, T, gap_model_nom, gap_model}; emit("potential_at_temperature", 5, a, tjctpot(potentials[p], Tn, T, gap_model_nom, gap_model)); }
            for (int g = 0; g < 3; g++) {
                double a[] = {3.3e-12, gradings[g], potentials[p], Tn, T, gap_silicon_nom, gap_silicon};
                emit("capacitance_at_temperature", 7, a, tjctcap(3.3e-12, gradings[g], potentials[p], Tn, T, gap_silicon_nom, gap_silicon));
            }
            { double a[] = {potentials[p], 1.5e-3, T}; emit("linear_potential", 3, a, potentials[p] - 1.5e-3 * (T - REFTEMP)); }
            { double a[] = {3.3e-12, 2.0e-3, T}; emit("linear_capacitance", 3, a, 3.3e-12 * (1 + 2.0e-3 * (T - REFTEMP))); }
        }
        const double emissions[] = {1.0, 1.7, 30.0};
        for (int e = 0; e < 3; e++) {
            { double a[] = {T, Tn, 1.11, emissions[e], 3.0}; emit("saturation_factor_linear", 5, a, satfactor_linear(T, Tn, 1.11, emissions[e], 3.0)); }
            { double a[] = {T, Tn, gap_model_nom, gap_model, emissions[e], 3.0}; emit("saturation_factor_band_gap", 6, a, satfactor_gap(T, Tn, gap_model_nom, gap_model, emissions[e], 3.0)); }
        }
        { double a[] = {T}; emit("thermal_voltage", 1, a, CONSTKoverQ * T); }
    }
    const double emission_voltages[] = {0.02585, 0.0439, 0.775};
    const double saturations[] = {1e-16, 1e-14, 3e-12};
    for (int e = 0; e < 3; e++) for (int s = 0; s < 3; s++) {
        double a[] = {emission_voltages[e], saturations[s]};
        emit("critical_voltage", 2, a, vcrit_of(emission_voltages[e], saturations[s]));
    }
    const double voltages[] = {-5.0, -1.0, 0.0, 0.2, 0.34, 0.35, 0.5, 0.7, 1.2};
    const double coefficients[] = {0.2, 0.5, 0.9};
    for (int v = 0; v < 9; v++) for (int p = 0; p < 3; p++) for (int g = 0; g < 3; g++) for (int c = 0; c < 3; c++) {
        double a[] = {voltages[v], 2.2e-12, potentials[p], gradings[g], coefficients[c]};
        emit("depletion_charge", 5, a, deplcharge_of(voltages[v], 2.2e-12, potentials[p], gradings[g], coefficients[c]));
        emit("depletion_capacitance", 5, a, deplcap_of(voltages[v], 2.2e-12, potentials[p], gradings[g], coefficients[c]));
    }
    const double breakdowns[] = {5.1, 12.0, 100.0};
    const double currents[] = {1e-3, 1e-6, 1e-12, 1e-20};
    for (int b = 0; b < 3; b++) for (int i = 0; i < 4; i++) for (int s = 0; s < 3; s++) for (int t = 0; t < 3; t++) {
        double vt = CONSTKoverQ * kelvins[t + 1];
        double a[] = {breakdowns[b], currents[i], saturations[s], vt, 1.0 + 0.5 * t};
        emit("matched_breakdown_voltage", 5, a, xbv_of(breakdowns[b], currents[i], saturations[s], vt, 1.0 + 0.5 * t));
    }
    const double rises[] = {-300.0, -150.0, -20.0, 0.0, 20.0, 99.0, 100.0, 150.0, 1500.0};
    const double olds[] = {0.0, 25.0, -40.0};
    for (int r = 0; r < 9; r++) for (int o = 0; o < 3; o++) {
        double a[] = {rises[r], olds[o], 100.0};
        emit("limitlog", 3, a, limitlog_of(rises[r], olds[o], 100.0));
    }
    const double fixed[] = {-40.0, 0.0, 25.0, 100.0, 1500.0};
    for (int f = 0; f < 5; f++) {
        double a[] = {fixed[f], fixed[f], 100.0};
        emit("limitlog", 3, a, limitlog_of(fixed[f], fixed[f], 100.0));
    }
    return 0;
}
