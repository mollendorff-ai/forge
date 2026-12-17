"""The financial functions' edges, by hand: dated flows, two roots, a zero
rate and payments at the start, the discount securities and ACCRINT on each
basis (roadmap AU-MAP-FINANCIAL).

    FORGE=../../target/release/forge python3 -I finedge.py

Each case's figure was written before reading Forge's code or tests, from:

- Excel's pages, their worked examples quoted with the digits they print (a
  case with a tolerance of half the last digit), and their rules: XNPV and
  XIRR "If any number in dates precedes the starting date ... #NUM!", "values
  and dates contain a different number of values ... #NUM!", "nonnumeric ...
  #VALUE!", XIRR "at least one positive cash flow and one negative cash flow",
  dates "truncated to integers"; CUMIPMT and CUMPRINC "rate <= 0, nper <= 0,
  or pv <= 0 ... #NUM!", "start_period < 1, end_period < 1, or start_period >
  end_period ... #NUM!", "type is any number other than 0 or 1 ... #NUM!";
  PRICEDISC and YIELDDISC "settlement >= maturity ... #NUM!", "discount <= 0
  or redemption <= 0 ... #NUM!", "basis < 0 or basis > 4 ... #NUM!", basis
  and dates truncated; ACCRINT "rate <= 0 or par <= 0 ... #NUM!", "frequency
  is any number other than 1, 2, or 4 ... #NUM!", "issue >= settlement ...
  #NUM!", par omitted is 1,000, calc_method FALSE accrues from first_interest;
  EFFECT "npery is truncated", "nominal_rate <= 0 or npery < 1 ... #NUM!";
  IPMT and PPMT a period outside 1 to nper is #NUM!.
- Python, the closed forms written below (Excel's PV equation, the period's
  balance for IPMT, the quasi-coupon periods for ACCRINT, the day counts of
  each basis as Excel's YEARFRAC defines them), and numpy's polynomial roots
  for flows with more than one rate of return.

IRR, RATE and XIRR with two roots: Excel's pages say the answer depends on
the guess ("If IRR gives ... a result not close to what you expected, try
again with a different value for guess"), and Excel's solver is Newton's
method, so each case's figure is the root Newton's method reaches from the
guess (root_from below); in every case here it is also the root nearest
the guess.

A fresh agent (Sonnet 5.5, 2026-12-10), given the formulas alone, computed
the 107 derived figures from Excel's documented rules: each agrees to 1E-8.

Scalar cases also go through forge export's workbook, recalculated by
LibreOffice 26.2 and Gnumeric (harness.run), each judged against the same
figure; a case Forge refuses as a model (a refusal, not an error value) is
run alone and judged on Forge only. An error on any side is -999999 (E).

ASK lists the cases no page settles, asked of the maintainer's Excel in
excel_asked.py, while they wait: they print every side's answer and no
verdict (round financial was answered on 2026-12-12 and its cases now carry
Excel's figures). HELD names the roadmap item that holds a difference already filed;
NOT_A_JUDGE the engines that are no judge of a case, with the reason.
"""
import calendar, datetime as dt, math, os, re, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from harness import ERR, FORGE, run, to_num
import numpy as np

E = ERR
BASE = dt.date(1899, 12, 30)


def serial(y, m, d):
    return (dt.date(y, m, d) - BASE).days


# ── Excel's PV equation and its closed forms ────────────────────────────────
# pv * (1 + r)^n + pmt * (1 + r * type) * ((1 + r)^n - 1) / r + fv = 0, and
# pv + pmt * n + fv = 0 at a rate of 0 (Excel's PV page).
def fv_(r, n, pmt, pv=0, t=0):
    if r == 0: return -(pv + pmt * n)
    g = (1 + r) ** n
    return -(pv * g + pmt * (1 + r * t) * (g - 1) / r)


def pv_(r, n, pmt, fv=0, t=0):
    if r == 0: return -(fv + pmt * n)
    g = (1 + r) ** n
    return -(fv + pmt * (1 + r * t) * (g - 1) / r) / g


def pmt_(r, n, pv, fv=0, t=0):
    if r == 0: return -(pv + fv) / n
    g = (1 + r) ** n
    return -(pv * g + fv) * r / ((1 + r * t) * (g - 1))


def nper_(r, pmt, pv, fv=0, t=0):
    if r == 0: return -(pv + fv) / pmt
    a = pmt * (1 + r * t) / r
    return math.log((a - fv) / (a + pv)) / math.log(1 + r)


def ipmt_(r, per, n, pv, fv=0, t=0):
    """The interest of period per: the rate on the balance the period starts
    with. Payments at the start (type 1) pay the first one before any
    interest, so period 1's interest is 0, and period k's is the rate on the
    balance after k - 1 payments, the last made at the start of period k - 1."""
    p = pmt_(r, n, pv, fv, t)
    if t == 0:
        return fv_(r, per - 1, p, pv, 0) * r
    if per == 1:
        return 0.0
    # balance after per - 1 payments at the start: the future value of the
    # loan at the start of period per - 1, less that period's payment
    return (fv_(r, per - 2, p, pv, 1) - p) * r


def ppmt_(r, per, n, pv, fv=0, t=0):
    return pmt_(r, n, pv, fv, t) - ipmt_(r, per, n, pv, fv, t)


def npv_(r, flows):
    return sum(v / (1 + r) ** (i + 1) for i, v in enumerate(flows))


def xnpv_(r, flows, dates):
    d0 = int(dates[0])
    return sum(v / (1 + r) ** ((int(d) - d0) / 365) for v, d in zip(flows, dates))


def root_from(f, guess, h=1e-7):
    """Newton's method from the guess, as Excel's IRR, RATE and XIRR are
    documented to iterate; the derivative by a central difference."""
    x = guess
    for _ in range(200):
        fx = f(x)
        d = (f(x + h) - f(x - h)) / (2 * h)
        step = fx / d
        x -= step
        if abs(step) < 1e-15 * max(1, abs(x)):
            break
    return x


def irr_roots(flows):
    """Every rate of return of the flows: the real roots x = 1 + r > 0 of
    sum c_i x^(n - i) = 0."""
    xs = np.roots(flows)
    return sorted(float(x.real) - 1 for x in xs if abs(x.imag) < 1e-12 and x.real > 0)


def mirr_(flows, frate, rrate):
    n = len(flows)
    pos = [v if v > 0 else 0 for v in flows]
    neg = [v if v < 0 else 0 for v in flows]
    fvpos = -npv_(rrate, pos) * (1 + rrate) ** n
    pvneg = npv_(frate, neg) * (1 + frate)
    return (fvpos / pvneg) ** (1 / (n - 1)) - 1


