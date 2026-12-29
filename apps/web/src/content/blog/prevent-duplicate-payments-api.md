---
description: How to prevent duplicate payments in an API? Send one idempotency key per payment, claim it atomically, save the result, reconcile timeouts. Get the 5 steps.
faq:
  - answer: A body hash should not be the only key. A body hash makes two deliberate identical orders look like one, so a customer buying the same item twice gets blocked. Generate one key per payment intent, and use a body fingerprint only to detect a reused key with a different payload.
    question: Can I derive the idempotency key from a hash of the request body?
  - answer: An idempotency key does not replace a database transaction. The key decides which request gets to run. The transaction makes the claim, the charge record and the saved response commit together, so a crash cannot leave one of them without the others.
    question: Does an idempotency key replace a database transaction?
  - answer: Using PUT instead of POST does not remove the need for an idempotency key. RFC 9110 lists PUT as an idempotent method, but a payment provider call behind the handler can still run twice for one request, so the server still needs the atomic claim.
    question: Does using PUT instead of POST remove the need for a key?
image: /blog/prevent-duplicate-payments-api/featured-a759470010d3.webp
image_alt: Illustration for How to prevent duplicate payments in an API
publishDate: "2026-12-29"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/prevent-duplicate-payments-api#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q165194\",\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q368988\",\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8777\",\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]}],\"datePublished\":\"2026-12-29\",\"description\":\"How to prevent duplicate payments in an API? Send one idempotency key per payment, claim it atomically, save the result, reconcile timeouts. Get the 5 steps.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A body hash should not be the only key. A body hash makes two deliberate identical orders look like one, so a customer buying the same item twice gets blocked. Generate one key per payment intent, and use a body fingerprint only to detect a reused key with a different payload.\"},\"name\":\"Can I derive the idempotency key from a hash of the request body?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"An idempotency key does not replace a database transaction. The key decides which request gets to run. The transaction makes the claim, the charge record and the saved response commit together, so a crash cannot leave one of them without the others.\"},\"name\":\"Does an idempotency key replace a database transaction?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Using PUT instead of POST does not remove the need for an idempotency key. RFC 9110 lists PUT as an idempotent method, but a payment provider call behind the handler can still run twice for one request, so the server still needs the atomic claim.\"},\"name\":\"Does using PUT instead of POST remove the need for a key?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q2553302\",\"@type\":\"Thing\",\"description\":\"mechanism for event-driven callbacks used in web development\",\"name\":\"Webhook\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Webhook\",\"https://www.wikidata.org/wiki/Q2553302\",\"https://www.google.com/search?kgmid=/m/0ll4cbr\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q848010\",\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q183427\",\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\",\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\",\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q3667566\",\"@type\":\"Thing\",\"description\":\"minimal superkey in relational database management systems\",\"name\":\"Unique key\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Unique_key\",\"https://www.wikidata.org/wiki/Q3667566\",\"https://www.google.com/search?kgmid=/m/0gshk7\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q483959\",\"@type\":\"Thing\",\"description\":\"American worldwide online payments system\",\"name\":\"PayPal\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PayPal\",\"https://www.wikidata.org/wiki/Q483959\",\"https://www.google.com/search?kgmid=/g/122s91_5\"]}],\"name\":\"How to prevent duplicate payments in an API\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/VAp3JxjMcD7_xqBU2TYTFge6uojLUow2.webp\"},\"url\":\"https://cogore.com/blog/prevent-duplicate-payments-api\"},{\"@id\":\"https://cogore.com/blog/prevent-duplicate-payments-api#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q165194\"},{\"@id\":\"https://www.wikidata.org/wiki/Q368988\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8777\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Idempotent requests | Stripe API Reference\",\"url\":\"https://docs.stripe.com/api/idempotent_requests\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9110: HTTP Semantics\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9110.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Idempotency | PayPal Developer\",\"url\":\"https://developer.paypal.com/api/rest/reference/idempotency/\"},{\"@type\":\"CreativeWork\",\"name\":\"API idempotency | Adyen Docs\",\"url\":\"https://docs.adyen.com/development-resources/api-idempotency/\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: INSERT\",\"url\":\"https://www.postgresql.org/docs/current/sql-insert.html\"},{\"@type\":\"CreativeWork\",\"name\":\"The Idempotency-Key HTTP Header Field (Internet-Draft, IETF HTTPAPI working group)\",\"url\":\"https://datatracker.ietf.org/doc/html/draft-ietf-httpapi-idempotency-key-header\"},{\"@type\":\"CreativeWork\",\"name\":\"Redis SET command documentation\",\"url\":\"https://redis.io/docs/latest/commands/set/\"},{\"@type\":\"CreativeWork\",\"name\":\"Redis persistence\",\"url\":\"https://redis.io/docs/latest/operate/oss_and_stack/management/persistence/\"},{\"@type\":\"CreativeWork\",\"name\":\"Stripe Docs: Receive Stripe events in your webhook endpoint\",\"url\":\"https://docs.stripe.com/webhooks\"},{\"@type\":\"CreativeWork\",\"name\":\"About | Cogore\",\"url\":\"https://cogore.com/about\"}],\"dateModified\":\"2026-12-29\",\"datePublished\":\"2026-12-29\",\"description\":\"How to prevent duplicate payments in an API? Send one idempotency key per payment, claim it atomically, save the result, reconcile timeouts. Get the 5 steps.\",\"headline\":\"How to prevent duplicate payments in an API\",\"image\":\"https://api.birchseek.com/m/VAp3JxjMcD7_xqBU2TYTFge6uojLUow2.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/prevent-duplicate-payments-api#webpage\"},\"keywords\":[\"how to prevent duplicate payments in api\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/prevent-duplicate-payments-api#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q2553302\"},{\"@id\":\"https://www.wikidata.org/wiki/Q848010\"},{\"@id\":\"https://www.wikidata.org/wiki/Q183427\"},{\"@id\":\"https://www.wikidata.org/wiki/Q2136322\"},{\"@id\":\"https://www.wikidata.org/wiki/Q192490\"},{\"@id\":\"https://www.wikidata.org/wiki/Q3667566\"},{\"@id\":\"https://www.wikidata.org/wiki/Q483959\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2582},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"email\":\"contact@cogore.com\",\"image\":{\"@id\":\"https://cogore.com/#logo\"},\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"legalName\":\"Internet Technology Services LLC\",\"logo\":{\"@id\":\"https://cogore.com/#logo\",\"@type\":\"ImageObject\",\"contentUrl\":\"https://cogore.com/icons/chip-512.png\",\"url\":\"https://cogore.com/icons/chip-512.png\"},\"name\":\"Cogore\",\"sameAs\":[\"https://github.com/zhom/cogore\"],\"url\":\"https://cogore.com/\"}]}"
tags:
  - idempotency
  - payments
  - api design
  - retries
  - system design
  - webhooks
