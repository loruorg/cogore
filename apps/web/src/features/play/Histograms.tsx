import type { TestReport } from "@cogore/schema";
import { useEffect, useState } from "react";
import { type ApiTypes, api } from "../../lib/api";
import { accountsEnabled } from "../../lib/features";
import type { Translate } from "../../lib/i18n";
import { metricValue } from "../../lib/metrics";
import { localDB } from "../../state/local";
import { bucketKey, uniqueKeys } from "./report-keys";

type Bucket = ApiTypes["HistogramBucket"];
type Histograms = ApiTypes["Histograms"];

/**
 * The level's global histograms. The report asks for them only after a test, so a first
 * visit sends no request. Guests see their place too; only signed-in runs add data. The
 * last copy stays in IndexedDB for offline use, and an error hides the section.
 */
export function useHistograms(levelRef: string | null): Histograms | null {
  const [data, setData] = useState<Histograms | null>(null);
  useEffect(() => {
    if (!accountsEnabled || !levelRef || levelRef.startsWith("daily:")) return;
    let current = true;
    void (async () => {
      const db = await localDB().catch(() => null);
      const cached = await db?.get("histograms", levelRef).catch(() => undefined);
      if (cached && current) setData(cached);
      if (!navigator.onLine) return;
      const response = await api
        .GET("/v1/levels/{id}/histograms", {
          params: { path: { id: levelRef } },
          signal: AbortSignal.timeout(5_000),
        })
        .catch(() => null);
      if (!response?.response.ok || !response.data) return;
      if (current) setData(response.data);
      await db?.put("histograms", response.data).catch(() => {});
    })();
    return () => {
      current = false;
    };
  }, [levelRef]);
  return data;
}

const bucketOf = (buckets: Bucket[], value: number) =>
  buckets.findIndex(
    (bucket, index) =>
      (value >= bucket.lower && value < bucket.upper) ||
      (bucket.lower === bucket.upper && value === bucket.lower) ||
      (index === buckets.length - 1 && value >= bucket.upper),
  );

/** Three small histograms (cost, p99, parts) with the player's bin marked "You". */
export function ReportHistograms({
  data,
  report,
  t,
}: {
  data: Histograms;
  report: TestReport;
  t: Translate;
}) {
  const rows = (
    [
      ["cost", t("report.histogram.cost"), data.cost, report.costUsdMonth],
      ["p99", t("report.histogram.p99"), data.p99, report.p99Ms],
      ["parts", t("report.histogram.parts"), data.parts, report.parts],
    ] as const
  ).filter(([, , buckets]) => buckets.length > 0);
  if (rows.length === 0) return null;
  return (
    <section className="report-histograms" aria-label={t("report.histogram.title")}>
      <h3>{t("report.histogram.title")}</h3>
      <div className="report-histogram-grid">
        {rows.map(([metric, name, buckets, value]) => {
          // A value under the first bin sits in the first bin.
          const mine = Math.max(0, bucketOf([...buckets], value));
          const most = Math.max(...buckets.map((bucket) => bucket.count), 1);
          const total = buckets.reduce((sum, bucket) => sum + bucket.count, 0);
          // Lower is better for cost, p99 and parts: the player beats every run in a higher bin.
          const worse = buckets.slice(mine + 1).reduce((sum, b) => sum + b.count, 0);
          const share = total > 0 ? Math.round((worse / total) * 100) : 0;
          // The caption already says "Parts", so the count needs no unit (and no plural).
          const shown = metric === "parts" ? String(value) : metricValue(metric, value);
          return (
            <figure key={metric} className="report-histogram" data-metric={metric}>
              <figcaption>
                <span>{name}</span>
                <span className="tabular">{shown}</span>
              </figcaption>
              <svg
                viewBox={`0 0 ${buckets.length * 10} 40`}
                preserveAspectRatio="none"
                role="img"
                aria-label={t("report.histogram.you", { metric: name, value: shown, share })}
              >
                {buckets.map((bucket, index, all) => {
                  const height = Math.max(2, (bucket.count / most) * 32);
                  return (
                    <rect
                      key={uniqueKeys(all, bucketKey)[index]}
                      x={index * 10 + 1}
                      y={36 - height}
                      width={8}
                      height={height}
                      data-you={index === mine || undefined}
                    />
                  );
                })}
                <path d={`M0 36.5H${buckets.length * 10}`} />
              </svg>
              <span
                className="report-histogram-you"
                style={{ insetInlineStart: `${((mine + 0.5) / buckets.length) * 100}%` }}
                aria-hidden="true"
              >
                {t("report.histogram.youShort")}
              </span>
            </figure>
          );
        })}
      </div>
    </section>
  );
}