# ── Day counts (Excel's YEARFRAC, PRICEDISC and ACCRINT bases) ──────────────
def days360_us(a, b):
    """Basis 0, US (NASD) 30/360, as Excel's basis 0 counts: the last day of
    February counts as the 30th when both dates are, or the first is."""
    d1, d2 = a.day, b.day
    last_feb = lambda x: x.month == 2 and x.day == calendar.monthrange(x.year, 2)[1]
    if last_feb(a) and last_feb(b): d2 = 30
    if last_feb(a): d1 = 30
    if d2 == 31 and d1 >= 30: d2 = 30
    if d1 == 31: d1 = 30
    return (b.year - a.year) * 360 + (b.month - a.month) * 30 + d2 - d1


def days360_eu(a, b):
    d1, d2 = min(a.day, 30), min(b.day, 30)
    return (b.year - a.year) * 360 + (b.month - a.month) * 30 + d2 - d1


def year_length_basis1(a, b):
    """Excel's YEARFRAC basis 1 denominator: the year's length when both dates
    are in one year; within a year of each other, 366 when a 29 February lies
    between them (either end included), else 365; over more than a year, the
    average length of the calendar years spanned."""
    if a.year == b.year:
        return 366 if calendar.isleap(a.year) else 365
    within = b.year == a.year + 1 and (b.month, b.day) <= (a.month, a.day)
    if within:
        def has_feb29(y, lo, hi):
            return calendar.isleap(y) and lo <= dt.date(y, 2, 29) <= hi
        return 366 if has_feb29(a.year, a, b) or has_feb29(b.year, a, b) else 365
    ys = range(a.year, b.year + 1)
    return sum(366 if calendar.isleap(y) else 365 for y in ys) / len(ys)


def year_frac(a, b, basis):
    if basis == 0: return days360_us(a, b) / 360
    if basis == 1: return (b - a).days / year_length_basis1(a, b)
    if basis == 2: return (b - a).days / 360
    if basis == 3: return (b - a).days / 365
    return days360_eu(a, b) / 360


def pricedisc_(s, m, disc, red, basis):
    return red - disc * red * year_frac(s, m, basis)


def yielddisc_(s, m, price, red, basis):
    return (red - price) / price / year_frac(s, m, basis)


def add_months(d, k):
    """Coupon dates step by whole months from first_interest, a month end
    staying at the month's end (Excel's COUPPCD and COUPNCD)."""
    y, m = divmod(d.month - 1 + k, 12)
    y += d.year; m += 1
    last = calendar.monthrange(y, m)[1]
    end = d.day == calendar.monthrange(d.year, d.month)[1]
    return dt.date(y, m, last if end else min(d.day, last))


def accrint_(issue, first, settle, rate, par, freq, basis, from_issue=True):
    """Excel's ACCRINT: par * rate / frequency * the sum, over the
    quasi-coupon periods from issue (or first_interest, calc_method FALSE) to
    settlement, of the days accrued in each over the period's normal length:
    360 / frequency on 30/360 and actual/360, 365 / frequency on actual/365,
    the period's actual days on actual/actual, but for a last period that
    settlement cuts short, which actual/actual measures against the length of
    the period before it (Excel for iOS, 2026-12-16: 58.15217 for issue
    2008-03-01, first_interest 2008-09-01, settlement 2008-10-01, frequency 2,
    basis 1, which is 50 * (184/184 + 30/184))."""
    step = 12 // freq
    start = issue if from_issue else first
    # the quasi-coupon dates around start, from first_interest
    k = 0
    while add_months(first, k * step) > start: k -= 1
    total, before = 0.0, None
    while True:
        lo, hi = add_months(first, k * step), add_months(first, (k + 1) * step)
        a, b = max(lo, start), min(hi, settle)
        if a < b:
            if basis in (0, 4):
                days = days360_us(a, b) if basis == 0 else days360_eu(a, b)
                normal = 360 / freq
            elif basis == 1:
                days = (b - a).days
                normal = before if hi > settle and before else (hi - lo).days
            else:
                days, normal = (b - a).days, (360 if basis == 2 else 365) / freq
            total += days / normal
        if hi >= settle: break
        before = (hi - lo).days
        k += 1
    return par * rate / freq * total


D = dt.date
# Excel's XNPV and XIRR example: 1/1/2008, 3/1/2008, 10/30/2008, 2/15/2009, 4/1/2009
XD = "{39448, 39508, 39751, 39859, 39904}"
XV = "{-10000, 2750, 4250, 3250, 2750}"
XDL = [39448, 39508, 39751, 39859, 39904]
XVL = [-10000, 2750, 4250, 3250, 2750]
# Two dated flows a year apart and a third a year later: the IRR polynomial
# -100 x^2 + 230 x - 132, roots 1.1 and 1.2
Y2 = "{45000, 45365, 45730}"
TWO = [-100, 230, -132]
# Three roots, 10%, 20% and 30%: 1000 (x - 1.1)(x - 1.2)(x - 1.3), negated
THREE = [-1000, 3600, -4310, 1716]


def xirr_from(flows, dates, guess):
    return root_from(lambda r: xnpv_(r, flows, dates), guess)


def irr_from(flows, guess):
    n = len(flows) - 1
    return root_from(lambda r: sum(v / (1 + r) ** i for i, v in enumerate(flows)), guess)


def rate_from(n, pmt, pv, fv, t, guess):
    return root_from(lambda r: pv * (1 + r) ** n + pmt * (1 + r * t) * ((1 + r) ** n - 1) / r + fv, guess)


def T(digits):
    """The tolerance of a figure printed to this many decimals."""
    return 0.5 * 10 ** -digits


