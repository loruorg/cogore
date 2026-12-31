import { serve } from "./protocol.ts";
import { type Library, tools } from "./tools.ts";

export type { Library, Page } from "./tools.ts";

const INSTRUCTIONS = `Cogore teaches how language models are trained, evaluated and served, and how to design the systems around them. It has free lessons, interactive labs, number drills and a system design game.

To teach a subject: find the lesson with search, read it with read_page, and explain it from its text, not from memory. Give the address of each page that you use, because the labs, quizzes and the game run there.
To test the learner: get_drill gives a calculation with new numbers, and check_answer grades it. Let the learner answer first.

Everything is free and works without an account. The lessons are in English.`;

/** Answers a request to https://cogore.com/mcp. */
export const serveMcp = (request: Request, library: Library): Promise<Response> =>
  serve(request, {
    info: {
      name: "cogore",
      title: "Cogore",
      version: "1.0.0",
      websiteUrl: "https://cogore.com",
      icons: [
        {
          src: "https://cogore.com/icons/chip-512.png",
          mimeType: "image/png",
          sizes: ["512x512"],
        },
      ],
    },
    instructions: INSTRUCTIONS,
    tools: tools(library),
    setupUrl: "https://cogore.com/guides/cogore-in-your-ai-assistant",
  });
