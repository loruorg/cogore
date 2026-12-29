import type { MessageKey } from "@cogore/i18n";
import type { BuiltLevel, LevelText, PartSpec, TestReport } from "@cogore/schema";
import type { ReactNode } from "react";
import { useId } from "react";
import { type Translate, useMessages } from "../../lib/i18n";
import { metricValue } from "../../lib/metrics";
import { partTitle } from "../../lib/part-text";
import { BriefFigure } from "./BriefFigure";
import { Goals } from "./Goals";
import { firstHostFailure } from "./host-limits";
import { tutorials } from "./tutorials";

/** The one-line objective: the guide's line, else a line for the level type. */
export function objectiveLine(level: BuiltLevel, t: Translate): string {
  const guided = tutorials[level.spec.id];
  if (guided) return t(guided.objective);
  const spec = level.spec;
  if (spec.survive) return t("play.objective.waves");
  if (spec.type === "fix") return t("play.objective.incident");
  if (spec.type === "tune") {
    if (
      spec.targets.some((item) => item.metric === "hitRatio") &&
      spec.given.parts.some((part) => "sizeGb" in part.props)
    )
      return t("play.cache.capacity");
    if (spec.given.parts.some((part) => "rateLimit" in part.props && "burst" in part.props))
      return t("play.rate.limit");
    return t("play.objective.settings");
  }
  const key: MessageKey =
    spec.given.zones.filter((zone) => zone.type === "zone.host").length > 1
      ? "play.host.assignment"
      : "play.objective.connections";
  return t(key);
}

/** The full brief: the level text, the pager line, the figure and the limits. */
export function Brief({
  level,
  words,
  catalog,
  noscript = false,
}: {
  level: BuiltLevel;
  words: LevelText;
  catalog: readonly PartSpec[];
  noscript?: boolean;
}) {
  const { t } = useMessages();
  const allowed =
    level.spec.type === "tune"
      ? []
      : level.spec.limits.allowedParts.filter((type) => catalog.some((part) => part.id === type));
  const budget = level.spec.limits.budgetUsdPerMonth;
  return (
    <>
      <p>{words.brief}</p>
      {words.pager && <p className="mission-pager">{words.pager}</p>}
      <BriefFigure
        world={level.spec.world}
        span={level.spec.span}
        type={level.spec.type}
        concepts={level.spec.concepts}
        t={t}
      />
      {allowed.length > 0 && (
        <p className="mission-limits">
          {t("play.allowedParts", {
            parts: allowed.map((type) => partTitle(t, type)).join(", "),
          })}
          {level.spec.limits.maxParts !== null &&
            ` ${level.spec.limits.maxParts === 1 ? t("play.maxPart") : t("play.maxParts", { count: level.spec.limits.maxParts })}`}
          {budget !== null && ` ${t("play.budgetLimit", { budget: metricValue("cost", budget) })}`}
        </p>
      )}
      {noscript && (
        <noscript>
          <p className="mission-noscript">{t("play.noscript")}</p>
        </noscript>
      )}
    </>
  );
}

/**
 * The mission card over the board: one objective line, the situation (traffic,
 * limit, bill), the goal chips and a Details control for the full brief. Phones hide the
 * situation in the card; it opens with the brief from Details.
 */
export function MissionCard({
  level,
  words,
  report,
  testing,
  details,
  open,
  toggle,
  situation,
  budget,
  children,
}: {
  level: BuiltLevel;
  words?: LevelText;
  report: TestReport | null;
  testing: boolean;
  /** The full brief. It shows in the card when `open` is true. */
  details: ReactNode;
  open: boolean;
  /** Without a toggle (no JavaScript yet), the Details control is not drawn. */
  toggle?: () => void;
  /** The situation block. Wide screens show it in the card. */
  situation?: ReactNode;
  /** The budget for this wave. Default: the level budget. */
  budget?: number | null;
  children?: ReactNode;
}) {
  const { t } = useMessages();
  const id = useId();
  const host = firstHostFailure(report, t);
  const context =
    level.spec.type === "fix" || level.spec.lab?.kind === "path"
      ? words?.brief.match(/^.{1,110}?[.!?。！？](?:\s|$)/u)?.[0]?.trim()
      : undefined;
  return (
    <section
      className="mission-card"
      aria-label={t("play.mission")}
      data-open={open || undefined}
      data-situation={situation ? "true" : undefined}
    >
      <div className="mission-head">
        <p className="mission-objective" data-failed={host ? true : undefined}>
          {host?.explanation ?? context ?? objectiveLine(level, t)}
        </p>
        {toggle && (
          <button
            className="mission-more"
            type="button"
            aria-expanded={open}
            aria-controls={open ? id : undefined}
            onClick={toggle}
          >
            {open ? t("play.hideDetails") : t("play.details")}
          </button>
        )}
      </div>
      {situation && <div className="mission-situation">{situation}</div>}
      <Goals level={level} report={report} testing={testing} budget={budget} />
      {open && (
        <div className="mission mission-details" id={id}>
          {details}
        </div>
      )}
      {children}
    </section>
  );
}
