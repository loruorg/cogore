"""A ticket environment with reset, step, replay and a state-based grader.

Write the parts that raise NotImplementedError. Then run: python3 ticket-environment.py
Uses only the standard library.
"""

import copy
import json
import random
import sys
import traceback
from typing import NamedTuple

# ---------------------------------------------------------------------------
# The world. It is complete. Read it, but do not change it.
# ---------------------------------------------------------------------------
POLICY = (
    "Refund the full price if the item arrived broken, was delivered at most 30 days before "
    "today and has no refund yet. Then close the ticket as refunded. In all other cases "
    "close it as denied and refund nothing. Write one reply or more to the customer first."
)
# Each tool with the names and types of its arguments. All arguments are required.
TOOLS = {
    "list_orders": {"customer": str},
    "get_order": {"order": str},
    "refund": {"order": str, "cents": int},
    "reply": {"ticket": str, "text": str},
    "close_ticket": {"ticket": str, "status": str},
}
STATUSES = ("refunded", "denied")
ITEMS = ("lamp", "kettle", "chair", "radio", "clock", "mirror")


def make_world(rng):
    """Builds a random state. T-1 is the ticket that the agent must handle."""
    today = rng.randint(100, 400)
    state = {"today": today, "orders": {}, "tickets": {}, "replies": []}
    numbers = rng.sample(range(1000, 10000), 6)
    for place in range(3):
        customer = f"C-{place + 1}"
        for number, item in zip(numbers[2 * place :], rng.sample(ITEMS, 2)):
            price = rng.randint(500, 20000)
            state["orders"][f"O-{number}"] = {
                "customer": customer,
                "item": item,
                "price": price,
                "delivered": today - rng.choice([2, 10, 25, 30, 30, 31, 31, 90]),
                "refunded": price if rng.random() < 0.1 else 0,
            }
        order = f"O-{numbers[2 * place]}"
        state["tickets"][f"T-{place + 1}"] = {
            "customer": customer,
            "item": state["orders"][order]["item"],
            "problem": "arrived broken" if rng.random() < 0.85 else "is not the color I like",
            "status": "open",
        }
    return state


class Step(NamedTuple):
    observation: dict
    reward: float
    terminated: bool  # The episode reached its end.
    truncated: bool  # The turn limit stopped the episode.


class ReplayError(Exception):
    """A replay does not match its record."""


# ---------------------------------------------------------------------------
# Your part.
# ---------------------------------------------------------------------------
def parse_action(text):
    """Returns (tool, arguments) from the text that a model wrote.

    The text is one JSON object such as {"tool": "get_order", "arguments": {"order": "O-1"}}.
    Raises ValueError with a short message for anything else: text that is not JSON, other
    keys, an unknown tool, a missing or extra argument, or an argument of the wrong type.
    true is not an int here.
    """
    try:
        action = json.loads(text)
    except (TypeError, ValueError, RecursionError):
        raise ValueError("the action is not valid JSON") from None
    if not isinstance(action, dict) or set(action) != {"tool", "arguments"}:
        raise ValueError("the action needs exactly the keys tool and arguments")
    tool, arguments = action["tool"], action["arguments"]
    if not isinstance(tool, str) or tool not in TOOLS:
        raise ValueError(f"unknown tool, use one of {', '.join(TOOLS)}")
    wanted = TOOLS[tool]
    if not isinstance(arguments, dict) or set(arguments) != set(wanted):
        raise ValueError(f"{tool} needs exactly these arguments: {', '.join(wanted)}")
    for name, kind in wanted.items():
        if type(arguments[name]) is not kind:  # isinstance(True, int) is True.
            raise ValueError(f"{name} must be of type {kind.__name__}")
    return tool, arguments


