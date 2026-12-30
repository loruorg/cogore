---
description: Retry charged twice? In this system design idempotency key example, a client UUID and a unique SQL constraint dedupe retries. Learn the full build order.
faq:
  - answer: A good example is a client that generates one unique value per checkout and sends it in an Idempotency-Key header on every attempt. The server inserts it into a table with a unique constraint before charging. A retry finds the existing row and returns the stored result, so the card is charged once.
    question: What is a good system design idempotency key example?
  - answer: "POST is not idempotent by definition. RFC 9110 names PUT, DELETE and safe methods as idempotent, and POST is not among them. An idempotency key adds that guarantee per operation: the server recognizes the retry and returns the first result instead of running the operation again."
    question: Is POST idempotent?
  - answer: "Keep each key longer than your longest client retry window. Stripe's documentation says keys are eligible for automatic removal after a stated age, and a reused key after pruning creates a new request. Your retention period follows your retry window and storage cost."
    question: How long should I keep idempotency keys?
  - answer: The Idempotency-Key header is not yet an official standard. It is still an IETF HTTPAPI Internet-Draft, which is a work in progress and has not been published as an RFC. The draft can be updated, replaced or obsoleted at any time.
    question: Is the Idempotency-Key header an official standard?
  - answer: "Exactly-once delivery exists only within limits: Kafka's documentation scopes exactly-once semantics to Kafka topics. For an external system, the consumer's position must be coordinated with the stored output. In practice, the working pattern for external systems is at-least-once delivery plus idempotent processing."
    question: Does exactly once delivery exist?
