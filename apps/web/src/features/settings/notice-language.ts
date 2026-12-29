import { isLocale, type Locale } from "@cogore/i18n";

export function noticeLanguage(pathname: string, accountLocale: string): Locale {
  const route = pathname.split("/")[1] ?? "";
  if (isLocale(route)) return route;
  return isLocale(accountLocale) ? accountLocale : "en";
}
