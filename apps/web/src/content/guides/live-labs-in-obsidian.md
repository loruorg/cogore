---
title: "How to put live AI labs in Obsidian notes"
metaTitle: "Live machine learning labs in Obsidian"
description: "Add a running simulation of a KV cache, attention or a ring all-reduce to an Obsidian note, and insert the review cards of a lesson as flashcards."
order: 24
published: 2026-12-30
updated: 2026-12-30
service: Obsidian
related: [anki-decks, embed-a-lab]
cta:
  text: "Look through the 62 labs and choose one for your note."
  label: "Open the labs"
  href: /labs
---

The Cogore plugin puts a live lab in your note. You can move its controls while you read what you wrote about it. The plugin also adds the review cards of a lesson. It works in Obsidian 1.13 or later, and you need no Cogore account.

## 1. Install the plugin

1. Make the folder `.obsidian/plugins/cogore` in your vault.
2. Download `main.js`, `manifest.json` and `styles.css` from the [latest release](https://github.com/loruorg/cogore-obsidian/releases/latest) into that folder.
3. In Obsidian, open **Settings**, then **Community plugins**, and turn on **Cogore**.

## 2. Insert a lab

Open the command palette and run **Cogore: Insert a live lab**. Search by title or by what the lab shows. The plugin adds a code block with the ID of the lab:

````markdown
```cogore
kv-pages
```
````

To keep your own settings, open the [lab](/labs) on Cogore, set its controls, copy the link from the share button and write it in the block in place of the ID.

## 3. Insert the cards of a lesson

Run **Cogore: Insert the cards of a lesson** and choose one of the 325 lessons. Each card is a question, a line with `?`, and the answer. This is the format of the Spaced Repetition plugin, and the cards have the tag `#flashcards/cogore`. Formulas stay LaTeX.

If you study with Anki, use [the Anki decks](/guides/anki-decks).

## What the plugin sends

It reads public lists from cogore.com and shows each lab in a frame from cogore.com. A lab needs a connection. The plugin sends nothing from your vault and has no telemetry. The source is in [loruorg/cogore-obsidian](https://github.com/loruorg/cogore-obsidian) under the MIT license.