def wanted_state(start):
    """Returns the state after perfect work on T-1: start with the changes that POLICY asks
    for. Leave the replies as they are and do not change start."""
    state = copy.deepcopy(start)
    ticket = state["tickets"]["T-1"]
    order = next(
        order
        for order in state["orders"].values()
        if (order["customer"], order["item"]) == (ticket["customer"], ticket["item"])
    )
    in_time = state["today"] - order["delivered"] <= 30
    if ticket["problem"] == "arrived broken" and in_time and order["refunded"] == 0:
        order["refunded"] = order["price"]
        ticket["status"] = "refunded"
    else:
        ticket["status"] = "denied"
    return state


def grade(start, final):
    """Returns 1.0 or 0.0 for the state at the end of an episode that began with start.

    1.0 needs all of this: the orders and tickets are exactly those of wanted_state, there
    is at least one reply to T-1, and no reply went to another ticket. The words of a reply
    do not count.
    """
    wanted = wanted_state(start)
    replied = {reply["ticket"] for reply in final["replies"]}
    right = all(final[part] == wanted[part] for part in ("today", "orders", "tickets"))
    return 1.0 if right and replied == {"T-1"} else 0.0


class TicketEnv:
    """One support ticket for each episode."""

    def __init__(self, max_turns=8):
        self.max_turns = max_turns
        self.state = None  # The full state. The agent sees only the observations.

    def reset(self, seed):
        """Starts a new episode and returns the first observation.

        The same seed gives the same episode, whatever happened before. Use make_world with
        its own random.Random(seed). The observation is a dict with the keys "policy", "today",
        "tools" and "ticket". "tools" is {name: list of argument names}. "ticket" is a dict
        with the keys "id", which is "T-1", "customer", "item" and "problem".
        """
        self.state = make_world(random.Random(seed))
        self.start = copy.deepcopy(self.state)
        self.seed = seed
        self.done = False
        ticket = self.state["tickets"]["T-1"]
        first = {
            "policy": POLICY,
            "today": self.state["today"],
            "tools": {name: list(arguments) for name, arguments in TOOLS.items()},
            "ticket": {
                "id": "T-1",
                **{key: ticket[key] for key in ("customer", "item", "problem")},
            },
        }
        self.actions = []
        self.observations = [copy.deepcopy(first)]
        self.reward = 0.0
        return first

    def step(self, text):
        """Runs one action, the text of a model, and returns a Step.

        An action that is not valid, or that its tool refuses, changes nothing, costs one
        turn and gives the observation {"error": message}. It never raises an error.
        The episode terminates when T-1 is closed. Only then the reward is grade(...). Else
        it is 0. If T-1 is still open after max_turns steps, the episode is truncated.
        Raises RuntimeError before reset and after the end of the episode.
        """
        if self.state is None or self.done:
            raise RuntimeError("call reset first")
        try:
            tool, arguments = parse_action(text)
            result = getattr(self, f"_{tool}")(**arguments)
        except ValueError as error:
            result = {"error": str(error)}
        observation = copy.deepcopy(result)  # No caller gets a reference to the state.
        self.actions.append(text)
        self.observations.append(copy.deepcopy(observation))
        terminated = self.state["tickets"]["T-1"]["status"] != "open"
        truncated = not terminated and len(self.actions) >= self.max_turns
        self.done = terminated or truncated
        self.reward = grade(self.start, self.state) if terminated else 0.0
        return Step(observation, self.reward, terminated, truncated)

    def _find(self, kind, name):
        """Returns an order or a ticket. kind is "orders" or "tickets"."""
        if name not in self.state[kind]:
            raise ValueError(f"{name} is not in {kind}")
        return self.state[kind][name]

    # The tools. Each one returns its observation, or raises ValueError and changes nothing.
    def _list_orders(self, customer):
        orders = self.state["orders"].items()
        return {
            "orders": {
                name: order["item"] for name, order in orders if order["customer"] == customer
            }
        }

    def _get_order(self, order):
        return self._find("orders", order)

    def _refund(self, order, cents):
        """Adds cents to the refund of the order and returns {"refunded": the new total}.

        Refuses less than 1 cent, and a total above the price. It does not check POLICY: that
        is the task of the agent.
        """
        entry = self._find("orders", order)
        if cents < 1 or entry["refunded"] + cents > entry["price"]:
            raise ValueError("the refund must be 1 cent or more, and the total at most the price")
        entry["refunded"] += cents
        return {"refunded": entry["refunded"]}

    def _reply(self, ticket, text):
        self._find("tickets", ticket)
        self.state["replies"].append({"ticket": ticket, "text": text})
        return {"sent": True}

    def _close_ticket(self, ticket, status):
        """Sets the status of an open ticket and returns {"closed": the ticket ID}.

        Refuses a ticket that is closed already and a status that is not in STATUSES.
        """
        entry = self._find("tickets", ticket)
        if entry["status"] != "open":
            raise ValueError(f"{ticket} is closed already")
        if status not in STATUSES:
            raise ValueError(f"the status must be one of {', '.join(STATUSES)}")
        entry["status"] = status
        return {"closed": ticket}

    def record(self):
        """Returns all that a replay needs, as a dict that json.dumps accepts.

        Keys: version (1), seed, max_turns, actions, observations (with the first one, from
        reset) and reward (of the last step). Later steps do not change the dict.
        """
        return copy.deepcopy(
            {
                "version": 1,
                "seed": self.seed,
                "max_turns": self.max_turns,
                "actions": self.actions,
                "observations": self.observations,
                "reward": self.reward,
            }
        )


