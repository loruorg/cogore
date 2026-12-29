import { localeFromPath, type MessageKey, type Messages, message } from "@cogore/i18n";
import { useEffect, useState } from "react";

const catalogs = import.meta.glob<Messages>("../../../../../packages/i18n/messages/*.json", {
  import: "default",
});
export function useFriendWords() {
  const [texts, setTexts] = useState<Partial<Messages>>({});
  useEffect(() => {
    let current = true;
    const locale = localeFromPath(location.pathname);
    void catalogs[`../../../../../packages/i18n/messages/${locale}.json`]?.()
      .then((value) => {
        if (current) setTexts(value);
      })
      .catch(() => {});
    return () => {
      current = false;
    };
  }, []);
  return (key: MessageKey) => message(key, texts);
}
