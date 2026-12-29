---
title: "How to export and import a board file"
metaTitle: "How to export and import a board file"
description: "Save a Cogore sandbox board as a JSON file, keep it as a backup, send it to a teammate, and import it on another device or browser with no account."
order: 9
published: 2026-10-30
updated: 2026-10-30
related: [sync-progress-across-devices, load-test-a-system-design, share-a-system-design]
cta:
  text: "Open the sandbox, build a board, and export it as your first backup."
  label: "Open the sandbox"
  href: /sandbox
---

Your browser stores each sandbox board locally. Export one board to save its parts, traces, notes, title and test settings in a file.

You can use the file as a backup, open it in another browser or send it to someone to test. The [sandbox](/sandbox) lets you export and import files without an account.

## 1. Know where your boards are

Open [My boards](/boards). The list shows each board that you built, newest first, with the time of the last edit. A board marked "On this device" exists only in this browser.

Settings says, "To delete all of it, clear this site's data in your browser settings." This also deletes your local boards. Export a backup in case your browser clears the data automatically.

## 2. Export the board

Open the board in the sandbox. Then:

1. Select **Board file**. It is next to **My boards** on the board.
2. Check the name in **Board title**. The file keeps it.
3. Select **Export board file**.

The browser downloads `board.cogore.json` and the board shows "Board exported." With a keyboard, <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd> (<kbd>Cmd</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd> on a Mac) does the same.

Each export has the same file name. Rename the file after the download, for example `checkout-v2.cogore.json`, so you do not lose track of versions.

## 3. Know what the file holds

The file is plain JSON. You can read it, keep it in Git, and compare two versions:

```json
{
  "schema": 1,
  "catalogVersion": "…",
  "snapshot": {
    "meta": {
      "schema": 1,
      "catalogVersion": "…",
      "title": "Checkout v2",
      "sandbox": { "version": 1, "seed": "1", "time": { "ticks": 600, "tickSeconds": 0.1 } }
    },
    "nodes": {
      "…": { "kind": "part", "type": "db.postgres", "label": "Postgres", "x": 640, "y": 160, "props": {} }
    },
    "links": {}
  }
}
```

The example is shortened. `meta` holds the title and the test settings (traffic, limits and targets). `nodes` holds the parts, zones and notes with their settings and places. `links` holds the traces. Do not edit the IDs by hand: an import checks that each trace points to a part that exists.

Results are not in the file. Run the test again after an import: the same board, settings and seed give the same result.

## 4. Start a clean board for the import

An import replaces the board that is open. Its parts, traces, title and test settings change to the ones in the file.

To keep the open board, go to [My boards](/boards) and select **New board** first. The new board opens in the sandbox.

## 5. Import the file

1. Select **Board file**.
2. Select **Import board file**.
3. Choose a `.json` or `.cogore.json` file.

The board shows "Board imported." and fits the view to the new board. If you imported into the wrong board, select the **Undo** button on the board or press <kbd>Ctrl</kbd>+<kbd>Z</kbd>. The import is one change, so one undo brings the old board back.

The limits for a board file:

| Limit | Value |
|---|---|
| File size | 5,000,000 bytes |
| Parts, zones and notes | 500 |
| Traces | 1,500 |

## 6. Move a board to another device

Without an account:

1. Export the board on the first device.
2. Send the file to the second device, for example by email or a shared folder.
3. On the second device, open **My boards**, select **New board**, and import the file.

With an account, you can skip the file. Open **Board file** and select **Save to account**. The board becomes an account board, and changes sync on each device where you sign in. [How to sync your progress across devices](/guides/sync-progress-across-devices) covers sign-in.

## 7. Send a board to someone

Send the exported file. The **Share** button appears only after you pass a level. See [How to share your system design result](/guides/share-a-system-design).

The other person opens the [sandbox](/sandbox), creates a new board, and imports your file. They can then select **Test settings** to see your traffic and targets, and **Run test** to check the result.

## Troubleshooting

| Message | Cause and fix |
|---|---|
| Board file is too large. | The file is over 5,000,000 bytes. Split the design into two boards. |
| Invalid board file. | The file is JSON, but it is not a Cogore board file. Export it again from the sandbox. |
| Invalid board data. | The file was changed by hand and its parts do not match. Use the original export. |
| Board size limit exceeded. | The file has more than 500 parts or 1,500 traces. |
| A message about JSON or an unexpected token | The file is not valid JSON. Check that it was not cut short or opened and saved by a word processor. |
| **Import board file** is off | The board is read-only, for example an account board that you can only view. Import into your own board. |
| The board could not be saved. Check device storage. | The browser has no space for the board. Free some space, or export the board as a file. |
