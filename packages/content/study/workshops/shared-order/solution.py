"""Complete three tasks and run python3 shared-order.py."""

import unittest
from typing import NamedTuple


class Order(NamedTuple):
    number: int
    revision: int
    quantity: int


class Receipt(NamedTuple):
    key: str
    order: Order


class Service:
    """A single order. Events run in sequence. Only commit can submit an order."""

    def __init__(self, order):
        self.current = order
        self.receipt = None
        self.effects = []

    def commit(self, key):
        self.effects.append(self.current)
        self.receipt = Receipt(key, self.current)
        return self.receipt


def edit(service, quantity):
    """Return the new order. Raise ValueError if closed or quantity is not
    a positive integer. Treat bool as invalid. Advance revision by one.
    """
    if service.receipt is not None:
        raise ValueError("Start a change request for the submitted order.")
    if type(quantity) is not int or quantity <= 0:
        raise ValueError("Use a positive integer quantity.")
    old = service.current
    service.current = Order(old.number, old.revision + 1, quantity)
    return service.current


def submit(service, key, request, approval, lose_reply=False):
    """Use a nonempty string key. Request and approval are trusted Order
    snapshots, or approval can be None. On a new submission, require both
    snapshots to match service.current and call service.commit(key) once.
    Recover a matching receipt even without fresh approval on a retry.
    Raise ValueError on any conflict or missing approval for a new write.
    With lose_reply, return None after success. Otherwise return the receipt.
    """
    if not isinstance(key, str) or not key:
        raise ValueError("Supply a request key.")
    receipt = service.receipt
    if receipt is not None:
        if receipt != Receipt(key, request):
            raise ValueError("Check the submitted order and its request key.")
    else:
        if request != service.current or approval != service.current:
            raise ValueError("Request approval for the current order.")
        receipt = service.commit(key)
    return None if lose_reply else receipt


def grade(expected, current, effects):
    """Return True only for the expected final order and exactly one
    submission of that order. Effects is a list of Order snapshots.
    """
    return current == expected and effects == [expected]


# ---------------------------------------------------------------------------
# Checks. Read them, but do not change anything below this line.
# ---------------------------------------------------------------------------

class OrderChecks(unittest.TestCase):
    def setUp(self):
        self.start = Order(12, 3, 2)
        self.service = Service(self.start)

    def test_new_revision(self):
        self.assertEqual(edit(self.service, 5), Order(12, 4, 5))
        self.assertEqual(edit(self.service, 2), Order(12, 5, 2))
        self.assertEqual(self.service.current, Order(12, 5, 2))

    def test_invalid_edit(self):
        for quantity in [True, 0, -1, 1.5]:
            with self.subTest(quantity=quantity), self.assertRaises(ValueError):
                edit(self.service, quantity)
        self.assertEqual(self.service.current, self.start)

    def test_late_approval(self):
        updated = edit(self.service, 5)
        for request, approval in [(self.start, self.start), (updated, self.start),
                                  (updated, None), (updated, Order(13, 4, 5))]:
            with self.subTest(request=request, approval=approval), self.assertRaises(ValueError):
                submit(self.service, "K", request, approval)
        self.assertIsNone(self.service.receipt)
        self.assertEqual(self.service.effects, [])
        self.assertEqual(self.service.current, updated)
        self.assertEqual(submit(self.service, "K", updated, updated), Receipt("K", updated))

    def test_lost_reply(self):
        self.assertIsNone(submit(self.service, "K", self.start, self.start, True))
        self.assertEqual(self.service.effects, [self.start])
        for _ in range(2):
            self.assertEqual(submit(self.service, "K", self.start, None), Receipt("K", self.start))
        self.assertEqual(self.service.effects, [self.start])

    def test_conflicts(self):
        with self.assertRaises(ValueError):
            submit(self.service, "", self.start, self.start)
        saved = submit(self.service, "K", self.start, self.start)
        with self.assertRaises(ValueError):
            edit(self.service, 7)
        with self.assertRaises(ValueError):
            submit(self.service, "K", Order(12, 3, 7), self.start)
        with self.assertRaises(ValueError):
            submit(self.service, "Z", self.start, self.start)
        self.assertEqual(self.service.receipt, saved)
        self.assertEqual(self.service.current, self.start)
        self.assertEqual(self.service.effects, [self.start])

    def test_grade(self):
        other = Order(12, 4, 3)
        self.assertTrue(grade(self.start, self.start, [self.start]))
        for effects in [[], [other], [self.start, self.start], [other, self.start]]:
            self.assertFalse(grade(self.start, self.start, effects))
        self.assertFalse(grade(self.start, other, [self.start]))


def run_checks():
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(OrderChecks)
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
