import type { BoardSnapshot, PartSpec, PathSpec, PriceTable } from "@cogore/schema";
import { type Translate, translator } from "../../lib/i18n";
import { metricValue } from "../../lib/metrics";
import {
  buildState,
  type KnobSetting,
  LONG_LIST,
  type PathBuildPolicy,
  partGroups,
  partPrice,
  partSettings,
  pathName,
  pathPartName,
  type RouteState,
  routeStatus,
  routeSummary,
  setKnob,
  setLinkPresent,
  setPartPresent,
  setPartSetting,
  setPartsPresent,
  settingPrice,
} from "./path-build";
import "./path.css";

const english = translator();
type Names = Readonly<Record<string, string>> | null | undefined;

/** Seconds from a picosecond text, for a short "1 ms" note. */
function milliseconds(ps: string): number {
  const value = Number(ps) / 1e9;
  return Number.isFinite(value) ? value : 0;
}

/** What a knob value changes, in a few words. */
function effect(setting: KnobSetting, names: Names, t: Translate): string {
  const parts: string[] = [];
  // A value that moves many routes (light-10: each leader site) says how many.
  const routes = setting.routes ?? [];
  if (routes.length > 2) parts.push(t("play.path.routesFirst", { count: routes.length }));
  else
    for (const row of routes)
      parts.push(t("play.path.preferRoute", { route: pathName(row.routeId, names) }));
  if (setting.detectPs !== undefined)
    parts.push(
      t("play.path.detect", {
        time: metricValue("p50", milliseconds(setting.detectPs)),
      }),
    );
  if (setting.layout !== undefined)
    parts.push(t("play.path.layout", { name: pathName(setting.layout, names) }));
  if (setting.checkpointIntervalSteps !== undefined)
    parts.push(t("play.path.checkpointEvery", { n: setting.checkpointIntervalSteps }));
  if (setting.checkpointMode !== undefined)
    parts.push(
      setting.checkpointMode === "async" ? t("play.path.asyncSave") : t("play.path.syncSave"),
    );
  if (setting.writeBytesPerSecond !== undefined)
    parts.push(
      t("play.path.writeRate", {
        rate: (setting.writeBytesPerSecond / 1e9).toLocaleString("en", {
          maximumFractionDigits: 1,
        }),
      }),
    );
  if (setting.workload !== undefined) parts.push(t("play.path.otherTraffic"));
  return parts.join(", ");
}

const stateText = (state: RouteState, t: Translate) =>
  state === "used"
    ? t("play.path.routeUsed")
    : state === "backup"
      ? t("play.path.routeBackup")
      : t("play.path.routeMissing");

/**
 * Build choices of a Path level: keep or remove optional parts and links, draw a
 * permitted link, and pick knob settings. Each change edits the board, and the board
 * is what the test sends. Route order follows from the board.
 */