title: How to prevent duplicate payments in an API
---

**To prevent duplicate payments in an API, the client generates one idempotency key per payment intent before its retry loop, and the server claims that key atomically, saves the result and replays it on every repeat. A timeout counts as unknown: retry with the same key, then reconcile against the provider's record.**

A checkout call times out at the client. The user taps Pay again. The provider had already charged the card on the first attempt, so it charges it a second time.

If you own a payment endpoint or you're preparing for a system design interview, this guide shows how to prevent duplicate payments in API calls in any stack. You'll have a decision order (unique constraint, lease, saved response, reconciliation job), the numbers behind each step and a test checklist.

> **Key Takeaways**
> - At an assumed 200 req/s, with 2% of calls timing out and 3 retries each, a missing key allows up to 12 duplicate charges/s.
> - Check-then-insert lookups race, and only an atomic claim (unique constraint or single-statement upsert) picks a winner.
> - Keep each key past the longest retry window and the provider's retention; a cache-only store loses claims on restart.
> - Webhooks and queue redelivery need their own unique constraint on the event id.

## Why does a timeout cause a second charge?

A timeout causes a second charge because the client gives up after 2 s while the provider keeps working and finishes the charge, so the caller sees a failure for a payment that succeeded.

![Illustration for Why does a timeout cause a second charge?](/blog/prevent-duplicate-payments-api/image-1-bf391cb57e9a.webp)

A timeout means the outcome is unknown. The safe response is to retry with the same key, never to build a new charge, and to reconcile against the provider if the retries keep failing.

[RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html) states that "Of the request methods defined by this specification, PUT, DELETE, and safe request methods are idempotent." POST is not on that list, so a plain POST retry can charge twice.

