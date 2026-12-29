---
description: How does modulo hashing pick a server? Hash the key, then take the remainder by N. Going from 4 to 5 servers moves 80% of keys. Learn when to switch schemes.
faq:
  - answer: Modulo hashing is the same as the division method for integer keys. The division method computes h(k) = k mod m, which is the modulo step of modulo hashing. Hash tables use it to pick a bucket, and server pools use it to pick a node. The name changes with context while the arithmetic stays the same remainder.
    question: Is modulo hashing the same as the division method?
  - answer: "Java's % returns a negative result whenever the hash is negative, because the remainder takes the sign of the dividend. Use Math.floorMod(hash, n), whose result has the sign of the divisor n, so it lands in 0 to n-1. Python's % already returns a non-negative result for a positive modulus."
    question: Why does hash(key) % N sometimes return a negative number?
  - answer: "A cryptographic hash such as SHA-256 isn't required for modulo hashing. Even spread needs a function that mixes input bits well, so patterned keys don't pile into a few buckets. Collision resistance against an attacker doesn't change how evenly keys spread across N servers."
    question: Do I need a cryptographic hash such as SHA-256 for modulo hashing?
  - answer: "Python's hash() can send the same key to a different server after a restart because Python salts str and bytes hashes with a random value in each process. Setting PYTHONHASHSEED to a fixed integer pins the seed. For shard choice, use a stable hash function that returns the same integer in every process."
    question: "Why does Python's hash() send the same key to a different server after a restart?"
