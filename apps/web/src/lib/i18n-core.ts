import {
  isLocale,
  type Locale,
  localeFromPath,
  type MessageKey,
  type Messages,
  message,
} from "@cogore/i18n";

export type { Locale, MessageKey, Messages };
export { localeFromPath };

/** Each language in its own name, for the language selector. */
export const languageNames: Record<Locale, string> = {
  en: "English",
  fr: "Français",
  de: "Deutsch",
  zh: "简体中文",
  ja: "日本語",
  es: "Español",
  pt: "Português",
  ko: "한국어",
  it: "Italiano",
  ru: "Русский",
  tr: "Türkçe",
};

export type MessageValues = Record<string, string | number>;
export type Translate = (key: MessageKey, values?: MessageValues) => string;
export interface Words {
  locale: Locale;
  t: Translate;
}

// One lazy chunk per locale. English is in every bundle through `message`.
const catalogs = import.meta.glob<Messages>("../../../../packages/i18n/messages/*.json", {
  import: "default",
});
const loaded = new Map<Locale, Partial<Messages>>();

/** Fills simple `{name}` placeholders. A missing value keeps its placeholder. */
export function format(text: string, values?: MessageValues): string {
  if (!values) return text;
  return text.replace(/\{([a-zA-Z][a-zA-Z0-9_]*)\}/g, (whole, name: string) =>
    Object.hasOwn(values, name) ? String(values[name]) : whole,
  );
}

/** A key falls back to English one key at a time. */
export function translator(texts: Partial<Messages> = {}): Translate {
  return (key, values) => format(message(key, texts), values);
}

export async function load(locale: Locale): Promise<Partial<Messages>> {
  const cached = loaded.get(locale);
  if (cached) return cached;
  const read = catalogs[`../../../../packages/i18n/messages/${locale}.json`];
  if (!read) throw new Error(`The ${locale} messages are missing.`);
  const texts = await read();
  loaded.set(locale, texts);
  return texts;
}

/**
 * Astro pages and components: `const { t } = await messagesFor(locale);`.
 * Pass the page locale, or a path to read it from.
 */
export async function messagesFor(locale: Locale | string = "en"): Promise<Words> {
  const id: Locale = isLocale(locale) ? locale : localeFromPath(locale);
  return { locale: id, t: translator(await load(id)) };
}

/**
 * A translator for the page language at this moment, for code that has no hook (errors
 * from the API). English shows until the catalog of the page language has loaded; that
 * load starts here, so the next call reads it.
 */
export function nowTranslator(): Translate {
  if (typeof location === "undefined") return translator();
  const locale = localeFromPath(location.pathname);
  const texts = loaded.get(locale);
  if (!texts && locale !== "en") void load(locale).catch(() => {});
  return translator(texts);
}
