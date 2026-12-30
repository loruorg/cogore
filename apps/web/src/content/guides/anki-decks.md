---
title: "How to study AI and systems engineering in Anki"
metaTitle: "Anki decks for AI and systems engineering"
description: "Add free Anki decks on transformers, distributed training, inference and system design. The add-on updates the cards and keeps your review schedule."
order: 22
published: 2026-12-30
updated: 2026-12-30
service: Anki
related: [python-workshops-in-google-colab, python-workshops-in-vs-code]
cta:
  text: "Choose the course that you study and download its deck."
  label: "See all decks"
  href: /decks
---

Every Cogore course has an Anki deck with the review cards of its lessons. Formulas show as math, and each answer links to the lesson. The decks are free, and you need no account.

## 1. Download a deck

Open [the list of decks](/decks), select a course and open the file. Anki adds it below **Cogore**, with one subdeck for each lesson. This works on a computer, in AnkiMobile and in AnkiDroid.

## 2. Or install the add-on

The add-on for Anki on a computer adds many decks at once and tells you when a deck has new cards. It needs Anki 24.6 or later.

1. Download `cogore.ankiaddon` from the [latest release](https://github.com/loruorg/cogore-anki/releases/latest).
2. In Anki, open **Tools**, then **Add-ons**, then **Install from file...** and choose the file.
3. Restart Anki.
4. Open **Tools**, then **Cogore Decks...**, tick your courses and select **Add Decks**.

Your phone gets the same decks when you sync with AnkiWeb.

## 3. Keep the cards current

The list in the add-on shows **Update** beside a deck with changed cards. Select **Add Decks** to update it. Without the add-on, download the deck again and import it.

Anki matches the cards by their ID. An update changes the text of a card and keeps its due date and its history. **Edit**, then **Undo** takes back the last update.

## Send your own cards

The [review page](/review) sends your own cards and the ones you missed to Anki, and it reads cards from an Anki file. See [how to import and export cards](/guides/cards).

## What the add-on sends

It downloads the list of decks and the files that you choose from cogore.com. When you have a Cogore deck, it reads the list again each time Anki starts. It sends nothing about you or your reviews. The source is in [loruorg/cogore-anki](https://github.com/loruorg/cogore-anki) under the MIT license.
