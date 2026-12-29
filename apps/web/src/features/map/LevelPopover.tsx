import type { MessageKey } from "@cogore/i18n";
import { useEffect, useRef } from "react";
import { Icon } from "../../components/Icon";
import type { ApiTypes } from "../../lib/api";
import type { Translate } from "../../lib/i18n";
import { metricValue } from "../../lib/metrics";
import type { MapLevel } from "./LevelMap";
import { TypeGlyph } from "./TypeGlyph";
import type { LevelState } from "./unlock";

const star = "M8 1.5L9.9 5.6L14.2 6.1L11 9.1L11.9 13.4L8 11.2L4.1 13.4L5 9.1L1.8 6.1L6.1 5.6Z";

/** The first sentence of a brief: enough to recognize the level. */
export const firstSentence = (text: string) => text.match(/^.*?[.!?](?:\s|$)/)?.[0]?.trim() ?? text;

/** One star, for a total next to a number. Decoration only. */
export function StarGlyph() {
  return (
    <svg className="map-star" viewBox="0 0 16 16" aria-hidden="true">
      <path d={star} />
    </svg>
  );
}

/** Difficulty 1 to 5 as five small bars. */
export function Difficulty({ value, t }: { value: number; t: Translate }) {
  return (
    <span className="map-difficulty" role="img" aria-label={t("map.difficulty", { value })}>
      {[1, 2, 3, 4, 5].map((step) => (
        <span key={step} data-on={step <= value} />
      ))}
    </span>
  );
}

export function Stars({ count, t }: { count: number; t: Translate }) {
  return (
    <span className="map-stars" role="img" aria-label={t("map.stars", { count })}>
      {[1, 2, 3].map((index) => (
        <svg key={index} viewBox="0 0 16 16" data-on={index <= count} aria-hidden="true">
          <path d={star} />
        </svg>
      ))}
    </span>
  );
}

/**
 * A small non-modal dialog next to a level pad (on phones, docked at the bottom).
 * It opens with focus on Play. Esc closes it and returns focus to the pad.
 */
export function LevelPopover({
  level,
  number,
  state,
  boss,
  entry,
  lockedBy,
  t,
  close,
}: {
  level: MapLevel;
  number: string;
  state: LevelState;
  boss: boolean;
  entry: ApiTypes["ProgressEntry"] | undefined;
  lockedBy: string | undefined;
  t: Translate;
  close: (returnFocus: boolean) => void;
}) {
  const play = useRef<HTMLAnchorElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    (play.current ?? heading.current)?.focus();
  }, []);
  const id = `map-pop-${level.id}`;
  const type = t(`level.type.${level.type}` as MessageKey);
  const span = level.span ? t(`map.span.${level.span}` as MessageKey) : "";
  const best = entry?.firstPassAt ? entry : undefined;
  // Every level has a read page at /l/{id}. A core boss is a stage flow with no level page.
  const page = !level.id.startsWith("boss-");
  return (
    <div
      className="map-pop"
      role="dialog"
      aria-labelledby={id}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.preventDefault();
        event.stopPropagation();
        close(true);
      }}
    >
      <div className="map-pop-head">
        <span className="map-pop-glyph" data-s={state} aria-hidden="true">
          <TypeGlyph type={level.type} />
        </span>
        <div className="map-pop-name">
          <h3 id={id} ref={heading} tabIndex={-1}>
            <span className="mono">{number}</span> {level.title}
          </h3>
          <p className="map-pop-meta">
            {boss ? `${t("map.boss")} · ` : ""}
            {type}
            {span ? ` · ${span}` : ""}
          </p>
        </div>
        <button
          className="map-pop-close"
          type="button"
          aria-label={t("map.close")}
          onClick={() => close(true)}
        >
          <Icon name="close" />
        </button>
      </div>
      <div className="map-pop-facts">
        <span className="map-pop-fact">
          {t("challenge.difficulty")}
          <Difficulty value={level.difficulty} t={t} />
        </span>
        {state === "passed" && <Stars count={entry?.stars ?? 0} t={t} />}
      </div>
      {best ? (
        <dl className="map-pop-best">
          <div>
            <dt>{t("map.bestCost")}</dt>
            <dd className="tabular">{metricValue("cost", best.bestCost)}</dd>
          </div>
          <div>
            <dt>{t("map.bestP99")}</dt>
            <dd className="tabular">{metricValue("p99", best.bestP99)}</dd>
          </div>
          <div>
            <dt>{t("map.bestParts")}</dt>
            <dd className="tabular">{best.bestParts}</dd>
          </div>
        </dl>
      ) : (
        level.brief && <p className="map-pop-brief">{firstSentence(level.brief)}</p>
      )}
      {state === "locked" && (
        <p className="map-pop-locked">
          <Icon name="lock" />
          {lockedBy ? t("map.lockedBy", { title: lockedBy }) : t("map.lockedWorld")}
        </p>
      )}
      {(state !== "locked" || page) && (
        <div className="map-pop-actions">
          {state !== "locked" && (
            <a ref={play} className="btn btn-primary map-pop-play" href={`/play/${level.id}`}>
              {t("map.play")}
              <Icon name="forward" />
            </a>
          )}
          {page && (
            <a className="btn btn-text map-pop-page" href={`/l/${level.id}`}>
              {t("map.levelPage")}
            </a>
          )}
        </div>
      )}
    </div>
  );
}
