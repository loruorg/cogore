/** The caller supplies the compiled share keys from the page's i18n catalog. */
export interface ShareTextMessages {
  "share.daily.passed": string;
  "share.daily.failed": string;
  "share.level.passed": string;
  "share.level.failed": string;
  "share.challenge.passed": string;
  "share.challenge.failed": string;
  "share.metrics": string;
  "share.daily.metrics": string;
  "share.top": string;
  "share.parts.zero": string;
  "share.parts.one": string;
  "share.parts.two": string;
  "share.parts.few": string;
  "share.parts.many": string;
  "share.parts.other": string;
}

interface ShareTextNumbers {
  locale: string;
  title: string;
  pass: boolean;
  stars: 0 | 1 | 2 | 3;
  p99Ms: number;
  costUsdMonth: number;
  parts: number;
  /** An absolute canonical URL, with an optional ghost query. */
  url: string;
}

export type ShareTextInput = ShareTextNumbers &
  (
    | { kind: "level" | "challenge" }
    | {
        kind: "daily" /** The UTC day of the board, `2026-12-29`. */;
        dailyDate: string;
        topPercent?: number;
      }
  );

function format(template: string, values: Record<string, string>): string {
  return template.replace(/\{([a-zA-Z]+)\}/g, (_, key: string) => {
    if (!(key in values)) throw new Error(`Unknown share text value: ${key}`);
    return values[key] ?? "";
  });
}

export function formatShareText(input: ShareTextInput, messages: ShareTextMessages): string {
  for (const value of [input.p99Ms, input.costUsdMonth, input.parts])
    if (!Number.isFinite(value) || value < 0) throw new Error("Invalid share result number.");
  if (
    !Number.isInteger(input.parts) ||
    !Number.isInteger(input.stars) ||
    input.stars < 0 ||
    input.stars > 3
  )
    throw new Error("Invalid share count.");
  if (input.kind === "daily" && !/^\d{4}-\d{2}-\d{2}$/.test(input.dailyDate))
    throw new Error("Invalid daily date.");
  const url = new URL(input.url);
  if (
    (url.protocol !== "https:" &&
      !(url.protocol === "http:" && ["localhost", "127.0.0.1"].includes(url.hostname))) ||
    url.username ||
    url.password ||
    url.hash
  )
    throw new Error("Invalid share URL.");
  const number = (value: number, digits = 0) =>
    new Intl.NumberFormat(input.locale, {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    }).format(value);
  const values = {
    title: input.title,
    date:
      input.kind === "daily"
        ? new Intl.DateTimeFormat(input.locale, { dateStyle: "medium", timeZone: "UTC" }).format(
            Date.parse(input.dailyDate),
          )
        : "",
    stars: "★".repeat(input.stars) + "☆".repeat(3 - input.stars),
    latency:
      input.p99Ms >= 1_000 ? `${number(input.p99Ms / 1_000, 1)} s` : `${number(input.p99Ms)} ms`,
    cost: number(input.costUsdMonth, Number.isInteger(input.costUsdMonth) ? 0 : 2),
    parts: number(input.parts),
    partCount: format(
      messages[`share.parts.${new Intl.PluralRules(input.locale).select(input.parts)}`],
      { parts: number(input.parts) },
    ),
  };
  const rows = [
    format(messages[`share.${input.kind}.${input.pass ? "passed" : "failed"}`], values),
    format(messages[input.kind === "daily" ? "share.daily.metrics" : "share.metrics"], values),
  ];
  if (input.kind === "daily" && input.pass && input.topPercent !== undefined) {
    const top = input.topPercent;
    if (!Number.isFinite(top) || top < 0 || top > 100) throw new Error("Invalid share percentile.");
    const count = Math.round((100 - top) / 10);
    rows.push(
      `${"▰".repeat(count)}${"▱".repeat(10 - count)} ${format(messages["share.top"], { percent: number(top) })}`,
    );
  }
  rows.push(`${url.host}${url.pathname}${url.search}`);
  return rows.join("\n");
}
