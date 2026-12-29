import { isCloze, isLeech, ownLimit, ownProblem } from "@cogore/study/review";
import { type FormEvent, useRef, useState } from "react";
import { pauseCard, removeCard, saveOwnCard } from "../../state/study-review";
import Exchange from "./exchange/Exchange";
import { Pictures } from "./exchange/Pictures";
import type { PanelProps } from "./ManagePanel";

const problems = {
  front: "review.own.needFront",
  back: "review.own.needBack",
  long: "review.own.tooLong",
} as const;

/** Add, find and change own cards, and move them as text. */
export function OwnCards({ companion, data, onChange, t, tag }: PanelProps) {
  const [editing, setEditing] = useState<string | null>(null);
  const [front, setFront] = useState("");
  const [back, setBack] = useState("");
  const [find, setFind] = useState("");
  const [note, setNote] = useState("");
  const [problem, setProblem] = useState<keyof typeof problems | null>(null);
  const form = useRef<HTMLFormElement>(null);
  const [exchange, setExchange] = useState(() => location.hash === "#exchange");
  const search = useRef<HTMLInputElement>(null);

  const own = [...data.rows]
    .flatMap(([key, row]) => (row.own ? [{ key, ...row, own: row.own }] : []))
    .sort((a, b) => (a.added < b.added ? 1 : -1));
  const wanted = find.trim().toLocaleLowerCase(tag);
  const found = own.filter(({ own: card, imported }) =>
    `${card.front}\n${card.back}\n${imported?.tags.join(" ") ?? ""}`
      .toLocaleLowerCase(tag)
      .includes(wanted),
  );

  const edit = (key: string | null, card = { front: "", back: "" }) => {
    setEditing(key);
    setFront(card.front);
    setBack(card.back);
    setProblem(null);
    if (key) {
      form.current?.scrollIntoView({ block: "center" });
      form.current?.querySelector("textarea")?.focus({ preventScroll: true });
    }
  };
  const save = async (event: FormEvent) => {
    event.preventDefault();
    const card = { front: front.trim(), back: back.trim() };
    const wrong = ownProblem(card);
    setProblem(wrong);
    if (wrong) {
      form.current?.querySelectorAll("textarea")[wrong === "back" ? 1 : 0]?.focus();
      return;
    }
    await saveOwnCard(card, editing ?? undefined);
    setNote(t(editing ? "review.own.changed" : "review.own.added"));
    edit(null);
    await onChange();
    form.current?.querySelector("textarea")?.focus();
  };
  if (exchange)
    return (
      <Exchange
        data={data}
        t={t}
        tag={tag}
        onChange={onChange}
        close={() => {
          if (location.hash === "#exchange") history.replaceState(null, "", location.pathname);
          setExchange(false);
        }}
      />
    );

  return (
    <div className="review-panel">
      <form className="review-form" ref={form} onSubmit={(event) => void save(event)} noValidate>
        <div className="review-top">
          <h2>{t(editing ? "review.own.edit" : "review.own.add")}</h2>
          <button type="button" className="btn btn-secondary" onClick={() => setExchange(true)}>
            {t("review.own.file")}
          </button>
        </div>
        <label>
          <span>{t("review.own.front")}</span>
          <textarea
            rows={3}
            maxLength={ownLimit}
            value={front}
            aria-invalid={problem === "front"}
            aria-describedby="own-help"
            onChange={(event) => setFront(event.target.value)}
          />
        </label>
        <p id="own-help">{t("review.own.gapHelp", { example: "{{42}}" })}</p>
        <label>
          <span>{t(isCloze(front) ? "review.own.backOptional" : "review.own.back")}</span>
          <textarea
            rows={3}
            maxLength={ownLimit}
            value={back}
            aria-invalid={problem === "back"}
            onChange={(event) => setBack(event.target.value)}
          />
        </label>
        {problem && <p role="alert">{t(problems[problem])}</p>}
        <div className="review-next">
          <button className="btn btn-primary" type="submit">
            {t(editing ? "review.own.save" : "review.own.addButton")}
          </button>
          {editing && (
            <button className="btn btn-text" type="button" onClick={() => edit(null)}>
              {t("review.own.cancel")}
            </button>
          )}
        </div>
      </form>
      <p className="review-status" aria-live="polite">
        {note}
      </p>

      <section className="review-own-list" aria-labelledby="own-title">
        <h2 id="own-title">{t("review.own.title", { count: own.length })}</h2>
        {own.length > 0 && (
          <input
            type="search"
            ref={search}
            value={find}
            placeholder={t("review.own.find")}
            aria-label={t("review.own.find")}
            onChange={(event) => setFind(event.target.value)}
          />
        )}
        {!found.length && (
          <div className="review-empty">
            {companion}
            <p>{t(own.length ? "review.own.noMatch" : "review.own.none")}</p>
            <button
              className="btn btn-secondary"
              type="button"
              onClick={() => {
                if (own.length) {
                  setFind("");
                  search.current?.focus();
                } else form.current?.querySelector("textarea")?.focus();
              }}
            >
              {t(own.length ? "lessons.clear" : "review.own.add")}
            </button>
          </div>
        )}
        <ul>
          {found.slice(0, 200).map(({ key, own: card, paused, schedule, imported }) => (
            <li key={key}>
              <span>
                <strong>{card.front}</strong>
                <Pictures images={imported?.images} side="front" t={t} />
                {card.back && <span>{card.back}</span>}
                <Pictures images={imported?.images} side="back" t={t} />
                {!!imported?.tags.length && <span>{imported.tags.join(" · ")}</span>}
                {(paused || isLeech(schedule ?? null)) && (
                  <span>{t(paused ? "review.own.paused" : "review.own.hard")}</span>
                )}
              </span>
              <span>
                <button className="btn btn-text" type="button" onClick={() => edit(key, card)}>
                  {t("review.own.editButton")}
                </button>
                {paused && (
                  <button
                    className="btn btn-text"
                    type="button"
                    onClick={() => void pauseCard(key, false).then(onChange)}
                  >
                    {t("review.own.resume")}
                  </button>
                )}
                <button
                  className="btn btn-text"
                  type="button"
                  onClick={() => {
                    if (!confirm(t("review.own.deleteAsk"))) return;
                    if (editing === key) edit(null);
                    void removeCard(key).then(onChange);
                  }}
                >
                  {t("review.own.delete")}
                </button>
              </span>
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}
