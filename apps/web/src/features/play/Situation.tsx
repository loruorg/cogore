import type { MessageKey } from "@cogore/i18n";
import type {
  BoardSnapshot,
  BuiltLevel,
  CostLine,
  PartSpec,
  PriceTable,
  TestReport,
} from "@cogore/schema";
import type { CSSProperties } from "react";
import { type Translate, useMessages } from "../../lib/i18n";
import { className, metricValue, targetText } from "../../lib/metrics";
import { partTitle } from "../../lib/part-text";
import { Count } from "./Count";
import { causeText } from "./causes";
import {
  type BillRow,
  billRows,
  bottleneckStep,
  type Capacity,
  limitingPart,
  partCapacity,
  roundRate,
  staticInvoice,
  type TrafficRow,
  trafficRows,
} from "./situation-data";

type BoardParts = Pick<BoardSnapshot, "parts" | "zones">;

const whole = (value: number) => Math.round(value).toLocaleString("en");
const money = (value: number) =>
  value.toLocaleString("en", { maximumFractionDigits: value < 10 ? 2 : 0 });

/** True for board levels outside the Path lab: they have traffic, parts and a bill. */
export function hasSituation(level: BuiltLevel): boolean {
  return (
    level.spec.lab?.kind !== "path" &&
    !level.spec.orderPuzzle &&
    !level.spec.estimate &&
    !level.spec.choose
  );
}

/** "2,000 req/s · 95% reads", with "up to 8,000 req/s" when the rate rises. */
export function trafficText(row: TrafficRow, t: Translate): string {
  const parts = [metricValue("throughput", row.rate)];
  if (row.peak > row.rate * 1.01)
    parts.push(t("play.situation.peak", { rate: metricValue("throughput", row.peak) }));
  parts.push(
    row.readRatio >= 0.999
      ? t("play.situation.allReads")
      : row.readRatio <= 0.001
        ? t("play.situation.allWrites")
        : t("play.situation.reads", { share: Math.round(row.readRatio * 100) }),
  );
  return parts.join(" · ");
}

/** "1,000 reads/s": a capacity with two significant digits and its unit. */
export function capacityText(capacity: Capacity, t: Translate): string {
  const n = whole(roundRate(capacity.rate));
  return capacity.unit === "reads"
    ? t("play.unit.readsPerSecond", { n })
    : capacity.unit === "writes"
      ? t("play.unit.writesPerSecond", { n })
      : t("play.unit.requestsPerSecond", { n });
}

const assumeKeys = {
  reads: "play.situation.assumeReads",
  writes: "play.situation.assumeWrites",
  requests: "play.situation.assumeRequests",
} as const;
/** What a capacity assumes: the CPU of the part and the CPU time of one operation. */
export function assumeText(capacity: Capacity, t: Translate, locale: string): string {
  const number = new Intl.NumberFormat(locale, { maximumSignificantDigits: 2 });
  return t(assumeKeys[capacity.unit], {
    vcpu: number.format(capacity.vcpu),
    ms: number.format((capacity.vcpu * 1000) / capacity.rate),
  });
}

export interface LimitLine {
  text: string;
  /** The hardware and the cost of one operation, when the line states a rate. */
  assumes?: string;
  /** "hot": this part holds the flow back now; "idle": a fact, no live problem. */
  state: "hot" | "idle";
  partId: string;
}

/**
 * The part that limits flow. The live cause chain names it when a goal fails. Before the
 * first live check, the part with the lowest capacity stands in, hot when the traffic is
 * above its capacity.
 */
