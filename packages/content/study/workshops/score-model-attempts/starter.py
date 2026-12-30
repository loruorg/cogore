"""Score saved predictions. Run python3 score-model-attempts.py."""

import unittest


def grade(rows, key):
    """Return {(group, item): (correct, cost)} for every item in key.

    Each row is (group, item, prediction, evidence, cost). The key maps each
    group to an ordered dict of item IDs and expected (prediction, evidence).
    Use (False, 0) for a missing reply. Raise ValueError on an empty key or
    group, duplicate or unexpected items, or a cost other than a positive int.
    """
    raise NotImplementedError("Complete grade.")


def attempts(rows, key, picks, fee):
    """Return (first passes, covered, selected passes, first cost, full cost).

    Use the item order in key. Selections in picks start at 1. Charge fee
    once per group for the full service. Raise ValueError for a missing
    reply, a fee that is not a nonnegative int, different groups in picks
    and key, or a pick that is not an int from 1 to the group size.
    """
    raise NotImplementedError("Complete attempts.")


def clips(rows, key):
    """Return (correct clips, groups with all clips correct, total credits).

    Use grade. A missing clip fails its group, even if all other clips pass.
    """
    raise NotImplementedError("Complete clips.")


def draw_gap(base, tuned, draw):
    """Given two dicts of group ID to bool, return mean tuned minus base.

    The list draw contains group IDs and can repeat an ID. Raise ValueError
    for an empty draw, different group sets or an unknown group in the draw.
    """
    raise NotImplementedError("Complete draw_gap.")


# ---------------------------------------------------------------------------
# Checks. Read them, but do not change anything below this line.
# ---------------------------------------------------------------------------

LAMP_KEY = {
    "AB": {"A": ("left", "0.4s"), "B": ("right", "1.4s")},
    "CD": {"C": ("right", "0.4s"), "D": ("left", "1.4s")},
}
LAMPS = [
    ("AB", "A", "left", "0.4s", 2),
    ("AB", "B", "left", "1.4s", 2),
    ("CD", "C", "right", "0.4s", 2),
    ("CD", "D", "right", "1.4s", 2),
]

# Each order asks for a count in pieces. Keep labels separate from predictions.
ORDERS = {
    group: {i: (count, "pieces") for i in range(1, 5)}
    for group, count in zip("ABCDEF", (20, 45, 32, 10, 28, 60))
}


def saved(counts):
    return [(group, i, count, "pieces", 3)
            for group, answers in zip("ABCDEF", counts)
            for i, count in enumerate(answers, 1)]


BASE = saved([(20, 19, 18, 22), (45, 42, 30, 30), (31, 32, 33, 30),
              (9, 9, 10, 9), (20, 20, 24, 28), (59, 59, 59, 59)])
TUNED = saved([(20, 20, 20, 21), (45, 40, 45, 45), (32, 32, 30, 33),
               (10, 9, 9, 9), (27, 27, 27, 27), (50, 50, 50, 50)])
BASE_PICKS = dict(zip("ABCDEF", (1, 1, 2, 1, 4, 1)))
TUNED_PICKS = dict(zip("ABCDEF", (1, 1, 2, 2, 1, 1)))


class Checks(unittest.TestCase):
    def test_evidence_and_missing(self):
        rows = [("AB", "A", "left", "1.4s", 2), LAMPS[2]]
        self.assertEqual(grade(rows, LAMP_KEY), {
            ("AB", "A"): (False, 2), ("AB", "B"): (False, 0),
            ("CD", "C"): (True, 2), ("CD", "D"): (False, 0),
        })

    def test_bad_records(self):
        for key in ({}, {"AB": {}}):
            self.assertRaises(ValueError, grade, [], key)
        self.assertRaises(ValueError, grade, LAMPS * 2, LAMP_KEY)
        self.assertRaises(ValueError, grade, [("CD", "B", "left", "0.4s", 2)], LAMP_KEY)
        for cost in (-1, 0, 1.5, True):
            self.assertRaises(ValueError, grade, [(*LAMPS[0][:4], cost)], LAMP_KEY)

    def test_service(self):
        self.assertEqual(attempts(BASE, ORDERS, BASE_PICKS, 2), (2, 5, 4, 18, 84))
        self.assertEqual(attempts(reversed(TUNED), ORDERS, TUNED_PICKS, 2),
                         (4, 4, 3, 18, 84))

    def test_costs_and_group_size(self):
        key = {"x": {"a": (1, "g"), "b": (1, "g")}, "y": {"a": (3, "kg")}}
        rows = [("x", "b", 1, "g", 6), ("y", "a", 3, "kg", 4),
                ("x", "a", 1, "kg", 1)]
        self.assertEqual(attempts(rows, key, {"x": 2, "y": 1}, 0), (1, 2, 2, 5, 11))

    def test_invalid_service(self):
        self.assertRaises(ValueError, attempts, BASE[:-1], ORDERS, BASE_PICKS, 2)
        for fee in (-1, 2.5, True):
            self.assertRaises(ValueError, attempts, BASE, ORDERS, BASE_PICKS, fee)
        for pick in (0, -1, 5, 2.0, False):
            self.assertRaises(ValueError, attempts, BASE, ORDERS, dict(BASE_PICKS, B=pick), 2)
        for picks in ({}, dict(BASE_PICKS, H=1)):
            self.assertRaises(ValueError, attempts, BASE, ORDERS, picks, 2)

    def test_media(self):
        self.assertEqual(clips(LAMPS, LAMP_KEY), (2, 0, 8))
        self.assertEqual(clips([], LAMP_KEY), (0, 0, 0))
        fixed = [LAMPS[0], ("AB", "B", "right", "1.4s", 2), LAMPS[2]]
        self.assertEqual(clips(fixed, LAMP_KEY), (3, 1, 6))

    def test_repeated_draw(self):
        base = {"A": True, "B": False}
        tuned = {"A": False, "B": True}
        self.assertAlmostEqual(draw_gap(base, tuned, ["A", "B", "B"]), 1 / 3)
        self.assertRaises(ValueError, draw_gap, base, tuned, [])
        self.assertRaises(ValueError, draw_gap, base, tuned, ["C"])
        self.assertRaises(ValueError, draw_gap, base, {"A": True}, ["A"])


def run_checks():
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(Checks)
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
