import {
  answer,
  ExchangeError,
  fieldNames,
  modelName,
  type Note,
  question,
  render,
  style,
} from "@cogore/study/exchange";

interface Action {
  action: string;
  params: Record<string, unknown>;
}
function result(response: unknown) {
  if (
    !response ||
    typeof response !== "object" ||
    !("result" in response) ||
    !("error" in response) ||
    response.error
  )
    throw new ExchangeError("connection");
  return response.result;
}

async function request(action: string, params: Record<string, unknown> = {}) {
  try {
    const response = await fetch("http://127.0.0.1:8765", {
      method: "POST",
      credentials: "omit",
      redirect: "error",
      referrerPolicy: "no-referrer",
      signal: AbortSignal.timeout(action === "requestPermission" ? 60000 : 30000),
      body: JSON.stringify({ action, version: 6, params }),
    });
    if (!response.ok) throw new ExchangeError("connection");
    return result(await response.json());
  } catch {
    throw new ExchangeError("connection");
  }
}
async function multi(actions: Action[]) {
  if (!actions.length) return [];
  const out = await request("multi", { actions: actions.map((a) => ({ ...a, version: 6 })) });
  if (!Array.isArray(out) || out.length !== actions.length) throw new ExchangeError("connection");
  return out.map(result);
}

export async function send(notes: readonly Note[]) {
  const permission = await request("requestPermission");
  if (
    !permission ||
    typeof permission !== "object" ||
    !("permission" in permission) ||
    permission.permission !== "granted"
  )
    throw new ExchangeError("denied");
  if ("requireApiKey" in permission && permission.requireApiKey) throw new ExchangeError("locked");
  const models = await request("modelNames");
  if (!Array.isArray(models)) throw new ExchangeError("connection");
  if (!models.includes(modelName))
    await request("createModel", {
      modelName,
      inOrderFields: fieldNames,
      css: style,
      cardTemplates: [{ Name: modelName, Front: question, Back: answer }],
    });
  const decks = new Set<string>();
  const media = new Set<string>();
  for (let start = 0; start < notes.length; start += 50) {
    const batch = await Promise.all(notes.slice(start, start + 50).map(render));
    const found = await multi(
      batch.map(({ marker }) => ({
        action: "findNotes",
        params: { query: `note:Cogore tag:${marker}` },
      })),
    );
    const prepare: Action[] = [],
      save: Action[] = [];
    for (const [index, { deck, fields, tags, media: pictures }] of batch.entries()) {
      const ids = found[index];
      if (!Array.isArray(ids) || ids.length > 1 || ids.some((id) => !Number.isSafeInteger(id)))
        throw new ExchangeError("connection");
      const deckName = deck.join("::");
      if (!ids.length && !decks.has(deckName)) {
        decks.add(deckName);
        prepare.push({ action: "createDeck", params: { deck: deckName } });
      }
      for (const [filename, pic] of pictures)
        if (!media.has(filename)) {
          media.add(filename);
          prepare.push({ action: "storeMediaFile", params: { filename, data: pic.base64 } });
        }
      if (ids.length) {
        save.push({ action: "updateNoteFields", params: { note: { id: ids[0], fields } } });
        save.push({ action: "addTags", params: { notes: ids, tags: tags.join(" ") } });
      } else
        save.push({
          action: "addNote",
          params: {
            note: { deckName, modelName, fields, tags, options: { allowDuplicate: true } },
          },
        });
    }
    await multi(prepare);
    await multi(save);
  }
}