# (id, Forge's formula, the figure, its tolerance (None: 1E-9 relative), where
# the figure comes from)
CASES = [
    # ── XNPV ────────────────────────────────────────────────────────────────
    ("xnpv_page", f"=XNPV(0.09, {XV}, {XD})", 2086.65, T(2), "Excel's XNPV page"),
    ("xnpv_page_exact", f"=XNPV(0.09, {XV}, {XD})", xnpv_(0.09, XVL, XDL), None, "sum v / 1.09^((d - d1) / 365)"),
    ("xnpv_rate_zero", f"=XNPV(0, {XV}, {XD})", 3000, None, "a rate of 0 is the sum"),
    ("xnpv_rate_negative", f"=XNPV(-0.5, {XV}, {XD})", xnpv_(-0.5, XVL, XDL), None, "a rate of -50% is a rate; 0.5^((d - d1) / 365)"),
    ("xnpv_rate_minus_one", f"=XNPV(-1, {XV}, {XD})", E, None, "0^((d - d1) / 365) is 0 past the first date: a division by 0"),
    ("xnpv_rate_below_minus_one", f"=XNPV(-1.5, {XV}, {XD})", E, None, "a negative base to a fractional power is not a number"),
    ("xnpv_length_differs", "=XNPV(0.1, {-1000, 600, 600}, {45000, 45182})", E, None, "Excel's page: a different number of values, #NUM!"),
    ("xnpv_length_differs_dates", "=XNPV(0.1, {-1000, 600}, {45000, 45182, 45365})", E, None, "the same"),
    ("xnpv_fraction_days", "=XNPV(0.1, {-1000, 600, 600}, {45000.9, 45182.5, 45365.75})", xnpv_(0.1, [-1000, 600, 600], [45000, 45182, 45365]), None, "Excel's page: dates are truncated to integers"),
    ("xnpv_leap", "=XNPV(0.1, {-1000, 1100}, {45292, 45658})", -1000 + 1100 / 1.1 ** (366 / 365), None, "2024-01-01 to 2025-01-01 is 366 days over a 365-day year"),
    ("xnpv_date_before_first", "=XNPV(0.1, {-1000, 500, 600}, {45000, 44900, 45300})", E, None, "Excel, measured on iOS 2026-11-19 (dated.rs): XNPV with a date before the first is an error, as its page says"),
    ("xnpv_same_day", "=XNPV(0.1, {-1000, 400, 700}, {45000, 45000, 45000})", 100, None, "every flow on the first date: the sum"),
    # ── XIRR ────────────────────────────────────────────────────────────────
    ("xirr_page", f"=XIRR({XV}, {XD})", 0.373362535, 2e-9, "Excel's XIRR page; its 0.373362535 is where Excel's iteration stopped, 1.5E-9 from the root (the next case), so the page holds to 2E-9"),
    ("xirr_page_exact", f"=XIRR({XV}, {XD})", xirr_from(XVL, XDL, 0.1), 1e-9, "the root of XNPV"),
    ("xirr_one_sign_positive", "=XIRR({1000, 600, 600}, {45000, 45182, 45365})", E, None, "Excel's page: one positive and one negative flow are needed"),
    ("xirr_one_sign_negative", "=XIRR({-1000, -600}, {45000, 45182})", E, None, "the same"),
    ("xirr_length_differs", "=XIRR({-1000, 600, 600}, {45000, 45182})", E, None, "Excel's page: #NUM!"),
    ("xirr_one_year", "=XIRR({-1000, 1100}, {45000, 45365})", 0.1, 1e-9, "1100 / 1000 over exactly 365 days"),
    ("xirr_fraction_days", "=XIRR({-1000, 1100}, {45000.9, 45365.2})", 0.1, 1e-9, "dates truncated: 365 days"),
    ("xirr_two_roots_default", f"=XIRR({{-100, 230, -132}}, {Y2})", xirr_from(TWO, [45000, 45365, 45730], 0.1), 1e-9, "roots 10% and 20%; Newton from 0.1 is at 10%"),
    ("xirr_two_roots_high", f"=XIRR({{-100, 230, -132}}, {Y2}, 0.3)", xirr_from(TWO, [45000, 45365, 45730], 0.3), 1e-9, "Newton from 0.3 reaches 20%"),
    ("xirr_two_roots_low", f"=XIRR({{-100, 230, -132}}, {Y2}, 0)", xirr_from(TWO, [45000, 45365, 45730], 0), 1e-9, "Newton from 0 reaches 10%"),
    ("xirr_loss", "=XIRR({-1000, 500}, {45000, 45365})", -0.5, 1e-9, "500 / 1000 over a year"),
    ("xirr_date_before_first", "=XIRR({-1000, 500, 600}, {45000, 44900, 45300})", xirr_from([-1000, 500, 600], [45000, 44900, 45300], 0.1), 1e-9, "Excel, measured on iOS 2026-11-19 (dated.rs), calculates it, unlike its page: the root of XNPV"),
    # ── IRR ─────────────────────────────────────────────────────────────────
    ("irr_page_4", "=IRR({-70000, 12000, 15000, 18000, 21000})", -0.021, T(3), "Excel's IRR page: -2.1%"),
    ("irr_page_5", "=IRR({-70000, 12000, 15000, 18000, 21000, 26000})", 0.087, T(3), "Excel's IRR page: 8.7%"),
    ("irr_page_guess", "=IRR({-70000, 12000, 15000}, -0.1)", irr_roots([-70000, 12000, 15000])[0], 1e-9, "Excel's IRR page's third example, from a guess of -10%: the polynomial's one root above -100%"),
    ("irr_page_4_exact", "=IRR({-70000, 12000, 15000, 18000, 21000})", irr_roots([-70000, 12000, 15000, 18000, 21000])[0], 1e-9, "the one root of the polynomial"),
    ("irr_one_period", "=IRR({-100, 110})", 0.1, 1e-9, "110 / 100"),
    ("irr_zero", "=IRR({-100, 100})", 0, 1e-12, "100 back for 100"),
    ("irr_gap", "=IRR({-100, 0, 121})", 0.1, 1e-9, "121 = 100 * 1.1^2"),
    ("irr_leading_zero", "=IRR({0, -100, 110})", 0.1, 1e-9, "a leading 0 multiplies every term by the same power"),
    ("irr_one_sign", "=IRR({100, 200, 300})", E, None, "no rate makes the sum 0"),
    ("irr_one_value", "=IRR({-100})", E, None, "the same"),
    ("irr_two_roots_default", "=IRR({-100, 230, -132})", irr_from(TWO, 0.1), 1e-9, f"roots {irr_roots(TWO)}; Newton from 0.1 is at 10%"),
    ("irr_two_roots_high", "=IRR({-100, 230, -132}, 0.3)", irr_from(TWO, 0.3), 1e-9, "Newton from 0.3 reaches 20%"),
    ("irr_two_roots_mid_high", "=IRR({-100, 230, -132}, 0.17)", irr_from(TWO, 0.17), 1e-9, "from 0.17, past the turning point at 15%, Newton reaches 20%"),
    ("irr_three_roots_10", "=IRR({-1000, 3600, -4310, 1716}, 0.05)", irr_from(THREE, 0.05), 1e-9, f"roots {irr_roots(THREE)}; from 0.05, 10%"),
    ("irr_three_roots_20", "=IRR({-1000, 3600, -4310, 1716}, 0.19)", irr_from(THREE, 0.19), 1e-9, "from 0.19, 20%"),
    ("irr_three_roots_30", "=IRR({-1000, 3600, -4310, 1716}, 0.4)", irr_from(THREE, 0.4), 1e-9, "from 0.4, 30%"),
    # ── MIRR and NPV ────────────────────────────────────────────────────────
    ("mirr_page", "=MIRR({-120000, 39000, 30000, 21000, 37000, 46000}, 0.1, 0.12)", 0.126, T(3), "Excel's MIRR page: 13%... 12.6%"),
    ("mirr_page_exact", "=MIRR({-120000, 39000, 30000, 21000, 37000, 46000}, 0.1, 0.12)", mirr_([-120000, 39000, 30000, 21000, 37000, 46000], 0.1, 0.12), 1e-9, "the definition"),
    ("mirr_page_3", "=MIRR({-120000, 39000, 30000, 21000}, 0.1, 0.12)", -0.048, T(3), "Excel's MIRR page: -4.8%"),
    ("mirr_page_14", "=MIRR({-120000, 39000, 30000, 21000, 37000, 46000}, 0.1, 0.14)", 0.135, T(3), "Excel's MIRR page: 13.5%"),
    ("mirr_no_negative", "=MIRR({100, 200, 300}, 0.1, 0.12)", E, None, "no negative flow: a division by 0"),
    ("mirr_no_positive", "=MIRR({-100, -200, -300}, 0.1, 0.12)", E, None, "no positive flow: 0 to a power, then -1, is -100% in the formula; Excel's page: #DIV/0! needs one of each"),
    ("npv_page", "=NPV(0.1, -10000, 3000, 4200, 6800)", 1188.44, T(2), "Excel's NPV page"),
    ("npv_rate_minus_one", "=NPV(-1, 100, 200)", E, None, "1 / 0^1"),
    ("npv_rate_zero", "=NPV(0, 100, 200)", 300, None, "the sum"),
    ("npv_one_value", "=NPV(0.1, 110)", 100, 1e-12, "110 / 1.1"),
    # ── PMT, PV, FV, NPER: the pages' examples, type 1, a zero rate ─────────
    ("pmt_page", "=PMT(0.08/12, 10, 10000)", -1037.03, T(2), "Excel's PMT page"),
    ("pmt_page_start", "=PMT(0.08/12, 10, 10000, 0, 1)", -1030.16, T(2), "Excel's PMT page, payments at the start"),
    ("pmt_page_save", "=PMT(0.06/12, 18*12, 0, 50000)", -129.08, T(2), "Excel's PMT page"),
    ("pmt_zero_rate", "=PMT(0, 10, 1000)", -100, None, "pv + pmt * n = 0"),
    ("pmt_zero_rate_start", "=PMT(0, 10, 1000, 0, 1)", -100, None, "at a rate of 0 the payment's timing does not matter"),
    ("pmt_zero_rate_fv", "=PMT(0, 10, 1000, 500, 1)", -150, None, "pv + pmt * n + fv = 0"),
    ("pmt_start", "=PMT(0.1, 3, 1000, 0, 1)", pmt_(0.1, 3, 1000, 0, 1), None, "the PV equation with type 1"),
    ("pmt_nper_zero", "=PMT(0.1, 0, 1000)", E, None, "(1 + r)^0 - 1 is 0: a division by 0"),
    ("pmt_zero_rate_nper_zero", "=PMT(0, 0, 1000)", E, None, "-(pv + fv) / 0"),
    ("pmt_fraction_nper", "=PMT(0.1, 2.5, 1000)", pmt_(0.1, 2.5, 1000), None, "the PV equation holds for any nper"),
    ("pv_page", "=PV(0.08/12, 12*20, 500, 0, 0)", -59777.15, T(2), "Excel's PV page"),
    ("pv_zero_rate_start", "=PV(0, 10, -100, 0, 1)", 1000, None, "pv = -(pmt * n + fv)"),
    ("pv_start", "=PV(0.1, 3, -100, 0, 1)", pv_(0.1, 3, -100, 0, 1), None, "100 + 100 / 1.1 + 100 / 1.21"),
    ("pv_start_fv", "=PV(0.05, 10, -100, 1000, 1)", pv_(0.05, 10, -100, 1000, 1), None, "the PV equation with type 1"),
    ("fv_page", "=FV(0.06/12, 10, -200, -500, 1)", 2581.40, T(2), "Excel's FV page"),
    ("fv_page_2", "=FV(0.12/12, 12, -1000)", 12682.50, T(2), "Excel's FV page"),
    ("fv_page_3", "=FV(0.11/12, 35, -2000, 0, 1)", 82846.25, T(2), "Excel's FV page"),
    ("fv_zero_rate_start", "=FV(0, 10, -100, -1000, 1)", 2000, None, "fv = -(pv + pmt * n)"),
    ("fv_start", "=FV(0.1, 3, -100, 0, 1)", fv_(0.1, 3, -100, 0, 1), None, "100 * (1.1 + 1.21 + 1.331)"),
    ("fv_negative_rate", "=FV(-0.1, 2, -100, -1000)", fv_(-0.1, 2, -100, -1000), None, "the PV equation at -10%"),
    ("nper_page_start", "=NPER(0.12/12, -100, -1000, 10000, 1)", 59.6738657, T(7), "Excel's NPER page"),
    ("nper_page", "=NPER(0.12/12, -100, -1000, 10000)", 60.0821229, T(7), "Excel's NPER page"),
    ("nper_page_negative", "=NPER(0.12/12, -100, -1000)", -9.57859404, T(8), "Excel's NPER page: a negative nper"),
    ("nper_zero_rate", "=NPER(0, -100, 1000)", 10, None, "-(pv + fv) / pmt"),
    ("nper_zero_rate_start", "=NPER(0, -100, 1000, 0, 1)", 10, None, "the same: timing does not matter at 0"),
    ("nper_zero_rate_zero_pmt", "=NPER(0, 0, 1000)", E, None, "-(1000) / 0"),
    ("nper_no_payment", "=NPER(0.1, 0, -1000, 2000)", math.log(2) / math.log(1.1), None, "1000 doubled at 10%: ln 2 / ln 1.1"),
    ("nper_received", "=NPER(0.1, 100, 1000)", nper_(0.1, 100, 1000), None, "ln(1000 / 2000) / ln 1.1: a negative nper, as the page's third example"),
    ("nper_never", "=NPER(0.1, -50, 1000)", E, None, "a payment of 50 under the interest of 100: ln of a negative, never repaid"),
    ("nper_negative_rate", "=NPER(-0.1, -100, 1000)", nper_(-0.1, -100, 1000), None, "ln(0.5) / ln(0.9)"),
    ("nper_start", "=NPER(0.1, -100, 500, 0, 1)", nper_(0.1, -100, 500, 0, 1), None, "the PV equation with type 1"),
    # ── RATE ────────────────────────────────────────────────────────────────
    ("rate_page", "=RATE(4*12, -200, 8000)", 0.0077, T(4), "Excel's RATE page: 1%... 0.77% a month"),
    ("rate_page_exact", "=RATE(4*12, -200, 8000)", rate_from(48, -200, 8000, 0, 0, 0.1), 1e-9, "the root of the PV equation"),
    ("rate_page_year", "=RATE(4*12, -200, 8000)*12", 0.0924, T(4), "Excel's RATE page: 9.24% a year"),
    ("rate_zero", "=RATE(10, -100, 1000)", 0, 1e-9, "1000 repaid by 10 of 100: a rate of 0"),
    ("rate_zero_start", "=RATE(12, -100, 1200, 0, 1)", 0, 1e-9, "the same, at the start"),
    ("rate_start", "=RATE(10, -150, 1000, 0, 1)", rate_from(10, -150, 1000, 0, 1, 0.1), 1e-9, "the PV equation with type 1"),
    ("rate_no_root", "=RATE(10, 100, 1000)", E, None, "pv and every payment received: no rate makes the sum 0"),
    ("rate_fv_only", "=RATE(10, 0, -1000, 2000)", 2 ** 0.1 - 1, 1e-9, "2^(1/10) - 1"),
    ("rate_two_roots_default", "=RATE(2, 230, -100, -362)", rate_from(2, 230, -100, -362, 0, 0.1), 1e-9, "-100 x^2 + 230 x - 132 = 0, roots 10% and 20%: from 0.1, 10%"),
    ("rate_two_roots_high", "=RATE(2, 230, -100, -362, 0, 0.3)", rate_from(2, 230, -100, -362, 0, 0.3), 1e-9, "from 0.3, 20%"),
    ("rate_nper_zero", "=RATE(0, -100, 1000)", E, None, "no periods: no equation in the rate"),
    # ── IPMT, PPMT, CUMIPMT, CUMPRINC ───────────────────────────────────────
    ("ipmt_page", "=IPMT(0.1/12, 1, 3*12, 8000)", -66.67, T(2), "Excel's IPMT page"),
    ("ipmt_page_2", "=IPMT(0.1, 3, 3, 8000)", -292.45, T(2), "Excel's IPMT page"),
    ("ipmt_start_first", "=IPMT(0.1, 1, 3, 8000, 0, 1)", 0, 1e-12, "a payment at the start of the first period, before any interest"),
    ("ipmt_start_second", "=IPMT(0.1, 2, 3, 8000, 0, 1)", ipmt_(0.1, 2, 3, 8000, 0, 1), None, "10% of 8000 less the first payment"),
    ("ipmt_start_last", "=IPMT(0.1, 3, 3, 8000, 0, 1)", ipmt_(0.1, 3, 3, 8000, 0, 1), None, "10% of the balance after two payments"),
    ("ipmt_zero_rate", "=IPMT(0, 2, 10, 1000)", 0, 1e-12, "no rate, no interest"),
    ("ipmt_per_zero", "=IPMT(0.1, 0, 3, 8000)", E, None, "a period outside 1 to nper: #NUM!"),
    ("ipmt_per_past", "=IPMT(0.1, 4, 3, 8000)", E, None, "the same"),
    ("ppmt_page", "=PPMT(0.1/12, 1, 2*12, 2000)", -75.62, T(2), "Excel's PPMT page"),
    ("ppmt_page_2", "=PPMT(0.08, 10, 10, 200000)", -27598.05, T(2), "Excel's PPMT page"),
    ("ppmt_start_first", "=PPMT(0.1, 1, 3, 8000, 0, 1)", pmt_(0.1, 3, 8000, 0, 1), None, "the first payment at the start is all principal"),
    ("ppmt_start_last", "=PPMT(0.1, 3, 3, 8000, 0, 1)", ppmt_(0.1, 3, 3, 8000, 0, 1), None, "the payment less the interest"),
    ("ppmt_zero_rate", "=PPMT(0, 2, 10, 1000)", -100, None, "all principal"),
    ("cumipmt_page", "=CUMIPMT(0.09/12, 30*12, 125000, 13, 24, 0)", -11135.23213, T(5), "Excel's CUMIPMT page"),
    ("cumipmt_page_first", "=CUMIPMT(0.09/12, 30*12, 125000, 1, 1, 0)", -937.5, T(5), "Excel's CUMIPMT page"),
    ("cumipmt_start", "=CUMIPMT(0.1, 3, 8000, 1, 3, 1)", sum(ipmt_(0.1, k, 3, 8000, 0, 1) for k in (1, 2, 3)), None, "the sum of IPMT"),
    ("cumipmt_rate_zero", "=CUMIPMT(0, 12, 1000, 1, 12, 0)", E, None, "Excel's page: rate <= 0 is #NUM!"),
    ("cumipmt_pv_negative", "=CUMIPMT(0.01, 12, -1000, 1, 12, 0)", E, None, "Excel's page: pv <= 0 is #NUM!"),
    ("cumipmt_start_after_end", "=CUMIPMT(0.01, 12, 1000, 5, 4, 0)", E, None, "Excel's page: start > end is #NUM!"),
    ("cumipmt_start_zero", "=CUMIPMT(0.01, 12, 1000, 0, 4, 0)", E, None, "Excel's page: start < 1 is #NUM!"),
    ("cumipmt_type_2", "=CUMIPMT(0.01, 12, 1000, 1, 4, 2)", E, None, "Excel's page: type other than 0 or 1 is #NUM!"),
    ("cumipmt_end_past", "=CUMIPMT(0.01, 12, 1000, 1, 13, 0)", E, None, "a period past nper: #NUM!"),
    ("cumprinc_page", "=CUMPRINC(0.09/12, 30*12, 125000, 13, 24, 0)", -934.1071234, T(7), "Excel's CUMPRINC page"),
    ("cumprinc_page_first", "=CUMPRINC(0.09/12, 30*12, 125000, 1, 1, 0)", -68.27827118, T(8), "Excel's CUMPRINC page"),
    ("cumprinc_all", "=CUMPRINC(0.1, 3, 8000, 1, 3, 1)", -8000, 1e-9, "every period's principal repays the loan"),
    ("cumprinc_rate_zero", "=CUMPRINC(0, 12, 1000, 1, 12, 0)", E, None, "Excel's page: rate <= 0 is #NUM!"),
    ("cumprinc_nper_zero", "=CUMPRINC(0.01, 0, 1000, 1, 1, 0)", E, None, "Excel's page: nper <= 0 is #NUM!"),
    # ── EFFECT, NOMINAL, RRI ────────────────────────────────────────────────
    ("effect_page", "=EFFECT(0.0525, 4)", 0.0535427, T(7), "Excel's EFFECT page"),
    ("effect_truncated", "=EFFECT(0.0525, 4.9)", (1 + 0.0525 / 4) ** 4 - 1, None, "Excel's page: npery is truncated"),
    ("effect_npery_below_one", "=EFFECT(0.0525, 0.9)", E, None, "Excel's page: npery < 1 is #NUM!"),
    ("effect_rate_zero", "=EFFECT(0, 4)", E, None, "Excel's page: nominal_rate <= 0 is #NUM!"),
    ("nominal_page", "=NOMINAL(0.053543, 4)", 0.05250032, T(8), "Excel's NOMINAL page"),
    ("nominal_truncated", "=NOMINAL(0.053543, 4.9)", 4 * ((1.053543) ** 0.25 - 1), None, "npery truncated"),
    ("nominal_rate_zero", "=NOMINAL(0, 4)", E, None, "Excel's page: effect_rate <= 0 is #NUM!"),
    ("rri_page", "=RRI(96, 10000, 11000)", 0.0009933, T(7), "Excel's RRI page"),
    ("rri_nper_zero", "=RRI(0, 100, 110)", E, None, "Excel's page: nper 0 is #NUM!"),
    ("rri_pv_zero", "=RRI(10, 0, 110)", E, None, "a division by 0"),
    # ── PRICEDISC and YIELDDISC on each basis ───────────────────────────────
    ("pricedisc_page", "=PRICEDISC(DATE(2008,2,16), DATE(2008,3,1), 0.0525, 100, 2)", 99.79583333, T(8), "Excel's PRICEDISC page"),
] + [
    (f"pricedisc_b{b}", f"=PRICEDISC(DATE(2008,2,16), DATE(2008,3,1), 0.0525, 100, {b})",
     pricedisc_(D(2008, 2, 16), D(2008, 3, 1), 0.0525, 100, b), None, f"100 - 5.25 * the year fraction on basis {b}")
    for b in range(5)
] + [
    (f"pricedisc_span_b{b}", f"=PRICEDISC(DATE(2023,11,15), DATE(2024,3,1), 0.05, 100, {b})",
     pricedisc_(D(2023, 11, 15), D(2024, 3, 1), 0.05, 100, b), None, f"across a new year and a 29 February, basis {b}")
    for b in range(5)
] + [
    (f"pricedisc_years_b{b}", f"=PRICEDISC(DATE(2023,1,1), DATE(2025,7,1), 0.05, 100, {b})",
     pricedisc_(D(2023, 1, 1), D(2025, 7, 1), 0.05, 100, b), None, f"over two and a half years, basis {b} (on 1, the average of 2023 to 2025)")
    for b in range(5)
] + [
    ("pricedisc_basis_truncated", "=PRICEDISC(DATE(2008,2,16), DATE(2008,3,1), 0.0525, 100, 2.9)", pricedisc_(D(2008, 2, 16), D(2008, 3, 1), 0.0525, 100, 2), None, "Excel's page: basis is truncated"),
    ("pricedisc_date_fraction", "=PRICEDISC(DATE(2008,2,16) + 0.7, DATE(2008,3,1) + 0.2, 0.0525, 100, 2)", pricedisc_(D(2008, 2, 16), D(2008, 3, 1), 0.0525, 100, 2), None, "Excel's page: dates are truncated"),
    ("pricedisc_same_day", "=PRICEDISC(DATE(2008,3,1), DATE(2008,3,1), 0.0525, 100, 2)", E, None, "Excel's page: settlement >= maturity is #NUM!"),
    ("pricedisc_after", "=PRICEDISC(DATE(2008,3,2), DATE(2008,3,1), 0.0525, 100, 2)", E, None, "the same"),
    ("pricedisc_discount_zero", "=PRICEDISC(DATE(2008,2,16), DATE(2008,3,1), 0, 100, 2)", E, None, "Excel's page: discount <= 0 is #NUM!"),
    ("pricedisc_redemption_zero", "=PRICEDISC(DATE(2008,2,16), DATE(2008,3,1), 0.0525, 0, 2)", E, None, "Excel's page: redemption <= 0 is #NUM!"),
    ("pricedisc_basis_5", "=PRICEDISC(DATE(2008,2,16), DATE(2008,3,1), 0.0525, 100, 5)", E, None, "Excel's page: basis > 4 is #NUM!"),
    ("pricedisc_basis_negative", "=PRICEDISC(DATE(2008,2,16), DATE(2008,3,1), 0.0525, 100, -1)", E, None, "Excel's page: basis < 0 is #NUM!"),
    ("yielddisc_page", "=YIELDDISC(DATE(2008,2,16), DATE(2008,3,1), 99.795, 100, 2)", 0.052823, T(6), "Excel's YIELDDISC page"),
] + [
    (f"yielddisc_b{b}", f"=YIELDDISC(DATE(2023,11,15), DATE(2024,3,1), 98.5, 100, {b})",
     yielddisc_(D(2023, 11, 15), D(2024, 3, 1), 98.5, 100, b), None, f"(100 - 98.5) / 98.5 / the year fraction on basis {b}")
    for b in range(5)
] + [
    ("yielddisc_price_zero", "=YIELDDISC(DATE(2008,2,16), DATE(2008,3,1), 0, 100, 2)", E, None, "Excel's page: pr <= 0 is #NUM!"),
    ("yielddisc_redemption_zero", "=YIELDDISC(DATE(2008,2,16), DATE(2008,3,1), 99, 0, 2)", E, None, "Excel's page: redemption <= 0 is #NUM!"),
    ("yielddisc_same_day", "=YIELDDISC(DATE(2008,3,1), DATE(2008,3,1), 99, 100, 2)", E, None, "Excel's page: settlement >= maturity is #NUM!"),
    ("yielddisc_basis_5", "=YIELDDISC(DATE(2008,2,16), DATE(2008,3,1), 99, 100, 5)", E, None, "Excel's page: basis > 4 is #NUM!"),
    ("yielddisc_above_par", "=YIELDDISC(DATE(2008,2,16), DATE(2008,3,1), 101, 100, 2)", yielddisc_(D(2008, 2, 16), D(2008, 3, 1), 101, 100, 2), None, "a price above redemption is a negative yield; the page refuses only pr <= 0"),
    # ── ACCRINT ─────────────────────────────────────────────────────────────
    ("accrint_page", "=ACCRINT(DATE(2008,3,1), DATE(2008,8,31), DATE(2008,5,1), 0.1, 1000, 2, 0)", 16.66666667, T(8), "Excel's ACCRINT page"),
    ("accrint_page_true", "=ACCRINT(DATE(2008,4,5), DATE(2008,8,31), DATE(2008,5,1), 0.1, 1000, 2, 0, TRUE)", 7.222222222, T(9), "Excel's ACCRINT page, calc_method TRUE"),
    ("accrint_page_false", "=ACCRINT(DATE(2008,3,5), DATE(2008,8,31), DATE(2008,5,1), 0.1, 1000, 2, 0, FALSE)", 15.55555556, T(8), "Excel's ACCRINT page, calc_method FALSE"),
    ("accrint_par_omitted", "=ACCRINT(DATE(2008,3,1), DATE(2008,8,31), DATE(2008,5,1), 0.1, , 2, 0)", 16.66666667, T(8), "Excel's page: par omitted is 1,000"),
    ("accrint_basis_omitted", "=ACCRINT(DATE(2008,3,1), DATE(2008,8,31), DATE(2008,5,1), 0.1, 1000, 2)", 16.66666667, T(8), "basis omitted is 0"),
] + [
    (f"accrint_first_b{b}", f"=ACCRINT(DATE(2008,3,1), DATE(2008,8,31), DATE(2008,5,1), 0.1, 1000, 2, {b})",
     accrint_(D(2008, 3, 1), D(2008, 8, 31), D(2008, 5, 1), 0.1, 1000, 2, b), None, f"within the first coupon period (29 February to 31 August), basis {b}")
    for b in range(5)
] + [
    (f"accrint_two_periods_b{b}", f"=ACCRINT(DATE(2008,3,1), DATE(2008,8,31), DATE(2009,1,31), 0.1, 1000, 2, {b})",
     accrint_(D(2008, 3, 1), D(2008, 8, 31), D(2009, 1, 31), 0.1, 1000, 2, b), None, f"across first_interest into the next period (to 28 February 2009), basis {b}")
    for b in range(5)
] + [
    (f"accrint_quarterly_b{b}", f"=ACCRINT(DATE(2023,1,15), DATE(2023,4,15), DATE(2023,11,20), 0.06, 500, 4, {b})",
     accrint_(D(2023, 1, 15), D(2023, 4, 15), D(2023, 11, 20), 0.06, 500, 4, b), None, f"quarterly, four periods, basis {b}")
    for b in range(5)
] + [
    ("accrint_true_after_first", "=ACCRINT(DATE(2008,3,15), DATE(2008,9,15), DATE(2009,3,20), 0.1, 1000, 2, 0, TRUE)",
     accrint_(D(2008, 3, 15), D(2008, 9, 15), D(2009, 3, 20), 0.1, 1000, 2, 0), None, "calc_method TRUE: from issue, two periods and 5 days of 180: 101.3889"),
    ("accrint_default_after_first", "=ACCRINT(DATE(2008,3,15), DATE(2008,9,15), DATE(2009,3,20), 0.1, 1000, 2, 0)",
     accrint_(D(2008, 3, 15), D(2008, 9, 15), D(2009, 3, 20), 0.1, 1000, 2, 0), None, "calc_method omitted is TRUE (Excel's page)"),
    ("accrint_rate_zero", "=ACCRINT(DATE(2008,3,1), DATE(2008,8,31), DATE(2008,5,1), 0, 1000, 2, 0)", E, None, "Excel's page: rate <= 0 is #NUM!"),
    ("accrint_par_zero", "=ACCRINT(DATE(2008,3,1), DATE(2008,8,31), DATE(2008,5,1), 0.1, 0, 2, 0)", E, None, "Excel's page: par <= 0 is #NUM!"),
    ("accrint_freq_3", "=ACCRINT(DATE(2008,3,1), DATE(2008,8,31), DATE(2008,5,1), 0.1, 1000, 3, 0)", E, None, "Excel's page: frequency other than 1, 2 or 4 is #NUM!"),
    ("accrint_basis_5", "=ACCRINT(DATE(2008,3,1), DATE(2008,8,31), DATE(2008,5,1), 0.1, 1000, 2, 5)", E, None, "Excel's page: basis > 4 is #NUM!"),
    ("accrint_settle_at_issue", "=ACCRINT(DATE(2008,3,1), DATE(2008,8,31), DATE(2008,3,1), 0.1, 1000, 2, 0)", E, None, "Excel's page: issue >= settlement is #NUM!"),
]

