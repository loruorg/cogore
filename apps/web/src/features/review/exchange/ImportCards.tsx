import { ExchangeError, fileLimit, type Preview, type TextFormat } from "@cogore/study/exchange";
import { useState } from "react";
import { studyOwner } from "../../../state/study";
import type { PanelProps } from "../ManagePanel";
import { Pictures } from "./Pictures";
import { processFile } from "./process";
import { planImport } from "./save";

const formats = ["anki", "quizlet", "csv", "markdown", "text"] as const;
const accept = {
  anki: ".apkg,.colpkg,.txt,.tsv",
  quizlet: ".txt,.tsv",
  csv: ".csv",
  markdown: ".md,.markdown",
  text: ".txt,.tsv",
};
const separator = (s: string) => s.replaceAll("\\t", "\t").replaceAll("\\n", "\n");

export function ImportCards({ data, t, onChange }: PanelProps) {
  const [format, setFormat] = useState<TextFormat>("anki");
  const [input, setInput] = useState<string | File>("");
  const [field, setField] = useState("\\t");
  const [row, setRow] = useState("\\n");
  const [sample, show] = useState<Preview>();
  const [busy, setBusy] = useState(false);
  const [keep, setKeep] = useState(false);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [owner] = useState(studyOwner);
  const reset = () => {
    show(undefined);
    setKeep(false);
    setMessage("");
    setError("");
  };
  async function inspect() {
    setBusy(true);
    reset();
    try {
      if ((typeof input === "string" ? input.length : input.size) > fileLimit)
        throw new ExchangeError("large");
      const reply = await processFile({
        input,
        format,
        separators: { field: separator(field), row: separator(row) },
      });
      if (!("preview" in reply)) throw new ExchangeError("invalid");
      if (!reply.preview.cards.length) setError(t("exchange.previewEmpty"));
      show(reply.preview);
    } catch (e) {
      setError(t(e instanceof ExchangeError ? `exchange.${e.code}` : "exchange.invalid"));
    } finally {
      setBusy(false);
    }
  }
  const plan = sample && planImport(data.rows, sample.cards, keep);
  async function save() {
    if (!plan || busy || studyOwner() !== owner) return;
    setBusy(true);
    setError("");
    try {
      await plan.save();
      setInput("");
      reset();
      setMessage(t("exchange.saved", { added: plan.added, updated: plan.updated }));
      await onChange();
    } catch {
      setError(t("exchange.failedSave"));
    } finally {
      setBusy(false);
    }
  }
  const examples = plan?.examples ?? [];
  const images = sample?.cards.reduce((n, c) => n + c.images.length, 0) ?? 0;
  return (
    <fieldset className="review-form" disabled={busy}>
      <p>{t("exchange.local")}</p>
      {!examples.length && (
        <>
          <label>
            {t("exchange.format")}
            <select
              value={format}
              onChange={(event) => {
                reset();
                setInput("");
                setFormat(event.target.value as TextFormat);
              }}
            >
              {formats.map((value) => (
                <option key={value} value={value}>
                  {t(`exchange.${value}`)}
                </option>
              ))}
            </select>
          </label>
          {format === "anki" && (
            <p>
              {t("exchange.fileHint")} {t("exchange.limit")}
            </p>
          )}
          {format === "quizlet" && (
            <>
              <p>{t("exchange.importQuizlet")}</p>
              <div className="exchange-separators">
                <label>
                  {t("exchange.field")}
                  <input
                    value={field}
                    maxLength={32}
                    onChange={(event) => {
                      reset();
                      setField(event.target.value);
                    }}
                  />
                </label>
                <label>
                  {t("exchange.row")}
                  <input
                    value={row}
                    maxLength={32}
                    onChange={(event) => {
                      reset();
                      setRow(event.target.value);
                    }}
                  />
                </label>
              </div>
              <p>{t("exchange.tabHelp")}</p>
            </>
          )}
          <div className="review-next">
            <label className="btn btn-secondary review-file">
              <input
                type="file"
                accept={accept[format]}
                onChange={(event) => {
                  const file = event.target.files?.[0];
                  if (file) {
                    reset();
                    setInput(file);
                  }
                  event.target.value = "";
                }}
              />
              {t("exchange.file")}
            </label>
            {typeof input !== "string" && <span>{input.name}</span>}
          </div>
          {typeof input === "string" && (
            <label>
              {t("exchange.paste")}
              <textarea
                rows={3}
                value={input}
                onChange={(event) => {
                  reset();
                  setInput(event.target.value);
                }}
              />
            </label>
          )}
        </>
      )}
      {sample && plan && (
        <>
          {examples.length > 0 && (
            <>
              <strong role="status">
                {t("exchange.count", { added: plan.added, updated: plan.updated })}
              </strong>
              {sample.cards.length > plan.added + plan.updated && (
                <p>
                  {t("exchange.duplicate", {
                    count: sample.cards.length - plan.added - plan.updated,
                  })}
                </p>
              )}
              <p>
                {t("exchange.sample", { shown: examples.length, total: plan.added + plan.updated })}
              </p>
              <ul className="exchange-examples">
                {examples.map(([id, card]) => (
                  <li key={id}>
                    <strong>{card.front}</strong>
                    <Pictures images={card.images} side="front" t={t} />
                    <span>{card.back}</span>
                    <Pictures images={card.images} side="back" t={t} />
                    {card.tags.length > 0 && <span>{card.tags.join(" · ")}</span>}
                  </li>
                ))}
              </ul>
              {sample.cards.some((card) => card.schedule) && (
                <label className="exchange-keep">
                  <input
                    type="checkbox"
                    checked={keep}
                    onChange={(event) => setKeep(event.target.checked)}
                  />
                  {t("exchange.keep")}
                </label>
              )}
            </>
          )}
          {sample.skipped > 0 && <p>{t("exchange.skipped", { count: sample.skipped })}</p>}
          {images > 0 && <p>{t("exchange.imageCount", { count: images })}</p>}
          {sample.omitted > 0 && <p>{t("exchange.omitted", { count: sample.omitted })}</p>}
        </>
      )}
      {format === "anki" && (!examples.length || !!sample?.omitted) && (
        <p>{t("exchange.images")}</p>
      )}
      {error && <p role="alert">{error}</p>}
      {(busy || message) && <p role="status">{busy ? t("exchange.busy") : message}</p>}
      <div className="review-next">
        {examples.length ? (
          <button className="btn btn-primary" type="button" onClick={() => void save()}>
            {t("exchange.save")}
          </button>
        ) : (
          <button
            className="btn btn-primary"
            type="button"
            disabled={!input}
            onClick={() => void inspect()}
          >
            {t("exchange.preview")}
          </button>
        )}
        {(input || sample) && (
          <button
            className="btn btn-text"
            type="button"
            onClick={() => {
              reset();
              setInput("");
            }}
          >
            {t("review.own.cancel")}
          </button>
        )}
      </div>
    </fieldset>
  );
}
