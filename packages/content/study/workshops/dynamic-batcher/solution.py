"""A dynamic batcher with a deadline.

Write the methods that raise NotImplementedError. Then run: python3 dynamic-batcher.py
Uses only the standard library.
"""

import asyncio
import selectors
import sys
import traceback

from collections import OrderedDict


class Batcher:
    """Collects single items into batches for a function that is cheaper per item in bulk.

    A batch starts when max_size items wait, or when the oldest item has waited max_wait
    seconds. It takes the oldest items first, at most max_size. Only one batch runs at a
    time. Use the clock of the event loop, asyncio.get_running_loop().time().
    """

    def __init__(self, run_batch, max_size, max_wait):
        """run_batch is a coroutine function: list of items to list of results."""
        self.run_batch = run_batch
        self.max_size = max_size
        self.max_wait = max_wait
        self.waiting = OrderedDict()  # future: (deadline, item), the oldest first
        self.changed = asyncio.Event()
        self.closed = False
        self.worker = None

    async def submit(self, item):
        """Waits for a batch with this item and returns the result of the item.

        If run_batch raises an error, or returns the wrong number of results, each caller of
        this batch gets an error and later batches run as usual.
        If the caller is cancelled while the item waits, the item leaves the queue.
        Raises RuntimeError after close.
        """
        if self.closed:
            raise RuntimeError("the batcher is closed")
        loop = asyncio.get_running_loop()
        if self.worker is None:
            self.worker = asyncio.create_task(self._work())
        future = loop.create_future()
        self.waiting[future] = (loop.time() + self.max_wait, item)
        self.changed.set()
        try:
            return await future
        finally:
            self.waiting.pop(future, None)  # Still there only if the caller was cancelled.

    async def close(self):
        """Refuses new items, runs the waiting ones now and returns when all are done."""
        self.closed = True
        self.changed.set()
        if self.worker is not None:
            await self.worker

    # Add your own helper methods here.
    async def _work(self):
        """Runs batches one after the other until the batcher is closed and empty."""
        loop = asyncio.get_running_loop()
        while self.waiting or not self.closed:
            left = None  # With no item there is no deadline: wait for a change.
            if self.waiting:
                deadline, _ = next(iter(self.waiting.values()))
                left = deadline - loop.time()
                if len(self.waiting) >= self.max_size or left <= 0 or self.closed:
                    count = min(self.max_size, len(self.waiting))
                    await self._run([self.waiting.popitem(last=False) for _ in range(count)])
                    continue
            self.changed.clear()
            try:
                await asyncio.wait_for(self.changed.wait(), left)
            except asyncio.TimeoutError:
                pass

    async def _run(self, batch):
        futures = [future for future, _ in batch]
        try:
            results = await self.run_batch([item for _, (_, item) in batch])
            if len(results) != len(batch):
                raise RuntimeError(
                    f"run_batch got {len(batch)} items and gave {len(results)} results"
                )
        except Exception as error:
            for future in futures:
                if not future.done():
                    future.set_exception(error)
        else:
            for future, result in zip(futures, results):
                if not future.done():  # A caller that was cancelled has a finished future.
                    future.set_result(result)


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


class JumpSelector(selectors.DefaultSelector):
    """Makes the clock of the event loop jump to the next timer, so no check has to wait."""

    now = 0.0
    turns = 0

    def select(self, timeout=None):
        events = super().select(0)
        self.turns += 1
        expect_true(
            "the event loop turned 100,000 times: something runs in a circle", self.turns < 100000
        )
        if not events and timeout is None:
            raise AssertionError("a caller waits for ever: no timer runs and no task can go on")
        if not events:
            self.now += timeout
        return events


def run(main):
    """Runs a coroutine on an event loop with the jumping clock."""
    selector = JumpSelector()
    loop = asyncio.SelectorEventLoop(selector)
    loop.time = lambda: selector.now
    loop.set_exception_handler(lambda *_: None)
    try:
        return loop.run_until_complete(main)
    finally:
        for task in asyncio.all_tasks(loop):
            task.cancel()
            try:
                loop.run_until_complete(asyncio.wait([task]))
            except (AssertionError, RuntimeError):
                pass
        loop.close()


def now():
    return round(asyncio.get_running_loop().time(), 6)


class Machine:
    """A run_batch that needs `seconds` for each batch and writes down what it gets."""

    def __init__(self, seconds=0.0):
        self.seconds = seconds
        self.batches = []
        self.busy = False

    async def __call__(self, items):
        expect_true("expected one batch at a time, but two run together", not self.busy)
        self.busy = True
        self.batches.append((now(), list(items)))
        await asyncio.sleep(self.seconds)
        self.busy = False
        if "bad" in items:
            raise ValueError("bad item")
        if "short" in items:
            return []
        return [f"{item}!" for item in items]


