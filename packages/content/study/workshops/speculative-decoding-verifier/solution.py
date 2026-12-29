"""A speculative decoding verifier with a proof by test.

Write the functions that raise NotImplementedError. Then run:
python3 speculative-decoding-verifier.py
Uses only the standard library.
"""

import random
import sys
import traceback
from collections import defaultdict
from fractions import Fraction


class Chance:
    """All random choices of this file go through flip and pick.

    The checks replace this class with one that walks through every possible path. So use
    no other source of random numbers.
    """

    def __init__(self, seed):
        self.random = random.Random(seed)

    def flip(self, probability):
        """Returns True with this probability."""
        return self.random.random() < probability

    def pick(self, weights):
        """Returns an index. Its chance is in proportion to its weight."""
        return self.random.choices(range(len(weights)), weights)[0]


# A row is a list with the probability of each token. The checks use exact fractions, and
# a server uses floats. Plain arithmetic works for both.


def acceptance(p, q):
    """Returns the chance that a token drawn from the draft row q passes the test against
    the target row p."""
    return sum(min(target, draft) for target, draft in zip(p, q))


def residual(p, q):
    """Returns the row to draw from after a rejection: the part of p above q, scaled to 1.

    If no token has more in p than in q, which only rounding can cause, returns p.
    """
    above = [max(target - draft, 0) for target, draft in zip(p, q)]
    total = sum(above)
    return [weight / total for weight in above] if total else list(p)


def verify(target_rows, draft_rows, drafted, chance):
    """Returns the tokens of one round: 1 to k + 1 tokens for k drafted ones.

    drafted[i] was drawn from draft_rows[i]. target_rows[i] is the row of the target model
    for the same place, and target_rows[k] is its row for the place after the last one.
    Go from left to right. Keep a token with the probability min(1, p / q). At the first
    rejection put a token from the residual in its place and stop. If all tokens pass, add
    one token from the last target row.
    """
    tokens = []
    for p, q, token in zip(target_rows, draft_rows, drafted):
        if not chance.flip(min(1, p[token] / q[token])):
            return tokens + [chance.pick(residual(p, q))]
        tokens.append(token)
    return tokens + [chance.pick(target_rows[len(drafted)])]


def generate(target, draft, prompt, count, k, chance):
    """Returns `count` new tokens after the prompt, a tuple of token IDs.

    draft(tokens) returns the draft row for the place after these tokens.
    target(tokens, drafted) returns len(drafted) + 1 rows with one pass of the large model:
    the rows for the places after tokens, after tokens + drafted[:1], and so on.
    Draft at most k tokens in each round. Cut off what goes beyond `count`.
    """
    tokens = tuple(prompt)
    end = len(tokens) + count
    while len(tokens) < end:
        drafted, draft_rows = [], []
        # The round adds one token of its own, so near the end fewer drafts are enough.
        for _ in range(min(k, end - len(tokens) - 1)):
            draft_rows.append(draft(tokens + tuple(drafted)))
            drafted.append(chance.pick(draft_rows[-1]))
        target_rows = target(tokens, tuple(drafted))
        tokens += tuple(verify(target_rows, draft_rows, drafted, chance))
    return tokens[len(prompt) : end]


def expected_tokens(rate, k):
    """Returns the mean number of tokens of a round when each draft passes with chance rate."""
    # Place i + 1 exists if the first i drafts pass. The sum also works for a rate of 1.
    return sum(rate**passed for passed in range(k + 1))


def best_draft_length(rate, draft_cost, longest):
    """Returns (k, speedup) for the k from 0 to longest with the largest speedup.

    A pass of the target model costs 1 and a pass of the draft model costs draft_cost. A
    round has k draft passes and 1 target pass. With k = 0 the speedup is 1.
    """
    speedups = [expected_tokens(rate, k) / (1 + k * draft_cost) for k in range(longest + 1)]
    best = max(range(longest + 1), key=speedups.__getitem__)
    return best, speedups[best]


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


