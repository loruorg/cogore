# System design: <name of the system>

## 1. Goal and limits (5 minutes)

- Users and what they do first:
- The one action that must work:
- Out of scope:
- Target: p99 latency of <ms> for <action>
- Target: error rate below <percent>
- Budget: <USD> a month
- Data that must never be lost:

## 2. Numbers (7 minutes)

| Quantity | Arithmetic | Result |
|---|---|---|
| Average requests/s | users x requests a day / 86,400 | |
| Peak requests/s | average x 3 | |
| Reads to writes | | |
| Bytes of one response | | |
| Peak traffic | peak requests/s x bytes x 8 | |
| New storage a day | writes a day x bytes x copies | |
| Servers | peak / (requests/s of one server x 0.6), plus 1 | |

The number that decides the design:

## 3. API and data (5 minutes)

- Calls (name, input, output):
- Main records and their keys:
- Queries that must be fast, with the index for each:

## 4. The whole path (8 minutes)

client -> <edge> -> <service> -> <store>

| Box | Its one job | State it owns | Load at peak | Capacity |
|---|---|---|---|---|
| | | | | |

The first box that fills up:

## 5. One or two parts in depth (12 minutes)

| Choice | Option A | Option B | Pick and reason |
|---|---|---|---|
| | | | |

## 6. Failure and change (8 minutes)

| Fault | What the user sees | What the system does |
|---|---|---|
| One server stops | | |
| The database primary stops | | |
| A dependency is slow | | |
| Traffic is 10 times the peak | | |

- How I see a fault (metric, limit, who gets the alarm):
- How I release a change and take it back:
- What I would cut first:
