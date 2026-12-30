"""Control a temporary GPU workspace. Run with python3 workspace-controller.py."""

from dataclasses import dataclass, field
import unittest


@dataclass(frozen=True)
class Request:
    dataset: str
    gpus: int


@dataclass
class Job:
    request: Request
    revision: int = 1
    checks: set = field(default_factory=set)
    cancelled: bool = False


class Pool:
    """One call runs at a time. A successful write can lose its reply."""

    def __init__(self):
        self.quota = {}
        self.workers = set()
        self.sealed = set()
        self.history = []
        self.lose_next = False

    def _committed(self, operation, ref):
        self.history.append((operation, ref))
        if self.lose_next:
            self.lose_next = False
            raise TimeoutError("Reply lost. Read the pool again.")

    def reserve(self, ref, gpus):
        if ref in self.sealed:
            raise ValueError("Closed workspace. Submit a new request.")
        if ref in self.quota:
            if self.quota[ref] != gpus:
                raise ValueError("Quota mismatch. Check the request.")
            return
        self.quota[ref] = gpus
        self._committed("reserve", ref)

    def start(self, ref):
        if ref in self.sealed or ref not in self.quota:
            raise ValueError("Start refused. Check closure and quota.")
        if ref not in self.workers:
            self.workers.add(ref)
            self._committed("start", ref)

    def seal(self, ref):
        if ref not in self.sealed:
            self.sealed.add(ref)
            self._committed("seal", ref)

    def stop(self, ref):
        if ref in self.workers:
            self.workers.remove(ref)
            self._committed("stop", ref)

    def release(self, ref):
        if ref in self.workers or ref not in self.sealed:
            raise ValueError("Seal the workspace and stop its worker first.")
        if ref in self.quota:
            del self.quota[ref]
            self._committed("release", ref)


REQUIRED = frozenset({"access", "restore"})


def submit(jobs, team, key, request):
    """Use the authenticated team and key. A conflict must raise ValueError."""
    if type(request.gpus) is not int or request.gpus < 1:
        raise ValueError("Request a positive whole number of GPUs.")
    ref = (team, key)
    if ref not in jobs:
        jobs[ref] = Job(request)
    elif jobs[ref].request != request:
        raise ValueError("Request changed. Use a different key.")
    return ref


def approve(job, revision, check):
    """Only trusted checks for the active revision can grant approval."""
    if not job.cancelled and revision == job.revision and check in REQUIRED:
        job.checks.add(check)


def cancel(job):
    """Persist the new revision once. Later retries must find the same job."""
    if not job.cancelled:
        job.cancelled = True
        job.revision += 1
        job.checks.clear()


def reconcile(job, ref, pool):
    """Make at most one pool change. Let a timeout reach the caller."""
    if job.cancelled:
        if ref not in pool.sealed:
            pool.seal(ref)
        elif ref in pool.workers:
            pool.stop(ref)
        elif ref in pool.quota:
            pool.release(ref)
        else:
            return "closed"
    elif ref not in pool.quota:
        pool.reserve(ref, job.request.gpus)
    elif not REQUIRED.issubset(job.checks):
        return "waiting"
    elif ref not in pool.workers:
        pool.start(ref)
    else:
        return "running"
    return "updating"


# ---------------------------------------------------------------------------
# Checks. Read them, but do not change anything below this line.
# ---------------------------------------------------------------------------

