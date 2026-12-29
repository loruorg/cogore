import { type CatalogDefaults, propertyDefaults } from "@cogore/board";
import { challengeText } from "@cogore/content";
import { type Locale, localePath, locales, type Messages } from "@cogore/i18n";
import { challengeArtwork } from "./challenge-artwork";
import { challengeCatalog } from "./challenge-catalog";
import { readContent, readPrerequisites } from "./content";

const messages = import.meta.glob<Messages>("../../../../packages/i18n/messages/*.json", {
  import: "default",
  eager: true,
});
const worldLabels: Record<Locale, string> = {
  en: "World",
  fr: "Monde",
  de: "Welt",
  es: "Mundo",
  pt: "Mundo",
  it: "Mondo",
  ru: "Мир",
  ja: "ワールド",
  zh: "世界",
  ko: "월드",
  tr: "Dünya",
};
export function readChallenges(locale: Locale = "en") {
  const { core, text, manifest, local } = readContent(locale);
  const words = messages[`../../../../packages/i18n/messages/${locale}.json`];
  if (!words) throw new Error(`UI locale is missing: ${locale}`);
  const catalog = challengeCatalog(core, Object.values(core.challenges));
  const defaults = Object.fromEntries(
    catalog.map((part) => [part.id, propertyDefaults(part)]),
  ) as CatalogDefaults;
  return {
    core,
    manifest,
    contentVersion: core.contentVersion,
    simVersion: core.simVersion,
    prices: core.prices,
    catalog,
    defaults,
    worldLabel: worldLabels[locale],
    worldNames: {},
    messages: words,
    challenges: Object.values(core.challenges).map((challenge) => ({
      challenge,
      words: challengeText(text, local, challenge.spec.id),
    })),
  };
}
export function challengePaths(locale: Locale) {
  const { core, messages, challenges, manifest, defaults } = readChallenges(locale);
  const { text } = readContent();
  return challenges.map(({ challenge, words }) => {
    const catalog = challengeCatalog(core, [challenge]);
    const first = challenge.spec.stages[0];
    if (!first) throw new Error(`Challenge stages are missing: ${challenge.spec.id}`);
    return {
      params: { slug: challenge.spec.id, locale },
      props: {
        challenge,
        words,
        prices: core.prices,
        defaults,
        catalog,
        artwork: challengeArtwork(first.level.given, catalog, messages, first.level),
        contentVersion: core.contentVersion,
        simVersion: core.simVersion,
        locale,
        messages,
        prerequisites: readPrerequisites(challenge.spec.prerequisites, { core, text }),
        alternates: Object.fromEntries(
          locales
            .filter((id) => {
              return !!manifest.locales[id];
            })
            .map((id) => [id, localePath(`/c/${challenge.spec.id}`, id)]),
        ),
      },
    };
  });
}