# No page settled these: asked of the maintainer's Excel (excel_asked.py,
# round financial, rows 48 to 55) and answered on 2026-12-12, each figure
# Excel's. Excel's XNPV gives #NUM! for text among its values or dates,
# numeric or not, where its page says #VALUE!; its XIRR reads "1100" as a
# number; its PMT takes type 2 as 1, payments at the start.
ASK = {}
CASES += [
    ("xnpv_one_sign", "=XNPV(0.1, {100, 100}, {45000, 45365})", xnpv_(0.1, [100, 100], [45000, 45365]), None,
     "Excel 190.9091 (row 48): flows of one sign are calculated, 100 + 100 / 1.1"),
    ("xnpv_one_value", "=XNPV(0.1, {100}, {45000})", 100, None, "Excel 100 (row 49)"),
    ("xnpv_numeric_text_value", '=XNPV(0.1, {-1000, "600"}, {45000, 45182})', E, None, "Excel #NUM! (row 50)"),
    ("xnpv_numeric_text_date", '=XNPV(0.1, {-1000, 600}, {45000, "2023-09-13"})', E, None, "Excel #NUM! (row 51)"),
    ("xnpv_text_value", '=XNPV(0.1, {-1000, "a", 600}, {45000, 45100, 45182})', E, None, "Excel #NUM! (row 52)"),
    ("xirr_numeric_text_value", '=XIRR({-1000, "1100"}, {45000, 45365})', 0.1, 1e-9, "Excel 0.1 (row 53)"),
    ("pmt_type_2", "=PMT(0.1, 3, 1000, 0, 2)", pmt_(0.1, 3, 1000, 0, 1), None, "Excel -365.559 (row 54): type 2 is 1"),
    # Excel gives 2.98E-09 (row 55), which is no root: the flows' XNPV there is about 100. The figure is
    # XIRR's page's definition, the root, 10%; the maintainer decided 2026-12-12 that
    # sound math comes first, so Excel's figure is a known Excel difference (JUDGED).
    ("xirr_leading_zero", "=XIRR({0, -1000, 1100}, {44900, 45000, 45365})", 0.1, 1e-9, "the root; Excel 2.98E-09, no root"),
]

