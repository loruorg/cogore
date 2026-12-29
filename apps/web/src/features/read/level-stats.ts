import { type ApiTypes, api } from "../../lib/api";

type Bucket = ApiTypes["HistogramBucket"];
type Metric = "cost" | "p99" | "parts";
interface Setup {
  level: string;
  names: Record<Metric, string>;
  text: { runs: string; chart: string; offline: string; empty: string; error: string };
}

const fill = (text: string, values: Record<string, string>) =>
  text.replace(/\{(\w+)\}/g, (whole, name: string) => values[name] ?? whole);
const number = (value: number, digits: number) =>
  value.toLocaleString(document.documentElement.lang || "en", { maximumFractionDigits: digits });

/** Bucket edges in the units of the play report: USD/mo, ms or s, and a part count. */
export function edgeText(metric: Metric, value: number): string {
  if (metric === "parts") return number(value, 0);
  if (metric === "cost") return `${number(value, value < 10 ? 2 : 0)} USD/mo`;
  return value >= 1000 ? `${number(value / 1000, 1)} s` : `${number(value, value < 10 ? 1 : 0)} ms`;
}

const svg = (name: string, attributes: Record<string, string | number>) => {
  const node = document.createElementNS("http://www.w3.org/2000/svg", name);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, String(value));
  return node;
};

function chart(metric: Metric, buckets: Bucket[], setup: Setup): HTMLElement {
  const most = buckets.reduce((top, bucket) => (bucket.count > top.count ? bucket : top));
  const peak = Math.max(most.count, 1);
  const figure = document.createElement("figure");
  figure.className = "level-stat";
  figure.dataset.metric = metric;
  const caption = document.createElement("figcaption");
  const name = document.createElement("span");
  name.textContent = setup.names[metric];
  const runs = document.createElement("span");
  runs.className = "tabular";
  runs.textContent = fill(setup.text.runs, {
    count: number(
      buckets.reduce((sum, bucket) => sum + bucket.count, 0),
      0,
    ),
  });
  caption.append(name, runs);
  const width = buckets.length * 10;
  const picture = svg("svg", {
    viewBox: `0 0 ${width} 40`,
    preserveAspectRatio: "none",
    role: "img",
    "aria-label": fill(setup.text.chart, {
      metric: setup.names[metric],
      low: edgeText(metric, most.lower),
      high: edgeText(metric, most.upper),
    }),
  });
  buckets.forEach((bucket, index) => {
    const height = Math.max(2, (bucket.count / peak) * 34);
    picture.append(svg("rect", { x: index * 10 + 1, y: 37 - height, width: 8, height }));
  });
  picture.append(svg("path", { d: `M0 38H${width}` }));
  const range = document.createElement("p");
  range.className = "level-stat-range tabular";
  range.setAttribute("aria-hidden", "true");
  const low = document.createElement("span");
  low.textContent = edgeText(metric, buckets[0]?.lower ?? 0);
  const high = document.createElement("span");
  high.textContent = edgeText(metric, buckets.at(-1)?.upper ?? 0);
  range.append(low, high);
  figure.append(caption, picture, range);
  return figure;
}

/**
 * Player results for the level page. The request goes out only when the section comes
 * near the screen, so the first paint makes no API call. Guests see the same results.
 */
export function mountLevelStats(): void {
  const section = document.querySelector<HTMLElement>("[data-level-stats]");
  const note = section?.querySelector<HTMLElement>("[data-stats-note]");
  const charts = section?.querySelector<HTMLElement>("[data-stats-charts]");
  if (!section || !note || !charts) return;
  const setup = JSON.parse(section.dataset.levelStats ?? "{}") as Setup;
  let busy = false;
  let done = false;
  const load = async () => {
    if (busy || done) return;
    if (!navigator.onLine) {
      note.textContent = setup.text.offline;
      return;
    }
    busy = true;
    try {
      const response = await api.GET("/v1/levels/{id}/histograms", {
        params: { path: { id: setup.level } },
        signal: AbortSignal.timeout(5_000),
      });
      if (!response.response.ok || !response.data) throw new Error("No results");
      done = true;
      const data = response.data;
      const rows = (["cost", "p99", "parts"] as const).filter((metric) => data[metric].length > 0);
      if (rows.length === 0) {
        note.textContent = setup.text.empty;
        return;
      }
      charts.replaceChildren(...rows.map((metric) => chart(metric, data[metric], setup)));
      note.hidden = true;
    } catch {
      note.textContent = setup.text.error;
    } finally {
      busy = false;
    }
  };
  addEventListener("online", () => void load());
  const near = new IntersectionObserver(
    (entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      near.disconnect();
      void load();
    },
    { rootMargin: "200px 0px" },
  );
  near.observe(section);
}
