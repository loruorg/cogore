import type { BoardModel } from "@cogore/board";
import { Icon } from "../../components/Icon";
import { useMessages } from "../../lib/i18n";
import { partInfo, partTitle } from "../../lib/part-text";
import {
  ConnectionFields,
  type ConnectionLabels,
  type LinkLockPolicy,
} from "../board/ConnectionFields";
import { PropertyField } from "../board/PropertyField";
import { Knob } from "./Knob";
import "./inspector.css";

/** Settings of the selected part or trace. Everything here changes the live test at once. */
export function Inspector({
  model,
  id,
  fixedTopology,
  disabled,
  done,
  failed,
  rename = false,
  labels,
  linkLock,
  knobs = null,
  primary,
  start,
}: {
  model: BoardModel;
  id: string;
  fixedTopology: boolean;
  disabled: boolean;
  done: () => void;
  failed: (message: string) => void;
  /** Free building: a name field for parts, hosts and notes. */
  rename?: boolean;
  /** Translated trace field labels. */
  labels?: ConnectionLabels;
  /** The level link lock (`limits.linkLock`). */
  linkLock?: LinkLockPolicy | null;
  /**
   * Tune levels: the only settings the player may change on this part. The
   * inspector shows them as knobs and hides every fixed setting.
   */
  knobs?: readonly string[] | null;
  primary?: readonly string[];
  /** The settings of the part at the start of the level, for the start mark of a knob. */
  start?: Readonly<Record<string, unknown>>;
}) {
  const { t } = useMessages();
  const perform = (action: () => void) => {
    try {
      action();
    } catch (error) {
      failed(error instanceof Error ? error.message : t("play.changeFailed"));
    }
  };
  const node = model.scene.nodes.get(id);
  const link = model.scene.links.get(id);
  const name = (nodeId: string) => {
    const part = model.scene.nodes.get(nodeId);
    return part ? part.label || partTitle(t, part.type) : nodeId;
  };
  const header = (title: string) => (
    <div className="panel-head">
      <h2>{title}</h2>
      <button
        className="board-icon"
        type="button"
        onClick={done}
        aria-label={t("play.closeSettings")}
      >
        <Icon name="close" />
      </button>
    </div>
  );
  if (link)
    return (
      <section data-board-inspect className="inspector" aria-label={t("play.traceSettings")}>
        {header(t("play.traceName", { from: name(link.from.node), to: name(link.to.node) }))}
        <p className="inspector-help">{t("play.traceHelp")}</p>
        <ConnectionFields
          model={model}
          id={id}
          perform={perform}
          fixedTopology={fixedTopology}
          linkLock={linkLock}
          lockLabels={{
            linkLocked: t("board.connection.linkLocked"),
            linkAutoOnly: t("board.connection.linkAutoOnly"),
          }}
          {...(labels ? { labels } : {})}
        />
      </section>
    );
  if (!node) return null;
  const shownName = node.label || (node.kind === "note" ? "" : partTitle(t, node.type));
  const nameField = rename && !model.isLocked(node.id) && (
    <label className="inspector-name">
      {node.kind === "note" ? t("play.noteText") : t("board.name")}
      <input
        // The page language can load after the field: the default name follows it.
        key={`${node.id}:${shownName}`}
        autoComplete="off"
        enterKeyHint="done"
        maxLength={node.kind === "note" ? 4096 : 120}
        defaultValue={shownName}
        disabled={disabled}
        onBlur={(event) => {
          const value = event.target.value.trim();
          if (value === (node.label || partTitle(t, node.type))) return;
          perform(() => model.rename(node.id, value));
        }}
      />
    </label>
  );
  if (node.kind === "note")
    return (
      <section data-board-inspect className="inspector" aria-label={t("play.noteSettings")}>
        {header(t("play.note"))}
        {nameField}
      </section>
    );
  const info = partInfo(t, node.type);
  const specType =
    node.type === "zone.host" ? String(node.props.priceItem ?? "host.vps.2-8") : node.type;
  const fields = (knobs ?? Object.keys(model.catalog.get(specType)?.props ?? {})).flatMap((key) => {
    const spec = model.propertySpec(node.id, key);
    return spec?.editable ? [[key, spec] as const] : [];
  });
  const locked = model.isLocked(node.id);
  const hosts =
    !locked &&
    !fixedTopology &&
    node.kind === "part" &&
    specType &&
    model.catalog.get(specType)?.family !== "clients"
      ? [...model.scene.nodes.values()].filter((host) => host.type === "zone.host")
      : [];
  // The sandbox has no level goals. Keep the part's own controls first there.
  const visible = (key: string) =>
    primary
      ? primary.includes(key)
      : knobs !== null || key === "replicas" || !sharedKeys(model).has(key);
  const main = fields.filter(([key]) => visible(key));
  if (primary && !knobs) main.sort(([a], [b]) => primary.indexOf(a) - primary.indexOf(b));
  const more = fields.filter(([key]) => !visible(key));
  const field = ([key, spec]: (typeof fields)[number]) => {
    const props = {
      name: key,
      spec,
      value: node.props[key],
      disabled: disabled || !model.canSetProperty(node.id, key),
      commit: (value: unknown) => perform(() => model.setProperty([node.id], key, value)),
    };
    return knobs ? (
      <Knob key={`${node.id}:${key}`} {...props} start={start?.[key] ?? spec.default} />
    ) : (
      <PropertyField key={`${node.id}:${key}`} {...props} />
    );
  };
  const fieldClass = knobs ? "inspector-knobs" : "inspector-fields";
  const sizing = !knobs && main[0]?.[0] === "vcpu" && main[1]?.[0] === "ramGb";
  return (
    <section
      data-board-inspect
      className="inspector"
      data-tune={knobs ? "true" : undefined}
      aria-label={t("play.partSettings", { name: name(node.id) })}
    >
      {header(name(node.id))}
      {hosts.length > 1 &&
        hosts.map(
          (host, index) =>
            host.id !== node.parent && (
              <button
                type="button"
                className="btn btn-secondary play-move"
                key={host.id}
                disabled={disabled}
                onClick={() =>
                  perform(() => {
                    model.moveToHost(node.id, host.id);
                    done();
                  })
                }
              >
                {t("play.host.move", { number: index + 1 })}
              </button>
            ),
        )}
      {info && <p className="inspector-help">{info}</p>}
      {nameField}
      {fields.length ? (
        <>
          {main.length > 0 && (
            <div className={fieldClass} data-sizing={sizing || undefined}>
              {main.map(field)}
            </div>
          )}
          {more.length > 0 && (
            <details className="inspector-more" open={!primary && main.length === 0}>
              <summary>
                {t("play.moreSettings")} <Icon name="forward" />
              </summary>
              <div className={fieldClass}>{more.map(field)}</div>
            </details>
          )}
        </>
      ) : (
        <p className="inspector-help">{t("play.noSettings")}</p>
      )}
      {!fixedTopology && node.kind === "part" && (
        <Links model={model} id={node.id} name={name} perform={perform} disabled={disabled} />
      )}
      {!locked && !fixedTopology && (
        <button
          className="btn btn-text inspector-remove"
          type="button"
          disabled={disabled}
          onClick={() => {
            perform(() => model.delete([node.id]));
            done();
          }}
        >
          {t("play.removePart")}
        </button>
      )}
      {knobs ? (
        <p className="inspector-note">{t("play.knobs.fixed")}</p>
      ) : (
        locked && <p className="inspector-note">{t("play.partFixed")}</p>
      )}
    </section>
  );
}

