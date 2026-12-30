import { amount, bytes, num, type Tool } from "./tool";

const day = 86_400;
export const requests: Tool = {
  id: "requests-per-second-calculator",
  title: "Requests per second (QPS) calculator",
  description:
    "Turn daily active users into average and peak requests per second, servers, storage and bandwidth, with each step of the estimate written out.",
  lead: "This is the back-of-the-envelope estimate of a system design interview. Start with the users and end with the servers and the disk.",
  fields: [
    { id: "users", label: "Daily active users", value: 2_000_000, min: 1, max: 1e11 },
    { id: "reads", label: "Reads per user and day", value: 30, min: 0, max: 1e7 },
    { id: "writes", label: "Writes per user and day", value: 1, min: 0, max: 1e7 },
    { id: "peak", label: "Peak factor", value: 3, min: 1, max: 1000 },
    { id: "rate", label: "Requests per second for 1 vCPU", value: 1000, min: 0.01, max: 1e7 },
    { id: "cores", label: "vCPU in one server", value: 4, min: 1, max: 1024 },
    { id: "use", label: "Target CPU use", value: 60, min: 1, max: 100, unit: "%" },
    { id: "size", label: "Size of one item", value: 400, min: 0.001, max: 1e9, unit: "KB" },
    { id: "copies", label: "Copies of each item", value: 3, min: 1, max: 100 },
  ],
  calculate(v) {
    const daily = v.users * (v.reads + v.writes);
    const average = daily / day;
    const top = average * v.peak;
    const cores = top / (v.rate * (v.use / 100));
    const servers = Math.max(1, Math.ceil(cores / v.cores)) + 1;
    const stored = v.users * v.writes * v.size * 1e3 * v.copies;
    const sent = ((v.users * v.reads) / day) * v.peak * v.size * 1e3 * 8;
    const disk = (value: number) =>
      value >= 1e15
        ? amount(value / 1e15, "PB")
        : value >= 1e12
          ? amount(value / 1e12, "TB")
          : bytes(value);
    return {
      rows: [
        { label: "Peak requests per second", value: num(top) },
        { label: "Average requests per second", value: num(average) },
        { label: "Servers, with one spare", value: num(servers, 6) },
        { label: "New storage in a day", value: disk(stored) },
        { label: "New storage in a year", value: disk(stored * 365) },
        { label: "Peak traffic to users", value: amount(sent / 1e9, "Gbps") },
      ],
      steps: [
        `Requests in a day: ${num(v.users, 6)} × ${num(v.reads + v.writes)} = ${num(daily)}.`,
        `Average: ${num(daily)} / 86,400 s = ${num(average)} each second. Peak: × ${num(v.peak)} = ${num(top)}.`,
        `CPU: ${num(top)} / (${num(v.rate)} × ${v.use / 100}) = ${num(cores)} vCPU, or ${num(servers - 1, 6)} servers and one spare.`,
        `Storage: ${num(v.users, 6)} × ${num(v.writes)} × ${num(v.size)} KB × ${num(v.copies)} copies = ${disk(stored)} a day.`,
      ],
    };
  },
  text: `## The method

A day has 86,400 seconds. Divide the requests of a day by it and you have the average rate. For a fast estimate, use 100,000 seconds: the answer is about 14 percent low, which is close enough to choose a design.

Traffic is not flat. Multiply the average by a peak factor of 2 to 3 for a daily cycle, and by more for launches and live events. Size the servers for the peak.

## From requests to servers

One vCPU serves a number of requests each second that depends on the work of one request. A compiled API service in the simulator of Cogore serves 3,333, a Node.js service 1,000. Keep a margin: at 60 percent CPU use, a short spike does not make a long queue. Add one server so that the rest carry the load when one fails.

## Storage and bandwidth

Storage grows with writes, size and copies. Bandwidth grows with reads and size. A cache or a CDN changes the bandwidth of your servers, not the traffic to the users.`,
  examples: [
    { name: "100,000 users, 20 reads", values: { users: 100_000, reads: 20 } },
    { name: "2 million users, 30 reads", values: {} },
    { name: "50 million users, 30 reads", values: { users: 50_000_000 } },
    { name: "500 million users, 50 reads", values: { users: 500_000_000, reads: 50 } },
  ],
  faq: [
    {
      question: "How do I calculate requests per second from daily active users?",
      answer:
        "Multiply the users by the requests of one user in a day and divide by 86,400. Then multiply by a peak factor of 2 to 3.",
    },
    {
      question: "How many requests per second is 1 million a day?",
      answer: "About 11.6 on average, and about 35 at a peak of 3 times the average.",
    },
    {
      question: "Are QPS and RPS the same?",
      answer:
        "Both count work in one second. RPS counts requests to a service, and QPS counts queries, often to a database or a search index. One request can make several queries.",
    },
  ],
  lessons: ["requirements-to-numbers", "estimation-out-loud", "one-machine-first"],
  labs: ["load-latency"],
};
