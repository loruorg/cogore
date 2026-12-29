"""k-means from scratch.

Write the functions that raise NotImplementedError. Then run: python3 k-means.py
Needs numpy.
"""

import sys
import traceback

import numpy as np


def squared_distances(points, centers):
    """Returns the squared distance from each point to each center.

    points has the shape (n, d), centers (k, d) and the result (n, k).
    Use no Python loop. No value may be below zero.
    """
    points = np.asarray(points, dtype=float)
    centers = np.asarray(centers, dtype=float)
    # |p - c|^2 = |p|^2 + |c|^2 - 2 p.c needs one (n, k) array and no (n, k, d) array.
    point_norms = (points**2).sum(axis=1)[:, None]
    center_norms = (centers**2).sum(axis=1)[None, :]
    distances = point_norms + center_norms - 2 * points @ centers.T
    return np.maximum(distances, 0.0)  # Rounding can give a value such as -1e-15.


def seed_centers(points, k, rng):
    """Picks k points as the first centers and returns them with the shape (k, d).

    The first center is a uniform random point. The chance of a point to be the next one
    is in proportion to its squared distance to the nearest center chosen so far.
    Take all random numbers from rng, a numpy Generator.
    """
    points = np.asarray(points, dtype=float)
    centers = [points[rng.integers(len(points))]]
    nearest = squared_distances(points, centers[0][None, :])[:, 0]
    while len(centers) < k:
        total = nearest.sum()
        # A total of zero means that every point lies on a center. Then any point will do.
        chance = nearest / total if total > 0 else None
        centers.append(points[rng.choice(len(points), p=chance)])
        nearest = np.minimum(nearest, squared_distances(points, centers[-1][None, :])[:, 0])
    return np.array(centers)


def update_centers(points, labels, centers):
    """Returns the new centers: the mean of the points that carry each label.

    A cluster with no points moves to the point with the largest distance to its own
    center, measured with the centers that you get here. If two clusters are empty, they
    move to two different points. Do not change the arrays that you get.
    """
    points = np.asarray(points, dtype=float)
    moved = np.array(centers, dtype=float)
    distance = ((points - moved[labels]) ** 2).sum(axis=1)
    for cluster in range(len(moved)):
        members = points[labels == cluster]
        if len(members):
            moved[cluster] = members.mean(axis=0)
        else:
            farthest = distance.argmax()
            moved[cluster] = points[farthest]
            distance[farthest] = -1.0
    return moved


def kmeans(points, k, rng, max_steps=100, tolerance=1e-9):
    """Returns (centers, labels, history).

    history holds the inertia after each assignment. Inertia is the sum over all points of
    the squared distance to the nearest center. Stop after max_steps updates, or when one
    update lowers the inertia by no more than tolerance times its value.
    The labels and the last inertia must belong to the centers that you return.
    """

    def assign(centers):
        distances = squared_distances(points, centers)
        return distances.argmin(axis=1), float(distances.min(axis=1).sum())

    centers = seed_centers(points, k, rng)
    labels, inertia = assign(centers)
    history = [inertia]
    for _ in range(max_steps):
        centers = update_centers(points, labels, centers)
        labels, inertia = assign(centers)
        history.append(inertia)
        if history[-2] - history[-1] <= tolerance * history[-2]:
            break
    return centers, labels, history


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


def expect_close(label, got, want, tolerance=1e-9):
    if got is None:
        raise AssertionError(f"{label}: expected an array or a number, got None")
    got, want = np.asarray(got, dtype=float), np.asarray(want, dtype=float)
    if got.shape != want.shape:
        raise AssertionError(f"{label}: expected shape {want.shape}, got shape {got.shape}")
    with np.errstate(invalid="ignore"):  # Two equal infinities are close too.
        wrong = ~((got == want) | (np.abs(got - want) <= tolerance))
    if wrong.any():
        place = tuple(int(index) for index in np.argwhere(wrong)[0])
        where = f" at {place}" if place else ""
        raise AssertionError(f"{label}{where}: expected {want[place]:.9g}, got {got[place]:.9g}")


def blobs(rng, middles, count=40):
    """count points round each middle, with a standard deviation of 1."""
    return np.concatenate([rng.normal(middle, 1.0, (count, len(middle))) for middle in middles])


