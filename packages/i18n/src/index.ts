import en from "../messages/en.json";
export const locales = ["en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr"] as const;
export type Locale = (typeof locales)[number];
export type MessageKey = keyof typeof en;
export type Messages = Record<MessageKey, string>;
export const localeTags: Record<Locale, string> = {
  en: "en",
  fr: "fr",
  de: "de",
  zh: "zh-Hans",
  ja: "ja",
  es: "es",
  pt: "pt-BR",
  ko: "ko",
  it: "it",
  ru: "ru",
  tr: "tr",
};
export function isLocale(value: string): value is Locale {
  return (locales as readonly string[]).includes(value);
}
export function localePath(path: string, locale: Locale): string {
  return locale === "en" ? path : `/${locale}${path === "/" ? "" : path}`;
}
export function localeFromPath(path: string): Locale {
  const first = path.split("/")[1] ?? "";
  return isLocale(first) ? first : "en";
}
export function message(key: MessageKey, messages: Partial<Messages> = en): string {
  return messages[key] ?? en[key];
}
export function formatNumber(
  value: number,
  locale: Locale,
  options?: Intl.NumberFormatOptions,
): string {
  return new Intl.NumberFormat(localeTags[locale], options).format(value);
}
export function formatRelative(
  value: number,
  unit: Intl.RelativeTimeFormatUnit,
  locale: Locale,
): string {
  return new Intl.RelativeTimeFormat(localeTags[locale], { numeric: "auto" }).format(value, unit);
}
