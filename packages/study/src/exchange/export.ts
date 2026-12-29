import type { Database, SqlJsStatic } from "sql.js";
import { field, join, makeArchive, utf8 } from "./archive.ts";
import { ExchangeError, fileLimit, limit, maxCards, type Note, plain } from "./cards.ts";
import { answer, fieldNames, modelName, question, render, style } from "./render.ts";

// The model ID and field ordinals must survive changes to the lesson text.
const model = 1735689600137;
const sep = "\u001f";

function collection(db: Database, now: number) {
  const seconds = Math.floor(now / 1000);
  db.run(`
    CREATE TABLE col(id INTEGER PRIMARY KEY,crt INTEGER,mod INTEGER,scm INTEGER,ver INTEGER,dty INTEGER,usn INTEGER,ls INTEGER,conf TEXT,models TEXT,decks TEXT,dconf TEXT,tags TEXT);
    CREATE TABLE notes(id INTEGER PRIMARY KEY,guid TEXT,mid INTEGER,mod INTEGER,usn INTEGER,tags TEXT,flds TEXT,sfld INTEGER,csum INTEGER,flags INTEGER,data TEXT);
    CREATE TABLE cards(id INTEGER PRIMARY KEY,nid INTEGER,did INTEGER,ord INTEGER,mod INTEGER,usn INTEGER,type INTEGER,queue INTEGER,due INTEGER,ivl INTEGER,factor INTEGER,reps INTEGER,lapses INTEGER,left INTEGER,odue INTEGER,odid INTEGER,flags INTEGER,data TEXT);
    CREATE TABLE revlog(id INTEGER PRIMARY KEY,cid INTEGER,usn INTEGER,ease INTEGER,ivl INTEGER,lastIvl INTEGER,factor INTEGER,time INTEGER,type INTEGER);
    CREATE TABLE graves(oid INTEGER,type INTEGER,usn INTEGER,PRIMARY KEY(oid,type));
    CREATE TABLE deck_config(id INTEGER PRIMARY KEY,name TEXT,mtime_secs INTEGER,usn INTEGER,config BLOB);
    CREATE TABLE config(key TEXT PRIMARY KEY,usn INTEGER,mtime_secs INTEGER,val BLOB);
    CREATE TABLE fields(ntid INTEGER,ord INTEGER,name TEXT,config BLOB,PRIMARY KEY(ntid,ord));
    CREATE TABLE templates(ntid INTEGER,ord INTEGER,name TEXT,mtime_secs INTEGER,usn INTEGER,config BLOB,PRIMARY KEY(ntid,ord));
    CREATE TABLE notetypes(id INTEGER PRIMARY KEY,name TEXT,mtime_secs INTEGER,usn INTEGER,config BLOB);
    CREATE TABLE decks(id INTEGER PRIMARY KEY,name TEXT,mtime_secs INTEGER,usn INTEGER,common BLOB,kind BLOB);
    CREATE TABLE tags(tag TEXT PRIMARY KEY,usn INTEGER,collapsed INTEGER,config BLOB);
    CREATE INDEX idx_cards_nid ON cards(nid);
  `);
  const day = new Date(now);
  day.setHours(4, 0, 0, 0);
  if (day.getTime() > now) day.setDate(day.getDate() - 1);
  db.run("INSERT INTO col VALUES(1,?,?,?,18,0,0,0,'','','','','')", [
    day.getTime() / 1000,
    now,
    now,
  ]);
  db.run("INSERT INTO config VALUES('schedVer',0,0,?)", [utf8.encode("2")]);
  db.run("INSERT INTO config VALUES('sched2021',0,0,?)", [utf8.encode("true")]);
  const required = join([field(2, 1), field(3, Uint8Array.of(0))]);
  db.run("INSERT INTO notetypes VALUES(?,?,0,0,?)", [
    model,
    modelName,
    join([field(3, style), field(8, required)]),
  ]);
  for (const [index, name] of fieldNames.entries()) {
    db.run("INSERT INTO fields VALUES(?,?,?,?)", [
      model,
      index,
      name,
      join([field(3, "Arial"), field(4, 20), field(9, model + index)]),
    ]);
  }
  db.run("INSERT INTO templates VALUES(?,0,?,0,0,?)", [
    model,
    modelName,
    join([field(1, question), field(2, answer), field(8, model)]),
  ]);
  const decks = new Map<string, number>();
  return (path: string[]) => {
    let name = "",
      id = 1;
    for (const part of path) {
      name = name ? name + sep + part : part;
      const known = decks.get(name);
      if (known) {
        id = known;
        continue;
      }
      id = now + decks.size;
      decks.set(name, id);
      db.run("INSERT INTO decks VALUES(?,?,?,-1,?,?)", [
        id,
        name,
        seconds,
        field(1, 1),
        field(1, field(1, 1)),
      ]);
    }
    return id;
  };
}

export async function exportPackage(sql: SqlJsStatic, notes: readonly Note[], now = Date.now()) {
  if (!notes.length) throw new ExchangeError("empty");
  limit(notes.length > maxCards);
  const db = new sql.Database();
  const media = new Map<string, Uint8Array>();
  const seconds = Math.floor(now / 1000);
  try {
    db.run("BEGIN");
    const deckId = collection(db, now);
    for (const [index, note] of notes.entries()) {
      const { guid, fields, tags, deck, media: pictures } = await render(note);
      for (const [name, picture] of pictures) {
        if (!media.has(name))
          media.set(
            name,
            Uint8Array.from(atob(picture.base64), (ch) => ch.charCodeAt(0)),
          );
      }
      const id = now + index;
      const sort = plain(fields.Front);
      const digest = await crypto.subtle.digest("SHA-1", utf8.encode(sort));
      db.run("INSERT INTO notes VALUES(?,?,?,?,-1,?,?,?,?,0,'')", [
        id,
        guid,
        model,
        seconds,
        ` ${tags.join(" ")} `,
        Object.values(fields).join(sep),
        sort,
        new DataView(digest).getUint32(0),
      ]);
      db.run("INSERT INTO cards VALUES(?,?,?,0,?,-1,0,0,?,0,0,0,0,0,0,0,0,'{}')", [
        id,
        id,
        deckId(deck),
        seconds,
        index + 1,
      ]);
    }
    db.run("COMMIT");
    const bytes = await makeArchive(db.export(), media);
    limit(bytes.length > fileLimit);
    return bytes;
  } finally {
    db.close();
  }
}
