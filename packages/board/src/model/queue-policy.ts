import {
  type BoardSnapshot,
  LAB_ONLY_PARTS,
  type LabPartScope,
  type PartSpec,
  type PropertySpec,
  WORK_QUEUE_ROUTES_V2,
  type WorkQueueSpecV2,
} from "@cogore/schema";
import { canonicalizeBoard } from "../canonical";
import type { BoardLinkSnapshot, BoardNodeSnapshot } from "../doc/schema";
import type { Catalog, PortChoice } from "./catalog";
import { catalogDefaults, type TuneLevel } from "./tune-controls";

const scopes = new Map<string, LabPartScope>(LAB_ONLY_PARTS);
export function queueSourceV2(level: TuneLevel | undefined): WorkQueueSpecV2 | undefined {
  const source = level?.lab?.kind === "workQueue" ? level.lab.source : undefined;
  return source?.schema === 2 ? (source as WorkQueueSpecV2) : undefined;
}
export function queueScope(level: TuneLevel | undefined): LabPartScope | undefined {
  if (level?.lab?.kind === "path") return "path";
  if (level?.lab?.kind !== "workQueue") return undefined;
  return level.lab.source.schema === 1
    ? "workQueueV1"
    : level.lab.source.schema === 2
      ? "workQueueV2"
      : undefined;
}
export function queueAnchorIds(source: WorkQueueSpecV2): readonly string[] {
  return [source.bindings.producerId, source.bindings.queueId, ...source.bindings.workerIds];
}
export function scopedPartAllowed(type: string, level: TuneLevel | undefined): boolean {
  const scope = scopes.get(type);
  if (scope === "path") return false;
  if (scope && scope !== queueScope(level)) return false;
  const source = queueSourceV2(level);
  if (source) {
    // Protected types come from the trusted source bindings and given board.
    const anchors = new Set(queueAnchorIds(source));
    if (level?.given.parts.some((part) => anchors.has(part.id) && part.type === type)) return false;
    if (
      scope !== "workQueueV2" ||
      !source.policy.allowedRoles.some(
        (role) => type === (role === "store" ? "queue.records" : `queue.${role}`),
      )
    )
      return false;
  }
  return (
    !level?.limits ||
    ((!level.limits.allowedParts.length || level.limits.allowedParts.includes(type)) &&
      !level.limits.bannedParts.includes(type))
  );
}
export function queueProperty(
  source: WorkQueueSpecV2,
  type: string,
  key: string,
  catalog: PartSpec | undefined,
  requireEditable = true,
): PropertySpec | undefined {
  const declared = catalog?.props[key];
  if (declared?.type !== "number" || !declared.integer || (requireEditable && !declared.editable))
    return undefined;
  let range: { min: number; max: number } | undefined;
  if (type === "queue.inbox" && (key === "capacityJobs" || key === "maxAttempts"))
    range = source.policy[key];
  if (type === "queue.dispatcher" && key === "visibilityTimeoutMs") range = source.policy[key];
  if (type === "queue.timer" && key === "retryDelayMs") range = source.policy[key];
  if (!range) return undefined;
  const min = Math.max(declared.min, range.min),
    max = Math.min(declared.max, range.max);
  return min <= max ? { ...declared, min, max } : undefined;
}
export function queueValueValid(spec: PropertySpec | undefined, value: unknown): boolean {
  return (
    spec?.type === "number" &&
    typeof value === "number" &&
    Number.isSafeInteger(value) &&
    !Object.is(value, -0) &&
    value >= spec.min &&
    value <= spec.max
  );
}
export function queuePortChoices(
  choices: PortChoice[],
  fromId: string,
  toId: string,
  nodes: ReadonlyMap<string, BoardNodeSnapshot>,
  links: ReadonlyMap<string, BoardLinkSnapshot>,
): PortChoice[] {
  const from = nodes.get(fromId),
    to = nodes.get(toId);
  return choices.filter(
    (choice) =>
      choice.protocol === "http2" &&
      WORK_QUEUE_ROUTES_V2.some(
        ([source, output, target, input]) =>
          source === from?.type &&
          output === choice.from &&
          target === to?.type &&
          input === choice.to,
      ) &&
      ![...links.values()].some(
        (link) => !link.cut && link.from.node === fromId && link.from.port === choice.from,
      ),
  );
}
const same = (left: unknown, right: unknown) => JSON.stringify(left) === JSON.stringify(right);
/** Match the protected source actors before importing or running a cached draft. */
export function queueBoardViolations(
  level: TuneLevel,
  board: BoardSnapshot,
  catalog: Catalog,
): string[] {
  const source = queueSourceV2(level);
  const scope = queueScope(level);
  const changed = new Set<string>();
  for (const part of board.parts) {
    const required = scopes.get(part.type);
    if (required && required !== scope) changed.add(part.id);
  }
  if (!source) return [...changed];
  const anchors = new Set(queueAnchorIds(source));
  if (
    board.parts.length > source.policy.maxParts ||
    board.connections.length > source.policy.maxLinks ||
    board.zones.length > 0
  )
    changed.add("topology");
  for (const part of board.parts) {
    if (!anchors.has(part.id) && !scopedPartAllowed(part.type, level)) changed.add(part.id);
  }
  // Check V2 routes before document repair can select a different port.
  const types = new Map(board.parts.map((part) => [part.id, part.type]));
  const outputs = new Set<string>();
  for (const link of board.connections) {
    if (
      link.protocol !== "http2" ||
      !WORK_QUEUE_ROUTES_V2.some(
        ([from, output, to, input]) =>
          from === types.get(link.from.node) &&
          output === link.from.port &&
          to === types.get(link.to.node) &&
          input === link.to.port,
      )
    )
      changed.add(link.id);
    if (!link.cut) {
      const output = JSON.stringify([link.from.node, link.from.port]);
      if (outputs.has(output)) changed.add(link.id);
      outputs.add(output);
    }
  }
  const defaults = catalogDefaults(catalog);
  const before = canonicalizeBoard(level.given, defaults),
    after = canonicalizeBoard(board, defaults);
  for (const id of queueAnchorIds(source)) {
    const old = before.parts.find((part) => part.id === id),
      next = after.parts.find((part) => part.id === id);
    if (!old || !next) {
      changed.add(id);
      continue;
    }
    const restored = structuredClone(next);
    if (id === source.bindings.queueId && old.type === "queue.inbox" && next.type === old.type) {
      for (const key of ["capacityJobs", "maxAttempts"]) {
        const spec = queueProperty(source, next.type, key, catalog.get(next.type));
        if (spec && queueValueValid(spec, next.props[key])) {
          const previous = old.props[key];
          if (previous === undefined) delete restored.props[key];
          else restored.props[key] = previous;
        }
      }
    }
    if (!same(old, restored)) changed.add(id);
  }
  for (const part of after.parts) {
    const spec = catalog.get(part.type);
    for (const key of Object.keys(part.props)) {
      if (key === "lat" || key === "lon") continue;
      const rule = queueProperty(source, part.type, key, spec, false);
      if (!queueValueValid(rule, part.props[key])) {
        // A catalog-fixed value may stay at its trusted default.
        const fixed = spec?.props[key];
        if (!fixed || fixed.editable || !same(part.props[key], fixed.default)) changed.add(part.id);
      }
    }
  }
  return [...changed].sort();
}
