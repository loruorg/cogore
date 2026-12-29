---
description: "Exponential backoff with jitter explained: clients wait longer after each failure, with a random delay so retries don't sync. Learn the formulas and limits."
faq:
  - answer: Jitter matters little with a single client, since there is no crowd to spread and plain capped exponential backoff does the job. It earns its place once many clients share one dependency, because their retries would otherwise land in the same instant.
    question: Does jitter matter if I only have one client?
  - answer: "Jitter applies to any timer that many machines set to the same moment. If 500 caches all expire at 12:00:00, they all hit the database together, so add a random offset to each expiry or start time. Amazon's Builders' Library covers timeouts, retries, and backoff with jitter."
    question: Does jitter apply to cache expiry and scheduled jobs, not only retries?
  - answer: "Make the randomness an input. Pass a seeded random generator, or inject the delay function, so a test can assert exact delays without sleeping. Then check the bounds: every delay falls between 0 and the capped window, and the attempts stop at the limit."
    question: How do I test code that uses random delays?
  - answer: "Exponential backoff and rate limiting are different things: backoff is the client's choice of how long to wait, and rate limiting is the server's rule for how much traffic it accepts. They work together: a limited client gets rejected, and backoff keeps its retries from piling onto the same limit."
    question: Is exponential backoff the same as rate limiting?
