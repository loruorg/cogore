import type { MessageKey } from "@cogore/i18n";
import type {
  WorkQueueEventAction,
  WorkQueueJobState,
  WorkQueueOutcome,
  WorkQueueRejection,
  WorkQueueResult,
  WorkQueueRunStatus,
  WorkQueueViolation,
} from "@cogore/schema";

export type ChallengeMessage = (key: MessageKey) => string;

export const queueLabels = {
  status: {
    ready: "challenge.queue.ready",
    running: "challenge.queue.running",
    exhausted: "challenge.queue.eventsDone",
    horizon: "challenge.queue.timeLimit",
  } satisfies Record<WorkQueueRunStatus, MessageKey>,
  state: {
    notEnqueued: "challenge.queue.notSubmitted",
    ready: "challenge.queue.ready",
    leased: "challenge.queue.reserved",
    retryWait: "challenge.queue.waitingRetry",
    completed: "challenge.queue.completed",
    deadLetter: "challenge.queue.deadLetter",
    lost: "challenge.queue.lost",
  } satisfies Record<WorkQueueJobState["kind"], MessageKey>,
  event: {
    authored: "challenge.queue.operation",
    commit: "challenge.queue.claimCommit",
    expiry: "challenge.queue.leaseExpiry",
    retry: "challenge.queue.retryReady",
  } satisfies Record<WorkQueueEventAction["kind"], MessageKey>,
  outcome: {
    enqueued: "challenge.queue.submitted",
    duplicate: "challenge.queue.duplicate",
    reserveStarted: "challenge.queue.claimStarted",
    reserved: "challenge.queue.reserved",
    empty: "challenge.queue.empty",
    completed: "challenge.queue.completed",
    alreadyCompleted: "challenge.queue.alreadyCompleted",
    retry: "challenge.queue.retryScheduled",
    deadLetter: "challenge.queue.deadLetter",
    lost: "challenge.queue.lost",
    expired: "challenge.queue.leaseExpired",
    retryReady: "challenge.queue.retryReady",
    paused: "challenge.queue.workerPaused",
    rejected: "challenge.queue.rejected",
  } satisfies Record<WorkQueueOutcome["kind"], MessageKey>,
  rejection: {
    queueFull: "challenge.queue.full",
    inactive: "challenge.queue.workerInactive",
    paused: "challenge.queue.workerPaused",
    noReceipt: "challenge.queue.noReceipt",
    invalidReceipt: "challenge.queue.invalidReceipt",
  } satisfies Record<WorkQueueRejection, MessageKey>,
  violation: {
    overlap: "challenge.queue.twoOwners",
    staleWrite: "challenge.queue.oldReceiptWrite",
    terminalReopened: "challenge.queue.finishedReopened",
    attemptOrder: "challenge.queue.attemptOrder",
    capacity: "challenge.queue.capacityExceeded",
    lostJob: "challenge.queue.jobLost",
    wrongWorker: "challenge.queue.wrongWorker",
  } satisfies Record<WorkQueueViolation, MessageKey>,
} as const;

export function QueueState({
  result,
  t,
  onScrub,
  busy,
}: {
  result: WorkQueueResult;
  t: ChallengeMessage;
  onScrub: (cursor: number) => void;
  busy: boolean;
}) {
  return (
    <section className="challenge-state" aria-label={t("challenge.result")}>
      <div className="challenge-measurements">
        <span>
          {t("challenge.time")}: <output>{`${result.timeMs} ms`}</output>
        </span>
        <span>
          {t("challenge.pending")}: {result.pendingEvents.length}
        </span>
        <span>
          {t("challenge.result")}: {t(queueLabels.status[result.status])}
        </span>
      </div>
      {/* biome-ignore lint/a11y/noNoninteractiveTabindex: Keyboard users must scroll the job table. */}
      <section className="challenge-table" tabIndex={0} aria-label={t("challenge.jobs")}>
        <table>
          <caption>{t("challenge.jobs")}</caption>
          <thead>
            <tr>
              <th>{t("challenge.job")}</th>
              <th>{t("challenge.state")}</th>
              <th>{t("challenge.attempts")}</th>
              <th>{t("challenge.owner")}</th>
              <th>{t("challenge.deadline")}</th>
            </tr>
          </thead>
          <tbody>
            {result.jobs.map((job) => (
              <tr key={job.id}>
                <th scope="row">
                  <code>{job.id}</code>
                </th>
                <td>{t(queueLabels.state[job.state.kind])}</td>
                <td>{job.attempts}</td>
                <td>{"receipt" in job.state ? <code>{job.state.receipt.workerId}</code> : "-"}</td>
                <td>{job.state.kind === "leased" ? `${job.state.deadlineMs} ms` : "-"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
      <details>
        <summary>
          {t("challenge.trace")} ({result.cursor})
        </summary>
        <ol className="challenge-events">
          {result.trace.map((row) => (
            <li key={row.cursor}>
              <button type="button" disabled={busy} onClick={() => onScrub(row.cursor)}>
                <time>{`${row.event.atMs} ms`}</time> {t(queueLabels.event[row.event.action.kind])}{" "}
                <code>
                  {"operationId" in row.event.action
                    ? row.event.action.operationId
                    : "reservationId" in row.event.action
                      ? row.event.action.reservationId
                      : row.event.action.jobId}
                </code>
                {" → "}
                {t(queueLabels.outcome[row.outcome.kind])}
                {row.outcome.kind === "rejected" && (
                  <>: {t(queueLabels.rejection[row.outcome.reason])}</>
                )}
                {row.violations.length > 0 && (
                  <strong>
                    {" "}
                    {t("challenge.violations")}:{" "}
                    {row.violations.map((value) => t(queueLabels.violation[value])).join(", ")}
                  </strong>
                )}
              </button>
            </li>
          ))}
        </ol>
      </details>
    </section>
  );
}