class Path:
    """Follows a given list of choices and multiplies their probabilities."""

    def __init__(self, choices):
        self.choices = choices
        self.odds = []
        self.probability = Fraction(1)

    def _choose(self, odds):
        place = len(self.odds)
        self.odds.append(odds)
        if place == len(self.choices):  # A new branch: start with its first possible choice.
            self.choices.append(next(index for index, odd in enumerate(odds) if odd > 0))
        self.probability *= odds[self.choices[place]]
        return self.choices[place]

    def flip(self, probability):
        probability = min(1, max(0, probability))
        return self._choose([1 - probability, probability]) == 1

    def pick(self, weights):
        expect_true(
            f"pick needs weights of 0 or more that are not all 0, got {[str(w) for w in weights]}",
            min(weights) >= 0 and sum(weights) > 0,
        )
        return self._choose([weight / sum(weights) for weight in weights])


def every_path(function):
    """Runs function(chance) once for each path of its random choices.

    Returns the exact probability of each result.
    """
    results, choices = defaultdict(Fraction), []
    for _ in range(20000):
        path = Path(choices)
        results[function(path)] += path.probability
        # The next path changes the last choice that still has another possible value.
        while choices:
            last = choices.pop()
            odds = path.odds[len(choices)]
            other = next((index for index in range(last + 1, len(odds)) if odds[index] > 0), None)
            if other is not None:
                choices.append(other)
                break
        if not choices:
            return dict(results)
    raise AssertionError("expected fewer than 20,000 paths, got more")


def expect_same(label, got, want):
    """Compares two distributions. The margin is only for solutions that use floats."""
    for result in sorted({*got, *want}):
        have, need = got.get(result, 0), want.get(result, 0)
        if abs(have - need) > 1e-12:
            raise AssertionError(
                f"{label}, chance of {result}: expected {need} = {float(need):.4f}, got {float(have):.4f}"
            )


def expect_near(label, got, want):
    """Compares numbers or rows. The margin is only for solutions that use floats."""
    pairs = list(zip(got, want)) if isinstance(want, list) else [(got, want)]
    if any(abs(have - need) > 1e-12 for have, need in pairs):
        raise AssertionError(
            f"{label}: expected {[str(need) for _, need in pairs]}, got {[str(have) for have, _ in pairs]}"
        )


def row(*weights):
    return [Fraction(weight, sum(weights)) for weight in weights]


class Toy:
    """A model with 3 tokens whose rows depend on the last two tokens. Some rows have a 0."""

    def __init__(self, seed):
        self.seed, self.passes, self.rows = seed, 0, {}

    def row(self, tokens):
        last = tokens[-2:]
        if last not in self.rows:
            rng = random.Random(f"{self.seed} {last}")
            weights = [rng.randint(0, 4) for _ in range(3)]
            weights[rng.randrange(3)] += 1
            self.rows[last] = row(*weights)
        return self.rows[last]

    def draft(self, tokens):
        return self.row(tuple(tokens))

    def target(self, tokens, drafted):
        self.passes += 1
        text = tuple(tokens) + tuple(drafted)
        return [self.row(text[: len(tokens) + place]) for place in range(len(drafted) + 1)]

    def exact(self, prompt, count):
        """The distribution of `count` tokens when this model draws them one by one."""
        results = {(): Fraction(1)}
        for _ in range(count):
            results = {
                tokens + (token,): chance * p
                for tokens, chance in results.items()
                for token, p in enumerate(self.row(tuple(prompt) + tokens))
                if p
            }
        return results


ROWS = [
    (row(5, 3, 2), row(2, 3, 5)),
    (row(1, 1, 2), row(1, 0, 0)),
    (row(0, 1, 3), row(2, 1, 1)),
    (row(1, 2, 3), row(1, 2, 3)),
]


@check("acceptance is the overlap of the two rows")
def _():
    expect_near("rows 5:3:2 and 2:3:5", acceptance(*ROWS[0]), Fraction(7, 10))
    expect_near("equal rows", acceptance(*ROWS[3]), 1)
    expect_near("rows with nothing in common", acceptance(row(1, 0), row(0, 1)), 0)


@check("residual is the part of the target above the draft")
def _():
    expect_near("rows 5:3:2 and 2:3:5", residual(*ROWS[0]), [1, 0, 0])
    expect_near("rows 1:1:2 and 1:0:0", residual(*ROWS[1]), [0, Fraction(1, 3), Fraction(2, 3)])
    expect_near("equal rows", residual(*ROWS[3]), ROWS[3][0])


