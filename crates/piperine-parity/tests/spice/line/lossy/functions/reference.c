/* The C original of the kernels of ngspice's lossy line `ltra` (`std::spice::line::lossy`), and the grid of `grid.tsv`.
 *
 * Provenance: the functions `bessI0` to `LTRArcH3dashTwiceIntFunc` and `LTRAstraightLineCheck` are the text of ngspice-47
 * `src/spicelib/devices/ltra/ltramisc.c` (tag ngspice-47, the checkout ~/Git/ngspice-47), copied verbatim. `rc_h2` and
 * `rc_h3` are the expressions `LTRArcCoeffsSetup` evaluates (its `temp >= 100.0 ? 0.0 : erfc(...)` cut); `max_safe_step`
 * is the search of `ltratemp.c` (lines 93-124). The two quadratures `rlc_h2_twice` and `rlc_h3_twice` are NOT ngspice's:
 * ngspice has no closed form for these two kernels and integrates a linear interpolation of them on its own step grid
 * (`twiceintlinfunc`, `intlinfunc` in `LTRArlcCoeffsSetup`); they are the library's rule (ten-point Gauss-Legendre in
 * q, the lag being delay + (time - delay) q^2, on a panel per 6 of the Bessel argument) written in C, so their rows hold the transcription, not agreement with ngspice
 * (spice-models SC20). `grid.tsv` is this program's output, computed once:
 *
 *     gcc -O0 -ffp-contract=off -o reference reference.c -lm && ./reference > grid.tsv
 *
 * The comparison test is `tests/parity/spice/line.rs`.
 */
#include <math.h>
#include <stdio.h>

#define NG_IGNORE(x) (void)x

static double
bessI0(double x)
{
  double ax, ans;
  double y;

  if ((ax = fabs(x)) < 3.75) {
    y = x / 3.75;
    y *= y;
    ans = 1.0 + y * (3.5156229 + y * (3.0899424 + y * (1.2067492
		+ y * (0.2659732 + y * (0.360768e-1 + y * 0.45813e-2)))));
  } else {
    y = 3.75 / ax;
    ans = (exp(ax) / sqrt(ax)) * (0.39894228 + y * (0.1328592e-1
	    + y * (0.225319e-2 + y * (-0.157565e-2 + y * (0.916281e-2
			+ y * (-0.2057706e-1 + y * (0.2635537e-1 + y * (-0.1647633e-1
				    + y * 0.392377e-2))))))));
  }
  return (ans);
}

static double
bessI1(double x)
{
  double ax, ans;
  double y;

  if ((ax = fabs(x)) < 3.75) {
    y = x / 3.75;
    y *= y;
    ans = ax * (0.5 + y * (0.87890594 + y * (0.51498869 + y * (0.15084934
		    + y * (0.2658733e-1 + y * (0.301532e-2 + y * 0.32411e-3))))));
  } else {
    y = 3.75 / ax;
    ans = 0.2282967e-1 + y * (-0.2895312e-1 + y * (0.1787654e-1
	    - y * 0.420059e-2));
    ans = 0.39894228 + y * (-0.3988024e-1 + y * (-0.362018e-2
	    + y * (0.163801e-2 + y * (-0.1031555e-1 + y * ans))));
    ans *= (exp(ax) / sqrt(ax));
  }
  return (x < 0.0 ? -ans : ans);
}

static double
bessI1xOverX(double x)
{
  double ax, ans;
  double y;

  if ((ax = fabs(x)) < 3.75) {
    y = x / 3.75;
    y *= y;
    ans = 0.5 + y * (0.87890594 + y * (0.51498869 + y * (0.15084934
		+ y * (0.2658733e-1 + y * (0.301532e-2 + y * 0.32411e-3)))));
  } else {
    y = 3.75 / ax;
    ans = 0.2282967e-1 + y * (-0.2895312e-1 + y * (0.1787654e-1
	    - y * 0.420059e-2));
    ans = 0.39894228 + y * (-0.3988024e-1 + y * (-0.362018e-2
	    + y * (0.163801e-2 + y * (-0.1031555e-1 + y * ans))));
    ans *= (exp(ax) / (ax * sqrt(ax)));
  }
  return (ans);
}

