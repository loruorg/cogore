"""A streaming JSON parser for partial model output.

Write the methods that raise NotImplementedError. Then run: python3 streaming-json.py
Uses only the standard library.
"""

import json
import random
import re
import sys
import time
import traceback


class Nothing:
    """The value of a document of which nothing is known yet. JSON null is None."""

    def __repr__(self):
        return "NOTHING"


NOTHING = Nothing()
NUMBER = re.compile(r"-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][-+]?[0-9]+)?")
ESCAPES = {'"': '"', "\\": "\\", "/": "/", "b": "\b", "f": "\f", "n": "\n", "r": "\r", "t": "\t"}


class StreamingJson:
    """Reads one JSON document in parts of any size.

    feed(part)   reads more text. Raises ValueError at the first character that no JSON
                 document can have at that place. A wrong number such as 01 may wait until
                 the character after it.
    value()      returns what is known so far, or NOTHING. It may return the same list or
                 dict each time, and that object grows with later parts.
    finish()     says that the text is complete and returns the document. Raises ValueError
                 if the document is not complete.

    What value() shows:
    - A string shows its complete characters. An escape such as \\n or \\u00e9 shows when its
      last character is there, and a pair of \\u escapes for one character shows as one.
    - A number shows when the character after it, or finish, proves that it is complete.
    - true, false and null show with their last letter.
    - A list or an object shows from its first bracket. A key shows with its value.
    """

    def __init__(self):
        self._top = {}  # The document is _top["value"].
        self._open = None  # The string that is not closed yet: (container, key, characters).
        self._position = 0
        # The reader is a generator that stops at each `yield` until the next character
        # comes. So its local variables and its place in the code are the state.
        self._reader = self._read_document()
        next(self._reader)

    def feed(self, part):
        for char in part:
            self._reader.send(char)
            self._position += 1

    def value(self):
        if self._open:
            container, key, characters = self._open
            put(container, key, "".join(characters))
        return self._top.get("value", NOTHING)

    def finish(self):
        try:
            self._reader.send("")  # An empty string is the end of the text.
        except StopIteration:
            return self._top["value"]

    # Add your own helper methods here.
    # Each _read method gets the first character of its part or reads it with `yield`, and
    # returns the first character after its part.
    def _error(self, wanted):
        return ValueError(f"expected {wanted} at character {self._position}")

    def _read_document(self):
        char = yield from self._read_value((yield), self._top, "value")
        char = yield from self._skip_space(char)
        if char:
            raise self._error("the end of the text")

    def _skip_space(self, char):
        while char and char in " \t\n\r":
            char = yield
        return char

    def _read_value(self, char, container, key):
        """Reads one value into container[key]."""
        char = yield from self._skip_space(char)
        if char == '"':
            return (yield from self._read_string(container, key))
        if char == "{":
            return (yield from self._read_object(container, key))
        if char == "[":
            return (yield from self._read_list(container, key))
        if char and char in "-0123456789":
            return (yield from self._read_number(char, container, key))
        for word, value in (("true", True), ("false", False), ("null", None)):
            if char == word[0]:
                for wanted in word[1:]:
                    if (yield) != wanted:
                        raise self._error(word)
                put(container, key, value)
                return (yield)
        raise self._error("a value")

    def _read_object(self, container, key):
        result = {}
        put(container, key, result)
        char = yield from self._skip_space((yield))
        if char == "}":
            return (yield)
        while True:
            if char != '"':
                raise self._error("a key")
            name = {}
            char = yield from self._read_string(name, "text")
            char = yield from self._skip_space(char)
            if char != ":":
                raise self._error("a colon")
            char = yield from self._read_value((yield), result, name["text"])
            char = yield from self._skip_space(char)
            if char == "}":
                return (yield)
            if char != ",":
                raise self._error("a comma or a bracket")
            char = yield from self._skip_space((yield))

    def _read_list(self, container, key):
        result = []
        put(container, key, result)
        char = yield from self._skip_space((yield))
        if char == "]":
            return (yield)
        while True:
            char = yield from self._read_value(char, result, len(result))
            char = yield from self._skip_space(char)
            if char == "]":
                return (yield)
            if char != ",":
                raise self._error("a comma or a bracket")
            char = yield

    def _read_string(self, container, key):
        characters = []
        self._open = (container, key, characters)
        while (char := (yield)) != '"':
            if char == "\\":
                char = yield from self._read_escape()
            elif char < " ":  # Also true for the empty string, the end of the text.
                raise self._error("a character of a string")
            characters.append(char)
        self._open = None
        put(container, key, "".join(characters))
        return (yield)

    def _read_escape(self):
        char = yield
        if char in ESCAPES:
            return ESCAPES[char]
        if char != "u":
            raise self._error("an escape")
        code = yield from self._read_hex()
        if 0xD800 <= code < 0xDC00:  # The first half of a pair.
            if (yield) != "\\" or (yield) != "u":
                raise self._error("the second half of a pair")
            low = yield from self._read_hex()
            if not 0xDC00 <= low < 0xE000:
                raise self._error("the second half of a pair")
            code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00)
        elif 0xDC00 <= code < 0xE000:
            raise self._error("the first half of a pair")
        return chr(code)

    def _read_hex(self):
        digits = ""
        while len(digits) < 4:
            char = yield
            if not char or char not in "0123456789abcdefABCDEF":
                raise self._error("a hex digit")
            digits += char
        return int(digits, 16)

    def _read_number(self, char, container, key):
        text = char
        while (char := (yield)) and char in "0123456789+-.eE":
            text += char
        if not NUMBER.fullmatch(text):
            raise self._error("a number")
        put(container, key, float(text) if set(text) & set(".eE") else int(text))
        return char


