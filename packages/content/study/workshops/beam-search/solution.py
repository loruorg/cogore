"""Beam search with length normalization.

Write the functions that raise NotImplementedError. Then run: python3 beam-search.py
Uses only the standard library.
"""

import heapq

import itertools
import math
import random
import sys
import traceback


def normalized(log_probability, length, alpha):
    """Returns the score of a sequence: its log probability divided by length ** alpha."""
    return log_probability / length**alpha


def best_possible(log_probability, max_length, alpha):
    """Returns the highest score that a sequence can still reach when it goes on.

    log_probability is the total so far. No later token can raise it. alpha is 0 or more.
    """
    # The total is negative and can only fall, so the best case adds tokens of probability 1
    # until the divisor is as large as it can get.
    return log_probability / max_length**alpha


def beam_search(model, end, width, max_length, alpha=1.0):
    """Returns the best finished sequences as (tokens, score) pairs, best first, at most width.

    model(prefixes) takes a list of tuples of token IDs and returns, for each prefix, a list
    with the log probability of each next token. Call it once for each step. The first
    prefix is the empty tuple. A log probability of -inf means that the token is forbidden.

    In each step:
    1. Extend each live prefix with each allowed token. Rank these candidates by their
       total log probability.
    2. A candidate that ends with `end` is finished, but only if it ranks among the best
       `width` candidates. Else it is lost.
    3. The best `width` candidates without `end` are the live prefixes of the next step. At
       max_length tokens they are finished too.
    Stop when `width` sequences are finished and no live prefix can still beat the worst of
    the best `width`. The length counts all tokens, with `end`.
    """
    live = [((), 0.0)]
    finished = []
    while live:
        candidates = [
            (tokens + (token,), total + log_probability)
            for (tokens, total), row in zip(live, model([tokens for tokens, _ in live]))
            for token, log_probability in enumerate(row)
            if log_probability > -math.inf
        ]
        # Each live prefix gives one candidate with `end`. So the best 2 * width hold at
        # least `width` candidates without it, if there are that many.
        ranked = heapq.nlargest(2 * width, candidates, key=lambda pair: pair[1])
        done = [pair for pair in ranked[:width] if pair[0][-1] == end]
        live = [pair for pair in ranked if pair[0][-1] != end][:width]
        if live and len(live[0][0]) == max_length:
            done, live = done + live, []
        finished += [(tokens, normalized(total, len(tokens), alpha)) for tokens, total in done]
        finished = heapq.nlargest(width, finished, key=lambda pair: pair[1])
        if live and len(finished) == width:
            if finished[-1][1] >= best_possible(live[0][1], max_length, alpha):
                break
    return finished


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


def expect_near(label, got, want):
    if not abs(got - want) <= 1e-9 * max(1.0, abs(want)):
        raise AssertionError(f"{label}: expected {want:.9g}, got {got:.9g}")


class Table:
    """A model that looks up the probabilities of the next token. It counts its calls."""

    def __init__(self, rows, other):
        self.rows, self.other = rows, other
        self.calls = 0

    def __call__(self, prefixes):
        self.calls += 1
        rows = [self.rows.get(prefix, self.other) for prefix in prefixes]
        return [[math.log(p) if p > 0 else -math.inf for p in row] for row in rows]


def random_model(prefixes, size=3):
    """Probabilities that depend on the whole prefix."""
    rows = []
    for prefix in prefixes:
        rng = random.Random(repr(prefix))
        weights = [rng.random() + 0.05 for _ in range(size)]
        rows.append([math.log(weight / sum(weights)) for weight in weights])
    return rows


def every_sequence(max_length, alpha, end=0, size=3):
    """All finished sequences of random_model with their scores, best first."""
    found = []
    for length in range(1, max_length + 1):
        for tokens in itertools.product(range(size), repeat=length):
            stops = [place for place, token in enumerate(tokens) if token == end]
            if stops == [length - 1] or (not stops and length == max_length):
                total = sum(
                    random_model([tokens[:place]])[0][token] for place, token in enumerate(tokens)
                )
                found.append((tokens, total / length**alpha))
    return sorted(found, key=lambda pair: -pair[1])


