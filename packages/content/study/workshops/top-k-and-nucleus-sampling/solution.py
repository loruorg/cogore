"""Top-k and nucleus sampling.

Write the functions that raise NotImplementedError. Then run:
python3 top-k-and-nucleus-sampling.py
Needs numpy.
"""

import sys
import traceback

import numpy as np


def softmax(logits):
    """Turns a vector of logits into probabilities. A logit of -inf gives exactly 0.

    Logits of 1000 must work.
    """
    powers = np.exp(logits - np.max(logits))
    return powers / powers.sum()


def keep_top_k(logits, k):
    """Returns a copy of the logits in which all but the k largest are -inf.

    Exactly k tokens stay, also when several logits are equal. Any of the equal ones may
    stay. With k = 0, or k at or above the size of the vocabulary, all tokens stay.
    """
    kept = np.array(logits, dtype=float)
    if 0 < k < len(kept):
        # argpartition puts the k largest in the last k places in O(V), with no full sort.
        kept[np.argpartition(kept, -k)[:-k]] = -np.inf
    return kept


def keep_nucleus(logits, p):
    """Returns a copy of the logits in which all tokens outside the nucleus are -inf.

    The nucleus is the smallest set of the most probable tokens with a total probability of
    at least p. It holds at least one token. With p >= 1 all tokens stay.
    """
    kept = np.array(logits, dtype=float)
    if p >= 1:
        return kept
    order = np.argsort(-kept, kind="stable")
    probabilities = softmax(kept)[order]
    # The mass in front of a token decides. The token that crosses p still has less than p
    # in front of it, so it stays.
    before = np.cumsum(probabilities) - probabilities
    outside = before >= p
    outside[0] = False
    kept[order[outside]] = -np.inf
    return kept


def sample(logits, rng, temperature=1.0, top_k=0, top_p=1.0):
    """Draws one token ID and returns it as an int.

    The order is fixed: divide by the temperature, then top-k, then the nucleus of what
    top-k left. A temperature of 0 returns the token with the largest logit.
    Take all random numbers from rng, a numpy Generator.
    """
    if temperature == 0:
        return int(np.argmax(logits))
    kept = np.asarray(logits, dtype=float) / temperature
    kept = keep_nucleus(keep_top_k(kept, top_k), top_p)
    return int(rng.choice(len(kept), p=softmax(kept)))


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


def stays(logits):
    """The IDs of the tokens that a filter kept."""
    return [int(token) for token in np.flatnonzero(np.isfinite(logits))]


def shares(logits, draws=20000, **settings):
    """How often each token comes out of sample."""
    rng = np.random.default_rng(0)
    tokens = [sample(logits, rng, **settings) for _ in range(draws)]
    return np.bincount(tokens, minlength=len(logits)) / draws


@check("softmax adds up to 1, works for logits of 1000 and gives 0 for -inf")
def _():
    with np.errstate(over="raise", invalid="raise"):
        expect_close("large logits", softmax(np.array([1000.0, 1000.0, -np.inf])), [0.5, 0.5, 0.0])
    expect_close("small logits", softmax(np.log([0.1, 0.2, 0.7])), [0.1, 0.2, 0.7])


@check("keep_top_k keeps the k largest in their places")
def _():
    logits = np.array([0.5, 3.0, -1.0, 2.0, 2.5])
    before = logits.copy()
    got = keep_top_k(logits, 3)
    expect_close("top 3", got, [-np.inf, 3.0, -np.inf, 2.0, 2.5])
    expect("the logits you got", logits.tolist(), before.tolist())
    expect("tokens that stay with k = 0", len(stays(keep_top_k(logits, 0))), 5)
    expect("tokens that stay with k = 9", len(stays(keep_top_k(logits, 9))), 5)


@check("keep_top_k keeps exactly k tokens when logits are equal")
def _():
    kept = stays(keep_top_k(np.array([1.0, 2.0, 2.0, 2.0, 0.0]), 2))
    expect("number of tokens", len(kept), 2)
    expect_true(f"expected two of the tokens 1, 2 and 3, got {kept}", set(kept) <= {1, 2, 3})


@check("keep_nucleus keeps the token that crosses p")
def _():
    logits = np.log([0.15, 0.5, 0.05, 0.3])
    before = logits.copy()
    for p, want in [
        (0.4, [1]),
        (0.6, [1, 3]),
        (0.79, [1, 3]),
        (0.9, [0, 1, 3]),
        (0.97, [0, 1, 2, 3]),
    ]:
        expect(f"tokens for p = {p}", stays(keep_nucleus(logits, p)), want)
    expect_close("logits that stay", keep_nucleus(logits, 0.6)[[1, 3]], before[[1, 3]])
    expect("the logits you got", logits.tolist(), before.tolist())


@check("keep_nucleus keeps one token for a tiny p and all tokens for p = 1")
def _():
    logits = np.random.default_rng(0).normal(0, 4, 5000)
    expect("tokens for p = 0", stays(keep_nucleus(logits, 0.0)), [int(logits.argmax())])
    expect("tokens for p = 1", len(stays(keep_nucleus(logits, 1.0))), 5000)


@check("sample with no filter follows the softmax")
def _():
    expect_close("shares", shares(np.log([0.1, 0.2, 0.7])), [0.1, 0.2, 0.7], 0.02)


@check("the temperature acts before the nucleus")
def _():
    # At temperature 2 the probabilities are 0.38, 0.29, 0.21 and 0.12, so p = 0.7 keeps three.
    got = shares(np.log([0.5, 0.3, 0.15, 0.05]), temperature=2.0, top_p=0.7)
    expect_close("shares", got, [0.4306, 0.3335, 0.2358, 0.0], 0.02)


@check("the nucleus counts only what top-k left")
def _():
    # After top-2 the first token holds 0.4 / 0.7 = 0.57 of the mass, which is above 0.5.
    expect_close(
        "shares", shares(np.log([0.4, 0.3, 0.2, 0.1]), 500, top_k=2, top_p=0.5), [1, 0, 0, 0]
    )


@check("a temperature of 0 is greedy, and a small one is almost greedy")
def _():
    logits = np.array([1.0, 3.0, 2.9])
    with np.errstate(all="raise", under="ignore"):
        for temperature in (0, 0.0, 1e-3):
            token = sample(logits, np.random.default_rng(0), temperature=temperature)
            expect(f"token at temperature {temperature}", token, 1)
            expect("its type", type(token), int)


@check("the same seed gives the same tokens")
def _():
    logits = np.random.default_rng(5).normal(0, 1, 50)
    runs = []
    for _ in range(2):
        rng = np.random.default_rng(7)
        runs.append([sample(logits, rng, 0.8, 40, 0.95) for _ in range(20)])
    expect("second run", runs[1], runs[0])


if __name__ == "__main__":
    run_checks()