class ControllerTests(unittest.TestCase):
    def setUp(self):
        self.pool = Pool()
        self.request = Request("revision-6", 8)
        self.ref = ("A", "42")
        self.job = Job(self.request)
        self.jobs = {self.ref: self.job}

    def tick(self):
        return reconcile(self.jobs[self.ref], self.ref, self.pool)

    def settle(self, with_crashes=False):
        for _ in range(5):
            self.pool.lose_next = with_crashes
            count = len(self.pool.history)
            try:
                state = self.tick()
            except TimeoutError:
                self.assertTrue(with_crashes)
                self.assertEqual(len(self.pool.history), count + 1)
                continue
            finally:
                self.pool.lose_next = False
            if state == "updating":
                self.assertFalse(with_crashes, "Let the timeout reach the caller.")
                self.assertEqual(len(self.pool.history), count + 1)
            else:
                self.assertEqual(len(self.pool.history), count)
                return state
        self.fail("The controller did not settle in five calls.")

    def permit(self):
        approve(self.job, 1, "access")
        approve(self.job, 1, "restore")

    def test_team_and_original_inputs(self):
        empty = {}
        self.assertEqual(submit(empty, "A", "42", self.request), self.ref)
        self.assertEqual(empty, self.jobs)
        self.assertEqual(submit(self.jobs, "A", "42", self.request), self.ref)
        self.assertIs(self.jobs[self.ref], self.job)
        for change in [Request("revision-7", 8), Request("revision-6", 4)]:
            with self.assertRaises(ValueError):
                submit(self.jobs, "A", "42", change)
        self.assertEqual(self.job.request, self.request)
        other = submit(self.jobs, "B", "42", self.request)
        self.assertEqual(other, ("B", "42"))
        self.assertIsNot(self.jobs[other], self.job)

    def test_invalid_gpu_counts(self):
        for invalid in [0, -1, 2.5, True]:
            with self.assertRaises(ValueError):
                submit(self.jobs, "A", "43", Request("revision-6", invalid))
        self.assertEqual(list(self.jobs), [self.ref])

    def test_access_alone_is_not_admission(self):
        approve(self.job, 1, "access")
        approve(self.job, 1, "access")
        self.assertEqual(self.job.checks, {"access"})
        self.assertEqual(self.settle(), "waiting")
        self.assertFalse(self.pool.workers)

    def test_approval_order(self):
        self.assertEqual(self.settle(), "waiting")
        self.assertEqual(self.pool.quota, {self.ref: 8})
        for revision, check in [(1, "restore"), (1, "restore"), (0, "access"),
                                (2, "access"), (1, "extra")]:
            approve(self.job, revision, check)
            self.assertEqual(self.settle(), "waiting")
        self.assertEqual(self.job.checks, {"restore"})
        self.assertFalse(self.pool.workers)
        approve(self.job, 1, "access")
        self.assertEqual(self.settle(), "running")
        self.assertEqual(self.pool.workers, {self.ref})

    def test_retry_after_lost_reply(self):
        self.pool.lose_next = True
        with self.assertRaises(TimeoutError):
            self.tick()
        retry = submit(self.jobs, "A", "42", self.request)
        self.assertEqual(retry, self.ref)
        self.assertEqual(self.settle(), "waiting")
        self.permit()
        self.assertEqual(self.settle(with_crashes=True), "running")
        self.assertEqual(self.settle(), "running")
        self.assertEqual(self.pool.history, [("reserve", retry), ("start", retry)])

    def test_cancel_before_first_tick(self):
        self.permit()
        cancel(self.job)
        cancel(self.job)
        for revision in [1, 2]:
            for check in REQUIRED:
                approve(self.job, revision, check)
        self.assertTrue(self.job.cancelled)
        self.assertEqual(self.job.revision, 2)
        self.assertFalse(self.job.checks)
        self.assertEqual(self.settle(), "closed")
        self.assertEqual(self.pool.history, [("seal", self.ref)])
        with self.assertRaises(ValueError):
            self.pool.reserve(self.ref, 8)

    def test_start_wins_race(self):
        self.permit()
        self.assertEqual(self.tick(), "updating")
        cancel(self.job)
        self.pool.start(self.ref)
        self.assertEqual(self.settle(with_crashes=True), "closed")
        operations = [op for op, _ in self.pool.history]
        self.assertEqual(operations, ["reserve", "start", "seal", "stop", "release"])
        self.assertFalse(self.pool.workers)
        self.assertFalse(self.pool.quota)

    def test_closure_wins_race(self):
        self.permit()
        self.assertEqual(self.tick(), "updating")
        cancel(self.job)
        self.assertEqual(self.tick(), "updating")
        self.assertIn(self.ref, self.pool.sealed)
        with self.assertRaises(ValueError):
            self.pool.start(self.ref)
        self.assertEqual(self.settle(), "closed")
        submit(self.jobs, "A", "42", self.request)
        self.assertEqual(self.settle(), "closed")
        self.assertFalse(self.pool.workers)
        self.assertFalse(self.pool.quota)

    def test_cancel_while_waiting(self):
        other = submit(self.jobs, "B", "42", self.request)
        self.pool.reserve(other, 8)
        self.assertEqual(self.settle(), "waiting")
        cancel(self.job)
        self.permit()
        self.assertEqual(self.settle(), "closed")
        self.assertEqual(self.pool.quota, {other: 8})
        self.assertFalse(self.pool.workers)
        self.assertEqual(self.pool.sealed, {self.ref})


def run_checks():
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(ControllerTests)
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
