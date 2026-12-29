import { type BoardModel, compatiblePorts } from "@cogore/board";
import type {
  BehaviourKind,
  BoardSnapshot,
  Grant,
  LinkLock,
  LinkLockProp,
  Protocol,
} from "@cogore/schema";
import { useCallback, useSyncExternalStore } from "react";
import { PropertyField, type PropertyLabels } from "./PropertyField";

export const connectionLabelDefaults = {
  trace: "Trace: {from} to {to}",
  protocol: "Protocol",
  bandwidth: "Bandwidth",
  latency: "Latency",
  automaticBandwidth: "Automatic bandwidth",
  automaticLatency: "Automatic latency",
  timeoutMs: "Timeout (ms)",
  retries: "Retries",
  jitter: "Jitter",
  backoff: "Backoff",
  none: "None",
  fixed: "Fixed",
  linear: "Linear",
  exponential: "Exponential",
  baseMs: "First delay (ms)",
  maxMs: "Longest delay (ms)",
  maxConnections: "Max connections",
  idleTimeoutMs: "Idle timeout (ms)",
  keepAlive: "Keep alive",
  tls: "TLS",
  mtls: "Mutual TLS",
  grant: "Database rights",
  grantFull: "Full rights",
  grantRead: "Read only",
  grantWrite: "Read and write",
  grantAdmin: "Admin",
  cut: "Cut trace",
  delete: "Delete trace",
  linkLocked: "The level fixes these link settings.",
  linkAutoOnly: "New links keep automatic values on this level.",
};
export type ConnectionLabels = Readonly<typeof connectionLabelDefaults>;

/** A level link lock (`limits.linkLock`) and the given board it compares with. */
export interface LinkLockPolicy {
  lock: LinkLock;
  given: BoardSnapshot;
}
/**
 * The settings a level link lock fixes on one link. A link matches a given link by ID,
 * else by its two parts, like the simulator check. With `addedLinks`, a new link keeps
 * automatic values. Null when the lock does not cover this link.
 */
export function linkLockState(
  policy: LinkLockPolicy | null | undefined,
  link: { id: string; from: { node: string }; to: { node: string } },
): { fields: ReadonlySet<LinkLockProp>; added: boolean } | null {
  if (!policy) return null;
  const connections = policy.given.connections;
  const given =
    connections.some((old) => old.id === link.id) ||
    connections.some((old) => old.from.node === link.from.node && old.to.node === link.to.node);
  if (!given && !policy.lock.addedLinks) return null;
  return { fields: new Set(policy.lock.props), added: !given };
}

/** Parts that keep rows: a link into one of them can carry database rights. */
const dataKinds: ReadonlySet<BehaviourKind> = new Set([
  "sql_db",
  "kv_db",
  "object_store",
  "search",
  "olap",
  "vector_db",
]);
const grants: ReadonlyArray<[Grant | "", keyof ConnectionLabels]> = [
  ["", "grantFull"],
  ["read", "grantRead"],
  ["write", "grantWrite"],
  ["admin", "grantAdmin"],
];

/** Re-render when a board flag changes, so fields unlock after a test ends. */
function useFlag(signal: { peek(): boolean; subscribe(listener: () => void): () => void }) {
  const subscribe = useCallback((notify: () => void) => signal.subscribe(() => notify()), [signal]);
  return useSyncExternalStore(
    subscribe,
    () => signal.peek(),
    () => signal.peek(),
  );
}