image: /blog/idempotency-key-example/featured-37cb1e766362.webp
image_alt: Illustration for System design idempotency key example in SQL
publishDate: "2026-11-03"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/idempotency-key-example#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"datePublished\":\"2026-11-03\",\"description\":\"Retry charged twice? In this system design idempotency key example, a client UUID and a unique SQL constraint dedupe retries. Learn the full build order.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A good example is a client that generates one unique value per checkout and sends it in an Idempotency-Key header on every attempt. The server inserts it into a table with a unique constraint before charging. A retry finds the existing row and returns the stored result, so the card is charged once.\"},\"name\":\"What is a good system design idempotency key example?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"POST is not idempotent by definition. RFC 9110 names PUT, DELETE and safe methods as idempotent, and POST is not among them. An idempotency key adds that guarantee per operation: the server recognizes the retry and returns the first result instead of running the operation again.\"},\"name\":\"Is POST idempotent?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Keep each key longer than your longest client retry window. Stripe's documentation says keys are eligible for automatic removal after a stated age, and a reused key after pruning creates a new request. Your retention period follows your retry window and storage cost.\"},\"name\":\"How long should I keep idempotency keys?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"The Idempotency-Key header is not yet an official standard. It is still an IETF HTTPAPI Internet-Draft, which is a work in progress and has not been published as an RFC. The draft can be updated, replaced or obsoleted at any time.\"},\"name\":\"Is the Idempotency-Key header an official standard?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Exactly-once delivery exists only within limits: Kafka's documentation scopes exactly-once semantics to Kafka topics. For an external system, the consumer's position must be coordinated with the stored output. In practice, the working pattern for external systems is at-least-once delivery plus idempotent processing.\"},\"name\":\"Does exactly once delivery exist?\"}],\"name\":\"System design idempotency key example in SQL\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/Ir-bU3vCd-mHUyaQCRqeFJKsWsPMd5S1.webp\"},\"url\":\"https://cogore.com/blog/idempotency-key-example\"},{\"@id\":\"https://cogore.com/blog/idempotency-key-example#article\",\"@type\":\"BlogPosting\",\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"RFC 9110: HTTP Semantics\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9110.html\"},{\"@type\":\"CreativeWork\",\"name\":\"The Idempotency-Key HTTP Header Field\",\"url\":\"https://datatracker.ietf.org/doc/draft-ietf-httpapi-idempotency-key-header/\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: INSERT\",\"url\":\"https://www.postgresql.org/docs/current/sql-insert.html\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL Documentation: Constraints\",\"url\":\"https://www.postgresql.org/docs/current/ddl-constraints.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Idempotent requests | Stripe API Reference\",\"url\":\"https://docs.stripe.com/api/idempotent_requests\"},{\"@type\":\"CreativeWork\",\"name\":\"Amazon SQS standard queues - Amazon Simple Queue Service developer guide\",\"url\":\"https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/standard-queues.html\"},{\"@type\":\"CreativeWork\",\"name\":\"The Idempotency-Key HTTP Header Field (Internet-Draft)\",\"url\":\"https://datatracker.ietf.org/doc/html/draft-ietf-httpapi-idempotency-key-header\"}],\"dateModified\":\"2026-11-03\",\"datePublished\":\"2026-11-03\",\"description\":\"Retry charged twice? In this system design idempotency key example, a client UUID and a unique SQL constraint dedupe retries. Learn the full build order.\",\"headline\":\"System design idempotency key example in SQL\",\"image\":\"https://api.birchseek.com/m/Ir-bU3vCd-mHUyaQCRqeFJKsWsPMd5S1.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/idempotency-key-example#webpage\"},\"keywords\":[\"system design idempotency key example\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/idempotency-key-example#webpage\"},\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":3123},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@type\":\"Thing\",\"description\":\"force opposing the flow of fluid through pipes\",\"name\":\"Back pressure\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Back_pressure\",\"https://www.wikidata.org/wiki/Q320170\",\"https://www.google.com/search?kgmid=/m/09x4fb\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"name\":\"Reactive Streams\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Reactive_Streams\",\"https://www.wikidata.org/wiki/Q22342969\",\"https://www.google.com/search?kgmid=/g/11bxfgp2j9\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"rate-seeking algorithm\",\"name\":\"Exponential backoff\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Exponential_backoff\",\"https://www.wikidata.org/wiki/Q1417920\"]},{\"@type\":\"Thing\",\"description\":\"management of data rate\",\"name\":\"Flow control\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Flow_control_(data)\",\"https://www.wikidata.org/wiki/Q612457\",\"https://www.google.com/search?kgmid=/m/05h69h\"]},{\"@type\":\"Thing\",\"description\":\"cross-platform binary RPC protocol\",\"name\":\"GRPC\",\"sameAs\":[\"https://en.wikipedia.org/wiki/GRPC\",\"https://www.wikidata.org/wiki/Q26356541\",\"https://www.google.com/search?kgmid=/g/11cp5mklv8\"]},{\"@type\":\"Thing\",\"description\":\"digital database whose organization is based on the relational model of data\",\"name\":\"Relational database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Relational_database\",\"https://www.wikidata.org/wiki/Q192588\",\"https://www.google.com/search?kgmid=/m/0119v3m2\"]},{\"@type\":\"Thing\",\"description\":\"means of interprocess communication in software engineering\",\"name\":\"Message queue\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Message_queue\",\"https://www.wikidata.org/wiki/Q1065525\",\"https://www.google.com/search?kgmid=/m/027jdt\"]},{\"@type\":\"Thing\",\"description\":\"API for Java\",\"name\":\"Java Database Connectivity\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Java_Database_Connectivity\",\"https://www.wikidata.org/wiki/Q722772\",\"https://www.google.com/search?kgmid=/m/0br35\"]},{\"@type\":\"Thing\",\"description\":\"scheduling algorithm for network transmissions\",\"name\":\"Token bucket\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Token_bucket\",\"https://www.wikidata.org/wiki/Q386456\",\"https://www.google.com/search?kgmid=/m/046lg1\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"clock deviation from perfect periodicity\",\"name\":\"Jitter\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Jitter\",\"https://www.wikidata.org/wiki/Q1052698\",\"https://www.google.com/search?kgmid=/m/0bb8g\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - idempotency
  - system design
  - payments api
  - retries
  - sql
  - distributed systems
title: System design idempotency key example in SQL
updatedDate: "2026-12-30"
---

**In a system design idempotency key example, the client creates a UUID once per payment and sends it in an Idempotency-Key header on every retry. The server saves that UUID in a database row with a unique constraint before it runs the charge. When a retry arrives, the server returns the saved result, so the card is charged once.**