publishDate: "2026-12-24"
schema_json: "{\"@context\":\"https://schema.org\",\"@graph\":[{\"@id\":\"https://cogore.com/blog/modulo-hashing#webpage\",\"@type\":[\"WebPage\",\"FAQPage\"],\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1799665\",\"@type\":\"Thing\",\"description\":\"computational operation\",\"name\":\"Modulo\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Modulo\",\"https://www.wikidata.org/wiki/Q1799665\",\"https://www.google.com/search?kgmid=/m/04w0vr\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q183427\",\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-24\",\"description\":\"How does modulo hashing pick a server? Hash the key, then take the remainder by N. Going from 4 to 5 servers moves 80% of keys. Learn when to switch schemes.\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/#website\"},\"mainEntity\":[{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Modulo hashing is the same as the division method for integer keys. The division method computes h(k) = k mod m, which is the modulo step of modulo hashing. Hash tables use it to pick a bucket, and server pools use it to pick a node. The name changes with context while the arithmetic stays the same remainder.\"},\"name\":\"Is modulo hashing the same as the division method?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Java's % returns a negative result whenever the hash is negative, because the remainder takes the sign of the dividend. Use Math.floorMod(hash, n), whose result has the sign of the divisor n, so it lands in 0 to n-1. Python's % already returns a non-negative result for a positive modulus.\"},\"name\":\"Why does hash(key) % N sometimes return a negative number?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"A cryptographic hash such as SHA-256 isn't required for modulo hashing. Even spread needs a function that mixes input bits well, so patterned keys don't pile into a few buckets. Collision resistance against an attacker doesn't change how evenly keys spread across N servers.\"},\"name\":\"Do I need a cryptographic hash such as SHA-256 for modulo hashing?\"},{\"@type\":\"Question\",\"acceptedAnswer\":{\"@type\":\"Answer\",\"text\":\"Python's hash() can send the same key to a different server after a restart because Python salts str and bytes hashes with a random value in each process. Setting PYTHONHASHSEED to a fixed integer pins the seed. For shard choice, use a stable hash function that returns the same integer in every process.\"},\"name\":\"Why does Python's hash() send the same key to a different server after a restart?\"}],\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q207440\",\"@type\":\"Thing\",\"description\":\"associates data values with key values - a lookup table\",\"name\":\"Hash table\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_table\",\"https://www.wikidata.org/wiki/Q207440\",\"https://www.google.com/search?kgmid=/m/03llm\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q477202\",\"@type\":\"Thing\",\"description\":\"special class of hash function that has certain properties which make it suitable for use in cryptography\",\"name\":\"Cryptographic hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cryptographic_hash_function\",\"https://www.wikidata.org/wiki/Q477202\",\"https://www.google.com/search?kgmid=/m/028pgb\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q1757218\",\"@type\":\"Thing\",\"description\":\"hashing technique\",\"name\":\"Consistent hashing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Consistent_hashing\",\"https://www.wikidata.org/wiki/Q1757218\",\"https://www.google.com/search?kgmid=/m/07crkq\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q49008\",\"@type\":\"Thing\",\"description\":\"positive integer with exactly two divisors, 1 and itself\",\"name\":\"Prime number\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Prime_number\",\"https://www.wikidata.org/wiki/Q49008\",\"https://www.google.com/search?kgmid=/m/05x5j\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q28865\",\"@type\":\"Thing\",\"description\":\"general-purpose programming language\",\"name\":\"Python\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Python_(programming_language)\",\"https://www.wikidata.org/wiki/Q28865\",\"https://www.google.com/search?kgmid=/m/05z1_\"]},{\"@id\":\"https://www.wikidata.org/wiki/Q498186\",\"@type\":\"Thing\",\"description\":\"true when either but not both inputs are true\",\"name\":\"Exclusive or\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Exclusive_or\",\"https://www.wikidata.org/wiki/Q498186\",\"https://www.google.com/search?kgmid=/m/0qkmj\"]}],\"name\":\"How does modulo hashing pick a server for a key?\",\"url\":\"https://cogore.com/blog/modulo-hashing\"},{\"@id\":\"https://cogore.com/blog/modulo-hashing#article\",\"@type\":\"BlogPosting\",\"about\":[{\"@id\":\"https://www.wikidata.org/wiki/Q1799665\"},{\"@id\":\"https://www.wikidata.org/wiki/Q183427\"}],\"author\":{\"@id\":\"https://cogore.com/#organization\"},\"citation\":[{\"@type\":\"CreativeWork\",\"name\":\"OpenJDK java.util.HashMap source\",\"url\":\"https://github.com/openjdk/jdk/blob/master/src/java.base/share/classes/java/util/HashMap.java\"},{\"@type\":\"CreativeWork\",\"name\":\"Dynamo: Amazon's Highly Available Key-value Store\",\"url\":\"https://www.allthingsdistributed.com/files/amazon-dynamo-sosp2007.pdf\"},{\"@type\":\"CreativeWork\",\"name\":\"A Fast, Minimal Memory, Consistent Hash Algorithm (Lamping and Veach)\",\"url\":\"https://arxiv.org/abs/1406.2294\"},{\"@type\":\"CreativeWork\",\"name\":\"CLUSTER KEYSLOT | Redis\",\"url\":\"https://redis.io/docs/latest/commands/cluster-keyslot/\"},{\"@type\":\"CreativeWork\",\"name\":\"Consistent hashing - Wikipedia\",\"url\":\"https://en.wikipedia.org/wiki/Consistent_hashing\"},{\"@type\":\"CreativeWork\",\"name\":\"Rendezvous hashing - Wikipedia\",\"url\":\"https://en.wikipedia.org/wiki/Rendezvous_hashing\"},{\"@type\":\"CreativeWork\",\"name\":\"Redis Cluster specification\",\"url\":\"https://redis.io/docs/latest/operate/oss_and_stack/reference/cluster-spec/\"},{\"@type\":\"CreativeWork\",\"name\":\"Math (Java Platform SE 8)\",\"url\":\"https://docs.oracle.com/javase/8/docs/api/java/lang/Math.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Data model (Python reference)\",\"url\":\"https://docs.python.org/3/reference/datamodel.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Command line and environment (Python docs)\",\"url\":\"https://docs.python.org/3/using/cmdline.html\"},{\"@type\":\"CreativeWork\",\"name\":\"The Java Language Specification, Chapter 15: Expressions\",\"url\":\"https://docs.oracle.com/javase/specs/jls/se17/html/jls-15.html\"},{\"@type\":\"CreativeWork\",\"name\":\"Expressions (Python reference)\",\"url\":\"https://docs.python.org/3/reference/expressions.html\"}],\"dateModified\":\"2026-12-27\",\"datePublished\":\"2026-12-24\",\"description\":\"How does modulo hashing pick a server? Hash the key, then take the remainder by N. Going from 4 to 5 servers moves 80% of keys. Learn when to switch schemes.\",\"headline\":\"How does modulo hashing pick a server for a key?\",\"inLanguage\":\"en\",\"isPartOf\":{\"@id\":\"https://cogore.com/blog/modulo-hashing#webpage\"},\"keywords\":[\"modulo hashing\"],\"mainEntityOfPage\":{\"@id\":\"https://cogore.com/blog/modulo-hashing#webpage\"},\"mentions\":[{\"@id\":\"https://www.wikidata.org/wiki/Q207440\"},{\"@id\":\"https://www.wikidata.org/wiki/Q477202\"},{\"@id\":\"https://www.wikidata.org/wiki/Q1757218\"},{\"@id\":\"https://www.wikidata.org/wiki/Q49008\"},{\"@id\":\"https://www.wikidata.org/wiki/Q28865\"},{\"@id\":\"https://www.wikidata.org/wiki/Q498186\"}],\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"wordCount\":2964},{\"@id\":\"https://cogore.com/#website\",\"@type\":\"WebSite\",\"inLanguage\":\"en\",\"name\":\"Cogore\",\"publisher\":{\"@id\":\"https://cogore.com/#organization\"},\"url\":\"https://cogore.com/\"},{\"@id\":\"https://cogore.com/#organization\",\"@type\":\"Organization\",\"knowsAbout\":[{\"@type\":\"Thing\",\"description\":\"organized collection of data in computing\",\"name\":\"Database\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database\",\"https://www.wikidata.org/wiki/Q8513\",\"https://www.google.com/search?kgmid=/m/02bc6\"]},{\"@type\":\"Thing\",\"description\":\"NoSQL database management software\",\"name\":\"Redis\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Redis\",\"https://www.wikidata.org/wiki/Q2136322\",\"https://www.google.com/search?kgmid=/m/09gnj_f\"]},{\"@type\":\"Thing\",\"description\":\"software interface between computers and/or programs\",\"name\":\"API\",\"sameAs\":[\"https://en.wikipedia.org/wiki/API\",\"https://www.wikidata.org/wiki/Q165194\",\"https://www.google.com/search?kgmid=/m/0z5n\"]},{\"@type\":\"Thing\",\"description\":\"property of a system to handle a growing amount of work by adding resources to the system\",\"name\":\"Scalability\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Scalability\",\"https://www.wikidata.org/wiki/Q727490\",\"https://www.google.com/search?kgmid=/m/019c4v\"]},{\"@type\":\"Thing\",\"description\":\"maximum rate of production or the maximum rate at which something can be processed\",\"name\":\"Network throughput\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Network_throughput\",\"https://www.wikidata.org/wiki/Q1383412\",\"https://www.google.com/search?kgmid=/m/07lw3\"]},{\"@type\":\"Thing\",\"description\":\"layer in the Internet ecosystem addressing bottlenecks\",\"name\":\"Content delivery network\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Content_delivery_network\",\"https://www.wikidata.org/wiki/Q72588\",\"https://www.google.com/search?kgmid=/m/03l9cn\"]},{\"@type\":\"Thing\",\"description\":\"free and open-source relational database management system\",\"name\":\"PostgreSQL\",\"sameAs\":[\"https://en.wikipedia.org/wiki/PostgreSQL\",\"https://www.wikidata.org/wiki/Q192490\",\"https://www.google.com/search?kgmid=/m/05ynw\"]},{\"@type\":\"Thing\",\"description\":\"open source data stream processing platform\",\"name\":\"Apache Kafka\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Apache_Kafka\",\"https://www.wikidata.org/wiki/Q16235208\",\"https://www.google.com/search?kgmid=/m/0zmynvd\"]},{\"@type\":\"Thing\",\"description\":\"mechanism that limits the lifespan of data in a computer or network\",\"name\":\"Time to live\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Time_to_live\",\"https://www.wikidata.org/wiki/Q673213\",\"https://www.google.com/search?kgmid=/m/07qzc\"]},{\"@type\":\"Thing\",\"description\":\"method of access restriction against automated systems or unauthorized users\",\"name\":\"rate limiting\",\"sameAs\":[\"https://www.wikidata.org/wiki/Q121366924\"]},{\"@type\":\"Thing\",\"description\":\"set of techniques to improve the distribution of workloads across multiple computing resources\",\"name\":\"Load balancing\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Load_balancing_(computing)\",\"https://www.wikidata.org/wiki/Q575614\",\"https://www.google.com/search?kgmid=/g/120x6v6f\"]},{\"@type\":\"Thing\",\"description\":\"unit of work performed within a database management system\",\"name\":\"Database transaction\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Database_transaction\",\"https://www.wikidata.org/wiki/Q848010\",\"https://www.google.com/search?kgmid=/m/01h_k7\"]},{\"@type\":\"Thing\",\"description\":\"cache of database connections maintained by the database\",\"name\":\"Connection pool\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Connection_pool\",\"https://www.wikidata.org/wiki/Q1126239\",\"https://www.google.com/search?kgmid=/m/06xtxy\"]},{\"@type\":\"Thing\",\"description\":\"open source message broker, sometimes referred to as \\\"Rabbit\\\"\",\"name\":\"RabbitMQ\",\"sameAs\":[\"https://en.wikipedia.org/wiki/RabbitMQ\",\"https://www.wikidata.org/wiki/Q2081413\",\"https://www.google.com/search?kgmid=/m/0bhc0tk\"]},{\"@type\":\"Thing\",\"description\":\"process in a computer system where entries in a cache are replaced or removed\",\"name\":\"Cache invalidation\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Cache_invalidation\",\"https://www.wikidata.org/wiki/Q5015977\",\"https://www.google.com/search?kgmid=/m/058dvsr\"]},{\"@type\":\"Thing\",\"description\":\"collection of loosely coupled services used to build computer applications\",\"name\":\"Microservices\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Microservices\",\"https://www.wikidata.org/wiki/Q18344624\",\"https://www.google.com/search?kgmid=/m/011spz0k\"]},{\"@type\":\"Thing\",\"description\":\"type of function that maps data of arbitrary size to data of fixed size\",\"name\":\"Hash function\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Hash_function\",\"https://www.wikidata.org/wiki/Q183427\",\"https://www.google.com/search?kgmid=/m/03l5h\"]},{\"@type\":\"Thing\",\"description\":\"amount of search traffic an information retrieval system receives during one second\",\"name\":\"Queries per second\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Queries_per_second\",\"https://www.wikidata.org/wiki/Q3414243\",\"https://www.google.com/search?kgmid=/m/0b6f041\"]},{\"@type\":\"Thing\",\"description\":\"consistency model used in distributed computing to achieve high availability\",\"name\":\"Eventual consistency\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Eventual_consistency\",\"https://www.wikidata.org/wiki/Q6125872\",\"https://www.google.com/search?kgmid=/m/05thqp\"]},{\"@type\":\"Thing\",\"description\":\"transport protocol providing reliable, ordered byte streams over IP\",\"name\":\"Transmission Control Protocol\",\"sameAs\":[\"https://en.wikipedia.org/wiki/Transmission_Control_Protocol\",\"https://www.wikidata.org/wiki/Q8803\",\"https://www.google.com/search?kgmid=/m/07hzk\"]}],\"name\":\"Cogore\",\"url\":\"https://cogore.com/\"}]}"
tags:
  - modulo hashing
  - consistent hashing
  - caching
  - hash tables
  - load balancing
  - distributed systems
