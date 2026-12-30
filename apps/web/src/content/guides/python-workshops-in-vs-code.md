---
title: "How to solve the Python workshops in VS Code"
metaTitle: "Python workshops for AI engineers in VS Code"
description: "Write a KV cache, attention or a batch scheduler in VS Code or Cursor. The tasks open beside your code, and each check shows in the Test Explorer."
order: 20
published: 2026-12-30
updated: 2026-12-30
service: VS Code
related: [python-workshops-in-google-colab, anki-decks]
cta:
  text: "See all 16 workshops and choose the first one."
  label: "Open the workshops"
  href: /workshops
---

A workshop asks you to write one part of a language model system in Python, such as an incremental KV cache or a paired bootstrap. The Cogore extension downloads the file, shows the tasks beside it and runs the checks. It works in VS Code, Cursor and other editors that install VS Code extensions.

You need Python 3. Seven workshops also use NumPy. You need no account.

## 1. Install the extension

1. Download `cogore.vsix` from the [latest release](https://github.com/loruorg/cogore-vscode/releases/latest).
2. In VS Code, open the command palette with **Ctrl+Shift+P**, or **Cmd+Shift+P** on a Mac.
3. Run **Extensions: Install from VSIX...** and choose the file.

A Cogore icon appears in the activity bar.

## 2. Open a workshop

Select the Cogore icon and choose a workshop. The first time, the extension asks where to keep your files. It then opens two tabs: your Python file, and a page with the brief, the tasks and closed hints.

The extension downloads each file once. It never writes over your code.

## 3. Run the checks

Open the **Testing** view, or select the run button beside a check in the editor. A check can end in three ways:

- Passed.
- Failed, with the expected value, your value and the line.
- Skipped, because a function still raises `NotImplementedError`.

The extension uses the interpreter that you selected in the Python extension. Without the Python extension, it runs `python3`, or `py -3` on Windows. If NumPy is missing, it offers to install it.

## 4. Compare with the solution

When all checks pass, select **Compare with the Solution**. The editor shows your file and ours side by side. The notes on the tasks page explain why the solution works and what it costs.

The command **Cogore: Question of the Day** opens one question about language models or system design, with the reason and a link to the lesson.

## What the extension sends

It downloads public files from cogore.com. It sends no code, no results and no telemetry. The source is in [loruorg/cogore-vscode](https://github.com/loruorg/cogore-vscode) under the MIT license.