image: /blog/exponential-backoff-jitter/featured-20cd17d882d8.webp
image_alt: Illustration for How to add jitter to exponential backoff, explained
publishDate: "2026-12-03"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/exponential-backoff-jitter#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1417920\",\"@type\":\"Thing\",\"description\":\"rate-seeking algorithm\",\"name\":\"Exponential backoff\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Exponential_backoff\",\"https://www.wikidata.org/wiki/Q1417920\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1052698\",\"@type\":\"Thing\",\"description\":\"clock deviation from perfect periodicity\",\"name\":\"Jitter\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Jitter\",\"https://www.wikidata.org/wiki/Q1052698\",\"https://www.google.com/search?kgmid=/m/0bb8g\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-03\",\"description\":\"Exponential backoff with jitter explained: clients wait longer after each failure, with a random delay so retries don't sync. Learn the formulas and limits.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Jitter matters little with a single client, since there is no crowd to spread and plain capped exponential backoff does the job. It earns its place once many clients share one dependency, because their retries would otherwise land in the same instant.\"},\"name\":\"Does jitter matter if I only have one client?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Jitter applies to any timer that many machines set to the same moment. If 500 caches all expire at 12:00:00, they all hit the database together, so add a random offset to each expiry or start time. Amazon's Builders' Library covers timeouts, retries, and backoff with jitter.\"},\"name\":\"Does jitter apply to cache expiry and scheduled jobs, not only retries?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Make the randomness an input. Pass a seeded random generator, or inject the delay function, so a test can assert exact delays without sleeping. Then check the bounds: every delay falls between 0 and the capped window, and the attempts stop at the limit.\"},\"name\":\"How do I test code that uses random delays?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Exponential backoff and rate limiting are different things: backoff is the client's choice of how long to wait, and rate limiting is the server's rule for how much traffic it accepts. They work together: a limited client gets rejected, and backoff keeps its retries from piling onto the same limit.\"},\"name\":\"Is exponential backoff the same as rate limiting?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q467707\",\"@type\":\"Thing\",\"description\":\"set of software development tools\",\"name\":\"Software development kit\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Software_development_kit\",\"https://www.wikidata.org/wiki/Q467707\",\"https://www.google.com/search?kgmid=/m/0164kt\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q134688295\",\"@type\":\"Person\",\"description\":\"engineer at Amazon Web Services\",\"name\":\"Marc Brooker\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q134688295\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q28865\",\"@type\":\"Thing\",\"description\":\"general-purpose programming language\",\"name\":\"Python\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Python_(programming_language)\",\"https://www.wikidata.org/wiki/Q28865\",\"https://www.google.com/search?kgmid=/m/05z1_\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q456157\",\"@type\":\"Organization\",\"description\":\"subsidiary of Amazon that provides on-demand cloud computing platforms on a metered pay-as-you-go basis\",\"name\":\"Amazon Web Services\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Amazon_Web_Services\",\"https://www.wikidata.org/wiki/Q456157\",\"https://www.google.com/search?kgmid=/m/05nrgx\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q368988\",\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q26356541\",\"@type\":\"Thing\",\"description\":\"cross-platform binary RPC protocol\",\"name\":\"GRPC\",\"sameAs\":[\"https://en.wikipedia.org/wiki/GRPC\",\"https://www.wikidata.org/wiki/Q26356541\",\"https://www.google.com/search?kgmid=/g/11cp5mklv8\"]}],\"name\":\"How to add jitter to exponential backoff, explained\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/jLmhEs2agFwsqrB2i0JlVQFFtAwT0Uj-.webp\"},\"url\":\"https://cogore.com/blog/exponential-backoff-jitter\"},{\"@id\":\"https://cogore.com/blog/exponential-backoff-jitter#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1417920\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1052698\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Exponential Backoff and Jitter | AWS Architecture Blog\",\"url\":\"https://aws.amazon.com/blogs/architecture/exponential-backoff-and-jitter/\"},{\"@type\":\"CreativeWork\",\"name\":\"Immediate retries vs exponential backoff | Cogore\",\"url\":\"https://cogore.com/vs/immediate-retries-vs-exponential-backoff\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9110: HTTP Semantics\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9110.html\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 6585: Additional HTTP Status Codes\",\"url\":\"https://www.rfc-editor.org/rfc/rfc6585.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Handling Overload | Google SRE\",\"url\":\"https://sre.google/sre-book/handling-overload/\"},{\"@type\":\"CreativeWork\",\"name\":\"Retry | gRPC\",\"url\":\"https://grpc.io/docs/guides/retry/\"},{\"@type\":\"CreativeWork\",\"name\":\"Cogore level map\",\"url\":\"https://cogore.com/map\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-03\",\"description\":\"Exponential backoff with jitter explained: clients wait longer after each failure, with a random delay so retries don't sync. Learn the formulas and limits.\",\"headline\":\"How to add jitter to exponential backoff, explained\",\"image\":\"https://api.birchseek.com/m/jLmhEs2agFwsqrB2i0JlVQFFtAwT0Uj-.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/exponential-backoff-jitter#webpage\"},\"keywords\":[\"exponential backoff with jitter explained\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/exponential-backoff-jitter#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q467707\"},{\"@id\":\"https://www.wikidata.org/wiki/Q134688295\"},{\"@id\":\"https://www.wikidata.org/wiki/Q28865\"},{\"@id\":\"https://www.wikidata.org/wiki/Q456157\"},{\"@id\":\"https://www.wikidata.org/wiki/Q368988\"},{\"@id\":\"https://www.wikidata.org/wiki/Q26356541\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2867},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - exponential backoff
  - jitter
  - retries
  - retry storms
  - idempotency
  - system design
title: How to add jitter to exponential backoff, explained
updatedDate: "2026-12-27"
---

**Exponential backoff with jitter explained: the client waits longer after each failed attempt, up to a cap, and jitter randomizes that wait so clients don't retry together. Full jitter is the safe default, which [the AWS Architecture Blog](https://aws.amazon.com/blogs/architecture/exponential-backoff-and-jitter/) writes as `sleep = random_between(0, min(cap, base * 2^attempt))`. Retry only transient errors on idempotent calls, at one layer, with a hard stop (an attempt cap or time budget).**

02:47. A dependency fails for a few seconds. Every client retries, the retries land together, and the part stays down after the fault is gone.

The fix is to pick a jitter formula, work out the req/s a retry policy puts on a part, and set the limits around it.