title: How does modulo hashing pick a server for a key?
updatedDate: "2026-12-27"
---

**Modulo hashing picks a server in two steps: a hash function turns the key into an integer, then hash mod N gives a zero-based index from 0 to N-1 (remainder 2 is the third server). It's cheap, and it spreads keys evenly when the hash is good. Going from 4 servers to 5 keeps only 1 key in 5 in place, so 80% of keys move.**

A cache tier that picks a node with hash(key) % N works until a node joins or dies. Then the hit rate falls, each miss becomes a database read, and the database pays for the change.

The same arithmetic picks a bucket inside an in-process hash table and a node in a server pool. With it you can predict the share of keys that move, the load that lands on the database, and the point where another scheme fits better.

> **Key Takeaways**
> - Modulo moves N times the minimum share of keys: 80% against 20% at 5 nodes, about 91% against 9% from 10 to 11.
> - Losing 1 of 5 cache nodes at a 95% hit rate lifts database reads from 500 to 8,100 req/s.
> - No modulus fixes a weak hash or a hot key, so compare max node load with the mean.
> - Plain modulo fits a fixed N or offline resharding, but live changes need hash slots, consistent, rendezvous or jump hash.

## What is modulo hashing, and how does it pick a bucket or server?

Modulo hashing hashes a key to an integer, divides that integer by N, and uses the remainder, from 0 to N-1, as the index of a bucket or server. Remainder 2 means the third bucket or server. Different keys can share a remainder.

