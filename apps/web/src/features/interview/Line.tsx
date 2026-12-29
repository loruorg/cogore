import type { Translate } from "../../lib/i18n";
import type { CaseData } from "./data";
import { Html, InlineHtml } from "./Html";

/** Saved events hold the script key alone. Markup always comes from the case. */
export function Line({
  data,
  line,
  t,
  brief = false,
}: {
  data: CaseData;
  line: string;
  t: Translate;
  brief?: boolean;
}) {
  const index = Number(line.match(/\d+$/u)?.[0]);
  if (line === "open")
    return brief ? t("interview.case.prompt") : <Html html={data.prompt} className="case-prompt" />;
  if (line === "check" || line === "think" || line === "close") return t(`interview.say.${line}`);
  if (line.startsWith("phase")) return brief ? data.plan[index]?.phase : data.plan[index]?.cue;
  if (line.startsWith("ask")) {
    const item = data.clarify[index];
    return item && (brief ? <InlineHtml html={item.ask} /> : <Html html={item.answer} />);
  }
  const item = data.turns[index];
  if (!item) return null;
  if (line.startsWith("answer"))
    return brief ? t("interview.room.answers") : <Html html={item.answer} />;
  return <InlineHtml html={item.ask} />;
}
