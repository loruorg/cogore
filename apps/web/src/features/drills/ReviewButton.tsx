import { useState } from "react";
import { Icon } from "../../components/Icon";
import type { MessageKey, Translate } from "../../lib/i18n";
import { addToReview } from "./history";

/** Puts drills into spaced review. Each repetition draws new numbers. */
export function ReviewButton({
  ids,
  label = "drills.review.add",
  t,
}: {
  ids: readonly string[];
  label?: MessageKey;
  t: Translate;
}) {
  const [state, setState] = useState<"open" | "added" | "failed">("open");
  const add = async () => {
    try {
      await addToReview(ids);
      setState("added");
    } catch {
      setState("failed");
    }
  };
  return (
    <span role="status">
      {state === "added" ? (
        <span className="drill-added">
          <Icon name="pass" />
          {t("drills.review.added")}
        </span>
      ) : (
        <button className="btn btn-text" type="button" onClick={() => void add()}>
          {t(state === "failed" ? "drills.review.failed" : label)}
        </button>
      )}
    </span>
  );
}