Assume N = 4 servers and two keys whose hashes are 1,234,566 and 8.

```text
step 1: hash("user:17") = 1,234,566
step 2: 1,234,566 mod 4 = 2   -> index 2, the third server

step 1: hash("user:90") = 8
step 2: 8 mod 4 = 0           -> index 0, the first server
```

A hash table runs the same two steps, and the index picks a slot in an array of buckets. A [caching](https://cogore.com/learn) pool does it over a list of nodes instead of an array.

Two keys can also share a hash value. Every hash function has collisions. Once keys outnumber buckets, at least two keys must share a remainder too.

The hash step decides whether load spreads evenly. The remainder only divides whatever integers it receives, and a hot key lands on one bucket whatever N is.

Java's HashMap shows both steps in real code. In the [OpenJDK HashMap source](https://github.com/openjdk/jdk/blob/master/src/java.base/share/classes/java/util/HashMap.java), `hash()` returns `(h = key.hashCode()) ^ (h >>> 16)`, and its comment says it "spreads (XORs) higher bits of hash to lower". The bucket index is `(n - 1) & hash`, and the table length is always a power of two.

For that n, the mask gives the same result as a remainder. The mask keeps only the low bits, so without the XOR, hash codes that differ only in their high bits would share a bucket.

## What does modulo hashing do when the server count changes?

When the server count changes, modulo hashing sends most keys to a different server: going from N to N+1 servers moves N/(N+1) of the keys, and going from N to N-1 moves (N-1)/N.

A key stays on its server only if its remainder is the same under both divisors, so k mod N must equal k mod (N+1). Take N = 4 and N = 5 and list keys 0 to 19. That range is one full period, because 4 × 5 = 20.

```text
key    0  1  2  3  4  5  6  7  8  9 10 11 12 13 14 15 16 17 18 19
mod 4  0  1  2  3  0  1  2  3  0  1  2  3  0  1  2  3  0  1  2  3
mod 5  0  1  2  3  4  0  1  2  3  4  0  1  2  3  4  0  1  2  3  4
stays  Y  Y  Y  Y  .  .  .  .  .  .  .  .  .  .  .  .  .  .  .  .
```

Keys 0, 1, 2 and 3 keep their index. The other 16 move, so 16/20 = 80% of the keys change server.

### The general formula

For N to N+1, the remainders match only for keys whose remainder is below N. Each such remainder occurs once per period of N(N+1) consecutive keys, which gives N keys kept out of N(N+1):

```text
kept  = N / (N(N+1)) = 1/(N+1)
moved = 1 - 1/(N+1)  = N/(N+1)

3 to 4:   3/4   = 75%
4 to 5:   4/5   = 80%
10 to 11: 10/11 = about 91%
```

For N to N-1 the period is N(N-1) and N-1 keys are kept. The kept share is 1/N and the moved share is (N-1)/N. Removing one of 5 servers (5 to 4) moves 4/5, which is again 80%.

### Against the minimum

A new server only needs to take over its fair share of the keys, which is 1/(N+1). For 4 to 5 that is 20%, so the remainder method moves 80% against a minimum of 20%, four times the necessary work.

The ratio is N. At 10 servers, adding an eleventh moves about 91% of keys when 9% would do.

Removal works the same way. A lost server's keys must move, and that is 1/N of them, 20% for 5 to 4. The other 60% move for no reason.

These fractions assume the integers fed to the modulo are spread evenly, which is what a well-mixed hash produces. The formula doesn't promise anything about other key sets.

The [comparison of modulo hash and consistent hash](https://cogore.com/vs/modulo-hash-vs-consistent-hash) counts the keys that move when a fourth node joins under each scheme.

## What happens to the database when a cache node disappears?

When a cache node disappears under modulo hashing, most keys map to a node that never held them, those requests miss, and the misses land on the database. Moved keys are cold keys, and cold keys are cache misses.

Assume 5 cache nodes, 10,000 req/s, a 95% hit rate and a database that answers 1,000 req/s. Before the failure, 5% of requests miss:

```text
Before (5 nodes):
  database load = 0.05 x 10,000 = 500 req/s
  500 / 1,000 = 50% of database capacity
```

Now one node dies and N goes from 5 to 4. With evenly spread keys, 80% of keys now map to a node that never held them, and those requests miss. The other 20% still hit at the old 95% rate.

```text
After (4 nodes):
  miss rate     = 0.2 x 5% + 0.8 x 100% = 0.01 + 0.80 = 81%
  database load = 0.81 x 10,000 = 8,100 req/s
  8,100 / 1,000 = 8.1x database capacity
```

The database saturates first. Its queue grows, p99 climbs, and requests start to time out. Each moved key misses once, and the database read then stores it on its new node.

The arithmetic assumes the new owner holds none of the moved keys and that the database caps refill speed. The miss rate falls only as fast as the database can answer reads, and the database is already past its limit.

Each fix has a cost:

- Headroom: size the database to survive a node loss. Here that means about 8,100 req/s of capacity.
- Ramped traffic: shift traffic to the new layout in steps. Recovery takes longer.
- Request coalescing: send one read per key to the database and make the other callers for that key wait. It doesn't help unless several callers ask for the same key at once.
- Load shedding: reject the misses above what the database can answer, so it stays under 1,000 req/s. Those users get errors.
- A different scheme: use one that moves only about 1/N of the keys, so a node loss misses on just that share.

The [Cogore sandbox](https://cogore.com/sandbox) is a deterministic simulator, so the same board gives the same result.

## Does the modulus matter: power of two or prime?

The modulus matters only when keys have structure, and the rule is arithmetic: keys spaced by a stride `s` land in at most `N / gcd(s, N)` distinct buckets. Prime numbers have no special power here.

Start with a decimal analogy. `H(x) = x % 10` turns any whole number into a value from 0 to 9. Taking a number mod 10 keeps only its last digit, so every key ending in 0 lands in bucket 0.

A power-of-two `N` does the same in binary. `k mod 2^b` keeps only the low `b` bits of `k`. Memory addresses aligned to 16 bytes have four zero low bits, so with `N = 16` every one of them lands in bucket 0.

```text
N = 8, stride 4: keys 0, 4, 8, 12, 16, 20 -> buckets 0, 4, 0, 4, 0, 4
  distinct buckets = 8 / gcd(4, 8) = 8 / 4 = 2

N = 7, stride 4: keys 0, 4, 8, 12, 16, 20, 24 -> buckets 0, 4, 1, 5, 2, 6, 3
  distinct buckets = 7 / gcd(4, 7) = 7 / 1 = 7
```

A prime `N` shares no factor with most strides, so evenly spaced keys fill every bucket. A prime isn't required if the hash already mixes the bits, because mixed bits leave no stride to collide on. A prime also costs a real division, where a power of two needs a single bit mask.

A mixing step before the modulo removes the stride for any `N`.

Server pools follow the same arithmetic. In modulo hashing, `N` is the node count, and you choose it by capacity: 8 nodes because 8 nodes carry the load. Keep the count and fix the hash.

With a mixed hash, 8 nodes is fine. With raw sequential IDs handed out in steps of 4, `gcd(4, 8) = 4` and only 2 of the 8 nodes receive traffic. Hot keys skew load under any modulus, which is a separate problem from stride.

## Why does a good modulus not fix a bad hash or a hot key?

A good modulus can't fix a bad hash or a hot key, because balance depends on three separate things: the hash function, the modulus and the key set. Modulo hashing only does the last step, the remainder, on whatever integers it receives.

Start with the hash. If it returns the low bits of sequential IDs, or maps similar strings to nearby integers, the remainder inherits that clustering.

A poor hash function does not act like a random number generator, so the keys do not spread evenly. Use a hash built to mix bits, so a one-bit change in the key flips about half the output bits.

The key set is the second cause. One key always maps to one node, whatever the modulus is.

```text
Assume 5 nodes, 10,000 req/s total, one key takes 4,000 req/s.
Rest: 10,000 - 4,000 = 6,000 req/s, spread evenly: 6,000 / 5 = 1,200 req/s per node
Hot node:    4,000 + 1,200 = 5,200 req/s
Other nodes: 1,200 req/s each (4 nodes)
Gap: 5,200 / 1,200 = 4.3x
Mean: 10,000 / 5 = 2,000 req/s, so max / mean = 5,200 / 2,000 = 2.6
```

Key counts per node can look equal while req/s differ by 4.3x.

To measure balance, hash a sample of real keys and collect two tables, weighting each key by its request rate for servers:

- Keys per bucket, and separately req/s per node.
- Max divided by mean for each. A value of 1.0 is perfect.
- The heaviest 5 to 10 keys by req/s.
- For a hash table, the distribution of chain lengths per bucket.

A high max/mean on req/s with a flat key count points to a hot key. A high max/mean on key count points to the hash or the modulus.

Each hot-key fix has a cost:

- Local cache in front of the node: reads can be stale until the entry expires.
- Replicate the key to several nodes: every write must update each copy, and the copies use more memory.
- Split it into suffix keys (`key#0` to `key#3`): reads must pick a suffix or merge them, and each suffix starts with its own cache miss.

## When should you use consistent hashing, rendezvous hashing or hash slots instead?

Switch from plain modulo hashing to hash slots, consistent hashing, rendezvous hashing or jump hash once N changes at runtime, and choose among them by the state you can afford to keep and the failures you must survive.

| Scheme | Keys moved on resize | State to keep | Failure behavior |
| --- | --- | --- | --- |
| Plain modulo | N/(N+1) when adding | N and node order | Remap wave across all nodes |
| Fixed hash slots | Only migrated slots | Slot-to-node map | Lost node's slots must be reassigned |
| Consistent hashing, virtual nodes | About 1/N | Ring of tokens | Keys go to ring successors |
| Rendezvous hashing | Only the leaving node's keys | Node list | Its keys spread over survivors |
| Jump consistent hash | New bucket's share, 1/(N+1) | Just N | Only the last bucket can leave |

**Fixed hash slots.** The [Redis Cluster specification](https://redis.io/docs/latest/operate/oss_and_stack/reference/cluster-spec/) computes a key's slot as "the CRC16 of the key modulo 16384". You pay with a slot-to-node map and a migration process.

On any Redis Cluster you can run `CLUSTER KEYSLOT user:42`. Redis documents [the CLUSTER KEYSLOT command](https://redis.io/docs/latest/commands/cluster-keyslot/) as returning "an integer identifying the hash slot the specified key hashes to", a number from 0 to 16383. The node that owns that slot serves the key.

**Consistent hashing.** [Wikipedia's consistent hashing summary](https://en.wikipedia.org/wiki/Consistent_hashing) is that when the table is resized, "only n/m keys need to be remapped on average", with n keys and m slots, a 1/m share. [Dynamo's paper](https://www.allthingsdistributed.com/files/amazon-dynamo-sosp2007.pdf) says its partitioning "relies on consistent hashing", and each node gets "multiple points in the ring" (virtual nodes) to even out load. The cost is ring state.

**Rendezvous hashing.** [Rendezvous hashing](https://en.wikipedia.org/wiki/Rendezvous_hashing), also called highest random weight hashing, scores every node against the key and picks the top score. A leaving node only loses the keys it won, and there is no ring to store. Lookup costs one hash per node, so 100 nodes means 100 hashes per request.

**Jump consistent hash.** [Its authors, Lamping and Veach](https://arxiv.org/abs/1406.2294), say it "requires no storage" and that its main limitation is that buckets "must be numbered sequentially". A dead node in the middle can't be dropped without renumbering, which suits storage shards better than cache nodes that fail at random.

Best for:

- Fixed hash slots: stores that migrate data between nodes on purpose.
- Consistent hashing: caches where nodes join and fail at random.
- Rendezvous hashing: small node sets where you want no ring state.
- Jump consistent hash: shards that grow or shrink only at the end.

Plain modulo hashing is still the right choice in three cases, each with its failure mode:

- N never changes at runtime: the first resize remaps N/(N+1) of the keys at once.
- Offline resharding: you rebuild the store in a maintenance window, and the cost is downtime for the rebuild.
- In-process hash tables: a resize rehashes in your own heap with no remote cold misses, but skewed keys still unbalance buckets.

To practice caching and partitioning designs on deterministic boards, try the [Cogore challenges](https://cogore.com/challenges).

## Frequently asked questions

### Is modulo hashing the same as the division method?

Yes, for integer keys. The division method computes h(k) = k mod m, which is the modulo step of modulo hashing. Hash tables use it to pick a bucket, and server pools use the same remainder to pick a node.

### Why does hash(key) % N sometimes return a negative number?

[Java's % operator](https://docs.oracle.com/javase/specs/jls/se17/html/jls-15.html) returns a negative result whenever the hash is negative, because the remainder takes the sign of the dividend. Use [Math.floorMod(hash, n)](https://docs.oracle.com/javase/8/docs/api/java/lang/Math.html), whose result has the sign of the divisor n, so it lands in 0 to n-1.

[Python's % operator](https://docs.python.org/3/reference/expressions.html) already returns a non-negative result for a positive modulus.

### Do I need a cryptographic hash such as SHA-256 for modulo hashing?

No. Even spread needs a function that mixes input bits well, so patterned keys don't pile into a few buckets. Collision resistance against an attacker doesn't change how evenly keys spread across N servers.

### Why does Python's hash() send the same key to a different server after a restart?

[Python salts str and bytes hashes](https://docs.python.org/3/reference/datamodel.html) with a random value in each process, so hash() can change after a restart. Setting [PYTHONHASHSEED](https://docs.python.org/3/using/cmdline.html) to a fixed integer pins the seed. For shard choice, use a stable hash function that returns the same integer in every process.

## Build a cache in front of a database and watch it saturate

Before you resize a cache pool or plan for a node loss, multiply the request rate by the share of keys that will move. Compare that miss load with what the database behind the cache can answer.

To try the simulator, [play the first level](https://cogore.com/play/signal-01). You place parts on a board, run the deterministic simulation and fix what breaks until every target passes. The same design always returns the same result, so you can change one part, rerun and compare the two runs.

The [level map](https://cogore.com/map) shows what comes after, and the [concepts index](https://cogore.com/learn) covers caching and partitioning.

## Sources

[OpenJDK java.util.HashMap source](https://github.com/openjdk/jdk/blob/master/src/java.base/share/classes/java/util/HashMap.java) · [Redis Cluster specification](https://redis.io/docs/latest/operate/oss_and_stack/reference/cluster-spec/) · [CLUSTER KEYSLOT | Redis](https://redis.io/docs/latest/commands/cluster-keyslot/) · [Consistent hashing - Wikipedia](https://en.wikipedia.org/wiki/Consistent_hashing) · [Dynamo: Amazon's Highly Available Key-value Store](https://www.allthingsdistributed.com/files/amazon-dynamo-sosp2007.pdf) · [Rendezvous hashing - Wikipedia](https://en.wikipedia.org/wiki/Rendezvous_hashing) · [A Fast, Minimal Memory, Consistent Hash Algorithm (Lamping…](https://arxiv.org/abs/1406.2294) · [The Java Language Specification, Chapter 15: Expressions](https://docs.oracle.com/javase/specs/jls/se17/html/jls-15.html). Every other source is linked where the article cites it.

Facts checked on 21 December 2026 against 12 sources.
