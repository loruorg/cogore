import { ExchangeError, writeText } from "@cogore/study/exchange";
import { useState } from "react";
import { copyText } from "../../../lib/clipboard";
import { download } from "../download";
import type { PanelProps } from "../ManagePanel";
import { send } from "./connect";
import { processFile } from "./process";
import { collect, type Selection, scopes } from "./select";

const formats = ["apkg", "connect", "quizlet", "csv", "markdown", "text"] as const;
type Format = (typeof formats)[number];
const mime = {
  quizlet: "text/plain",
  csv: "text/csv",
  markdown: "text/markdown",
  text: "text/plain",
};
const ext = { quizlet: "txt", csv: "csv", markdown: "md", text: "txt" };

export function ExportCards({ data, t }: PanelProps) {
  const { lessons, paths = [] } = data.graph;
  const [selection, set] = useState<Selection>(() => {
    const params = new URLSearchParams(location.search);
    const lesson = lessons.find((l) => l.id === params.get("lesson"));
    const path = paths.find((p) => p.id === params.get("path"));
    const selected = path ?? paths[0];
    return {
      scope: lesson ? "lesson" : path ? "path" : data.items.length ? "all" : "lesson",
      path: selected?.id ?? "",
      module: selected?.modules[0]?.id ?? "",
      lesson: lesson?.id ?? lessons[0]?.id ?? "",
    };
  });
  const [format, setFormat] = useState<Format>("apkg");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const { scope } = selection;
  const modules = paths.find((p) => p.id === selection.path)?.modules ?? [];
  async function save(copy: boolean) {
    setBusy(true);
    setMessage("");
    setError("");
    try {
      if (data.missing && (scope === "all" || scope === "missed")) {
        setError(t("exchange.missing"));
        return;
      }
      const notes = await collect(data, selection, t);
      if (!notes.length) throw new ExchangeError("empty");
      if (format === "connect") await send(notes);
      else if (format === "apkg") {
        const reply = await processFile({ notes });
        if (!("file" in reply)) throw new ExchangeError("invalid");
        download("cogore.apkg", reply.file, "application/octet-stream");
      } else {
        const text = writeText(notes, format);
        if (copy) await copyText(text);
        else download(`cogore-cards.${ext[format]}`, text, mime[format]);
      }
      setMessage(
        t(format === "connect" ? "exchange.sent" : copy ? "exchange.copied" : "exchange.ready", {
          count: notes.length,
        }),
      );
    } catch (e) {
      setError(
        t(
          e instanceof ExchangeError
            ? `exchange.${e.code}`
            : copy
              ? "exchange.failedCopy"
              : "exchange.invalid",
        ),
      );
    } finally {
      setBusy(false);
    }
  }
  const select = (key: "lesson" | "module" | "path", list: { id: string; title: string }[]) => (
    <label>
      {t(`exchange.${key}`)}
      <select
        value={selection[key]}
        onChange={(event) => {
          const value = event.target.value;
          set({
            ...selection,
            [key]: value,
            ...(key === "path"
              ? { module: paths.find((p) => p.id === value)?.modules[0]?.id ?? "" }
              : {}),
          });
        }}
      >
        {list.map((item) => (
          <option key={item.id} value={item.id}>
            {item.title}
          </option>
        ))}
      </select>
    </label>
  );
  return (
    <fieldset
      className="review-form"
      disabled={busy}
      onChange={() => {
        setMessage("");
        setError("");
      }}
    >
      <label>
        {t("exchange.scope")}
        <select
          value={scope}
          onChange={(event) =>
            set({ ...selection, scope: event.target.value as Selection["scope"] })
          }
        >
          {scopes.map((value) => (
            <option
              key={value}
              value={value}
              disabled={!paths.length && (value === "module" || value === "path")}
            >
              {t(`exchange.${value}`)}
            </option>
          ))}
        </select>
      </label>
      {scope === "missed" && <p>{t("exchange.missHelp")}</p>}
      {scope === "lesson" && select("lesson", lessons)}
      {(scope === "module" || scope === "path") && select("path", paths)}
      {scope === "module" && select("module", modules)}
      <label>
        {t("exchange.format")}
        <select value={format} onChange={(event) => setFormat(event.target.value as Format)}>
          {formats.map((value) => (
            <option key={value} value={value}>
              {t(`exchange.${value}`)}
            </option>
          ))}
        </select>
      </label>
      {format === "connect" ? (
        <>
          <p>{t("exchange.connectHelp", { origin: location.origin })}</p>
          <p>{t("exchange.connectLimit")}</p>
        </>
      ) : format === "apkg" ? (
        <p>{t("exchange.packageHelp")}</p>
      ) : (
        <>
          {format === "quizlet" && <p>{t("exchange.exportQuizlet")}</p>}
          <p>{t("exchange.plain")}</p>
        </>
      )}
      <div className="review-next">
        <button
          type="button"
          className="btn btn-primary"
          onClick={() => void save(format === "quizlet")}
        >
          {t(
            format === "connect"
              ? "exchange.send"
              : format === "quizlet"
                ? "exchange.copy"
                : "exchange.download",
          )}
        </button>
        {format === "quizlet" && (
          <button type="button" className="btn btn-text" onClick={() => void save(false)}>
            {t("exchange.download")}
          </button>
        )}
      </div>
      {error && <p role="alert">{error}</p>}
      {(busy || message) && <p role="status">{busy ? t("exchange.busy") : message}</p>}
    </fieldset>
  );
}