[Stripe's idempotent requests reference](https://docs.stripe.com/api/idempotent_requests) describes the fix. A repeat with the same key gets that saved result, including a 500 error, instead of running the charge again.

Retries add load, and without a key they add charges:

```text
Assumed: 200 req/s on the endpoint
Assumed: 2% of provider calls are slower than the 2 s client timeout
Assumed: 3 retries per timeout

Timeouts:    200 x 0.02 = 4 req/s
Extra load:  4 x 3 = 12 req/s (12 / 200 = 6% more)
No key:      up to 12 duplicate charges/s = 43,200 per hour
With key:    0 duplicate charges, 12 req/s of replays or in-flight answers

Assumed worst case: the provider slows and every call times out
Extra load:  200 x 3 = 600 req/s
Total:       800 req/s reach the payment path, 4x normal load
```

Four limits cap those attempts, and each has a cost:

- Backoff with jitter spreads retries out, and users wait longer for a result. The [jitter formulas for exponential backoff](https://cogore.com/blog/exponential-backoff-jitter) show the delays.
- Timeouts free the caller's resources. A timeout set too short creates more unknown outcomes.
- A circuit breaker stops calls to a failing provider. It also rejects good requests while open.
- Backpressure sheds load when the path is full, so users past the limit get an error.

Idempotency makes each remaining attempt safe. The [Cogore concepts index](https://cogore.com/learn) has pages for idempotency, circuit breakers and backpressure.

Cogore's dual write vs outbox comparison shows a related duplicate risk. The [level map](https://cogore.com/map) lists every world, including Guard (timeouts, retries and breakers) and Chain (payments and ledgers).

## How to prevent duplicate payments in API calls, step by step

You prevent duplicate payments in an API by making five decisions in this order: the key, the atomic claim, the lease, the saved response and the reconciliation job. Each decision has a visible success signal and a failure that adds duplicate charges.

1. **Generate one key per payment intent, before the retry loop.** [Stripe's API reference](https://docs.stripe.com/api/idempotent_requests) names the header `Idempotency-Key`, allows keys up to 255 characters and suggests V4 UUIDs. Reuse the key on every retry and store it per account, as (account, key).

 Success: three retries of one checkout show one key in the logs. A key reused across two intents returns the first payment's result for the second, so the second payment never happens.

 A key generated inside the loop gives every retry a new identity. Each retry after a completed charge then duplicates it.

2. **Claim the key atomically.** With SELECT then INSERT, two concurrent requests both see no row, both insert and both charge. Put a unique constraint on (account, key), or use INSERT ... ON CONFLICT.

 [The PostgreSQL INSERT documentation](https://www.postgresql.org/docs/current/sql-insert.html) says ON CONFLICT DO UPDATE "guarantees an atomic INSERT or UPDATE outcome", even under high concurrency. Success: the loser gets a conflict and no second charge.

3. **Give the claim a lease.** Store `locked_until` next to the key, so a crash after claiming doesn't block it forever. If the provider call can take 8 s (assumed) and the lease is 5 s, a retry takes over at second 5 while the first request is still charging, and duplicates return.

 Set the lease above the provider timeout, such as 30 s, and send the same key to the provider on takeover.

4. **Save the outcome with a payload fingerprint.** Store a hash of the payload, the status code and the body. A repeat with the same fingerprint replays that result.

 Store a timeout as unknown and never delete the key on error, or the next retry charges again. A cache-only store loses every key on restart.

 At an assumed 200 req/s and 2 s per call, 400 requests are in flight, so a restart can expose up to 400 duplicates. Use a durable table.

5. **Run a reconciliation job.** Look up each payment left unknown at the provider by the stored key or merchant reference. Mark it settled, or safe to retry. Success: no row stays unknown past one job cycle.

Other providers use the same mechanism under their own header names. [PayPal's header](https://developer.paypal.com/api/rest/reference/idempotency/) is `PayPal-Request-Id`, and [Adyen's](https://docs.adyen.com/development-resources/api-idempotency/) is `Idempotency-Key`.

Read each provider's documentation for the endpoints that accept its header and for its own retention window.

The [Stripe payments challenge](https://cogore.com/c/stripe-payments) on Cogore asks you to charge cards exactly once with idempotency keys.

## How to prevent duplicate payments in API retries: which status code to return

Each retry case gets its own response: 400 for a missing key, 409 for a request still running, 422 for a changed payload, and the saved status and body for a finished request.

| Case | What the server sees | Status | What the client does |
| --- | --- | --- | --- |
| Missing key | No key on a payment POST | 400 | Add a key, resend |
| Same key, still running | Claim held, no saved result | 409 | Retry later with backoff |
| Same key, different payload | Fingerprint differs from the stored one | 422 | Client bug, don't retry |
| Same key, finished | Saved result found | Saved status | Use the replayed answer |

[The IETF HTTPAPI draft on the Idempotency-Key header](https://datatracker.ietf.org/doc/html/draft-ietf-httpapi-idempotency-key-header) says the resource "SHOULD reply with an HTTP 400 status code" for a missing key. It uses 409 for a retry during processing and 422 for a key reused with a different payload.

That document is an Internet-Draft, which the IETF calls a "working document", so the header isn't a finished standard. [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html) names 422 "Unprocessable Content".

A 422 comes from comparing the request with the fingerprint stored when the key was claimed. It catches a key reused across intents, such as a new amount sent under an old key.

If 409 covered that case too, a client that retries 409 with [backoff](https://cogore.com/blog/exponential-backoff-jitter) would resend a bug until it gave up.

[Stripe's API reference](https://docs.stripe.com/api/idempotent_requests) handles changed payloads the same way: it "compares incoming parameters to those of the original request and errors unless they're the same".

## Postgres or Redis: where should the key store live and for how long?

Keep the key in Postgres, in the same transaction as the payment record, and remember each key longer than the client's last retry and at least as long as the provider's window.

| Criterion | Postgres table | Redis | Redis with persistence |
| --- | --- | --- | --- |
| Atomic claim | Unique constraint, ON CONFLICT | SET with NX and EX | SET with NX and EX |
| Expiry | Cleanup job | Built in (EX) | Built in (EX) |
| After a restart | Committed claims survive | All claims lost | Claims since last save lost |
| Same transaction as payment | Yes | No | No |

The key store has its own storage and write load. Assume 200 req/s and 500 bytes per row:

```text
Rows per day   = 200 x 86,400 = 17,280,000
Storage per day = 17,280,000 x 500 B = 8.64 GB
24 h retention = 8.64 GB
7 days         = 8.64 x 7 = 60.48 GB (about 60.5 GB)
Writes         = 1 claim + 1 result update = 2 x 200 = 400 writes/s
```

The same arithmetic sizes any store; the [storage estimation walkthrough](https://cogore.com/blog/estimate-storage-system-design) shows it step by step.

In Postgres, a unique constraint on (account, key) picks one winner through the atomic ON CONFLICT behavior. Rows past retention need a cleanup job.

[The Redis SET documentation](https://redis.io/docs/latest/commands/set/) describes NX as "Only set the key if it does not already exist" and EX as "Set the specified expire time, in seconds". `SET idem:acct_42:7f3a running NX EX 60` claims the key and starts a 60 s lease in one command. Scoping the name by account keeps two customers from sharing a key.

[Redis's persistence documentation](https://redis.io/docs/latest/operate/oss_and_stack/management/persistence/) says RDB "is NOT good if you need to minimize the chance of data loss in case Redis stops working". A restart drops the claims written after the last snapshot, and a retry of those payments charges again. Postgres avoids this because the claim commits with the payment record.

[Stripe's API documentation](https://docs.stripe.com/api/idempotent_requests) says keys can be removed once they're "at least 24 hours old". Read your own provider's retention wording, then add the client's last retry on top.

If your store forgets a key after 1 hour and a retry arrives at hour 2, the retry is a new payment.

Each store fits a different path:

- A Postgres table suits money paths, where the claim and the payment must commit together.
- Redis suits a short lease in front of Postgres, or an endpoint where a lost claim costs little.
- Redis with persistence suits teams that already run it and accept losing claims since the last save.

## Do webhooks and queue redelivery repeat the charge too?

Yes, webhooks and queue redelivery both repeat messages, so the code that receives them needs the same protection as the payment endpoint. [Stripe's webhook documentation](https://docs.stripe.com/webhooks) states it directly: "Webhook endpoints might occasionally receive the same event more than once."

The handler has to recognize an event id it has already processed and skip it, in three steps:

1. Open a database transaction.
2. Insert the event id (or the posting id, for a ledger entry) into a table with a unique constraint, then apply the side effect in the same transaction.
3. Commit. If the insert hits a conflict, skip the work and acknowledge the message.

If a handler gets event `evt_1` twice (an assumed example that credits 50 USD), the first run inserts the id, credits the account and commits. The second run hits the constraint, credits nothing and returns success.

A broker redelivers when a consumer doesn't acknowledge in time. Treat that message like a retried request and make the consumer [idempotent](https://cogore.com/learn) with the same constraint. The [at-least-once vs exactly-once comparison](https://cogore.com/blog/exactly-once-delivery) covers why the consumer, not the broker, has to do this.

Two failure modes double-post. Seen ids kept only in memory vanish on restart. A side effect committed in a different transaction from the id record can run twice after a crash, so acknowledge only after the commit.

## How do you test for duplicate payments in an API?

You test for duplicate payments by forcing each repeat case on purpose and counting the charges at the provider or in your ledger, using a sandbox or test mode as the provider's docs describe. A 200 response can still hide a second charge, so the count is the pass condition.

1. Same key twice
 - Setup: send one charge request, then the identical request with the same key.
 - Pass: the second response equals the saved first response, and the charge count is 1.
 - Failure means: the result wasn't saved, or the second call reached the provider.

2. Two concurrent requests, same key
 - Setup: fire both at the same moment.
 - Pass: one runs, the other gets a 409 or the replay, and the charge count is 1.
 - Failure means: the code checks for the key, then inserts it. Replace that with an atomic claim.

3. Crash after commit
 - Setup: kill the process after the charge succeeds and before the response is sent. Retry with the same key.
 - Pass: the retry returns the saved result or reconciles with the provider, and the charge count is 1.
 - Failure means: the key has no lease, or the response wasn't saved with the charge.

4. Mismatched payload
 - Setup: reuse a key with a different amount.
 - Pass: the API returns 422, and the charge count stays at 1.
 - Failure means: the key has no request fingerprint.

5. Duplicate webhook event
 - Setup: deliver the same event id twice.
 - Pass: the event is processed once, with one ledger posting.
 - Failure means: the event id has no uniqueness constraint.

## Frequently asked questions

### Can I derive the idempotency key from a hash of the request body?

Not as the only key. A body hash makes two deliberate identical orders look like one, so a customer buying the same item twice gets blocked. Generate one key per payment intent, and use a body fingerprint only to detect a reused key with a different payload.

### Does an idempotency key replace a database transaction?

An idempotency key doesn't replace a transaction. The key decides which request runs. The transaction makes the claim, the charge record and the saved response commit together, so a crash can't leave one without the others.

### Does using PUT instead of POST remove the need for a key?

PUT doesn't remove the need for a key. [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html) lists PUT as idempotent, but a payment provider call behind the handler can still run twice, so the server needs the atomic claim.

## Break a payment path on a board, then fix it

Build the payment path on a board, add a slow provider and retries, then remove one piece (the key, the claim, the lease or the saved response) and count the extra charges.

[A Cogore level](https://cogore.com/about) checks measurable targets on a deterministic simulation, so the same design always gets the same result. It does not grade free-form designs.

Practice timeouts, retries and breakers in the Guard world, and payments and ledgers in the Chain world. The [challenges list](https://cogore.com/challenges) has larger problems to try next. [Play level 1](https://cogore.com/play/signal-01) first.

## Sources

[RFC 9110: HTTP Semantics](https://www.rfc-editor.org/rfc/rfc9110.html) · [Idempotent requests | Stripe API Reference](https://docs.stripe.com/api/idempotent_requests) · [PostgreSQL Documentation: INSERT](https://www.postgresql.org/docs/current/sql-insert.html) · [Idempotency | PayPal Developer](https://developer.paypal.com/api/rest/reference/idempotency/) · [API idempotency | Adyen Docs](https://docs.adyen.com/development-resources/api-idempotency/) · [The Idempotency-Key HTTP Header Field (Internet-Draft, IETF…](https://datatracker.ietf.org/doc/html/draft-ietf-httpapi-idempotency-key-header) · [Redis SET command documentation](https://redis.io/docs/latest/commands/set/) · [Redis persistence](https://redis.io/docs/latest/operate/oss_and_stack/management/persistence/). Every other source is linked where the article cites it.

Facts checked on 26 December 2026 against 10 sources.