double
LTRArlcH2Func(double time, double T, double alpha, double beta)
{
  double besselarg, exparg, returnval;

  /*
   * result = 0, time < T = (alpha*T*e^{-beta*time})/sqrt(t^2 - T^2) *
   * I_1(alpha*sqrt(t^2 - T^2)), time >= T
   */

  if (alpha == 0.0)
    return (0.0);
  if (time < T)
    return (0.0);

  if (time != T) {
    besselarg = alpha * sqrt(time * time - T * T);
  } else {
    besselarg = 0.0;
  }
  exparg = -beta * time;

  returnval = alpha * alpha * T * exp(exparg) * bessI1xOverX(besselarg);
  return (returnval);
}

double
LTRArlcH3dashFunc(double time, double T, double alpha, double beta)
{
  double exparg, besselarg, returnval;

  /*
   * result = 0, time < T = alpha*e^{-beta*time}*(t/sqrt(t^2-T^2)*
   * I_1(alpha*sqrt(t^2-T^2)) - I_0(alpha*sqrt(t^2-T^2)))
   */

  if (alpha == 0.0)
    return (0.0);
  if (time < T)
    return (0.0);

  exparg = -beta * time;
  if (time != T) {
    besselarg = alpha * sqrt(time * time - T * T);
  } else {
    besselarg = 0.0;
  }

  returnval = alpha * time * bessI1xOverX(besselarg) - bessI0(besselarg);
  returnval *= alpha * exp(exparg);
  return (returnval);
}

/*
 * LTRArlcH1dashTwiceIntFunc - twice repeated integral of h1dash for the
 * special case of G = 0
 */

double
LTRArlcH1dashTwiceIntFunc(double time, double beta)
{
  double arg, returnval;

  /*
   * result = time * e^{- beta*time} * {I_0(beta*time) + I_1(beta*time)} -
   * time
   */

  if (beta == 0.0)
    return (time);
  arg = beta * time;
  if (arg == 0.0)
    return (0.0);

  returnval = (bessI1(arg) + bessI0(arg)) * time * exp(-arg) - time;
  return (returnval);
}

/*
 * LTRArlcH3dashIntFunc - twice repeated integral of h1dash for the special
 * case of G = 0
 */

double
LTRArlcH3dashIntFunc(double time, double T, double beta)
{
  double exparg, besselarg;
  double returnval;

  if (time <= T)
    return (0.0);
  if (beta == 0.0)
    return (0.0);
  exparg = -beta * time;
  besselarg = beta * sqrt(time * time - T * T);
  returnval = exp(exparg) * bessI0(besselarg) - exp(-beta * T);
  return (returnval);
}


double
LTRArcH1dashTwiceIntFunc(double time, double cbyr)
{

  return (sqrt(4 * cbyr * time / M_PI));
}




double
LTRArcH2TwiceIntFunc(double time, double rclsqr)
{
  double temp;

  if (time != 0.0) {
    temp = rclsqr / (4 * time);
    return ((time + rclsqr * 0.5) * erfc(sqrt(temp)) - sqrt(time * rclsqr / M_PI) * exp(-temp));
  } else {
    return (0.0);
  }
}



double
LTRArcH3dashTwiceIntFunc(double time, double cbyr, double rclsqr)
{
  double temp;

  if (time != 0.0) {
    temp = rclsqr / (4 * time);
    temp = 2 * sqrt(time / M_PI) * exp(-temp) - sqrt(rclsqr) * erfc(sqrt(temp));
    return (sqrt(cbyr) * temp);
  } else {
    return (0.0);
  }
}


