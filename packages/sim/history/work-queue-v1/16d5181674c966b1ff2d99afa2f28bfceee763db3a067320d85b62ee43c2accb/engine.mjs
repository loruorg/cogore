export const MAX_SAVED_BYTES = 2 * 1024 * 1024;
const MAX_OUTPUT_BYTES = 4 * 1024 * 1024;

export function bounded(value, bytes = MAX_SAVED_BYTES) {
  const pending = [[value, 0, false]],
    seen = new Set();
  let count = 0;
  while (pending.length) {
    const [item, depth, leave] = pending.pop();
    if (leave) {
      seen.delete(item);
      continue;
    }
    if (++count > 131072 || depth > 32) throw Error("history.invalid");
    if (item && typeof item === "object") {
      if (seen.has(item)) throw Error("history.invalid");
      seen.add(item);
      if (!Array.isArray(item) && Object.getPrototypeOf(item) !== Object.prototype)
        throw Error("history.invalid");
      pending.push([item, depth, true]);
      for (const child of Object.values(item)) pending.push([child, depth + 1, false]);
    } else if (!["string", "number", "boolean"].includes(typeof item) && item !== null)
      throw Error("history.invalid");
    if (typeof item === "number" && (!Number.isFinite(item) || Object.is(item, -0)))
      throw Error("history.invalid");
  }
  const text = JSON.stringify(value);
  if (new TextEncoder().encode(text).byteLength > bytes) throw Error("history.invalid");
  return text;
}
export function exact(value, fields) {
  if (
    !value ||
    typeof value !== "object" ||
    Array.isArray(value) ||
    Object.keys(value).sort().join("|") !== [...fields].sort().join("|")
  )
    throw Error("history.invalid");
}
export function stable(value) {
  return JSON.stringify(value, (_key, item) =>
    item && typeof item === "object" && !Array.isArray(item)
      ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)))
      : item,
  );
}
const integer = (value, min, max) =>
  Number.isSafeInteger(value) && !Object.is(value, -0) && value >= min && value <= max;
const hash = (value) => typeof value === "string" && /^[a-f0-9]{64}$/.test(value);

/** Frozen validators and the trusted archive are dependencies, never request fields. */
export function selectSaved(progress, ordinal, identity, pack, validators) {
  bounded(progress);
  exact(progress, [
    "schema",
    "challengeId",
    "contentVersion",
    "simVersion",
    "attemptId",
    "revision",
    "stages",
    "burnIn",
  ]);
  if (
    progress.schema !== 1 ||
    progress.challengeId !== "work-queue" ||
    progress.contentVersion !== identity.contentVersion ||
    progress.simVersion !== identity.simVersion ||
    !/^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/.test(progress.attemptId) ||
    !Array.isArray(progress.stages) ||
    progress.stages.length > 6 ||
    !integer(progress.revision, 0, 8) ||
    !integer(ordinal, 1, 7)
  )
    throw Error("history.invalid");
  const challenge = pack.challenges["work-queue"];
  if (
    challenge?.spec.stages.length !== 6 ||
    pack.contentVersion !== identity.contentVersion ||
    pack.simVersion !== identity.simVersion ||
    progress.revision !==
      progress.stages.length + (progress.burnIn ? 1 : 0) + (progress.burnIn?.result ? 1 : 0)
  )
    throw Error("history.invalid");
  const passes = progress.stages.map((pass, index) => {
    exact(pass, ["stageId", "hintTier", "board", "report", "inputHash"]);
    const declared = challenge.spec.stages[index],
      built = challenge.stages[declared.id];
    if (
      pass.stageId !== declared.id ||
      !integer(pass.hintTier, 0, 3) ||
      !hash(pass.inputHash) ||
      !built ||
      built.spec.lab?.kind !== "workQueue" ||
      built.spec.lab.source.schema !== 1 ||
      built.spec.simVersion !== identity.simVersion
    )
      throw Error("history.invalid");
    const board = validators.board(pass.board),
      report = validators.report(pass.report);
    if (
      !report.pass ||
      !integer(report.stars, 1, 3) ||
      report.simVersion !== identity.simVersion ||
      board.catalogVersion !== identity.catalogVersion ||
      board.priceTable !== built.spec.priceTable ||
      !identity.priceVersions.includes(board.priceTable)
    )
      throw Error("history.invalid");
    return { built, board, report, inputHash: pass.inputHash, hintTier: pass.hintTier };
  });
  let final;
  if (progress.burnIn !== null) {
    exact(progress.burnIn, ["board", "result"]);
    const board = validators.board(progress.burnIn.board),
      last = passes.at(-1);
    if (passes.length !== 6 || stable(board) !== stable(last.board)) throw Error("history.invalid");
    if (progress.burnIn.result !== null) {
      exact(progress.burnIn.result, ["report", "inputHash"]);
      const result = progress.burnIn.result,
        report = validators.report(result.report);
      if (
        !hash(result.inputHash) ||
        report.simVersion !== identity.simVersion ||
        !integer(report.stars, 0, 3)
      )
        throw Error("history.invalid");
      final = {
        board,
        report,
        inputHash: result.inputHash,
        hintTier: 0,
        built: {
          ...last.built,
          spec: {
            ...last.built.spec,
            seed: challenge.spec.burnIn.seed,
            events: [...last.built.spec.events, ...challenge.spec.burnIn.events],
          },
        },
      };
    }
  }
  const selected = ordinal === 7 ? final : passes[ordinal - 1];
  if (!selected) throw Error("history.pending");
  const prices = pack.prices[selected.built.spec.priceTable];
  if (!prices) throw Error("history.invalid");
  return {
    ...selected,
    prices,
    catalogVersion: identity.catalogVersion,
    options: {
      par: selected.built.par,
      hintTier: selected.hintTier,
      timeline: false,
      visual: false,
    },
  };
}

