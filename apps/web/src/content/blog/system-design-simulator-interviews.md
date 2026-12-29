---
description: What does a system design simulator for interviews do? It runs your design at a stated load and reports latency, errors and cost. Learn the capacity math.
faq:
  - answer: "A simulator covers one part of interview preparation. It checks load, failure and cost reasoning against measurable targets. It doesn't replace explaining trade-offs aloud, clarifying requirements with another person or answering follow-up questions. Check your numbers in the simulator, then practice the spoken part separately."
    question: Is a system design simulator enough to prepare for an interview?
  - answer: "Cogore's simulation is deterministic, so the same design always gets the same result. Running an identical design again produces an identical outcome every time. If an outcome changes, your design changed, which means any different result traces back to a change in your design."
    question: Does the same design always give the same result?
  - answer: "You need neither an account nor a download to practice. Play starts with no account and no download, so you can begin as soon as you open it. Pages and levels that you have opened also work offline, so a later session on them needs no connection."
    question: Do I need an account or a download to practice?
  - answer: The latency and cost numbers come from the data that runs the simulator, which is published at cogore.com/numbers. The published data covers the latency ladder, throughput, links and buses, and prices. You can check any figure there yourself whenever a number looks surprising.
    question: Where do the latency and cost numbers come from?
  - answer: Start with level 1, Overloaded database, where 2,000 req/s reach a database that answers 1,000. That is twice the load the database can serve. Fixing it teaches the first piece of capacity math, which makes it the natural place to begin.
    question: Which level should I start with?
