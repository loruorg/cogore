import { z } from "astro/zod";

/** Optional text: a missing key, null or blank text all mean "not set". */
const optionalText = z
  .string()
  .nullish()
  .transform((value) => value?.trim() || undefined);

/**
 * Front matter of a post in `src/content/blog/{slug}.md`. Other keys are allowed and
 * ignored. Dates take `YYYY-MM-DD`, quoted or not.
 */
export const postSchema = z.object({
  title: z.string().trim().min(1),
  description: z.string().trim().min(1),
  publishDate: z.coerce.date(),
  updatedDate: z.coerce.date().nullish(),
  tags: z
    .array(z.coerce.string().trim())
    .nullish()
    .transform((tags) => [...new Set((tags ?? []).filter(Boolean))]),
  faq: z
    .array(z.object({ question: z.string().trim().min(1), answer: z.string().trim().min(1) }))
    .nullish()
    .transform((faq) => faq ?? []),
  author: optionalText,
  /** An absolute https URL or a site path such as `/blog/{slug}/cover.png`. */
  image: optionalText,
  image_alt: optionalText,
  /** JSON-LD, already escaped for a script element. It replaces the generated records. */
  schema_json: optionalText,
});

export type PostData = z.output<typeof postSchema>;
