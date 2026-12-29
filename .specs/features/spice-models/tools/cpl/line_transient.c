/* The fitted coupled line of fit.py in a reference circuit in time (stability.py runs it): the trapezoidal recursive
   convolution of every pole, the delays on the step grid, the near ends behind 50 ohms, the far ends 50 ohms (load 0),
   open (1), shorted (2) or 5 pF (3); line 1 driven by 1 V for the first `pulse` steps, then nothing.
       cc -O2 -o line_transient line_transient.c -lm
   Input: n, step [s], steps, load, pulse; Tv^T Tv; Tv; the delay of each mode in steps; then the admittance, the n
   propagations and the n current propagations, each as its pole count, its poles (re, im; a pair once, im > 0) and,
   entry by entry, its constant and residues (re, im). Output: the largest end voltage of each twentieth of the run. */
#include <complex.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>

#define LINES 3
#define POLES 24
#define HISTORY 4096

/* A function of the line: its poles, constants and residues, and the state of its convolution at each end. */
typedef struct {
    int count;
    double complex pole[POLES], keep[POLES], take[POLES];
    double weight[POLES];
    double constant[LINES][LINES];
    double complex residue[LINES][LINES][POLES];
    double complex state[2][POLES][LINES];
    double last[2][LINES];
} Function;

static int lines;
static double step;

static double number(void) {
    double value;
    if (scanf("%lf", &value) != 1) {
        fprintf(stderr, "the input ends early\n");
        exit(1);
    }
    return value;
}

static double complex complex_number(void) {
    double real = number();
    double imaginary = number();
    return real + I * imaginary;
}

static void read_function(Function *f) {
    f->count = (int)number();
    for (int p = 0; p < f->count; p++) {
        double complex x = complex_number();
        f->pole[p] = x;
        f->weight[p] = cimag(x) != 0.0 ? 2.0 : 1.0;
        f->keep[p] = (1.0 + step * x / 2.0) / (1.0 - step * x / 2.0);
        f->take[p] = (step / 2.0) / (1.0 - step * x / 2.0);
    }
    for (int j = 0; j < lines; j++)
        for (int k = 0; k < lines; k++) {
            f->constant[j][k] = number();
            for (int p = 0; p < f->count; p++) f->residue[j][k][p] = complex_number();
        }
}

/* The output of `f` at one end, for the poles' states `state` and the input `input` of this step. */
static void output(const Function *f, double complex state[POLES][LINES], const double *input, double *out) {
    for (int j = 0; j < lines; j++) {
        out[j] = 0.0;
        for (int k = 0; k < lines; k++) {
            out[j] += f->constant[j][k] * input[k];
            for (int p = 0; p < f->count; p++) out[j] += f->weight[p] * creal(f->residue[j][k][p] * state[p][k]);
        }
    }
}

/* Takes the input of this step into the states of one end; `out`, when given, is the output. */
static void advance(Function *f, int end, const double *input, double *out) {
    for (int p = 0; p < f->count; p++)
        for (int k = 0; k < lines; k++)
            f->state[end][p][k] = f->keep[p] * f->state[end][p][k] + f->take[p] * (f->last[end][k] + input[k]);
    for (int k = 0; k < lines; k++) f->last[end][k] = input[k];
    if (out) output(f, f->state[end], input, out);
}

/* The part of the output of this step that its input does not change. */
static void history(const Function *f, int end, double *out) {
    static const double nothing[LINES];
    double complex state[POLES][LINES];
    for (int p = 0; p < f->count; p++)
        for (int k = 0; k < lines; k++) state[p][k] = f->keep[p] * f->state[end][p][k] + f->take[p] * f->last[end][k];
    output(f, state, nothing, out);
}

/* The inverse of the constant matrix of the circuit, unknowns (vm1, vm2, im1, im2). */
static void invert(int size, double a[4 * LINES][8 * LINES]) {
    for (int i = 0; i < size; i++)
        for (int k = 0; k < size; k++) a[i][size + k] = i == k;
    for (int i = 0; i < size; i++) {
        int pivot = i;
        for (int r = i; r < size; r++)
            if (fabs(a[r][i]) > fabs(a[pivot][i])) pivot = r;
        for (int k = 0; k < 2 * size; k++) {
            double held = a[i][k];
            a[i][k] = a[pivot][k];
            a[pivot][k] = held;
        }
        double scale = a[i][i];
        for (int k = 0; k < 2 * size; k++) a[i][k] /= scale;
        for (int r = 0; r < size; r++) {
            double factor = r == i ? 0.0 : a[r][i];
            for (int k = 0; k < 2 * size; k++) a[r][k] -= factor * a[i][k];
        }
    }
}