async def submit_at(batcher, seconds, item):
    """Submits after some seconds. Returns the result or the name of the error, and the time."""
    await asyncio.sleep(seconds)
    try:
        result = await batcher.submit(item)
    except Exception as error:
        result = f"error {type(error).__name__}"
    return result, now()


async def play(machine, arrivals, max_size=4, max_wait=1.0):
    batcher = Batcher(machine, max_size, max_wait)
    return await asyncio.gather(*(submit_at(batcher, seconds, item) for seconds, item in arrivals))


@check("a single item runs after max_wait")
def _():
    machine = Machine(0.5)
    expect("result and time", run(play(machine, [(0.0, "a")])), [("a!", 1.5)])
    expect("batches", machine.batches, [(1.0, ["a"])])


@check("a full batch runs at once, and each caller gets its own result")
def _():
    machine = Machine(0.5)
    got = run(play(machine, [(0.1, "a"), (0.2, "b"), (0.3, "c"), (0.4, "d")]))
    expect("batches", machine.batches, [(0.4, ["a", "b", "c", "d"])])
    expect("results and times", got, [("a!", 0.9), ("b!", 0.9), ("c!", 0.9), ("d!", 0.9)])


@check("the deadline belongs to the oldest item, and a new item does not move it")
def _():
    machine = Machine()
    run(play(machine, [(0.0, "a"), (0.4, "b"), (0.8, "c"), (1.2, "d"), (1.6, "e")], max_size=10))
    expect("batches", machine.batches, [(1.0, ["a", "b", "c"]), (2.2, ["d", "e"])])


@check("ten items at once with max_size 4 give batches of 4, 4 and 2, one at a time")
def _():
    machine = Machine(0.3)
    run(play(machine, [(0.0, number) for number in range(10)]))
    expect("batches", machine.batches, [(0.0, [0, 1, 2, 3]), (0.3, [4, 5, 6, 7]), (1.0, [8, 9])])


@check("items that pass their deadline behind a slow batch run as soon as it ends")
def _():
    machine = Machine(5.0)
    run(play(machine, [(0.0, "a"), (1.5, "b"), (4.0, "c"), (5.5, "d")]))
    expect("batches", machine.batches, [(1.0, ["a"]), (6.0, ["b", "c", "d"])])


@check("an error goes to the callers of its batch only")
def _():
    machine = Machine()
    got = run(
        play(
            machine, [(0.0, "a"), (0.0, "bad"), (2.0, "c"), (4.0, "short"), (4.0, "d"), (6.0, "e")]
        )
    )
    expect("results of the first batch", [got[0][0], got[1][0]], ["error ValueError"] * 2)
    expect("result after the error", got[2][0], "c!")
    expect_true(
        f"no result for an item: expected an error for both callers, got {got[3][0]} and {got[4][0]}",
        got[3][0].startswith("error") and got[4][0].startswith("error"),
    )
    expect("result after that", got[5][0], "e!")


@check("a cancelled caller leaves the queue and hurts nobody")
def _():
    machine = Machine(1.0)

    async def main():
        batcher = Batcher(machine, 4, 1.0)
        tasks = [
            asyncio.create_task(submit_at(batcher, 0.2 * place, item))
            for place, item in enumerate("abc")
        ]
        await asyncio.sleep(0.5)
        tasks[0].cancel()  # It waits in the queue.
        await asyncio.sleep(1.0)
        tasks[1].cancel()  # Its batch runs.
        later = asyncio.create_task(submit_at(batcher, 0.0, "d"))
        return (await tasks[2])[0], (await later)[0]

    expect("results of c and d", run(main()), ("c!", "d!"))
    expect(
        "batches, the first one at the deadline of b",
        machine.batches,
        [(1.2, ["b", "c"]), (2.5, ["d"])],
    )


@check("close runs what waits, waits for the results and refuses new items")
def _():
    machine = Machine(0.5)

    async def main():
        batcher = Batcher(machine, 2, 60.0)
        tasks = [asyncio.create_task(submit_at(batcher, 0.0, item)) for item in "abc"]
        await asyncio.sleep(0.1)
        await batcher.close()
        end = now()
        await asyncio.sleep(0)
        done = [task.done() for task in tasks]
        return end, done, (await submit_at(batcher, 0.0, "late"))[0]

    expect(
        "end of close, tasks done, a late item",
        run(main()),
        (1.0, [True] * 3, "error RuntimeError"),
    )
    expect("batches", machine.batches, [(0.0, ["a", "b"]), (0.5, ["c"])])


@check("close returns when nothing was ever submitted")
def _():
    async def main():
        await Batcher(Machine(), 2, 1.0).close()
        return "closed"

    expect("result", run(main()), "closed")


if __name__ == "__main__":
    run_checks()
