---
description: What is the system design circuit breaker pattern? A wrapper on one dependency that fails fast when failures or slow calls pass a threshold. Get the settings.
faq:
  - answer: You do not always need a breaker when you have timeouts. A timeout caps how long one call waits and a bulkhead caps how many wait at once. If that pair keeps latency and errors inside targets while the dependency is down, a breaker adds state and tuning for little gain. Add one when that pair fails.
    question: Do I need a circuit breaker if I already have timeouts?
  - answer: "A retry repeats a failed call and hopes it works, while a breaker stops calls that will probably fail. The Azure Architecture Center says the Circuit Breaker pattern \"prevents an application from performing an operation that is likely to fail.\""
    question: What is the difference between a circuit breaker and a retry?
  - answer: "Hystrix is in maintenance mode, and Resilience4j is a current library. Hystrix's README says it \"is no longer in active development, and is currently in maintenance mode.\" Resilience4j's documentation describes a breaker built as a finite state machine with CLOSED, OPEN and HALF_OPEN states."
    question: Is Hystrix still maintained, and what replaces it?
  - answer: "Half-open is the trial state after the open wait ends. Azure's description is that \"A limited number of requests from the application are allowed to pass through and invoke the operation.\" If those probes succeed, the breaker closes. If they fail, it opens again."
    question: What does half-open mean in a circuit breaker?
  - answer: "A mesh breaker runs in the proxy and caps load on an upstream cluster, so the app needs no code. Envoy's documented limit on cluster connections is one example. A library breaker runs inside the process and reacts to failure and slow-call rates for one dependency."
    question: How is a service mesh breaker different from a library breaker?