int main(void) {
    static Function admittance, propagation[LINES], current_propagation[LINES];
    static double voltage[HISTORY][2][LINES], current[HISTORY][2][LINES], matrix[4 * LINES][8 * LINES];
    static const double rest[LINES];
    double coupling[LINES][LINES], modes[LINES][LINES], gain[LINES][LINES];
    int delay[LINES];
    lines = (int)number();
    step = number();
    long steps = (long)number();
    int load = (int)number();
    long pulse = (long)number();
    for (int i = 0; i < lines; i++)
        for (int k = 0; k < lines; k++) coupling[i][k] = number();
    for (int i = 0; i < lines; i++)
        for (int k = 0; k < lines; k++) modes[i][k] = number();
    for (int m = 0; m < lines; m++) delay[m] = (int)number();
    read_function(&admittance);
    for (int m = 0; m < lines; m++) read_function(&propagation[m]);
    for (int m = 0; m < lines; m++) read_function(&current_propagation[m]);

    int n = lines, size = 4 * lines;
    double capacitor = 2.0 * 5e-12 / step, far[4] = {1.0 / 50.0, 0.0, 0.0, capacitor};
    for (int i = 0; i < n; i++) {
        for (int k = 0; k < n; k++) {
            gain[i][k] = admittance.constant[i][k];
            for (int p = 0; p < admittance.count; p++)
                gain[i][k] += admittance.weight[p] * creal(admittance.residue[i][k][p] * admittance.take[p]);
            matrix[i][k] = matrix[n + i][n + k] = -gain[i][k];
            matrix[2 * n + i][k] = coupling[i][k] / 50.0;
            matrix[3 * n + i][n + k] = load == 2 ? i == k : coupling[i][k] * far[load];
        }
        matrix[i][2 * n + i] = matrix[n + i][3 * n + i] = matrix[2 * n + i][2 * n + i] = 1.0;
        matrix[3 * n + i][3 * n + i] = load != 2;
    }
    invert(size, matrix);

    double peak = 0.0;
    for (long s = 1; s <= steps; s++) {
        double wave[2][LINES] = {{0.0}}, right[4 * LINES] = {0.0}, solved[4 * LINES] = {0.0}, out[LINES];
        for (int end = 0; end < 2; end++) {
            double drawn[LINES];
            history(&admittance, end, drawn);
            for (int m = 0; m < n; m++) {
                long at = s - delay[m];
                advance(&propagation[m], end, at >= 0 ? voltage[at % HISTORY][1 - end] : rest, out);
                for (int j = 0; j < n; j++) wave[end][j] += out[j];
                advance(&current_propagation[m], end, at >= 0 ? current[at % HISTORY][1 - end] : rest, out);
                for (int j = 0; j < n; j++) drawn[j] -= out[j];
            }
            for (int j = 0; j < n; j++) {
                right[end * n + j] = drawn[j];
                for (int k = 0; k < n; k++) right[end * n + j] -= gain[j][k] * wave[end][k];
            }
        }
        for (int j = 0; j < n; j++) {
            right[2 * n + j] = s <= pulse ? modes[0][j] / 50.0 : 0.0;
            if (load == 3) {
                right[3 * n + j] = -current[(s - 1) % HISTORY][1][j];
                for (int k = 0; k < n; k++) right[3 * n + j] += capacitor * coupling[j][k] * voltage[(s - 1) % HISTORY][1][k];
            }
        }
        for (int i = 0; i < size; i++)
            for (int k = 0; k < size; k++) solved[i] += matrix[i][size + k] * right[k];
        for (int end = 0; end < 2; end++) {
            double input[LINES];
            for (int j = 0; j < n; j++) {
                voltage[s % HISTORY][end][j] = solved[end * n + j];
                current[s % HISTORY][end][j] = solved[(2 + end) * n + j];
                input[j] = solved[end * n + j] - wave[end][j];
            }
            advance(&admittance, end, input, NULL);
            for (int i = 0; i < n; i++) {
                double physical = 0.0;
                for (int k = 0; k < n; k++) physical += modes[i][k] * solved[end * n + k];
                peak = fmax(peak, fabs(physical));
            }
        }
        if (s % (steps / 20) == 0) {
            printf("%.1e ", peak);
            peak = 0.0;
        }
    }
    printf("\n");
    return 0;
}
