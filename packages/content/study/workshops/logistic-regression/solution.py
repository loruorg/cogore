"""Logistic regression with a gradient check.

Write the functions that raise NotImplementedError. Then run: python3 logistic-regression.py
Needs numpy.
"""

import sys
import traceback

import numpy as np


def sigmoid(z):
    """Returns 1 / (1 + e^-z) for each value of an array. No overflow for any finite z."""
    z = np.asarray(z, dtype=float)
    # e^-|z| is at most 1. For a negative z use the equal form e^z / (1 + e^z).
    small = np.exp(-np.abs(z))
    return np.where(z >= 0, 1.0, small) / (1.0 + small)


def loss(weights, bias, x, y, l2):
    """Returns the mean cross-entropy plus l2 / 2 times the sum of the squared weights.

    x has the shape (n, d), weights (d,) and y (n,) with values 0 or 1.
    The penalty does not touch the bias. The result is finite for any finite score.
    """
    scores = x @ weights + bias
    # -y ln p - (1 - y) ln(1 - p) is ln(1 + e^z) - y z. This form never takes the log of 0.
    data = np.logaddexp(0.0, scores) - y * scores
    return float(data.mean() + 0.5 * l2 * (weights**2).sum())


def gradients(weights, bias, x, y, l2):
    """Returns the gradient of loss for the weights, shape (d,), and for the bias, a number."""
    error = sigmoid(x @ weights + bias) - y
    return x.T @ error / len(y) + l2 * weights, float(error.mean())


def numeric_gradient(function, parameters, step=1e-5):
    """Estimates the gradient of function(parameters) with central differences.

    parameters is a float array of any shape and the result has the same shape. Afterwards
    parameters holds exactly the values that it had before.
    """
    slope = np.zeros_like(parameters)
    for place in np.ndindex(parameters.shape):
        kept = parameters[place]
        parameters[place] = kept + step
        above = function(parameters)
        parameters[place] = kept - step
        below = function(parameters)
        parameters[place] = kept
        slope[place] = (above - below) / (2 * step)
    return slope


def relative_error(first, second):
    """Returns |first - second| / max(|first| + |second|, 1e-12), with |.| the vector norm."""
    gap = np.linalg.norm(first - second)
    return float(gap / max(np.linalg.norm(first) + np.linalg.norm(second), 1e-12))


def fit(x, y, l2=0.0, rate=0.5, steps=5000):
    """Returns (weights, bias) after gradient descent on loss from a start at zero."""
    weights, bias = np.zeros(x.shape[1]), 0.0
    for _ in range(steps):
        weight_slope, bias_slope = gradients(weights, bias, x, y, l2)
        weights = weights - rate * weight_slope
        bias = bias - rate * bias_slope
    return weights, bias


# ---------------------------------------------------------------------------
# Checks. Read them, but do not change anything below this line.
# ---------------------------------------------------------------------------
CHECKS = []


def check(name):
    """Adds a function to the list of checks. A check fails when it raises an error."""

    def add(function):
        CHECKS.append((name, function))
        return function

    return add


def expect(label, got, want):
    if got != want:
        raise AssertionError(f"{label}: expected {want!r}, got {got!r}")


def expect_true(label, condition):
    if not condition:
        raise AssertionError(label)


def run_checks():
    passed = 0
    for name, function in CHECKS:
        try:
            function()
        except NotImplementedError as error:
            line = f"todo  {name}: {error}"
        except AssertionError as error:
            line = f"FAIL  {name}: {error}"
        except Exception as error:
            here = run_checks.__code__.co_filename
            frames = traceback.extract_tb(error.__traceback__)
            line_number = [frame.lineno for frame in frames if frame.filename == here][-1]
            line = f"FAIL  {name}: {type(error).__name__} at line {line_number}: {error}"
        else:
            passed += 1
            line = f"ok    {name}"
        # One line for each check, in characters that every console can print.
        print(" ".join(line.split("\n")).encode("ascii", "backslashreplace").decode())
    print(f"{passed} of {len(CHECKS)} checks pass.")
    sys.exit(0 if passed == len(CHECKS) else 1)


def expect_close(label, got, want, tolerance=1e-9):
    if got is None:
        raise AssertionError(f"{label}: expected an array or a number, got None")
    got, want = np.asarray(got, dtype=float), np.asarray(want, dtype=float)
    if got.shape != want.shape:
        raise AssertionError(f"{label}: expected shape {want.shape}, got shape {got.shape}")
    with np.errstate(invalid="ignore"):  # Two equal infinities are close too.
        wrong = ~((got == want) | (np.abs(got - want) <= tolerance))
    if wrong.any():
        place = tuple(int(index) for index in np.argwhere(wrong)[0])
        where = f" at {place}" if place else ""
        raise AssertionError(f"{label}{where}: expected {want[place]:.9g}, got {got[place]:.9g}")


