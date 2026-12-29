import { given } from "../drill/drill.ts";
import { num } from "../drill/number.ts";
import { problem } from "./question.ts";

export const infrastructure = {
  "uplink-ratio": problem(
    "cluster-network-fabrics",
    "All servers send traffic out of the rack. By what factor does their total link speed exceed the uplink capacity?",
    "times",
    "All links run at their stated speed in one direction. No traffic stays in the rack.",
    "This ratio limits how much bandwidth each server gets when all servers send at once.",
    (r) => {
      const hosts = r.pick([24, 32, 40, 48, 64]);
      const rate = r.pick([100, 200, 400]);
      const links = r.pick([2, 4, 6, 8]);
      const uplink = rate * 2;
      const answer = (hosts * rate) / (links * uplink);
      return {
        given: [
          given("Servers", hosts),
          given("Per server", rate, "Gb/s"),
          given("Uplinks", links),
          given("Per uplink", uplink, "Gb/s"),
        ],
        answer,
        steps: [
          `Servers can send ${hosts} × ${rate} = ${num(hosts * rate)} Gb/s.`,
          `The uplinks carry ${links} × ${uplink} = ${num(links * uplink)} Gb/s.`,
          `The ratio is ${num(hosts * rate)} / ${num(links * uplink)} ≈ ${num(answer)} times.`,
        ],
      };
    },
  ),
  "checkpoint-copy": problem(
    "checkpoint-storage",
    "How long does it take to copy one checkpoint across the network?",
    "s",
    "The link limits the transfer. Its useful share excludes protocol overhead. One byte is eight bits.",
    "The copy must finish before the next save or checkpoints will pile up.",
    (r) => {
      const size = r.pick([80, 140, 320, 560, 1120]);
      const rate = r.pick([25, 50, 100, 200]);
      const share = r.pick([60, 75, 80, 90]);
      const effective = (rate * share) / 100;
      const answer = (size * 8) / effective;
      return {
        given: [
          given("Checkpoint", size, "GB"),
          given("Link", rate, "Gb/s"),
          given("Useful share", share, "%"),
        ],
        answer,
        steps: [
          `Convert bytes to bits. ${num(size)} GB × 8 = ${num(size * 8)} Gb.`,
          `The link carries ${rate} × ${share / 100} = ${effective} Gb/s of checkpoint data.`,
          `The copy takes ${num(size * 8)} / ${effective} ≈ ${num(answer)} s.`,
        ],
      };
    },
  ),
  "checkpoint-retention": problem(
    "checkpoint-storage",
    "How much storage do you need to keep every checkpoint in the retention period?",
    "TB",
    "All saves are complete copies. Count a save at the end of each interval, with none at the start.",
    "Shorter intervals reduce lost training time but increase storage use.",
    (r) => {
      const size = r.pick([80, 160, 480, 960]);
      const minutes = r.pick([15, 20, 30, 60]);
      const days = r.pick([2, 3, 5, 7]);
      const count = (days * 1440) / minutes;
      const answer = (count * size) / 1000;
      return {
        given: [
          given("Per save", size, "GB"),
          given("Interval", minutes, "min"),
          given("Retention", days, "days"),
        ],
        answer,
        steps: [
          `Keep ${days} × 1,440 / ${minutes} = ${num(count)} saves.`,
          `The saves use ${num(count)} × ${size} / 1,000 ≈ ${num(answer)} TB.`,
        ],
      };
    },
  ),
  "log-retention": problem(
    "cluster-observability",
    "You keep only a sample of request logs. How much data do you write in one day?",
    "GB",
    "Traffic stays constant for 24 hours. The record size includes all fields after compression.",
    "The daily volume sets the cost of keeping enough history to investigate a failure.",
    (r) => {
      const requests = r.pick([2000, 5000, 15000, 40000]);
      const sample = r.pick([1, 5, 10, 25]);
      const bytes = r.pick([250, 500, 800, 1200]);
      const rate = (requests * sample) / 100;
      const answer = (rate * bytes * 86400) / 1e9;
      return {
        given: [
          given("Traffic", requests, "requests/s"),
          given("Sample", sample, "%"),
          given("Record", bytes, "bytes"),
        ],
        answer,
        steps: [
          `Keep ${num(requests)} × ${sample / 100} = ${num(rate)} records each second.`,
          `Write ${num(rate)} × ${num(bytes)} = ${num(rate * bytes)} bytes/s.`,
          `Multiply by 86,400 seconds and divide by a billion to get ${num(answer)} GB.`,
        ],
      };
    },
  ),
  "power-budget": problem(
    "power-and-cooling",
    "How many more servers can you switch on without exceeding the rack power limit?",
    "servers",
    "Only power limits the rack. Each new server draws its peak power.",
    "A rack can run out of power while it still has room for servers.",
    (r) => {
      const cap = r.pick([40, 60, 80, 100]);
      const current = r.pick([12, 16, 20, 25]);
      const server = r.pick([1800, 2500, 3200, 4000]);
      const left = (cap - current) * 1000;
      const answer = Math.floor(left / server);
      return {
        given: [
          given("Rack limit", cap, "kW"),
          given("Existing load", current, "kW"),
          given("New server", server, "W"),
        ],
        answer,
        steps: [
          `The rack has ${cap} − ${current} = ${cap - current} kW free, or ${num(left)} W.`,
          `Divide ${num(left)} by ${num(server)} and round down to ${answer} servers.`,
        ],
      };
    },
  ),
  "electricity-bill": problem(
    "power-and-cooling",
    "How much does the site pay for electricity during one training run?",
    "USD",
    "Site power includes cooling. Power and price stay constant, with no fixed fees.",
    "Each hour that a stalled run holds the site at full power adds to the bill.",
    (r) => {
      const mw = r.pick([2, 5, 8, 12, 20]);
      const hours = r.pick([24, 48, 72, 120, 240]);
      const cents = r.pick([5, 8, 10, 12]);
      const kwh = mw * 1000 * hours;
      const answer = (kwh * cents) / 100;
      return {
        given: [
          given("Site power", mw, "MW"),
          given("Run time", hours, "h"),
          given("Price per kWh", cents / 100, "USD"),
        ],
        answer,
        steps: [
          `The site uses ${num(mw * 1000)} kW × ${hours} h = ${num(kwh)} kWh.`,
          `Electricity costs ${num(kwh)} × ${cents / 100} = ${num(answer)} USD.`,
        ],
      };
    },
  ),
  "agent-bill": problem(
    "agent-cost-and-latency",
    "An agent pays different rates for input and output. What does the full batch of tasks cost?",
    "USD",
    "Token counts include all calls in a task. No tokens get a cache discount.",
    "The larger part of the bill tells you where cutting tokens saves the most money.",
    (r) => {
      const count = r.pick([1000, 5000, 10000, 20000]);
      const input = r.pick([4000, 10000, 25000, 50000]);
      const output = r.pick([500, 1000, 2000, 4000]);
      const price = r.pick([1, 2, 3, 5]);
      const out = price * r.pick([3, 4, 5]);
      const read = (count * input * price) / 1e6;
      const write = (count * output * out) / 1e6;
      const answer = read + write;
      return {
        given: [
          given("Tasks", count),
          given("Input per task", input, "tokens"),
          given("Output per task", output, "tokens"),
          given("Per million in", price, "USD"),
          given("Per million out", out, "USD"),
        ],
        answer,
        steps: [
          `Input costs ${num(count)} × ${num(input)} × ${price} / 1 million = ${num(read)} USD.`,
          `Output costs ${num(count)} × ${num(output)} × ${out} / 1 million = ${num(write)} USD.`,
          `Together they cost ${num(read)} + ${num(write)} = ${num(answer)} USD.`,
        ],
      };
    },
  ),
};
