---
title: "How to embed a live AI lab in WordPress or any web page"
metaTitle: "Embed a live machine learning lab"
description: "Put one of 62 interactive labs on transformers, GPUs and RL in a blog post, a course page, WordPress or a Jupyter notebook. Readers need no account."
order: 23
published: 2026-12-30
updated: 2026-12-30
service: WordPress and other sites
related: [embed-a-system-design, python-workshops-in-google-colab]
cta:
  text: "Choose a lab, set it up the way your text needs it, and copy the embed."
  label: "Open the labs"
  href: /labs
---

A Cogore lab is a small simulation that readers can change, such as a KV cache, a ring all-reduce or a learning rate schedule. You can put each of the 62 labs in your own page for free. The embed has no ads and sets no cookies.

## 1. Copy the embed

1. Open a [lab](/labs) and set its controls the way your text needs them.
2. Select the share button, then **Embed**. The code is now on your clipboard.
3. Paste the code into the HTML of your page.

```html
<iframe
  src="https://cogore.com/embed/labs/kv-pages"
  title="Fork the KV cache"
  width="100%"
  height="640"
  loading="lazy"
  style="border: 0"
></iframe>
```

The part after `#` in the address holds your settings. Without it, the lab starts with its own.

## 2. WordPress

Paste the address of a lab, such as `https://cogore.com/labs/kv-pages`, on its own line in the block editor. WordPress finds the lab through oEmbed and shows it in the post.

WordPress puts sites that it does not know in a sandbox. The lab works there, but its link to the full page does not open. To remove the sandbox, add this line to the `functions.php` of your theme or to a small plugin:

```php
wp_oembed_add_provider( 'https://cogore.com/labs/*', 'https://api.cogore.com/v1/oembed' );
```

## 3. Jupyter and Google Colab

```python
from IPython.display import IFrame

IFrame("https://cogore.com/embed/labs/kv-pages", width="100%", height=640)
```

## 4. Markdown sites

Docusaurus, MkDocs, Hugo and Jekyll accept the `iframe` from step 1 in a Markdown file. Hugo needs `unsafe = true` under `markup.goldmark.renderer`. In a Docusaurus `.mdx` file, write `style={{ border: 0 }}`.

GitHub removes frames from README files. Use a link to the lab there.

## 5. The oEmbed API

A site builder that supports oEmbed finds the address below in the head of each lab page. You can also call it yourself:

```bash
curl "https://api.cogore.com/v1/oembed?url=https://cogore.com/labs/kv-pages&format=json&maxwidth=720"
```

`maxwidth` is 768 by default and at most. The height fits the lab at that width, unless `maxheight` is smaller. To embed a system design board, see [how to embed a Cogore board](/guides/embed-a-system-design).

## If the frame stays empty

Your page can have a content security policy that blocks frames from other sites. Allow `https://cogore.com` in `frame-src`.