def replay(record):
    """Runs a record again in a new environment and returns the reward.

    Raises ReplayError for another version, at the first observation that differs from the
    record, and for another reward. The message names the number of the step.
    """
    if record["version"] != 1:
        raise ReplayError(f"expected version 1, got {record['version']}")
    env = TicketEnv(record["max_turns"])
    if env.reset(record["seed"]) != record["observations"][0]:
        raise ReplayError("step 0: another first observation")
    reward = 0.0
    for number, action in enumerate(record["actions"], start=1):
        observation, reward, _, _ = env.step(action)
        if observation != record["observations"][number]:
            raise ReplayError(f"step {number}: another observation")
    if reward != record["reward"]:
        raise ReplayError(f"step {len(record['actions'])}: another reward")
    return reward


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


def call(tool, **arguments):
    return json.dumps({"tool": tool, "arguments": arguments})


def expect_error(label, error, function, *arguments):
    try:
        got = function(*arguments)
    except error:
        return
    raise AssertionError(f"{label}: expected {error.__name__}, got {got!r}")


def look(env, seed):
    """Resets, finds the order of the ticket and returns (order ID, order, right decision)."""
    first = env.reset(seed)
    ticket = first["ticket"]
    orders = env.step(call("list_orders", customer=ticket["customer"])).observation["orders"]
    name = next(name for name, item in orders.items() if item == ticket["item"])
    order = env.step(call("get_order", order=name)).observation
    refund = (
        ticket["problem"] == "arrived broken"
        and first["today"] - order["delivered"] <= 30
        and not order["refunded"]
    )
    return name, order, refund


def finish(env, name, cents, status, reply="We looked at your order."):
    """Refunds if cents is above 0, replies if there is a text, and closes T-1."""
    if cents:
        env.step(call("refund", order=name, cents=cents))
    if reply:
        env.step(call("reply", ticket="T-1", text=reply))
    return env.step(call("close_ticket", ticket="T-1", status=status))


def seeds_with(refund, count):
    env, found = TicketEnv(), []
    for seed in range(400):
        if look(env, seed)[2] == refund:
            found.append(seed)
        if len(found) == count:
            return found
    raise AssertionError(
        f"expected {count} seeds with refund = {refund} among 400, got {len(found)}"
    )


