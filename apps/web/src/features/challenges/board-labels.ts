import { type Locale, type MessageKey, type Messages, message } from "@cogore/i18n";
import { LAB_ONLY_PARTS, type LevelSpec } from "@cogore/schema";
import { translator } from "../../lib/i18n-core";
import { partTitle } from "../../lib/part-text";
import { type BoardLabels, type BoardPropertyLabels, boardLabelDefaults } from "../board/Board";
import { connectionLabelDefaults } from "../board/ConnectionFields";
import { boardCount } from "../board/labels";
import type { PropertyLabels } from "../board/PropertyField";
import type { BoardPortLabels } from "../board/QueuePorts";

export const workQueuePropertyKeys = [
  "capacityJobs",
  "visibilityTimeoutMs",
  "maxAttempts",
  "retryDelayMs",
  "activeWorkers",
  "deadLetters",
  "reservationMode",
  "completionMode",
] as const;
export const accountMessageKeys = [
  "challenge.sync",
  "challenge.syncing",
  "challenge.synced",
  "challenge.syncPending",
  "challenge.syncRejected",
  "challenge.syncHistory",
  "challenge.deviceOnly",
] as const satisfies readonly MessageKey[];

export function createChallengeBoardLabels(
  messages: Partial<Messages>,
  locale: Locale,
  level?: LevelSpec | null,
): {
  labels: BoardLabels;
  propertyLabels: BoardPropertyLabels;
  portLabels?: BoardPortLabels;
} {
  const t = (key: MessageKey) => message(key, messages);
  const translated = <T extends Record<string, string>>(defaults: T, prefix: string): T =>
    Object.fromEntries(
      Object.keys(defaults).map((key) => [key, t(`${prefix}${key}` as MessageKey)]),
    ) as T;
  const fields = Object.fromEntries(
    workQueuePropertyKeys.map((key): [string, PropertyLabels] => [
      key,
      {
        label: t(`challenge.workQueue.${key}`),
        ...(key === "reservationMode"
          ? {
              optionLabels: {
                compareAndSet: t("challenge.workQueue.compareAndSet"),
                readThenWrite: t("challenge.workQueue.readThenWrite"),
              },
            }
          : key === "completionMode"
            ? {
                optionLabels: {
                  receipt: t("challenge.workQueue.receipt"),
                  jobId: t("challenge.workQueue.jobId"),
                },
              }
            : {}),
      },
    ]),
  );
  // Queue role names belong to the work-queue lab only. Other stages use the part names.
  // With no level (the queue history view), the queue names apply.
  const queue = !level || level.lab?.kind === "workQueue";
  const v2 = level?.lab?.kind === "workQueue" && level.lab.source.schema === 2;
  const role = (type: string) => (type === "queue.records" ? "store" : type.slice("queue.".length));
  const v2Titles = Object.fromEntries(
    LAB_ONLY_PARTS.filter(([, scope]) => scope === "workQueueV2").map(([type]) => [
      type,
      t(`challenge.workQueueV2.role.${role(type)}` as MessageKey),
    ]),
  );
  const v2Fields = Object.fromEntries(
    [
      ["queue.inbox", ["capacityJobs", "maxAttempts"]],
      ["queue.dispatcher", ["visibilityTimeoutMs"]],
      ["queue.timer", ["retryDelayMs"]],
    ].map(([type, keys]) => [
      type,
      Object.fromEntries(
        (keys as string[]).map((key) => [
          key,
          {
            label: t(`challenge.workQueueV2.control.${key}` as MessageKey),
            help: t(`challenge.workQueueV2.controlHelp.${key}` as MessageKey),
          },
        ]),
      ),
    ]),
  );
  const labels = translated(boardLabelDefaults, "board.");
  const partTitles: Record<string, string> = {
    "client.web": t("challenge.workQueue.producer"),
    "queue.work": t("challenge.workQueue.queue"),
    "svc.worker": t("challenge.workQueue.worker"),
  };
  const commands: Record<string, string> = {
    add: labels.addPart,
    connect: labels.connect,
    inspect: labels.inspect,
    undo: labels.undo,
    redo: labels.redo,
    duplicate: labels.duplicate,
    delete: labels.deletePart,
    frame: labels.fit,
    help: labels.help,
    escape: labels.cancel,
    export: labels.export,
    snapshot: labels.save,
    selectAll: t("board.selectAll"),
  };
  return {
    labels: {
      ...labels,
      count: boardCount(translator(messages), locale),
      partTitle: (type, id) => {
        if (!v2) return (queue ? partTitles[type] : undefined) ?? partTitle(t, type);
        const name = v2Titles[type] ?? partTitle(t, type);
        const workers = level?.lab?.kind === "workQueue" ? level.lab.source.bindings.workerIds : [];
        const index = id ? workers.indexOf(id) : -1;
        return index < 0 ? name : `${name} ${index + 1}`;
      },
      commandTitle: (id) => commands[id] ?? id,
      connection: translated(connectionLabelDefaults, "board.connection."),
    },
    propertyLabels: v2 ? v2Fields : queue ? { "queue.work": fields } : {},
    ...(v2
      ? {
          portLabels: {
            title: (_type: string, port: string) =>
              t(`challenge.workQueueV2.port.${port}` as MessageKey),
            description: (type: string, port: string) =>
              t(`challenge.workQueueV2.portDescription.${role(type)}.${port}` as MessageKey),
            rule: t("challenge.workQueueV2.route.oneDestination"),
            reply: t("challenge.workQueueV2.route.replyPath"),
            limit: t("challenge.workQueueV2.route.cutCounts"),
          },
        }
      : {}),
  };
}