> **Key Takeaways**
> - Backoff alone leaves clients in lockstep: they all double the same way from the same failure, and only jitter spreads them.
> - Retries multiply across layers: three layers of 3 attempts turn one user action into 27 requests.
> - A retry budget and a time budget bound extra load. An attempt cap doesn't.
> - When Retry-After asks for a longer wait than your schedule, wait the server's time.

## Exponential backoff with jitter explained: what is it?

Exponential backoff with jitter makes a client wait longer after each failed attempt, usually doubling the delay up to a cap, and adds randomness to that delay so many clients don't retry at the same moment. An overloaded server gets room to recover instead of a synchronized wave of retries.

Here's exponential backoff with jitter explained step by step. The delay follows a capped formula:

```text
delay = min(cap, base * 2^attempt)
```

With a base of 100 ms and a cap of 1,000 ms, attempts 0 to 4 wait 100, 200, 400, 800 and 1,000 ms. The fifth value would be 1,600 ms, so the cap cuts it.

Without a cap, attempt 10 waits 102,400 ms, which is far past the caller's own timeout.

Jitter replaces that fixed delay with a random wait drawn from a range up to it. Two clients that failed at the same instant now sleep for different times.

Each technique fixes one half of the problem. Backoff lowers the average retry rate, because every client sends fewer retries per second as failures pile up. Jitter spreads the remaining retries across time, so they don't arrive together.

Cogore's [backoff and jitter concept page](https://cogore.com/learn/backoff-and-jitter) runs both on a board. The [retries concept page](https://cogore.com/learn/retries) shows what a retry costs the part behind it.

## How does a retry storm overload a server, in req/s?

A retry storm overloads a server when retries from many clients land in the same second and push the req/s reaching one part above what that part can answer.

| Schedule | When retries arrive | Retry load at the limiting part | Source |
| --- | --- | --- | --- |
| Immediate retries | Right after each failure | 1,000 callers/s | Cogore page, measured |
| One fixed delay | All clients, same second | 1,000 req/s on top of 600 | Model |
| Exponential, no jitter | Waves at 1 s, 3 s, 7 s | 1,000 req/s per wave | Model |
| Full jitter, 10 s window | Spread across the window | 100 req/s | Model |

The immediate-retry figure comes from Cogore's comparison [Immediate retries vs exponential backoff](https://cogore.com/vs/immediate-retries-vs-exponential-backoff). It runs a two-second link cut with 1,000 callers per second under immediate retries and under backoff on the same board, and its results are published on that page.

The other schedules come from arithmetic. Assume normal load of 600 req/s, a part that answers 1,000 req/s, and 1,000 clients that failed together.

```text
One tick:  600 + 1,000 = 1,600 req/s reach a part that can answer 1,000 req/s
Window W = 10 s:  1,000 / 10 = 100 req/s of retries
           600 + 100 = 700 req/s reach a part that can answer 1,000 req/s
```

Exponential backoff without jitter still fails because clients that failed together double together. Each waits 1 s, then 2 s, then 4 s, so the waves arrive at 1 s, 3 s and 7 s.

The waves get rarer. Each one is still 1,000 req/s on top of 600 req/s.

Jitter plus a limit on retries lowers the peak without adding servers. In the model, each client retries at most 3 times, each round spread over 10 s:

```text
1,000 clients x 3 retries = 3,000 retry requests over 30 s
3,000 / 30 = 100 req/s, so 600 + 100 = 700 req/s
```

