import { existsSync, readdirSync } from "node:fs";

/**
 * Pages that need the API service (accounts, daily, shares, profiles) or unfinished
 * content (challenges). They are built only when their switch is on, so a static
 * release has no page that leads nowhere.
 */
const accountRoutes = [
  ["/daily", "daily/index.astro"],
  ["/u", "u/index.astro"],
  ["/s", "s/index.astro"],
  ["/embed", "embed/index.astro"],
  ["/recover", "recover.astro"],
  ["/signin/link", "signin/link.astro"],
  // Guided code practice: guests use it too, but it needs the API.
  ["/code/[slug]/practice", "code/practice.astro"],
];
const challengeRoutes = [
  ["/challenges", "challenges.astro"],
  ["/c/[slug]", "c/[slug].astro"],
  ["/[locale]/challenges", "[locale]/challenges.astro"],
  ["/[locale]/c/[slug]", "[locale]/c/[slug].astro"],
  // The data file of each challenge (src/features/challenges/list-data.ts).
  ["/packs/[version]/[file]", "challenge-data.ts"],
];
/**
 * Reserved account pages. Add the page file and the route follows, with no edit here:
 * `src/optional-pages/ranks.astro` is `/ranks`, `room/index.astro` is `/room`, and
 * `room/[id].astro` is `/room/[id]`. Each needs `PUBLIC_ACCOUNTS=on`.
 */
const reservedAccountPages = ["ranks", "duel", "room"];

const pagesRoot = new URL("./src/pages/", import.meta.url);
const optionalRoot = new URL("./src/optional-pages/", import.meta.url);

/** `a/index.astro` is `/a`; `a/[id].astro` is `/a/[id]`. */
export function routeOfFile(file) {
  const path = file.replace(/\.astro$/, "").replace(/(?:^|\/)index$/, "");
  return `/${path}`;
}

function astroFiles(root, directory) {
  const folder = new URL(directory ? `${directory}/` : "./", root);
  if (!existsSync(folder)) return [];
  return readdirSync(folder, { withFileTypes: true })
    .flatMap((entry) => {
      const name = directory ? `${directory}/${entry.name}` : entry.name;
      if (entry.isDirectory()) return astroFiles(root, name);
      return entry.isFile() && entry.name.endsWith(".astro") ? [name] : [];
    })
    .sort();
}

function reservedRoutes(root) {
  return reservedAccountPages.flatMap((name) => {
    const single = existsSync(new URL(`${name}.astro`, root)) ? [`${name}.astro`] : [];
    return [...single, ...astroFiles(root, name)].map((file) => [routeOfFile(file), file]);
  });
}

/** The optional routes that this build adds, as `[pattern, file]` pairs. */
export function optionalRouteList(env = process.env, root = optionalRoot) {
  const accounts = env.PUBLIC_ACCOUNTS === "on";
  return [
    ...(accounts ? accountRoutes : []),
    ...(accounts ? reservedRoutes(root) : []),
    ...(env.PUBLIC_CHALLENGES === "on" ? challengeRoutes : []),
  ];
}

/**
 * Every route pattern this build makes: the pages in `src/pages` and the optional
 * routes. `src/lib/nav.ts` reads it to show only pads whose page exists.
 */
export function builtRoutePatterns(env = process.env, pages = pagesRoot, optional = optionalRoot) {
  const patterns = new Set(astroFiles(pages, "").map(routeOfFile));
  for (const [pattern] of optionalRouteList(env, optional)) patterns.add(pattern);
  return [...patterns].sort();
}

export function optionalRoutes(env = process.env, routes = optionalRouteList(env)) {
  return {
    name: "cogore-optional-routes",
    hooks: {
      "astro:config:setup": ({ injectRoute, updateConfig }) => {
        for (const [pattern, file] of routes)
          injectRoute({
            pattern,
            entrypoint: new URL(file, optionalRoot),
          });
        updateConfig({
          vite: {
            define: {
              __COGORE_BUILT_ROUTES__: JSON.stringify(builtRoutePatterns(env)),
            },
          },
        });
      },
    },
  };
}