export function ConnectionFields({
  model,
  id,
  perform,
  fixedTopology,
  labels,
  linkLock,
  lockLabels,
}: {
  model: BoardModel;
  id: string;
  perform: (action: () => void) => void;
  fixedTopology: boolean;
  labels?: ConnectionLabels;
  /** The level link lock: its latency and bandwidth fields are fixed (sim.limit.fixedConnection). */
  linkLock?: LinkLockPolicy | null | undefined;
  /** The lock reason lines, when the page translates only these. */
  lockLabels?: Pick<ConnectionLabels, "linkLocked" | "linkAutoOnly"> | undefined;
}) {
  const readOnly = useFlag(model.readOnly);
  const editingEnabled = useFlag(model.editingEnabled);
  const text = labels ?? connectionLabelDefaults;
  const fieldLabels = (name: keyof ConnectionLabels): PropertyLabels | undefined =>
    labels ? { label: text[name] } : undefined;
  const link = model.scene.links.get(id);
  if (!link) return null;
  const links = new Map(model.scene.links);
  links.delete(id);
  const protocols = [
    ...new Set(
      compatiblePorts(link.from.node, link.to.node, model.scene.nodes, links, model.catalog)
        .filter((port) => port.from === link.from.port && port.to === link.to.port)
        .map((port) => port.protocol),
    ),
  ];
  const disabled = readOnly || !editingEnabled;
  const fixed = (field: string) => disabled || !model.canSetConnectionField(id, field);
  const lock = linkLockState(linkLock, { id, from: link.from, to: link.to });
  // A locked field is fixed. A new link under `addedLinks` may still go back to automatic.
  const locked = (field: "bandwidth" | "latency") =>
    Boolean(lock?.fields.has(field)) && (!lock?.added || link[field] === "auto");
  const lockLine = (["bandwidth", "latency"] as const).some(
    (field) => lock?.fields.has(field) ?? false,
  );
  const update = (patch: Parameters<BoardModel["setConnection"]>[1]) =>
    perform(() => model.setConnection(id, patch));
  const targetType = model.scene.nodes.get(link.to.node)?.type;
  const behaviour = targetType ? model.catalog.get(targetType)?.behaviour : undefined;
  const dataTarget = behaviour !== undefined && dataKinds.has(behaviour);
  const number = (
    name: keyof ConnectionLabels,
    value: number,
    min: number,
    max: number,
    commit: (n: number) => void,
    integer = false,
    field: string = name,
  ) => (
    <PropertyField
      key={`${id}:${name}`}
      name={name}
      labels={fieldLabels(name)}
      spec={{ type: "number", default: value, min, max, integer, editable: true, unit: null }}
      value={value}
      disabled={fixed(field)}
      commit={(n) => commit(Number(n))}
    />
  );
  return (
    <>
      <p>{text.trace.replace("{from}", link.from.node).replace("{to}", link.to.node)}</p>
      <label>
        {text.protocol}
        <select
          aria-label={text.protocol}
          value={link.protocol}
          disabled={fixed("protocol") || fixedTopology}
          onChange={(event) => update({ protocol: event.target.value as Protocol })}
        >
          {protocols.map((protocol) => (
            <option key={protocol} value={protocol}>
              {protocol}
            </option>
          ))}
        </select>
      </label>
      {["bandwidth", "latency"].map((key) => {
        const field = key as "bandwidth" | "latency";
        return (
          <div key={field}>
            <label className="boolean-field">
              <input
                type="checkbox"
                checked={link[field] === "auto"}
                disabled={fixed(field) || fixedTopology || locked(field)}
                onChange={(event) =>
                  update({
                    [field]: event.target.checked ? "auto" : field === "bandwidth" ? 1000 : 1,
                  })
                }
              />
              {field === "bandwidth" ? text.automaticBandwidth : text.automaticLatency}
            </label>
            {link[field] !== "auto" && (
              <PropertyField
                name={field}
                labels={fieldLabels(field)}
                spec={{
                  type: "number",
                  default: 0,
                  min: 0,
                  max: 1e9,
                  integer: false,
                  editable: true,
                  unit: field === "bandwidth" ? "Mbps" : "ms",
                }}
                value={link[field]}
                disabled={fixed(field) || fixedTopology || locked(field)}
                commit={(n) => update({ [field]: Number(n) })}
              />
            )}
          </div>
        );
      })}
      {lockLine && (
        <p className="connection-lock">
          {lock?.added ? (lockLabels ?? text).linkAutoOnly : (lockLabels ?? text).linkLocked}
        </p>
      )}
      {number("timeoutMs", link.timeoutMs, 0, 1e9, (n) => update({ timeoutMs: n }))}
      {number("retries", link.retries, 0, 100, (n) => update({ retries: n }), true)}
      {number("jitter", link.jitter, 0, 1, (n) => update({ jitter: n }))}
      <label>
        {text.backoff}
        <select
          aria-label={text.backoff}
          value={link.backoff.kind}
          disabled={fixed("backoff.kind")}
          onChange={(event) =>
            update({
              backoff: { ...link.backoff, kind: event.target.value as typeof link.backoff.kind },
            })
          }
        >
          {(["none", "fixed", "linear", "exponential"] as const).map((kind) => (
            <option key={kind} value={kind}>
              {text[kind]}
            </option>
          ))}
        </select>
      </label>
      {number(
        "baseMs",
        link.backoff.baseMs,
        0,
        1e9,
        (n) => update({ backoff: { ...link.backoff, baseMs: n } }),
        false,
        "backoff.baseMs",
      )}
      {number(
        "maxMs",
        link.backoff.maxMs,
        0,
        1e9,
        (n) => update({ backoff: { ...link.backoff, maxMs: n } }),
        false,
        "backoff.maxMs",
      )}
      {number(
        "maxConnections",
        link.pool.maxConnections,
        1,
        1e6,
        (n) => update({ pool: { ...link.pool, maxConnections: n } }),
        true,
        "pool.maxConnections",
      )}
      {number(
        "idleTimeoutMs",
        link.pool.idleTimeoutMs,
        0,
        1e9,
        (n) => update({ pool: { ...link.pool, idleTimeoutMs: n } }),
        false,
        "pool.idleTimeoutMs",
      )}
      <label className="boolean-field">
        <input
          type="checkbox"
          checked={link.pool.keepAlive}
          disabled={fixed("pool.keepAlive")}
          onChange={(event) => update({ pool: { ...link.pool, keepAlive: event.target.checked } })}
        />
        {text.keepAlive}
      </label>
      <label className="boolean-field">
        <input
          type="checkbox"
          checked={link.tls}
          disabled={fixed("tls")}
          onChange={(event) => update({ tls: event.target.checked })}
        />
        {text.tls}
      </label>
      <label className="boolean-field">
        <input
          type="checkbox"
          checked={link.mtls === true}
          disabled={fixed("mtls")}
          onChange={(event) => update({ mtls: event.target.checked })}
        />
        {text.mtls}
      </label>
      {(dataTarget || link.grant) && (
        <label>
          {text.grant}
          <select
            aria-label={text.grant}
            value={link.grant ?? ""}
            disabled={fixed("grant")}
            onChange={(event) =>
              update({ grant: (event.target.value || undefined) as Grant | undefined })
            }
          >
            {grants.map(([value, key]) => (
              <option key={key} value={value}>
                {text[key]}
              </option>
            ))}
          </select>
        </label>
      )}
      <label className="boolean-field">
        <input
          type="checkbox"
          checked={link.cut}
          disabled={fixed("cut")}
          onChange={(event) => update({ cut: event.target.checked })}
        />
        {text.cut}
      </label>
      <button
        type="button"
        disabled={disabled || fixedTopology}
        onClick={() => perform(() => model.delete([id]))}
      >
        {text.delete}
      </button>
    </>
  );
}
