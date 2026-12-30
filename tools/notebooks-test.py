# /// script
# requires-python = ">=3.11"
# dependencies = ["ipykernel", "nbclient", "nbformat", "numpy"]
# ///
"""Runs each notebook as it is, and again with the code of its solution."""

import re
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import nbformat
from nbclient import NotebookClient

ROOT = Path(__file__).resolve().parent.parent
DIVIDER = "# Checks. Read them, but do not change anything below this line."


def result(notebook):
    NotebookClient(notebook, timeout=180, kernel_name="python3").execute()
    cell = next(cell for cell in notebook.cells if cell.id == "run")
    text = "".join(output.get("text", "") for output in cell.outputs)
    found = re.search(r"(\d+) of (\d+) checks pass\.", text)
    if not found:
        raise SystemExit(f"No result: {cell.outputs}")
    return int(found[1]), int(found[2]), text


def check(path):
    passed, total, _ = result(nbformat.read(path, as_version=4))
    assert passed < total, f"{path.stem}: the empty notebook passes"
    solved = nbformat.read(path, as_version=4)
    solution = ROOT / "packages/content/study/workshops" / path.stem / "solution.py"
    code = next(cell for cell in solved.cells if cell.id == "code")
    code.source = solution.read_text().split(DIVIDER)[0]
    passed, total, text = result(solved)
    assert passed == total, f"{path.stem}: {text}"
    return f"{path.stem}: {total} checks"


if __name__ == "__main__":
    paths = sorted((ROOT / "notebooks").glob("*.ipynb"))
    if not paths:
        sys.exit("No notebooks. Run: node tools/notebooks.mjs")
    with ThreadPoolExecutor(4) as pool:
        for line in pool.map(check, paths):
            print(line)
