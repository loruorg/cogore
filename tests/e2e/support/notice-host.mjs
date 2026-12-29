// Local child ownership and control protocol for the real notice browser host.
import { spawn } from "node:child_process";
import { createWriteStream } from "node:fs";
import { StringDecoder } from "node:string_decoder";

const databasePattern = /^cogore_notice_e2e_[0-9a-f]{32}$/u;
const message = (error) => (error instanceof Error ? error.message : String(error));
function deferred() {
  let resolve, reject;
  const promise = new Promise((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}
function bounded(promise, milliseconds, reason) {
  let timer;
  return Promise.race([
    promise,
    new Promise((_, reject) => {
      timer = setTimeout(() => reject(Error(reason)), milliseconds);
    }),
  ]).finally(() => clearTimeout(timer));
}
export async function cleanupAll(actions) {
  const failures = [];
  for (const [name, action] of actions) {
    try {
      await action();
    } catch (error) {
      failures.push(`${name}: ${message(error)}`);
    }
  }
  if (failures.length)
    throw new AggregateError(
      failures.map((failure) => Error(failure)),
      failures.join("; "),
    );
}
export async function runNoticeBuild({ file, args, env, log, stopTimeout = 5000 }) {
  const output = createWriteStream(log, { flags: "wx", mode: 0o600 });
  const opened = deferred();
  const logClosed = deferred();
  const exited = deferred();
  let child,
    failure,
    timer,
    ended = false;
  const group = process.platform !== "win32";
  function kill(signal) {
    if (!child?.pid || (ended && !group)) return;
    try {
      if (group) process.kill(-child.pid, signal);
      else child.kill(signal);
    } catch (error) {
      if (error.code !== "ESRCH") failure ??= error;
    }
  }
  function stop(error) {
    failure ??= error;
    kill("SIGTERM");
    if (child && (!ended || group) && !timer)
      timer = setTimeout(() => kill("SIGKILL"), stopTimeout);
  }
  function groupAlive() {
    if (!group || !child?.pid) return false;
    try {
      process.kill(-child.pid, 0);
      return true;
    } catch (error) {
      if (error.code === "ESRCH") return false;
      // A denied probe does not prove that the owned group has stopped.
      // Keep the bounded wait until the OS reports that the group is absent.
      if (error.code === "EPERM") return true;
      throw error;
    }
  }
  async function closeGroup() {
    if (!groupAlive()) return;
    stop(failure ?? Error("The notice build left an owned process after its direct child exited."));
    const deadline = Date.now() + stopTimeout + 5000;
    while (groupAlive()) {
      if (Date.now() >= deadline) throw Error("The owned notice build process group did not stop.");
      await new Promise((resolve) => setTimeout(resolve, 10));
    }
  }
  output.once("open", opened.resolve);
  output.once("close", logClosed.resolve);
  output.on("error", (error) => {
    opened.reject(error);
    stop(error);
  });
  try {
    await opened.promise;
  } catch (error) {
    await logClosed.promise;
    throw error;
  }
  const interrupt = () => stop(Error("The notice build was interrupted by SIGINT."));
  const terminate = () => stop(Error("The notice build was interrupted by SIGTERM."));
  process.on("SIGINT", interrupt);
  process.on("SIGTERM", terminate);
  let code;
  try {
    child = spawn(file, args, { env, detached: group, stdio: ["ignore", "pipe", "pipe"] });
    child.once("error", (error) => {
      failure ??= error;
    });
    child.once("close", (status) => {
      ended = true;
      exited.resolve(status);
    });
    child.stdout.pipe(output, { end: false });
    child.stderr.pipe(output, { end: false });
    if (failure) stop(failure);
    code = await exited.promise;
  } finally {
    try {
      await closeGroup();
    } catch (error) {
      failure = failure
        ? new AggregateError([failure, error], `${message(failure)}; ${message(error)}`)
        : error;
    }
    process.removeListener("SIGINT", interrupt);
    process.removeListener("SIGTERM", terminate);
    clearTimeout(timer);
    output.end();
    await logClosed.promise;
  }
  if (failure) throw failure;
  if (code !== 0) throw Error(`${file} failed with exit ${code}; see ${log}`);
}
export async function startNoticeHost(options) {
  const {
    binary,
    args = [],
    env,
    log,
    signal,
    // A debug build on a busy host can need more than a minute to load the content pack.
    readyTimeout = 120_000,
    commandTimeout = 20_000,
    exitTimeout = 35_000,
    readyCheck = async () => {
      const response = await fetch(`${env.TEST_API_URL}/readyz`, {
        signal: AbortSignal.timeout(5000),
      });
      if (response.status !== 200) throw Error("The real notice API is not ready.");
    },
  } = options;
  signal?.throwIfAborted();
  const output = createWriteStream(log, { flags: "wx", mode: 0o600 });
  const child = spawn(binary, args, { env, stdio: ["pipe", "pipe", "pipe"] });
  const ready = deferred();
  const exited = deferred();
  const logClosed = deferred();
  output.once("close", logClosed.resolve);
  let database,
    cleanup,
    ended = false,
    code,
    pending,
    id = 0,
    partial = "",
    protocolError;
  let closePromise,
    receivedReady = false,
    stopping = false;
  const commands = [];
  const decoder = new StringDecoder("utf8");
  const fail = (error) => {
    protocolError ??= error;
    ready.reject(error);
    pending?.reject(error);
    pending = undefined;
  };
  // A startup failure can arrive before the caller starts awaiting readiness.
  ready.promise.catch(() => {});
  child.stderr.on("data", (bytes) => output.write(bytes));
  child.stdout.on("data", (bytes) => {
    output.write(bytes);
    partial += decoder.write(bytes);
    if (partial.length > 1_048_576) {
      partial = "";
      fail(Error("The notice control response is too large."));
      return;
    }
    for (;;) {
      const boundary = partial.indexOf("\n");
      if (boundary < 0) break;
      const line = partial.slice(0, boundary);
      partial = partial.slice(boundary + 1);
      try {
        const value = JSON.parse(line);
        if (!value || typeof value !== "object" || Array.isArray(value))
          throw Error("Invalid notice control object.");
        if (value.allocated === true) {
          if (database || !databasePattern.test(value.database))
            throw Error("Invalid notice host ownership.");
          database = value.database;
        } else if (value.ready === true) {
          if (receivedReady || !database || value.database !== database)
            throw Error("Invalid notice readiness ownership.");
          receivedReady = true;
          ready.resolve(value);
        } else if (value.stopped === true) {
          if (cleanup || !database || value.database !== database)
            throw Error("Invalid notice cleanup ownership.");
          cleanup = value;
        } else if (pending && value.id === pending.id && Object.hasOwn(value, "value")) {
          const current = pending;
          pending = undefined;
          commands.push({ id: value.id, command: current.command, value: value.value });
          current.resolve(value.value);
        } else throw Error("Unexpected notice control response.");
      } catch (error) {
        fail(error);
      }
    }
  });
  child.once("error", fail);
  child.once("close", (status, terminated) => {
    ended = true;
    code = status;
    const error = Error(`The notice host closed (${status ?? terminated}).`);
    if (!receivedReady) ready.reject(error);
    pending?.reject(error);
    pending = undefined;
    output.end();
    exited.resolve({ code: status, signal: terminated });
  });
  child.stdin.on("error", (error) => {
    if (!stopping) fail(error);
  });
  output.on("error", fail);
  const abort = () => {
    fail(signal.reason ?? Error("Notice host aborted."));
    void close("eof", true).catch(() => {});
  };
  signal?.addEventListener("abort", abort, { once: true });
  async function close(mode = "stop", allowFailedExit = false) {
    if (closePromise) return closePromise;
    stopping = true;
    closePromise = (async () => {
      const failures = [];
      if (!ended) {
        if (mode === "signal") child.kill("SIGTERM");
        else {
          if (mode === "stop" && receivedReady && !pending && !protocolError)
            child.stdin.write(`${JSON.stringify({ id: ++id, command: { type: "stop" } })}\n`);
          child.stdin.end();
        }
        try {
          await bounded(exited.promise, exitTimeout, "Notice host cleanup timed out.");
        } catch (error) {
          failures.push(message(error));
          child.kill("SIGTERM");
          try {
            await bounded(exited.promise, 5000, "Notice host did not stop after SIGTERM.");
          } catch (next) {
            failures.push(message(next));
            child.kill("SIGKILL");
            try {
              await bounded(exited.promise, 5000, "Owned notice process did not close.");
            } catch (last) {
              failures.push(message(last));
            }
          }
        }
      }
      try {
        await bounded(logClosed.promise, 5000, "Notice host log did not close.");
      } catch (error) {
        failures.push(message(error));
      }
      signal?.removeEventListener("abort", abort);
      if (
        database &&
        (cleanup?.databaseRemoved !== true ||
          cleanup.namespaceRemoved !== true ||
          !Array.isArray(cleanup.failures) ||
          cleanup.failures.length)
      )
        failures.push("The notice host did not prove complete private cleanup.");
      if (!allowFailedExit && code !== 0) failures.push(`The notice host exited with ${code}.`);
      if (protocolError && !allowFailedExit) failures.push(message(protocolError));
      if (failures.length) throw Error(failures.join(" "));
      return { database: database ?? null, cleanup: cleanup ?? null, code, commands };
    })();
    return closePromise;
  }
  try {
    const value = await bounded(ready.promise, readyTimeout, "Notice host readiness timed out.");
    signal?.throwIfAborted();
    await bounded(readyCheck(), readyTimeout, "Notice API readiness probe timed out.");
    return {
      ready: value,
      commands,
      async send(command) {
        signal?.throwIfAborted();
        if (ended || stopping || protocolError)
          throw protocolError ?? Error("The notice host is closed.");
        if (pending) throw Error("Only one notice control command can be active.");
        const request = deferred();
        pending = { ...request, id: ++id, command };
        const bytes = `${JSON.stringify({ id, command })}\n`;
        if (Buffer.byteLength(bytes) > 65_536) {
          pending = undefined;
          throw Error("The notice control request is too large.");
        }
        child.stdin.write(bytes);
        try {
          return await bounded(
            request.promise,
            commandTimeout,
            "Notice control command timed out.",
          );
        } catch (error) {
          fail(error);
          throw error;
        }
      },
      close,
    };
  } catch (error) {
    try {
      await close("eof", true);
    } catch (failure) {
      throw new AggregateError([error, failure], `${message(error)} ${message(failure)}`);
    }
    throw error;
  }
}