@check("the first token of a round has exactly the target distribution")
def _():
    for p, q in ROWS:
        got = every_path(lambda chance: verify([p, p], [q], [chance.pick(q)], chance)[0])
        expect_same(
            f"target {[str(x) for x in p]}, draft {[str(x) for x in q]}", got, dict(enumerate(p))
        )


@check("each place of a round has its own target row, also the extra token")
def _():
    target_rows, draft_rows = (
        [row(5, 3, 2), row(1, 1, 2), row(1, 6, 1)],
        [row(2, 3, 5), row(2, 1, 1)],
    )

    def one_round(chance):
        return tuple(verify(target_rows, draft_rows, [chance.pick(q) for q in draft_rows], chance))

    results = every_path(one_round)
    expect(
        "lengths of a round with 2 drafts", sorted({len(tokens) for tokens in results}), [1, 2, 3]
    )
    for place, p in enumerate(target_rows):
        longer = {tokens: chance for tokens, chance in results.items() if len(tokens) > place}
        got = defaultdict(Fraction)
        for tokens, chance in longer.items():
            got[tokens[place]] += chance / sum(longer.values())
        expect_same(f"place {place + 1}", got, dict(enumerate(p)))


@check("every sequence of 3 tokens has exactly the chance that the target gives it")
def _():
    for seed, k in [(0, 1), (1, 2), (2, 2), (3, 2)]:
        target, draft = Toy(f"target {seed}"), Toy(f"draft {seed}")
        got = every_path(
            lambda chance: tuple(generate(target.target, draft.draft, (0, 1), 3, k, chance))
        )
        expect_same(f"models {seed}, k = {k}", got, target.exact((0, 1), 3))


@check("a draft model equal to the target needs 1 target pass for k + 1 tokens")
def _():
    model = Toy("same")
    tokens = generate(model.target, model.draft, (0, 1), 40, 3, Chance(0))
    expect("number of tokens", len(tokens), 40)
    expect("target passes for 40 tokens with k = 3", model.passes, 10)


@check("with floats and 40,000 samples the result is the same")
def _():
    target, draft = Toy("target float"), Toy("draft float")
    rows = {}

    def floats(model, tokens):
        key = (model.seed, tokens[-2:])
        if key not in rows:
            rows[key] = [float(p) for p in model.row(tokens)]
        return rows[key]

    def score(tokens, drafted):
        text = tokens + drafted
        return [floats(target, text[: len(tokens) + place]) for place in range(len(drafted) + 1)]

    chance, counts = Chance(0), defaultdict(int)
    for _ in range(40000):
        counts[
            tuple(generate(score, lambda tokens: floats(draft, tokens), (0, 1), 2, 2, chance))
        ] += 1
    for tokens, p in target.exact((0, 1), 2).items():
        share = counts[tokens] / 40000
        expect_true(
            f"share of {tokens}: expected {float(p):.3f} within 0.012, got {share:.3f}",
            abs(share - p) < 0.012,
        )


@check("expected_tokens equals the exact mean length of a round")
def _():
    p, q = ROWS[0]
    for k in (1, 2, 3):
        lengths = every_path(
            lambda chance: len(
                verify([p] * (k + 1), [q] * k, [chance.pick(q) for _ in range(k)], chance)
            )
        )
        mean = sum(length * chance for length, chance in lengths.items())
        expect_near(f"k = {k}, rate 7/10", expected_tokens(Fraction(7, 10), k), mean)
    expect_near("k = 4, rate 1", expected_tokens(1, 4), 5)


@check("best_draft_length weighs accepted tokens against the cost of the draft")
def _():
    for rate, cost, want in [
        (0.8, 0.05, (8, 3.0921)),
        (0.5, 0.1, (2, 1.4583)),
        (0.2, 0.3, (0, 1.0)),
        (1.0, 0.1, (16, 6.5385)),
    ]:
        k, speedup = best_draft_length(rate, cost, 16)
        expect(f"k for rate {rate} and cost {cost}", k, want[0])
        expect(f"speedup for rate {rate} and cost {cost}", round(float(speedup), 4), want[1])


if __name__ == "__main__":
    run_checks()
