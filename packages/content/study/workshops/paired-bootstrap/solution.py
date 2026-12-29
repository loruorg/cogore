"""A paired bootstrap for two models.

Write the functions that raise NotImplementedError. Then run: python3 paired-bootstrap.py
Needs numpy.
"""

import math
import statistics
import sys
import traceback
import tracemalloc

import numpy as np


def gaps_of(a, b):
    """Returns a - b as a float array, one gap for each item.

    a[i] and b[i] are the scores of the two models on item i. Raises ValueError when the
    two do not have the same length, or when they are empty.
    """
    a, b = np.asarray(a, dtype=float), np.asarray(b, dtype=float)
    if a.shape != b.shape or a.ndim != 1 or not len(a):
        raise ValueError(
            f"expected two lists of the same length, got shapes {a.shape} and {b.shape}"
        )
    return a - b


def paired_bootstrap(a, b, rng, draws=10000, level=0.95):
    """Returns (gap, low, high): the mean of a - b and its percentile bootstrap interval.

    Each draw takes n items with replacement and keeps the two scores of an item together.
    Take all random numbers from rng, a numpy Generator. The peak of extra memory must stay
    below 100 MB for 5,000 items and 4,000 draws.
    """
    gaps = gaps_of(a, b)
    return _interval(gaps, np.ones(len(gaps)), rng, draws, level)


def cluster_bootstrap(a, b, clusters, rng, draws=10000, level=0.95):
    """Returns (gap, low, high) for items that come in groups.

    clusters[i] names the group of item i, for example the document that a question is
    about. Each draw takes whole clusters with replacement, as many as there are. The gap of
    a draw is the mean over all items in it, so a large cluster counts more.
    """
    gaps = gaps_of(a, b)
    _, place = np.unique(np.asarray(clusters), return_inverse=True)
    sums = np.bincount(place, weights=gaps)
    sizes = np.bincount(place)
    return _interval(sums, sizes, rng, draws, level)


def sign_flip_test(a, b, rng, draws=9999):
    """Returns the two-sided p value for "the two models are equal".

    If they are equal, the sign of each gap is a fair coin. Flip all signs at random in each
    draw. p is the share of draws with an absolute mean gap at least as large as the real
    one. Count the real data as one more draw, so that p is never 0.
    """
    gaps = gaps_of(a, b)
    real = abs(gaps.sum())
    extreme = 0
    for size in _blocks(draws, len(gaps)):
        signs = rng.integers(0, 2, size=(size, len(gaps))) * 2.0 - 1.0
        # The small margin keeps equal sums equal after rounding.
        extreme += int((np.abs(signs @ gaps) >= real * (1 - 1e-12)).sum())
    return (extreme + 1) / (draws + 1)


def items_needed(gap, spread, power=0.8, level=0.95):
    """Returns the number of items that show a true gap with the given power.

    spread is the standard deviation of the gaps of single items. The test is two-sided with
    an error rate of 1 - level. Round up.
    """
    normal = statistics.NormalDist()
    distance = normal.inv_cdf((1 + level) / 2) + normal.inv_cdf(power)
    return math.ceil((distance * spread / gap) ** 2)


