"""Replay a model router. Fill in the functions and run python3 replay-a-router.py."""

import math
import unittest
from typing import NamedTuple


class Request(NamedTuple):
    old_large: float
    new_large: float
    used_large: bool
    reward: float
    predicted_small: float
    predicted_large: float


def valid(value):
    return type(value) in (int, float) and 0 <= value <= 1 and math.isfinite(value)


def weight(old_large, new_large, used_large):
    """Return target probability / old probability for the observed action.

    Raise ValueError for invalid probabilities, a non-boolean action, an
    impossible draw or any target action without support. Use valid(value).
    """
    if not valid(old_large) or not valid(new_large) or type(used_large) is not bool:
        raise ValueError("Check both probabilities and the selected action.")
    if (old_large == 0 and new_large > 0) or (old_large == 1 and new_large < 1):
        raise ValueError("Collect outcomes for the missing action before scoring.")
    old = old_large if used_large else 1 - old_large
    new = new_large if used_large else 1 - new_large
    if old == 0:
        raise ValueError("Check the action against the recorded probability.")
    return new / old


def estimate(rows):
    """Return (IPS, doubly robust mean) for a nonempty iterable of Request.

    Raise ValueError for an empty sample or invalid probabilities, rewards
    or actions. Use valid(value) for rewards and predictions too.
    """
    count = 0
    ips = corrected = 0.0
    for row in rows:
        w = weight(row.old_large, row.new_large, row.used_large)
        small, large = row.predicted_small, row.predicted_large
        if not all(valid(value) for value in (small, large, row.reward)):
            raise ValueError("Check the reward and both predictions.")
        prediction = row.new_large * large + (1 - row.new_large) * small
        observed = large if row.used_large else small
        ips += w * row.reward
        corrected += prediction + w * (row.reward - observed)
        count += 1
    if count == 0:
        raise ValueError("Supply at least one logged request.")
    return ips / count, corrected / count


def budget(decisions, credits, minutes):
    """Each decision is (use_large, review) with two booleans.

    A small call costs 1 credit and a large one costs 4. Review takes 2 minutes.
    Return (cost, time, fits). Reject invalid flags or negative or non-integer
    limits with ValueError. An empty list needs no time or credits.
    """
    if any(type(limit) is not int or limit < 0 for limit in (credits, minutes)):
        raise ValueError("Use whole nonnegative limits.")
    cost = time = 0
    for large, review in decisions:
        if type(large) is not bool or type(review) is not bool:
            raise ValueError("Use boolean routing and review decisions.")
        cost += 4 if large else 1
        time += 2 if review else 0
    return cost, time, cost <= credits and time <= minutes


# ---------------------------------------------------------------------------
# Checks. Read them, but do not change anything below this line.
# ---------------------------------------------------------------------------

class RouterChecks(unittest.TestCase):
    def test_small_and_large(self):
        self.assertEqual(weight(.25, .75, True), 3)
        self.assertAlmostEqual(weight(.25, .75, False), 1 / 3)
        self.assertEqual(weight(1, 1, True), 1)
        self.assertEqual(weight(0, 0, False), 1)
        self.assertEqual(weight(.25, 0, True), 0)

    def test_unsupported_or_impossible(self):
        for args in [(0, .1, False), (1, .9, True), (0, 0, True), (1, 1, False),
                     (-.1, .2, True), (.4, math.nan, True), (.4, .2, 1)]:
            with self.subTest(args=args), self.assertRaises(ValueError):
                weight(*args)

    def test_correct_both_actions(self):
        rows = [Request(.25, .75, True, 1, .2, .6),
                Request(.75, .5, False, 0, .4, .8)]
        ips, corrected = estimate(iter(rows))
        self.assertAlmostEqual(ips, 1.5)
        self.assertAlmostEqual(corrected, (.5 + 3 * .4 + .6 - 2 * .4) / 2)

    def test_mismatches_count(self):
        rows = [Request(.25, 1, True, 1, .1, .6),
                Request(.75, 1, False, 0, .2, .4)]
        ips, corrected = estimate(rows)
        self.assertEqual(ips, 2)
        self.assertAlmostEqual(corrected, (2.2 + .4) / 2)

    def test_bad_rows(self):
        with self.assertRaises(ValueError):
            estimate([])
        row = Request(.5, .5, True, 1, .2, .7)
        for bad in [row._replace(reward=None), row._replace(predicted_small=1.01),
                    row._replace(predicted_large=math.inf), row._replace(old_large=1)]:
            with self.subTest(row=bad), self.assertRaises(ValueError):
                estimate([bad])

    def test_fixed_batch(self):
        self.assertEqual(budget([(False, False), (True, True)], 5, 2), (5, 2, True))
        self.assertEqual(budget([(True, True)], 4, 1), (4, 2, False))
        self.assertEqual(budget([(True, False)], 3, 2), (4, 0, False))
        self.assertEqual(budget([], 0, 0), (0, 0, True))
        for args in [([], -1, 2), ([(0, True)], 1, 1), ([], 1, .5)]:
            with self.subTest(args=args), self.assertRaises(ValueError):
                budget(*args)


def run_checks():
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(RouterChecks)
    total = suite.countTestCases()
    passed = 0
    for test in suite:
        result = test.run()
        if result.wasSuccessful():
            passed += 1
        else:
            print(test.id(), (result.failures or result.errors)[0][1].strip().splitlines()[-1])
    print(f"{passed} of {total} checks pass.")
    if passed != total:
        raise SystemExit(1)


if __name__ == "__main__":
    run_checks()
