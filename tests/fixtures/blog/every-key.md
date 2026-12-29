---
title: "Cache hit ratio: what 90% really buys you"
description: "A cache that answers 90% of reads cuts database load by ten times. See the math, the limits, and when a bigger cache stops paying for itself in practice."
publishDate: 2026-10-30
updatedDate: "2026-10-31"
tags: ["caching", "databases", "capacity"]
faq:
  - question: "What is a good cache hit ratio?"
    answer: "For read-heavy traffic, 90% or more. Below 80%, check the keys first.\n\nA low ratio often means each request builds a new key."
  - question: "Does a bigger cache always help?"
    answer: "No. When the working set fits, more memory adds cost and no hits."
author: "Cogore team"
image: "/blog/every-key/cover.png"
image_alt: "A cache in front of a database, with hits and misses."
schema_json: '{"@context":"https://schema.org","@graph":[{"@type":"BlogPosting","headline":"Cache hit ratio: what 90% really buys you"},{"@type":"BreadcrumbList","itemListElement":[]}]}'
slug: "ignored-key"
canonical_url: "https://cogore.com/blog/every-key"
---

A cache in front of a database takes the reads that repeat.[^1] The database gets only the misses.

## The math

At 2,000 reads/s and a 90% hit ratio, the database sees 200 reads/s.

| Hit ratio | Database reads/s | Load cut |
|---|---|---|
| 0% | 2,000 | 1x |
| 90% | 200 | 10x |
| 99% | 20 | 100x |

### When it stops paying

- The working set fits in memory.
- Keys change on each request.
  - A timestamp in the key is the usual cause.
1. Measure the hit ratio.
2. Fix the keys.

> A cache hides load. It does not remove it.

Use `GET /items/{id}` with a short TTL:

```js
const value = await cache.get(key) ?? (await db.read(id));
```

![Hits and misses on one link](/blog/every-key/flow.png)

# A body H1 becomes an H2

Read more about [caching](/learn/caching) or run it on [localhost](http://localhost:4321/).

<div onclick="alert(1)">Raw HTML stays, its handler goes.</div>

<script>alert("removed")</script>

[^1]: Source: the Cogore simulator, level signal-02.