Full jitter still lets some clients retry almost at once, and a client that hits the cap gives up. The [backoff and jitter formulas page](https://cogore.com/learn/backoff-and-jitter) covers the math.

[Play level 1](https://cogore.com/play/signal-01) and watch a part saturate.

Immediate retries suit nothing at scale, and the Cogore page uses them as the baseline it measures against. Exponential backoff without jitter suits a single client, where no other clients retry in step.

Full jitter with a retry cap suits many clients sharing one limiting part.

## Exponential backoff with jitter explained: full, equal or decorrelated jitter?

Full jitter is the safest default among the three strategies, and equal jitter is the pick when a minimum wait matters.

| Strategy | Sleep expression | Trade-off | Failure mode |
| --- | --- | --- | --- |
| Full | random_between(0, min(cap, base * 2 ** attempt)) | Widest spread, no minimum wait | Some clients retry almost at once |
| Equal | temp / 2 + random_between(0, temp / 2) | Keeps a minimum wait of half the window, spreads retries less | Narrower spread, so retries cluster more than with full jitter |
| Decorrelated | min(cap, random_between(base, previous_sleep * 3)) | No per-attempt formula | Needs state: the previous sleep, kept per caller |

[Marc Brooker's AWS Architecture Blog post](https://aws.amazon.com/blogs/architecture/exponential-backoff-and-jitter/), "Exponential Backoff and Jitter", introduced all three. Amazon's own update note says the solution "continues to serve as a pillar for how Amazon builds remote client libraries for resilient systems."

The post defines each one in code. Full Jitter sleeps for random_between(0, min(cap, base * 2 ** attempt)).

Equal Jitter sets temp = min(cap, base * 2 ** attempt) and sleeps for temp / 2 + random_between(0, temp / 2). Decorrelated Jitter sleeps for min(cap, random_between(base, sleep * 3)), where sleep is the previous sleep.

The post compares them with 100 contending clients. Full Jitter and Equal Jitter do about the same client work, Decorrelated Jitter does more, and Equal Jitter takes the longest of the jittered options to finish.

Full jitter can draw a wait near 0 ms, so a few clients hit the recovering part again almost immediately. Equal jitter never waits less than half the window, but its retries land in a narrower range.

Decorrelated jitter doesn't have a formula you can compute from the attempt number alone. Each caller must remember its last sleep, which means a field per request chain and a defined first value.

A caller that loses that state starts over from base.

To watch the schedules collide on a board, open the [backoff and jitter concept page](https://cogore.com/learn/backoff-and-jitter).

- Full jitter: the default for most clients, when you want the retry load spread as widely as possible.
- Equal jitter: when a minimum wait matters, for example a part that needs at least half the window to restart.
- Decorrelated jitter: when you already keep per-caller state and can accept more client work in exchange for dropping the attempt counter.

## Which failures should a client never retry?

A client should never retry a failure whose answer won't change or a call that isn't safe to repeat, and it should always wait as long as the server asks.

1. Timeout or connection reset: retry with backoff. The fault sits in the path, not in the request, so a later attempt can succeed. If the first attempt did reach the server, the retry repeats its work, so check item 5 first.
2. 503 with no Retry-After: retry with backoff and jitter. [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html) says 503 means the server is "currently unable to handle the request due to a temporary overload or scheduled maintenance, which will likely be alleviated after some delay." Tight retries add load to a part that is already overloaded.
3. 400 or 404: don't retry. The same request gets the same answer, so three attempts send 3 requests for one outcome.
4. GET, HEAD, OPTIONS, TRACE, PUT or DELETE: retry is safe. RFC 9110 states that "PUT, DELETE, and safe request methods are idempotent," and the safe methods are GET, HEAD, OPTIONS and TRACE. Repeating them has the same intended effect as sending them once.
5. POST without an idempotency key: don't retry. A repeat can create a second order or charge a card twice. With a key the server can recognize the repeat, which is how [idempotency](https://cogore.com/learn/idempotency) makes the retry safe.
6. 429 or 503 with Retry-After: wait at least that long. [RFC 6585](https://www.rfc-editor.org/rfc/rfc6585.html) defines 429 as "the user has sent too many requests in a given amount of time," and RFC 9110 says Retry-After "indicates how long the user agent ought to wait before making a follow-up request." If your schedule says 1 s and the header says 30 s, wait 30 s, or the server stays hot.

## Why do retries at every layer multiply the load?

Retries at every layer multiply the load because each layer treats the layer below as a single call and retries it on its own, so the attempts stack up as attempts per layer raised to the number of layers.

Assume a checkout with three layers (an app, a shared client library and a gateway), each making 3 attempts when the dependency is down. One user action then reaches the bottom as 27 requests.

```text
attempts per layer A = 3, layers L = 3
requests at the bottom = A^L = 3^3 = 27

100 user actions/s x 27 = 2,700 req/s offered
to a dependency that is already failing
```

Take an app, a shared library and a gateway that each try 4 times. One tap can then send 64 calls to one service, which is 4^3.

The fix is to retry at one layer and let the others fail fast: they make one attempt and pass the error up. With one retrying layer, the same failure sends 3 requests to the bottom, not 27.

Pick the layer closest to the user, or the one that knows the call is idempotent, so a repeat is safe.

Lower layers now surface errors instead of hiding them, so the one retrying layer needs a good per-attempt timeout and a total time budget. The [retries concept page](https://cogore.com/learn/retries) shows the extra load on a board.

The usual failure is quiet. A team adds a retry in a new library, nobody counts it, and a fourth layer with 3 attempts turns 27 into 81.

Keep one list of which layer retries. Review it whenever you add a dependency.

## Which limits stop retries from running forever?

Four limits stop retries from running forever: a per-attempt timeout, a total time budget, an attempt cap and a retry budget, and each one bounds a different thing.

- Per-attempt timeout: one call can't hang.
- Total time budget: the user action has a deadline, so no retry starts that can't finish before it.
- Attempt cap: one request can't retry forever. [Google's SRE guidance on cascading failures](https://sre.google/sre-book/addressing-cascading-failures/) says: "Limit retries per request. Don't retry a given request indefinitely." Its [guidance on overload](https://sre.google/sre-book/handling-overload/) describes a per-request retry budget of up to 3 attempts.
- Retry budget: all retries together stay under a fraction of normal load. The same overload chapter adds a per-client retry budget.

gRPC publishes this as policy. Its [retry documentation](https://grpc.io/docs/guides/retry/) lists the fields `maxAttempts`, `initialBackoff`, `maxBackoff` and `backoffMultiplier`.

Throttling works like a [token bucket](https://cogore.com/learn/token-bucket): retries spend from a shared pool, and the pool stops them when it runs low.

A budget limits how many retries a healthy client adds. A circuit breaker stops calls once failures stay high.

Use both: the budget caps the extra load, and the breaker gives a failing part silence to recover. The server can help too: when it sheds work with [load shedding](https://cogore.com/learn/load-shedding), the answers become a [backpressure](https://cogore.com/learn/backpressure) signal the client can respect.

Assume normal traffic is 2,000 req/s and every request makes 3 attempts during an outage:

```text
Offered load, unbounded:  2,000 req/s x 3 attempts = 6,000 req/s
Extra from retries:       6,000 - 2,000           = 4,000 req/s
Assume one server answers 1,000 req/s (use the per-server
throughput on cogore.com/numbers)
Extra servers:            4,000 / 1,000           = 4 servers
Extra cost:               4 x the per-server price on cogore.com/numbers
```

A retry budget of 10% of traffic would add 200 req/s instead of 4,000 req/s.

A budget set too tight fails the other way. It rejects retries that would have succeeded, so a brief blip becomes user-visible errors.

## Exponential backoff with jitter explained in code

A retry policy fits in one loop that classifies the error, computes a capped window, samples full jitter, honors `Retry-After`, and stops at a limit. Build it in this order:

1. Classify the error. Retry timeouts, connection resets, 429 and 503. Return 400, 401 and 404 at once, and don't retry a non-idempotent write without an idempotency key. Success looks like a 404 that returns after one call.
2. Compute the capped window with `min(cap, base * 2 ** attempt)`. Forgetting the cap lets waits grow past the user's patience. With base 0.1 s and cap 20 s, the window stops growing at attempt 8.
3. Sample full jitter: draw a uniform value between 0 and the window. Seed the generator in tests, and the same delays come back on every run.
4. Honor `Retry-After` by taking the larger of the jittered wait and the server's value. Ignoring it sends traffic the server just asked you to hold.
5. Stop at the attempt cap or the time budget. Break when the next sleep would pass the deadline, and return the last error.

```python
import random

def call_with_retry(send, sleep, rng, base=0.1, cap=20.0,
                    max_attempts=5, budget=30.0):
    spent = 0.0
    for attempt in range(max_attempts):
        resp = send()
        if resp.ok or not resp.retryable:
            return resp
        wait = rng.uniform(0, min(cap, base * 2 ** attempt))
        if resp.retry_after is not None:
            wait = max(wait, resp.retry_after)
        if spent + wait > budget:
            break
        sleep(wait)
        spent += wait
    return resp

rng = random.Random(7)  # same seed, same delays
```

Pass a fake `sleep` that records its argument. A test then asserts the exact list of waits and finishes in milliseconds.

For AWS calls, skip the loop. [The AWS Architecture Blog](https://aws.amazon.com/blogs/architecture/exponential-backoff-and-jitter/) says most AWS SDKs support exponential backoff and jitter in their standard and adaptive retry modes, so the pattern needs no custom logic around SDK requests.

Set the mode and the maximum attempts in the SDK config. The same post points to the Amazon Builders' Library for client retry behavior.

Keep the hand-rolled loop for services that have no such client library. The [backoff and jitter concept page](https://cogore.com/learn/backoff-and-jitter) runs the same schedules on a board.

## Frequently asked questions

### Does jitter matter if I only have one client?

Jitter matters when many clients fail at the same moment. A single client doesn't have a crowd to spread from, so plain capped exponential backoff does the job. Once many clients share one dependency, jitter keeps their retries from landing in the same instant.

### Does jitter apply to cache expiry and scheduled jobs, not only retries?

Jitter applies to any timer that many machines set to the same moment. If 500 caches all expire at 12:00:00, they all hit the database together, so add a random offset to each expiry or start time.

### How do I test code that uses random delays?

Make the randomness an input: pass a seeded random generator, or inject the delay function, so a test can assert exact delays without sleeping. Then check the bounds: every delay falls between 0 and the capped window, and the attempts stop at the limit.

### Is exponential backoff the same as rate limiting?

Exponential backoff is the client's choice of how long to wait. Rate limiting is the server's rule for how much traffic it accepts. A limited client gets rejected, and backoff keeps its retries from piling onto the same limit.

## Break a retry policy on the Guard board

To break a retry policy on the Guard board, send more clients than a part can answer, let the retries stack up, and see which part glows hot. Then switch to full jitter, cap the attempts, and rerun the board to compare the two runs.

The Guard world on the [level map](https://cogore.com/map) covers timeouts, retries, breakers and recovery.

For your own system, write down which layer retries, with its per-attempt timeout, total time budget, attempt cap and retry budget.

[Play level 1](https://cogore.com/play/signal-01) to learn the board, then open the Guard world and break your first retry policy.

## Sources

[Immediate retries vs exponential backoff | Cogore](https://cogore.com/vs/immediate-retries-vs-exponential-backoff) · [Exponential Backoff and Jitter | AWS Architecture Blog](https://aws.amazon.com/blogs/architecture/exponential-backoff-and-jitter/) · [RFC 9110: HTTP Semantics](https://www.rfc-editor.org/rfc/rfc9110.html) · [RFC 6585: Additional HTTP Status Codes](https://www.rfc-editor.org/rfc/rfc6585.html) · [Handling Overload | Google SRE](https://sre.google/sre-book/handling-overload/) · [Retry | gRPC](https://grpc.io/docs/guides/retry/) · [Cogore level map](https://cogore.com/map)

Facts checked on 27 December 2026 against 7 sources.