/** This lower boundary accepts only a caller-selected trusted level. It is not exposed by the worker. */
export function createReplaySession(selected, modules, validators) {
  const { built, board, report, inputHash, prices, catalogVersion } = selected;
  const host = new modules.labs.WasmLabSession(
    JSON.stringify(built.spec),
    JSON.stringify(prices),
    catalogVersion,
  );
  try {
    if (JSON.parse(host.set_board(JSON.stringify(board))).valid !== true)
      throw Error("history.invalid");
    const options = JSON.stringify(selected.options);
    const outputText = host.run_summary(options);
    if (new TextEncoder().encode(outputText).byteLength > MAX_OUTPUT_BYTES)
      throw Error("history.invalid");
    const output = JSON.parse(outputText);
    if (stable(validators.report(output.report)) !== stable(validators.report(report)))
      throw Error("history.invalid");
    const view = (text) => {
      if (new TextEncoder().encode(text).byteLength > MAX_OUTPUT_BYTES)
        throw Error("history.invalid");
      const result = validators.view(JSON.parse(text), text);
      if (result.inputHash !== inputHash || result.result.modelVersion !== "work-queue/1")
        throw Error("history.invalid");
      return result;
    };
    view(host.queue_start(options));
    const finish = view(host.queue_finish());
    if (report.pass && !finish.result.pass) throw Error("history.invalid");
    const initial = view(host.queue_start(options));
    let closed = false;
    const live = () => {
      if (closed) throw Error("history.changed");
    };
    return {
      initial,
      reportHash: output.hash,
      step(count) {
        live();
        if (!integer(count, 1, 256)) throw Error("history.invalid");
        return view(host.queue_step(count));
      },
      scrub(cursor) {
        live();
        if (!integer(cursor, 0, finish.result.cursor)) throw Error("history.invalid");
        return view(host.queue_scrub(cursor));
      },
      close() {
        if (!closed) {
          closed = true;
          host.free();
        }
      },
    };
  } catch (error) {
    host.free();
    throw error;
  }
}

export function createHistoryEngine({ identity, archiveKey, load, validators }) {
  let generation = 0,
    current;
  const clear = () => {
    generation++;
    current?.session.close();
    current = undefined;
  };
  return {
    async open(input) {
      clear();
      const captured = generation;
      bounded(input);
      exact(input, ["bundleKey", "ownerGeneration", "progress", "ordinal"]);
      if (
        input.bundleKey !== archiveKey ||
        typeof input.ownerGeneration !== "string" ||
        input.ownerGeneration.length < 1 ||
        input.ownerGeneration.length > 128
      )
        throw Error("history.invalid");
      const modules = await load();
      if (captured !== generation) throw Error("history.changed");
      const selected = selectSaved(
        input.progress,
        input.ordinal,
        identity,
        modules.pack,
        validators,
      );
      const session = createReplaySession(selected, modules, validators);
      if (captured !== generation) {
        session.close();
        throw Error("history.changed");
      }
      const token = crypto.randomUUID();
      current = { token, ownerGeneration: input.ownerGeneration, session };
      return {
        token,
        ownerGeneration: input.ownerGeneration,
        view: session.initial,
        reportHash: session.reportHash,
      };
    },
    command(input) {
      try {
        bounded(input, 1024);
        exact(input, ["type", "token", "ownerGeneration", "value"]);
        if (
          !current ||
          current.token !== input.token ||
          current.ownerGeneration !== input.ownerGeneration
        ) {
          clear();
          throw Error("history.changed");
        }
        if (!["step", "scrub"].includes(input.type)) throw Error("history.invalid");
        return {
          token: current.token,
          ownerGeneration: current.ownerGeneration,
          view: current.session[input.type](input.value),
        };
      } catch (error) {
        clear();
        throw error;
      }
    },
    close: clear,
  };
}