export function limitLine(
  level: BuiltLevel,
  board: BoardParts,
  catalog: readonly PartSpec[],
  report: TestReport | null,
  label: (id: string) => string,
  t: Translate,
  locale = "en",
): LimitLine | null {
  const traffic = trafficRows(level.spec);
  const readRatio = traffic[0]?.readRatio ?? 1;
  const step = bottleneckStep(report, board);
  const capacityOf = (id: string) => {
    const part = board.parts.find((item) => item.id === id);
    return part
      ? partCapacity(
          part,
          catalog.find((spec) => spec.id === part.type),
          readRatio,
        )
      : null;
  };
  const sentence = (capacity: Capacity) =>
    t("play.situation.capacity", {
      part: label(capacity.partId),
      rate: capacityText(capacity, t),
    });
  if (step?.partId) {
    const capacity = capacityOf(step.partId);
    if (capacity && (step.metric === "cpu" || step.metric === "queue"))
      return {
        text: sentence(capacity),
        assumes: assumeText(capacity, t, locale),
        state: "hot",
        partId: step.partId,
      };
    return {
      text: causeText(
        t,
        step,
        label(step.partId),
        () => t("report.limit.general"),
        (metric) => {
          const target = report?.targets.find((item) => item.metric === metric && !item.pass);
          return target ? targetText(target) : null;
        },
      ),
      state: "hot",
      partId: step.partId,
    };
  }
  const limiter = limitingPart(board, catalog, readRatio);
  if (!limiter) return null;
  const demand = traffic.reduce((sum, row) => sum + row.rate, 0);
  return {
    text: sentence(limiter),
    assumes: assumeText(limiter, t, locale),
    state: !report && demand > limiter.rate * 1.02 ? "hot" : "idle",
    partId: limiter.partId,
  };
}

function billLabel(row: BillRow, label: (id: string) => string, t: Translate): string {
  const source = row.source;
  let name: string;
  if (source.kind === "host") {
    const values = { cpu: money(source.host.vcpu), ram: money(source.host.ramGb) };
    name =
      source.host.kind === "vps"
        ? t("play.bill.vps", values)
        : source.host.kind === "ded"
          ? t("play.bill.dedicated", values)
          : partTitle(t, source.item);
  } else if (source.kind === "part") {
    name = source.partId ? label(source.partId) : partTitle(t, source.type);
  } else {
    const usage = t(`play.bill.usage.${source.usage}` as MessageKey);
    name = source.partId ? `${label(source.partId)} · ${usage}` : usage;
  }
  return row.count > 1 ? t("play.bill.count", { name, count: row.count }) : name;
}

/** A small state glyph: a triangle for hot, a tick for pass, a cross for fail. */
export function StateGlyph({ state }: { state: "hot" | "pass" | "fail" | "idle" }) {
  if (state === "idle")
    return <span className="state-glyph" data-state="idle" aria-hidden="true" />;
  return (
    <svg className="state-glyph" data-state={state} viewBox="0 0 16 16" aria-hidden="true">
      <path
        d={
          state === "hot"
            ? "M8 2.5L14 13H2ZM8 7V9.5M8 11.2V11.3"
            : state === "pass"
              ? "M3.5 8.5L6.5 11.5L12.5 5"
              : "M4.5 4.5L11.5 11.5M11.5 4.5L4.5 11.5"
        }
      />
    </svg>
  );
}

const MAX_BILL_ROWS = 4;

/**
 * The bill: one row per invoice line ("VPS 2 vCPU · 8 GB  16 USD/mo"), then the total against
 * the budget with a small meter. Free lines drop out; more than four rows fold into one.
 */
export function Bill({
  invoice,
  total,
  board,
  catalog,
  budget,
  checked,
  label,
}: {
  invoice: readonly CostLine[];
  total: number;
  board: BoardParts;
  catalog: readonly PartSpec[];
  budget: number | null;
  /** True when the total comes from a check, so the budget state is known. */
  checked: boolean;
  label: (id: string) => string;
}) {
  const { t } = useMessages();
  const rows = billRows(invoice, board, catalog);
  const shownRows =
    rows.length > MAX_BILL_ROWS
      ? [
          ...rows
            .slice(0, MAX_BILL_ROWS - 1)
            .map((row) => ({ key: row.key, label: billLabel(row, label, t), usd: row.usd })),
          {
            key: "more",
            label: t("play.bill.more", { count: rows.length - MAX_BILL_ROWS + 1 }),
            usd: rows.slice(MAX_BILL_ROWS - 1).reduce((sum, row) => sum + row.usd, 0),
          },
        ]
      : rows.map((row) => ({ key: row.key, label: billLabel(row, label, t), usd: row.usd }));
  const state =
    budget === null ? "idle" : checked ? (total <= budget + 1e-9 ? "pass" : "fail") : "idle";
  const fill = budget ? Math.min(1, total / budget) : 0;
  return (
    <div className="bill" data-state={state}>
      {shownRows.length > 0 && (
        <ul className="bill-lines">
          {shownRows.map((row) => (
            <li key={row.key}>
              <span className="bill-name">{row.label}</span>
              <span className="bill-cost tabular">{metricValue("cost", row.usd)}</span>
            </li>
          ))}
        </ul>
      )}
      <div className="bill-total" data-state={state}>
        {budget !== null && (
          <span
            className="bill-meter"
            aria-hidden="true"
            style={{ "--fill": fill } as CSSProperties}
          >
            <span />
          </span>
        )}
        <StateGlyph state={state} />
        <Count
          className="bill-sum tabular"
          value={total}
          format={(value) =>
            budget === null
              ? t("play.bill.total", { cost: metricValue("cost", value) })
              : t("play.bill.ofBudget", { cost: money(value), budget: metricValue("cost", budget) })
          }
        />
      </div>
    </div>
  );
}

