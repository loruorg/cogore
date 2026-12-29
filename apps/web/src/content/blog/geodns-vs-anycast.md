---
description: GeoDNS vs anycast in system design? Use GeoDNS for per-region answers like data residency, anycast for one IP with fast failover. Compare the failover math.
faq:
  - answer: "Use GeoDNS when you must choose the answer by region, such as data residency or per-country content. Use anycast when one IP should reach a nearby healthy site with fast failover. Many designs combine them: GeoDNS returns a regional anycast address. Neither guarantees the lowest latency, so measure."
    question: Should I use GeoDNS or anycast?
  - answer: Anycast is not always faster than GeoDNS, because BGP selects routes by attributes and policy rather than measured latency, so a farther site can win. GeoDNS has its own error when the resolver sits far from the user. Probe both from real client networks and compare p99.
    question: Is anycast always faster than GeoDNS?
  - answer: A low TTL does not make GeoDNS failover instant, since it only shortens the window. Caches between the client and your authoritative server can hold records past the TTL, and some resolvers serve expired data when authoritative servers are unreachable (RFC 8767). Clients can keep hitting a dead region after the TTL runs out.
    question: Does a low TTL make GeoDNS failover instant?
  - answer: "DNS over HTTPS protects the client-to-resolver leg and leaves the resolver-to-authoritative path unchanged, so GeoDNS works as before. RFC 8484 defines a protocol for sending DNS queries and getting responses over HTTPS. Your authoritative server still sees the resolver's address or its EDNS Client Subnet."
    question: Does DNS over HTTPS change how GeoDNS works?
  - answer: Anycast can break TCP connections when a route change sends later packets to a different site. That site has no state for the connection, so the client must reconnect. Short requests rarely notice, while long downloads and WebSockets do, so build in retry or resume.
    question: Does anycast break TCP connections?