def put(container, key, value):
    """container[key] = value, also for the first index after the end of a list."""
    if isinstance(container, list) and key == len(container):
        container.append(value)
    else:
        container[key] = value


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


DOCUMENTS = [
    '{"tool": "search", "arguments": {"query": "gpu prices", "limit": 10}}',
    ' [1, -2.5, 3e2, 0, -0.0, 1E-2, true, false, null, "", [], {}] ',
    r'{"text": "line\n\"two\" \\ \/ \u00e9 \ud83d\ude00", "\u006bey": [[["deep"]]]}',
    '{"a": 1, "a": {"b": [ ] , "c" : { } } }',
    '"just text: {[,"',
    "-12.75",
    "null",
]


def read(parts):
    parser = StreamingJson()
    for part in parts:
        parser.feed(part)
    return parser.finish()


def after(text):
    parser = StreamingJson()
    parser.feed(text)
    return parser.value()


def grows_into(part, whole):
    """True if whole can come from part only by adding to its end."""
    if type(part) is not type(whole):
        return part is NOTHING
    if isinstance(part, str):
        return whole.startswith(part)
    if isinstance(part, (list, dict)):
        old = list(enumerate(part)) if isinstance(part, list) else list(part.items())
        new = list(enumerate(whole)) if isinstance(whole, list) else list(whole.items())
        return len(old) <= len(new) and all(
            a[0] == b[0] and (a[1] == b[1] or (place == len(old) - 1 and grows_into(a[1], b[1])))
            for place, (a, b) in enumerate(zip(old, new))
        )
    return part == whole


def random_value(rng, depth=0):
    kind = rng.randrange(7 if depth < 3 else 5)
    if kind == 0:
        return "".join(
            rng.choice('ab "\\\n\t\u00e9\u20ac\U0001f600/{[,:') for _ in range(rng.randrange(8))
        )
    if kind == 1:
        return rng.choice([0, -7, 123456, -(10**20)])
    if kind == 2:
        return rng.choice([0.5, -1.25e-7, 3e30, 1.0])
    if kind in (3, 4):
        return rng.choice([True, False, None])
    if kind == 5:
        return [random_value(rng, depth + 1) for _ in range(rng.randrange(4))]
    return {f"k{place}": random_value(rng, depth + 1) for place in range(rng.randrange(4))}


@check("whole documents give the same result as json.loads")
def _():
    for text in DOCUMENTS:
        expect(f"document {text}", read([text]), json.loads(text))


@check("the place of a cut changes nothing")
def _():
    for text in DOCUMENTS:
        expect(f"one character at a time: {text}", read(text), json.loads(text))
        for cut in range(len(text) + 1):
            expect(
                f"cut after {cut} characters: {text}",
                read([text[:cut], text[cut:]]),
                json.loads(text),
            )


