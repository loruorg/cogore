"""REINFORCE and PPO-clip on a bandit, with a baseline.

Write the functions that raise NotImplementedError. Then run:
python3 policy-gradient-bandit.py
Needs numpy.
"""

import itertools
import math
import sys
import traceback

import numpy as np


def log_softmax(logits):
    """Returns the log probability of each arm. Logits of 1000 must work."""
    shifted = logits - logits.max()
    return shifted - np.log(np.exp(shifted).sum())


def policy_gradient(logits, actions, advantages):
    """Returns the gradient of the mean of advantages[i] * log p(actions[i]) for the logits.

    actions holds arm numbers with the shape (n,), and the result has the shape of logits.
    It points uphill: a step along it makes actions with a positive advantage more likely.
    """
    # The gradient of log p(a) is the one-hot vector of a minus the probabilities.
    one_hot = np.eye(len(logits))[actions]
    return (advantages[:, None] * (one_hot - np.exp(log_softmax(logits)))).mean(axis=0)


def leave_one_out(rewards):
    """Returns a baseline for each sample: the mean reward of the other samples."""
    return (rewards.sum() - rewards) / (len(rewards) - 1)


def ppo_objective(logits, old_logs, actions, advantages, clip):
    """Returns the mean of min(r * A, clamp(r, 1 - clip, 1 + clip) * A), a number.

    r is p(action) / p_old(action). old_logs[i] is the log probability of actions[i] under
    the policy that drew the sample.
    """
    ratio = np.exp(log_softmax(logits)[actions] - old_logs)
    clamped = np.clip(ratio, 1 - clip, 1 + clip)
    return float(np.minimum(ratio * advantages, clamped * advantages).mean())


def ppo_gradient(logits, old_logs, actions, advantages, clip):
    """Returns the gradient of ppo_objective for the logits, uphill."""
    ratio = np.exp(log_softmax(logits)[actions] - old_logs)
    # The clamped branch is flat. It is the smaller one only when the ratio already moved
    # too far in the direction that the advantage asks for.
    flat = np.where(advantages > 0, ratio > 1 + clip, ratio < 1 - clip)
    # The gradient of r is r times the gradient of log p.
    return policy_gradient(logits, actions, np.where(flat, 0.0, ratio * advantages))


def reinforce_step(logits, actions, rewards, rate):
    """Returns new logits after one step of REINFORCE with the leave-one-out baseline."""
    return logits + rate * policy_gradient(logits, actions, rewards - leave_one_out(rewards))


def ppo_step(logits, actions, rewards, rate, clip, epochs):
    """Returns new logits after `epochs` gradient steps on ppo_objective with one batch.

    `logits` is the policy that drew the batch. The advantage is the reward minus the
    leave-one-out baseline.
    """
    advantages = rewards - leave_one_out(rewards)
    old_logs = log_softmax(logits)[actions]  # Fixed for all epochs of this batch.
    for _ in range(epochs):
        logits = logits + rate * ppo_gradient(logits, old_logs, actions, advantages, clip)
    return logits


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


def numeric_gradient(function, logits, step=1e-6):
    slope = np.zeros_like(logits)
    for arm in range(len(logits)):
        move = np.eye(len(logits))[arm] * step
        slope[arm] = (function(logits + move) - function(logits - move)) / (2 * step)
    return slope


def probabilities(logits):
    powers = np.exp(logits - np.max(logits))
    return powers / powers.sum()


def every_batch(logits, arm_rewards, size, estimate):
    """The exact mean and variance of a gradient estimate, over all batches of this size."""
    p, mean, square = probabilities(logits), 0.0, 0.0
    for actions in itertools.product(range(len(logits)), repeat=size):
        actions = np.array(actions)
        gradient = estimate(actions, arm_rewards[actions])
        chance = p[actions].prod()
        mean, square = mean + chance * gradient, square + chance * gradient**2
    return mean, square - mean**2


def true_gradient(logits, arm_rewards):
    """The gradient of the mean reward: p * (reward - mean reward)."""
    p = probabilities(logits)
    return p * (arm_rewards - p @ arm_rewards)


def train(step, seed, batches, size=32, offset=0.0):
    """Trains on 5 arms with noise. Returns the final chance of the best arm."""
    rng = np.random.default_rng(seed)
    means = rng.permutation([0.0, 0.2, 0.4, 0.6, 1.0]) + offset
    logits = np.zeros(5)
    for _ in range(batches):
        actions = rng.choice(5, size=size, p=probabilities(logits))
        logits = step(logits, actions, means[actions] + rng.normal(0, 0.5, size))
    return float(probabilities(logits)[means.argmax()])


LOGITS, ARM_REWARDS = np.array([0.3, -0.5, 0.9]), np.array([1.0, 3.0, 0.0])


@check("log_softmax is right and works for logits of 1000")
def _():
    expect_close("small logits", log_softmax(np.log([1.0, 2.0, 5.0])), np.log([0.125, 0.25, 0.625]))
    with np.errstate(over="raise", invalid="raise", divide="raise"):
        expect_close(
            "large logits",
            log_softmax(np.array([1000.0, 1000.0, 0.0])),
            [-math.log(2), -math.log(2), -1000 - math.log(2)],
        )


@check("policy_gradient agrees with a finite difference")
def _():
    actions, advantages = np.array([0, 2, 2, 1]), np.array([1.0, -2.0, 0.5, 3.0])

    def objective(logits):
        return (advantages * np.log(probabilities(logits))[actions]).mean()

    want = numeric_gradient(objective, LOGITS)
    expect_close("gradient", policy_gradient(LOGITS, actions, advantages), want, 1e-6)