image: /blog/geodns-vs-anycast/featured-81cd8b15b09d.webp
image_alt: "Illustration for GeoDNS vs anycast: Choose by failover math"
publishDate: "2026-11-23"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/geodns-vs-anycast#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q613897\",\"@type\":\"Thing\",\"description\":\"network addressing and routing methodology\",\"name\":\"Anycast\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Anycast\",\"https://www.wikidata.org/wiki/Q613897\",\"https://www.google.com/search?kgmid=/m/022d98\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q22725\",\"@type\":\"Thing\",\"description\":\"process of selecting paths in a data communications network\",\"name\":\"Routing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Routing\",\"https://www.wikidata.org/wiki/Q22725\",\"https://www.google.com/search?kgmid=/m/06f7q\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q998767\",\"@type\":\"Thing\",\"description\":\"automatic switching to a standby computer system or component upon the failure of a previously active system or component\",\"name\":\"Failover\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Failover\",\"https://www.wikidata.org/wiki/Q998767\",\"https://www.google.com/search?kgmid=/m/03cqy_\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-23\",\"description\":\"GeoDNS vs anycast in system design? Use GeoDNS for per-region answers like data residency, anycast for one IP with fast failover. Compare the failover math.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Use GeoDNS when you must choose the answer by region, such as data residency or per-country content. Use anycast when one IP should reach a nearby healthy site with fast failover. Many designs combine them: GeoDNS returns a regional anycast address. Neither guarantees the lowest latency, so measure.\"},\"name\":\"Should I use GeoDNS or anycast?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Anycast is not always faster than GeoDNS, because BGP selects routes by attributes and policy rather than measured latency, so a farther site can win. GeoDNS has its own error when the resolver sits far from the user. Probe both from real client networks and compare p99.\"},\"name\":\"Is anycast always faster than GeoDNS?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A low TTL does not make GeoDNS failover instant, since it only shortens the window. Caches between the client and your authoritative server can hold records past the TTL, and some resolvers serve expired data when authoritative servers are unreachable (RFC 8767). Clients can keep hitting a dead region after the TTL runs out.\"},\"name\":\"Does a low TTL make GeoDNS failover instant?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"DNS over HTTPS protects the client-to-resolver leg and leaves the resolver-to-authoritative path unchanged, so GeoDNS works as before. RFC 8484 defines a protocol for sending DNS queries and getting responses over HTTPS. Your authoritative server still sees the resolver's address or its EDNS Client Subnet.\"},\"name\":\"Does DNS over HTTPS change how GeoDNS works?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Anycast can break TCP connections when a route change sends later packets to a different site. That site has no state for the connection, so the client must reconnect. Short requests rarely notice, while long downloads and WebSockets do, so build in retry or resume.\"},\"name\":\"Does anycast break TCP connections?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q50826096\",\"@type\":\"Thing\",\"description\":\"protocol to run DNS queries over HTTPS\",\"name\":\"DNS over HTTPS\",\"sameAs\":[\"https://en.wikipedia.org/wiki/DNS_over_HTTPS\",\"https://www.wikidata.org/wiki/Q50826096\",\"https://www.google.com/search?kgmid=/g/11f54n279k\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q673213\",\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q5534000\",\"@type\":\"Thing\",\"description\":\"patch for BIND DNS server software\",\"name\":\"GeoDNS\",\"sameAs\":[\"https://en.wikipedia.org/wiki/GeoDNS\",\"https://www.wikidata.org/wiki/Q5534000\",\"https://www.google.com/search?kgmid=/m/0qfnd3f\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q11135\",\"@type\":\"Thing\",\"description\":\"label used to identify a network interface of a computer or other network node\",\"name\":\"IP address\",\"sameAs\":[\"https://en.wikipedia.org/wiki/IP_address\",\"https://www.wikidata.org/wiki/Q11135\",\"https://www.google.com/search?kgmid=/m/03vms\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q11155\",\"@type\":\"Thing\",\"description\":\"protocol for communicating routing information on the Internet\",\"name\":\"Border Gateway Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Border_Gateway_Protocol\",\"https://www.wikidata.org/wiki/Q11155\",\"https://www.google.com/search?kgmid=/m/09p_3\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q72588\",\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]}],\"name\":\"GeoDNS vs anycast: Choose by failover math\",\"primaryImageOfPage\":{\"@type\":\"ImageObject\",\"url\":\"https://api.birchseek.com/m/l52A8_WDjnxJWjIdPfE2kP61HK1EBYRk.webp\"},\"url\":\"https://cogore.com/blog/geodns-vs-anycast\"},{\"@id\":\"https://cogore.com/blog/geodns-vs-anycast#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q613897\"},{\"@id\":\"https://www.wikidata.org/wiki/Q22725\"},{\"@id\":\"https://www.wikidata.org/wiki/Q998767\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"RFC 7871: Client Subnet in DNS Queries\",\"url\":\"https://www.rfc-editor.org/rfc/rfc7871\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 8484: DNS Queries over HTTPS (DoH)\",\"url\":\"https://www.rfc-editor.org/rfc/rfc8484\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 9250: DNS over Dedicated QUIC Connections\",\"url\":\"https://www.rfc-editor.org/rfc/rfc9250\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 4786: Operation of Anycast Services\",\"url\":\"https://www.rfc-editor.org/rfc/rfc4786\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 7871: Client Subnet in DNS Queries\",\"url\":\"https://datatracker.ietf.org/doc/html/rfc7871\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 4271: A Border Gateway Protocol 4 (BGP-4)\",\"url\":\"https://www.rfc-editor.org/rfc/rfc4271\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 7094: Architectural Considerations of IP Anycast\",\"url\":\"https://www.rfc-editor.org/rfc/rfc7094\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 1035: Domain Names - Implementation and Specification\",\"url\":\"https://www.rfc-editor.org/rfc/rfc1035\"},{\"@type\":\"CreativeWork\",\"name\":\"RFC 8767: Serving Stale Data to Improve DNS Resiliency\",\"url\":\"https://www.rfc-editor.org/rfc/rfc8767\"},{\"@type\":\"CreativeWork\",\"name\":\"Configuring DNS failover - Amazon Route 53\",\"url\":\"https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/dns-failover.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Latency-based routing - Amazon Route 53\",\"url\":\"https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/routing-policy-latency.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Geolocation routing - Amazon Route 53\",\"url\":\"https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/routing-policy-geo.html\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-11-23\",\"description\":\"GeoDNS vs anycast in system design? Use GeoDNS for per-region answers like data residency, anycast for one IP with fast failover. Compare the failover math.\",\"headline\":\"GeoDNS vs anycast: Choose by failover math\",\"image\":\"https://api.birchseek.com/m/l52A8_WDjnxJWjIdPfE2kP61HK1EBYRk.webp\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/geodns-vs-anycast#webpage\"},\"keywords\":[\"system design geo dns vs anycast\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/geodns-vs-anycast#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q50826096\"},{\"@id\":\"https://www.wikidata.org/wiki/Q673213\"},{\"@id\":\"https://www.wikidata.org/wiki/Q5534000\"},{\"@id\":\"https://www.wikidata.org/wiki/Q11135\"},{\"@id\":\"https://www.wikidata.org/wiki/Q11155\"},{\"@id\":\"https://www.wikidata.org/wiki/Q72588\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":3116},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - geodns
  - anycast
  - system design
  - bgp
  - dns ttl
  - multi-region failover
