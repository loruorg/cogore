import { localeFromPath, type MessageKey, type Messages, message } from "@cogore/i18n";
import { useEffect, useState } from "react";

const catalogs = import.meta.glob<Messages>("../../../../../packages/i18n/messages/*.json", {
  import: "default",
});

/** Fills `{name}` placeholders. A missing value keeps its placeholder. */
export function fill(text: string, values?: Record<string, string>): string {
  if (!values) return text;
  return text.replace(/\{([a-zA-Z]+)\}/g, (whole, name: string) => values[name] ?? whole);
}

/** Privacy and age words in the page language. English shows until the catalog loads. */
export function usePrivacyWords() {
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
  return (key: MessageKey, values?: Record<string, string>) => fill(message(key, texts), values);
}

/** The Global Privacy Control signal of this browser, if it exposes one. */
export function browserGpc(): boolean {
  return (
    (navigator as Navigator & { globalPrivacyControl?: boolean }).globalPrivacyControl === true
  );
}
