"""A continuous-batching scheduler with paged memory, as a simulator.

Write the parts that raise NotImplementedError. Then run:
python3 continuous-batching-scheduler.py
Uses only the standard library.
"""

import random
import sys
import traceback
from collections import deque
from dataclasses import dataclass, field


class PagePool:
    """`count` pages of cache memory, with the IDs 0 to count - 1."""

    def __init__(self, count):
        self.count = count
        self._free = list(range(count))
        self._is_free = [True] * count

    @property
    def free(self):
        """The number of free pages."""
        return len(self._free)

    def take(self, count):
        """Returns a list with the IDs of count pages. If too few are free, takes none and
        returns None."""
        if count > len(self._free):
            return None
        pages = [self._free.pop() for _ in range(count)]
        for page in pages:
            self._is_free[page] = False
        return pages

    def give_back(self, pages):
        """Makes the pages free. Raises ValueError for a page that is free already."""
        for page in pages:
            if self._is_free[page]:
                raise ValueError(f"page {page} is free already")
            self._is_free[page] = True
            self._free.append(page)


@dataclass(eq=False)
class Request:
    name: str
    prompt: int  # Tokens in the prompt.
    output: int  # Tokens to make, 1 or more.
    arrival: int = 1  # The step in which it arrives.
    made: int = 0  # Output tokens made so far. They never get lost.
    cached: int = 0  # Tokens whose keys and values are in the pages.
    pages: list = field(default_factory=list)
    first_token: int = None  # The step that made the first output token.
    finished: int = None  # The step that made the last one.

    @property
    def todo(self):
        """The number of tokens to process before the model can make the next output token.

        The context is the prompt and the output tokens made so far. For a request that has
        its prompt in the cache this is 1: the token of the step before.
        """
        return self.prompt + self.made - self.cached


