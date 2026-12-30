"""Complete the controller tests and run python3 replan-after-a-slip.py."""

from itertools import product
from typing import NamedTuple
import unittest
from unittest.mock import patch
from inspect import signature


class Trial(NamedTuple):
    positions: tuple
    commands: tuple
    mean_error: float
    success: bool


def frame(position):
    return "." * position + "@" + "." * (5 - position)


def predict(position, command):
    return min(5, max(0, position + command))


def locate(image):
    """Return the zero-based marker position. Raise ValueError unless
    the image is a six-character string with one @ and five dots.
    """
    if (not isinstance(image, str) or len(image) != 6 or
            image.count("@") != 1 or image.count(".") != 5):
        raise ValueError("Supply six pixels with one marker and five dots.")
    return image.index("@")


def plan(start, target, steps):
    """Given valid positions and 1 to 5 steps, return a tuple of commands.

    Minimize in order: final distance, sum of distances after each command,
    count of nonzero commands and finally the command tuple in lexical order.
    Use predict without slips. Each command is -1, 0 or 1.
    """
    def score(commands):
        position = start
        total = 0
        for command in commands:
            position = predict(position, command)
            total += abs(target - position)
        return abs(target - position), total, sum(map(abs, commands)), commands

    return min(product((-1, 0, 1), repeat=steps), key=score)


def run(image, target, steps, slips, mode):
    """Return a Trial. Include only positions AFTER commands. Use all steps.

    Inputs have a valid target and 1 to 5 steps. Slips is a set of one-based
    command numbers on which the position stays unchanged. Do not give the
    planner the slip schedule. Forecast each next position with predict from
    the current observation, even in fixed mode. Measure absolute error.

    Modes are "fixed" (one plan), "update" (replan for the remaining steps)
    and "direct" (move toward the goal or wait at it). Reject invalid modes
    and images with ValueError. Success means ending at the target.
    """
    if mode not in ("fixed", "update", "direct"):
        raise ValueError("Choose fixed, update or direct.")
    position = locate(image)
    fixed = plan(position, target, steps) if mode == "fixed" else ()
    positions, commands = [], []
    error = 0
    for turn in range(1, steps + 1):
        if mode == "fixed":
            command = fixed[turn - 1]
        elif mode == "update":
            command = plan(position, target, steps - turn + 1)[0]
        else:
            command = (target > position) - (target < position)
        forecast = predict(position, command)
        image = frame(position if turn in slips else forecast)
        position = locate(image)
        error += abs(position - forecast)
        commands.append(command)
        positions.append(position)
    return Trial(tuple(positions), tuple(commands), error / steps, position == target)


# ---------------------------------------------------------------------------
# Checks. Read them, but do not change anything below this line.
# ---------------------------------------------------------------------------

class ControllerChecks(unittest.TestCase):
    def test_read_marker(self):
        for position in range(6):
            self.assertEqual(locate(frame(position)), position)
        for image in ("......", "@....@", "...@", ".@...?", None):
            with self.subTest(image=image), self.assertRaises(ValueError):
                locate(image)

    def test_plans(self):
        self.assertEqual(plan(1, 4, 4), (1, 1, 1, 0))
        self.assertEqual(plan(5, 3, 3), (-1, -1, 0))
        self.assertEqual(plan(0, 0, 2), (0, 0))
        self.assertEqual(plan(5, 0, 2), (-1, -1))

    def test_loss_of_motion(self):
        fixed = run(".@....", 4, 4, {2}, "fixed")
        self.assertEqual(fixed, Trial((2, 2, 3, 3), (1, 1, 1, 0), .25, False))
        for mode in ("update", "direct"):
            self.assertEqual(run(".@....", 4, 4, {2}, mode),
                             Trial((2, 2, 3, 4), (1, 1, 1, 1), .25, True))

    def test_planning_observations(self):
        # On an empty rail the direct rule can produce the same moves as search.
        expected = {
            "fixed": [(1, 4, 4)],
            "update": [(1, 4, 4), (2, 4, 3), (2, 4, 2), (3, 4, 1)],
            "direct": [],
        }
        parameters = signature(plan)
        for mode, inputs in expected.items():
            with self.subTest(mode=mode), patch(__name__ + ".plan", wraps=plan) as search:
                run(".@....", 4, 4, {2}, mode)
                actual = [parameters.bind(*call.args, **call.kwargs).args
                          for call in search.call_args_list]
                self.assertEqual(actual, inputs)

    def test_same_conditions(self):
        for start, target in product(range(6), repeat=2):
            for slips in (set(), {1}, {2, 3}, {1, 2, 3, 4}):
                with self.subTest(start=start, target=target, slips=slips):
                    args = frame(start), target, 4, slips
                    trial = run(*args, "update")
                    self.assertEqual(trial, run(*args, "direct"))
                    self.assertEqual(trial.success, abs(start - target) <= 4 - len(slips))
                    if not slips:
                        self.assertEqual(run(*args, "fixed"), trial)

    def test_controls(self):
        with self.assertRaises(ValueError):
            run("......", 4, 3, set(), "fixed")
        with self.assertRaises(ValueError):
            run(".@....", 4, 3, set(), "unknown")
        self.assertEqual(run("@.....", 0, 2, {1}, "direct"), Trial((0, 0), (0, 0), 0, True))


def run_checks():
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(ControllerChecks)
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