image: /blog/system-design-circuit-breaker-pattern/featured-6ad1b1ff8e36.webp
image_alt: "Illustration for System design circuit breaker pattern: Settings"
publishDate: "2026-11-21"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/system-design-circuit-breaker-pattern#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q211058\",\"@type\":\"Thing\",\"description\":\"automatically operated electrical switch designed to protect an electrical circuit from damage caused by excess current from an overload or short circuit\",\"name\":\"Circuit breaker\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Circuit_breaker\",\"https://www.wikidata.org/wiki/Q211058\",\"https://www.google.com/search?kgmid=/m/01j7v8\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q11189\",\"@type\":\"Thing\",\"description\":\"computer server that makes and receives requests on behalf of a user\",\"name\":\"Proxy server\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Proxy_server\",\"https://www.wikidata.org/wiki/Q11189\",\"https://www.google.com/search?kgmid=/m/0kjbp\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-21\",\"description\":\"What is the system design circuit breaker pattern? A wrapper on one dependency that fails fast when failures or slow calls pass a threshold. Get the settings.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"You do not always need a breaker when you have timeouts. A timeout caps how long one call waits and a bulkhead caps how many wait at once. If that pair keeps latency and errors inside targets while the dependency is down, a breaker adds state and tuning for little gain. Add one when that pair fails.\"},\"name\":\"Do I need a circuit breaker if I already have timeouts?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A retry repeats a failed call and hopes it works, while a breaker stops calls that will probably fail. The Azure Architecture Center says the Circuit Breaker pattern \\\"prevents an application from performing an operation that is likely to fail.\\\"\"},\"name\":\"What is the difference between a circuit breaker and a retry?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Hystrix is in maintenance mode, and Resilience4j is a current library. Hystrix's README says it \\\"is no longer in active development, and is currently in maintenance mode.\\\" Resilience4j's documentation describes a breaker built as a finite state machine with CLOSED, OPEN and HALF_OPEN states.\"},\"name\":\"Is Hystrix still maintained, and what replaces it?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Half-open is the trial state after the open wait ends. Azure's description is that \\\"A limited number of requests from the application are allowed to pass through and invoke the operation.\\\" If those probes succeed, the breaker closes. If they fail, it opens again.\"},\"name\":\"What does half-open mean in a circuit breaker?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A mesh breaker runs in the proxy and caps load on an upstream cluster, so the app needs no code. Envoy's documented limit on cluster connections is one example. A library breaker runs inside the process and reacts to failure and slow-call rates for one dependency.\"},\"name\":\"How is a service mesh breaker different from a library breaker?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q907311\",\"@type\":\"Thing\",\"description\":\"American subscription video on-demand over-the-top streaming service\",\"name\":\"Netflix\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Netflix\",\"https://www.wikidata.org/wiki/Q907311\",\"https://www.google.com/search?kgmid=/g/11csq95ph6\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q592860\",\"@type\":\"Thing\",\"description\":\"type of error-detection protocol at the data link layer, and transport layer for TCP\",\"name\":\"Sliding window protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Sliding_window_protocol\",\"https://www.wikidata.org/wiki/Q592860\",\"https://www.google.com/search?kgmid=/m/02x6h0s\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q176452\",\"@type\":\"Thing\",\"description\":\"mathematical model of computation; abstract machine that can be in exactly one of a finite number of states at any given time\",\"name\":\"Finite-state machine\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Finite-state_machine\",\"https://www.wikidata.org/wiki/Q176452\",\"https://www.google.com/search?kgmid=/m/02ykc\"]}],\"name\":\"System design circuit breaker pattern: Settings\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/rdUTL9sLM9QN41Deozj3Td0UlcIp1mrL.webp\"},\"url\":\"https://cogore.com/blog/system-design-circuit-breaker-pattern\"},{\"@id\":\"https://cogore.com/blog/system-design-circuit-breaker-pattern#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q211058\"},{\"@id\":\"https://www.wikidata.org/wiki/Q11189\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Netflix/Hystrix README\",\"url\":\"https://github.com/Netflix/Hystrix\"},{\"@type\":\"CreativeWork\",\"name\":\"Circuit Breaker pattern, Azure Architecture Center\",\"url\":\"https://learn.microsoft.com/en-us/azure/architecture/patterns/circuit-breaker\"},{\"@type\":\"CreativeWork\",\"name\":\"Resilience4j CircuitBreaker\",\"url\":\"https://resilience4j.readme.io/docs/circuitbreaker\"},{\"@type\":\"CreativeWork\",\"name\":\"Envoy documentation: Circuit breaking\",\"url\":\"https://www.envoyproxy.io/docs/envoy/latest/intro/arch_overview/upstream/circuit_breaking\"},{\"@type\":\"CreativeWork\",\"name\":\"Envoy documentation: Outlier detection\",\"url\":\"https://www.envoyproxy.io/docs/envoy/latest/intro/arch_overview/upstream/outlier\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-21\",\"description\":\"What is the system design circuit breaker pattern? A wrapper on one dependency that fails fast when failures or slow calls pass a threshold. Get the settings.\",\"headline\":\"System design circuit breaker pattern: Settings\",\"image\":\"https://api.birchseek.com/m/rdUTL9sLM9QN41Deozj3Td0UlcIp1mrL.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/system-design-circuit-breaker-pattern#webpage\"},\"keywords\":[\"system design circuit breaker pattern\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/system-design-circuit-breaker-pattern#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q907311\"},{\"@id\":\"https://www.wikidata.org/wiki/Q592860\"},{\"@id\":\"https://www.wikidata.org/wiki/Q176452\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":3053},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - circuit breaker
  - system design
  - resilience
  - timeouts and retries
  - bulkhead
  - resilience4j
title: "System design circuit breaker pattern: Settings"
updatedDate: "2026-12-27"
---

**The system design circuit breaker pattern wraps calls to one dependency, watches the failure rate and slow-call rate, and opens to fail fast when either rate crosses a threshold. After a wait, it lets a few probe calls through and closes again if they succeed. Because an open breaker returns errors on purpose, skip it when a timeout plus a bulkhead already meets your targets.**

When a payment provider starts answering slowly, every checkout request holds a thread while it waits. The caller's pool fills, and cart and search slow down too, even though their own code is healthy. The system design circuit breaker pattern exists for this failure.

After reading, you'll be able to draw the states, pick starting settings, choose what the caller returns while the breaker is open, and judge when a cheaper design is enough.

