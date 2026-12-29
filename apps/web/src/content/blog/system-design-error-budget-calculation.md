---
description: "How do you do a system design error budget calculation? Use (1 - SLO) x window: 99.9% over 30 days leaves 43.2 minutes. Learn burn rate and design limits."
faq:
  - answer: "Burn rate is the observed error rate divided by the allowed error rate (1 minus the SLO). A rate of 1 spends the budget exactly over the window, and anything above 1 spends it faster than the SLO allows. Divide the window by the burn rate: 720 hours divided by 14.4 is 50 hours."
    question: What is burn rate, and how do I convert it to time to exhaustion?
  - answer: A 99.99% SLO allows 4.32 minutes of error budget in 30 days. The window holds 43,200 minutes, and 43,200 x 0.0001 = 4.32, or 1 failed request in 10,000. Thirty days is a common window length, and this calculation assumes it.
    question: How many minutes does a 99.99% SLO allow in 30 days?
  - answer: "Your SLO should be stricter because the SLA is the contract, so the SLO is the earlier warning. Google's SRE team defines an SLA as \"an explicit or implicit contract with your users that includes consequences of meeting (or missing) the SLOs they contain.\" A tighter internal SLO gives you room to respond before users are actually affected."
    question: Why should my SLO be stricter than my SLA?
  - answer: Whether they count is a policy decision, so write it into your error budget policy before an incident forces the argument. Decide whether maintenance windows are excluded, and whether you count each attempt or the final outcome the user sees.
    question: Do planned maintenance and retried requests count against the error budget?