/**
 * The situation block of the mission card: Traffic, Limit and Bill, built from the
 * level data and updated by the live check.
 */
export function Situation({
  level,
  board,
  catalog,
  prices,
  report,
  budget,
  label,
}: {
  level: BuiltLevel;
  /** The board now (the given board before the live board is ready). */
  board: BoardParts;
  catalog: readonly PartSpec[];
  prices: PriceTable;
  report: TestReport | null;
  budget: number | null;
  /** The name of a part on the board. */
  label?: (id: string) => string;
}) {
  const { t, locale } = useMessages();
  const name =
    label ??
    ((id: string) => {
      const part = board.parts.find((item) => item.id === id);
      return part ? partTitle(t, part.type) : id;
    });
  // A level of queued jobs has no request rate: the Traffic row drops out.
  const traffic = trafficRows(level.spec).filter((row) => row.peak > 0);
  const limit = limitLine(level, board, catalog, report, name, t, locale);
  const invoice = report?.invoice ?? staticInvoice(board, catalog, prices);
  const total = report?.costUsdMonth ?? invoice.reduce((sum, line) => sum + line.costUsdMonth, 0);
  const showBill = budget !== null || total > 0;
  return (
    <dl className="situation">
      {traffic.length > 0 && (
        <div className="situation-row" data-row="traffic">
          <dt>{t("play.situation.traffic")}</dt>
          <dd>
            {traffic.slice(0, 2).map((row) => (
              <span key={row.id} className="situation-line">
                {traffic.length > 1 && <span className="situation-class">{className(row.id)}</span>}
                <span className="situation-value tabular">{trafficText(row, t)}</span>
              </span>
            ))}
            {traffic.length > 2 && (
              <span className="situation-note">
                {t("play.bill.more", { count: traffic.length - 2 })}
              </span>
            )}
          </dd>
        </div>
      )}
      {limit && (
        <div className="situation-row" data-row="limit" data-state={limit.state}>
          <dt>{t("play.situation.limit")}</dt>
          <dd>
            <span className="situation-line">
              <StateGlyph state={limit.state} />
              <span>{limit.text}</span>
            </span>
            {limit.assumes && <span className="situation-note">{limit.assumes}</span>}
          </dd>
        </div>
      )}
      {showBill && (
        <div className="situation-row" data-row="bill">
          <dt>{t("play.situation.bill")}</dt>
          <dd>
            <Bill
              invoice={invoice}
              total={total}
              board={board}
              catalog={catalog}
              budget={budget}
              checked={Boolean(report)}
              label={name}
            />
          </dd>
        </div>
      )}
    </dl>
  );
}

/**
 * The cause line of a guided level: "1,900 reads/s reach Postgres. It answers about
 * 1,000." Null when the traffic fits the part with the lowest capacity.
 */
export function coachCause(
  level: BuiltLevel,
  catalog: readonly PartSpec[],
  t: Translate,
): string | null {
  const traffic = trafficRows(level.spec)[0];
  if (!traffic) return null;
  const limiter = limitingPart(level.spec.given, catalog, traffic.readRatio);
  if (!limiter) return null;
  const share =
    limiter.unit === "reads"
      ? traffic.readRatio
      : limiter.unit === "writes"
        ? 1 - traffic.readRatio
        : 1;
  const demand = traffic.rate * share;
  if (demand <= limiter.rate * 1.02) return null;
  return t("play.coach.cause", {
    rate: capacityText({ ...limiter, rate: demand }, t),
    part: partTitle(t, limiter.type),
    capacity: whole(roundRate(limiter.rate)),
  });
}