The charge succeeded, but the response never reached the client. Its timer fires and it sends the same checkout request again. If you design a payment or order API, or prepare for a system design interview, this is where your service bills twice or doesn't.

On a checkout API, slow responses trigger client retries. By the end you can build the key check, size its store and decide where it lives.

> **Key Takeaways**
> - Store a request fingerprint with each key, and reject a reused key whose payload differs.
> - Commit the side effect and the key record in one transaction, or pass the key to the downstream service.
> - Keep keys longer than the client retry window; an expired key lets a late retry charge again.
> - Pair at-least-once delivery with idempotent consumers so a redelivered message changes state once.

## What is an idempotency key and who creates it?

An **idempotency key** is a unique value the client generates once per business operation (a charge, an order, a transfer) and sends with every attempt, so the server can recognize a retry and return the first result instead of repeating the side effect.

![Illustration for What is an idempotency key and who creates it?](/blog/idempotency-key-example/image-1-7c1774c7bc54.webp)

The HTTP standard defines the property. [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html), section 9.2.2, says a method is idempotent if "the intended effect on the server of multiple identical requests with that method is the same as the effect for a single such request."

It names PUT, DELETE and the safe methods as idempotent. POST isn't on that list, so a repeated POST can create a second order.

The key gives POST the same safety. The IETF HTTPAPI working group is standardizing it in an Internet-Draft, ["The Idempotency-Key HTTP Header Field"](https://datatracker.ietf.org/doc/draft-ietf-httpapi-idempotency-key-header/), whose abstract says the header "can be used to make non-idempotent HTTP methods such as POST or PATCH fault-tolerant."

The key travels in a request header.

```text
POST /v1/payment_intents
Idempotency-Key: 4f0c2a1e-7b53-4d0e-9c1a-2e6f8b9d3a10
```

The client creates the key, because only the client knows that two requests are the same attempt. A server-made ID would be lost along with the response it travels in. The rules are short:

- Generate the key before the first attempt.
- Reuse it unchanged on every retry.
- Tie it to one business operation, never to a user or a session.

Compare two ways to build a checkout key. A key built from the user ID is the same for every order that user places, so a second legitimate order looks like a retry. The server replays the first result and the second purchase never happens.

A key that is one new UUID for each confirmed checkout gives a retry the old key and a second order a new one. The retry is deduplicated and the second order goes through. Cogore's [idempotency concept page](https://cogore.com/learn/idempotency) covers the full pattern.

## System design idempotency key example: what happens to 2,000 req/s of checkouts?

At 2,000 req/s, a slow deploy turns client timeouts into duplicate charges unless an idempotency key turns each retry into a lookup.

The inputs here are hypothetical, not measurements. At 02:47 a deploy pushes checkout p99 to 9 seconds, while the client timeout is 3 seconds. Checkout load is 2,000 req/s, and 10% of requests time out after the charge already committed, then retry once.

```text
retries            = 2,000 req/s x 0.10 = 200 req/s
payment path load  = 2,000 + 200       = 2,200 req/s
duplicate charges  = 200 charges/s (no key)
```

Without a key, the server can't tell a retry from a new order. Each of the 200 retries runs the charge again, so 200 customers per second pay twice.

With a key, each retry carries the key from its first attempt. The server finds the stored row and returns the stored result, so charges stay at one per operation. If the first attempt is still running, the duplicate gets a retryable error instead of a second charge.

The cost moves to the key store. Every request now does a lookup, so the store sees 2,200 lookups/s, while the payment database still takes 2,000 charge writes/s.

Compare those two rates with the throughput figures published at cogore.com/numbers for a key store and for a database. The part with the lower figure saturates first. That tells you whether a unique constraint on the existing database is enough or a separate store is worth adding.

You can build this as a board in the [Cogore sandbox](https://cogore.com/sandbox): a retry storm after a deploy hitting a payment part, once with no key and once with one. The [challenges index](https://cogore.com/challenges) lists multi-stage design problems that use the same reasoning.

To find where retries, timeouts and recovery are taught, [open the level map](https://cogore.com/map) and pick a world.

## System design idempotency key example in SQL: how do you claim a key without a race?

You claim an idempotency key without a race by inserting the key row before any work starts, under a unique constraint, and letting the database pick the one request that wins.

The [PostgreSQL manual on constraints](https://www.postgresql.org/docs/current/ddl-constraints.html) says that unique constraints "ensure that the data contained in a column, or a group of columns, is unique among all the rows in the table." A second insert with the same key can't succeed, however the two requests interleave.

Check-then-act skips that guarantee:

```text
req A: SELECT ... WHERE key = 'k1'   -> no row
req B: SELECT ... WHERE key = 'k1'   -> no row
req A: charge card, INSERT key 'k1'
req B: charge card, INSERT key 'k1'  -> error, but the card is already charged twice
```

The atomic version reverses the order:

1. Create the table with the key as the primary key, so the constraint does the arbitration.
2. Insert before charging. The [PostgreSQL INSERT manual](https://www.postgresql.org/docs/current/sql-insert.html) states that "ON CONFLICT DO NOTHING simply avoids inserting a row as its alternative action."
3. Read the row count. The manual says "The count is the number of rows inserted or updated." An insert that stores a row reports 1; a count of 0 means another request already holds the key.
4. Branch on the result. On 1, run the charge. On 0, read the stored row and compare fingerprints: a mismatch is a client error, a matching `in_progress` row gets a retryable error, and a `completed` row gets the stored response.

```sql
CREATE TABLE idempotency_keys (
  idem_key    text PRIMARY KEY,
  status      text NOT NULL DEFAULT 'in_progress',
  fingerprint text NOT NULL,
  response    jsonb,
  created_at  timestamptz NOT NULL DEFAULT now()
);

INSERT INTO idempotency_keys (idem_key, fingerprint)
VALUES ('k1', 'sha256-of-request-body')
ON CONFLICT (idem_key) DO NOTHING;
-- affected rows = 1: you won, run the charge
-- affected rows = 0: someone else holds k1
```

The cheaper design needs no new service. Add a unique constraint on the table the payment already writes to, for example a `payments.idempotency_key` column, and insert the payment row first. The key and the charge record then commit in one transaction.

This stops being enough in two cases. One is a side effect outside that database, such as a call to a card network, which a rollback can't undo. The other is key lookups competing with payment writes for the same database capacity.

In either case, move the key to its own store. The [concept pages on idempotency and retries](https://cogore.com/learn) cover the trade-offs.

## What should a duplicate request get while the first is still running?

A duplicate request gets one of three answers, depending on the state of its key: a wait or a retryable error while the first request runs, the stored response once it finishes, and a client error if the body changed.

That needs a state beyond `completed`. The claim row is inserted as `in_progress` with a fingerprint, a hash of method, path and body. When the work ends, the same transaction marks the row `completed` and stores the response.

Every duplicate compares its own fingerprint to the stored one.

| Situation | Duplicate receives | Why | Cost |
|---|---|---|---|
| In progress | Wait for the result, or a retryable error | The first charge may still succeed, so a second one must not start | Waiting holds a connection and a worker; rejecting pushes retry logic onto the client |
| Completed | The stored status and body | The client gets the answer its lost response carried | One stored response per key |
| Same key, different fingerprint | A client error, no work done | Reusing a key for another request is a client bug | One hash per request, one compare per duplicate |

For the in-progress row, both choices cost something. A server that waits keeps the client simple, but a retry storm parks workers behind one slow charge. A server that rejects stays light, and every client then needs backoff.

[Stripe's idempotent requests documentation](https://docs.stripe.com/api/idempotent_requests) (accessed October 2026) says its idempotency layer "compares incoming parameters to those of the original request and errors if they're not the same to prevent accidental misuse."

The [Idempotency-Key header Internet-Draft](https://datatracker.ietf.org/doc/draft-ietf-httpapi-idempotency-key-header/) is still a draft. Its current text (accessed October 2026) tells a server to answer a reused key with a different payload using a "422 status code with body containing a problem description".

It tells the server to answer a retry that arrives while the original is still processing with a "409 Conflict status code with body containing a problem description".

A crash can leave a row in `in_progress` forever. One rule is a timeout: after it passes, a retry may take over the row and run the work.

A short timeout recovers fast but can start a second run while a slow first one is alive. A long timeout avoids that and leaves the client stuck longer.

## What if the server crashes after the charge but before the key is saved?

If the server crashes after the charge but before it saves the key, the retry finds no record, runs the charge again, and the customer pays twice. The charge and the key row are separate writes, and a crash can land between them.

This timeline is hypothetical:

```text
10:02:11  Server charges the card. The charge succeeds.
10:02:11  Server crashes before it saves the key row.
10:02:14  Client timer fires. No response ever arrived.
10:02:14  Client retries with the same key.
10:02:14  Server finds no key row.
          Without a fix: a second charge.
          With a fix: the first result is replayed.
```

Two fixes close that gap. Which one you use depends on where the side effect lives.

### Fix 1: one transaction

When the side effect and the key row live in the same database, write both in one transaction. Either both commit or neither does.

After a crash, the retry sees no key and no charge, so it starts clean. It never sees one without the other.

### Fix 2: pass the key downstream

When the side effect is an outside call, no local transaction can cover it. An HTTP call plus a local insert is a dual write, and the two can't commit together. Send the same key to the downstream service and let it dedupe.

Stripe documents this pattern. Its [idempotent requests page](https://docs.stripe.com/api/idempotent_requests) says the API "supports idempotency for safely retrying requests without accidentally performing the same operation twice."

A window remains. If you crash after the outside call and before your local insert, your retry finds no local row. It calls the provider again with the same key, the provider returns the first result instead of charging again, and your server then saves the row.

This works only while the provider still remembers the key. Check how long it keeps keys before you rely on it.

The concept pages for retries and recovery sit in the [Cogore concept index](https://cogore.com/learn). 

## Where do you store idempotency keys and how long do you keep them?

Store the key in the payment database when you can, and keep it longer than your longest client retry window. A unique constraint on the existing database costs no extra part and commits with the charge.

| | Unique constraint in the payment database | Separate cache or key-value store | Queue dedupe window |
| --- | --- | --- | --- |
| Durability | Same as the payment data | Depends on persistence settings | Held for the window only |
| After a restart or failure | Recovers with the database | Keys can vanish if not persisted | Keys age out of the window |
| Consistency with the payment write | Same transaction | Separate write, can diverge | Separate from the write |
| Key lifetime | Until you delete the row | Set by a TTL | Fixed window |

Add a separate store only when the lookup load or storage outgrows the payment database.

A queue window doesn't replace consumer checks. The [Amazon SQS developer guide](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/standard-queues.html) says "Standard queues support at-least-once message delivery," so a consumer can see the same message twice and still needs its own dedupe.

A copy sent after the window closes can be delivered again.

[Stripe's API documentation on idempotent requests](https://docs.stripe.com/api/idempotent_requests) says keys can be removed once they're "at least 24 hours old." Using that as the retention, the store size works out like this:

```text
new keys:        2,000 keys/s
retention:       24 h x 3,600 s/h = 86,400 s
live keys:       2,000 keys/s x 86,400 s = 172,800,000 keys
record size:     1 KB (hypothetical: key, fingerprint, status, stored response)
storage:         172,800,000 keys x 1 KB = 172,800,000 KB = 172.8 GB
```

Every request also pays for one extra lookup before the charge. Take the lookup latency from the latency ladder and the storage price from [the Cogore numbers page](https://cogore.com/numbers), then add both to your p99 and monthly cost.

A database insert reuses the connection the request already holds. A separate store adds a network hop.

Expiry has a failure mode. A retry that arrives after its key expired finds no record and runs the charge again. If clients retry for 48 hours and you keep keys for 24, the last 24 hours of retries are unprotected.

You have two fixes: cap the client retry window below the retention, or raise the retention. Doubling it to 48 hours doubles the storage to 345.6 GB.

Each option fits a different job:

- Unique constraint: payment APIs that need the key and the charge to commit or fail together.
- Separate store: lookup rates or storage the payment database can't carry, if you accept a second write that can diverge.
- Queue dedupe window: short-lived duplicate suppression between producer and queue, with idempotent consumers behind it.

## How does the consumer side stay idempotent?

A consumer stays idempotent when it records each event ID in the same database transaction as the write that event causes, so a redelivered event changes nothing.

The broker can't do this for you, because delivery is at least once. The [Amazon SQS developer guide](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/standard-queues.html) says "Standard queues support at-least-once message delivery." So a consumer can see the same message twice.

Producer-side guarantees stop at the broker.

A consumer that updates your database still needs its own check. In one transaction, insert the event ID into a table with a unique constraint, then apply the write:

```sql
BEGIN;
INSERT INTO processed_events (event_id) VALUES (:event_id);
UPDATE accounts SET balance = balance + :amount WHERE id = :account_id;
COMMIT;
```

A duplicate fails the insert with a unique violation. The transaction rolls back, the update never runs, and the consumer acknowledges the message.

Keeping both statements in one transaction also closes the crash window: either the ID and the write are both saved, or neither is. At-least-once delivery plus idempotent processing means each event changes state once, because the consumer ignores the repeats the broker sends.

The pattern costs one extra insert per event. The `processed_events` table needs the same retention decision as the key store: if you purge an ID before the broker can redeliver that event, a late duplicate is applied twice.

The [challenges index](https://cogore.com/challenges) has multi-stage designs where retries must not cause double work, such as [designing a payments platform](https://cogore.com/c/stripe-payments).

## Frequently asked questions

### What is a good system design idempotency key example?

A client generates one unique value per checkout and sends it in an Idempotency-Key header on every attempt. The server inserts it into a table with a unique constraint before charging. A retry finds the row and returns the stored result, so the card is charged once.

### Is POST idempotent?

POST isn't idempotent by definition. [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html) names PUT, DELETE and safe methods as idempotent, and POST is not among them. A key adds that guarantee per operation: the server recognizes the retry and returns the first result.

### How long should I keep idempotency keys?

Keep each key longer than your longest client retry window. [Stripe's documentation](https://docs.stripe.com/api/idempotent_requests) says keys are eligible for automatic removal after a stated age, and a reused key after pruning creates a new request. Your retention follows your retry window and storage cost.

### Is the Idempotency-Key header an official standard?

It's still an [IETF HTTPAPI Internet-Draft](https://datatracker.ietf.org/doc/html/draft-ietf-httpapi-idempotency-key-header), a work in progress and not a published RFC. The draft can be updated, replaced or obsoleted at any time.

### Does exactly once delivery exist?

[Kafka's documentation](https://kafka.apache.org/documentation/#semantics) scopes exactly-once semantics to Kafka topics. The working pattern is at-least-once delivery plus idempotent processing.

## How do you turn a system design idempotency key example into a build order?

A system design idempotency key example becomes a build order when you split it by time.

- Today: add a unique constraint to your existing payments table and insert the key before any charge runs, so the database picks the one request that wins.
- This week: add the in-progress state, so a duplicate knows whether to wait or retry. Store the request fingerprint, so a reused key with a different body gets rejected. Write the record in the same transaction as the side effect, or pass the key down to the downstream call.
- Before launch: set retention from your longest client retry window, then size the store as new keys per second, times retention, times record size.

To watch capacity and retries play out on a simulated board, [play the first level](https://cogore.com/play/signal-01), then use the [level map](https://cogore.com/map) to pick what comes next.

## Sources

[RFC 9110: HTTP Semantics](https://www.rfc-editor.org/rfc/rfc9110.html) · [The Idempotency-Key HTTP Header Field](https://datatracker.ietf.org/doc/draft-ietf-httpapi-idempotency-key-header/) · [PostgreSQL Documentation: Constraints](https://www.postgresql.org/docs/current/ddl-constraints.html) · [PostgreSQL Documentation: INSERT](https://www.postgresql.org/docs/current/sql-insert.html) · [Idempotent requests | Stripe API Reference](https://docs.stripe.com/api/idempotent_requests) · [Amazon SQS standard queues - Amazon Simple Queue Service…](https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/standard-queues.html) · [The Idempotency-Key HTTP Header Field (Internet-Draft)](https://datatracker.ietf.org/doc/html/draft-ietf-httpapi-idempotency-key-header)
