"""A scalar autograd engine.

Write the parts that raise NotImplementedError. Then run: python3 scalar-autograd.py
Uses only the standard library.
"""

import math
import random
import sys
import traceback


class Value:
    """A number that remembers how it was made.

    parents holds the Values that it was made from. slopes holds, for each parent, the
    derivative of this number for that parent. A leaf has no parents.
    """

    def __init__(self, data, parents=(), slopes=()):
        self.data = float(data)
        self.grad = 0.0
        self.parents = parents
        self.slopes = slopes

    def __add__(self, other):
        """self + other. other is a Value or a plain number."""
        other = as_value(other)
        return Value(self.data + other.data, (self, other), (1.0, 1.0))

    def __mul__(self, other):
        """self * other. other is a Value or a plain number."""
        other = as_value(other)
        return Value(self.data * other.data, (self, other), (other.data, self.data))

    def __pow__(self, power):
        """self ** power, where power is a plain number."""
        slope = power * self.data ** (power - 1) if power else 0.0
        return Value(self.data**power, (self,), (slope,))

    def exp(self):
        result = math.exp(self.data)
        return Value(result, (self,), (result,))

    def log(self):
        """The natural logarithm."""
        return Value(math.log(self.data), (self,), (1.0 / self.data,))

    def tanh(self):
        result = math.tanh(self.data)
        return Value(result, (self,), (1.0 - result * result,))

    def relu(self):
        """max(self, 0). Its slope at 0 is 0."""
        return Value(max(self.data, 0.0), (self,), (1.0 if self.data > 0 else 0.0,))

    def backward(self):
        """Adds d self / d leaf to the grad of each leaf that self depends on.

        Two calls add up in the leaves, because gradient accumulation needs this. The grad
        of a Value with parents counts for the last call only.
        Visit each Value once. A graph with a depth of 50,000 must work, so do not recurse.
        """
        order, seen, stack = [], set(), [(self, False)]
        while stack:
            node, parents_done = stack.pop()
            if parents_done:
                order.append(node)  # Every parent of node is in the list already.
            elif node not in seen:
                seen.add(node)
                stack.append((node, True))
                stack.extend((parent, False) for parent in node.parents)
        for node in order:
            if node.parents:
                node.grad = 0.0
        self.grad += 1.0
        for node in reversed(order):
            for parent, slope in zip(node.parents, node.slopes):
                parent.grad += slope * node.grad

    # The other operators use the ones above. They are complete.
    def __neg__(self):
        return self * -1.0

    def __sub__(self, other):
        return self + -as_value(other)

    def __truediv__(self, other):
        return self * as_value(other) ** -1

    def __radd__(self, other):
        return self + other

    def __rmul__(self, other):
        return self * other

    def __rsub__(self, other):
        return as_value(other) - self

    def __rtruediv__(self, other):
        return as_value(other) / self

    def __repr__(self):
        return f"Value({self.data:.6g}, grad={self.grad:.6g})"


def as_value(number):
    return number if isinstance(number, Value) else Value(number)


def train(parameters, make_loss, rate, steps):
    """Runs gradient descent and returns the loss before each step, as a list of floats.

    parameters is a list of leaves. make_loss() builds a new graph and returns the loss.
    """
    losses = []
    for _ in range(steps):
        loss = make_loss()
        losses.append(loss.data)
        for parameter in parameters:
            parameter.grad = 0.0
        loss.backward()
        for parameter in parameters:
            parameter.data -= rate * parameter.grad
    return losses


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


def expect_near(label, got, want, tolerance=1e-9):
    if not abs(got - want) <= tolerance * max(1.0, abs(want)):
        raise AssertionError(f"{label}: expected {want:.9g}, got {got:.9g}")


def slopes_of(function, *numbers):
    """The gradient of function at numbers, from backward."""
    leaves = [Value(number) for number in numbers]
    function(*leaves).backward()
    return [leaf.grad for leaf in leaves]


def compare(label, function, *numbers):
    """Compares backward with central differences."""
    for index, slope in enumerate(slopes_of(function, *numbers)):
        above, below = list(numbers), list(numbers)
        above[index] += 1e-6
        below[index] -= 1e-6
        numeric = (function(*map(Value, above)).data - function(*map(Value, below)).data) / 2e-6
        expect_near(f"{label}, slope for input {index + 1}", slope, numeric, 1e-6)


class LineLimit:
    """Stops code that runs more than `lines` lines of Python."""

    def __init__(self, lines, message):
        self.left, self.message = lines, message

    def __enter__(self):
        self.before = sys.gettrace()
        sys.settrace(self.trace)

    def __exit__(self, *_):
        sys.settrace(self.before)

    def trace(self, *_):
        self.left -= 1
        if self.left < 0:
            sys.settrace(None)
            raise AssertionError(self.message)
        return self.trace


