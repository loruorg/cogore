"""A token bucket that many threads share.

Write the methods that raise NotImplementedError. Then run: python3 token-bucket.py
Uses only the standard library.
"""

import sys
import threading
import time
import traceback


class TokenBucket:
    """Holds at most `capacity` tokens, starts full and gains `rate` tokens each second."""

    def __init__(self, rate, capacity, clock=time.monotonic, sleep=time.sleep):
        """Use clock() for the time in seconds and sleep(seconds) to wait."""
        self.rate = rate
        self.capacity = capacity
        self.clock = clock
        self.sleep = sleep
        self.lock = threading.Lock()
        self.tokens = float(capacity)  # The count at the time `updated`. Below 0 it is a debt.
        self.updated = clock()

    def try_take(self, count=1):
        """Takes count tokens and returns True, or takes nothing and returns False.

        Never waits. Raises ValueError when count is above the capacity.
        """
        return self._reserve(count, 0.0) is not None

    def take(self, count=1, timeout=None):
        """Waits until count tokens are there, takes them and returns True.

        Reserve the tokens first, then sleep once, for exactly the time until they exist.
        So callers get their tokens in the order of their calls. Other threads must be able
        to use the bucket during the sleep.
        If the wait would be longer than timeout seconds, return False at once and take
        nothing. Raises ValueError when count is above the capacity.
        """
        wait = self._reserve(count, float("inf") if timeout is None else timeout)
        if wait is None:
            return False
        if wait > 0:
            self.sleep(wait)
        return True

    # Add your own helper methods here.
    def _reserve(self, count, longest_wait):
        """Takes count tokens, also from the future. Returns the seconds until they exist.

        Returns None and changes nothing when this is longer than longest_wait.
        """
        if count > self.capacity:
            raise ValueError(f"{count} tokens never fit in a bucket for {self.capacity}")
        with self.lock:
            now = self.clock()
            tokens = min(self.capacity, self.tokens + (now - self.updated) * self.rate)
            wait = max(0.0, (count - tokens) / self.rate)
            if wait > longest_wait:
                return None
            self.tokens = tokens - count
            self.updated = now
            return wait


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
    """A clock that a check moves by hand. Its sleep only writes the time down."""

    def __init__(self):
        self.now = 0.0
        self.sleeps = []

    def __call__(self):
        return self.now

    def sleep(self, seconds):
        if seconds > 0:
            self.sleeps.append(round(seconds, 6))
        expect_true(
            "expected one sleep for each call of take, got more than 10", len(self.sleeps) <= 10
        )


def new_bucket(rate, capacity, kind=TokenBucket):
    clock = Clock()
    return kind(rate, capacity, clock, clock.sleep), clock


def in_threads(functions):
    """Runs the functions at the same time, each in its own thread, and returns the results."""
    results, start = [None] * len(functions), threading.Barrier(len(functions))

    def work(index):
        start.wait()
        results[index] = functions[index]()

    threads = [
        threading.Thread(target=work, args=(index,), daemon=True) for index in range(len(functions))
    ]
    for thread in threads:
        thread.start()
    end = time.monotonic() + 20
    for thread in threads:
        thread.join(max(0.0, end - time.monotonic()))
    expect_true(
        "expected all threads to end in 20 s, but some still wait",
        not any(t.is_alive() for t in threads),
    )
    return results


class SwitchingBucket(TokenBucket):
    """Lets the other threads run at each read of an attribute. So a race shows at once."""

    def __getattribute__(self, name):
        value = super().__getattribute__(name)
        time.sleep(1e-5)
        return value


@check("the bucket starts full and refuses when it is empty")
def _():
    bucket, _ = new_bucket(10, 3)
    expect(
        "four calls of try_take", [bucket.try_take() for _ in range(4)], [True, True, True, False]
    )


