---
description: NGINX round robin vs least connections? Keep round robin for equal servers and similar requests; use least_conn when durations vary. Compare 4 failure cases.
faq:
  - answer: No, least_conn picks a server by active connections and weight, so requests from one client can reach different servers. To keep a client on the same server, use ip_hash, which keys on the client address, or hash with a key you choose. Either can spread load less evenly.
    question: Does least_conn keep a user on the same server?
  - answer: The random method is available in NGINX Open Source from version 1.15.1, while support for least_time depends on your build. To check for least_time, add it to a test configuration and run nginx -t with that file. A build without the method reports an unknown directive.
    question: Are the random and least_time methods available in NGINX Open Source?
  - answer: "No, a configuration reload is enough to change the load balancing method. Run nginx -t to check the syntax, then nginx -s reload to apply the change. If NGINX can't apply the new configuration, the master process rolls back and keeps working with the old one."
    question: Do I need to restart NGINX after changing the load balancing method?
image: /blog/nginx-round-robin-least-connections/featured-67726b5e383b.webp
image_alt: Illustration for Should NGINX use round robin or least connections?
publishDate: "2027-01-01"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/nginx-round-robin-least-connections#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q575614\",\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q306144\",\"@type\":\"Thing\",\"description\":\"open source web server and a reverse proxy server\",\"name\":\"Nginx\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Nginx\",\"https://www.wikidata.org/wiki/Q306144\",\"https://www.google.com/search?kgmid=/m/02qft91\"]}],\"dateModified\":\"2027-01-02\",\"datePublished\":\"2027-01-01\",\"description\":\"NGINX round robin vs least connections? Keep round robin for equal servers and similar requests; use least_conn when durations vary. Compare 4 failure cases.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"No, least_conn picks a server by active connections and weight, so requests from one client can reach different servers. To keep a client on the same server, use ip_hash, which keys on the client address, or hash with a key you choose. Either can spread load less evenly.\"},\"name\":\"Does least_conn keep a user on the same server?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"The random method is available in NGINX Open Source from version 1.15.1. Support for least_time depends on your build, so add it to a test configuration and run nginx -t with that file.\"},\"name\":\"Are the random and least_time methods available in NGINX Open Source?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"No, a configuration reload is enough. Run nginx -t to check the syntax, then nginx -s reload to apply the change. If NGINX can't apply the new configuration, the master process rolls back and keeps working with the old one.\"},\"name\":\"Do I need to restart NGINX after changing the load balancing method?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q7979905\",\"@type\":\"Thing\",\"description\":\"network scheduling algorithm where flows take turns in proportion to their assigned weighting\",\"name\":\"Weighted round robin\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Weighted_round_robin\",\"https://www.wikidata.org/wiki/Q7979905\",\"https://www.google.com/search?kgmid=/m/033lvd\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q8777\",\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q11189\",\"@type\":\"Thing\",\"description\":\"computer server that makes and receives requests on behalf of a user\",\"name\":\"Proxy server\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Proxy_server\",\"https://www.wikidata.org/wiki/Q11189\",\"https://www.google.com/search?kgmid=/m/0kjbp\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q44484\",\"@type\":\"Thing\",\"description\":\"HTTP over Transport Layer Security (TLS)\",\"name\":\"HTTPS\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTPS\",\"https://www.wikidata.org/wiki/Q44484\",\"https://www.google.com/search?kgmid=/m/03jkw\"]}],\"name\":\"Should NGINX use round robin or least connections?\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/kFrMKMHxvvB6cyvLo5VBFyuWpZtV_kso.webp\"},\"url\":\"https://cogore.com/blog/nginx-round-robin-least-connections\"},{\"@id\":\"https://cogore.com/blog/nginx-round-robin-least-connections#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q575614\"},{\"@id\":\"https://www.wikidata.org/wiki/Q306144\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"Module ngx_http_upstream_module\",\"url\":\"https://nginx.org/en/docs/http/ngx_http_upstream_module.html\"},{\"@type\":\"CreativeWork\",\"name\":\"HTTP Load Balancing - NGINX Documentation\",\"url\":\"https://docs.nginx.com/nginx/admin-guide/load-balancer/http-load-balancer/\"},{\"@type\":\"CreativeWork\",\"name\":\"Module ngx_http_upstream_module\",\"url\":\"https://raw.githubusercontent.com/nginx/nginx/master/src/http/modules/ngx_http_upstream_least_conn_module.c\"},{\"@type\":\"CreativeWork\",\"name\":\"Module ngx_http_proxy_module\",\"url\":\"https://nginx.org/en/docs/http/ngx_http_proxy_module.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Beginner's Guide\",\"url\":\"https://nginx.org/en/docs/beginners_guide.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Command-line parameters\",\"url\":\"https://nginx.org/en/docs/switches.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Play level 1: Overloaded database\",\"url\":\"https://cogore.com/play/signal-01\"}],\"dateModified\":\"2027-01-02\",\"datePublished\":\"2027-01-01\",\"description\":\"NGINX round robin vs least connections? Keep round robin for equal servers and similar requests; use least_conn when durations vary. Compare 4 failure cases.\",\"headline\":\"Should NGINX use round robin or least connections?\",\"image\":\"https://api.birchseek.com/m/kFrMKMHxvvB6cyvLo5VBFyuWpZtV_kso.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/nginx-round-robin-least-connections#webpage\"},\"keywords\":[\"nginx round robin vs least connections\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/nginx-round-robin-least-connections#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q7979905\"},{\"@id\":\"https://www.wikidata.org/wiki/Q8777\"},{\"@id\":\"https://www.wikidata.org/wiki/Q11189\"},{\"@id\":\"https://www.wikidata.org/wiki/Q44484\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":1386},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"email\":\"contact@cogore.com\",\"image\":{\"@id\":\"https://cogore.com/#logo\"},\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"application-layer protocol for transferring web resources\",\"name\":\"HTTP\",\"sameAs\":[\"https://en.wikipedia.org/wiki/HTTP\",\"https://www.wikidata.org/wiki/Q8777\",\"https://www.google.com/search?kgmid=/m/03hgt\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]},{\"@type\":\"Thing\",\"description\":\"property of certain operations in mathematics and computer science, that can be applied multiple times without changing the result beyond the initial application\",\"name\":\"Idempotence\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Idempotence\",\"https://www.wikidata.org/wiki/Q368988\",\"https://www.google.com/search?kgmid=/m/03vzq\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]}],\"legalName\":\"Internet Technology Services LLC\",\"logo\":{\"@id\":\"https://cogore.com/#logo\",\"@type\":\"ImageObject\",\"contentUrl\":\"https://cogore.com/icons/chip-512.png\",\"url\":\"https://cogore.com/icons/chip-512.png\"},\"name\":\"Cogore\",\"sameAs\":[\"https://github.com/zhom/cogore\"],\"url\":\"https://cogore.com/\"}]}"
tags:
  - nginx
  - load balancing
  - round robin
  - least connections
  - p99 latency
