import { formatNumber, type Locale, localePath, type Messages, message } from "@cogore/i18n";
import type { World } from "@cogore/schema";
import { type CSSProperties, useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { format } from "../../lib/i18n";
import { StagesThumb } from "../figures/StagesThumb";
import { useCountUp } from "../map/useCountUp";
import { hydrateChallengeAccount, readAccountProgress } from "./account";
import { TransportError } from "./account/transport";
import { AccountError, type AccountView, type Scope } from "./account/types";
import {
  type ChallengeData,
  type ChallengeListContent,
  type ChallengeListMessageKey,
  type ChallengeListRow,
  type ChallengeListText,
  challengeDataPath,
  fetchChallengeData,
  withChallengeData,
} from "./list-data";
import { type ChallengeIdentity, type ChallengeProgress, readProgress } from "./progress";
import { recheckProgress } from "./restore";
import { DifficultyBars, StagePad } from "./StagePad";
import { useChallengeOwner } from "./useChallengeOwner";
import "./challenges.css";

type CheckedRow = { state: "checked"; progress: ChallengeProgress | null; older: boolean };
type SavedRow =
  | CheckedRow
  | {
      state: "error";
      message:
        | "challenge.invalidProgress"
        | "challenge.unavailable"
        | "challenge.syncHistory"
        | "challenge.changed";
    };

/** A checked local result can cover a network failure, but cannot overrule server history. */
export async function refreshAccountListProgress(
  scope: Scope,
  local: AccountView | null,
): Promise<AccountView | null> {
  try {
    return (await hydrateChallengeAccount(scope)) ?? local;
  } catch (error) {
    const retryable =
      (error instanceof AccountError && error.code === "unavailable") ||
      (error instanceof TransportError &&
        (error.status === 408 || error.status === 429 || error.status >= 500)) ||
      error instanceof TypeError ||
      (error instanceof DOMException &&
        (error.name === "AbortError" || error.name === "TimeoutError"));
    if (local && retryable) return local;
    throw error;
  }
}

/** The saved attempt of one challenge, checked with the full challenge data. */
async function readCheckedProgress(
  input: Omit<Scope, "ownerId"> & { ownerId: string | null },
  current: () => boolean,
): Promise<CheckedRow | null> {
  const { ownerId, identity, challenge, prices, catalog } = input;
  if (ownerId) {
    const account: Scope = { ...input, ownerId };
    const local = await readAccountProgress(account);
    if (!current()) return null;
    const saved = await refreshAccountListProgress(account, local);
    return { state: "checked", progress: saved?.attempt.progress ?? null, older: false };
  }
  const saved = await readProgress(identity, challenge);
  if (!current()) return null;
  if (saved.progress) await recheckProgress(saved.progress, challenge, prices, undefined, catalog);
  return { state: "checked", ...saved };
}

/**
 * The saved attempt of one challenge. `load` gives the full challenge data. It runs only when
 * a saved attempt (local or on the server) needs the recheck; see `withChallengeData`.
 */
export async function readChallengeListProgress(
  input: {
    ownerId: string | null;
    identity: ChallengeIdentity;
    load: () => Promise<ChallengeData>;
  },
  current: () => boolean = () => true,
): Promise<CheckedRow | null> {
  const { load, ...scope } = input;
  return withChallengeData(
    load,
    (data) => readCheckedProgress({ ...scope, ...data }, current),
    (row) => row?.progress != null,
  );
}

export function filterChallenges<
  T extends { worlds: readonly string[]; difficulty: number; focus: string },
>(challenges: readonly T[], filters: { world: string; focus: string; difficulty: string }): T[] {
  return challenges.filter(
    (row) =>
      (!filters.world || row.worlds.includes(filters.world)) &&
      (!filters.focus || filters.focus === row.focus) &&
      (!filters.difficulty || Number(filters.difficulty) === row.difficulty),
  );
}

/** The words of one row, read from the server HTML of the list. */
function readRowText(id: string): ChallengeListText {
  const row = document.querySelector(`li[data-challenge="${CSS.escape(id)}"]`);
  const text = (selector: string) => row?.querySelector(selector)?.textContent ?? "";
  return {
    title: text("h2 a"),
    focus: text(".challenge-focus"),
    brief: text(".challenge-brief-line"),
    stages: Array.from(
      row?.querySelectorAll(".challenge-stages > li:not([data-final]) > span + span") ?? [],
      (node) => node.textContent ?? "",
    ),
  };
}

export default function ChallengeList({
  challenges,
  content,
  messages,
  locale,
  contentVersion,
  simVersion,
  dataHash,
  worldLabel,
  worldNames,
}: {
  challenges: ChallengeListRow[];
  /**
   * Server only: Astro sends no function to the browser. The browser reads the same words
   * from the server HTML, so the props carry no text, no boards and no price tables.
   */
  content?: ((id: string) => ChallengeListContent) | null;
  messages: Pick<Messages, ChallengeListMessageKey>;
  locale: Locale;
  contentVersion: string;
  simVersion: string;
  /** The hash in the name of each challenge data file. */
  dataHash: string;
  worldLabel: string;
  worldNames: Partial<Record<World, string>>;
}) {
  const { ownerId, held, ready } = useChallengeOwner();
  const t = (key: ChallengeListMessageKey) => message(key, messages);
  const number = (value: number) => formatNumber(value, locale);
  const scope = JSON.stringify([contentVersion, simVersion, ownerId, held, ready]);
  const [saved, setSaved] = useState<{ scope: string; rows: Record<string, SavedRow> }>({
    scope,
    rows: {},
  });
  const [focus, setFocus] = useState(""),
    [difficulty, setDifficulty] = useState(""),
    [world, setWorld] = useState("");
  const [rows] = useState(() =>
    challenges.map((row) => {
      const { text, levels } = content
        ? content(row.id)
        : { text: readRowText(row.id), levels: [] };
      return { ...row, ...text, levels };
    }),
  );
  // Loaded data stays for the next refresh. A failed load is tried again.
  const loaded = useRef(new Map<string, Promise<ChallengeData>>());
  const focuses = [...new Set(rows.map((row) => row.focus))];
  const worlds = [...new Set(rows.flatMap((row) => row.worlds))];
  const difficulties = [...new Set(rows.map((row) => row.difficulty))].sort((a, b) => a - b);
  useEffect(() => {
    if (!ready) return;
    let active = true;
    let running = false;
    let pending = false;
    const load = (id: string) => {
      const url = challengeDataPath(contentVersion, dataHash, id);
      let data = loaded.current.get(url);
      if (!data) {
        data = fetchChallengeData(url, id);
        loaded.current.set(url, data);
        data.catch(() => loaded.current.delete(url));
      }
      return data;
    };
    const refresh = async () => {
      pending = true;
      setSaved({ scope, rows: {} });
      if (running) return;
      running = true;
      do {
        pending = false;
        // One worker at a time keeps a long list usable on a phone.
        for (const { id } of challenges) {
          if (!active || pending) break;
          let row: SavedRow;
          try {
            const identity = { challengeId: id, contentVersion, simVersion };
            const checked = await readChallengeListProgress(
              { ownerId, identity, load: () => load(id) },
              () => active && !pending,
            );
            if (!checked) break;
            row = checked;
          } catch (error) {
            row = {
              state: "error",
              message:
                error instanceof Error && error.message === "challenge.syncHistory"
                  ? "challenge.syncHistory"
                  : error instanceof Error && error.message === "challenge.changed"
                    ? "challenge.changed"
                    : error instanceof Error && error.message === "challenge.invalidProgress"
                      ? "challenge.invalidProgress"
                      : "challenge.unavailable",
            };
          }
          if (active && !pending)
            setSaved((current) => ({ scope, rows: { ...current.rows, [id]: row } }));
        }
      } while (active && pending);
      running = false;
    };
    const reload = () => void refresh();
    reload();
    window.addEventListener("focus", reload);
    window.addEventListener("pageshow", reload);
    window.addEventListener("online", reload);
    return () => {
      active = false;
      window.removeEventListener("focus", reload);
      window.removeEventListener("pageshow", reload);
      window.removeEventListener("online", reload);
    };
  }, [challenges, contentVersion, simVersion, dataHash, scope, ownerId, ready]);
  const visible = filterChallenges(rows, { world, focus, difficulty });
  const checked = Object.values(saved.scope === scope ? saved.rows : {}).flatMap((row) =>
    row.state === "checked" && row.progress ? [row.progress] : [],
  );
  const started = useCountUp(checked.length);
  const complete = useCountUp(
    checked.filter((progress) => progress.burnIn?.result?.report.pass).length,
  );
  return (
    <section className="challenge-list">
      <header className="challenge-list-head">
        <h1 className="page-title">{t("nav.challenges")}</h1>
        <p className="page-lead">{t("challenges.lead")}</p>
        {checked.length > 0 && (
          <dl className="challenge-stats">
            <div>
              <dt>{t("challenges.statStarted")}</dt>
              <dd className="tabular">{number(started)}</dd>
            </div>
            <div>
              <dt>{t("challenges.statComplete")}</dt>
              <dd className="tabular">{number(complete)}</dd>
            </div>
          </dl>
        )}
      </header>
      <div className="challenge-toolbar">
        <div className="challenge-filters">
          <label>
            <span>{worldLabel}</span>
            <span className="challenge-select">
              <select value={world} onChange={(event) => setWorld(event.target.value)}>
                <option value="">{t("challenge.all")}</option>
                {worlds.map((value) => (
                  <option key={value} value={value}>
                    {worldNames[value] ?? value.charAt(0).toUpperCase() + value.slice(1)}
                  </option>
                ))}
              </select>
            </span>
          </label>
          <label>
            <span>{t("challenge.focus")}</span>
            <span className="challenge-select">
              <select value={focus} onChange={(event) => setFocus(event.target.value)}>
                <option value="">{t("challenge.all")}</option>
                {focuses.map((value) => (
                  <option key={value}>{value}</option>
                ))}
              </select>
            </span>
          </label>
          <label>
            <span>{t("challenge.difficulty")}</span>
            <span className="challenge-select">
              <select value={difficulty} onChange={(event) => setDifficulty(event.target.value)}>
                <option value="">{t("challenge.all")}</option>
                {difficulties.map((value) => (
                  <option key={value} value={value}>
                    {number(value)}
                  </option>
                ))}
              </select>
            </span>
          </label>
        </div>
        <p className="challenge-count tabular" role="status">
          {format(message("challenges.count", messages), {
            shown: number(visible.length),
            total: number(rows.length),
          })}
        </p>
      </div>
      <ul>
        {visible.map(({ id, title, focus, brief, stages, levels, difficulty: hardest }, place) => {
          const row = saved.scope === scope ? saved.rows[id] : undefined;
          const progress = row?.state === "checked" ? row.progress : null;
          const final = progress?.burnIn?.result;
          const passedStages = progress?.stages.length ?? 0;
          return (
            <li
              key={id}
              data-challenge={id}
              data-state={final?.report.pass ? "complete" : progress ? "started" : undefined}
              style={{ "--i": Math.min(place, 8) } as CSSProperties}
            >
              <div className="challenge-card-text">
                <p className="challenge-focus">{focus}</p>
                <h2>
                  <a href={localePath(`/c/${id}`, locale)}>{title}</a>
                </h2>
                <p className="challenge-brief-line">{brief}</p>
              </div>
              <StagesThumb id={id} levels={levels} />
              <ol className="challenge-stages" aria-label={t("challenge.stages")}>
                {stages.map((stage, index) => {
                  // A checked attempt keeps its stage passes in stage order (validateProgress).
                  const pass = progress?.stages[index];
                  return (
                    // biome-ignore lint/suspicious/noArrayIndexKey: stages have a fixed order.
                    <li key={index} data-passed={pass ? "true" : undefined}>
                      <StagePad label={number(index + 1)} passed={Boolean(pass)} />
                      <span>{stage ?? t("challenge.unavailable")}</span>
                      {pass && (
                        <small>
                          {t("challenge.passed")} · {t("profile.stars")}:{" "}
                          {number(pass.report.stars)}
                        </small>
                      )}
                    </li>
                  );
                })}
                <li data-final="true" data-passed={final?.report.pass ? "true" : undefined}>
                  <StagePad label="" final passed={Boolean(final?.report.pass)} />
                  <span className="challenge-stage-final">{t("challenge.burnIn")}</span>
                </li>
              </ol>
              {(row?.state === "error" || (row?.state === "checked" && row.older) || final) && (
                <div className="challenge-card-notes">
                  {row?.state === "error" && <p className="challenge-note">{t(row.message)}</p>}
                  {row?.state === "checked" && row.older && (
                    <p className="challenge-note">{t("challenge.newVersion")}</p>
                  )}
                  {final && (
                    <p
                      className="challenge-final"
                      data-challenge-final={final.report.pass ? "passed" : "failed"}
                    >
                      <Icon name={final.report.pass ? "pass" : "fail"} />
                      <span>
                        {t("challenge.burnIn")}:{" "}
                        {t(final.report.pass ? "challenge.passed" : "challenge.failed")}
                        {" · "}
                        {t("profile.stars")}: {number(final.report.stars)}
                      </span>
                    </p>
                  )}
                  {final?.report.pass && (
                    <p className="challenge-done">{t("challenge.complete")}</p>
                  )}
                </div>
              )}
              <div className="challenge-card-foot">
                <span className="challenge-meta">
                  <span>{t("challenge.difficulty")}</span>
                  <DifficultyBars
                    value={hardest}
                    label={format(message("map.difficulty", messages), { value: hardest })}
                  />
                </span>
                {row?.state === "checked" && (
                  <span className="challenge-progress">
                    <span data-challenge-progress={id} className="tabular">
                      {t("challenge.stages")}: {number(passedStages)} / {number(stages.length)}
                    </span>
                    <span className="challenge-bar" aria-hidden="true">
                      <span
                        style={
                          {
                            "--done": stages.length ? passedStages / stages.length : 0,
                          } as CSSProperties
                        }
                      />
                    </span>
                  </span>
                )}
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