image: /blog/system-design-error-budget-calculation/featured-9fc779da2b3b.webp
image_alt: "Illustration for System design error budget calculation: Formulas"
publishDate: "2026-11-10"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/system-design-error-budget-calculation#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q3480069\",\"@type\":\"Thing\",\"description\":\"key element of a service-level agreement\",\"name\":\"Service-level objective\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Service-level_objective\",\"https://www.wikidata.org/wiki/Q3480069\",\"https://www.google.com/search?kgmid=/m/041jvf\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q24966397\",\"@type\":\"Thing\",\"description\":\"measure of service quality\",\"name\":\"Service level indicator\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Service_level_indicator\",\"https://www.wikidata.org/wiki/Q24966397\",\"https://www.google.com/search?kgmid=/g/11byzd4kj3\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-10\",\"description\":\"How do you do a system design error budget calculation? Use (1 - SLO) x window: 99.9% over 30 days leaves 43.2 minutes. Learn burn rate and design limits.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Burn rate is the observed error rate divided by the allowed error rate (1 minus the SLO). A rate of 1 spends the budget exactly over the window, and anything above 1 spends it faster than the SLO allows. Divide the window by the burn rate: 720 hours divided by 14.4 is 50 hours.\"},\"name\":\"What is burn rate, and how do I convert it to time to exhaustion?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A 99.99% SLO allows 4.32 minutes of error budget in 30 days. The window holds 43,200 minutes, and 43,200 x 0.0001 = 4.32, or 1 failed request in 10,000. Thirty days is a common window length, and this calculation assumes it.\"},\"name\":\"How many minutes does a 99.99% SLO allow in 30 days?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Your SLO should be stricter because the SLA is the contract, so the SLO is the earlier warning. Google's SRE team defines an SLA as \\\"an explicit or implicit contract with your users that includes consequences of meeting (or missing) the SLOs they contain.\\\" A tighter internal SLO gives you room to respond before users are actually affected.\"},\"name\":\"Why should my SLO be stricter than my SLA?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Whether they count is a policy decision, so write it into your error budget policy before an incident forces the argument. Decide whether maintenance windows are excluded, and whether you count each attempt or the final outcome the user sees.\"},\"name\":\"Do planned maintenance and retried requests count against the error budget?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q56351687\",\"@type\":\"Thing\",\"description\":\"discipline that incorporates aspects of software engineering and applies them to infrastructure and operations problems\",\"name\":\"Site reliability engineering\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Site_reliability_engineering\",\"https://www.wikidata.org/wiki/Q56351687\",\"https://www.google.com/search?kgmid=/g/11j0yhmpv1\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q95\",\"@type\":\"Organization\",\"description\":\"American multinational technology company, a subsidiary of Alphabet Inc.\",\"name\":\"Google\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Google\",\"https://www.wikidata.org/wiki/Q95\",\"https://www.google.com/search?kgmid=/m/045c7b\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1253369\",\"@type\":\"Thing\",\"description\":\"duration of an outage when a system is unavailable or unable to provide or perform its primary function\",\"name\":\"Downtime\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Downtime\",\"https://www.wikidata.org/wiki/Q1253369\",\"https://www.google.com/search?kgmid=/m/026nc4f\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q52534999\",\"@type\":\"Thing\",\"description\":\"event monitoring and alerting software\",\"name\":\"Prometheus\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Prometheus_(software)\",\"https://www.wikidata.org/wiki/Q52534999\",\"https://www.google.com/search?kgmid=/g/11h0b6gwth\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q869830\",\"@type\":\"Thing\",\"description\":\"official commitment between a service provider and a customer\",\"name\":\"Service-level agreement\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Service-level_agreement\",\"https://www.wikidata.org/wiki/Q869830\",\"https://www.google.com/search?kgmid=/m/03bhpr\"]}],\"name\":\"System design error budget calculation: Formulas\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/m5jZItZ5HMuNWNy8TlAXLv3bc9uDbZJx.webp\"},\"url\":\"https://cogore.com/blog/system-design-error-budget-calculation\"},{\"@id\":\"https://cogore.com/blog/system-design-error-budget-calculation#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q3480069\"},{\"@id\":\"https://www.wikidata.org/wiki/Q24966397\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Service Level Objectives, Site Reliability Engineering (Google)\",\"url\":\"https://sre.google/sre-book/service-level-objectives/\"},{\"@type\":\"CreativeWork\",\"name\":\"Embracing Risk, Site Reliability Engineering (Google)\",\"url\":\"https://sre.google/sre-book/embracing-risk/\"},{\"@type\":\"CreativeWork\",\"name\":\"Alerting on SLOs, The Site Reliability Workbook\",\"url\":\"https://sre.google/workbook/alerting-on-slos/\"},{\"@type\":\"CreativeWork\",\"name\":\"Query functions | Prometheus\",\"url\":\"https://prometheus.io/docs/prometheus/latest/querying/functions/\"},{\"@type\":\"CreativeWork\",\"name\":\"Availability - Reliability Pillar, AWS Well-Architected Framework\",\"url\":\"https://docs.aws.amazon.com/wellarchitected/latest/reliability-pillar/availability.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Implementing SLOs, The Site Reliability Workbook\",\"url\":\"https://sre.google/workbook/implementing-slos/\"},{\"@type\":\"CreativeWork\",\"name\":\"Example Error Budget Policy, The Site Reliability Workbook\",\"url\":\"https://sre.google/workbook/error-budget-policy/\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-10\",\"description\":\"How do you do a system design error budget calculation? Use (1 - SLO) x window: 99.9% over 30 days leaves 43.2 minutes. Learn burn rate and design limits.\",\"headline\":\"System design error budget calculation: Formulas\",\"image\":\"https://api.birchseek.com/m/m5jZItZ5HMuNWNy8TlAXLv3bc9uDbZJx.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/system-design-error-budget-calculation#webpage\"},\"keywords\":[\"system design error budget calculation\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/system-design-error-budget-calculation#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q56351687\"},{\"@id\":\"https://www.wikidata.org/wiki/Q95\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1253369\"},{\"@id\":\"https://www.wikidata.org/wiki/Q52534999\"},{\"@id\":\"https://www.wikidata.org/wiki/Q869830\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":3107},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - error budget
  - slo
  - burn rate
  - system design
  - reliability
  - sre
title: "System design error budget calculation: Formulas"
updatedDate: "2026-12-27"
---

**For a system design error budget calculation, use error budget = (1 - SLO) x window. A 99.9% SLO over 30 days (43,200 min) leaves 43,200 x 0.001 = 43.2 min, or 1 failed request in 1,000. Burn rate tells you how fast that budget is spent, and the request path decides which SLO is reachable.**

Your board is done: a load balancer, one service, one database. Now someone asks what SLO it can promise and how fast a bad hour burns it. You can run a system design error budget calculation before it ships, because the design sets the ceiling and the dashboard reports it.

You'll compute a budget in minutes and in requests, turn an incident into a burn rate and a time to exhaustion, set a policy, and check whether a target is reachable.