image: /blog/system-design-simulator-interviews/featured-b980048cda0c.webp
image_alt: "Illustration for System design simulator for interviews: Test load"
publishDate: "2026-11-02"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/system-design-simulator-interviews#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"datePublished\":\"2026-11-02\",\"description\":\"What does a system design simulator for interviews do? It runs your design at a stated load and reports latency, errors and cost. Learn the capacity math.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A simulator covers one part of interview preparation. It checks load, failure and cost reasoning against measurable targets. It doesn't replace explaining trade-offs aloud, clarifying requirements with another person or answering follow-up questions. Check your numbers in the simulator, then practice the spoken part separately.\"},\"name\":\"Is a system design simulator enough to prepare for an interview?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Cogore's simulation is deterministic, so the same design always gets the same result. Running an identical design again produces an identical outcome every time. If an outcome changes, your design changed, which means any different result traces back to a change in your design.\"},\"name\":\"Does the same design always give the same result?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"You need neither an account nor a download to practice. Play starts with no account and no download, so you can begin as soon as you open it. Pages and levels that you have opened also work offline, so a later session on them needs no connection.\"},\"name\":\"Do I need an account or a download to practice?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"The latency and cost numbers come from the data that runs the simulator, which is published at cogore.com/numbers. The published data covers the latency ladder, throughput, links and buses, and prices. You can check any figure there yourself whenever a number looks surprising.\"},\"name\":\"Where do the latency and cost numbers come from?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Start with level 1, Overloaded database, where 2,000 req/s reach a database that answers 1,000. That is twice the load the database can serve. Fixing it teaches the first piece of capacity math, which makes it the natural place to begin.\"},\"name\":\"Which level should I start with?\"}],\"name\":\"System design simulator for interviews: Test load\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/-7jNKApIesdZGmqkXbIeercTKj3KUIQs.webp\"},\"url\":\"https://cogore.com/blog/system-design-simulator-interviews\"},{\"@id\":\"https://cogore.com/blog/system-design-simulator-interviews#article\",\"@type\":\"BlogPosting\",\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"About Cogore\",\"url\":\"https://cogore.com/about\"},{\"@type\":\"CreativeWork\",\"name\":\"Play level 1: Overloaded database\",\"url\":\"https://cogore.com/play/signal-01\"},{\"@type\":\"CreativeWork\",\"name\":\"Cogore: learn system design by playing\",\"url\":\"https://cogore.com/\"},{\"@type\":\"CreativeWork\",\"name\":\"System design level map\",\"url\":\"https://cogore.com/map\"},{\"@type\":\"CreativeWork\",\"name\":\"System design challenges | Cogore\",\"url\":\"https://cogore.com/challenges\"},{\"@type\":\"CreativeWork\",\"name\":\"Redis benchmarks\",\"url\":\"https://redis.io/docs/latest/operate/oss_and_stack/management/optimization/benchmarks/\"},{\"@type\":\"CreativeWork\",\"name\":\"PostgreSQL documentation: Connections and Authentication\",\"url\":\"https://www.postgresql.org/docs/current/runtime-config-connection.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Timeouts, retries, and backoff with jitter\",\"url\":\"https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/\"},{\"@type\":\"CreativeWork\",\"name\":\"Idempotent requests | Stripe API Reference\",\"url\":\"https://docs.stripe.com/api/idempotent_requests\"},{\"@type\":\"CreativeWork\",\"name\":\"Design a payments platform: system design challenge | Cogore\",\"url\":\"https://cogore.com/c/stripe-payments\"},{\"@type\":\"CreativeWork\",\"name\":\"Cogore: learn system design by playing\",\"url\":\"https://cogore.com/open-source\"}],\"dateModified\":\"2026-11-02\",\"datePublished\":\"2026-11-02\",\"description\":\"What does a system design simulator for interviews do? It runs your design at a stated load and reports latency, errors and cost. Learn the capacity math.\",\"headline\":\"System design simulator for interviews: Test load\",\"image\":\"https://api.birchseek.com/m/-7jNKApIesdZGmqkXbIeercTKj3KUIQs.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/system-design-simulator-interviews#webpage\"},\"keywords\":[\"system design simulator for interviews\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/system-design-simulator-interviews#webpage\"},\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2642},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@type\":\"Thing\",\"description\":\"force opposing the flow of fluid through pipes\",\"name\":\"Back pressure\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Back_pressure\",\"https://www.wikidata.org/wiki/Q320170\",\"https://www.google.com/search?kgmid=/m/09x4fb\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"name\":\"Reactive Streams\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Reactive_Streams\",\"https://www.wikidata.org/wiki/Q22342969\",\"https://www.google.com/search?kgmid=/g/11bxfgp2j9\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"rate-seeking algorithm\",\"name\":\"Exponential backoff\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Exponential_backoff\",\"https://www.wikidata.org/wiki/Q1417920\"]},{\"@type\":\"Thing\",\"description\":\"management of data rate\",\"name\":\"Flow control\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Flow_control_(data)\",\"https://www.wikidata.org/wiki/Q612457\",\"https://www.google.com/search?kgmid=/m/05h69h\"]},{\"@type\":\"Thing\",\"description\":\"cross-platform binary RPC protocol\",\"name\":\"GRPC\",\"sameAs\":[\"https://en.wikipedia.org/wiki/GRPC\",\"https://www.wikidata.org/wiki/Q26356541\",\"https://www.google.com/search?kgmid=/g/11cp5mklv8\"]},{\"@type\":\"Thing\",\"description\":\"digital database whose organization is based on the relational model of data\",\"name\":\"Relational database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Relational_database\",\"https://www.wikidata.org/wiki/Q192588\",\"https://www.google.com/search?kgmid=/m/0119v3m2\"]},{\"@type\":\"Thing\",\"description\":\"means of interprocess communication in software engineering\",\"name\":\"Message queue\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Message_queue\",\"https://www.wikidata.org/wiki/Q1065525\",\"https://www.google.com/search?kgmid=/m/027jdt\"]},{\"@type\":\"Thing\",\"description\":\"API for Java\",\"name\":\"Java Database Connectivity\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Java_Database_Connectivity\",\"https://www.wikidata.org/wiki/Q722772\",\"https://www.google.com/search?kgmid=/m/0br35\"]},{\"@type\":\"Thing\",\"description\":\"scheduling algorithm for network transmissions\",\"name\":\"Token bucket\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Token_bucket\",\"https://www.wikidata.org/wiki/Q386456\",\"https://www.google.com/search?kgmid=/m/046lg1\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"clock deviation from perfect periodicity\",\"name\":\"Jitter\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Jitter\",\"https://www.wikidata.org/wiki/Q1052698\",\"https://www.google.com/search?kgmid=/m/0bb8g\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - system design
  - interview prep
  - capacity planning
  - caching
  - retries
  - simulation
title: "System design simulator for interviews: Test load"
---