export function PathBuild({
  board,
  given,
  policy,
  source,
  catalog,
  prices,
  names,
  partLabel: boardLabel,
  edits,
  disabled,
  change,
  t = english,
}: {
  board: BoardSnapshot;
  given: BoardSnapshot;
  policy: PathBuildPolicy;
  source: PathSpec;
  catalog: readonly PartSpec[];
  prices: PriceTable;
  /** Names of parts, routes, slots and knob values from the level text (`options`). */
  names?: Names;
  partLabel(id: string): string;
  /** Fix levels: edits from the given board and the most the level allows. */
  edits?: { count: number; max: number } | null;
  disabled: boolean;
  change(next: BoardSnapshot): void;
  t?: Translate;
}) {
  // The level text can name a part by its id (light-10: "London"); else the board name.
  const partLabel = (id: string) =>
    (names && Object.hasOwn(names, id) ? names[id] : undefined) || boardLabel(id);
  const state = buildState(board, given, policy);
  const settings = partSettings(board, catalog, policy, names);
  const settingKeys = [...new Set(settings.map((row) => row.key))];
  const routes = routeStatus(source, policy, board);
  const summary = routeSummary(routes);
  const cost = (type: string, props: BoardSnapshot["parts"][number]["props"]) => {
    const value = partPrice(policy, { type, props }, catalog, prices);
    return value === undefined ? "" : metricValue("cost", value);
  };
  const givenPart = (id: string) => given.parts.find((part) => part.id === id);
  // Setting prices of parts that the player sets in the part settings, not with a knob.
  const knobTypes = new Set(state.knobs.map((row) => `${row.ownerType}:${row.knob.prop}`));
  const priced = (policy.prices ?? []).filter(
    (row) =>
      !knobTypes.has(`${row.partType}:${row.prop ?? "configuration"}`) &&
      given.parts.some((part) => part.type === row.partType),
  );
  return (
    <fieldset className="path-build" disabled={disabled}>
      <legend className="sr-only">{t("play.path.choices")}</legend>
      {edits && (
        <p className="path-edits" data-over={edits.count > edits.max || undefined}>
          <span>{t("play.path.edits")}</span>
          <strong className="path-edit-count tabular">
            {t("play.path.editCount", { count: edits.count, max: edits.max })}
          </strong>
        </p>
      )}
      {state.parts.length > LONG_LIST && (
        <fieldset className="path-group">
          <legend>{t("play.path.parts")}</legend>
          {partGroups(state.parts, given).map((group) => {
            const kept = group.rows.filter(({ row }) => row.present).length;
            const ids = group.rows.map(({ row }) => row.id);
            // A setting such as "leaf" names the kind; a measure such as "200ns" does not.
            const kind =
              group.configuration && !/^\d/.test(group.configuration)
                ? pathName(group.configuration, names)
                : pathPartName(group.type);
            const title =
              group.kind === "server"
                ? t("play.path.perServer", { name: kind })
                : group.kind === "rail"
                  ? t("play.path.perRail", { name: kind })
                  : kind;
            // Parts of the same type and setting, in board order, for "Spine 2".
            const same = given.parts.filter(
              (part) =>
                part.type === group.type &&
                (typeof part.props.configuration === "string"
                  ? part.props.configuration
                  : undefined) === group.configuration,
            );
            return (
              <div className="path-cluster" key={`${group.kind}:${group.type}:${kind}`}>
                <label className="path-toggle">
                  <input
                    type="checkbox"
                    checked={kept === ids.length}
                    ref={(input) => {
                      if (input) input.indeterminate = kept > 0 && kept < ids.length;
                    }}
                    onChange={(event) =>
                      change(setPartsPresent(board, given, ids, event.target.checked))
                    }
                  />
                  <span className="path-toggle-name">{title}</span>
                  <span className="path-cost tabular">
                    {t("play.path.kept", { count: kept, total: ids.length })}
                  </span>
                </label>
                <details className="path-each">
                  <summary>{t("play.path.each")}</summary>
                  {group.rows.map(({ row, place }) => {
                    const part =
                      board.parts.find((item) => item.id === row.id) ?? givenPart(row.id);
                    const name =
                      group.kind === "server" && typeof place === "string"
                        ? partLabel(place)
                        : group.kind === "rail"
                          ? t("play.path.railNumber", { n: Number(place) })
                          : t("play.path.partNumber", {
                              name: kind,
                              n: same.findIndex((item) => item.id === row.id) + 1,
                            });
                    return (
                      <label className="path-toggle" key={row.id}>
                        <input
                          type="checkbox"
                          checked={row.present}
                          onChange={(event) =>
                            change(setPartPresent(board, given, row.id, event.target.checked))
                          }
                        />
                        <span className="path-toggle-name">{name}</span>
                        <span className="path-cost tabular">
                          {part ? cost(part.type, part.props) : ""}
                        </span>
                      </label>
                    );
                  })}
                </details>
              </div>
            );
          })}
        </fieldset>
      )}
      {state.parts.length > 0 && state.parts.length <= LONG_LIST && (
        <fieldset className="path-group">
          <legend>{t("play.path.parts")}</legend>
          {state.parts.map((row) => {
            const part = board.parts.find((item) => item.id === row.id) ?? givenPart(row.id);
            return (
              <label className="path-toggle" key={row.id}>
                <input
                  type="checkbox"
                  checked={row.present}
                  onChange={(event) =>
                    change(setPartPresent(board, given, row.id, event.target.checked))
                  }
                />
                <span className="path-toggle-name">{partLabel(row.id)}</span>
                <span className="path-cost tabular">{part ? cost(part.type, part.props) : ""}</span>
              </label>
            );
          })}
        </fieldset>
      )}
      {state.links.length > 0 && (
        <fieldset className="path-group">
          <legend>{t("play.path.links")}</legend>
          {state.links.map((row) => (
            <label className="path-toggle" key={row.id} data-ready={row.ready || undefined}>
              <input
                type="checkbox"
                checked={row.present}
                disabled={!row.present && !row.ready}
                onChange={(event) =>
                  change(setLinkPresent(board, given, policy, row.id, event.target.checked))
                }
              />
              <span className="path-toggle-name">
                {t("play.path.linkName", { from: partLabel(row.from), to: partLabel(row.to) })}
              </span>
              <span className="path-cost">
                {!row.present && !row.ready
                  ? t("play.path.needsParts")
                  : row.candidate
                    ? t("play.path.newLink")
                    : ""}
              </span>
            </label>
          ))}
          {state.extra.length > 0 && (
            <p className="path-note" data-warn="true">
              {t("play.path.extraLinks", { count: state.extra.length })}{" "}
              <button
                className="btn btn-text"
                type="button"
                onClick={() =>
                  change({
                    ...board,
                    connections: board.connections.filter((link) => !state.extra.includes(link.id)),
                  })
                }
              >
                {t("play.path.removeExtra")}
              </button>
            </p>
          )}
        </fieldset>
      )}
      {state.knobs.map(({ knob, ownerType, value }) => {
        const owner = board.parts.find((part) => part.id === knob.owner);
        const id = `path-knob-${knob.owner}-${knob.prop}`;
        return (
          <div className="path-knob" key={id}>
            <label htmlFor={id}>
              {t("play.path.knobName", {
                owner: partLabel(knob.owner),
                setting: pathName(knob.prop, names),
              })}
            </label>
            <select
              id={id}
              value={value ?? ""}
              onChange={(event) => change(setKnob(board, knob, event.target.value))}
            >
              {value === undefined && <option value="">{t("play.path.pick")}</option>}
              {Object.entries(knob.values).map(([key, setting]) => {
                const price =
                  owner && settingPrice(policy, ownerType, { ...owner.props, [knob.prop]: key });
                // A value that the level text names says what it does; the notes repeat it.
                const named = Boolean(names && Object.hasOwn(names, key));
                const notes = [
                  named ? "" : effect(setting, names, t),
                  price === undefined ? "" : metricValue("cost", price),
                ].filter(Boolean);
                return (
                  <option key={key} value={key}>
                    {notes.length
                      ? t("play.path.knobOption", {
                          name: pathName(key, names),
                          notes: notes.join(", "),
                        })
                      : pathName(key, names)}
                  </option>
                );
              })}
            </select>
          </div>
        );
      })}
      {settingKeys.map((key) => {
        const rows = settings.filter((row) => row.key === key);
        const valueName = (value: string | undefined) =>
          value === undefined ? "" : pathName(value, names);
        const list = (
          <ul className="path-list">
            {rows.map((row) => {
              const id = `path-setting-${row.part.id}-${key}`;
              return row.values.length ? (
                <li key={row.part.id} className="path-setting">
                  <label htmlFor={id}>{partLabel(row.part.id)}</label>
                  <select
                    id={id}
                    value={row.value ?? ""}
                    onChange={(event) => change(setPartSetting(board, row, event.target.value))}
                  >
                    {row.values.map((value) => (
                      <option key={value} value={value}>
                        {valueName(value)}
                      </option>
                    ))}
                  </select>
                </li>
              ) : (
                <li key={row.part.id}>
                  <span>{partLabel(row.part.id)}</span>
                  <span className="path-cost">{valueName(row.value)}</span>
                </li>
              );
            })}
          </ul>
        );
        const counts = [...new Set(rows.map((row) => row.value))].map((value) => ({
          value,
          count: rows.filter((row) => row.value === value).length,
        }));
        return (
          <section className="path-group path-settings" key={key} aria-label={pathName(key, names)}>
            <h3>{pathName(key, names)}</h3>
            {rows.length > LONG_LIST && rows.every((row) => !row.values.length) ? (
              <>
                <ul className="path-list">
                  {counts.map(({ value, count }) => (
                    <li key={value ?? ""}>
                      <span>{valueName(value)}</span>
                      <span className="path-cost tabular">{count}</span>
                    </li>
                  ))}
                </ul>
                <details className="path-each">
                  <summary>{t("play.path.allParts", { count: rows.length })}</summary>
                  {list}
                </details>
              </>
            ) : (
              list
            )}
          </section>
        );
      })}
      {routes.length > LONG_LIST && (
        <section className="path-group path-routes" aria-label={t("play.path.routes")}>
          <h3>{t("play.path.routes")}</h3>
          <ul className="path-list">
            <li data-state={summary.routed === summary.total ? "used" : undefined}>
              <span>{t("play.path.slotsRouted")}</span>
              <span className="path-cost tabular">
                {t("play.path.kept", { count: summary.routed, total: summary.total })}
              </span>
            </li>
            <li>
              <span>{t("play.path.slotsBackup")}</span>
              <span className="path-cost tabular">{summary.backup}</span>
            </li>
            {summary.missing > 0 && (
              <li data-state="unrouted">
                <span>{t("play.path.slotsMissing")}</span>
                <span className="path-cost tabular">{summary.missing}</span>
              </li>
            )}
          </ul>
          <details className="path-each">
            <summary>{t("play.path.allSlots", { count: summary.total })}</summary>
            <ul className="path-list">
              {routes.map((slot) => {
                const used = slot.routes.find((row) => row.state === "used");
                return (
                  <li key={slot.slot} data-state={used ? undefined : "unrouted"}>
                    <span>{pathName(slot.slot, names)}</span>
                    <span className="path-cost">
                      {used ? pathName(used.id, names) : t("play.path.routeMissing")}
                    </span>
                  </li>
                );
              })}
            </ul>
          </details>
        </section>
      )}
      {routes.length > 0 && routes.length <= LONG_LIST && (
        <section className="path-group path-routes" aria-label={t("play.path.routes")}>
          <h3>{t("play.path.routes")}</h3>
          {routes.map((slot) => (
            <div key={slot.slot}>
              <p className="path-slot">
                {t("play.path.slot", { slot: pathName(slot.slot, names) })}
              </p>
              <ol className="path-list">
                {slot.routes.map((row) => (
                  <li key={row.id} data-state={row.state}>
                    <span>{pathName(row.id, names)}</span>
                    <span className="path-cost">{stateText(row.state, t)}</span>
                  </li>
                ))}
              </ol>
            </div>
          ))}
        </section>
      )}
      {priced.length > 0 && (
        <section className="path-group path-prices" aria-label={t("play.path.prices")}>
          <h3>{t("play.path.prices")}</h3>
          <ul className="path-list">
            {priced.map((row) => (
              <li key={`${row.partType}:${row.prop ?? ""}:${row.value}`}>
                <span>
                  {t("play.path.knobName", {
                    owner: pathPartName(row.partType),
                    setting: pathName(row.value, names),
                  })}
                </span>
                <span className="path-cost tabular">{metricValue("cost", row.usdPerMonth)}</span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </fieldset>
  );
}
