import { localeFromPath, type Messages, message } from "@cogore/i18n";
import { useEffect, useState } from "react";

const catalogs = import.meta.glob<Messages>("../../../../../packages/i18n/messages/*.json", {
  import: "default",
});

/** Keep the authored check and every measured service owner visible. */
export function WorkerIsolation({
  partIds,
  messages,
}: {
  partIds: readonly string[];
  messages?: Partial<Messages>;
}) {
  const [texts, setTexts] = useState<Partial<Messages>>({});
  useEffect(() => {
    if (messages) return;
    let closed = false;
    const locale = localeFromPath(location.pathname);
    void catalogs[`../../../../../packages/i18n/messages/${locale}.json`]?.()
      .then((value) => {
        if (!closed) setTexts(value);
      })
      .catch(() => {}); // The English check stays visible if the locale is offline.
    return () => {
      closed = true;
    };
  }, [messages]);
  return (
    <>
      {message("sim.limit.workerIsolation", messages ?? texts)}
      <small>{partIds.join(", ")}</small>
    </>
  );
}