int
LTRAstraightLineCheck(double x1, double y1, double x2, double y2, double x3, double y3, double reltol, double abstol)
{
  /*
   * double asqr, bsqr, csqr, c, c1sqr; double htsqr;
   */
  double TRarea, QUADarea1, QUADarea2, QUADarea3, area;

  /*
   * asqr = (x2-x1)*(x2-x1) + (y2-y1)*(y2-y1); bsqr = (x3-x2)*(x3-x2) +
   * (y3-y2)*(y3-y2); csqr = (x3-x1)*(x3-x1) + (y3-y1)*(y3-y1); c =
   * sqrt(csqr); c1sqr = (asqr - bsqr + csqr)/(2*c); c1sqr *= c1sqr; htsqr =
   * asqr - c1sqr; TRarea = c*sqrt(htsqr)*0.5;
   */
  /*
   * this should work if y1,y2,y3 all have the same sign and x1,x2,x3 are in
   * increasing order
   */

  QUADarea1 = (fabs(y2) + fabs(y1)) * 0.5 * fabs(x2 - x1);
  QUADarea2 = (fabs(y3) + fabs(y2)) * 0.5 * fabs(x3 - x2);
  QUADarea3 = (fabs(y3) + fabs(y1)) * 0.5 * fabs(x3 - x1);
  TRarea = fabs(QUADarea3 - QUADarea1 - QUADarea2);
  area = QUADarea1 + QUADarea2;
  if (area * reltol + abstol > TRarea)
    return (1);
  else
    return (0);
}



static double rc_h2(double time, double rclsqr) {
  double temp, temp2;
  if (time == 0.0) return 0.0;
  temp = rclsqr / (4 * time);
  temp2 = (temp >= 100.0 ? 0.0 : erfc(sqrt(temp)));
  return (time + rclsqr * 0.5) * temp2 - sqrt(time * rclsqr / M_PI) * exp(-temp);
}

static double rc_h3(double time, double cbyr, double rclsqr) {
  double temp, temp2;
  if (time == 0.0) return 0.0;
  temp = rclsqr / (4 * time);
  temp2 = (temp >= 100.0 ? 0.0 : erfc(sqrt(temp)));
  return sqrt(cbyr) * (2 * sqrt(time / M_PI) * exp(-temp) - sqrt(rclsqr) * temp2);
}

static double max_safe_step(double td, double alpha, double beta, double reltol, double abstol) {
  double xbig, xsmall, xmid, y1big, y1small, y1mid;
  int done = 0, maxiter = 50, iters = 0;
  xbig = td + 9 * td;
  xsmall = td;
  xmid = 0.5 * (xbig + xsmall);
  y1small = LTRArlcH2Func(xsmall, td, alpha, beta);
  for (;;) {
    iters++;
    y1big = LTRArlcH2Func(xbig, td, alpha, beta);
    y1mid = LTRArlcH2Func(xmid, td, alpha, beta);
    done = LTRAstraightLineCheck(xbig, y1big, xmid, y1mid, xsmall, y1small, reltol, abstol) +
           LTRAstraightLineCheck(xbig, y1big, xmid, y1mid, xsmall, y1small, reltol, abstol);
    if ((done == 2) || (iters > maxiter)) break;
    xbig = xmid;
    xmid = 0.5 * (xbig + xsmall);
  }
  return xbig - td;
}

static const double nodes[10] = {-0.9739065285171717, -0.8650633666889845, -0.6794095682990244, -0.4333953941292472, -0.14887433898163122, 0.14887433898163122, 0.4333953941292472, 0.6794095682990244, 0.8650633666889845, 0.9739065285171717};
static const double weights[10] = {0.06667134430868814, 0.1494513491505806, 0.21908636251598204, 0.26926671930999635, 0.29552422471475287, 0.29552422471475287, 0.26926671930999635, 0.21908636251598204, 0.1494513491505806, 0.06667134430868814};

static double panels(double time, double delay, double beta) {
  return fmin(fmax(ceil(beta * sqrt(time * time - delay * delay) / 6.0), 1.0), 64.0);
}

static double rlc_h2_twice(double time, double delay, double alpha, double beta) {
  double sum = 0.0, half;
  if (time <= delay) return 0.0;
  half = 0.5 / panels(time, delay, alpha);
  for (int panel = 0; panel < (int) panels(time, delay, alpha); panel++)
    for (int k = 0; k < 10; k++) {
      double q = (2.0 * panel + 1.0 + nodes[k]) * half;
      double u = delay + (time - delay) * q * q;
      sum = sum + weights[k] * q * (time - u) * LTRArlcH2Func(u, delay, alpha, beta);
    }
  return 2.0 * (time - delay) * half * sum;
}

