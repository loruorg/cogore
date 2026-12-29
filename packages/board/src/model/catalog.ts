import type { PartSpec, Protocol } from "@cogore/schema";
import type { BoardLinkSnapshot, BoardNodeSnapshot } from "../doc/schema";

export type Catalog = ReadonlyMap<string, PartSpec>;

export function propertyDefaults(spec: PartSpec): Record<string, unknown> {
  return Object.fromEntries(
    Object.entries(spec.props).map(([key, prop]) => [
      key,
      Array.isArray(prop.default) ? [...prop.default] : prop.default,
    ]),
  );
}

export function validateProperty(spec: PartSpec, key: string, value: unknown): boolean {
  const prop = spec.props[key];
  if (!prop?.editable) return false;
  switch (prop.type) {
    case "number":
      return (
        typeof value === "number" &&
        Number.isFinite(value) &&
        value >= prop.min &&
        value <= prop.max &&
        (!prop.integer || Number.isInteger(value))
      );
    case "boolean":
      return typeof value === "boolean";
    case "string":
      return (
        typeof value === "string" &&
        value.length <= 256 &&
        (prop.values.length === 0 || prop.values.includes(value))
      );
    case "list":
      return (
        Array.isArray(value) &&
        value.length <= 100 &&
        value.every((item) => typeof item === "string" && item.length <= 256)
      );
  }
}

export type PortChoice = { from: string; to: string; protocol: Protocol };

export function compatiblePorts(
  fromId: string,
  toId: string,
  nodes: ReadonlyMap<string, BoardNodeSnapshot>,
  links: ReadonlyMap<string, BoardLinkSnapshot>,
  catalog: Catalog,
): PortChoice[] {
  if (fromId === toId) return [];
  const from = nodes.get(fromId),
    to = nodes.get(toId);
  if (!from || !to || from.kind !== "part" || to.kind !== "part") return [];
  const source = catalog.get(from.type),
    target = catalog.get(to.type);
  if (!source || !target) return [];
  const used = (id: string, port: string) =>
    [...links.values()].filter(
      (link) =>
        (link.from.node === id && link.from.port === port) ||
        (link.to.node === id && link.to.port === port),
    ).length;
  const preferred: Protocol[] =
    target.behaviour === "cache"
      ? ["resp"]
      : target.behaviour === "sql_db"
        ? ["sql"]
        : target.behaviour === "queue"
          ? ["amqp"]
          : target.behaviour === "log"
            ? ["kafka"]
            : target.behaviour === "object_store"
              ? ["s3"]
              : source.behaviour === "client"
                ? ["http2"]
                : ["grpc"];
  const choices: PortChoice[] = [];
  for (const out of source.ports.filter(
    (port) => port.dir !== "in" && used(fromId, port.id) < port.maxLinks,
  )) {
    for (const input of target.ports.filter(
      (port) => port.dir !== "out" && used(toId, port.id) < port.maxLinks,
    )) {
      for (const protocol of out.protocols.filter((protocol) =>
        input.protocols.includes(protocol),
      )) {
        choices.push({ from: out.id, to: input.id, protocol });
      }
    }
  }
  return choices.sort(
    (a, b) => Number(preferred.includes(b.protocol)) - Number(preferred.includes(a.protocol)),
  );
}
