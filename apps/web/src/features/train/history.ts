import { decode, encode, type RecordRun } from "./game";

const key = "cogore:train:1";
export function readRuns(): RecordRun[] {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(key) ?? "[]");
    if (!Array.isArray(raw)) return [];
    return raw.slice(0, 6).flatMap((row) => {
      const result = decode(row?.code);
      if (
        !result ||
        typeof row.sample !== "string" ||
        row.sample.length > 100 ||
        !Array.isArray(row.curve) ||
        row.curve.length > 247 ||
        !row.curve.every(
          (p: unknown) => Array.isArray(p) && p.length === 2 && p.every(Number.isFinite),
        )
      )
        return [];
      return [{ ...result, curve: row.curve, sample: row.sample }];
    });
  } catch {
    return [];
  }
}

export function best(runs: RecordRun[]) {
  return runs.reduce<RecordRun | undefined>(
    (low, r) => (!low || r.score < low.score ? r : low),
    undefined,
  );
}
export function remember(run: RecordRun, previous: RecordRun[]) {
  const all = [run, ...previous.filter((r) => encode(r) !== encode(run))];
  const high = best(all);
  const kept = all.slice(0, 6);
  if (high && !kept.includes(high)) kept[5] = high;
  return kept;
}
export function save(runs: RecordRun[]) {
  try {
    if (!runs.length) localStorage.removeItem(key);
    else
      localStorage.setItem(
        key,
        JSON.stringify(runs.map((r) => ({ code: encode(r), sample: r.sample, curve: r.curve }))),
      );
    return true;
  } catch {
    return false;
  }
}

export async function dailyReward() {
  const award = async () => {
    const { dayOf } = await import("@cogore/study/game");
    const { reward } = await import("../../state/game");
    const date = dayOf(Date.now());
    const key = "cogore:train:reward";
    if (localStorage.getItem(key) === date) return;
    await reward({ act: "lab" });
    localStorage.setItem(key, date);
  };
  if (navigator.locks) await navigator.locks.request("cogore:train:reward", award);
  else await award();
}
