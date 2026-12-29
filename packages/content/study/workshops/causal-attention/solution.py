"""Scaled dot-product attention with a causal mask.

Write the functions that raise NotImplementedError. Then run: python3 causal-attention.py
Needs numpy.
"""

import math
import sys
import traceback

import numpy as np


def causal_mask(queries, keys):
    """Returns a (queries, keys) array of bool. True means that the query may look at the key.

    The queries are the last `queries` of the `keys` positions. With queries == keys this
    is the usual lower triangle.
    """
    return np.tril(np.ones((queries, keys), dtype=bool), k=keys - queries)


def attention(q, k, v, mask=None):
    """Returns (output, weights) of scaled dot-product attention.

    Shapes: q (..., Q, d), k (..., K, d), v (..., K, e), output (..., Q, e) and weights
    (..., Q, K). mask broadcasts to the shape of the weights, and True means "may look".
    Each row of the weights adds up to 1. A query that may look at nothing gets weights of
    0 and an output of 0. Scores of 10,000 must work. float32 in gives float32 out.
    """
    # math.sqrt gives a Python float. np.sqrt gives a float64 that turns float32 into float64.
    scores = q @ np.swapaxes(k, -1, -2) / math.sqrt(q.shape[-1])
    if mask is not None:
        scores = np.where(mask, scores, -np.inf)
    top = scores.max(axis=-1, keepdims=True)
    powers = np.exp(scores - np.where(np.isfinite(top), top, 0.0))
    total = powers.sum(axis=-1, keepdims=True)
    weights = powers / np.where(total == 0, 1.0, total)
    return weights @ v, weights