**A system design simulator for interviews runs your design under a stated load and reports latency, errors and cost, so you can check your numbers before you defend them. [Cogore's simulation](https://cogore.com/about) is deterministic: the same design always gets the same result. It tests your load, failure and cost reasoning, and explaining trade-offs aloud still needs a listener.**

On a whiteboard, "the database will be fine" costs nothing to say, because nothing ever runs the numbers. Students and engineers preparing for a system design interview can put a stated load on that claim and watch what breaks.

After reading, you can work the capacity math for a design by hand, then confirm it on a board where the overloaded part shows itself.

> **Key Takeaways**
> - Retries multiply load: 800 req/s with up to 3 retries per failed call can offer 3,200 req/s to a 1,000 req/s dependency.
> - A cache helps only when reads repeat. At a 5% hit ratio, the database still sees 1,900 of 2,000 req/s.
> - Cost is a target beside p99 latency and error rate, so of two passing designs, the cheaper one earns more stars.
> - Change one part per run, and the difference between results comes from that part.

## What is a system design simulator for interviews?

A system design simulator for interviews is a practice board where you build a design from parts, send a stated load through it, and read the result against pass or fail targets.

![Illustration for What is a system design simulator for interviews?](/blog/system-design-simulator-interviews/image-1-66f280158e7a.webp)

In Cogore, the loop has five steps.

You place parts on a board, connect them with traces, and run the simulation. Traffic flows at once, and [Cogore's home page](https://cogore.com/) describes the result this way: "Busy parts glow hot and slow down." You find the hot part, change the design, and run it again.

A target is a pass or fail line: for example, a p99 latency under 200 ms, a cost cap in USD/mo, and an error rate at 2,000 req/s. [Cogore's About page](https://cogore.com/about) says: "A level checks targets, not one answer. Many designs can pass, and a cheaper or faster design earns more stars."

Because the simulation is deterministic, one edit explains one change. If you add a cache and the hot part cools, the cache caused it, since nothing else changed between runs. Run the same board twice and you get the same numbers.

The About page also says: "Latency, cost and errors come from the run, not from a script." To trace a figure, check the latency ladder, throughput and prices at cogore.com/numbers.

## How do you practice with a system design simulator for interviews?

Practice with a system design simulator for interviews in four steps (requirements, estimate, design, failure), and pair each step with one Cogore level type.

1. Ask for requirements aloud, then test your reading of them on Choose levels. Have a friend play the interviewer and answer your clarifying questions: who the users are, what load to expect, what must never fail.

 The board can't grade questions or requirements, so this part needs another person. Choose levels then check whether the design you pick matches the requirements you wrote down. Ask before you start drawing.

2. Estimate the load on Estimate levels. Say your arithmetic aloud so your partner can challenge the assumptions behind it. Estimate levels ask for one number, and the board checks only that number. Write the units next to each figure:

```text
2,000 req/s arrive
1,000 req/s is the capacity of the part that limits flow
2,000 - 1,000 = 1,000 req/s have nowhere to go
```

3. Build the design on Build and Tune levels. Explain each part you place, and what it costs you, to your partner. The board runs the simulation and checks the targets for latency, errors and cost.

 Tune levels ask you to adjust a design that already exists. Keep going after the first pass, since a cheaper or faster design that also passes earns more stars.

4. Break the design on Fix and Survive levels. Before you run the board, tell your partner which part you expect to fail first and why.

 Fix levels hand you a broken board to repair. Survive levels are the boss levels, and the board shows which part glows hot under stress. Your partner judges whether your explanation of the failure holds up, because the board judges only the result.

The [level map](https://cogore.com/map) lays out the path from single levels to bigger problems: the core path has "41 levels in 8 chapters". Once single levels feel routine, the [system design challenges](https://cogore.com/challenges) chain one design through "linked stages and a final hidden test", so you hold requirements, estimate, design and failure in one problem.

Start with the first step on [level 1, Overloaded database](https://cogore.com/play/signal-01).

## How do you do the capacity math for a design?

Capacity math divides the load on each part by the most work that part can do, then reads the result as utilization, latency or error rate. It takes four steps.

1. Write the load and the capacity of the limiting part. [Level 1 of Cogore](https://cogore.com/play/signal-01) sends 2,000 req/s at a database that answers 1,000 req/s. Utilization is load divided by capacity.

```text
offered load      = 2,000 req/s
database capacity = 1,000 req/s
utilization       = 2,000 / 1,000 = 200%
unserved          = 2,000 - 1,000 = 1,000 req/s (50% of requests)
```

2. Add a cache and state its hit ratio as an assumption. In a cache-aside design, only misses reach the database, so database load is 2,000 x (1 - hit ratio). Replace each assumed hit ratio with a figure you can defend.

```text
Assumption: hit ratio = 50%
db load     = 2,000 x (1 - 0.50) = 1,000 req/s
utilization = 1,000 / 1,000      = 100%  (no headroom)

Assumption: hit ratio = 80%
db load     = 2,000 x (1 - 0.80) = 400 req/s
utilization = 400 / 1,000        = 40%   (600 req/s spare)
```

At 100% utilization, any burst above 2,000 req/s has nowhere to go and requests queue.

3. Check the limits of the cache and the connection pool. The [Redis benchmarking page](https://redis.io/docs/latest/operate/oss_and_stack/management/optimization/benchmarks/) says: "Redis includes the redis-benchmark utility that simulates running commands done by N clients at the same time sending M total queries". Run it against your own instance size, then compare the result with the cache's share of 2,000 req/s.

For the database, the [PostgreSQL documentation](https://www.postgresql.org/docs/current/runtime-config-connection.html) says the default for max_connections "is typically 100 connections".

```text
Assumption: each query holds a connection for 20 ms
connection ceiling = 100 / 0.020 s = 5,000 req/s
```

The part with the lowest ceiling sets the limit for the whole path. Per-hop latency figures belong in the same estimate: take them from one published table and keep them the same across designs.

4. Find where the cache doesn't help. A low hit ratio sends most traffic through to the database anyway. Write-heavy traffic does too, because writes must reach the database.

```text
Assumption: hit ratio = 5%
db load = 2,000 x (1 - 0.05) = 1,900 req/s -> 190% utilization

Assumption: 1,200 of 2,000 req/s are writes
db load >= 1,200 req/s, whatever the hit ratio -> over 100%
```

With 1,200 req/s of writes, shrink the write path with a queue or a second database instead of adding a larger cache.

A system design simulator for interviews runs this arithmetic on the board. Traffic flows through your traces, and the part closest to its limit glows hot. Place a cache on level 1, change the design, and compare the new database load with its 1,000 req/s capacity.

To try your own numbers on an empty board, use the [sandbox](https://cogore.com/sandbox).

## What does a failure look like in numbers?

A retry storm is a failure where clients answer errors by sending more requests, so a dependency that was briefly slow stays overloaded.

Take a dependency that answers 1,000 req/s, like the database in [level 1](https://cogore.com/play/signal-01). Assume clients send 800 req/s and retry each failed call up to 3 times.

```text
Capacity of the dependency:     1,000 req/s
Normal load:                    800 req/s
Utilization:                    800 / 1,000 = 80%

A blip fails some calls. Every client retries up to 3 times:
Worst-case offered load:        800 x (1 + 3) = 3,200 req/s
Excess over capacity:           3,200 - 1,000 = 2,200 req/s
Best-case success share:        1,000 / 3,200 = 31%
```

In this assumed case, the dependency first runs at 80% and answers fast. After the blip, retries push offered load toward 3,200 req/s, and the dependency saturates at 1,000 req/s.

Its queue grows by up to 2,200 req/s, so waits stretch until they pass the client timeout. From then on, p99 would sit at the timeout, errors would climb, and each timed-out call would spawn another retry.

The AWS Builders' Library article on [timeouts, retries and backoff with jitter](https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/) explains the cause: when a client retries, it spends more of the server's time to get a higher chance of success.

The same article says jitter "adds some amount of randomness to the backoff to spread the retries around in time."

The fix has four parts:

- Set a timeout on every call, so a slow reply frees the caller.
- Back off with jitter: wait longer after each failure, with random spread, so clients don't retry together.
- Cap retries. A [token bucket](https://cogore.com/learn/token-bucket) that allows retries on 10% of calls holds load at 800 x 1.1 = 880 req/s, under 1,000.
- Shed load: the dependency rejects work above 1,000 req/s at once, instead of queueing it.

A tight retry cap gives up on some calls that would have succeeded.

Retries create a second failure when the call is a payment. If a charge times out and the client resends it, the customer can pay twice.

[Stripe's API documentation](https://docs.stripe.com/api/idempotent_requests) says "the API supports idempotency for safely retrying requests without accidentally performing the same operation twice." It adds that Stripe saves "the resulting status code and body of the first request made for any given idempotency key."

A retry with the same key returns the first result instead of charging again. Cogore's [payments platform challenge](https://cogore.com/c/stripe-payments) asks for this pattern: "Charge cards exactly once with idempotency keys, post double entries, and send signed webhooks."

On the board, the saturated dependency is the part that lights up. Add the timeout, backoff, retry cap and shedding, then rerun the same deterministic simulation and compare errors and p99.

## How do you trade cost against latency and errors?

Trade cost against latency and errors by treating a monthly cap in USD/mo as a target beside the p99 latency target and the error-rate target, all judged at one stated req/s. A design has to meet all three, and two different designs can both do it.

Assume a level sends 4,000 req/s of reads, one database answers 1,000 req/s, and the bigger database answers 5,000 req/s. Assume a 90% hit ratio on the cache path.

| Criterion | Cache + database | Bigger database |
| --- | --- | --- |
| Limiting part | Database behind the cache | Database |
| Load on it | 400 req/s | 4,000 req/s |
| Utilization | 40% | 80% |
| Hit ratio it needs | 90% | None |
| Passes | Yes | Yes |

```text
Cache path:    4,000 req/s x (1 - 0.90 hit ratio) = 400 req/s to the database
               400 / 1,000 = 40% utilization
Bigger DB:     4,000 / 5,000 = 80% utilization
Hit ratio 50%: 4,000 x 0.50 = 2,000 req/s / 1,000 = 200%, so the database drops requests
```

Both designs leave headroom, so both can pass the latency and error targets. Neither has a USD/mo figure yet: take each part's price from cogore.com/numbers and add the prices yourself.

The cache path costs the database plus the cache, and the bigger-database path costs the larger database alone. Compare each sum with the level's cap, and leave out any price you didn't read there.

The cache path wins when reads repeat. In a URL shortener, a small set of popular links takes most of the redirects, which makes the [URL shortener challenge](https://cogore.com/c/url-shortener) a cache-heavy design to try.

If reads rarely repeat, the hit ratio falls, the database sees the traffic, and the cheap design fails at 200% utilization.

The bigger database is simpler. It has no hit ratio to depend on, no stale copies and one fewer part to connect. It usually costs more, and at 80% utilization it runs hot if load grows.

When both designs pass, the one with the lower sum of part prices earns more stars. After a pass, ask what you can remove, then rerun.

- Cache + database fits read-heavy traffic with repeated keys and a tight USD/mo cap.

- A bigger database fits reads that rarely repeat, or a cap loose enough that fewer parts matter more than the sum of prices.

## What can a system design simulator teach for interviews, and what can't it?

A system design simulator for interviews can teach capacity, failure and cost reasoning against measurable targets, and it leaves the conversation around them to you.

Cogore runs your board at a stated load, such as 2,000 req/s, and reports latency, errors and cost against the level's targets. Because each run repeats exactly, you can add a cache or remove a server, rerun the board and compare the two results. Your edit is the only difference between them.

Some parts of an interview have no simulator equivalent:

- Explaining a trade-off aloud, in your own words, to a listener.
- Asking clarifying questions of another person and adjusting to the answers.
- Answering follow-ups you didn't see coming.

Cogore is a [free, open source (MIT)](https://cogore.com/open-source) system design game. It shows no ads.

Cogore is not a course or a mock-interview service, and it does no free-form grading: a level checks measurable targets on a simulated board.

It deploys no real infrastructure and doesn't simulate any cloud provider. Its parts and prices come from its own published numbers.

Use a system design simulator for interviews for the arithmetic you'd otherwise wave away. Then practice the explaining with a person who can interrupt you.

## Frequently asked questions

### Is a system design simulator enough to prepare for an interview?

A simulator covers one part of preparation. It checks load, failure and cost reasoning against measurable targets, but it doesn't replace explaining trade-offs aloud, clarifying requirements with another person or answering follow-up questions. Check your numbers there, then practice the spoken part separately.

### Does the same design always give the same result?

Yes. [Cogore's simulation](https://cogore.com/about) is deterministic, so the same design always gets the same result. If an outcome changes, your design changed.

### Do I need an account or a download to practice?

You need neither. As [Cogore's home page](https://cogore.com/) says, play starts with no account and no download, and pages that you have opened work offline.

### Where do the latency and cost numbers come from?

Check each figure against cogore.com/numbers before you rely on it.

### Which level should I start with?

Start with [level 1, Overloaded database](https://cogore.com/play/signal-01), where 2,000 req/s reach a database that answers 1,000. Fixing it teaches the first piece of capacity math.

## Your next steps: one level today, one challenge this week

Today, play [level 1 of the system design simulator for interviews](https://cogore.com/play/signal-01). Fix the overload, then look for a cheaper design that still passes.

This week, pick one chapter of the core path or one [challenge](https://cogore.com/challenges). Before you press run, write the capacity math by hand:

```text
2,000 req/s load / 1,000 req/s capacity = 2.0x overload
```

Say each trade-off aloud as you build. The simulator checks your numbers, and it can't hear you.

## Sources

[About Cogore](https://cogore.com/about) · [Cogore: learn system design by playing](https://cogore.com/) · [System design level map](https://cogore.com/map) · [System design challenges | Cogore](https://cogore.com/challenges) · [Play level 1: Overloaded database](https://cogore.com/play/signal-01) · [Timeouts, retries, and backoff with jitter](https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/) · [Idempotent requests | Stripe API Reference](https://docs.stripe.com/api/idempotent_requests) · [Cogore: learn system design by playing](https://cogore.com/open-source). Every other source is linked where the article cites it.