# A difference already filed, by its roadmap item (lane: id)
HELD = {
    "accrint_par_omitted": "engine: E-EMPTY-ARGUMENTS",
}
# Engines that are no judge of a case: {id: {engine: reason}}
NOT_A_JUDGE = {}


def not_a_judge(engines, reason, *cids):
    for c in cids:
        for e in engines.split():
            NOT_A_JUDGE.setdefault(c, {})[e] = reason


not_a_judge("Gnumeric", "Gnumeric 1.12 keeps a date's time of day (docs/SESSIONS.md, Judges that are wrong)",
            "xnpv_fraction_days", "xirr_fraction_days")
not_a_judge("LibreOffice Gnumeric", "both calculate it; Excel, measured, does not", "xnpv_date_before_first")
not_a_judge("Gnumeric", "Gnumeric refuses it; Excel, measured, calculates it", "xirr_date_before_first")
not_a_judge("Gnumeric", "Gnumeric's IPMT and PPMT with payments at the start charge period 1 interest",
            "ipmt_start_first", "ppmt_start_first")
not_a_judge("Gnumeric", "Gnumeric calculates where Excel's page refuses",
            "cumipmt_type_2", "pricedisc_discount_zero", "pricedisc_redemption_zero", "yielddisc_basis_5")
not_a_judge("LibreOffice", "LibreOffice gives 0 where Excel's page refuses", "effect_rate_zero")
not_a_judge("LibreOffice Gnumeric", "known.py pricedisc-30-360-from-february: their PRICEDISC counts 14 days where "
            "their own DAYS360 and Excel count 15", "pricedisc_b0")