@check("squared_distances equals a slow loop and is never below zero")
def _():
    rng = np.random.default_rng(0)
    points, centers = rng.normal(5, 3, (7, 4)), rng.normal(5, 3, (3, 4))
    slow = [
        [sum((p - c) ** 2 for p, c in zip(point, center)) for center in centers] for point in points
    ]
    expect_close("distances", squared_distances(points, centers), slow)
    many = rng.normal(5, 3, (300, 4))
    lowest = squared_distances(many, many).min()
    expect_true(f"expected no value below 0, got {lowest:.3g}", lowest >= 0)


@check("seed_centers never takes two equal points while another point is left")
def _():
    points = np.array([[0.0, 0.0]] * 50 + [[9.0, 0.0], [0.0, 9.0], [9.0, 9.0]])
    for seed in range(20):
        centers = seed_centers(points, 4, np.random.default_rng(seed))
        expect("shape", np.shape(centers), (4, 2))
        expect(
            "different centers", len({tuple(center) for center in np.asarray(centers).tolist()}), 4
        )


@check("seed_centers uses the squared distance as the weight")
def _():
    points, second = np.array([[0.0], [1.0], [3.0]]), []
    for seed in range(4000):
        first, then = seed_centers(points, 2, np.random.default_rng(seed))[:, 0]
        if first == 0:
            second.append(then)
    share = np.mean(np.array(second) == 3)
    expect_true(
        f"after 0, expected 3 in 90% of the draws (9 to 1), got {share:.0%}", 0.86 < share < 0.94
    )


@check("update_centers gives the mean, also for integer points")
def _():
    points = np.array([[0, 0], [1, 0], [10, 4], [11, 5]])
    centers = np.array([[0, 0], [10, 4]])
    moved = update_centers(points, np.array([0, 0, 1, 1]), centers)
    expect_close("centers", moved, [[0.5, 0.0], [10.5, 4.5]])
    expect("the centers you got", centers.tolist(), [[0, 0], [10, 4]])


@check("empty clusters move to the farthest points, each to its own")
def _():
    points = np.array([[0.0], [1.0], [2.0], [50.0], [90.0]])
    labels = np.zeros(5, dtype=int)
    moved = update_centers(points, labels, np.array([[0.0], [500.0], [600.0]]))
    expect_close("the cluster with points", moved[0], [28.6])
    expect("the two empty clusters", sorted(np.asarray(moved)[1:, 0].tolist()), [50.0, 90.0])


@check("the inertia never rises")
def _():
    for seed in range(10):
        rng = np.random.default_rng(seed)
        _, _, history = kmeans(rng.normal(0, 1, (300, 3)), 8, rng)
        rises = [i for i in range(1, len(history)) if history[i] > history[i - 1] * (1 + 1e-12)]
        expect(f"steps with a rise, seed {seed}", rises, [])
        expect_true(f"expected more than 2 steps, got {len(history)}", len(history) > 2)


@check("labels and inertia belong to the centers that you return")
def _():
    points = np.random.default_rng(1).normal(0, 1, (400, 2))
    for steps in (1, 2, 5):
        centers, labels, history = kmeans(points, 6, np.random.default_rng(2), max_steps=steps)
        distances = ((points[:, None] - centers[None]) ** 2).sum(axis=2)
        stale = int((distances.argmin(axis=1) != labels).sum())
        expect(f"points with an old label after {steps} steps", stale, 0)
        expect_close("last inertia", history[-1], distances.min(axis=1).sum(), 1e-6)


@check("four far blobs are found from each of 30 seeds")
def _():
    middles = [[0, 0], [2000, 0], [0, 2000], [2000, 2000]]
    points = blobs(np.random.default_rng(3), middles)
    parts = points.reshape(4, 40, 2)
    best = ((parts - parts.mean(axis=1, keepdims=True)) ** 2).sum()
    ends = [kmeans(points, 4, np.random.default_rng(seed))[2][-1] for seed in range(30)]
    expect(
        "seeds that reach the best inertia", len([end for end in ends if end < best * 1.001]), 30
    )


if __name__ == "__main__":
    run_checks()
