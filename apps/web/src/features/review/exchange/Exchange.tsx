import { useState } from "react";
import type { PanelProps } from "../ManagePanel";
import { ExportCards } from "./ExportCards";
import { ImportCards } from "./ImportCards";
import "./exchange.css";

export default function Exchange({ close, ...props }: PanelProps & { close(): void }) {
  const { t } = props;
  const [mode, setMode] = useState<"import" | "export">("export");
  return (
    <section className="exchange review-panel">
      <header>
        <h2>{t("review.own.file")}</h2>
        <a className="btn btn-text" href="/guides/cards">
          {t("exchange.guide")}
        </a>
      </header>
      <div className="review-next">
        {(["export", "import"] as const).map((value) => (
          <button
            className="btn btn-text"
            type="button"
            key={value}
            aria-pressed={mode === value}
            onClick={() => setMode(value)}
          >
            {t(`exchange.${value}`)}
          </button>
        ))}
      </div>
      {mode === "export" ? <ExportCards {...props} /> : <ImportCards {...props} />}
      <button className="btn btn-text exchange-back" type="button" onClick={close}>
        {t("exchange.back")}
      </button>
    </section>
  );
}