def multi_head(x, wq, wk, wv, wo, heads, real=None):
    """Returns causal self-attention with several heads, with the shape of x.

    x has the shape (batch, length, width). The four weight arrays are (width, width) and
    multiply from the right: q = x @ wq. Head h uses the channels h * size to
    (h + 1) * size - 1 of q, k and v, with size = width / heads. Join the heads in this
    order and multiply by wo.
    real is a (batch, length) array of bool or None. False marks a padding token. No token
    may look at a padding token.
    """
    batch, length, width = x.shape

    def split(y):
        """(batch, length, width) to (batch, heads, length, size)."""
        return y.reshape(batch, length, heads, width // heads).transpose(0, 2, 1, 3)

    mask = causal_mask(length, length)
    if real is not None:
        mask = mask & real[:, None, None, :]  # The padding rule is about the keys.
    joined, _ = attention(split(x @ wq), split(x @ wk), split(x @ wv), mask)
    return joined.transpose(0, 2, 1, 3).reshape(batch, length, width) @ wo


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


def inputs(batch=2, length=5, width=12, seed=0):
    """Random tokens and the four weight arrays."""
    rng = np.random.default_rng(seed)
    return rng.normal(0, 1, (batch, length, width)), [
        rng.normal(0, 0.5, (width, width)) for _ in range(4)
    ]


def slow_multi_head(x, wq, wk, wv, wo, heads):
    """The same result with one loop for each axis."""
    batch, length, width = x.shape
    size, out = width // heads, np.zeros_like(x)
    for b in range(batch):
        q, k, v = x[b] @ wq, x[b] @ wk, x[b] @ wv
        for h in range(heads):
            part = slice(h * size, (h + 1) * size)
            for t in range(length):
                powers = [math.exp(q[t, part] @ k[s, part] / math.sqrt(size)) for s in range(t + 1)]
                for s in range(t + 1):
                    out[b, t, part] += powers[s] / sum(powers) * v[s, part]
    return out @ wo


@check("causal_mask is a lower triangle, also when old keys come first")
def _():
    square = np.asarray(causal_mask(3, 3))
    expect("type", square.dtype.kind, "b")
    expect("3 queries, 3 keys", square.astype(int).tolist(), [[1, 0, 0], [1, 1, 0], [1, 1, 1]])
    expect(
        "2 queries, 4 keys",
        np.asarray(causal_mask(2, 4)).astype(int).tolist(),
        [[1, 1, 1, 0], [1, 1, 1, 1]],
    )


@check("the scores are divided by the root of the width")
def _():
    q, k, v = (
        np.array([[1.0, 1, 1, 1]]),
        np.array([[1.0, 1, 1, 1], [0, 0, 0, 0]]),
        np.array([[1.0], [0.0]]),
    )
    output, weights = attention(q, k, v)
    # The scores are 4 / 2 and 0, so the first weight is e^2 / (e^2 + 1).
    expect_close("weights", weights, [[0.8807970780, 0.1192029220]])
    expect_close("output", output, [[0.8807970780]])


@check("with a mask each row still adds up to 1 and hidden keys get exactly 0")
def _():
    rng = np.random.default_rng(1)
    q, k, v = (
        rng.normal(0, 1, (2, 3, 6, 8)),
        rng.normal(0, 1, (2, 3, 6, 8)),
        rng.normal(0, 1, (2, 3, 6, 5)),
    )
    mask = np.tril(np.ones((6, 6), dtype=bool))
    output, weights = attention(q, k, v, mask)
    expect("shape of the output", output.shape, (2, 3, 6, 5))
    expect_close("row sums", weights.sum(axis=-1), np.ones((2, 3, 6)))
    expect_close("weights of hidden keys", weights * ~mask, np.zeros((2, 3, 6, 6)), 0.0)


@check("scores of 10,000 give no NaN and no overflow")
def _():
    with np.errstate(over="raise", invalid="raise"):
        _, weights = attention(np.array([[1e4], [-1e4]]), np.array([[1.0], [0.0]]), np.ones((2, 1)))
    expect_close("weights", weights, [[1, 0], [0, 1]])


@check("a query that may look at nothing gets zeros, not NaN")
def _():
    mask = np.array([[False, False], [True, False]])
    output, weights = attention(np.ones((2, 4)), np.ones((2, 4)), np.array([[3.0], [5.0]]), mask)
    expect_close("weights", weights, [[0, 0], [1, 0]])
    expect_close("output", output, [[0], [3]])


@check("float32 stays float32")
def _():
    x = np.ones((3, 4), dtype=np.float32)
    output, weights = attention(x, x, x, np.tril(np.ones((3, 3), dtype=bool)))
    expect(
        "types of output and weights",
        (str(output.dtype), str(weights.dtype)),
        ("float32", "float32"),
    )


@check("multi_head equals slow loops over batch, head and token")
def _():
    x, weights = inputs()
    for heads in (1, 3, 4):
        expect_close(
            f"output with {heads} heads",
            multi_head(x, *weights, heads),
            slow_multi_head(x, *weights, heads),
        )


@check("a token does not see the tokens after it")
def _():
    x, weights = inputs(length=6)
    changed = x.copy()
    changed[:, 4:] += 10.0
    before, after = multi_head(x, *weights, 3), multi_head(changed, *weights, 3)
    expect_close("tokens 0 to 3 after a change of token 4", after[:, :4], before[:, :4])
    expect_true(
        "expected a change in tokens 4 and 5, got none",
        (np.abs(after[:, 4:] - before[:, 4:]) > 1e-6).any(),
    )


@check("padding on the left changes nothing for the real tokens")
def _():
    x, weights = inputs(length=4)
    noise = np.random.default_rng(9).normal(0, 5, (2, 3, 12))
    real = np.array([[False] * 3 + [True] * 4] * 2)
    output = multi_head(np.concatenate([noise, x], axis=1), *weights, 3, real)
    expect_close("the real tokens", output[:, 3:], multi_head(x, *weights, 3))
    expect_close("the padding tokens", output[:, :3], np.zeros((2, 3, 12)))


if __name__ == "__main__":
    run_checks()
