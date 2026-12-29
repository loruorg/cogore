import type { ReactNode } from "react";
import type { Translate } from "../../lib/i18n";
import type { ReviewData } from "./load";
import { OwnCards } from "./OwnCards";
import type { View } from "./ReviewApp";
import { Settings } from "./Settings";
import { Statistics } from "./Statistics";

export interface PanelProps {
  companion?: ReactNode;
  data: ReviewData;
  /** Reads the cards and settings again. */
  onChange(): Promise<void>;
  t: Translate;
  tag: string;
}
/** The parts of the review page that are not the session. They load on first use. */
export default function ManagePanel({ view, ...props }: PanelProps & { view: View }) {
  if (view === "cards") return <OwnCards {...props} />;
  if (view === "stats") return <Statistics {...props} />;
  return <Settings {...props} />;
}