class Scheduler:
    """Decides, step by step, which tokens the model processes.

    waiting holds the requests without pages, the next one to run first. running holds the
    others, the longest running one first.
    """

    def __init__(self, pool, page_size, max_running, token_budget):
        """A step processes at most token_budget tokens and at most max_running requests."""
        if token_budget < max_running:
            raise ValueError("each running request needs room for one token in each step")
        self.pool = pool
        self.page_size = page_size
        self.max_running = max_running
        self.token_budget = token_budget
        self.waiting = deque()
        self.running = []
        self.now = 0  # The number of the present step. The first step is 1.
        self.preemptions = 0

    def pages_for(self, tokens):
        """The number of pages that hold this many tokens."""
        return -(-tokens // self.page_size)

    def submit(self, request):
        """Puts the request at the end of the queue.

        Raises ValueError for a request that does not fit even when it is alone. The last
        output token never needs a place in the cache.
        """
        if self.pages_for(request.prompt + request.output - 1) > self.pool.count:
            raise ValueError(f"{request.name} can never fit in {self.pool.count} pages")
        self.waiting.append(request)

    def preempt(self, request):
        """Takes all pages from a running request and puts it at the front of the queue.

        It keeps its output tokens, but its whole context must be processed again.
        """
        self.running.remove(request)
        self.pool.give_back(request.pages)
        request.pages = []
        request.cached = 0
        self.waiting.appendleft(request)
        self.preemptions += 1

    def step(self):
        """Runs one step and returns its work as a list of (request, tokens) pairs.

        1. Running requests come first, the longest running one first. Each gets its todo,
           or what is left of the token budget. It takes new pages for these tokens if it
           needs them. If too few pages are free, preempt the request that started last,
           again and again, until the pages are there. That can be the request itself.
        2. Then start waiting requests, strictly in the order of the queue, while there is
           budget, a place below max_running, and enough free pages for the whole context.
           Take all these pages at once. The tokens can be fewer than the context if the
           budget ends. The rest of the prompt follows in the next steps.
           Requests that get 0 tokens are not in the list of work.
        3. Each request whose todo is now 0 makes one output token. If it is the last one,
           the request is finished: it leaves running and gives its pages back.
        """
        self.now += 1
        budget = self.token_budget
        work = []
        for request in list(self.running):
            if request not in self.running:
                continue  # An older request took its pages in this step.
            tokens = min(request.todo, budget)
            missing = self.pages_for(request.cached + tokens) - len(request.pages)
            while missing > self.pool.free and request in self.running:
                self.preempt(self.running[-1])
            if request in self.running and tokens:
                if missing > 0:
                    request.pages += self.pool.take(missing)
                work.append((request, tokens))
                budget -= tokens

        while self.waiting and budget and len(self.running) < self.max_running:
            request = self.waiting[0]
            pages = self.pool.take(self.pages_for(request.todo))
            if pages is None:
                break  # A smaller request behind it must not pass, or it could wait for ever.
            self.waiting.popleft()
            self.running.append(request)
            request.pages = pages
            tokens = min(request.todo, budget)
            work.append((request, tokens))
            budget -= tokens

        for request, tokens in work:
            request.cached += tokens
            if request.todo:
                continue
            request.made += 1
            if request.first_token is None:
                request.first_token = self.now
            if request.made == request.output:
                request.finished = self.now
                self.running.remove(request)
                self.pool.give_back(request.pages)
                request.pages = []
        return work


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


def simulate(scheduler, requests, watch=None):
    """Submits each request in the step of its arrival and runs until all are finished."""
    later = deque(sorted(requests, key=lambda request: request.arrival))
    history = []
    while later or scheduler.waiting or scheduler.running:
        while later and later[0].arrival <= scheduler.now + 1:
            scheduler.submit(later.popleft())
        before = [(request, request.todo, request.made) for request in scheduler.running]
        work = scheduler.step()
        history.append([(request.name, tokens) for request, tokens in work])
        if watch:
            watch(scheduler, before, work, requests)
        expect_true(
            "expected all requests to finish in 5,000 steps, but some still wait",
            scheduler.now < 5000,
        )
    return history


def watch_rules(scheduler, before, work, requests):
    """The rules that must hold after each step."""
    now, pool = scheduler.now, scheduler.pool
    tokens = {request.name: count for request, count in work}
    expect(f"step {now}, requests that got work twice", len(work) - len(tokens), 0)
    expect_true(
        f"step {now}: expected at most {scheduler.token_budget} tokens, got {sum(tokens.values())}",
        sum(tokens.values()) <= scheduler.token_budget,
    )
    expect_true(
        f"step {now}: expected at most {scheduler.max_running} running requests, got {len(work)}",
        max(len(work), len(scheduler.running)) <= scheduler.max_running,
    )
    used = [page for request in scheduler.running for page in request.pages]
    expect(f"step {now}, pages that two requests share", len(used) - len(set(used)), 0)
    expect(f"step {now}, free pages", pool.free, pool.count - len(used))
    for request in scheduler.running:
        low, high = (
            scheduler.pages_for(count) for count in (request.cached, request.prompt + request.made)
        )
        expect_true(
            f"step {now}, {request.name} with {request.cached} cached tokens: expected {low} to {high} pages, got {len(request.pages)}",
            low <= len(request.pages) <= high,
        )
    for request in scheduler.waiting:
        expect(
            f"step {now}, cached tokens and pages of {request.name}, which waits",
            (request.cached, request.pages),
            (0, []),
        )
    for request, todo, made in before:
        expect_true(f"step {now}: {request.name} lost output tokens", request.made >= made)
        if todo == 1 and request not in scheduler.waiting:
            expect(
                f"step {now}, new tokens of {request.name}, which is in decode",
                request.made - made,
                1,
            )
    order = {request: place for place, request in enumerate(requests)}
    queue = [order[request] for request in [*scheduler.running, *scheduler.waiting]]
    expect(f"step {now}, order of running and then waiting requests", queue, sorted(queue))


def new_scheduler(pages, page_size=4, max_running=4, token_budget=16):
    return Scheduler(PagePool(pages), page_size, max_running, token_budget)


@check("PagePool gives each page once and takes nothing when too few are free")
def _():
    pool = PagePool(5)
    first, second = pool.take(2), pool.take(2)
    expect("different pages", len({*first, *second}), 4)
    expect("take(2) with 1 free page, then the free pages", (pool.take(2), pool.free), (None, 1))
    pool.give_back(first)
    expect("free pages after give_back", pool.free, 3)
    try:
        pool.give_back(first)
    except ValueError:
        return
    raise AssertionError("give_back of a free page: expected ValueError, got no error")


@check("submit refuses only a request that can never fit")
def _():
    scheduler = new_scheduler(3)  # 12 tokens
    exact = Request("exact", prompt=9, output=4)
    simulate(scheduler, [exact], watch_rules)
    expect("output tokens of a request that needs 12 places", exact.made, 4)
    try:
        scheduler.submit(Request("too big", prompt=9, output=5))
    except ValueError:
        return
    raise AssertionError("a request that needs 13 places of 12: expected ValueError, got no error")


@check("one request: the prompt goes in parts, then one token for each step")
def _():
    request = Request("a", prompt=10, output=4)
    history = simulate(new_scheduler(8, token_budget=4), [request], watch_rules)
    expect(
        "tokens for each step",
        [tokens for step in history for _, tokens in step],
        [4, 4, 2, 1, 1, 1],
    )
    expect(
        "steps of the first and the last output token",
        (request.first_token, request.finished),
        (3, 6),
    )


@check("requests in decode get a token in each step while a long prompt loads")
def _():
    requests = [Request("a", 4, 30), Request("b", 4, 30), Request("long", 100, 2, arrival=3)]
    history = simulate(new_scheduler(60, token_budget=10), requests, watch_rules)
    expect("step 5", history[4], [("a", 1), ("b", 1), ("long", 8)])
    expect("last steps of a and b", (requests[0].finished, requests[1].finished), (30, 30))
    expect("first token of the long request, after 13 parts", requests[2].first_token, 15)


@check("a free place is filled in the next step")
def _():
    requests = [
        Request(f"{group}{place}", 4, 40 if place == 0 else 4)
        for group in "abcd"
        for place in range(4)
    ]
    scheduler = new_scheduler(200, token_budget=64)
    simulate(scheduler, requests, watch_rules)
    # 16 requests in 4 places. If each group of 4 waits for its longest member, it takes 160 steps.
    expect_true(f"expected at most 70 steps, got {scheduler.now}", scheduler.now <= 70)


@check("without pages, the request that started last loses its place, not its output")
def _():
    a, b = Request("a", 4, 9), Request("b", 4, 9)
    scheduler = new_scheduler(4)
    history = simulate(scheduler, [a, b], watch_rules)
    # Both need a third page in step 6. Then b waits until a is finished in step 9.
    expect("preemptions", scheduler.preemptions, 1)
    expect(
        "work in steps 5, 6 and 10",
        [history[4], history[5], history[9]],
        [[("a", 1), ("b", 1)], [("a", 1)], [("b", 9)]],
    )
    expect("last steps of a and b", (a.finished, b.finished), (9, 13))


@check("a large request at the front does not wait for ever behind small ones")
def _():
    small = [Request(f"small {number}", 4, 6, arrival=1 + number) for number in range(60)]
    big = Request("big", 40, 2, arrival=5)
    scheduler = new_scheduler(12)
    requests = small[:5] + [big] + small[5:]
    simulate(scheduler, requests, watch_rules)
    expect_true(
        f"expected its first token before step 25, got step {big.first_token}", big.first_token < 25
    )


@check("60 random loads with little memory: all rules hold and all requests finish")
def _():
    preemptions = 0
    for seed in range(60):
        rng = random.Random(seed)
        pages, size = rng.randint(8, 20), rng.choice([1, 4, 8])
        scheduler = new_scheduler(pages, size, rng.randint(2, 8), rng.choice([8, 16, 64]))
        requests, arrival = [], 1
        for number in range(25):
            prompt = rng.randint(1, pages * size // 2)
            arrival += rng.randint(0, 3)
            requests.append(
                Request(f"r{number}", prompt, rng.randint(1, pages * size // 2), arrival)
            )
        simulate(scheduler, requests, watch_rules)
        expect(
            f"load {seed}, requests with the wrong number of output tokens",
            [r.name for r in requests if r.made != r.output],
            [],
        )
        expect(f"load {seed}, free pages at the end", scheduler.pool.free, pages)
        preemptions += scheduler.preemptions
    expect_true("expected some preemptions in 60 tight loads, got none", preemptions > 0)


if __name__ == "__main__":
    run_checks()
