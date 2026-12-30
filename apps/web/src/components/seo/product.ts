import { languages, site } from "./metadata";

/** The product as a free web application, for the home page and the pricing page. */
export const productSchema = (description: string): Record<string, unknown> => ({
  "@context": "https://schema.org",
  "@type": "WebApplication",
  "@id": `${site}/#app`,
  name: "Cogore",
  url: `${site}/`,
  description,
  applicationCategory: "EducationalApplication",
  operatingSystem: "Any",
  browserRequirements: "Requires JavaScript",
  isAccessibleForFree: true,
  offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
  license: "https://opensource.org/license/mit",
  inLanguage: Object.values(languages).map(({ tag }) => tag),
  publisher: { "@id": `${site}/#organization` },
});
