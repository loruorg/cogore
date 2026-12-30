---
title: "How to embed a Cogore board in a web page"
metaTitle: "Embed a Cogore board in a web page"
description: "Put a live, runnable Cogore board in a blog post or docs page with an iframe, or get the embed code from the oEmbed API with curl, JavaScript or Python."
order: 8
published: 2026-10-30
updated: 2026-10-30
related: [share-a-system-design, export-and-import-boards, get-three-stars]
cta:
  text: "Pass a level, make a public share, and paste its embed into your next post."
  label: "Open the level map"
  href: /map
---

Embed a Cogore board in a blog post, a course page or internal docs. Readers can see the checked result and run the simulation in their browser.

Your page must allow an `iframe` from another site. After you pass a level, make a public share from the report. See [How to share your system design result](/guides/share-a-system-design).

## 1. Make a public share

Pass a level and select **Share** in the report. In the share sheet, turn on **Allow public discovery and embeds**. The sheet then says: "Search engines and embedded pages can show this share." Select **Prepare share**, then **Copy link**.

The link looks like `https://cogore.com/s/Abc123456789`. The last part is the share ID: 12 letters and digits.

> Warning: An unlisted share cannot be embedded. Its embed address answers 404 Not Found, and so does the oEmbed API. A share cannot be changed after it is made, so prepare a new share with the switch on.

## 2. Add the iframe

Change `/s/` in the link to `/embed/`. The embed page has no site header or footer, and any site may show it in a frame.

```html
<iframe
  src="https://cogore.com/embed/Abc123456789"
  title="URL shortener on Cogore"
  width="960"
  height="540"
  loading="lazy"
  allow="fullscreen"
></iframe>
```

Replace `Abc123456789` with your share ID and the `title` with a short name of the board. A screen reader reads the title.

To make the frame follow the width of the page, add `class="cogore-embed"` to the `iframe` and keep the 16:9 shape with CSS:

```css
.cogore-embed {
  inline-size: 100%;
  block-size: auto;
  aspect-ratio: 16 / 9;
  border: 0;
}
```

Many feed readers and email programs remove frames. Put the share link under the frame, so those readers can still open the board:

```html
<p><a href="https://cogore.com/s/Abc123456789">Run this board on Cogore</a></p>
```

The share link opens the full share page with the result, the board and a **Play this level** button.

## 3. Or get the code from the oEmbed API

If your site builder supports oEmbed, paste the public share link into the editor. The builder can use the oEmbed discovery link in the page head to embed the board automatically.

To get the embed code yourself, call the API with the share link:

```bash
curl "https://api.cogore.com/v1/oembed?url=https://cogore.com/s/Abc123456789&format=json&maxwidth=720"
```

The parameters:

| Parameter | Required | Value |
|---|---|---|
| `url` | Yes | A share link (`/s/ID`) or an embed link (`/embed/ID`) on `https://cogore.com`. A language prefix such as `/ja/s/ID` is allowed. No query and no `#` part. |
| `format` | No | `json`, the only format. |
| `maxwidth` | No | Default 960, at most 1920. |
| `maxheight` | No | Default 540, at most 1080. |

The answer is JSON:

```json
{
  "type": "rich",
  "version": "1.0",
  "title": "URL shortener",
  "author_name": "Cogore",
  "provider_name": "Cogore",
  "provider_url": "https://cogore.com",
  "html": "<iframe src=\"https://cogore.com/embed/Abc123456789\" title=\"URL shortener\" width=\"720\" height=\"405\" frameborder=\"0\" loading=\"lazy\" allow=\"fullscreen\"></iframe>",
  "width": 720,
  "height": 405
}
```

The size is always 16:9. The API takes the largest 16:9 box that fits in `maxwidth` and `maxheight`, in steps of 16 by 9 pixels. With `maxwidth=720` the box is 720 by 405.

## 4. Call the API from your build or your server

The API allows browser calls only from cogore.com. Call it from a server, a build script or a static site generator, then put the `html` value in your page.

JavaScript (Node.js 18 or later):

```js
const share = "https://cogore.com/s/Abc123456789";
const api = new URL("https://api.cogore.com/v1/oembed");
api.searchParams.set("url", share);
api.searchParams.set("format", "json");
api.searchParams.set("maxwidth", "720");

const response = await fetch(api);
if (!response.ok) {
  const problem = await response.json();
  throw new Error(`${response.status}: ${problem.detail}`);
}
const embed = await response.json();
console.log(embed.html);
```

Python 3:

```python
import json
import urllib.error
import urllib.parse
import urllib.request

query = urllib.parse.urlencode({
    "url": "https://cogore.com/s/Abc123456789",
    "format": "json",
    "maxwidth": 720,
})
try:
    with urllib.request.urlopen(f"https://api.cogore.com/v1/oembed?{query}") as response:
        embed = json.load(response)
    print(embed["html"])
except urllib.error.HTTPError as error:
    problem = json.load(error)
    print(error.code, problem["detail"])
```

## 5. Check the embed

Open your page and look at the frame. It shows the board and the checked result. The main button runs the board: **Run shared design** when the full design is open, or **Run given board** when the level hides it. **Fit board** fits the board in the frame. **Open in Cogore** opens the share page in a new tab.

The frame runs the simulation in the reader's browser. The board, the result and the title are fixed when the share is made. To show a better design later, make a new share and change the ID in your page.

## Errors

The API answers errors as JSON with `status`, `code` and `detail`:

| Status | detail | Fix |
|---|---|---|
| 400 | The request is invalid: Query parameters are invalid. | The `url` parameter is missing. |
| 400 | The request is invalid: Invalid share URL or format. | The link is not on `https://cogore.com`, it has a query or a `#` part, or `format` is not `json`. |
| 400 | The request is invalid: Invalid share path. | The path is not `/s/ID` or `/embed/ID`, or the ID is not 12 letters and digits. |
| 400 | The request is invalid: The embed is at least 320 by 180 pixels. | Raise `maxwidth` or `maxheight`. |
| 404 | This route does not exist. | No share has this ID. An unlisted share also answers 404. Make a public share. |

If the frame stays blank, check the content security policy of your own page. It must allow frames from `https://cogore.com`.

Cogore has no embed for sandbox boards. To show a sandbox design, take a screenshot, or send the board as a file with [How to export and import a board file](/guides/export-and-import-boards).