> **Key Takeaways**
> - Three serial parts at 99.9% each reach 0.997003, or about 129.5 min down per 30 days (43,200 min).
> - A database answering 1,000 of 2,000 req/s burns a 99.9% budget at rate 500 and empties it in 86.4 min.
> - Retries can't lift answers above 1,000 req/s. Three attempts per request offer that database up to 6,000 req/s.

## How does a system design error budget calculation work?

An error budget is the share of requests or time a service may fail while still meeting its SLO, equal to 1 minus the SLO target over a stated window. A 99.9% SLO over 30 days (43,200 minutes) leaves 43.2 minutes, or 0.1% of requests, as budget.

The [Google SRE chapter on risk](https://sre.google/sre-book/embracing-risk/) says "100% is probably never the right reliability target: not only is it impossible to achieve, it's typically more reliability than a service's users want or notice."

A target below 100% is a choice, and the gap is what you can spend. The same chapter says the error budget "provides a clear, objective metric that determines how unreliable the service is allowed to be within a single quarter."

1. Fix the window. Use 30 days = 43,200 min = 2,592,000 s. Mixing a 28-day or quarterly window with these figures is the usual way two budgets disagree.
2. Compute the budget share. Subtract the SLO from 100%. A 99.9% SLO leaves 0.1%.
3. Convert to time. Multiply the share by the window in minutes.
4. Convert to requests. Multiply the share by the request rate and the window in seconds. At 1,000 req/s, the window carries 2,592,000,000 requests.

```text
budget share    = 1 - SLO
budget minutes  = (1 - SLO) x 43,200 min
failed requests = (1 - SLO) x req/s x 2,592,000 s

99.9%: 0.001 x 43,200 = 43.2 min
99.9%: 0.001 x 1,000 x 2,592,000 = 2,592,000 failed requests
```

| SLO | Budget share | Minutes per 30 days | Failed requests at 1,000 req/s |
|---|---|---|---|
| 99% | 1% | 432 | 25,920,000 |
| 99.9% | 0.1% | 43.2 | 2,592,000 |
| 99.95% | 0.05% | 21.6 | 1,296,000 |
| 99.99% | 0.01% | 4.32 | 259,200 |

The time form and the request form agree only when traffic is steady. An outage at the daily peak burns more requests per minute than the same outage at 04:00.

An SLO is an internal target. Google's [SRE chapter on service level objectives](https://sre.google/sre-book/service-level-objectives/) defines SLAs as "an explicit or implicit contract with your users that includes consequences of meeting (or missing) the SLOs they contain."

A team sets its SLO tighter than any SLA it signs, so the budget runs out and people react before contractual consequences apply. A tighter internal SLO gives you room to respond before users are actually affected.

## How do you set an error budget for a latency SLO?

You set an error budget for a latency SLO by turning the threshold into a count of slow requests, so the same budget math as availability applies. For example, the SLO is 99.9% of requests under 200 ms, and the budget is the 0.1% that may take longer.

First, state the SLO as a share of requests. A p99 under 200 ms target means 99% of requests must finish within 200 ms. The budget is the other 1%.

Next, fix the load and the window, then count. Write both down, or the numbers will conflict later.

```text
1,000 req/s x 86,400 s x 30 days = 2,592,000,000 requests
budget = 2,592,000,000 x 0.01   = 25,920,000 slow requests
```

Measure the SLI as good requests divided by total requests, where good means faster than 200 ms. Compute it from histogram bucket counts, swapping in your own metric name:

```text
sum(rate(http_request_duration_seconds_bucket{le="0.2"}[1h]))
/
sum(rate(http_request_duration_seconds_count[1h]))
```

Don't average p99 values over time. An average of percentiles gives a quiet minute the same weight as a busy one, and it can't be turned back into a request count. A ratio of counts can.

Convert a bad hour into a burn rate. If 5% of requests exceed 200 ms, burn rate = 5% / 1% = 5. At that rate the budget lasts 30 days / 5 = 6 days.

Check it in requests: 5% of 1,000 req/s is 50 slow requests/s, and 25,920,000 / 50 = 518,400 s, which is 6 days.

Count timeouts as bad in both SLOs. A request that times out is an error for the availability SLO and slower than 200 ms for the latency SLO, so one failure spends two budgets. Retries add more requests on top of that.

A tight threshold spends budget on the slow tail. If the burn comes from a few slow paths, a cache or a faster path for them costs less than loosening the target. Raising the threshold to 500 ms shrinks the slow share, but users feel the difference.

Success looks like a dashboard that shows slow requests spent out of 25,920,000 and a burn rate you can read in one number.

## How do you calculate burn rate and time to exhaustion?

Burn rate is the observed error rate divided by the allowed error rate (1 minus the SLO), and it converts directly into time to exhaustion and percent of budget consumed. The [Google SRE Workbook](https://sre.google/workbook/alerting-on-slos/) defines it as how fast, relative to the SLO, a service consumes its error budget.

Take a 30-day period (720 h) and a 99.9% SLO.

1. Find the allowed error rate. Compute 1 - 0.999 = 0.001, or 0.1% of requests.
2. Divide the observed rate by it. If 1.44% of requests fail, the burn rate is 1.44% / 0.1% = 14.4.
3. Convert to time to exhaustion. Time to exhaustion = SLO period / burn rate, so 720 h / 14.4 = 50 h.
4. Convert to percent of budget consumed. Percent consumed = burn rate x alert window / SLO period, so one hour at 14.4 gives 14.4 x 1 h / 720 h = 2%.

The reference point: a rate of 1 spends the budget exactly over the window, and anything above 1 spends it faster than the SLO allows.

Pair each long window with a short one at the same burn rate. Multi-window, multi-burn-rate alerting comes from Google's SRE guidance on alerting on SLOs.

The workbook recommends these three pairings, and its guideline is to make the short window 1/12 of the long window:

| Burn rate | Long window | Short window | Budget consumed | Action |
|---|---|---|---|---|
| 14.4 | 1 hour | 5 minutes | 2% | Page |
| 6 | 6 hours | 30 minutes | 5% | Page |
| 1 | 3 days | 6 hours | 10% | Ticket |

Check the arithmetic: 6 x 6 h / 720 h = 5%, and 1 x 72 h / 720 h = 10%. The alert fires only while the problem is both large (long window) and still happening (short window).

A single short window flaps, because a 5-minute blip crosses the threshold and clears. A single long window pages late, because a 1-hour average stays high for a long time after the fault is fixed.

### Worked example: the first row as a Prometheus rule

The 14.4 row at a 99.9% SLO fires when the error ratio exceeds 14.4 x 0.001 = 1.44%, over both 1 h and 5 m.

[Prometheus's `rate()`](https://prometheus.io/docs/prometheus/latest/querying/functions/) returns a per-second average rate of increase over a range, and [the `and` operator](https://prometheus.io/docs/prometheus/latest/querying/operators/) keeps only series present on both sides. Both sides use `sum()`, so their label sets match. Swap in your own metric name and labels.

```yaml
- alert: ErrorBudgetFastBurn
  expr: |
    (
      sum(rate(http_requests_total{job="myjob", code=~"5.."}[1h]))
      / sum(rate(http_requests_total{job="myjob"}[1h]))
      > (14.4 * 0.001)
    )
    and
    (
      sum(rate(http_requests_total{job="myjob", code=~"5.."}[5m]))
      / sum(rate(http_requests_total{job="myjob"}[5m]))
      > (14.4 * 0.001)
    )
  labels:
    severity: page
```

A 100% outage pages within minutes of crossing the threshold and clears about 5 minutes after recovery. A 3-minute blip that the 1-hour ratio absorbs never pages.

## How does the request path limit a system design error budget calculation?

The parts on the request path set the highest availability a design can reach, so you can check an SLO before the design ships. The [AWS Well-Architected Reliability Pillar](https://docs.aws.amazon.com/wellarchitected/latest/reliability-pillar/availability.html) states the starting rule: "Many systems have hard dependencies on other systems, where an outage in a dependent system directly translates to an outage of the invoking system."

Serial hard dependencies multiply. Assume three serial parts at 99.9% each. Then 0.999 x 0.999 x 0.999 = 0.997, or 99.7%, which is about 129.5 min down per 30 days.

A 99.9% SLO allows 43.2 min, so this design can't reach it. Each part would need the cube root of 0.999, about 99.967%. Split the budget the same way: 43.2 min across three serial parts is 14.4 min each.

Redundant parts in parallel raise availability. A pair of replicas at A = 99.9% gives 1 - (1 - A)^2 = 1 - 0.001 x 0.001 = 99.9999%. That holds only if failures are independent.

Two replicas in one zone share a failure domain. Failover time counts as downtime, and both replicas often write to one shared database that stays a serial part.

| | Serial (3 parts) | One part doubled | All 3 parts doubled |
| --- | --- | --- | --- |
| Availability | 99.7% | 99.8% | 99.9997% |
| Minutes down per 30 days (43,200 min) | 129.5 | 86.4 | 0.13 |
| Replicas run | 3 | 4 | 6 |
| Meets a 99.9% SLO (43.2 min) | No | No | Yes |

With equal parts, doubling one leaves 86.4 min, still over budget. Replicate the weakest part first, or cut a hard dependency so one factor leaves the path, then keep the cheaper design that still meets the SLO.

Each shape fits a different target:

- Serial suits a 99.5% target or lower, or a prototype.
- Doubling one part suits a design where that part is clearly weaker than the rest.
- Doubling all parts suits a 99.9% target with equal parts and independent failure domains.

Higher targets need more replicas or regions, and the [concept pages on replication](https://cogore.com/learn) show what each adds. Rebuild each variant in the [sandbox](https://cogore.com/sandbox) and compare the error rates.

## What does a saturated database do to a 99.9% error budget?

A database that answers half the traffic it receives burns a 99.9% error budget 500 times faster than the SLO allows, and it empties a 30-day budget in 86.4 minutes.

The model is simplified, with assumed figures: 2,000 req/s reach a database that answers 1,000 req/s, traffic stays steady, the outage starts clean, and the database serves exactly its capacity and fails the rest.

```text
Window: 30 days = 720 h = 43,200 min
Error rate = 1,000 / 2,000 = 50%
Burn rate = 50% / 0.1% = 500
Time to exhaustion = 720 h / 500 = 1.44 h = 86.4 min
```

The request count gives the same answer. Over 30 days (2,592,000 s), 2,000 req/s is 5,184,000,000 requests, so a 0.1% budget allows 5,184,000 failures. At 1,000 failures per second, that budget lasts 5,184 s, or 86.4 min.

A fast-burn alert catches this early. A common rule is a burn rate of 14.4 over 1 h, which means a 1.44% error rate over the 1 h window (14.4 x 0.1%).

At a 50% error rate, the 1 h window crosses 1.44% after 1.44 / 50 x 60 min, about 1.7 min.

Retries make the load worse. If each failed call is retried twice, every request makes up to 3 attempts, so the database sees up to 2,000 x 3 = 6,000 req/s, 6 times its capacity.

The database still answers no more than 1,000 req/s. Retries raise load and latency, but they can't raise success.

A [circuit breaker](https://cogore.com/learn/circuit-breaker) or [load shedding](https://cogore.com/learn/load-shedding) rejects the excess early, so admitted requests stay fast and the database stays alive. The rejected requests still count as errors, so the availability burn rate stays near 500 until capacity or load changes.

Only a change in load or capacity ends the burn. A cache hit ratio of at least 50% cuts database load to 1,000 req/s or less, which removes the overload. A hit ratio of 40% would leave 1,200 req/s reaching the database, still above capacity.

A deterministic simulation gives the same result for the same design on every run, so you can change one part and compare the burn. To try capacity and overload on a board, [play the first level](https://cogore.com/play/signal-01).

## What should an error budget policy say, and what do you measure?

An error budget policy names the SLI, says where it is measured, and lists the action that follows each threshold and who owns it. The [SRE Workbook chapter on implementing SLOs](https://sre.google/workbook/implementing-slos/) lists server logs, load balancer metrics, black-box probes and client-side instrumentation as sources of SLI data.

Each source sees a different slice of traffic:

1. Load balancer metrics count every request that reaches the balancer, with status and latency. They miss requests that never arrive: a DNS failure, a blocked network, a dead balancer.
2. Synthetic probes send a fixed request on a schedule, which covers quiet hours when real traffic is too thin to show a failure. They don't reproduce the real request mix.
3. Client-side instrumentation records what the user saw, including network and rendering failures. It's noisy, because devices, networks and browser extensions add errors your team can't fix.

The [SRE Workbook's example error budget policy](https://sre.google/workbook/error-budget-policy/) sets actions by budget consumed and by incident size:

1. Budget exhausted over the four-week window: the policy says to "halt all changes and releases other than P0 issues or security fixes" until the service is back within its SLO.
2. One incident that consumed more than 20% of the budget over four weeks. The postmortem must include at least one P0 action item.
3. One class of outage that consumed more than 20% over a quarter. The team plans a P0 action item for the next quarter.

When a lot of budget is left at the end of the window, you can ship faster, run riskier changes or failure tests, or ask whether the SLO is too loose. That's a design judgment, and the example policy doesn't prescribe it.

Google's [SRE chapter on service level objectives](https://sre.google/sre-book/service-level-objectives/) supports the idea of not over-delivering: it says SRE makes sure Chubby "meets, but does not significantly exceed" its SLO.

Write a name next to every action, and agree on the actions before the window starts, so nobody negotiates them during an outage.

## How do you explain a system design error budget calculation in an interview?

In a design interview, explain an error budget in five steps said aloud, using one small example at a stated load: 1,000 req/s at 99.9% over 30 days.

1. SLI and where it's measured: "The SLI is the share of requests that return a non-error response, counted at the load balancer."
2. SLO and window: "The SLO is 99.9% over 30 days, which is 43,200 minutes."
3. Budget in minutes and requests: "The budget is 43,200 x 0.001 = 43.2 minutes. At 1,000 req/s, 30 days carry 2,592,000,000 requests, so I can fail 2,592,000."
4. Burn rate and time to exhaustion: "A burn rate of 14.4 would page me. The budget then lasts 720 h / 14.4 = 50 hours, and each hour spends 2%."
5. Limiting part and cheaper fix: "Three serial parts at 99.9% each reach about 99.7%. Reaching 99.9% takes six replicas instead of three, so promising 99.5% on three costs less."

To practice with targets you can measure, try the multi-stage boards on the [Cogore system design challenges](https://cogore.com/challenges) page. 

## Frequently asked questions

### What is burn rate, and how do I convert it to time to exhaustion?

Burn rate is the observed error rate divided by the allowed error rate (1 minus the SLO). To get time to exhaustion, divide the window by the burn rate: 720 hours divided by 14.4 is 50 hours.

### How many minutes does a 99.99% SLO allow in 30 days?

A 99.99% SLO allows 4.32 minutes in 30 days. The window holds 43,200 minutes, and 43,200 x 0.0001 = 4.32, or 1 failed request in 10,000.

### Why should my SLO be stricter than my SLA?

The SLA is the contract, so the SLO is the earlier warning. When the internal budget runs out first, the team can act before the SLA's consequences apply.

### Do planned maintenance and retried requests count against the error budget?

That's a policy decision, so write it into your error budget policy before an incident forces the argument. Decide whether maintenance windows are excluded, and whether you count each attempt or the final outcome the user sees.

## What should you do next with your error budget?

Start your system design error budget calculation with one service this week, then work outward over the month.

- Today, compute the budget for one service in minutes and in failed requests. Write the window next to each figure, for example 43.2 min per 30 days (43,200 min).
- This week, pick the SLI and the point where you measure it. Copy the workbook's pairings of a long window with a short one into a single alert, and write the policy with a named owner.
- This month, review how much budget the last window spent, and check whether a part on the request path caps the target you promised.

[Play the first level](https://cogore.com/play/signal-01) to see capacity and overload on a live board. The [level map](https://cogore.com/map) shows what comes next.

## Sources

[Embracing Risk, Site Reliability Engineering (Google)](https://sre.google/sre-book/embracing-risk/) · [Service Level Objectives, Site Reliability Engineering…](https://sre.google/sre-book/service-level-objectives/) · [Alerting on SLOs, The Site Reliability Workbook](https://sre.google/workbook/alerting-on-slos/) · [Query functions | Prometheus](https://prometheus.io/docs/prometheus/latest/querying/functions/) · [Availability - Reliability Pillar, AWS Well-Architected…](https://docs.aws.amazon.com/wellarchitected/latest/reliability-pillar/availability.html) · [Implementing SLOs, The Site Reliability Workbook](https://sre.google/workbook/implementing-slos/) · [Example Error Budget Policy, The Site Reliability Workbook](https://sre.google/workbook/error-budget-policy/)

Facts checked on 27 December 2026 against 7 sources.