title: "GeoDNS vs anycast: Choose by failover math"
updatedDate: "2026-12-27"
---

**In system design, GeoDNS vs anycast comes down to layers: anycast changes where a packet addressed to one IP lands (routing), while GeoDNS changes which IP the DNS answer contains (naming). For system design geo DNS vs anycast, pick GeoDNS when each region needs its own answer, such as data residency. Pick anycast when clients need one address that fails over quickly if a site goes down.**

02:47. A region just died, and your traffic policy decides how long clients keep sending requests to it. In a system design interview or a multi-region build, the GeoDNS vs anycast choice sets that window and what the fix costs.

Students, interview candidates and engineers designing multi-region traffic all face this choice. With the arithmetic here, you can compute failover time for both designs, name the layer each one acts on, and pick one for stated requirements. The cheaper design that still meets the targets wins.

> **Key Takeaways**
> - A 300 s TTL can keep requests flowing to a dead region for 5 minutes or more.
> - Anycast failover waits on BGP route withdrawal and convergence, which you have to measure on your own network.
> - GeoDNS sees only the resolver's address unless the resolver sends EDNS Client Subnet ([RFC 7871](https://www.rfc-editor.org/rfc/rfc7871)), so a distant resolver gets a distant answer.
> - BGP path selection can pick a site that isn't the nearest, so anycast gives low latency without a guarantee.

## System design geo DNS vs anycast: what is the difference?

GeoDNS changes which IP address a DNS answer contains, based on where the query appears to come from, while anycast announces one IP address from many sites and lets BGP routing decide which site a packet reaches.

GeoDNS acts at the naming layer and is bounded by TTL caching. Anycast acts at the routing layer and is bounded by BGP convergence.

A request passes through three layers, and each one has its own deciding factor:

| Layer | What happens there | What decides the outcome |
|---|---|---|
| Authoritative DNS | GeoDNS picks the IP in the answer | Policy per region or country |
| Resolver caches | The answer is stored and reused | The record TTL |
| Service data plane | A packet to that IP lands at one site | BGP routing (anycast) |

