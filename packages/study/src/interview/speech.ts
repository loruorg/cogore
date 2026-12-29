import type { Case } from "./schema.ts";

export const voices = {
  design: "sarah",
  debugging: "george",
  estimation: "alice",
  research: "daniel",
  leadership: "matilda",
  spoken: "liam",
} as const;

const small =
  "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split(
    " ",
  );
const tens = "zero ten twenty thirty forty fifty sixty seventy eighty ninety".split(" ");
function integer(n: number): string {
  if (n < 20) return small[n] ?? "";
  if (n < 100)
    return [tens[Math.floor(n / 10)], n % 10 ? small[n % 10] : ""].filter(Boolean).join("-");
  for (const [scale, name] of [
    [1e12, "trillion"],
    [1e9, "billion"],
    [1e6, "million"],
    [1000, "thousand"],
    [100, "hundred"],
  ] as const) {
    if (n >= scale)
      return `${integer(Math.floor(n / scale))} ${name}${n % scale ? ` ${integer(n % scale)}` : ""}`;
  }
  throw new Error("Check the number in the interview script.");
}

const terms: Record<string, string> = {
  Cogore: "KOG-or",
  NVMe: "N V M E",
  NVLink: "N V Link",
  GPU: "G P U",
  GPUs: "GPUs",
  CPU: "C P U",
  vCPU: "virtual C P U",
  bf16: "B float sixteen",
  BF16: "B float sixteen",
  fp32: "F P thirty-two",
  fp8: "F P eight",
  FP32: "F P thirty-two",
  FP8: "F P eight",
  FP4: "F P four",
  FP64: "F P sixty-four",
  H100: "H one hundred",
  NVML: "N V M L",
  PCIe: "P C I express",
  E4M3: "E four M three",
  E5M2: "E five M two",
  GiB: "gibibytes",
  MiB: "mebibytes",
  GB: "gigabytes",
  Gbit: "gigabits",
  TB: "terabytes",
  MB: "megabytes",
  kB: "kilobytes",
  KB: "kilobytes",
  MW: "megawatts",
  MWh: "megawatt hours",
  kW: "kilowatts",
  GWh: "gigawatt hours",
  W: "watts",
  ms: "milliseconds",
  USD: "U S dollars",
  FLOP: "floating point operations",
  FLOPs: "floating point operations",
  GFLOPs: "giga flops",
  p99: "P ninety-nine",
  p95: "P ninety-five",
  p50: "P fifty",
  "90th": "ninetieth",
  KV: "key value",
  VMs: "virtual machines",
  VM: "virtual machine",
  MFU: "M F U",
  TTFT: "time to first token",
  TPOT: "time per output token",
  SwiGLU: "swish G L U",
  MQA: "M Q A",
  BPE: "B P E",
  RLHF: "R L H F",
  GRPO: "G R P O",
  DPO: "D P O",
  PPO: "P P O",
  SFT: "S F T",
  RL: "R L",
  HBM: "H B M",
  QK: "Q K",
  SGD: "S G D",
  RMS: "R M S",
  SMs: "S Ms",
  AUC: "A U C",
};

/** Expand the units before the numbers so a byte rate cannot sound like a bit rate. */
export function pronounce(text: string): string {
  return text
    .replaceAll("moments of Adam,", "moments of the Adam optimizer,")
    .replaceAll("the random number state", "the state of the random number generator")
    .replaceAll(/\b1e-(\d+)\b/g, "ten to the power of minus $1")
    .replaceAll(/ - /g, " minus ")
    .replaceAll(/ -(?=\d)/g, " minus ")
    .replaceAll(") / ", ") divided by ")
    .replaceAll("D/H", "D divided by H")
    .replaceAll(/\$|\x60/g, "")
    .replaceAll(/10\^\{?(\d+)\}?/g, "ten to the power of $1 ")
    .replaceAll(/\\sqrt\{([^}]+)\}/g, " the square root of $1 ")
    .replaceAll(/\\cdot|\\times|(?<=\d) x (?=\d)/g, " times ")
    .replaceAll("\\log", "log")
    .replaceAll("2(1-0.35)", "2 times (1 minus 0.35)")
    .replaceAll("±", " plus or minus ")
    .replaceAll("+", " plus ")
    .replaceAll("=", " equals ")
    .replaceAll("%", " percent")
    .replaceAll(/(?<=\d):(?=\d)/g, " to ")
    .replaceAll(/(?<=\d)\s*\/\s*(?=[\dn])/g, " divided by ")
    .replaceAll(/\/s\b/g, " per second")
    .replaceAll("/hour", " per hour")
    .replaceAll(/(\d+) s\b/g, "$1 seconds")
    .replaceAll("µs", "microseconds")
    .replaceAll(/(\d+)B\b/g, "$1 billion")
    .replaceAll(/(\d+)M\b/g, "$1 million")
    .replaceAll(/USD (\d+(?:,\d{3})*(?:\.\d+)?)( million| billion)?/g, "$1$2 dollars")
    .replaceAll(/\b\w+\b/g, (word) => (Object.hasOwn(terms, word) ? (terms[word] ?? word) : word))
    .replaceAll(
      /\b(per|one|(?<![.\d])1) (terabyte|gigabyte|megabyte|kilobyte|gibibyte|mebibyte|millisecond|second|watt|dollar)s\b/g,
      "$1 $2",
    )
    .replaceAll(/\b\d+(?:,\d{3})*(?:\.\d+)?\b/g, (number) => {
      const [whole, decimal] = number.replaceAll(",", "").split(".");
      return (
        integer(Number(whole)) +
        (decimal ? ` point ${[...decimal].map((n) => small[Number(n)]).join(" ")}` : "")
      );
    })
    .replaceAll(/\s+/g, " ")
    .trim();
}

export function caseLines(item: Case) {
  return {
    open: item.prompt,
    example: item.walkthrough[0]?.text.split("\n\n")[0] ?? "",
    ...Object.fromEntries(item.plan.map((step, index) => [`phase${index}`, step.cue])),
    ...Object.fromEntries(item.clarify.map((entry, index) => [`ask${index}`, entry.answer])),
    ...Object.fromEntries(
      item.turns.flatMap((entry, index) => [
        [`turn${index}`, entry.ask],
        [`answer${index}`, entry.answer],
      ]),
    ),
  };
}

export function spokenLines(item: {
  prompt: string;
  strong: readonly string[];
  followUps: readonly string[];
}) {
  return {
    open: item.prompt,
    example: item.strong.join(" "),
    ...Object.fromEntries(item.followUps.map((text, index) => [`turn${index}`, text])),
  };
}
