import { given } from "../drill/drill.ts";
import { num } from "../drill/number.ts";
import { problem } from "./question.ts";

export const data = {
  "crawl-yield": problem(
    "web-crawl-to-text",
    "How many training tokens remain after the text filter?",
    "tokens",
    "The filter removes a share of the bytes. The average token size applies to the text that remains.",
    "The token count tells you how much more text to collect before training.",
    (r) => {
      const size = r.pick([80, 120, 240, 600, 800]);
      const keep = r.pick([15, 25, 40, 60]);
      const bytes = r.pick([3, 4, 5]);
      const kept = (size * keep) / 100;
      const answer = (kept * 1e9) / bytes;
      return {
        given: [
          given("Raw text", size, "GB"),
          given("Bytes kept", keep, "%"),
          given("Bytes per token", bytes),
        ],
        answer,
        steps: [
          `Keep ${size} × ${keep / 100} = ${kept} GB of text.`,
          `Divide ${num(kept * 1e9)} bytes by ${bytes} to get ${num(answer)} tokens.`,
        ],
      };
    },
  ),
  "duplicate-pairs": problem(
    "exact-and-near-duplicates",
    "How many pairs must a filter check if it compares every two pages in a group?",
    "pairs",
    "Each pair counts once. A page never matches against itself.",
    "Doubling the group size nearly quadruples the cost of checking for duplicates.",
    (r) => {
      const pages = r.range(100, 2000, 50);
      const answer = (pages * (pages - 1)) / 2;
      return {
        given: [given("Pages", pages)],
        answer,
        steps: [
          `Each page has ${num(pages - 1)} other pages to check.`,
          `Each pair appears twice. Count ${num(pages)} × ${num(pages - 1)} / 2 = ${num(answer)} pairs.`,
        ],
      };
    },
  ),
  "context-budget": problem(
    "prompts-and-context",
    "How many complete passages fit in the prompt if you reserve space for the reply?",
    "passages",
    "The fixed prompt includes all instructions and separators. Each passage has the same length.",
    "An extra passage can force the model to stop before it finishes the reply.",
    (r) => {
      const window = r.pick([8192, 16384, 32768]);
      const fixed = r.pick([600, 1200, 2000]);
      const reply = r.pick([1024, 2048, 3072]);
      const size = r.pick([250, 400, 512, 750]);
      const left = window - fixed - reply;
      const answer = Math.floor(left / size);
      return {
        given: [
          given("Context", window, "tokens"),
          given("Fixed prompt", fixed, "tokens"),
          given("Reply", reply, "tokens"),
          given("Passage", size, "tokens"),
        ],
        answer,
        steps: [
          `Remove the prompt and reply from the budget. ${num(window)} − ${num(fixed)} − ${num(reply)} = ${num(left)} tokens.`,
          `Divide ${num(left)} by ${size} and round down to ${answer} passages.`,
        ],
      };
    },
  ),
  "packed-batches": problem(
    "packing-and-document-masks",
    "How many training steps does one pass through the data take? Count the last partial batch.",
    "steps",
    "Each full batch has the same share of useful tokens. Padding takes up the rest.",
    "Better packing lets the same GPUs finish a pass in fewer steps.",
    (r) => {
      const tokens = r.pick([20e9, 50e9, 120e9, 400e9]);
      const batch = r.pick([1e6, 2e6, 4e6]);
      const used = r.pick([75, 80, 90, 96]);
      const useful = (batch * used) / 100;
      const answer = Math.ceil(tokens / useful);
      return {
        given: [
          given("Data", tokens, "tokens"),
          given("Batch", batch, "tokens"),
          given("Useful share", used, "%"),
        ],
        answer,
        steps: [
          `Each step uses ${num(batch)} × ${used / 100} = ${num(useful)} data tokens.`,
          `Divide ${num(tokens)} by ${num(useful)} and round up to ${num(answer)} steps.`,
        ],
      };
    },
  ),
  "image-patches": problem(
    "images-to-tokens",
    "How many tokens does an image need at one token per square patch?",
    "tokens",
    "The patches cover the image without overlap. There are no extra tokens.",
    "Doubling both sides of the image takes four times the context space.",
    (r) => {
      const width = r.pick([512, 768, 1024, 1536, 2048]);
      const height = r.pick([384, 512, 768, 1024]);
      const side = r.pick([16, 32]);
      const answer = (width / side) * (height / side);
      return {
        given: [
          given("Width", width, "px"),
          given("Height", height, "px"),
          given("Patch side", side, "px"),
        ],
        answer,
        steps: [
          `Across the image, ${num(width)} / ${side} = ${width / side} patches. Down the image, ${num(height)} / ${side} = ${height / side}.`,
          `The grid has ${width / side} × ${height / side} = ${num(answer)} tokens.`,
        ],
      };
    },
  ),
  "vector-table": problem(
    "vector-search",
    "How much memory does a vector database need for the raw vectors in all copies?",
    "GB",
    "Each copy holds every vector. Exclude row IDs, metadata and the search index.",
    "If the vectors exceed RAM, you can compress them or split the table across machines.",
    (r) => {
      const rows = r.pick([1e6, 5e6, 10e6, 25e6]);
      const width = r.pick([384, 768, 1024, 1536]);
      const bytes = r.pick([2, 4]);
      const copies = r.pick([2, 3]);
      const per = width * bytes;
      const answer = (rows * per * copies) / 1e9;
      return {
        given: [
          given("Vectors", rows),
          given("Values per vector", width),
          given("Bytes per value", bytes),
          given("Total copies", copies),
        ],
        answer,
        steps: [
          `One vector needs ${num(width)} × ${bytes} = ${num(per)} bytes.`,
          `All copies need ${num(rows)} × ${num(per)} × ${copies} / 1 billion = ${num(answer)} GB.`,
        ],
      };
    },
  ),
  "index-probes": problem(
    "vector-search",
    "A database searches only the nearest groups in a vector index. How many vectors does it scan per query?",
    "vectors",
    "The groups have equal sizes. The search reads every vector in each selected group.",
    "A wider search can find more matches, but each query reads more data.",
    (r) => {
      const rows = r.pick([2e6, 10e6, 40e6, 80e6]);
      const groups = r.pick([1000, 2000, 4000, 8000]);
      const probes = r.pick([4, 8, 16, 32]);
      const answer = (rows / groups) * probes;
      return {
        given: [given("Vectors", rows), given("Groups", groups), given("Groups searched", probes)],
        answer,
        steps: [
          `Each group holds ${num(rows)} / ${num(groups)} = ${num(rows / groups)} vectors.`,
          `Scan ${probes} × ${num(rows / groups)} = ${num(answer)} vectors.`,
        ],
      };
    },
  ),
};