title: Should NGINX use round robin or least connections?
updatedDate: "2027-01-02"
---

**For nginx round robin vs least connections, keep round robin, the [NGINX default](https://nginx.org/en/docs/http/ngx_http_upstream_module.html), when equal servers handle similar requests. Choose `least_conn` when request durations vary or one server slows down. It sends each request to the server with the fewest active connections, taking server weights into account.**

The NGINX round robin vs least connections choice comes up when an upstream group looks healthy on average, yet p99 keeps climbing. One server is taking longer to answer. The balancing method decides how much new work that server receives.

Pick the method from your own request durations and server capacity, then [check it against your targets for p99](https://cogore.com/blog/system-design-latency-optimization), error rate and cost.

> **Key Takeaways**
> - Assume a server receives 400 req/s and finishes 250: it gains 150 waiting requests every second.
> - Without `zone`, each NGINX worker [keeps its own connection counters](https://docs.nginx.com/nginx/admin-guide/load-balancer/http-load-balancer/); `zone` shares configuration and run-time state across workers.
> - Under `least_conn`, a server that returns errors quickly holds few connections, so it can attract traffic.
> - Neither method adds capacity: when total load exceeds total capacity, queues grow.

## NGINX round robin vs least connections: which should you use?

NGINX round robin suits equal servers with short, similar requests, while `least_conn` suits uneven request durations or a server that slows down.

![Illustration for NGINX round robin vs least connections: which should you use?](/blog/nginx-round-robin-least-connections/image-1-9652fc46ae35.webp)

| Situation | Method | Reason | Failure mode |
| --- | --- | --- | --- |
| Equal servers, short uniform requests | Round robin | Equal shares match equal capacity | Slow server keeps its share |
| Mixed hardware, predictable requests | Weighted round robin | Shares follow known capacity | Weights go stale |
| Uneven request durations | `least_conn` | Busy servers get fewer new requests | Idle long-lived connections skew counts |
| One server slows down | `least_conn` | Its open requests pile up and count against it | Fast errors attract traffic |

With no method directive, [NGINX uses weighted round robin](https://nginx.org/en/docs/http/ngx_http_upstream_module.html):

```text
upstream app {
    server app1.example.com;
    server app2.example.com;
    server app3.example.com;
}
```

To change the method, put `least_conn` above the same server list:

```text
upstream app {
    least_conn;
    server app1.example.com;
    server app2.example.com;
    server app3.example.com;
}
```

### How weights work in both methods

The NGINX upstream reference sets each server's `weight` to 1 by default.

Weighted round robin is enough for mixed hardware when request cost is predictable and you know each server's [capacity, a core system design concept](https://cogore.com/learn). The weights need updating whenever that capacity changes.

Weights also apply to `least_conn`: the [NGINX source code](https://raw.githubusercontent.com/nginx/nginx/master/src/http/modules/ngx_http_upstream_least_conn_module.c) compares connections relative to weight. Suppose server A has weight 3 and 30 active connections, while server B has weight 1 and 12. A scores 30 / 3 = 10 and B scores 12 / 1 = 12, so A gets the next request.

When servers tie, NGINX tries them in turn using weighted round robin. Equal servers with short, uniform requests hold similar connection counts, so both methods spread their traffic almost the same way. Changing the directive there brings little benefit.

## Why does one slow upstream server raise p99?

One slow upstream server raises p99 under round robin because it keeps receiving its full share of requests, even when that share exceeds the rate it can finish. The extra requests wait, and the backlog grows every second.

p99 is the response time that 99% of requests meet or beat.

Assume a load of 1,200 req/s across three equal-weight servers, one of which finishes only 250 req/s. These inputs aren't NGINX benchmarks.

```text
Illustrative example, three equal-weight servers
Total load:       1,200 req/s
Share per server: 1,200 / 3 = 400 req/s
A and B finish:   600 req/s each
C finishes:       250 req/s
C's backlog:      400 - 250 = 150 more requests each second
After 60 s:       150 x 60 = 9,000 requests waiting
Total capacity:   600 + 600 + 250 = 1,450 req/s
```

The backlog reaches 9,000 if nothing times out or is rejected. A request joining C's line then waits about 9,000 / 250 = 36 s.

The group still has 250 req/s to spare, so work can shift to A and B. With `least_conn`, NGINX passes each request to the server ["with the least number of active connections"](https://nginx.org/en/docs/http/ngx_http_upstream_module.html), taking weights into account. As C's open requests pile up, new ones go to A and B.

At 1,600 req/s, load exceeds total capacity by 150 req/s. NGINX round robin vs least connections stops mattering there, because neither method can absorb the excess. Queues grow until you add servers, cut the work per request or shed load. You can watch queues build on a simulated board in the [Cogore system design sandbox](https://cogore.com/sandbox).

## When does NGINX least connections do worse than round robin?

NGINX least connections does worse than round robin when a server's active connection count misstates how much work it's doing. Four situations cause this:

1. Idle WebSockets or long polls count as active while using little CPU, so their server looks busy. Give long-lived traffic its own upstream group.

2. A broken server that fails fast frees its connections at once, so it looks idle and keeps getting requests. Review `max_fails`, `fail_timeout` and `proxy_next_upstream` together.

3. A newly added server starts at zero connections and can receive a burst, so cap it with `max_conns`. The `slow_start` parameter ramps up recovered servers, but NGINX lists it under its [commercial subscription](https://nginx.org/en/docs/http/ngx_http_upstream_module.html) and bars it with `hash`, `ip_hash` and `random`.
4. Without `zone`, [each worker keeps its own counters](https://docs.nginx.com/nginx/admin-guide/load-balancer/http-load-balancer/), so it can pick a server other workers have already loaded. Add `zone backend 64k;` to share that state.

Take an upstream server that answers HTTP 500 at once. The [NGINX proxy module reference](https://nginx.org/en/docs/http/ngx_http_proxy_module.html) counts `http_500` as an unsuccessful attempt only if `proxy_next_upstream` lists it. The same rule covers 502, 503, 504 and 429.

```nginx
proxy_next_upstream error timeout http_500;
```

With that line, the default `max_fails` of 1 and `fail_timeout` of 10 seconds apply: one 500 marks the server unavailable for 10 seconds.

Retries carry a risk, because the first server may have finished the work before it failed. You may still want to retry requests that write data. Before you do, pair retries with [an idempotent consumer for at-least-once delivery](https://cogore.com/blog/exactly-once-delivery).

To find a server that is failing fast:

- Log `$upstream_addr`, `$upstream_response_time` and `$upstream_status`.
- Group the lines by address.
- Compare request share, response time and errors.

 The failing server shows a rising share, very short times and many 500s.

## Frequently asked questions

### Does least_conn keep a user on the same server?

No, least_conn picks a server by active connections and weight, so requests from one client can reach different servers. To keep a client on the same server, use [ip_hash, which keys on the client address](https://nginx.org/en/docs/http/ngx_http_upstream_module.html), or hash with a key you choose. Either can spread load less evenly.

### Are the random and least_time methods available in NGINX Open Source?

The random method is available in NGINX Open Source from version 1.15.1. Support for least_time depends on your build, so add it to a test configuration and run nginx -t with that file.

### Do I need to restart NGINX after changing the load balancing method?

No, a configuration reload is enough. Run [nginx -t to check the syntax](https://nginx.org/en/docs/switches.html), then nginx -s reload to apply the change. If NGINX can't apply the new configuration, [the master process rolls back](https://nginx.org/en/docs/beginners_guide.html) and keeps working with the old one.

## Find the part that saturates before you change the method

To settle NGINX round robin vs least connections for your own traffic, first find the part that saturates: the server whose incoming request rate exceeds the rate it can finish. Measure both rates.

Then compare the methods:

- Write down targets for p99, error rate and monthly cost.
- Record each server's request rate and response time under your current method.
- Switch the directive on a test group and repeat the measurement at the same load.
- Keep the cheapest design that meets all three targets.

**[Play level 1](https://cogore.com/play/signal-01)** to practice finding the bottleneck: 2,000 req/s reach a database that answers 1,000. Cogore is a simulated board for bottleneck reasoning; it doesn't run NGINX or test your configuration. Other boards are on the [system design level map](https://cogore.com/map).

## Sources

[Module ngx_http_upstream_module](https://nginx.org/en/docs/http/ngx_http_upstream_module.html) · [HTTP Load Balancing - NGINX Documentation](https://docs.nginx.com/nginx/admin-guide/load-balancer/http-load-balancer/) · [Module ngx_http_upstream_module](https://raw.githubusercontent.com/nginx/nginx/master/src/http/modules/ngx_http_upstream_least_conn_module.c) · [Module ngx_http_proxy_module](https://nginx.org/en/docs/http/ngx_http_proxy_module.html) · [Beginner's Guide](https://nginx.org/en/docs/beginners_guide.html) · [Command-line parameters](https://nginx.org/en/docs/switches.html) · [Play level 1: Overloaded database](https://cogore.com/play/signal-01)

Facts checked on 29 December 2026 against 7 sources.
