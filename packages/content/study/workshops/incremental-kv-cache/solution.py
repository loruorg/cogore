"""An incremental KV cache that matches the full forward pass.

Write the parts that raise NotImplementedError. Then run: python3 incremental-kv-cache.py
Needs numpy.
"""

import math
import sys
import traceback

import numpy as np


# ---------------------------------------------------------------------------
# The model. It is complete. Read it, but do not change it.
# ---------------------------------------------------------------------------
class Model:
    """A small decoder with random weights: attention layers with rotary positions."""

    def __init__(self, layers=3, heads=4, width=32, vocabulary=50, seed=0):
        rng = np.random.default_rng(seed)
        self.layers, self.heads, self.width = layers, heads, width
        self.table = rng.normal(0, 1, (vocabulary, width))
        self.readout = rng.normal(0, 1, (width, vocabulary))
        self.wq, self.wk, self.wv, self.wo = rng.normal(0, width**-0.5, (4, layers, width, width))
        self.tokens_read = 0

    def embed(self, tokens):
        """(batch, length) token IDs to (batch, length, width). Counts the work."""
        self.tokens_read += tokens.shape[1]
        return self.table[tokens]


def split_heads(x, heads):
    """(batch, length, width) to (batch, heads, length, size)."""
    batch, length, width = x.shape
    return x.reshape(batch, length, heads, width // heads).transpose(0, 2, 1, 3)


def merge_heads(x):
    """(batch, heads, length, size) to (batch, length, width)."""
    batch, heads, length, size = x.shape
    return x.transpose(0, 2, 1, 3).reshape(batch, length, heads * size)


def softmax(scores):
    powers = np.exp(scores - scores.max(axis=-1, keepdims=True))
    return powers / powers.sum(axis=-1, keepdims=True)


def rotate(x, positions):
    """Turns each pair of channels by an angle that grows with the position of the token.

    x is (batch, heads, length, size) and positions holds `length` whole numbers.
    """
    half = x.shape[-1] // 2
    angles = positions[:, None] / 100.0 ** (np.arange(half) / half)
    first, second = x[..., :half], x[..., half:]
    turned = (
        first * np.cos(angles) - second * np.sin(angles),
        first * np.sin(angles) + second * np.cos(angles),
    )
    return np.concatenate(turned, axis=-1)


def full_pass(model, tokens):
    """Returns the logits of all positions, (batch, length, vocabulary), with no cache."""
    length = tokens.shape[1]
    positions = np.arange(length)
    mask = np.tril(np.ones((length, length), dtype=bool))
    x = model.embed(tokens)
    for layer in range(model.layers):
        q = rotate(split_heads(x @ model.wq[layer], model.heads), positions)
        k = rotate(split_heads(x @ model.wk[layer], model.heads), positions)
        v = split_heads(x @ model.wv[layer], model.heads)
        scores = q @ k.swapaxes(-1, -2) / math.sqrt(q.shape[-1])
        x = x + merge_heads(softmax(np.where(mask, scores, -np.inf)) @ v) @ model.wo[layer]
    return x @ model.readout


# ---------------------------------------------------------------------------
# Your part.
# ---------------------------------------------------------------------------
class KVCache:
    """Room for the keys and values of `capacity` positions in each layer.

    length is the number of positions that all layers have stored. Keep the numbers in
    float64, as the model does.
    """

    def __init__(self, model, batch, capacity):
        self.length = 0
        self.capacity = capacity
        shape = (model.layers, batch, model.heads, capacity, model.width // model.heads)
        self.keys = np.zeros(shape)
        self.values = np.zeros(shape)

    def write(self, layer, keys, values):
        """Stores the keys and values of new positions for one layer.

        keys and values have the shape (batch, heads, new, size). They go behind the first
        `length` positions. Returns the keys and values of all length + new positions.
        Raises ValueError when they do not fit. Does not change length, because the other
        layers still have to write the same positions.
        """
        end = self.length + keys.shape[2]
        if end > self.capacity:
            raise ValueError(f"{end} positions do not fit in a cache for {self.capacity}")
        self.keys[layer, :, :, self.length : end] = keys
        self.values[layer, :, :, self.length : end] = values
        return self.keys[layer, :, :, :end], self.values[layer, :, :, :end]

    def rollback(self, length):
        """Forgets all positions from `length` on. Raises ValueError if there are fewer."""
        if not 0 <= length <= self.length:
            raise ValueError(f"cannot go back to {length} from {self.length} positions")
        self.length = length  # The old numbers stay in the arrays until new ones replace them.


def cached_pass(model, tokens, cache):
    """Returns the logits of the new tokens only, (batch, new, vocabulary).

    tokens is (batch, new), with new >= 1. They follow the cache.length tokens that the
    cache has seen. The result must equal the last `new` rows of full_pass over all tokens.
    """
    new = tokens.shape[1]
    past = cache.length
    positions = np.arange(past, past + new)
    # Row i is position past + i. It may look at the past and at new tokens up to itself.
    mask = np.tril(np.ones((new, past + new), dtype=bool), k=past)
    x = model.embed(tokens)
    for layer in range(model.layers):
        q = rotate(split_heads(x @ model.wq[layer], model.heads), positions)
        k = rotate(split_heads(x @ model.wk[layer], model.heads), positions)
        v = split_heads(x @ model.wv[layer], model.heads)
        k, v = cache.write(layer, k, v)
        scores = q @ k.swapaxes(-1, -2) / math.sqrt(q.shape[-1])
        x = x + merge_heads(softmax(np.where(mask, scores, -np.inf)) @ v) @ model.wo[layer]
    cache.length = past + new
    return x @ model.readout


def generate(model, prompt, steps):
    """Returns the next `steps` tokens, (batch, steps), each with the largest logit.

    prompt is (batch, length). Read the prompt in one pass and each new token once. Do not
    read a token whose logits you do not need.
    """
    batch, length = prompt.shape
    cache = KVCache(model, batch, length + steps)
    made = np.zeros((batch, steps), dtype=int)
    tokens = prompt
    for step in range(steps):
        made[:, step] = cached_pass(model, tokens, cache)[:, -1].argmax(axis=-1)
        tokens = made[:, step : step + 1]
    return made


def cache_bytes(layers, heads, size, positions, batch, bytes_per_number):
    """Returns the bytes that the keys and values need."""
    return 2 * layers * heads * size * positions * batch * bytes_per_number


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


def some_tokens(length, batch=2, seed=0):
    return np.random.default_rng(seed).integers(0, 50, (batch, length))


def read_in_parts(model, tokens, parts, capacity=None):
    """Reads the tokens in parts of the given sizes and joins the logits."""
    cache = KVCache(model, len(tokens), capacity or tokens.shape[1])
    ends = np.cumsum(parts)
    rows = [
        cached_pass(model, tokens[:, end - part : end], cache) for part, end in zip(parts, ends)
    ]
    return np.concatenate(rows, axis=1), cache


@check("write keeps the layers apart, returns all positions and leaves length alone")
def _():
    model = Model(layers=2, heads=1, width=4)
    cache = KVCache(model, 1, 5)
    part = np.arange(8.0).reshape(1, 1, 2, 4)
    for layer in range(2):
        cache.write(layer, part + layer, part - layer)
    expect("length after two layers wrote", cache.length, 0)
    cache.length = 2
    keys, values = cache.write(1, part[:, :, :1] + 50, part[:, :, :1] + 60)
    expect_close("keys of layer 1", keys, np.concatenate([part + 1, part[:, :, :1] + 50], axis=2))
    expect_close(
        "values of layer 1", values, np.concatenate([part - 1, part[:, :, :1] + 60], axis=2)
    )


@check("one pass over the whole prompt equals the full pass")
def _():
    model, tokens = Model(), some_tokens(9)
    logits, cache = read_in_parts(model, tokens, [9])
    expect_close("logits", logits, full_pass(model, tokens), 1e-8)
    expect("length of the cache", cache.length, 9)


@check("one token at a time equals the full pass")
def _():
    model, tokens = Model(), some_tokens(9)
    logits, _ = read_in_parts(model, tokens, [1] * 9)
    expect_close("logits", logits, full_pass(model, tokens), 1e-8)


@check("parts of any size equal the full pass, also when the cache has spare room")
def _():
    model, tokens = Model(seed=3), some_tokens(12, batch=3)
    want = full_pass(model, tokens)
    for parts in ([5, 1, 1, 5], [1, 11], [4, 4, 4]):
        logits, _ = read_in_parts(model, tokens, parts, capacity=20)
        expect_close(f"logits with parts {parts}", logits, want, 1e-8)


@check("a pass that does not fit raises ValueError and leaves the cache usable")
def _():
    model, tokens = Model(), some_tokens(8)
    cache = KVCache(model, 2, 8)
    cached_pass(model, tokens[:, :6], cache)
    try:
        cached_pass(model, tokens[:, :3], cache)
    except ValueError:
        pass
    else:
        raise AssertionError("9 tokens in a cache for 8: expected ValueError, got no error")
    expect("length after the error", cache.length, 6)
    expect_close(
        "the next pass",
        cached_pass(model, tokens[:, 6:], cache),
        full_pass(model, tokens)[:, 6:],
        1e-8,
    )


@check("generate gives the same tokens as the full pass")
def _():
    model, tokens = Model(seed=5), some_tokens(7)
    for _ in range(12):
        best = full_pass(model, tokens)[:, -1].argmax(axis=-1)
        tokens = np.concatenate([tokens, best[:, None]], axis=1)
    expect(
        "tokens", np.asarray(generate(model, tokens[:, :7], 12)).tolist(), tokens[:, 7:].tolist()
    )


@check("generate reads each token once")
def _():
    model = Model()
    generate(model, some_tokens(7), 12)
    # The last new token needs no pass, because nothing comes after it.
    expect("tokens read for a prompt of 7 and 12 steps", model.tokens_read, 18)


@check("after a rollback the cache forgets the later tokens")
def _():
    model, tokens, other = Model(), some_tokens(10), some_tokens(10, seed=1)
    logits, cache = read_in_parts(model, tokens, [10], capacity=12)
    cache.rollback(6)
    expect("length", cache.length, 6)
    mixed = np.concatenate([tokens[:, :6], other[:, :3]], axis=1)
    expect_close(
        "logits of 3 other tokens",
        cached_pass(model, other[:, :3], cache),
        full_pass(model, mixed)[:, 6:],
        1e-8,
    )
    for length in (-1, 10):
        try:
            cache.rollback(length)
        except ValueError:
            continue
        raise AssertionError(
            f"rollback to {length} from 9 positions: expected ValueError, got no error"
        )


@check("cache_bytes gives 1 GiB for 8,192 positions of a model with 32 layers")
def _():
    # 8 key-value heads of 128 numbers, 2 bytes each.
    expect("bytes", cache_bytes(32, 8, 128, 8192, 1, 2), 1073741824)


if __name__ == "__main__":
    run_checks()