@check("an unfinished string shows its complete characters")
def _():
    for text, want in [
        ('{"a": "', {"a": ""}),
        ('{"a": "he', {"a": "he"}),
        ('["he\\', ["he"]),
        ('["he\\u00e', ["he"]),
        ('["he\\u00e9', ["he\u00e9"]),
        ('["\\ud83d', [""]),
        ('["\\ud83d\\ude0', [""]),
        ('["\\ud83d\\ude00', ["\U0001f600"]),
    ]:
        expect(f"after {text}", after(text), want)


@check("an unfinished list or object shows what is known")
def _():
    for text, want in [
        ("", NOTHING),
        ("  ", NOTHING),
        ("[", []),
        ('{"a', {}),
        ('{"a"', {}),
        ('{"a":', {}),
        ('{"a": {', {"a": {}}),
        ('{"a": [{"b": "c', {"a": [{"b": "c"}]}),
        ('["x", ', ["x"]),
    ]:
        expect(f"after {text!r}", after(text), want)


@check("a number shows only when it is complete, and a word with its last letter")
def _():
    for text, want in [
        ("[12", []),
        ("[12,", [12]),
        ("[1, 2 ", [1, 2]),
        ('{"a": -', {}),
        ('{"a": 1.5e3', {}),
        ('{"a": 1.5e3}', {"a": 1500.0}),
        ("12", NOTHING),
        ("[tru", []),
        ("[true", [True]),
        ("[null", [None]),
    ]:
        expect(f"after {text}", after(text), want)


@check("200 random documents: nothing that value() showed is taken back")
def _():
    for seed in range(200):
        rng = random.Random(seed)
        whole = random_value(rng)
        text = json.dumps(whole, ensure_ascii=rng.random() < 0.5, indent=rng.choice([None, 2]))
        parser = StreamingJson()
        for place, char in enumerate(text):
            parser.feed(char)
            part = parser.value()
            expect_true(
                f"after {text[: place + 1]!r}, got {part!r}, which does not lead to {whole!r}",
                grows_into(part, whole),
            )
        expect(f"document {text}", parser.finish(), whole)


@check("text that is not JSON raises ValueError")
def _():
    for text in [
        "",
        "  ",
        "[",
        '{"a": 1',
        '"abc',
        "[1 2]",
        "[1,]",
        "[,1]",
        '{"a" 1}',
        '{"a": 1,}',
        "{a: 1}",
        "{1: 2}",
        "01",
        "-",
        "1.",
        ".5",
        "+1",
        "1e",
        "[1.2.3]",
        "tru",
        "[truth]",
        "nul1",
        "NaN",
        "'a'",
        '"\\x"',
        '"\\u12g4"',
        '"a\nb"',
        '"\\ud83d"',
        '"\\ud83dab"',
        '"\\ude00"',
        "{} {}",
        "[1]]",
        '{"a": 1]',
    ]:
        try:
            got = read([text])
        except ValueError:
            continue
        raise AssertionError(f"{text!r}: expected ValueError, got {got!r}")


@check("a wrong character raises at once, not at the end")
def _():
    for text in ['{"a": 1 "b"', "[1, 2}", '{"a": tex']:
        try:
            StreamingJson().feed(text)
        except ValueError:
            continue
        raise AssertionError(f"feed({text!r}): expected ValueError, got no error")


@check("100 lists inside each other work")
def _():
    text = "[" * 100 + "]" * 100
    expect("document", read(text), json.loads(text))


@check("the cost of a part does not grow with the document")
def _():
    row = '{"id": 12, "name": "abc"}, '
    parser, end = StreamingJson(), time.perf_counter() + 4
    parser.feed("[")
    for count in range(10000):
        parser.feed(row[:14])
        parser.value()
        parser.feed(row[14:])
        got = len(parser.value())
        in_time = time.perf_counter() < end
        expect_true(
            f"10,000 rows: expected less than 4 s, got only to row {count}: do not read old text again",
            in_time,
        )
    expect("rows", got, 10000)


if __name__ == "__main__":
    run_checks()