not_a_judge("LibreOffice Gnumeric", "known.py discount-actual-actual-over-a-year: they divide by 365 where Excel's "
            "actual/actual takes 366 across a 29 February, or the average year", "pricedisc_span_b1", "pricedisc_years_b1")
not_a_judge("LibreOffice Gnumeric", "known.py accrint-coupon-periods: Excel sums each coupon period on its own; both "
            "engines count the whole span at once", "accrint_first_b1", "accrint_two_periods_b0", "accrint_two_periods_b1",
            "accrint_two_periods_b4", "accrint_quarterly_b0", "accrint_quarterly_b1")
not_a_judge("Gnumeric", "Gnumeric's calc_method TRUE, and its default, accrue from first_interest once settlement "
            "is past it", "accrint_true_after_first", "accrint_default_after_first")
not_a_judge("LibreOffice", "LibreOffice 26.2's ACCRINT takes no calc_method, its eighth argument", "accrint_page_true",
            "accrint_page_false", "accrint_false_after_first", "accrint_true_after_first")
not_a_judge("LibreOffice", "LibreOffice refuses it; Excel, measured (excel_asked.py rows 49 and 53), calculates it",
            "xnpv_one_value", "xirr_numeric_text_value")
not_a_judge("LibreOffice Gnumeric", "both read past a text value; Excel, measured (excel_asked.py rows 50 and 52), "
            "gives #NUM! (E-XNPV-TEXT-IS-NUM-ERROR, built)", "xnpv_numeric_text_value", "xnpv_text_value")