> **Key Takeaways**
> - In-flight calls equal request rate times latency (Little's law), so a tenfold latency rise needs tenfold more pool slots.
> - Put the breaker above retries, so retries stop once a dependency is clearly down.
> - Limit half-open probes per instance: 50 instances at the default 10 probes send 500 calls at once.
> - For new code, note that [Hystrix is in maintenance mode](https://github.com/Netflix/Hystrix), and its README names resilience4j as an open, active project.

## How does a slow dependency take down a healthy service?

A slow dependency takes down a healthy service by holding its threads: each call to the slow part keeps a pool slot busy for longer, and a fixed pool runs out of slots.

![Illustration for How does a slow dependency take down a healthy service?](/blog/system-design-circuit-breaker-pattern/image-1-ca62a5b076d5.webp)

Little's law gives the arithmetic. Concurrency equals arrival rate times time in system, so the calls in flight equal the request rate multiplied by the latency.

Assume a checkout service sends 200 req/s to a payment provider, and one shared pool of 100 threads serves checkout, cart and search. Those calls occupy 200 x latency threads at any moment.

If the provider's latency rises tenfold, the calls in flight rise tenfold. Once 200 x latency passes 100, the pool is full and every new request waits in a queue.

Cart and search don't call the provider. Yet their requests wait in the same queue. Their latency climbs and they time out, even though their own code and data are fine.

An open [circuit breaker](https://cogore.com/learn/circuit-breaker) changes the product in that formula. Once it opens, calls to the provider fail immediately, so time in system for those calls drops toward zero. The slots free at once, and cart and search get their threads back.

The price? Checkout calls now return errors on purpose. To work the formula with real figures, take latency and throughput from Cogore's published [latency ladder and throughput numbers](https://cogore.com/numbers).

## What is the system design circuit breaker pattern?

The circuit breaker pattern is a wrapper around calls to one dependency that tracks recent failures and slow calls. When the rate crosses a threshold, the breaker opens and fails calls immediately. After a wait, it lets a few probe calls through, and closes again if they succeed.

The breaker is an object around the call. It watches each result for failures.

The breaker is always in one of three states:

| State | What the caller does | What the breaker counts |
|---|---|---|
| Closed | Calls the dependency as normal | Failures and slow calls in a sliding window |
| Open | Fails fast, or returns a cached or default answer | Nothing, only a wait timer |
| Half-open | Sends a few probe calls, fails the rest fast | Probe successes and failures |

The [Azure Architecture Center's Circuit Breaker page](https://learn.microsoft.com/en-us/azure/architecture/patterns/circuit-breaker) uses the same three names. It says that in the half-open state "A limited number of requests from the application are allowed to pass through and invoke the operation."

Four transitions move the breaker between states:

```text
closed ----------> open        failure or slow-call rate over the threshold
open ------------> half-open   wait time has elapsed
half-open -------> closed      probe calls succeed
half-open -------> open        probe calls fail (the wait timer restarts)
```

In the system design circuit breaker pattern, each breaker keeps its state per dependency, so one slow payment provider doesn't trip calls to your search service. Each caller instance usually holds its own copy. A mesh or sidecar can hold it instead, with the same states.

To watch the three states on a board you can run, open Cogore's [circuit breaker concept page](https://cogore.com/learn/circuit-breaker).

## Which settings should the system design circuit breaker pattern start with?

Start with the defaults in the [Resilience4j CircuitBreaker documentation](https://resilience4j.readme.io/docs/circuitbreaker), then tune each one against the cost of tripping too early or too late.

| Setting | Resilience4j default | Too low (trips early) | Too high (trips late) |
| --- | --- | --- | --- |
| failureRateThreshold | 50% | False opens on a brief error burst | Pool fills before the breaker reacts |
| slowCallRateThreshold | 100% | Normal latency spikes open it | Slow calls alone rarely open it |
| slowCallDurationThreshold | 60,000 ms | Healthy calls count as slow | Slow calls hold threads for a minute |
| slidingWindowType, slidingWindowSize | COUNT_BASED, 100 calls | One bad call swings the rate | Old data hides a fresh outage |
| waitDurationInOpenState | 60,000 ms | Probes hit a service still down | Errors served on purpose after recovery |
| permittedNumberOfCallsInHalfOpenState | 10 calls | One unlucky probe reopens it | A probe crowd lands on a weak service |

The page says the breaker "uses a sliding window to store and aggregate the outcome of calls", so it trips on a rate over a window, not only on consecutive failures. A dependency that fails 6 calls in every 10 never produces a long failure streak, yet its 60% failure rate is above a 50% threshold.

The documented defaults are 50 for failureRateThreshold and 100 for slowCallRateThreshold. The default slowCallDurationThreshold is 60,000 ms, far above most timeouts, so set it near your own latency target.

The documented window default is COUNT_BASED with a size of 100. At 50 req/s, 100 calls fill the window in 100 / 50 = 2 s. At 2 req/s, the same window holds 50 s of history.

A time-based window covers a fixed span of seconds, so request rate doesn't change how fresh its data is. Pick a count-based window for steady traffic, where N calls span a known number of seconds. Pick a time-based window for bursty or low-rate traffic, where a call count would span minutes.

Resilience4j documents a 60,000 ms wait in the open state and 10 permitted calls in the half-open state. Ten probes keep the burst on a recovering service small. A larger count lets more callers load it before it has caught up.

## What happens when every caller probes a recovering service at once?

When every caller probes a recovering service at once, the probes add up to a burst that the service may not survive. Each caller instance keeps its own breaker, so after the same open wait, many instances enter half-open at about the same time.

[Resilience4j's documented default](https://resilience4j.readme.io/docs/circuitbreaker) allows 10 half-open calls per breaker. Assume 50 caller instances:

```text
Assumption: 50 caller instances, one breaker each
Default probes per instance: 10
50 x 10 = 500 probe calls in one burst

2 probes per instance: 50 x 2 = 100 calls
1 probe per instance:  50 x 1 = 50 calls
```

A service that has barely recovered gets 500 calls instead of 50. Fewer probes shrink that burst by 5x to 10x.

A lower count has a cost. With 1 probe, a single failure is a 100% failure rate, and the breaker reopens for another full wait. Recovery gets slower on average and noisier.

The [Azure Architecture Center](https://learn.microsoft.com/en-us/azure/architecture/patterns/circuit-breaker) says to configure a breaker "to match the likely recovery pattern of the operation it's protecting." Giving each instance a slightly different open wait, for example with random jitter, spreads the probes over time. Test that option on a board before you rely on it.

## What should the caller do while the breaker is open?

While a breaker is open, the caller should return one of four planned responses to each rejected call, and each response pays a different cost for the pool slot it frees.

Every option starts the same way. The open breaker rejects the call immediately, so the thread goes back to the pool without waiting on a timeout. The fallback decides what the user sees afterward.

1. Fast-fail with a clear error. Return an explicit "dependency unavailable" error that names the failing part and says whether a retry makes sense. The cost is an error on purpose. It fits when there's no correct answer without the dependency, such as authorizing a card.

2. Return a cached or stale response. Serve the last good answer from a cache, even past its normal expiry. The cost is staleness, plus a cache that keeps entries longer than the usual TTL. It fits read-heavy data that changes slowly, such as a product description.

3. Return a default value. Send a fixed, safe answer, such as an empty list. The cost is wrong data shown as right: a default price is dangerous, while an empty "related items" list is harmless. It fits when a neutral value is also a true one.

4. Take a degraded path. Skip the recommendations panel and render the page without it, or accept the payment and queue it for later. The cost is extra state (a queue, storage and a replay job), and queued work must be idempotent because replay after recovery can run the same payment twice. Cogore's [payments platform challenge](https://cogore.com/c/stripe-payments) covers charging exactly once with idempotency keys.

The fallback mustn't call the failing dependency, or it just moves the wait somewhere else. Tag each fallback response so dashboards can tell it from a normal answer and show how long the breaker stayed open.

## How do circuit breakers work with timeouts, retries and bulkheads?

A circuit breaker is one layer in a stack with timeouts, retries, bulkheads and load shedding, and each layer limits a different thing.

1. A timeout caps one call. A call counts as slow only if it runs past the slow-call threshold, so set the timeout above that threshold. A timeout below it turns slow calls into plain failures.

2. A retry with backoff repeats a failed call, which multiplies load. Put the breaker above it so retries stop once the dependency is clearly down. Backoff with jitter spreads out the retries that remain.

3. A bulkhead caps concurrent calls per dependency. A slow dependency fills only its own slots, and the rest of the pool keeps serving.
4. The circuit breaker fails calls at once when the failure rate or slow-call rate crosses its threshold, then probes for recovery.

5. Load shedding is the dependency's own defense. Once the service is full, it drops work at its edge instead of queueing it.

| Layer | What it limits | Failure mode when missing |
| --- | --- | --- |
| Timeout | Time per call | One hung call holds a slot indefinitely |
| Retry with backoff and jitter | Attempt timing | Retries arrive in synchronized waves |
| Bulkhead | Concurrent calls per dependency | One slow dependency drains the whole pool |
| Circuit breaker | Calls sent to a failing dependency | Retries keep hitting a service that needs quiet |
| Load shedding | Work the dependency accepts | The dependency queues work it can't finish |

Retries show why the breaker sits above them. Assume a caller sends 800 req/s to a payment service, each request makes up to 3 attempts, and the service can answer 1,000 req/s after a restart.

```text
assumed: 800 req/s x 3 attempts = 2,400 req/s offered
assumed: recovery capacity      = 1,000 req/s
2,400 / 1,000 = 2.4x capacity
```

While the service fails, every request spends all 3 attempts. The service receives 2.4 times what it can answer, so it never catches up.

An open breaker rejects those calls inside the caller, so the dependency sees only the half-open probes. Backoff with jitter then spreads the retries that pass through, so they don't land in one burst.

A cheaper design can pass without a breaker. If a timeout and a bulkhead hold errors and latency inside your targets, skip the extra state and tuning. Add the breaker when retries still push the dependency past its capacity.

You can break and fix this stack on a board. The Guard world on the [system design level map](https://cogore.com/map) covers timeouts, retries, breakers and recovery. Each of the other layers also has a page in the [system design concept index](https://cogore.com/learn).

## Where does the system design circuit breaker pattern sit, and when can you skip it?

A circuit breaker sits per dependency inside each caller, and you can skip it when a timeout plus a bulkhead already meets your targets.

| | Per-call breaker (caller) | Mesh or sidecar (Envoy) | Timeout plus bulkhead |
| --- | --- | --- | --- |
| What it counts | Failures and slow calls | Connections, pending requests, ejected hosts | Time per call, slots per dependency |
| Where state lives | Each caller instance | Each proxy | Each caller instance |
| Rejects on purpose | Yes, while open | Yes, past the limits | Yes, when slots are full |
| Tuning per dependency | Threshold, window, wait, probes | Limits and ejection rules | Two numbers |

The system design circuit breaker pattern uses one breaker per dependency, so failing payments leave search calls closed. State is local, so ten caller instances hold ten breakers that can disagree. One is open while its neighbor is still closed and still waiting on slow calls.

A mesh moves the limit into the proxy. [Envoy's circuit breaking page](https://www.envoyproxy.io/docs/envoy/latest/intro/arch_overview/upstream/circuit_breaking) says: "It's nearly always better to fail quickly and apply back pressure downstream as soon as possible."

[Envoy's outlier detection page](https://www.envoyproxy.io/docs/envoy/latest/intro/arch_overview/upstream/outlier) describes "removing them from the healthy load balancing set" for hosts that perform unlike the others. That ejects a whole host, while a library breaker counts failures per call for one dependency.

Each breaker costs state, tuning and metrics. It keeps a sliding window, a state and a timer, and it needs state and rejection metrics on a dashboard. Every dependency has its own latency and failure profile, so each gets its own thresholds.

The error budget decides whether that cost pays off. Suppose a service allows a 1% error rate. An open breaker with no fallback rejects every call until the wait ends, so it spends that budget at once.

Check three targets before you add one: error rate, latency and cost. If a timeout and a bulkhead keep the pool from filling and those targets pass, skip the breaker. It's cheaper, and a cheaper design that passes earns more stars.

The [Azure Architecture Center](https://learn.microsoft.com/en-us/azure/architecture/patterns/circuit-breaker) also names two cases to avoid. It adds: "Don't use this pattern as a substitute for handling exceptions in the business logic of your applications."

Each option fits a different case:

- A per-call breaker fits one remote dependency that fails or slows in bursts and has a fallback.
- A mesh or sidecar fits many services that need the same connection limits and host ejection without code changes.
- A timeout plus bulkhead fits a dependency whose slowness the pool limit already contains within your error budget.

## Frequently asked questions

### Do I need a circuit breaker if I already have timeouts?

Not always. A timeout caps how long one call waits, and a bulkhead caps how many calls can wait at once. If that pair keeps the caller inside its latency and error targets while the dependency is down, you can skip the breaker.

### What is the difference between a circuit breaker and a retry?

A retry repeats a failed call, while a breaker stops calls that will probably fail. The [Azure Architecture Center](https://learn.microsoft.com/en-us/azure/architecture/patterns/circuit-breaker) says the Circuit Breaker pattern "prevents an application from performing an operation that is likely to fail."

### Is Hystrix still maintained, and what replaces it?

The [Hystrix README](https://github.com/Netflix/Hystrix) says "Hystrix is no longer in active development, and is currently in maintenance mode", and names 1.5.18 as the version that is "stable enough to meet the needs of Netflix for existing applications". Its stated reason is a shift toward "more adaptive implementations that react to an application's real time performance rather than pre-configured settings". Resilience4j is a current library, and [its documentation](https://resilience4j.readme.io/docs/circuitbreaker) describes a breaker built as a finite state machine with CLOSED, OPEN and HALF_OPEN states.

### What does half-open mean in a circuit breaker?

Half-open is the trial state after the open wait ends, when the breaker lets a limited number of probe calls through. If those probes succeed, the breaker closes. If they fail, it opens again and the wait timer restarts.

### How is a service mesh breaker different from a library breaker?

A mesh breaker runs in the proxy and caps load on an upstream cluster, so the app needs no code. [Envoy's documented limit](https://www.envoyproxy.io/docs/envoy/latest/intro/arch_overview/upstream/circuit_breaking) on cluster connections is one example. A library breaker runs inside the process and reacts to failure and slow-call rates for one dependency.

## What to do next with the circuit breaker pattern

Pick one dependency in your own system and work through the system design circuit breaker pattern in three passes.

- In 10 minutes, draw the three states (closed, open, half-open) and the four transitions from memory. Label the event that triggers each arrow.
- In an hour, write the in-flight arithmetic for your slowest dependency: request rate times latency, set against pool size. If a timeout plus a bulkhead already keeps you inside your targets, leave the breaker out for now.
- This week, pick the open-state response (fast-fail, cached value, default or degraded path). Take the start settings from your library's documentation, then tune them against your error budget.

Then break a system on purpose. [Play the first level](https://cogore.com/play/signal-01), change one part and run it again.

## Sources

[Netflix/Hystrix README](https://github.com/Netflix/Hystrix) · [Circuit Breaker pattern, Azure Architecture Center](https://learn.microsoft.com/en-us/azure/architecture/patterns/circuit-breaker) · [Resilience4j CircuitBreaker](https://resilience4j.readme.io/docs/circuitbreaker) · [Envoy documentation: Circuit breaking](https://www.envoyproxy.io/docs/envoy/latest/intro/arch_overview/upstream/circuit_breaking) · [Envoy documentation: Outlier detection](https://www.envoyproxy.io/docs/envoy/latest/intro/arch_overview/upstream/outlier)

Facts checked on 18 November 2026 against 5 sources.