@check("the forward values are right, also with plain numbers on both sides")
def _():
    a, b = Value(2.0), Value(-3.0)
    expect_near("a * b + 1", (a * b + 1).data, -5.0)
    expect_near("(1 - a) / b", ((1 - a) / b).data, 1 / 3)
    expect_near("2 / a ** 3", (2 / a**3).data, 0.25)
    expect_near(
        "tanh, exp, log, relu",
        (b.tanh() + b.exp() + a.log() + b.relu()).data,
        math.tanh(-3) + math.exp(-3) + math.log(2),
    )


@check("the slopes of + and * are right")
def _():
    expect("a * b + a at (2, -3)", slopes_of(lambda a, b: a * b + a, 2.0, -3.0), [-2.0, 2.0])


@check("each other operation agrees with a finite difference")
def _():
    compare("a ** 3", lambda a: a**3, 1.7)
    compare("a ** -0.5", lambda a: a**-0.5, 1.7)
    compare("exp(a)", lambda a: a.exp(), 0.6)
    compare("log(a)", lambda a: a.log(), 0.6)
    compare("tanh(a)", lambda a: a.tanh(), 0.6)
    compare("relu(a) for a > 0", lambda a: a.relu(), 0.6)
    compare("relu(a) for a < 0", lambda a: a.relu(), -0.6)
    compare("a / b - b", lambda a, b: a / b - b, 0.6, -1.3)


@check("the slopes add up when a Value is used more than once")
def _():
    expect("a * a at 3", slopes_of(lambda a: a * a, 3.0), [6.0])
    expect("a + a at 3", slopes_of(lambda a: a + a, 3.0), [2.0])


@check("a Value passes its gradient on only when the gradient is complete")
def _():
    def diamond(a):
        shared = a * 2.0
        return shared * (shared + 1.0) + shared

    # With s = 2 a the result is s * s + 2 s, so the slope is 2 (2 s + 2) = 28 at a = 3.
    expect("a diamond at 3", slopes_of(diamond, 3.0), [28.0])
    compare(
        "a mixed graph",
        lambda a, b: ((a * b).tanh() + (a - b).exp() * a) / (1 + (a * b) ** 2),
        0.7,
        -0.4,
    )


@check("each Value is visited once: 40 doublings give 2 ** 40 at once")
def _():
    x = total = Value(1.0)
    for _ in range(40):
        total = total + total
    with LineLimit(
        50000,
        "expected at most 50,000 lines of Python for 41 Values, got more: a Value is visited many times",
    ):
        total.backward()
    expect("slope", x.grad, 2.0**40)


@check("a graph with a depth of 50,000 works")
def _():
    x = total = Value(1.0)
    for _ in range(50000):
        total = total + 1.0
    total.backward()
    expect("slope", x.grad, 1.0)


@check("two backward calls add up in the leaves")
def _():
    a, b, c = Value(2.0), Value(3.0), Value(4.0)
    result = (a * b) * c
    result.backward()
    result.backward()
    expect("grads of a, b, c after two calls", [a.grad, b.grad, c.grad], [24.0, 16.0, 12.0])


@check("train takes the right steps down a parabola")
def _():
    x = Value(0.0)
    x.grad = 99.0  # An old gradient must have no effect.
    losses = train([x], lambda: (x - 3.0) ** 2, rate=0.1, steps=4)
    # Each step multiplies the distance to 3 by 1 - 2 * 0.1.
    expect_near("x after 4 steps", x.data, 3 - 3 * 0.8**4)
    expect_near("first loss", losses[0], 9.0)
    expect_near("last loss", losses[-1], 9 * 0.8**6)


@check("a network with 17 weights learns XOR")
def _():
    rng = random.Random(1)
    hidden = [[Value(rng.uniform(-1, 1)) for _ in range(3)] for _ in range(4)]
    output = [Value(rng.uniform(-1, 1)) for _ in range(5)]
    rows = [(0, 0, -1), (0, 1, 1), (1, 0, 1), (1, 1, -1)]

    def predict(x, y):
        units = [(w[0] * x + w[1] * y + w[2]).tanh() for w in hidden]
        return sum((w * unit for w, unit in zip(output, units)), output[4]).tanh()

    def make_loss():
        return sum((predict(x, y) - want) ** 2 for x, y, want in rows) / 4

    losses = train([w for row in hidden for w in row] + output, make_loss, rate=0.3, steps=600)
    expect_true(f"expected a last loss below 0.02, got {losses[-1]:.3g}", losses[-1] < 0.02)
    expect(
        "signs of the predictions",
        [1 if predict(x, y).data > 0 else -1 for x, y, _ in rows],
        [-1, 1, 1, -1],
    )


if __name__ == "__main__":
    run_checks()