[RFC 4786 (BCP 126)](https://www.rfc-editor.org/rfc/rfc4786) defines anycast operationally as "the practice of making a particular Service Address available in multiple, discrete, autonomously operated locations, such that datagrams sent are routed to one of several available locations." The same technique can serve DNS itself, so the authoritative layer can be anycast too.

Encrypted DNS leaves this model unchanged. [RFC 8484](https://www.rfc-editor.org/rfc/rfc8484) defines DoH as "a protocol for sending DNS queries and getting DNS responses over HTTPS," and [RFC 9250](https://www.rfc-editor.org/rfc/rfc9250) describes DoQ as using "QUIC to provide transport confidentiality for DNS."

Both protect the client-to-resolver leg. The authoritative path, where GeoDNS and anycast decide the answer, is a separate hop.

### One case where each is the right tool

A shop served from Frankfurt and São Paulo, where Brazilian orders must stay in Brazil, needs GeoDNS. The authoritative server answers Brazilian queries with the São Paulo address and everyone else with Frankfurt. A routing change can't enforce that rule, because routing never looks at the user's country.

A stateless edge that returns the same small response to every user fits anycast. One address is announced from every site, and routing sends each packet to one of them. There is no per-country answer to maintain and no TTL to wait out.

The vocabulary around these layers is defined in the [system design concepts index](https://cogore.com/learn).

## How does GeoDNS know where the user is?

GeoDNS locates a user from the source address of the DNS query that reaches the authoritative server, and that address is usually the recursive resolver's, not the user's device.

Your phone asks a resolver. The resolver asks the authoritative server on your behalf, so the authoritative server only ever sees the resolver.

GeoDNS gives a different DNS answer for a different location, network, health state or policy. The location is the one the query appears to come from, which is usually the resolver's.

EDNS Client Subnet (ECS) gives the authoritative server a better signal. [RFC 7871](https://datatracker.ietf.org/doc/html/rfc7871) describes a DNS option "to carry information about the network that originated a DNS query."

A resolver that supports it adds a piece of the client's network to its upstream query. The authoritative server then picks an answer for that network instead of for the resolver.

### What goes wrong when the resolver is far from the user

Assume a user in Frankfurt, a public resolver whose queries leave from Virginia, and two endpoints, `eu-central` and `us-east`.

```text
Without ECS: authoritative sees Virginia -> answers us-east
             Frankfurt user crosses the Atlantic until the TTL expires
With ECS:    authoritative sees the Frankfurt network -> answers eu-central
```

Without ECS, the wrong answer sits in the resolver's cache. Every other user of that resolver site gets the same Virginia answer until the TTL runs out.

### The trade-off

ECS improves answer accuracy and costs client privacy, because the authoritative server learns which network the query came from. Resolvers decide whether to send it, so you can't assume every user's query carries it.

Encrypting the hop from your device to the resolver (DoH or DoQ) doesn't change this. The resolver adds the subnet on its own upstream query, so the authoritative server still receives it.

If your GeoDNS design depends on precise location, test with the resolvers your users actually use. Keep a sensible default answer for queries that arrive without a subnet.

## How does anycast choose a site, and is it always the nearest?

Anycast chooses a site through BGP route selection, which compares route attributes and never measures distance, so the site it picks is often close but isn't guaranteed to be the nearest.

Every site announces the same IP prefix. Internet routing then picks the server that gets a packet. A router that hears several routes for that prefix must keep one.

[RFC 4271 (BGP-4)](https://www.rfc-editor.org/rfc/rfc4271) defines the decision process. One of its tie-breaking steps says to "Remove from consideration all routes that are not tied for having the smallest number of AS numbers present in their AS_PATH attributes."

That step counts networks, not kilometers. Traffic from Lisbon can land in Frankfurt if the route to Frankfurt crosses fewer networks than the route to Madrid.

Failover uses the same mechanism. A site that fails or is drained stops announcing the prefix, and traffic shifts to the remaining sites after routing converges. While routes are still changing, some packets can keep heading to the old site.

A route change hurts most when a TCP connection is already open. Take a download that has run against site A for 40 seconds. Site A holds the connection state: sequence numbers, window sizes, what was acknowledged.

A route shifts, and the next packet arrives at site B. Site B has no state for that connection, so it can't continue it, and the client sees a reset.

[RFC 4786, *Operation of Anycast Services*](https://www.rfc-editor.org/rfc/rfc4786), gives operational guidance for running anycast. [RFC 7094, *Architectural Considerations of IP Anycast*](https://www.rfc-editor.org/rfc/rfc7094), covers the caveats for connection-oriented traffic.

A DNS query is one packet out and one packet back, so landing at a different site costs nothing. A 10-minute upload or a long-lived session carries state, and a shift mid-stream forces the client to reconnect and start over.

Anycast is simple for short, stateless exchanges and riskier for long, stateful ones. The [concept pages on system design parts](https://cogore.com/learn) cover the load balancing and caching parts that sit behind each site.

## System design geo DNS vs anycast: how long do clients hit a dead region?

Under GeoDNS, clients keep hitting a dead region for the health check's detection time plus the cache lifetime. Under anycast, the window is route withdrawal plus BGP convergence.

| | GeoDNS | Anycast |
| --- | --- | --- |
| Window starts when | Health check marks the region unhealthy | The site withdraws its route |
| Window ends when | Resolver caches expire | Routers converge on other sites |
| What stretches it | Resolvers that keep expired answers | A site that stays announced with dead backends |
| Fix | Short TTL, health-checked records | Withdraw the route on a backend health check |

[RFC 1035](https://www.rfc-editor.org/rfc/rfc1035) defines the TTL as "the time interval (in seconds) that the resource record may be cached before it should be discarded." That definition sets the GeoDNS window.

On the anycast side, [RFC 4271](https://www.rfc-editor.org/rfc/rfc4271) says an UPDATE message can "withdraw multiple unfeasible routes from service."

```text
Assumptions (hypothetical, not measurements):
  total = 10,000 req/s, failed region share = 30% (3,000 req/s)
  health check detects the failure in D = 30 s
  target: fewer than 300,000 failed requests per region failure

GeoDNS, TTL = 300 s: window = 30 + 300 = 330 s
  failed = 0.30 x 10,000 x 330 = 990,000 requests
GeoDNS, TTL = 60 s:  window = 30 + 60 = 90 s
  failed = 0.30 x 10,000 x 90 = 270,000 requests
Anycast: window = W + C (W = withdrawal, C = BGP convergence)
  failed = 3,000 x (W + C); passes only if W + C < 100 s
```

Region B dies, and your records carry a 300 s TTL. Resolvers that cached B's address keep handing it out for up to 300 s after the health check flips the record. With the assumed 10,000 req/s and a 30% region share, that comes to 990,000 failed requests.

If the authoritative servers are unreachable too, [RFC 8767](https://www.rfc-editor.org/rfc/rfc8767) says its serve-stale method lets recursive resolvers "use stale DNS data to avoid outages when authoritative nameservers cannot be reached to refresh expired data." A dead answer can then live longer than the TTL.

Anycast has its own version of the outage. A site loses its backends but keeps announcing the prefix, so routers keep sending its 3,000 req/s there, and it returns errors. Withdraw the route when the backend health check fails, and traffic moves to the next site.

In the assumed case, the cheaper design that passes is GeoDNS with a 60 s TTL and health-checked records: 270,000 failed requests, under the 300,000 target. It needs no prefix and no BGP sessions.

Its failure mode still costs about 270,000 failed requests per incident under those assumptions, and more when a resolver holds answers past the TTL.

Anycast passes only if W + C stays under 100 s, and you get that sum from your own network. Cogore's [GeoDNS vs anycast comparison](https://cogore.com/vs/geodns-vs-anycast) runs both designs on the same case in the deterministic simulation.

GeoDNS suits per-region answers and a cheap setup, if you can accept a window of health check time plus TTL.

Anycast suits one address for every client, if you can run the BGP announcements and withdraw routes on backend health.

Rebuild the 3,000 req/s outage on an empty board in the [sandbox](https://cogore.com/sandbox), or find the Wire world on the [level map](https://cogore.com/map).

## When should you combine GeoDNS and anycast?

Combine GeoDNS and anycast when you run several regions, each with more than one site, and you need per-region answers plus fast failover inside a region.

| | GeoDNS only | Anycast only | Hybrid |
| --- | --- | --- | --- |
| Layer that decides | Naming (DNS answer) | Routing (BGP) | Both, in sequence |
| First failover step | Health check drops the record | Site withdraws its route | Route withdrawal in the region |
| Failover bounded by | Record TTL | Route convergence | Route first, TTL second |
| Control planes to run | 1 | 1 | 2 |

A production system can use one mechanism or both, and the data path shows where each one acts:

1. The client asks its recursive resolver for the name. The resolver's cache decides whether the query reaches the authoritative server at all.
2. The authoritative GeoDNS server answers with the anycast address of the resolver's region. The naming layer picks the region.
3. The client sends packets to that address, and BGP delivers them to a site in that region. The routing layer picks the site.

Set the failover order before an incident. First, a failing site withdraws its anycast route, which is a route-level change inside the region.

Second, the GeoDNS health check removes the regional address, and that change is bounded by the record TTL. Third, answers point to another region's address as a last resort.

[Route 53's DNS failover documentation](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/dns-failover.html) says you can configure DNS failover so that Route 53 will "route your traffic from an unhealthy resource to a healthy resource." That covers step two only. Step one never touches DNS.

The pair costs more than it earns in some setups. You run two control planes, DNS policy and BGP announcements, and two failure modes can show up in the same incident: stale resolver caches and route flaps.

A single-region service gains nothing from regional answers. A low-traffic service rarely needs in-region site failover. When one mechanism meets your targets, run that one.

Practice networking, caching and edge ideas in the Wire and Cache worlds on the [level map](https://cogore.com/map).

GeoDNS alone suits per-country content or data residency in a small number of regions.

Anycast alone suits one global address where the nearest-enough site is fine and failover must be fast.

The hybrid suits multi-region services with several sites per region and a team that can run both planes.

## System design geo DNS vs anycast: which do your requirements call for?

Your requirements pick the mechanism: GeoDNS fits needs that depend on who the user is, and anycast fits needs that depend on where packets land.

1. Data residency: GeoDNS. [Route 53's geolocation policy](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/routing-policy-geo.html) lets you "choose the resources that serve your traffic based on the geographic location of your users, meaning the location that DNS queries originate from." 

 A user on a distant resolver that sends no client subnet can be placed in the wrong country. The DNS answer applies a policy and enforces nothing, so the service must also check the region and refuse or redirect misrouted requests.

2. Per-country content: GeoDNS. You pay three costs: a location database to keep current, resolver mismatch, and TTL lag. After you change a rule, resolvers keep serving the old answer until their cached copy expires. With a 300 s TTL, expect up to 5 minutes of old behavior.

3. Global low-latency reads: anycast or latency-based DNS. [Route 53's latency policy](https://docs.aws.amazon.com/Route53/latest/DeveloperGuide/routing-policy-latency.html) serves requests "from the AWS Region that provides the lowest latency." Anycast needs no DNS change but follows BGP, which doesn't measure distance, so the site it picks may not be the fastest. Latency-based DNS is tunable per region, but it still sees only the resolver.

4. DDoS surface: anycast. Attack traffic to one address lands at whichever site routing picks for each source, so no single site takes all of it. Every site needs capacity for its share and identical configuration, and one misconfigured site becomes the weak one.

5. Long-lived stateful connections: GeoDNS or a hybrid. Under anycast, a route change can send later packets of an open TCP connection to a site that holds no state for it. GeoDNS pins a client to one answer for the TTL, but failover is slower.

Each case has one rule and one cost:

- Residency: answer by country with GeoDNS, then enforce in the service. You build the check twice.
- Per-country content: GeoDNS. You maintain the location data and accept TTL lag.
- Global reads: anycast for low effort, latency-based DNS for control. Neither guarantees the nearest site.
- DDoS: anycast. You fund spare capacity at every site.
- Stateful connections: GeoDNS, or GeoDNS returning regional anycast addresses. You accept slower failover.

To run both designs on one regional outage in the deterministic simulation, open Cogore's [GeoDNS vs anycast comparison page](https://cogore.com/vs/geodns-vs-anycast).

## Frequently asked questions

### Should I use GeoDNS or anycast?

Use GeoDNS when you must choose the answer by region, such as data residency or per-country content, and anycast when one IP should reach a nearby healthy site with fast failover. Many designs combine them: GeoDNS returns a regional anycast address. Neither guarantees the lowest latency, so measure.

### Is anycast always faster than GeoDNS?

No. BGP selects routes by attributes and policy rather than measured latency, so a farther site can win, and GeoDNS has its own error when the resolver sits far from the user. Probe both from real client networks and compare p99.

### Does a low TTL make GeoDNS failover instant?

A low TTL shortens the window but doesn't close it. Caches between the client and your authoritative server can hold records past the TTL, and some resolvers serve expired data when authoritative servers are unreachable (RFC 8767). Clients can keep hitting a dead region after the TTL runs out.

### Does DNS over HTTPS change how GeoDNS works?

DNS over HTTPS protects the client-to-resolver leg and leaves the resolver-to-authoritative path unchanged. Your authoritative server still sees the resolver's address or its EDNS Client Subnet.

### Does anycast break TCP connections?

It can: if a route change sends later packets to a different site, that site has no state for the connection and the client must reconnect. Short requests rarely notice, while long downloads and WebSockets do, so build in retry or resume.

## What to do next with GeoDNS and anycast

Turn the GeoDNS vs anycast choice into numbers for your own system design.

- Today, in 10 minutes: write the failover arithmetic for your service. Add your health check time to your TTL in seconds, then multiply by the req/s the region serves to size the requests that reach a dead region. Repeat it for anycast with your own route withdrawal and convergence time.
- This week: check which layer decides your answer today: authoritative DNS, resolver caches or BGP routing. Mark where stale answers could persist, starting with every record TTL you set.
- Then: rebuild the worked case on a board and compare designs on identical load. The [GeoDNS vs anycast comparison](https://cogore.com/vs/geodns-vs-anycast) runs both on the same case in the deterministic simulation.

For background, read the [concept pages](https://cogore.com/learn) on caching, load balancing, and CDN and edge. The Wire and Cache worlds on the [level map](https://cogore.com/map) hold the networking and edge levels.

To start, [play level 1 on Cogore](https://cogore.com/play/signal-01) and fix your first overloaded system.

## Sources

[RFC 7871: Client Subnet in DNS Queries](https://www.rfc-editor.org/rfc/rfc7871) · [RFC 4786: Operation of Anycast Services](https://www.rfc-editor.org/rfc/rfc4786) · [RFC 8484: DNS Queries over HTTPS (DoH)](https://www.rfc-editor.org/rfc/rfc8484) · [RFC 9250: DNS over Dedicated QUIC Connections](https://www.rfc-editor.org/rfc/rfc9250) · [RFC 7871: Client Subnet in DNS Queries](https://datatracker.ietf.org/doc/html/rfc7871) · [RFC 4271: A Border Gateway Protocol 4 (BGP-4)](https://www.rfc-editor.org/rfc/rfc4271) · [RFC 7094: Architectural Considerations of IP Anycast](https://www.rfc-editor.org/rfc/rfc7094) · [RFC 8767: Serving Stale Data to Improve DNS Resiliency](https://www.rfc-editor.org/rfc/rfc8767). Every other source is linked where the article cites it.

Facts checked on 20 November 2026 against 12 sources.