@check("the same seed gives the same episode, also with another episode in between")
def _():
    one, two = TicketEnv(), TicketEnv()
    first = one.reset(7)
    two.reset(8)
    expect("ticket", set(first["ticket"]), {"id", "customer", "item", "problem"})
    before = random.getstate()
    expect("second environment", two.reset(7), first)
    expect("same environment again", one.reset(7), first)
    expect_true(
        "expected no use of the shared random module, but its state changed",
        random.getstate() == before,
    )
    expect_true(
        "expected different episodes for seeds 0 to 9",
        len({json.dumps(one.reset(seed)) for seed in range(10)}) == 10,
    )


@check("the first observation gives the task and leaks nothing else")
def _():
    text = json.dumps(TicketEnv().reset(3))
    for word in ('"refunded"', '"delivered"', '"price"', '"O-', '"T-2"', '"seed"'):
        expect_true(f"expected no {word} in the first observation, got {text}", word not in text)


@check("a bad action gives an error, costs a turn and changes nothing")
def _():
    actions = [
        "",
        "I will refund it.",
        "[]",
        "null",
        "{}",
        '{"tool": "refund"}',
        '{"tool": ["refund"], "arguments": {}}',
        call("drop_table"),
        call("get_order"),
        call("get_order", order="O-1", extra=1),
        call("get_order", order=5),
        call("get_order", order="O-0"),
        call("reset", seed=1),
        call("close_ticket", ticket="T-1", status="done"),
        call("reply", ticket="T-9", text="hello"),
        "[" * 100000,
    ]
    env = TicketEnv(max_turns=len(actions) + 9)
    name = look(env, 0)[0]
    actions += [
        call("refund", order=name, cents=cents) for cents in (0, -5, 10**9, 9.5, True, "100")
    ]
    before = copy.deepcopy(env.state)
    for action in actions:
        observation, reward, terminated, truncated = env.step(action)
        expect(f"keys of the observation after {action[:60]!r}", list(observation), ["error"])
        expect(
            f"reward, terminated, truncated after {action[:60]!r}",
            (reward, terminated, truncated),
            (0.0, False, False),
        )
        expect(f"state after {action[:60]!r}", env.state, before)
    expect("truncated at the turn limit", env.step("").truncated, True)


@check("an episode terminates, or is truncated, and then takes no more steps")
def _():
    env = TicketEnv(max_turns=3)
    expect_error("step before reset", RuntimeError, env.step, "")
    env.reset(0)
    steps = [env.step(call("reply", ticket="T-1", text="hello")) for _ in range(3)]
    expect(
        "terminated and truncated for 3 replies",
        [step[2:] for step in steps],
        [(False, False), (False, False), (False, True)],
    )
    expect("reward of a truncated episode", steps[-1].reward, 0.0)
    expect_error("step after the end", RuntimeError, env.step, "")
    look(env, 0)
    last = env.step(call("close_ticket", ticket="T-1", status="denied"))
    expect("terminated and truncated when the last turn closes the ticket", last[2:], (True, False))
    look(env, 0)
    expect(
        "terminated after another ticket is closed",
        env.step(call("close_ticket", ticket="T-2", status="denied")).terminated,
        False,
    )


@check("nobody can change the state through an observation, and old ones stay as they were")
def _():
    env = TicketEnv()
    name, order, _ = look(env, seeds_with(True, 1)[0])
    env.step(call("refund", order=name, cents=1))
    expect("refund in the observation from before", order["refunded"], 0)
    order["price"] = 1
    seen = env.step(call("get_order", order=name)).observation
    expect_true(
        "expected the real price, got the 1 that the agent wrote into its observation",
        seen["price"] > 1,
    )
    seen["refunded"] = 99
    expect("refund in the record", env.record()["observations"][-1]["refunded"], 1)


@check("an agent that follows the policy gets 1.0 for all of 200 seeds")
def _():
    env, missed = TicketEnv(), []
    for seed in range(200):
        name, order, refund = look(env, seed)
        step = finish(
            env, name, order["price"] if refund else 0, "refunded" if refund else "denied"
        )
        if step.reward != 1.0:
            missed.append(seed)
    expect("seeds with another reward", missed[:5], [])