const sharedCache = new WeakMap<BoardModel["catalog"], Set<string>>();
/** Setting keys that most catalog parts have. */
function sharedKeys(model: BoardModel): Set<string> {
  const known = sharedCache.get(model.catalog);
  if (known) return known;
  const counts = new Map<string, number>();
  for (const part of model.catalog.values())
    for (const key of Object.keys(part.props)) counts.set(key, (counts.get(key) ?? 0) + 1);
  const keys = new Set(
    [...counts].filter(([, count]) => count >= model.catalog.size * 0.4).map(([key]) => key),
  );
  sharedCache.set(model.catalog, keys);
  return keys;
}

/** Traces from this part, and one-tap buttons for the parts it can connect to. */
function Links({
  model,
  id,
  name,
  perform,
  disabled,
}: {
  model: BoardModel;
  id: string;
  name: (id: string) => string;
  perform: (action: () => void) => void;
  disabled: boolean;
}) {
  const { t } = useMessages();
  const linked = [...model.scene.links]
    .filter(([, link]) => link.from.node === id || link.to.node === id)
    .map(([linkId, link]) => ({ linkId, from: link.from.node, to: link.to.node }));
  const joined = new Set(linked.flatMap((link) => [link.from, link.to]));
  const targets = [...model.scene.nodes.values()].filter(
    (node) =>
      node.kind === "part" &&
      node.id !== id &&
      !joined.has(node.id) &&
      model.connectionChoices(id, node.id).length > 0,
  );
  if (!linked.length && !targets.length) return null;
  return (
    <div className="inspector-links">
      {linked.length > 0 && (
        <>
          <span className="field-label">{t("play.connectedTo")}</span>
          <ul>
            {linked.map((link) => {
              const other = link.from === id ? link.to : link.from;
              return (
                <li key={link.linkId}>
                  <button
                    className="inspector-link"
                    type="button"
                    data-link-id={link.linkId}
                    aria-label={t("play.traceSettingsOf", {
                      from: name(link.from),
                      to: name(link.to),
                    })}
                    title={t("play.traceSettings")}
                    onClick={() => model.select([link.linkId])}
                  >
                    {name(other)}
                  </button>
                  {!model.isLocked(link.linkId) && (
                    <button
                      className="board-icon"
                      type="button"
                      disabled={disabled}
                      aria-label={t("play.removeTrace", { name: name(other) })}
                      onClick={() => perform(() => model.delete([link.linkId]))}
                    >
                      <Icon name="close" />
                    </button>
                  )}
                </li>
              );
            })}
          </ul>
        </>
      )}
      {targets.length > 0 && (
        <>
          <span className="field-label">{t("play.connectTo")}</span>
          <div className="inspector-targets">
            {targets.map((node) => (
              <button
                key={node.id}
                className="inspector-target"
                type="button"
                disabled={disabled}
                onClick={() => perform(() => model.connect(id, node.id))}
              >
                <Icon name="connect" />
                {name(node.id)}
              </button>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
