import { z } from "astro/zod";

/** A site path such as `/sandbox` or `/l/signal-07`, with no query and no final slash. */
const sitePath = z
  .string()
  .trim()
  .regex(/^\/(?:[a-z0-9_-]+(?:\/[a-z0-9_-]+)*)?(?:#[a-z0-9-]+)?$/);

/**
 * Front matter of a guide in `src/content/guides/{slug}.md`. A guide is English only. The
 * page title is `metaTitle` plus " | Cogore"; the H1 is `title`. Dates take `YYYY-MM-DD`.
 */
export const guideSchema = z.object({
  /** The H1: the task, such as "How to load test a system design". */
  title: z.string().trim().min(1),
  /** The <title> text without the site name. With " | Cogore" it stays under 60 characters. */
  metaTitle: z.string().trim().min(1).max(50),
  /** 120 to 155 characters (components/seo/metadata.ts). */
  description: z.string().trim().min(120).max(155),
  /** The place in the index and in the previous and next links. */
  order: z.number().int().positive(),
  published: z.coerce.date(),
  updated: z.coerce.date(),
  /** Two to four other guides, by slug. */
  related: z.array(z.string().trim().min(1)).min(2).max(4),
  /** The tool of an integration guide, such as "VS Code". It puts the guide on `/integrations`. */
  service: z.string().trim().min(1).optional(),
  /** The closing call to action: one or two sentences and one link. */
  cta: z.object({
    text: z.string().trim().min(1),
    label: z.string().trim().min(1).max(40),
    href: sitePath,
  }),
});

export type GuideData = z.output<typeof guideSchema>;