def data(seed, n=200, d=3):
    """Points with labels that follow a logistic model, and a random place to measure at."""
    rng = np.random.default_rng(seed)
    x = rng.normal(0, 1, (n, d))
    y = (rng.random(n) < 1 / (1 + np.exp(-(x @ np.arange(1.0, d + 1) - 1)))).astype(float)
    return x, y, rng.normal(0, 1, d), float(rng.normal())


@check("sigmoid is right and gives no overflow for scores of 1000")
def _():
    with np.errstate(over="raise", invalid="raise", divide="raise"):
        expect_close(
            "sigmoid",
            sigmoid(np.array([-1000.0, -1.0, 0.0, 1.0, 1000.0])),
            [0, 0.2689414214, 0.5, 0.7310585786, 1],
        )


@check("loss is ln 2 at zero and 1000 for a score of 1000 on the wrong side")
def _():
    x, y, _, _ = data(0)
    expect_close("loss at zero weights", loss(np.zeros(3), 0.0, x, y, 0.0), 0.69314718056)
    with np.errstate(over="raise", invalid="raise", divide="raise"):
        got = loss(np.array([1000.0]), 0.0, np.array([[1.0], [-1.0]]), np.array([0.0, 1.0]), 0.0)
    expect_close("loss when sure and wrong", got, 1000.0)


@check("the penalty is l2 / 2 times the squared weights, without the bias")
def _():
    x, y, weights, bias = data(1)
    extra = loss(weights, bias, x, y, 0.6) - loss(weights, bias, x, y, 0.0)
    expect_close("penalty", extra, 0.3 * (weights**2).sum())


@check("loss and gradients are means: the same data twice changes nothing")
def _():
    x, y, weights, bias = data(2)
    twice = np.concatenate([x, x]), np.concatenate([y, y])
    expect_close("loss", loss(weights, bias, *twice, 0.1), loss(weights, bias, x, y, 0.1))
    once, again = gradients(weights, bias, x, y, 0.1), gradients(weights, bias, *twice, 0.1)
    expect_close("weight gradient", again[0], once[0])
    expect_close("bias gradient", again[1], once[1])


@check("numeric_gradient is central, keeps the shape and restores the parameters")
def _():
    at = np.random.default_rng(0).normal(0, 2, (5, 4))
    before = at.copy()
    # The slope of p^3 is 3 p^2. A central difference is off by step^2, a forward one by 3 p step.
    slope = numeric_gradient(lambda p: float((p**3).sum()), at, step=1e-3)
    expect_close("slope of the sum of p^3", slope, 3 * before**2 + 1e-6, 1e-7)
    expect("the parameters afterwards", at.tolist(), before.tolist())


@check("relative_error has the right scale")
def _():
    expect_close(
        "a gradient that is twice too large",
        relative_error(np.array([2.0, 4.0]), np.array([1.0, 2.0])),
        1 / 3,
    )
    expect_close("two zero gradients", relative_error(np.zeros(3), np.zeros(3)), 0.0)
    expect_close("a small pair", relative_error(np.array([1e-6]), np.array([3e-6])), 0.5)


@check("gradients pass the gradient check at 5 random places")
def _():
    for seed in range(5):
        x, y, weights, bias = data(seed)
        weight_slope, bias_slope = gradients(weights, bias, x, y, 0.3)
        numeric = numeric_gradient(lambda p: loss(p, bias, x, y, 0.3), weights)
        error = relative_error(weight_slope, numeric)
        expect_true(f"weights: expected an error below 1e-6, got {error:.2g}", error < 1e-6)
        numeric = numeric_gradient(lambda p: loss(weights, p[0], x, y, 0.3), np.array([bias]))
        error = relative_error(np.array([bias_slope]), numeric)
        expect_true(f"bias: expected an error below 1e-6, got {error:.2g}", error < 1e-6)


@check("fit ends at a point where the gradient is zero")
def _():
    x, y, _, _ = data(3, n=400)
    weights, bias = fit(x, y, l2=0.01)
    expect("shape of the weights", np.shape(weights), (3,))
    p = 1 / (1 + np.exp(-(x @ weights + bias)))
    expect_close("weight gradient", x.T @ (p - y) / 400 + 0.01 * weights, np.zeros(3), 1e-6)
    expect_close("mean prediction, which must equal the share of ones", p.mean(), y.mean(), 1e-6)


@check("with a penalty, fit stays finite on data that a line can split")
def _():
    x = np.array([[-2.0], [-1.0], [1.0], [2.0]])
    weights, bias = fit(x, np.array([0.0, 0.0, 1.0, 1.0]), l2=0.1)
    # The optimum solves 0.1 w = (sigmoid(-w) + 2 sigmoid(-2 w)) / 2.
    expect_close("weight", weights, [1.45784], 1e-4)
    expect_close("bias", bias, 0.0, 1e-6)


if __name__ == "__main__":
    run_checks()
