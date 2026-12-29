import { localeFromPath } from "@cogore/i18n";
import { useEffect, useState } from "react";
import { load, translator, type Words } from "./i18n-core";

export * from "./i18n-core";

/**
 * React islands: English text first (it matches the server HTML), then the locale
 * of the current URL.
 */
export function useMessages(): Words {
  const [words, setWords] = useState<Words>(() => ({ locale: "en", t: translator() }));
  useEffect(() => {
    const locale = localeFromPath(location.pathname);
    if (locale === "en") return;
    let current = true;
    void load(locale)
      .then((texts) => {
        if (current) setWords({ locale, t: translator(texts) });
      })
      .catch(() => {});
    return () => {
      current = false;
    };
  }, []);
  return words;
}
