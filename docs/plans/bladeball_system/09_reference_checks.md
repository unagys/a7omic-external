# 09 - Offline mathematical reference checks

[Back to index](README.md)

## Run

```text
python docs/plans/bladeball_system/reference_checks.py
```

[`reference_checks.py`](reference_checks.py) is a standalone Python standard-library verification asset. It performs no process attachment, game input, network request, repository modification, or production build. It is not imported by the application.

## Coverage

The program has 17 named tests covering constant-velocity sphere contact, moving-player relative velocity, separation, lateral miss, tangency, stationary/inside geometry, horizon limits, invalid numeric input, feasible-window endpoints, empty/past windows, reversed bounds, stable candidate normalization, preserved unknown mass, camera endpoint/limit equations, and the nonzero uncertainty after zero observed failures.

Two tests also evaluate generated mathematical cases:

- 3,000 deterministic interval combinations; each nonempty feasible interval is checked at both endpoints against its worst-case activation/expiry inequalities.
- 1,000 deterministic constant-acceleration cases; direct vector distance is compared with the expanded quartic polynomial.

The program deliberately does not implement the production estimator, event association, target binding, ability semantics, input scheduler, or server acceptance. Those require the separate tests in chapter 07.

## Verification record

On 2026-09-21, the exact reference program included in this directory was executed in a Python environment: **17 tests passed**. This validates these reference computations, not the Windows application, the Rust port, a Blade Ball acceptance profile, or a live win rate. No Cargo/build/live-game validation was performed as part of this documentation change.

## Porting requirements

The production Rust port must preserve the formulas and boundary cases, use the repository's typed units/identities, and add stronger scale-aware numeric handling. The reference's tiny-velocity and discriminant tolerances are demonstrative numeric policies for its synthetic scales, not recommended universal gameplay thresholds.

Add randomized finite-vector tests, near-degenerate geometric cases, time-unit conversion tests, covariance checks, and workload-bounded continuous collision tests in the production suite. Never allow a reference test to replace a target/ability eligibility guard.

## Interpreting results

A sphere intersection proves contact only under that specific geometric and constant-velocity model. A nonempty send window is valid only under the stated impact/delay/window bounds. Score normalization is not proof of probability calibration. A camera profile with smooth analytic derivatives can still require discrete-input validation. Zero observed failures do not establish zero future risk.
