---
title: "How to build a board with the keyboard"
metaTitle: "How to build a Cogore board with the keyboard"
description: "Add parts, connect them, change settings and run tests in Cogore with only the keyboard. Includes the full shortcut list and how to change the keys."
order: 12
published: 2026-10-30
updated: 2026-10-30
related: [load-test-a-system-design, find-the-bottleneck, sync-progress-across-devices]
cta:
  text: "Open the first level and press the question mark key on the board to see every key."
  label: "Play the first level"
  href: /play/signal-01
---

You can play every Cogore level and build in the sandbox with only a keyboard. Once the board has focus, use arrow keys to select parts, letter keys to pick tools and the command palette to find commands by name.

In a level or the [sandbox](/sandbox), <kbd>Mod</kbd> means <kbd>Ctrl</kbd> on Windows and Linux, and <kbd>Cmd</kbd> on a Mac.

## 1. Put focus on the board

Press <kbd>Tab</kbd> until the board has focus. A screen reader then reads: "Use arrows to select parts. Press A to add, C to connect, I to inspect, and question mark for help. Tab leaves the board."

Press an arrow key to select the nearest part in that direction. <kbd>Shift</kbd> with an arrow adds the next part to the selection. <kbd>Mod</kbd>+<kbd>A</kbd> selects all, and <kbd>Esc</kbd> clears the selection.

## 2. Open the help and the palette

Two keys find everything else:

- <kbd>?</kbd> or <kbd>Mod</kbd>+<kbd>/</kbd> opens **Keyboard help**. Type in **Find a command**, or press a key to see what it does. Keys do not run while the help is open.
- <kbd>Mod</kbd>+<kbd>K</kbd> opens the command palette. Type part of a command or a part name, for example `undo` or `cache`, and press <kbd>Enter</kbd>.

<kbd>Mod</kbd>+<kbd>F</kbd> opens **Find a part** to jump to a part on the board by name.

## 3. Add a part

Press <kbd>A</kbd> or <kbd>/</kbd> to open **Add a part**. Type a name, such as `redis` or `queue`, and press <kbd>Enter</kbd>.

In a level, the number keys add the parts of the tray: <kbd>1</kbd> adds the first part, <kbd>2</kbd> the second, up to <kbd>9</kbd>. <kbd>0</kbd> also opens **Add a part**.

In the sandbox, a part that you add while another part is selected goes to its right and connects to it if it can.

## 4. Connect two parts

1. Select the first part with the arrow keys.
2. Press <kbd>C</kbd> for the connect tool.
3. Press an arrow key. The nearest part in that direction that can take a trace is picked, and the board says "Press Enter to connect to Postgres." (with the name of that part).
4. Press <kbd>Enter</kbd>.

If no part is in that direction, the board says "No part there. Press Enter to add one." Press <kbd>Enter</kbd> to add a part there. Press another arrow to walk on from the picked part. <kbd>Esc</kbd> cancels, and <kbd>V</kbd> goes back to the select tool.

## 5. Change settings and edit

| Key | Command |
|---|---|
| <kbd>I</kbd> | Part settings |
| <kbd>Shift</kbd>+<kbd>I</kbd> | Edit part settings (moves focus into the settings) |
| <kbd>Enter</kbd> or <kbd>F2</kbd> | Rename |
| <kbd>Delete</kbd> or <kbd>Backspace</kbd> | Delete |
| <kbd>Mod</kbd>+<kbd>D</kbd> | Duplicate |
| <kbd>Mod</kbd>+<kbd>Arrow</kbd> | Move the selection one step |
| <kbd>Mod</kbd>+<kbd>Shift</kbd>+<kbd>Arrow</kbd> | Move the selection 10 steps |
| <kbd>Mod</kbd>+<kbd>G</kbd> | Put in a zone |
| <kbd>Mod</kbd>+<kbd>Shift</kbd>+<kbd>G</kbd> | Remove from zone |
| <kbd>N</kbd> | Add a note |
| <kbd>Mod</kbd>+<kbd>Z</kbd> | Undo |
| <kbd>Mod</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> or <kbd>Ctrl</kbd>+<kbd>Y</kbd> | Redo |
| <kbd>Shift</kbd>+<kbd>F10</kbd> or the Menu key | Open the menu of the selection |