@check("leave_one_out is the mean of the other rewards")
def _():
    expect_close("baseline", leave_one_out(np.array([1.0, 2.0, 6.0])), [4.0, 3.5, 1.5])


@check("with the baseline, the mean over all batches is exactly the true gradient")
def _():
    for size in (2, 3):
        mean, _ = every_batch(
            LOGITS,
            ARM_REWARDS,
            size,
            lambda actions, rewards: reinforce_step(LOGITS, actions, rewards, 1.0) - LOGITS,
        )
        expect_close(f"mean over all batches of {size}", mean, true_gradient(LOGITS, ARM_REWARDS))


@check("the baseline removes the noise that a constant in the reward adds")
def _():
    shifted = ARM_REWARDS + 100.0
    mean, noise = every_batch(
        LOGITS,
        shifted,
        3,
        lambda actions, rewards: reinforce_step(LOGITS, actions, rewards, 1.0) - LOGITS,
    )
    plain_mean, plain = every_batch(
        LOGITS, shifted, 3, lambda actions, rewards: policy_gradient(LOGITS, actions, rewards)
    )
    expect_close("mean without a baseline", plain_mean, true_gradient(LOGITS, shifted))
    expect_close("mean with the baseline", mean, true_gradient(LOGITS, shifted))
    expect_true(
        f"expected less than 1/500 of the variance {plain.sum():.4g}, got {noise.sum():.4g}",
        noise.sum() < plain.sum() / 500,
    )


@check("at the old policy, ppo_gradient equals the policy gradient")
def _():
    actions, advantages = np.array([0, 2, 2, 1]), np.array([1.0, -2.0, 0.5, 3.0])
    old_logs = np.log(probabilities(LOGITS))[actions]
    expect_close(
        "gradient",
        ppo_gradient(LOGITS, old_logs, actions, advantages, 0.2),
        policy_gradient(LOGITS, actions, advantages),
    )


@check("the clip stops a sample only when it already moved far enough in its own direction")
def _():
    one_hot_minus_p = np.array([1.0, 0.0, 0.0]) - probabilities(LOGITS)
    log_p = math.log(probabilities(LOGITS)[0])
    for ratio, advantage, moves in [
        (1.5, 1, 0),
        (0.5, 1, 1),
        (1.5, -1, 1),
        (0.5, -1, 0),
        (1.1, 1, 1),
        (0.9, -1, 1),
    ]:
        old_logs = np.array([log_p - math.log(ratio)])
        got = ppo_gradient(LOGITS, old_logs, np.array([0]), np.array([float(advantage)]), 0.2)
        expect_close(
            f"ratio {ratio}, advantage {advantage}",
            got,
            moves * ratio * advantage * one_hot_minus_p,
        )


@check("ppo_objective has the right value, and ppo_gradient is its slope")
def _():
    log_p = np.log(probabilities(LOGITS))
    old_logs = log_p[[0, 0, 1, 1]] - np.log([1.5, 0.5, 1.5, 0.5])
    got = ppo_objective(
        LOGITS, old_logs, np.array([0, 0, 1, 1]), np.array([1.0, 1.0, -1.0, -1.0]), 0.2
    )
    expect_close("mean of 1.2, 0.5, -1.5 and -0.8", got, -0.15)
    for seed in range(20):
        rng = np.random.default_rng(seed)
        actions, advantages = rng.integers(0, 3, 12), rng.normal(0, 1, 12)
        old_logs = np.log(probabilities(LOGITS + rng.normal(0, 0.4, 3)))[actions]
        want = numeric_gradient(
            lambda logits: ppo_objective(logits, old_logs, actions, advantages, 0.2), LOGITS
        )
        expect_close(
            f"gradient, sample {seed}",
            ppo_gradient(LOGITS, old_logs, actions, advantages, 0.2),
            want,
            1e-6,
        )


@check("many epochs on one batch cannot push the policy far")
def _():
    actions, rewards = np.array([0, 1, 2, 3] * 4), np.array([1.0, 0.0, 0.0, 0.0] * 4)
    after = probabilities(ppo_step(np.zeros(4), actions, rewards, rate=0.05, clip=0.2, epochs=2000))
    # Arm 0 stops its own push at 0.25 * 1.2 = 0.3. The three bad arms go on down to
    # 0.25 * 0.8 = 0.2 each, and this lifts arm 0 to 0.4.
    expect_true(
        f"chance of the good arm after 2,000 epochs: expected 0.39 to 0.42, got {after[0]:.3f}",
        0.39 <= after[0] <= 0.42,
    )


@check("both methods find the best arm for 10 seeds, also with rewards near 10")
def _():
    methods = {
        "REINFORCE": (
            lambda logits, actions, rewards: reinforce_step(logits, actions, rewards, 0.5),
            300,
        ),
        "PPO": (
            lambda logits, actions, rewards: ppo_step(logits, actions, rewards, 0.5, 0.2, 10),
            60,
        ),
    }
    for name, (step, batches) in methods.items():
        for offset in (0.0, 10.0):
            chances = [train(step, seed, batches, offset=offset) for seed in range(10)]
            expect_true(
                f"{name}, rewards plus {offset:.0f}: expected a mean chance above 0.9, got {np.mean(chances):.2f}",
                np.mean(chances) > 0.9,
            )


if __name__ == "__main__":
    run_checks()