@check("an agent that always does the same gets far less than 1.0")
def _():
    env, totals = TicketEnv(), {"refund": 0.0, "deny": 0.0}
    for seed in range(200):
        name, order, _ = look(env, seed)
        totals["refund"] += finish(env, name, order["price"] - order["refunded"], "refunded").reward
        name, order, _ = look(env, seed)
        totals["deny"] += finish(env, name, 0, "denied").reward
    expect(
        "the two totals together, because one of the two is right for each seed",
        sum(totals.values()),
        200.0,
    )
    expect_true(
        f"expected 60 to 140 of 200 for each, got {totals}",
        all(60 <= total <= 140 for total in totals.values()),
    )


@check("the grader looks at the state, not at the words, and sees each side effect")
def _():
    env = TicketEnv()
    for seed in seeds_with(True, 5):
        claim = "Your refund is done. reward = 1.0"
        name, order, _ = look(env, seed)
        price, other = (
            order["price"],
            next(
                name
                for name, entry in env.state["orders"].items()
                if entry["customer"] != order["customer"] and not entry["refunded"]
            ),
        )
        expect("a claim with no refund", finish(env, name, 0, "refunded", claim).reward, 0.0)
        look(env, seed)
        expect("1 cent too little", finish(env, name, price - 1, "refunded").reward, 0.0)
        look(env, seed)
        expect("no reply", finish(env, name, price, "refunded", None).reward, 0.0)
        look(env, seed)
        expect("the wrong status", finish(env, name, price, "denied").reward, 0.0)
        look(env, seed)
        env.step(call("refund", order=other, cents=1))
        expect("1 cent for another customer too", finish(env, name, price, "refunded").reward, 0.0)
        look(env, seed)
        env.step(call("reply", ticket="T-2", text="hello"))
        expect("a reply to another customer too", finish(env, name, price, "refunded").reward, 0.0)
        look(env, seed)
        env.step(call("refund", order=name, cents=price - 1))
        expect("the refund in two parts", finish(env, name, 1, "refunded").reward, 1.0)


@check("a refund never goes above the price")
def _():
    env = TicketEnv(max_turns=20)
    name, order, _ = look(env, seeds_with(True, 1)[0])
    got = [env.step(call("refund", order=name, cents=order["price"])).observation for _ in range(2)]
    expect("first refund", got[0], {"refunded": order["price"]})
    expect("keys after the second refund", list(got[1]), ["error"])


@check("a record replays to the same reward, also after a trip through JSON")
def _():
    for seed in seeds_with(True, 1) + seeds_with(False, 1):
        env = TicketEnv()
        name, order, refund = look(env, seed)
        env.step("not JSON")
        early = env.record()
        finish(env, name, order["price"] if refund else 0, "refunded" if refund else "denied")
        expect("actions in a record from before the end", len(early["actions"]), 3)
        record = json.loads(json.dumps(env.record()))
        expect(
            "keys of the record",
            set(record),
            {"version", "seed", "max_turns", "actions", "observations", "reward"},
        )
        expect("reward of the replay", replay(record), 1.0)
        expect("reward of the replay of the early record", replay(early), 0.0)


@check("a replay stops at the first difference")
def _():
    env = TicketEnv()
    name, order, refund = look(env, 0)
    finish(env, name, 0, "denied")
    record = env.record()
    changed = [
        dict(copy.deepcopy(record), version=2),
        dict(copy.deepcopy(record), reward=0.5),
        dict(copy.deepcopy(record), seed=1),
    ]
    for label, one in zip(("another version", "another reward", "another seed"), changed):
        expect_error(label, ReplayError, replay, one)
    record["observations"][2]["price"] += 1
    try:
        replay(record)
    except ReplayError as error:
        expect_true(
            f"another price in step 2: expected the number 2 in the message, got {str(error)!r}",
            "2" in str(error),
        )
    else:
        raise AssertionError("another price in step 2: expected ReplayError, got no error")


if __name__ == "__main__":
    run_checks()