static double rlc_h3_twice(double time, double delay, double beta) {
  double sum = 0.0, half;
  if (time <= delay) return 0.0;
  half = 0.5 / panels(time, delay, beta);
  for (int panel = 0; panel < (int) panels(time, delay, beta); panel++)
    for (int k = 0; k < 10; k++) {
      double q = (2.0 * panel + 1.0 + nodes[k]) * half;
      sum = sum + weights[k] * q * LTRArlcH3dashIntFunc(delay + (time - delay) * q * q, delay, beta);
    }
  return 2.0 * (time - delay) * half * sum;
}

static void row(const char *name, int count, const double *a, double value) {
  printf("%s", name);
  for (int i = 0; i < count; i++) printf("\t%.17g", a[i]);
  printf("\t%.17g\n", value);
}

int main(void) {
  /* the lines: the ltra1_1_line deck (RLC), a board trace (RLC), an on-chip RC wire */
  const double r[2] = {12.45, 100.0}, l[2] = {8.972e-9, 3.0e-7}, c[2] = {0.468e-12, 1.0e-10}, len[2] = {16.0, 0.5};
  const double bessel[] = {-5.0, -1.0, 0.0, 0.3, 1.0, 3.7, 3.75, 3.8, 10.0, 50.0};
  for (int i = 0; i < 10; i++) {
    row("bessel_i0", 1, &bessel[i], bessI0(bessel[i]));
    row("bessel_i1", 1, &bessel[i], bessI1(bessel[i]));
    row("bessel_i1_over_x", 1, &bessel[i], bessI1xOverX(bessel[i]));
  }
  for (int k = 0; k < 2; k++) {
    double td = sqrt(l[k] * c[k]) * len[k], alpha = 0.5 * r[k] / l[k];
    const double lags[] = {0.0, 0.3, 0.999, 1.0, 1.001, 1.5, 2.0, 5.0, 20.0, 200.0};
    for (int i = 0; i < 10; i++) {
      double t = lags[i] * td;
      double a4[4] = {t, td, alpha, alpha}, a2[2] = {t, alpha}, a3[3] = {t, td, alpha};
      row("rlc_h2", 4, a4, LTRArlcH2Func(t, td, alpha, alpha));
      row("rlc_h3_dash", 4, a4, LTRArlcH3dashFunc(t, td, alpha, alpha));
      row("rlc_h1_dash_twice_integral", 2, a2, LTRArlcH1dashTwiceIntFunc(t, alpha));
      row("rlc_h3_dash_integral", 3, a3, LTRArlcH3dashIntFunc(t, td, alpha));
      row("rlc_h2_twice_integral", 4, a4, rlc_h2_twice(t, td, alpha, alpha));
      row("rlc_h3_dash_twice_integral", 3, a3, rlc_h3_twice(t, td, alpha));
    }
    const double tolerances[][2] = {{1e-3, 1e-12}, {1e-2, 1e-9}};
    for (int j = 0; j < 2; j++) {
      double a5[5] = {td, alpha, alpha, tolerances[j][0], tolerances[j][1]};
      row("rlc_max_safe_step", 5, a5, max_safe_step(td, alpha, alpha, tolerances[j][0], tolerances[j][1]));
    }
  }
  {
    double rr = 1.0e3, cc = 1.0e-10, ll = 1.0e-3;
    double cbyr = cc / rr, rclsqr = rr * cc * ll * ll;
    const double lags[] = {0.0, 1e-15, 1e-13, 1e-12, 1e-11, 1e-10, 1e-9, 1e-8};
    for (int i = 0; i < 8; i++) {
      double a2[2] = {lags[i], cbyr}, b2[2] = {lags[i], rclsqr}, a3[3] = {lags[i], cbyr, rclsqr};
      row("rc_h1_dash_twice_integral", 2, a2, LTRArcH1dashTwiceIntFunc(lags[i], cbyr));
      row("rc_h2_twice_integral", 2, b2, rc_h2(lags[i], rclsqr));
      row("rc_h3_dash_twice_integral", 3, a3, rc_h3(lags[i], cbyr, rclsqr));
    }
  }
  return 0;
}