# Add your own helper functions here.
def _blocks(draws, width):
    """Splits the draws into blocks of at most about 2 million numbers."""
    size = max(1, 2_000_000 // width)
    while draws > 0:
        yield min(size, draws)
        draws -= size


def _interval(sums, sizes, rng, draws, level):
    """Resamples units with a sum of gaps and a number of items each."""
    means = []
    for size in _blocks(draws, len(sums)):
        picks = rng.integers(len(sums), size=(size, len(sums)))
        means.append(sums[picks].sum(axis=1) / sizes[picks].sum(axis=1))
    low, high = np.quantile(np.concatenate(means), [(1 - level) / 2, (1 + level) / 2])
    return float(sums.sum() / sizes.sum()), float(low), float(high)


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


def scores(seed, n=400, gain=0.05):
    """Pass or fail of two models on n items. Items differ in difficulty for both alike."""
    rng = np.random.default_rng(seed)
    easy = rng.beta(0.5, 0.5, n)
    return (rng.random(n) < np.clip(easy + gain, 0, 1)).astype(float), (
        rng.random(n) < easy
    ).astype(float)


def expect_ratio(label, got, want, slack):
    expect_true(
        f"{label}: expected {want:.4g} within {slack:.1%}, got {got:.4g}",
        abs(got / want - 1) <= slack,
    )


def normal_width(gaps, z=1.96):
    """The width of the interval mean +- z standard errors."""
    return 2 * z * np.std(gaps, ddof=1) / math.sqrt(len(gaps))


@check("gaps_of subtracts item by item and refuses lists that do not match")
def _():
    expect_close("gaps", gaps_of([1, 0, 1], [0, 0, 1]), [1, 0, 0])
    for pair in (([1, 0, 1], [1, 0]), ([], [])):
        try:
            gaps_of(*pair)
        except ValueError:
            continue
        raise AssertionError(f"gaps_of{pair}: expected ValueError, got no error")


@check("two equal models have an interval of zero width")
def _():
    a, _ = scores(0)
    expect(
        "gap, low, high",
        tuple(paired_bootstrap(a, a, np.random.default_rng(0), 500)),
        (0.0, 0.0, 0.0),
    )


@check("the interval has the width that the spread of the gaps predicts")
def _():
    a, b = scores(1)
    gap, low, high = paired_bootstrap(a, b, np.random.default_rng(0), 5000)
    expect_close("gap", gap, a.mean() - b.mean())
    expect_ratio("width at 95%", high - low, normal_width(a - b), 0.08)
    _, low, high = paired_bootstrap(a, b, np.random.default_rng(1), 5000, level=0.8)
    expect_ratio("width at 80%", high - low, normal_width(a - b, 1.2816), 0.08)


@check("the 95% interval holds the true gap in about 95% of 300 experiments")
def _():
    hits = 0
    for seed in range(300):
        rng = np.random.default_rng(seed)
        b = rng.normal(0, 1, 80)
        _, low, high = paired_bootstrap(b + rng.normal(0.3, 1, 80), b, rng, 400)
        hits += low <= 0.3 <= high
    expect_true(f"expected 89% to 99%, got {hits / 300:.0%}", 0.89 <= hits / 300 <= 0.99)


@check("the memory stays below 100 MB")
def _():
    a, b = scores(2, n=5000)
    tracemalloc.start()
    try:
        paired_bootstrap(a, b, np.random.default_rng(0), 4000)
        peak = tracemalloc.get_traced_memory()[1] / 1e6
    finally:
        tracemalloc.stop()
    expect_true(
        f"5,000 items and 4,000 draws: expected less than 100 MB, got {peak:.0f} MB", peak < 100
    )


@check("ten copies of each item do not make the cluster interval narrower")
def _():
    a, b = scores(3, n=200)
    clusters = np.repeat([f"document {number}" for number in range(200)], 10)
    gap, low, high = cluster_bootstrap(
        np.repeat(a, 10), np.repeat(b, 10), clusters, np.random.default_rng(0), 4000
    )
    expect_close("gap", gap, a.mean() - b.mean())
    expect_ratio("width", high - low, normal_width(a - b), 0.1)


@check("a large cluster counts with all its items")
def _():
    # 50 clusters with 1 item and a gap of 1, and 50 clusters with 9 items and a gap of 0.
    clusters = np.concatenate([np.arange(50), np.repeat(np.arange(50, 100), 9)])
    a = (clusters < 50).astype(float)
    gap, low, high = cluster_bootstrap(a, np.zeros(500), clusters, np.random.default_rng(0), 2000)
    expect_close("gap", gap, 0.1)
    expect_true(
        f"expected an interval round 0.1 and below 0.2, got {low:.2f} to {high:.2f}",
        low < 0.1 < high < 0.2,
    )


@check("sign_flip_test is right for four equal gaps, in both directions")
def _():
    # Only 2 of the 16 patterns of signs, all plus and all minus, are as extreme.
    for a, b in ((np.full(4, 0.1), np.zeros(4)), (np.zeros(4), np.full(4, 0.1))):
        expect_close("p", sign_flip_test(a, b, np.random.default_rng(0), 20000), 2 / 16, 0.015)


@check("p is never 0")
def _():
    p = sign_flip_test(np.ones(60), np.zeros(60), np.random.default_rng(0), 999)
    expect_close("p for 60 wins of 60 with 999 draws", p, 1 / 1000)


@check("two equal models give p <= 0.05 in about 5% of 300 experiments")
def _():
    small = 0
    for seed in range(300):
        rng = np.random.default_rng(seed)
        small += sign_flip_test(rng.normal(0, 1, 40), rng.normal(0, 1, 40), rng, 400) <= 0.05
    expect_true(f"expected 1% to 10%, got {small / 300:.1%}", 0.01 <= small / 300 <= 0.10)


@check("items_needed says 4,906 items for a gap of 2 points")
def _():
    expect_ratio("gap 0.02, spread 0.5", items_needed(0.02, 0.5), 4906, 0.005)
    expect_ratio("gap 0.02, spread 0.5, power 0.9", items_needed(0.02, 0.5, power=0.9), 6568, 0.005)
    expect("type", type(items_needed(0.02, 0.5)), int)


if __name__ == "__main__":
    run_checks()
