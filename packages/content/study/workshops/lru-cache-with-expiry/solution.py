"""An LRU cache with expiry.

Write the methods that raise NotImplementedError. Then run: python3 lru-cache-with-expiry.py
Uses only the standard library.
"""

import heapq

import sys
import time
import traceback

from collections import OrderedDict


class LruCache:
    """Keeps at most `capacity` items. An item can have a time to live (ttl) in seconds."""

    def __init__(self, capacity, clock=time.monotonic):
        """clock() returns the time in seconds. The checks pass a clock that they control."""
        self.capacity = capacity
        self.clock = clock
        self.items = OrderedDict()  # key: (value, end time or None), the oldest use first
        self.ends = []  # a heap of (end time, serial number, key), also with stale entries
        self.serial = 0

    def get(self, key, default=None):
        """Returns the value and makes the item the most recently used one.

        Returns default when the key is missing or when the item is expired.
        """
        self._drop_expired()
        if key not in self.items:
            return default
        self.items.move_to_end(key)
        return self.items[key][0]

    def put(self, key, value, ttl=None):
        """Stores the value and makes the item the most recently used one.

        An item with a ttl is expired from the moment now + ttl. An item without one never
        expires. A put on an existing key replaces the value and the ttl.
        When a new key needs room, remove all expired items first. Remove the least recently
        used item only if the cache is still full.
        """
        self._drop_expired()
        if key not in self.items and len(self.items) >= self.capacity:
            self.items.popitem(last=False)
        end = None if ttl is None else self.clock() + ttl
        self.items[key] = (value, end)
        self.items.move_to_end(key)
        if end is not None:
            self.serial += 1
            heapq.heappush(self.ends, (end, self.serial, key))
        if len(self.ends) > 2 * self.capacity + 16:
            self._rebuild_heap()

    def __len__(self):
        """Returns the number of items that are not expired."""
        self._drop_expired()
        return len(self.items)

    # Add your own helper methods here.
    def _drop_expired(self):
        now = self.clock()
        while self.ends and self.ends[0][0] <= now:
            end, _, key = heapq.heappop(self.ends)
            # The item may have a new end time by now. Then this heap entry is stale.
            if key in self.items and self.items[key][1] == end:
                del self.items[key]

    def _rebuild_heap(self):
        self.ends = []
        for serial, (key, (_, end)) in enumerate(self.items.items()):
            if end is not None:
                self.ends.append((end, serial, key))
        self.serial = len(self.items)
        heapq.heapify(self.ends)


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


class Clock:
    """A clock that stands still until a check moves it."""

    def __init__(self):
        self.now = 100.0

    def __call__(self):
        return self.now


def new_cache(capacity):
    clock = Clock()
    return LruCache(capacity, clock), clock


def held(value):
    """Counts the entries of all containers inside an object."""
    if isinstance(value, dict):
        return len(value) + sum(held(item) for item in value.values())
    if isinstance(value, (list, tuple, set)) or hasattr(value, "popleft"):
        return len(value) + sum(held(item) for item in value)
    return 0


@check("get returns what put stored, and the default for a missing key")
def _():
    cache, _ = new_cache(2)
    cache.put("a", 1)
    cache.put("none", None)
    expect("get('a')", cache.get("a"), 1)
    expect("get('b', 'missing')", cache.get("b", "missing"), "missing")
    expect("a stored None", cache.get("none", "missing"), None)


@check("a full cache drops the least recently used item, and get counts as a use")
def _():
    cache, _ = new_cache(2)
    cache.put("a", 1)
    cache.put("b", 2)
    cache.get("a")
    cache.put("c", 3)
    expect("a, b, c", [cache.get(key) for key in "abc"], [1, None, 3])


@check("a put on an existing key is a use and pushes nothing out")
def _():
    cache, _ = new_cache(2)
    cache.put("a", 1)
    cache.put("b", 2)
    cache.put("b", 20)
    expect("a, b after a second put of b", [cache.get(key) for key in "ab"], [1, 20])
    cache.put("a", 10)
    cache.put("c", 3)
    expect("a, b, c after puts of a and c", [cache.get(key) for key in "abc"], [10, None, 3])


@check("an item is there just before its end time and gone at it")
def _():
    cache, clock = new_cache(2)
    cache.put("a", 1, ttl=10)
    clock.now = 109.9
    expect("after 9.9 s", cache.get("a"), 1)
    clock.now = 110.0
    expect("after 10 s", cache.get("a", "gone"), "gone")


@check("a new put replaces the old ttl, and get does not extend it")
def _():
    cache, clock = new_cache(3)
    cache.put("a", 1, ttl=5)
    cache.put("b", 2, ttl=5)
    cache.put("c", 3, ttl=5)
    clock.now += 4
    cache.put("a", 1, ttl=5)
    cache.put("b", 2)
    cache.get("c")
    clock.now += 4
    expect(
        "a with a new ttl, b with none, c with the old one",
        [cache.get(key) for key in "abc"],
        [1, 2, None],
    )
    clock.now += 1
    expect("a after its second ttl", cache.get("a"), None)


@check("an expired item leaves before a live one")
def _():
    cache, clock = new_cache(3)
    cache.put("live", 1)
    cache.put("short", 2, ttl=5)
    cache.put("late", 3, ttl=50)
    clock.now += 6
    cache.put("new", 4)
    expect(
        "live, short, late, new",
        [cache.get(key) for key in ("live", "short", "late", "new")],
        [1, None, 3, 4],
    )


@check("len counts only the items that are not expired")
def _():
    cache, clock = new_cache(10)
    for number in range(8):
        cache.put(number, number, ttl=number + 1)
    expect("at the start", len(cache), 8)
    clock.now += 3
    expect("after 3 s", len(cache), 5)


@check("it agrees with a slow model over 20,000 random calls")
def _():
    import random

    rng = random.Random(0)
    cache, clock = new_cache(8)
    model = []  # (key, value, end time), the oldest use first
    for turn in range(20000):
        clock.now += rng.choice([0, 0, 1])
        model = [row for row in model if row[2] > clock.now]
        key = rng.randrange(16)
        old = [row for row in model if row[0] == key]
        rest = [row for row in model if row[0] != key]
        if rng.random() < 0.5:
            expect(f"call {turn}, get({key})", cache.get(key), old[0][1] if old else None)
            model = rest + old
        else:
            ttl = rng.choice([None, 2, 10, 40])
            cache.put(key, turn, ttl)
            if not old and len(rest) == 8:
                rest = rest[1:]
            model = rest + [(key, turn, float("inf") if ttl is None else clock.now + ttl)]
    expect("len at the end", len(cache), len(model))


@check("put stays fast with 50,000 items in the cache")
def _():
    cache, _ = new_cache(50000)
    end = time.perf_counter() + 4
    for number in range(70000):
        cache.put(number, number, ttl=1e9)
        in_time = time.perf_counter() < end
        expect_true(
            f"expected 70,000 puts in 4 s, got only {number + 1}: do not scan all items", in_time
        )


@check("100,000 puts on 10 keys leave no pile of old entries")
def _():
    cache, _ = new_cache(10)
    for number in range(100000):
        cache.put(number % 10, number, ttl=1e6 + number)
    entries = held(vars(cache))
    expect_true(
        f"expected fewer than 1,000 entries in all containers, got {entries}", entries < 1000
    )


if __name__ == "__main__":
    run_checks()
