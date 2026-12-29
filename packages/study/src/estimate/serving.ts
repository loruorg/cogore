import { given } from "../drill/drill.ts";
import { num } from "../drill/number.ts";
import { problem } from "./question.ts";

export const serving = {
  "chat-cache": problem(
    "kv-cache-memory",
    "How much KV cache does a chat service need for all active chats?",
    "GB",
    "Each chat has its own cache. The size per token includes keys and values for all layers. One GB is a million KB.",
    "This is the memory you need after you load the model weights.",
    (r) => {
      const chats = r.pick([16, 32, 48, 64, 96]);
      const context = r.pick([2000, 4000, 8000, 12000]);
      const size = r.pick([64, 128, 160, 320]);
      const total = chats * context;
      const answer = (total * size) / 1e6;
      return {
        given: [
          given("Active chats", chats),
          given("Tokens per chat", context),
          given("Cache per token", size, "KB"),
        ],
        answer,
        steps: [
          `The chats hold ${chats} × ${num(context)} = ${num(total)} tokens.`,
          `The cache needs ${num(total)} × ${size} = ${num(total * size, 6)} KB.`,
          `Divide by a million to get ${num(answer, 5)} GB.`,
        ],
      };
    },
  ),
  "prefix-savings": problem(
    "paged-and-prefix-caches",
    "All requests start with the same prompt. How many tokens of work do you save if you process it once?",
    "tokens",
    "The cache starts empty. The shared prompt stays in memory for all requests.",
    "Reusing the prompt cuts the wait for the first token of each later reply.",
    (r) => {
      const requests = r.pick([8, 16, 40, 100, 500]);
      const shared = r.pick([512, 1000, 2000, 4096]);
      const answer = (requests - 1) * shared;
      return {
        given: [given("Requests", requests), given("Shared prompt", shared, "tokens")],
        answer,
        steps: [
          `The first request fills the cache. The other ${requests - 1} requests reuse it.`,
          `Skip ${requests - 1} × ${num(shared)} = ${num(answer)} tokens.`,
        ],
      };
    },
  ),
  "answer-time": problem(
    "latency-and-goodput",
    "How long does a reader wait for the full reply, from request to last token?",
    "s",
    "After the first token, the server produces tokens at a constant rate.",
    "A fast first token can still leave a reader waiting for the end of a long answer.",
    (r) => {
      const first = r.pick([250, 500, 800, 1500]);
      const tokens = r.pick([80, 200, 320, 600, 1000]);
      const rate = r.pick([25, 40, 50, 80]);
      const rest = (tokens - 1) / rate;
      const answer = first / 1000 + rest;
      return {
        given: [
          given("First token", first, "ms"),
          given("Reply", tokens, "tokens"),
          given("Output rate", rate, "tokens/s"),
        ],
        answer,
        steps: [
          `After the first token, ${tokens - 1} tokens take ${num(tokens - 1)} / ${rate} = ${num(rest, 5)} s.`,
          `Add the initial wait. ${first / 1000} + ${num(rest, 5)} ≈ ${num(answer)} s.`,
        ],
      };
    },
  ),
  "in-flight": problem(
    "continuous-batching",
    "How many requests are in the service on average, including those in the queue?",
    "requests",
    "The service is stable. The average time includes both waiting and processing.",
    "This count helps you size the pool of connections to the service.",
    (r) => {
      const rate = r.pick([80, 200, 400, 800, 1200]);
      const time = r.pick([150, 250, 600, 750, 1500]);
      const answer = (rate * time) / 1000;
      return {
        given: [given("Arrivals", rate, "requests/s"), given("Mean time", time, "ms")],
        answer,
        steps: [
          `Each request stays for ${num(time)} / 1,000 = ${time / 1000} s on average.`,
          `Multiply the arrival rate by that time. ${num(rate)} × ${time / 1000} = ${num(answer)} requests.`,
        ],
      };
    },
  ),
  "queue-drain": problem(
    "latency-and-goodput",
    "New jobs keep arriving. How long until the queue is empty?",
    "s",
    "Jobs arrive and finish at constant rates. The workers stay busy until the queue is empty.",
    "Spare capacity sets the recovery time after a burst of traffic.",
    (r) => {
      const jobs = r.pick([1200, 3000, 8000, 24000]);
      const incoming = r.pick([100, 200, 400, 800]);
      const spare = r.pick([10, 25, 40, 50, 100]);
      const answer = jobs / spare;
      return {
        given: [
          given("Waiting", jobs, "jobs"),
          given("Arrivals", incoming, "jobs/s"),
          given("Capacity", incoming + spare, "jobs/s"),
        ],
        answer,
        steps: [
          `The queue shrinks by ${incoming + spare} − ${incoming} = ${spare} jobs each second.`,
          `It takes ${num(jobs)} / ${spare} = ${num(answer)} s to empty.`,
        ],
      };
    },
  ),
  "replica-count": problem(
    "multi-gpu-serving",
    "How many model replicas do you need at peak traffic to stay at or below the load limit?",
    "replicas",
    "Traffic splits evenly. Each replica can sustain its rated output.",
    "The unused capacity absorbs bursts that would otherwise make requests wait.",
    (r) => {
      const demand = r.pick([12000, 20000, 40000, 90000]);
      const rate = r.pick([800, 1200, 2000, 3000]);
      const load = r.pick([60, 70, 75, 80]);
      const usable = (rate * load) / 100;
      const answer = Math.ceil(demand / usable);
      return {
        given: [
          given("Peak traffic", demand, "tokens/s"),
          given("One replica", rate, "tokens/s"),
          given("Load limit", load, "%"),
        ],
        answer,
        steps: [
          `Allow ${num(rate)} × ${load / 100} = ${num(usable)} tokens/s per replica.`,
          `Divide ${num(demand)} by ${num(usable)} and round up to ${answer} replicas.`,
        ],
      };
    },
  ),
  "cache-misses": problem(
    "long-lived-prefix-stores",
    "A prompt cache sits in front of a database. How many reads reach the database each second?",
    "reads/s",
    "Each miss causes one database read. A hit causes none.",
    "The database needs enough capacity for misses even when the cache hit rate falls.",
    (r) => {
      const lookups = r.pick([5000, 12000, 40000, 50000, 100000]);
      const hit = r.pick([80, 90, 95, 98, 99]);
      const answer = (lookups * (100 - hit)) / 100;
      return {
        given: [given("Lookups", lookups, "requests/s"), given("Cache hits", hit, "%")],
        answer,
        steps: [
          `The cache misses on 100% − ${hit}% = ${100 - hit}% of requests.`,
          `The database receives ${num(lookups)} × ${(100 - hit) / 100} = ${num(answer)} reads/s.`,
        ],
      };
    },
  ),
};
