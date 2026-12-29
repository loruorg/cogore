---
title: "How to share your system design result"
metaTitle: "How to share your system design result"
description: "Share a passed Cogore level as a link, an image or a short text. The server checks the result first, and you choose an unlisted or a public share."
order: 7
published: 2026-10-30
updated: 2026-10-30
related: [embed-a-system-design, get-three-stars, export-and-import-boards]
cta:
  text: "Pass a level, then select Share in the report. The first level takes a few minutes."
  label: "Play the first level"
  href: /play/signal-01
---

After you pass a level, you can share the result as a link, an image or a short text. The Cogore server runs your board again to verify the stars, cost and p99 latency on the card.

Connect to the internet to share a result. Guests complete a short security check. To send a sandbox board, see step 6.

## 1. Pass a level

Play a level until the report says "Passed". The **Share** button is in the report of a passed run, next to **Next level** or **Improve it**. A failed run shows **Hint** instead.

The Daily has the same button, and its share text names the daily number.

Some lab levels in the Metal, Fabric and Light worlds have no **Share** button.

## 2. Open the share sheet

Select **Share**. The sheet "Share your system" opens with this line: "The server checks the result. The image shows the given board so other players can solve it."

The card shows your result and the board that the level gave you. Your solution stays hidden, so other players can try the same level.

## 3. Choose the title and who can find it

Fill in two fields:

| Field | What it does |
|---|---|
| Share title | The name on the card and the page. It starts as the level title. Up to 60 characters. |
| Allow public discovery and embeds | Off by default. |

With the switch off, the share is unlisted: "Anyone with the link can open this unlisted share. Search engines cannot list it. Embedded pages cannot show it."

With the switch on, the share is public: "Search engines and embedded pages can show this share." Turn it on only if you want to put the board in a blog post or a page. [How to embed a Cogore board in a web page](/guides/embed-a-system-design) covers that step.

> Note: If Cogore rejects your title, it replaces it and shows the message "The share uses a checked title."

## 4. Prepare the share

If you are not signed in, complete the security check in the sheet. Then select **Prepare share**. The button shows "Preparing share" while the server runs your board.

When the share is ready, the sheet shows the card with "Passed", the stars, the p99 latency and the monthly cost.

## 5. Send it

The sheet has several ways to send the share. The main button depends on your browser:

| Button | What it does |
|---|---|
| Share image and result | Opens the share menu of your device with the image, the text and the link. |
| Share text and link | Opens the share menu with the text and the link, when the device cannot share files. |
| Copy share text | Copies the text, when the browser has no share menu. |
| Copy link | Copies the share link. |
| Save image | Downloads the card as `cogore-result.png`. |
| Open share | Opens the share page. |

The **Share text** and **Share link** fields under the buttons hold the same text and link, so you can select and copy them by hand. A share text looks like this:

```text
I passed "Overloaded database" on Cogore ★★★
p99 68 ms · 16 USD/mo
cogore.com/s/Abc123456789
```

A filled star marks each star you earned (★★☆ for two). The link has the form `https://cogore.com/s/` followed by a 12-character ID.

## 6. Know what the other person sees

The share page shows the card, **Checked result**, **Stars**, **Monthly cost** and **p99 latency**, and a **Play this level** button.

Your full design stays hidden at first. The page says: "Pass this level with a signed-in account to open the full design. You can run the given board now." A viewer can select **Run given board** to watch the start board fail, then play the level and find their own fix. For a Daily, the full design opens when the day closes or after the viewer's verified pass.

The sandbox has no **Share** button. To send a sandbox board, export it as a file and send the file: [How to export and import a board file](/guides/export-and-import-boards). To build a board with someone at the same time, use a co-op room at [/room](/room). Rooms need an account.

## Troubleshooting

| Message | Cause and fix |
|---|---|
| You are offline. Connect to prepare a share. | Shares are made on the server. Connect and try again. |
| The share could not be prepared. Try again. | The server did not answer. Select **Retry share**. |
| The share image is being prepared. Wait a moment, then retry. | The card image is not ready yet. Wait a few seconds and select **Retry share**. |
| The security check is unavailable. Reload to try again. | The guest check did not load. Reload the page, or sign in. |
| The share menu is unavailable. Copy the link or text below. | The device share menu failed. Use **Copy link** or the fields. |
| Copy is unavailable. Select the link or text below and copy it. | The browser blocked the clipboard. Select the field and copy it. |

You can prepare up to 30 shares an hour, per account or per guest network address. After that, wait before you share again.