# Differences judged and not filed, with the reason
JUDGED = {}


def close(got, want, tol):
    if got is None: return False
    if isinstance(got, str): return False
    if want == E: return got == E
    if got == E: return False
    if tol is None: return abs(got - want) <= 1e-9 * max(1.0, abs(want))
    return abs(got - want) <= tol


def forge_alone(cid, formula):
    """Forge's answer to one case run as a model of its own: E when it refuses
    the model, with the refusal's last line."""
    os.makedirs("work", exist_ok=True)
    p = os.path.join("work", f"finedge_{cid}.yaml")
    with open(p, "w") as f:
        f.write('_forge_version: "5.4.0"\nt:\n')
        f.write(f'  x: {{formula: "=IFERROR({formula.lstrip("=").replace(chr(34), chr(92) + chr(34))}, -999999)"}}\n')
    out = subprocess.run([FORGE, "calculate", p, "--dry-run"], capture_output=True, text=True)
    m = re.search(r"\s+t\.x = (.*)$", out.stdout, re.M)
    if out.returncode or not m:
        msg = (out.stderr.strip() or out.stdout.strip()).splitlines()[-1]
        return None, msg
    return to_num(m.group(1)), None


def main():
    cases = CASES + [(cid, f, None, None, why) for cid, (f, why) in ASK.items()]
    refused = {}
    for cid, formula, *_ in cases:
        _, msg = forge_alone(cid, formula)
        if msg: refused[cid] = msg
    batch = [(c[0], c[1]) for c in cases if c[0] not in refused]
    res = {n: (f, lo, gn) for n, f, lo, gn in run("finedge", batch, "work")}
    for cid in refused:
        res[cid] = (E, None, None)
    agree = held = judged = new = engines = 0
    print(f"== finedge: {len(CASES)} cases with a figure, {len(ASK)} asked of Excel; {len(refused)} refused by Forge as a model")
    for cid, formula, want, tol, why in CASES:
        f, lo, gn = res[cid]
        sides = [("Forge", f)]
        skip = NOT_A_JUDGE.get(cid, {})
        if cid not in refused:
            if "LibreOffice" not in skip: sides.append(("LibreOffice", lo))
            if "Gnumeric" not in skip: sides.append(("Gnumeric", gn))
        off = [(who, x) for who, x in sides if not close(x, want, tol)]
        if not off:
            agree += 1
            continue
        note = "NEW"
        if cid in HELD: held += 1; note = "held by " + HELD[cid]
        elif cid in JUDGED: judged += 1; note = "judged: " + JUDGED[cid]
        elif off[0][0] != "Forge": engines += 1; note = "an engine alone is off the figure: to judge, not failed"
        else: new += 1
        extra = f" -- refused: {refused[cid]}" if cid in refused else ""
        print(f"  {cid}: {formula} ({why}); figure {want}; " + ", ".join(f"{who} {x}" for who, x in off) + f"{extra}  [{note}]")
    print(f"agree {agree}, held {held}, judged {judged}, new {new}, an engine alone off {engines}")
    if ASK:
        print("== asked of Excel, waiting (excel_asked.py):")
    for cid, (formula, why) in ASK.items():
        f, lo, gn = res[cid]
        print(f"  {cid}: {formula}: Forge {f}, LibreOffice {lo}, Gnumeric {gn} ({why})")
    return new


if __name__ == "__main__":
    # --fail: exit 1 when a difference of Forge's is held by no item
    sys.exit(1 if main() and "--fail" in sys.argv[1:] else 0)
