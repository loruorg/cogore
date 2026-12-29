import { type Locale, localePath, localeTags } from "@cogore/i18n";
import { useEffect, useState } from "react";
import { languageNames, localeFromPath, useMessages } from "../../lib/i18n";

/** The current path with no locale prefix: "/fr/settings" gives "/settings". */
export function unprefixedPath(path: string): string {
  const locale = localeFromPath(path);
  if (locale === "en") return path;
  const rest = path.slice(locale.length + 1);
  return rest.startsWith("/") ? rest : `/${rest}`;
}

/**
 * Settings, Language. Only published locales show. With one, the section names
 * it and says that more come later. With more, each is a link to this page in that
 * language, in its own name. English URLs have no prefix.
 */
export function LanguageSettings({
  languages,
  choose,
}: {
  languages: readonly Locale[];
  /** Stores the choice on this device and, when signed in, in the profile. */
  choose: (locale: Locale) => Promise<void>;
}) {
  const { t } = useMessages();
  const [current, setCurrent] = useState<Locale>("en");
  const [path, setPath] = useState("/settings");
  useEffect(() => {
    setCurrent(localeFromPath(location.pathname));
    setPath(unprefixedPath(location.pathname));
  }, []);
  const only = languages.length <= 1;
  return (
    <section id="language" className="settings-section" aria-labelledby="language-title">
      <h2 id="language-title">{t("settings.language")}</h2>
      {only ? (
        <div className="setting-row">
          <span className="setting-text">
            <span className="setting-name">{t("settings.language.site")}</span>
            <span className="setting-help">{t("settings.language.later")}</span>
          </span>
          <span className="language-current" lang={localeTags[languages[0] ?? "en"]}>
            {languageNames[languages[0] ?? "en"]}
          </span>
        </div>
      ) : (
        <nav aria-labelledby="language-site">
          <p className="setting-name" id="language-site">
            {t("settings.language.site")}
          </p>
          <ul className="language-list">
            {languages.map((id) => (
              <li key={id}>
                <a
                  className="language-link"
                  href={localePath(path, id)}
                  lang={localeTags[id]}
                  hrefLang={localeTags[id]}
                  aria-current={id === current ? "true" : undefined}
                  onClick={(event) => {
                    if (event.metaKey || event.ctrlKey || event.shiftKey || event.button !== 0)
                      return;
                    event.preventDefault();
                    const href = event.currentTarget.href;
                    void choose(id)
                      .catch(() => {})
                      .finally(() => location.assign(href));
                  }}
                >
                  {languageNames[id]}
                </a>
              </li>
            ))}
          </ul>
        </nav>
      )}
    </section>
  );
}
