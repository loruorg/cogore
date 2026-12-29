import { retentionRange } from "@cogore/study/review";
import { useState } from "react";
import { studyOwner } from "../../state/study";
import { deleteStudy, exportStudy } from "../../state/study-data";
import { newPerDayRange, writeReviewSettings } from "../../state/study-review";
import { download } from "./download";
import type { PanelProps } from "./ManagePanel";

export function Settings({ data, onChange, t, tag }: PanelProps) {
  const [newPerDay, setNewPerDay] = useState(String(data.settings.newPerDay));
  const [retention, setRetention] = useState(Math.round(data.settings.retention * 100));
  const [asking, setAsking] = useState(false);
  const [note, setNote] = useState("");
  const percent = new Intl.NumberFormat(tag, { style: "percent" });
  const save = async (next: { newPerDay?: number; retention?: number }) => {
    await writeReviewSettings({ ...data.settings, ...next });
    setNote(t("review.set.saved"));
    await onChange();
  };
  const signedIn = !!studyOwner();
  return (
    <div className="review-panel">
      <section className="review-form" aria-labelledby="set-title">
        <h2 id="set-title">{t("review.set.title")}</h2>
        <label>
          <span>{t("review.set.new")}</span>
          <input
            type="number"
            inputMode="numeric"
            min={newPerDayRange.min}
            max={newPerDayRange.max}
            value={newPerDay}
            onChange={(event) => setNewPerDay(event.target.value)}
            onBlur={() => {
              const value = Number.parseInt(newPerDay, 10);
              const next = Number.isNaN(value)
                ? data.settings.newPerDay
                : Math.min(newPerDayRange.max, Math.max(newPerDayRange.min, value));
              setNewPerDay(String(next));
              if (next !== data.settings.newPerDay) void save({ newPerDay: next });
            }}
          />
        </label>
        <label>
          <span>{t("review.set.retention", { value: percent.format(retention / 100) })}</span>
          <input
            type="range"
            min={retentionRange.min * 100}
            max={retentionRange.max * 100}
            step={1}
            value={retention}
            aria-valuetext={percent.format(retention / 100)}
            aria-describedby="set-help"
            onChange={(event) => setRetention(Number(event.target.value))}
            onPointerUp={() => void save({ retention: retention / 100 })}
            onBlur={() => {
              if (retention !== Math.round(data.settings.retention * 100))
                void save({ retention: retention / 100 });
            }}
          />
        </label>
        <p id="set-help">{t("review.set.retentionHelp")}</p>
      </section>
      <p className="review-status" aria-live="polite">
        {note}
      </p>
      <section aria-labelledby="set-data">
        <h2 id="set-data">{t("review.data.title")}</h2>
        <p>{t(signedIn ? "review.data.account" : "review.data.device")}</p>
        <div className="review-next">
          <button
            className="btn btn-secondary"
            type="button"
            onClick={() =>
              void exportStudy().then((all) =>
                download("cogore-study.json", JSON.stringify(all, null, 2), "application/json"),
              )
            }
          >
            {t("review.data.export")}
          </button>
          {!asking && (
            <button className="btn btn-text" type="button" onClick={() => setAsking(true)}>
              {t("review.data.delete")}
            </button>
          )}
        </div>
        {asking && (
          <div className="review-ask" role="alertdialog" aria-labelledby="set-ask">
            <p id="set-ask">{t(signedIn ? "review.data.askAccount" : "review.data.ask")}</p>
            <div className="review-next">
              <button
                className="btn btn-secondary"
                type="button"
                onClick={() =>
                  void deleteStudy().then(
                    async () => {
                      setAsking(false);
                      setNote(t("review.data.deleted"));
                      await onChange();
                    },
                    () => setNote(t("review.data.deleteFailed")),
                  )
                }
              >
                {t("review.data.deleteAll")}
              </button>
              <button
                className="btn btn-text"
                type="button"
                // biome-ignore lint/a11y/noAutofocus: The safe choice of a question that just opened.
                autoFocus
                onClick={() => setAsking(false)}
              >
                {t("review.data.keep")}
              </button>
            </div>
          </div>
        )}
      </section>
    </div>
  );
}
