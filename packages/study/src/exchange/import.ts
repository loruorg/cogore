import type { Database, SqlJsStatic, SqlValue } from "sql.js";
import { day, type Schedule } from "../review/schedule.ts";
import { openArchive } from "./archive.ts";
import {
  ExchangeError,
  type Imported,
  include,
  limit,
  plain,
  preview,
  type Side,
  tagsOf,
  valid,
} from "./cards.ts";

function schedules(db: Database, now: number) {
  const created = Number(db.exec("SELECT crt FROM col LIMIT 1")[0]?.values[0]?.[0]) * 1000;
  valid(Number.isFinite(created));
  const result = new Map<number, Schedule>();
  const statement = db.prepare(
    "SELECT nid,type,queue,due,ivl,reps,lapses,odue,odid,data FROM cards WHERE type IN (1,2,3) LIMIT 50001",
  );
  try {
    let count = 0;
    while (statement.step()) {
      limit(++count > 50000);
      const [nid, type, queue, due, ivl, reps, lapses, odue, odid, data] = statement.get();
      const value = Number(odid ? odue : due);
      const time = queue === 1 || value > 100_000_000 ? value * 1000 : created + value * day;
      if (!Number.isFinite(time) || time < 0 || time > now + 36500 * day) continue;
      const prior = result.get(Number(nid));
      if (prior && Date.parse(prior.due) <= time) continue;
      const days = Math.max(0, Math.min(Number(ivl) || 0, 36500));
      const last = Math.min(now, time - days * day);
      let stability = days || 0.4,
        difficulty = 5;
      if (typeof data === "string" && data.startsWith("{")) {
        const memory: unknown = JSON.parse(data);
        if (memory && typeof memory === "object") {
          if ("s" in memory && typeof memory.s === "number" && memory.s > 0 && memory.s <= 36500)
            stability = memory.s;
          if ("d" in memory && typeof memory.d === "number" && memory.d >= 1 && memory.d <= 10)
            difficulty = memory.d;
        }
      }
      result.set(Number(nid), {
        phase: type === 1 ? "learning" : type === 3 ? "relearning" : "review",
        stability,
        fast: stability * 0.8,
        difficulty,
        due: new Date(time).toISOString(),
        last: new Date(last).toISOString(),
        first: "",
        reps: Math.max(1, Number(reps) || 1),
        lapses: Math.max(0, Number(lapses) || 0),
        days,
        step: 0,
      });
    }
  } finally {
    statement.free();
  }
  return result;
}

function text(value: SqlValue | undefined) {
  valid(typeof value === "string");
  limit(value.length > 65536);
  return value;
}
export function importPackage(sql: SqlJsStatic, bytes: Uint8Array, now = Date.now()) {
  try {
    const archive = openArchive(bytes);
    const db = new sql.Database(archive.database);
    try {
      db.run("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON; PRAGMA hard_heap_limit=100663296;");
      const tables = db.exec(
        "SELECT name FROM sqlite_master WHERE type='table' AND name IN ('col','cards','notes') AND rootpage>0",
      );
      valid(tables[0]?.values.length === 3);
      const dates = schedules(db, now);
      const result = preview();
      const stmt = db.prepare("SELECT id,guid,flds,tags FROM notes LIMIT 10001");
      try {
        while (stmt.step()) {
          const [id, guid, fields, tags] = stmt.get();
          const schedule = dates.get(Number(id));
          const images: Imported["images"] = [];
          const extract = (html: string, side: Side) =>
            plain(html, (name) => {
              if (images.length >= 8) return;
              const picture = archive.image(name);
              if (picture) images.push({ ...picture, side });
            });
          const [front = "", ...back] = text(fields).split("\u001f");
          limit(back.length > 255);
          include(result, {
            front: extract(front, "front"),
            back: back
              .map((value) => extract(value, "back"))
              .filter(Boolean)
              .join("\n"),
            guid: text(guid),
            tags: tagsOf(text(tags)).filter((tag) => !tag.startsWith("cogore_id_")),
            images,
            ...(schedule ? { schedule } : {}),
          });
        }
      } finally {
        stmt.free();
      }
      result.omitted = archive.omitted();
      return result;
    } finally {
      db.close();
    }
  } catch (error) {
    if (error instanceof ExchangeError) throw error;
    throw new ExchangeError("invalid");
  }
}
