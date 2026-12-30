---
title: "How to run the Python workshops in Google Colab"
metaTitle: "AI engineering notebooks for Google Colab"
description: "Open 16 Jupyter notebooks on attention, KV caches, sampling and batching in Google Colab, Kaggle or your own Jupyter. Each has tasks, hints and checks."
order: 21
published: 2026-12-30
updated: 2026-12-30
service: Google Colab and Jupyter
related: [python-workshops-in-vs-code, anki-decks]
cta:
  text: "Choose a workshop and select Open in Colab."
  label: "Open the workshops"
  href: /workshops
---

Every Cogore workshop is also a Jupyter notebook. In Google Colab you write the code in your browser and install nothing. You need a Google account for Colab. You need no Cogore account.

## 1. Open a notebook

On a [workshop page](/workshops), select **Open in Colab**. You can also start from [the list of notebooks on GitHub](https://github.com/loruorg/cogore/tree/main/notebooks), which has links for Colab and Kaggle.

To keep your work in Colab, select **File**, then **Save a copy in Drive**.

## 2. Write the code

The first code cell has the functions that you write. Each one raises `NotImplementedError` until you replace that line. The tasks are above the cell, and closed hints are below the checks.

## 3. Run the checks

1. Run the cell with your code.
2. Run the cell **The checks** once.
3. Run the last code cell. It prints one line for each check.

After each change, run your code cell and the last cell again.

```text
ok    get returns what put stored, and the default for a missing key
FAIL  a full cache drops the least recently used item: expected [1, None, 3], got [None, 2, 3]
todo  len counts only the items that are not expired: Task 2: write __len__
```

## 4. Use your own Jupyter

Download the notebook and open it in JupyterLab, VS Code or PyCharm. Seven workshops need NumPy.

```bash
curl -LO https://github.com/loruorg/cogore/raw/main/notebooks/incremental-kv-cache.ipynb
python3 -m pip install jupyterlab numpy
python3 -m jupyterlab incremental-kv-cache.ipynb
```

The solution and the notes are on the page of the workshop, below the hints.