@check("tokens come back with time, up to the capacity")
def _():
    bucket, clock = new_bucket(10, 5)
    expect("take 5", bucket.try_take(5), True)
    clock.now += 0.25
    expect(
        "after 0.25 s: 3, then 2 tokens", [bucket.try_take(3), bucket.try_take(2)], [False, True]
    )
    clock.now += 3600
    expect("tokens after an hour", sum(bucket.try_take() for _ in range(100)), 5)


@check("many polls lose no part of a token")
def _():
    bucket, clock = new_bucket(1, 5)
    bucket.try_take(5)
    got = 0
    for _ in range(1000):
        clock.now += 0.3
        got += bucket.try_take()
    expect_true(
        f"polls each 0.3 s for 300 s at 1 token/s: expected 299 to 301 tokens, got {got}",
        299 <= got <= 301,
    )


@check("a count above the capacity raises ValueError")
def _():
    bucket, _ = new_bucket(10, 5)
    for method in (bucket.try_take, bucket.take):
        try:
            method(6)
        except ValueError:
            continue
        raise AssertionError(
            f"{method.__name__}(6) with a capacity of 5: expected ValueError, got no error"
        )


@check("40 threads get exactly 10 tokens from a bucket with 10")
def _():
    bucket, _ = new_bucket(1e-9, 10, SwitchingBucket)
    got = in_threads([lambda: sum(bucket.try_take() for _ in range(2)) for _ in range(40)])
    expect("tokens given out", sum(got), 10)


@check("take sleeps once, for the time until its own tokens exist")
def _():
    bucket, clock = new_bucket(10, 2)
    expect(
        "two calls with tokens there",
        [bucket.take(), bucket.take(), clock.sleeps],
        [True, True, []],
    )
    for _ in range(3):
        expect("take() on an empty bucket", bucket.take(), True)
    expect("sleeps of three calls at the same moment", clock.sleeps, [0.1, 0.2, 0.3])


@check("try_take gets nothing while earlier callers of take still wait")
def _():
    bucket, clock = new_bucket(10, 5)
    bucket.take(5)
    bucket.take(4)
    clock.now += 0.3
    expect("after 0.3 s, with 0.4 s of tokens promised", bucket.try_take(), False)
    clock.now += 0.25
    expect("after 0.55 s", bucket.try_take(), True)


@check("a take that would pass its timeout returns False at once and takes nothing")
def _():
    bucket, clock = new_bucket(10, 5)
    bucket.try_take(4)
    expect("take(5, timeout=0.3), which needs 0.4 s", bucket.take(5, timeout=0.3), False)
    expect("sleeps", clock.sleeps, [])
    expect("the token that was there", bucket.try_take(), True)
    expect("take(5, timeout=0.6), which needs 0.5 s", bucket.take(5, timeout=0.6), True)
    expect("sleeps", clock.sleeps, [0.5])


@check("other threads can use the bucket while one sleeps")
def _():
    awake, asleep = threading.Event(), threading.Event()

    def long_sleep(_):
        asleep.set()
        awake.wait(10)

    bucket = TokenBucket(1, 1, Clock(), long_sleep)
    bucket.try_take()
    sleeper = threading.Thread(target=bucket.take, daemon=True)
    sleeper.start()
    asleep.wait(5)
    other = threading.Thread(target=bucket.try_take, daemon=True)
    other.start()
    other.join(2)
    blocked = other.is_alive()
    awake.set()
    sleeper.join(1)
    expect_true(
        "expected try_take to return while another thread sleeps, but it blocked for 2 s",
        not blocked,
    )


@check("on the real clock, 8 threads stay within the rate")
def _():
    bucket = TokenBucket(rate=200, capacity=10)
    start = time.monotonic()
    in_threads([lambda: [bucket.take() for _ in range(10)] for _ in range(8)])
    seconds = time.monotonic() - start
    # 80 tokens, 10 of them at the start: (80 - 10) / 200 = 0.35 s.
    expect_true(
        f"80 tokens: expected 0.35 s or a little more, got {seconds:.2f} s", 0.32 <= seconds < 3
    )


if __name__ == "__main__":
    run_checks()
