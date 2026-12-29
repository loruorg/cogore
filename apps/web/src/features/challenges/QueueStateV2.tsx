import type { MessageKey } from "@cogore/i18n";
import type {
  BoardSnapshot,
  WorkQueueClosureViewV2,
  WorkQueueReceiptV2,
  WorkQueueWireNodeV2,
  WorkQueueWireResultV2,
  WorkQueueWireRowV2,
} from "@cogore/schema";
import { type ReactNode, useState } from "react";
import type { ChallengeMessage } from "./QueueState";

const key = (group: string, value: string) =>
  `challenge.workQueueV2.${group}.${value}` as MessageKey;
const namedJobs = new Set([
  "race",
  "terminal",
  "transient",
  "healthy",
  "orphan",
  "stale",
  "poison",
  "tail",
  "after",
]);
export function queueNames(
  result: WorkQueueWireResultV2,
  jobs: readonly string[],
  t: ChallengeMessage,
) {
  const actors = [...result.nodes].sort((left, right) => left.actorId.localeCompare(right.actorId));
  return {
    actor: (id: string) => {
      const node = actors.find((candidate) => candidate.actorId === id);
      if (!node) return t(key("field", "actor"));
      const peers = actors.filter((candidate) => candidate.role === node.role);
      return `${t(key("role", node.role))}${peers.length > 1 ? ` ${peers.indexOf(node) + 1}` : ""}`;
    },
    job: (id: string) =>
      namedJobs.has(id) ? t(key("job", id)) : `${t("challenge.job")} ${jobs.indexOf(id) + 1}`,
  };
}
export type QueueNames = ReturnType<typeof queueNames>;
/** Large native arrays stay complete. Only one bounded display page mounts at a time. */
export function QueuePage<T>({
  values,
  label,
  render,
  size = 32,
}: {
  values: readonly T[];
  label: string;
  render: (value: T, index: number) => ReactNode;
  size?: number;
}) {
  const [selected, setSelected] = useState(0);
  const pages = Math.ceil(values.length / size);
  const pageNumbers = Array.from({ length: pages }, (_, page) => page);
  const page = Math.min(selected, Math.max(0, pages - 1));
  return (
    <>
      {pages > 1 && (
        <label className="queue-page">
          {label}
          <select
            value={page}
            aria-label={label}
            onChange={(event) => setSelected(Number(event.target.value))}
          >
            {pageNumbers.map((number) => (
              <option key={number} value={number}>
                {number * size + 1} - {Math.min(values.length, (number + 1) * size)}
              </option>
            ))}
          </select>
        </label>
      )}
      {values
        .slice(page * size, (page + 1) * size)
        .map((value, index) => render(value, page * size + index))}
    </>
  );
}
function Receipt({
  receipt,
  t,
  names,
}: {
  receipt: WorkQueueReceiptV2;
  t: ChallengeMessage;
  names: QueueNames;
}) {
  const fields = [
    ["job", names.job(receipt.jobId)],
    ["worker", names.actor(receipt.workerId)],
    ["issuer", names.actor(receipt.issuerId)],
    ["authority", names.actor(receipt.authorityId)],
    ["attempts", receipt.attempt],
    ["generation", receipt.generation],
    ["deadline", `${receipt.deadlineMs} ms`],
  ] as const;
  return (
    <dl className="queue-receipt" data-job-id={receipt.jobId}>
      {fields.map(([field, value]) => (
        <div key={field}>
          <dt>{t(key("field", field))}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}
function Closure({
  closure,
  t,
  names,
}: {
  closure: WorkQueueClosureViewV2;
  t: ChallengeMessage;
  names: QueueNames;
}) {
  return (
    <div className="queue-closure">
      <p>
        {t(key("field", "reason"))}: {t(key("closeReason", closure.reason))}
      </p>
      <Receipt receipt={closure.receipt} t={t} names={names} />
    </div>
  );
}
function Row({
  row,
  t,
  names,
}: {
  row: WorkQueueWireRowV2;
  t: ChallengeMessage;
  names: QueueNames;
}) {
  return (
    <div className="queue-state-row" data-job-id={row.jobId}>
      <p>
        <strong>{names.job(row.jobId)}</strong>: {t(key("state", row.state))}
      </p>
      <p>
        {t(key("field", "attempts"))}: {row.attempts} · {t(key("field", "generation"))}:{" "}
        {row.generation}
      </p>
      {row.receipt && (
        <details>
          <summary>{t(key("field", "receipt"))}</summary>
          <Receipt receipt={row.receipt} t={t} names={names} />
        </details>
      )}
    </div>
  );
}
function Node({
  node,
  timeMs,
  t,
  names,
}: {
  node: WorkQueueWireNodeV2;
  timeMs: number;
  t: ChallengeMessage;
  names: QueueNames;
}) {
  return (
    <details className="queue-node" data-actor-id={node.actorId}>
      <summary>
        {names.actor(node.actorId)}
        {node.rows.length > 0 ? ` · ${t(key("field", "rows"))}: ${node.rows.length}` : ""}
        {node.role === "inbox"
          ? ` · ${t(key("field", "capacity"))}: ${node.capacityJobs.length}`
          : ""}
      </summary>
      {node.role === "inbox" && (
        <>
          <p>
            {t(key("field", "ready"))}:{" "}
            {node.readyJobs.map(names.job).join(", ") || t("challenge.queue.empty")}
          </p>
          <p>
            {t(key("field", "capacity"))}:{" "}
            {node.capacityJobs.map(names.job).join(", ") || t("challenge.queue.empty")}
          </p>
        </>
      )}
      {node.pausedUntilMs !== null && node.pausedUntilMs > timeMs && (
        <p>
          {t(key("field", "pausedUntil"))}: {`${node.pausedUntilMs} ms`}
        </p>
      )}
      <QueuePage
        values={node.rows}
        label={t(key("field", "rows"))}
        render={(row) => <Row key={row.jobId} row={row} t={t} names={names} />}
      />
      {node.directReceipts.length > 0 && (
        <details>
          <summary>
            {t(key("field", "receipt"))} ({node.directReceipts.length})
          </summary>
          <QueuePage
            values={node.directReceipts}
            label={t(key("field", "receipt"))}
            render={(receipt, index) => (
              <Receipt key={index} receipt={receipt} t={t} names={names} />
            )}
          />
        </details>
      )}
      {node.retained.length > 0 && (
        <details>
          <summary>
            {t(key("field", "retained"))} ({node.retained.length})
          </summary>
          <QueuePage
            values={node.retained}
            label={t(key("field", "retained"))}
            render={(closure, index) => (
              <Closure key={index} closure={closure} t={t} names={names} />
            )}
          />
        </details>
      )}
      {node.timers.length > 0 && (
        <details>
          <summary>
            {t(key("field", "timers"))} ({node.timers.length})
          </summary>
          <QueuePage
            values={node.timers}
            label={t(key("field", "timers"))}
            render={(timer, index) => (
              <div key={index}>
                <p>
                  {t(key("field", "due"))}: {`${timer.dueMs} ms`} ·{" "}
                  {t(key("outcome", timer.emitted ? "ready" : "scheduled"))}
                </p>
                <Closure closure={timer.closure} t={t} names={names} />
              </div>
            )}
          />
        </details>
      )}
      {node.rows.length + node.directReceipts.length + node.retained.length + node.timers.length ===
        0 &&
        node.role !== "inbox" && <p>{t("challenge.queue.empty")}</p>}
    </details>
  );
}
export function QueueStateV2({
  result,
  jobs,
  connections = [],
  t,
  onScrub,
  busy,
}: {
  result: WorkQueueWireResultV2;
  jobs: readonly string[];
  connections?: BoardSnapshot["connections"];
  t: ChallengeMessage;
  onScrub: (cursor: number) => void;
  busy: boolean;
}) {
  const names = queueNames(result, jobs, t);
  const routes = new Map(connections.map((link) => [link.id, link]));
  return (
    <section className="challenge-state queue-state-v2" aria-label={t("challenge.result")}>
      <div className="challenge-measurements">
        <span>
          {t("challenge.time")}: <output>{`${result.timeMs} ms`}</output>
        </span>
        <span>
          {t("challenge.result")}: {t(key("stop", result.stop))}
        </span>
        <span>
          {t(key("field", "attempts"))}: {result.processingAttempts}
        </span>
      </div>
      <p>
        {t("challenge.queue.completed")}:{" "}
        {result.completed.map(names.job).join(", ") || t("challenge.queue.empty")}
      </p>
      <p>
        {t("challenge.queue.deadLetter")}:{" "}
        {result.deadLetters.map(names.job).join(", ") || t("challenge.queue.empty")}
      </p>
      {result.witnesses.length > 0 && (
        <div className="queue-witnesses">
          <h3>{t(key("field", "witness"))}</h3>
          <ul>
            {result.witnesses.map((witness) => (
              <li key={witness}>{t(`lab.workQueueV2.witness.${witness}`)}</li>
            ))}
          </ul>
        </div>
      )}
      <div className="queue-nodes">
        {result.nodes.map((node) => (
          <Node key={node.actorId} node={node} timeMs={result.timeMs} t={t} names={names} />
        ))}
      </div>
      <details>
        <summary>
          {t("challenge.trace")} ({result.cursor})
        </summary>
        <QueuePage
          values={result.trace}
          size={64}
          label={t("challenge.trace")}
          render={(event, index) => (
            <details
              className="queue-route-event"
              key={index}
              data-event-cursor={index + 1}
              data-edge-id={event.edgeId ?? undefined}
            >
              <summary>
                <time>{`${event.timeMs} ms`}</time> · {names.actor(event.actorId)} ·{" "}
                {t(key("command", event.command))} · {t(key("outcome", event.outcome))}
              </summary>
              <p>
                {t(key("field", "route"))}: {t(key("route", event.reply ? "reply" : "request"))}
              </p>
              {event.edgeId &&
                routes.has(event.edgeId) &&
                (() => {
                  const link = routes.get(event.edgeId)!;
                  return (
                    <p>
                      {names.actor(link.from.node)}: {t(key("port", link.from.port))}
                      {" → "}
                      {names.actor(link.to.node)}: {t(key("port", link.to.port))}
                    </p>
                  );
                })()}
              {event.jobId && (
                <p>
                  {t(key("field", "job"))}: {names.job(event.jobId)}
                </p>
              )}
              {event.before && (
                <section aria-label={t(key("field", "before"))}>
                  <h4>{t(key("field", "before"))}</h4>
                  <Row row={event.before} t={t} names={names} />
                </section>
              )}
              {event.after && (
                <section aria-label={t(key("field", "after"))}>
                  <h4>{t(key("field", "after"))}</h4>
                  <Row row={event.after} t={t} names={names} />
                </section>
              )}
              {event.witnesses.map((witness) => (
                <p key={witness}>{t(`lab.workQueueV2.witness.${witness}`)}</p>
              ))}
              <button type="button" disabled={busy} onClick={() => onScrub(index + 1)}>
                {t("challenge.replay")} {index + 1}
              </button>
            </details>
          )}
        />
      </details>
    </section>
  );
}