Some levels have fixed parts. You can change their settings, but you cannot remove them.

## 6. Run the test

On a level page:

| Key | Command |
|---|---|
| <kbd>Mod</kbd>+<kbd>Enter</kbd> | Run test (the main button, **Run** or **Check answer**) |
| <kbd>Space</kbd> or <kbd>K</kbd> | Run or pause the live run, with focus on the board |
| <kbd>J</kbd> | Slower |
| <kbd>L</kbd> | Faster |
| <kbd>Shift</kbd>+<kbd>K</kbd> | Normal speed |

In the sandbox, these run keys do not apply. Press <kbd>Tab</kbd> to reach **Run test**, **Watch live** and **Test settings**, then press <kbd>Enter</kbd>.

When the report opens, <kbd>Tab</kbd> moves through its lines and buttons. Each line of the timeline is a button that moves the board to that moment.

## 7. Move the view

| Key | Command |
|---|---|
| <kbd>F</kbd> | Frame the selection |
| <kbd>Shift</kbd>+<kbd>1</kbd> | Fit all |
| <kbd>Shift</kbd>+<kbd>2</kbd> | Fit the selection |
| <kbd>Shift</kbd>+<kbd>0</kbd> | Zoom to 100 percent |
| <kbd>=</kbd> or <kbd>+</kbd> | Zoom in |
| <kbd>-</kbd> | Zoom out |
| <kbd>H</kbd> | Hand tool, to pan |
| <kbd>Mod</kbd>+<kbd>S</kbd> | Save snapshot: saves the board on this device and shows "Board saved." |
| <kbd>Mod</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd> | Export board file |

## 8. Change the keys

Open [Settings](/settings) and find **Keyboard**: "Change the keys for board commands."

1. Select **Change** next to a command.
2. Press the new key. <kbd>Esc</kbd> cancels.
3. If another command uses that key, Cogore says which one, for example "K is used by Run or pause." Select **Use it here** to move the key.

**Reset** puts one key back, and **Reset all keys** puts all of them back. <kbd>Tab</kbd> and <kbd>Esc</kbd> keep their jobs, and keys that the browser or the system uses cannot be changed. Your keys stay on this device. When you are signed in, they are also saved in your account.

## Keys that do nothing yet

The help lists some commands as "Not yet". Their keys do nothing today: <kbd>R</kbd> (draw a zone), <kbd>T</kbd> (cut tool), <kbd>S</kbd> and <kbd>Shift</kbd>+<kbd>S</kbd> (step ticks), <kbd>X</kbd> and <kbd>Shift</kbd>+<kbd>X</kbd> (break and heal), <kbd>[</kbd> and <kbd>]</kbd> (scrub the replay), <kbd>O</kbd> (lenses), <kbd>B</kbd> (blast radius), <kbd>M</kbd> (minimap) and <kbd>Shift</kbd>+<kbd>G</kbd> (grid). To scrub a replay, use the **Replay** button in the report or the **Replay time** slider in the sandbox.

## Troubleshooting

| Problem | Fix |
|---|---|
| A letter key types into a field | Focus is in a text field. Press <kbd>Esc</kbd> or <kbd>Tab</kbd> back to the board. |
| An arrow key scrolls the page | The board does not have focus. <kbd>Tab</kbd> to it first. |
| "The browser or the system uses this key. Choose another key." | Pick a key that the browser does not use, such as a letter. |
| "Tab and Esc keep their jobs. Choose another key." | Tab and Esc cannot be changed. |
| <kbd>C</kbd> then an arrow picks nothing | No part in that direction can connect to the selected part. Try another direction, or press <kbd>Enter</kbd> to add a part there. |
