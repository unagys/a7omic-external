import math
import random
import unittest


def sphere_toi(r, u, radius, horizon):

    """offline constant-velocity reference, not a production numeric policy."""
    if len(r) != 3 or len(u) != 3:
        raise ValueError("three-dimensional vectors required")
    values = (*r, *u, radius, horizon)
    if not all(math.isfinite(v) for v in values):
        raise ValueError("finite values required")
    if radius <= 0 or horizon < 0:
        raise ValueError("invalid radius or horizon")
    a = sum(v * v for v in u)
    b = 2.0 * sum(x * v for x, v in zip(r, u))
    c = sum(x * x for x in r) - radius * radius
    if c <= 0:
        return 0.0
    if a <= 1e-18:
        return None
    disc = b * b - 4.0 * a * c
    tol = 64.0 * math.ulp(max(b * b, abs(4.0 * a * c), 1.0))
    if disc < -tol:
        return None
    root = math.sqrt(max(0.0, disc))
    q = -0.5 * (b + math.copysign(root, b))
    roots = [-b / (2.0 * a)] if q == 0.0 else [q / a, c / q]
    candidates = [t for t in roots if 0.0 <= t <= horizon]
    return min(candidates) if candidates else None


def send_window(i_lo, i_hi, d_lo, d_hi, w_min):

    values = (i_lo, i_hi, d_lo, d_hi, w_min)
    if not all(math.isfinite(v) and v >= 0 for v in values):
        raise ValueError("finite nonnegative values required")
    if i_lo > i_hi or d_lo > d_hi:
        raise ValueError("reversed interval")
    lo = max(0.0, i_hi - d_lo - w_min)
    hi = i_lo - d_hi
    return (lo, hi) if lo <= hi else None


def ca_residual(r, u, accel, radius, t):

    p = [x + v * t + 0.5 * a * t * t
         for x, v, a in zip(r, u, accel)]
    return sum(x * x for x in p) - radius * radius


def ca_polynomial(r, u, accel, radius, t):

    dot = lambda x, y: sum(a * b for a, b in zip(x, y))
    coefficients = (
        0.25 * dot(accel, accel),
        dot(u, accel),
        dot(u, u) + dot(r, accel),
        2.0 * dot(r, u),
        dot(r, r) - radius * radius,
    )
    result = 0.0
    for coefficient in coefficients:
        result = result * t + coefficient
    return result


def normalized_scores(scores):

    if not scores or not all(math.isfinite(s) for s in scores):
        raise ValueError("finite nonempty scores required")
    peak = max(scores)
    weights = [math.exp(s - peak) for s in scores]
    total = sum(weights)
    return [w / total for w in weights]


def zero_failure_upper(n, alpha=0.05):

    if not isinstance(n, int) or n <= 0 or not 0 < alpha < 1:
        raise ValueError("invalid trial count or alpha")
    return -math.expm1(math.log(alpha) / n)


class ReferenceChecks(unittest.TestCase):
    def test_straight(self):
        self.assertAlmostEqual(sphere_toi((20,0,0),(-100,0,0),5,1), .15)

    def test_relative_player_motion(self):
        self.assertAlmostEqual(sphere_toi((20,0,0),(-120,0,0),5,1), .125)

    def test_receding(self):
        self.assertIsNone(sphere_toi((20,0,0),(100,0,0),5,1))

    def test_lateral_miss(self):
        self.assertIsNone(sphere_toi((20,6,0),(-100,0,0),5,1))

    def test_tangent(self):
        self.assertAlmostEqual(sphere_toi((20,5,0),(-100,0,0),5,1), .2)

    def test_stationary_and_inside(self):
        self.assertIsNone(sphere_toi((20,0,0),(0,0,0),5,1))
        self.assertEqual(sphere_toi((1,0,0),(0,0,0),5,0), 0)

    def test_horizon(self):
        self.assertIsNone(sphere_toi((20,0,0),(-100,0,0),5,.1))

    def test_numeric_rejection(self):
        for value in (float("nan"), float("inf"), -float("inf")):
            with self.assertRaises(ValueError):
                sphere_toi((value,0,0),(-100,0,0),5,1)
        with self.assertRaises(ValueError):
            sphere_toi((20,0,0),(-100,0,0),-1,1)

    def test_window_example(self):
        lo, hi = send_window(.110,.130,.020,.030,.080)
        self.assertAlmostEqual(lo,.030)
        self.assertAlmostEqual(hi,.080)

    def test_empty_window(self):
        self.assertIsNone(send_window(.010,.200,.020,.030,.050))

    def test_deadline_already_missed(self):
        self.assertIsNone(send_window(.010,.020,.020,.030,.080))

    def test_reversed_window(self):
        with self.assertRaises(ValueError):
            send_window(.2,.1,.01,.02,.08)

    def test_window_corners(self):
        rng = random.Random(20260921)
        for _ in range(3000):
            i0 = rng.uniform(.01,.3)
            i1 = i0 + rng.uniform(0,.08)
            d0 = rng.uniform(0,.03)
            d1 = d0 + rng.uniform(0,.02)
            width = rng.uniform(.02,.15)
            window = send_window(i0,i1,d0,d1,width)
            if window is None:
                continue
            for s in window:
                self.assertLessEqual(s+d1, i0+1e-12)
                self.assertGreaterEqual(s+d0+width, i1-1e-12)

    def test_quartic_identity(self):
        rng = random.Random(29)
        for _ in range(1000):
            vectors = [[rng.uniform(-50,50) for _ in range(3)]
                       for _ in range(3)]
            radius, t = rng.uniform(.5,10), rng.uniform(0,1)
            direct = ca_residual(*vectors,radius,t)
            polynomial = ca_polynomial(*vectors,radius,t)
            self.assertTrue(math.isclose(direct,polynomial,
                                        rel_tol=1e-10,abs_tol=1e-9))

    def test_unknown_mass_and_stable_softmax(self):
        p = normalized_scores([1000,1000,1000])
        self.assertTrue(all(math.isclose(v,1/3) for v in p))
        # candidate pruning preserves omitted probability in unknown/other.
        kept_local, kept_other, unknown = p
        pruned_unknown = kept_other + unknown
        self.assertAlmostEqual(kept_local+pruned_unknown,1)
        self.assertAlmostEqual(kept_local,1/3)

    def test_camera_endpoints_and_limits(self):
        ease = lambda z: 10*z**3-15*z**4+6*z**5
        velocity = lambda z: 30*z**2-60*z**3+30*z**4
        accel = lambda z: 60*z-180*z**2+120*z**3
        self.assertEqual(ease(0),0)
        self.assertEqual(ease(1),1)
        for z in (0,1):
            self.assertEqual(velocity(z),0)
            self.assertEqual(accel(z),0)
        self.assertAlmostEqual(velocity(.5),1.875)
        z = (3-math.sqrt(3))/6
        self.assertAlmostEqual(abs(accel(z)),10*math.sqrt(3)/3)

    def test_zero_failures_not_zero_risk(self):
        upper = zero_failure_upper(10000)
        self.assertAlmostEqual(upper,.00029952835977665)
        self.assertGreater(upper,0)
        with self.assertRaises(ValueError):
            zero_failure_upper(0)


if __name__ == "__main__":
    unittest.main()