@check("normalized divides by a power of the length")
def _():
    expect_near("alpha 1", normalized(-6.0, 3, 1.0), -2.0)
    expect_near("alpha 0", normalized(-6.0, 3, 0.0), -6.0)
    expect_near("alpha 0.5", normalized(-6.0, 4, 0.5), -3.0)


@check("a width of 1 with alpha 0 follows the best token of each step")
def _():
    model = Table({(): [0.1, 0.6, 0.3], (1,): [0.2, 0.1, 0.7]}, [0.9, 0.05, 0.05])
    ((tokens, score),) = beam_search(model, 0, 1, 10, alpha=0.0)
    expect("tokens", tokens, (1, 2, 0))
    expect_near("score", score, math.log(0.6 * 0.7 * 0.9))


@check("a width of 2 finds a path that greedy search misses")
def _():
    model = Table(
        {(): [0.0, 0.55, 0.45], (1,): [0.34, 0.33, 0.33], (2,): [0.95, 0.03, 0.02]},
        [0.98, 0.01, 0.01],
    )
    tokens, score = beam_search(model, 0, 2, 5, alpha=0.0)[0]
    expect("tokens", tokens, (2, 0))
    expect_near("score", score, math.log(0.45 * 0.95))


@check("a finished sequence takes no place in the beam")
def _():
    model = Table(
        {(): [0.5, 0.3, 0.2], (1,): [0.34, 0.33, 0.33], (2,): [0.98, 0.01, 0.01]},
        [0.98, 0.01, 0.01],
    )
    got = [tokens for tokens, _ in beam_search(model, 0, 2, 5, alpha=0.0)]
    expect("the two best", got, [(0,), (2, 0)])


@check("a wide beam finds all sequences in the right order, for three values of alpha")
def _():
    for alpha in (0.0, 0.7, 1.0):
        got, want = beam_search(random_model, 0, 100, 4, alpha), every_sequence(4, alpha)
        expect(f"number of sequences, alpha {alpha}", len(got), len(want))
        expect(
            f"tokens, alpha {alpha}", [tokens for tokens, _ in got], [tokens for tokens, _ in want]
        )
        for (tokens, score), (_, right) in zip(got, want):
            expect_near(f"score of {tokens}, alpha {alpha}", score, right)


@check("the search goes on while a longer sequence can still win")
def _():
    model = Table({(): [0.6, 0.4], (1,): [0.01, 0.99], (1, 1): [0.01, 0.99]}, [0.99, 0.01])
    tokens, score = beam_search(model, 0, 1, 4, alpha=1.0)[0]
    expect("tokens", tokens, (1, 1, 1, 0))
    expect_near("score", score, math.log(0.4 * 0.99**3) / 4)


@check("the search stops when nothing better can come, with one model call for each step")
def _():
    model = Table({}, [0.97, 0.02, 0.01])
    beam_search(model, 0, 2, 50, alpha=0.0)
    expect("calls with width 2 and alpha 0", model.calls, 2)
    model = Table({}, [0.97, 0.02, 0.01])
    beam_search(model, 0, 1, 50, alpha=1.0)
    expect("calls with width 1 and alpha 1", model.calls, 1)


@check("at max_length the live sequences count as finished")
def _():
    got = beam_search(Table({}, [0.0, 0.7, 0.3]), 0, 2, 3, alpha=1.0)
    expect("tokens", [tokens for tokens, _ in got][0], (1, 1, 1))
    expect("number of sequences", len(got), 2)
    expect_near("score", got[0][1], math.log(0.7))


@check("a forbidden token never comes back, even with room in the beam")
def _():
    model = Table({(): [0.0, 0.0, 1.0], (2,): [0.0, 1.0, 0.0]}, [1.0, 0.0, 0.0])
    got = beam_search(model, 0, 5, 6, alpha=1.0)
    expect("sequences", [tokens for tokens, _ in got], [(2, 1, 0)])


if __name__ == "__main__":
    run_checks()
